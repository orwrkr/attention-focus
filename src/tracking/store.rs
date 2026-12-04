//! Durable history: sessions, selection, preferences and recent use.
use super::{
    Activity, ChangeMode, Moment, RecentUse, Result, Snapshot, Track, bounded, migrate, now_ms,
    reject,
};
use crate::reports;
use rusqlite::{Connection, OptionalExtension, params};
use std::{cell::RefCell, collections::HashSet, path::Path, time::Duration};

/// Sessions that overlap a period. Each half reads through the end index: finished rows end at
/// or after the start, and rows without an end, such as the running one, are looked up as such.
/// A single `ended_ms IS NULL OR ended_ms>=?1`, or an `ORDER BY id`, made SQLite scan the whole
/// history in id order instead, so the caller sorts the rows it gets.
pub(super) const REPORT_ROWS: &str = "SELECT id,started_ms,COALESCE(ended_ms,?3),elapsed_ms,state,activity,COALESCE(end_reason,''),checkpoint_ms FROM focus_sessions WHERE ended_ms>=?1 AND started_ms<?2 \
    UNION ALL SELECT id,started_ms,COALESCE(ended_ms,?3),elapsed_ms,state,activity,COALESCE(end_reason,''),checkpoint_ms FROM focus_sessions WHERE ended_ms IS NULL AND started_ms<?2";
const REVIEW: &str = "SELECT EXISTS(SELECT 1 FROM focus_sessions WHERE state='interrupted')";
/// Whether a running interval records project ?1 and task ?2; `IS` also matches a missing one.
const ACTIVITY_RUNNING: &str = "SELECT EXISTS(SELECT 1 FROM focus_sessions WHERE state='running' AND json_extract(activity,'$.project.id') IS ?1 AND json_extract(activity,'$.project.task') IS ?2)";

/// Project and task keys recorded in at least one session.
pub(super) type Usage = HashSet<(i64, Option<String>)>;

pub struct Store {
    pub(super) connection: Connection,
    /// Usage decoded from every session once, then kept current by the writes that can change
    /// it, so a command does not decode the whole history again. `None` means read it again.
    pub(super) usage: RefCell<Option<Usage>>,
}
impl Store {
    pub(super) fn wrap(connection: Connection) -> Self {
        Self {
            connection,
            usage: RefCell::new(None),
        }
    }
    /// The next catalog reads usage from every session again. Writes that can remove a key
    /// call this; a write that only adds one updates the known set instead.
    pub(super) fn forget_usage(&mut self) {
        *self.usage.get_mut() = None;
    }
    pub(super) fn needs_review(&self) -> Result<bool> {
        Ok(self.connection.query_row(REVIEW, [], |r| r.get(0))?)
    }
    pub fn open(path: &Path) -> Result<Self> {
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(2))?;
        connection.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")?;
        migrate::upgrade(&mut connection, path)?;
        // A commit appends to the write-ahead log and syncs it once, instead of creating,
        // syncing and deleting a rollback journal, which slowed every command under load.
        // FULL sync keeps each commit durable. The mode stays in the file; if the folder
        // cannot hold the log, the rollback journal remains and nothing else changes.
        // See ADR-0043.
        let _ = connection.query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()));
        connection.execute("UPDATE focus_sessions SET state='interrupted', ended_ms=checkpoint_ms, end_reason='crash' WHERE state='running'", [])?;
        let store = Self::wrap(connection);
        store.snapshot()?;
        Ok(store)
    }
    pub(super) fn selected(&self) -> Result<Activity> {
        let text: String = self.connection.query_row(
            "SELECT activity FROM focus_selection WHERE singleton=1",
            [],
            |r| r.get(0),
        )?;
        let activity: Activity = serde_json::from_str(&text)?;
        activity.validate()?;
        Ok(activity)
    }
    pub(super) fn select(&self, activity: &Activity) -> Result<()> {
        activity.validate()?;
        self.connection.execute(
            "UPDATE focus_selection SET activity=?1 WHERE singleton=1",
            [serde_json::to_string(activity)?],
        )?;
        Ok(())
    }
    pub(super) fn change_mode(&self) -> Result<ChangeMode> {
        let split: bool = self.connection.query_row(
            "SELECT split_on_change FROM focus_preferences WHERE singleton=1",
            [],
            |r| r.get(0),
        )?;
        Ok(if split {
            ChangeMode::NewInterval
        } else {
            ChangeMode::EditCurrent
        })
    }
    pub(super) fn split_on_day(&self) -> Result<bool> {
        Ok(self.connection.query_row(
            "SELECT split_on_day FROM focus_preferences WHERE singleton=1",
            [],
            |r| r.get(0),
        )?)
    }
    pub(super) fn parallel(&self) -> Result<bool> {
        Ok(self.connection.query_row(
            "SELECT parallel FROM focus_preferences WHERE singleton=1",
            [],
            |r| r.get(0),
        )?)
    }
    /// Close running intervals at a day start and continue each activity from there, all in one
    /// transaction. Each part holds an interval's ID, its time up to the boundary and its time
    /// since; the continuations stay durable up to `now`, like any other checkpoint. Returns the
    /// continuations' IDs in the order of the parts.
    pub(super) fn split_day(
        &mut self,
        boundary: i64,
        now: i64,
        parts: &[(i64, u64, u64)],
    ) -> Result<Vec<i64>> {
        let tx = self.connection.transaction()?;
        let mut continued = Vec::with_capacity(parts.len());
        for &(id, closed, running) in parts {
            let activity: String = tx
                .query_row(
                    "SELECT activity FROM focus_sessions WHERE id=?1 AND state='running' AND started_ms<?2",
                    params![id, boundary],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| reject("errors.no_interval_crosses_day"))?;
            tx.execute("UPDATE focus_sessions SET state='stopped', ended_ms=?2, checkpoint_ms=?2, elapsed_ms=?3, end_reason='day_boundary' WHERE id=?1", params![id, boundary, bounded(closed)])?;
            tx.execute("INSERT INTO focus_sessions(started_ms,checkpoint_ms,elapsed_ms,state,activity) VALUES(?1,?2,?3,'running',?4)", params![boundary, now, bounded(running), activity])?;
            continued.push(tx.last_insert_rowid());
        }
        tx.commit()?;
        Ok(continued)
    }
    pub(super) fn remember(connection: &Connection, activity: &Activity) -> Result<()> {
        activity.validate()?;
        connection.execute("INSERT INTO focus_recent(activity_key,used_order) VALUES(?1,(SELECT COALESCE(MAX(used_order),0)+1 FROM focus_recent)) ON CONFLICT(activity_key) DO UPDATE SET used_order=excluded.used_order", [serde_json::to_string(&activity.key())?])?;
        Ok(())
    }
    pub(super) fn reassign(&mut self, activity: &Activity, now: i64, elapsed: u64) -> Result<()> {
        activity.validate()?;
        // The replaced activity may have been recorded nowhere else.
        self.forget_usage();
        let text = serde_json::to_string(activity)?;
        let tx = self.connection.transaction()?;
        let changed = tx.execute("UPDATE focus_sessions SET activity=?1,checkpoint_ms=?2,elapsed_ms=?3 WHERE state='running' AND started_ms<=?2", params![text, now, bounded(elapsed)])?;
        if changed != 1 {
            return Err(reject("errors.no_interval_editable").into());
        }
        tx.execute(
            "UPDATE focus_selection SET activity=?1 WHERE singleton=1",
            [text],
        )?;
        Self::remember(&tx, activity)?;
        tx.commit()?;
        Ok(())
    }
    /// Start an activity and return its row. `switching` closes the one running interval at the
    /// same boundary. Without parallel tracking nothing else may run; with it, the same project
    /// and task may not run twice.
    pub(super) fn begin(
        &mut self,
        now: i64,
        activity: &Activity,
        switching: Option<u64>,
    ) -> Result<i64> {
        activity.validate()?;
        let text = serde_json::to_string(activity)?;
        let tx = self.connection.transaction()?;
        let review: bool = tx.query_row(REVIEW, [], |r| r.get(0))?;
        if review {
            return Err(reject("errors.review_before_start").into());
        }
        let previous: Option<i64> =
            tx.query_row("SELECT MAX(ended_ms) FROM focus_sessions", [], |r| r.get(0))?;
        if previous.is_some_and(|end| now < end) {
            return Err(reject("errors.clock_earlier").into());
        }
        if let Some(elapsed) = switching {
            let changed = tx.execute("UPDATE focus_sessions SET state='stopped', ended_ms=?1, checkpoint_ms=?1, elapsed_ms=?2, end_reason='switch' WHERE state='running' AND started_ms<=?1", params![now, bounded(elapsed)])?;
            if changed != 1 {
                return Err(reject("errors.no_session_switch").into());
            }
        }
        let key = activity.key();
        let (parallel, same, any): (bool, bool, bool) = tx.query_row(
            &format!("SELECT (SELECT parallel FROM focus_preferences WHERE singleton=1), ({ACTIVITY_RUNNING}), EXISTS(SELECT 1 FROM focus_sessions WHERE state='running')"),
            params![key.project, key.task],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        if any && !parallel {
            return Err(reject("errors.already_running").into());
        }
        if same {
            return Err(reject("errors.activity_running").into());
        }
        tx.execute("INSERT INTO focus_sessions(started_ms,checkpoint_ms,state,activity) VALUES(?1,?1,'running',?2)", params![now, text])?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "UPDATE focus_selection SET activity=?1 WHERE singleton=1",
            [text],
        )?;
        Self::remember(&tx, activity)?;
        tx.commit()?;
        if let (Some(usage), Some(project)) = (self.usage.get_mut(), &activity.project) {
            usage.insert((project.id, project.task.clone()));
        }
        Ok(id)
    }
    /// Stop running intervals in one transaction. Each stop holds an interval's ID, its end and
    /// its elapsed time; if any of them is no longer running, none is stopped.
    pub(super) fn finish(&mut self, stops: &[(i64, i64, u64)], reason: &str) -> Result<()> {
        let tx = self.connection.transaction()?;
        for &(id, end, elapsed) in stops {
            let changed = tx.execute("UPDATE focus_sessions SET state='stopped', ended_ms=?2, checkpoint_ms=?2, elapsed_ms=?3, end_reason=?4 WHERE id=?1 AND state='running' AND started_ms<=?2", params![id, end, bounded(elapsed), reason])?;
            if changed != 1 {
                return Err(reject("errors.no_session_stop").into());
            }
        }
        tx.commit()?;
        Ok(())
    }
    /// Record the elapsed time of each running interval, given by ID, as of `now`.
    pub(super) fn checkpoint(&mut self, now: i64, parts: &[(i64, u64)]) -> Result<()> {
        let tx = self.connection.transaction()?;
        for &(id, elapsed) in parts {
            tx.execute(
                "UPDATE focus_sessions SET checkpoint_ms=?1, elapsed_ms=?2 WHERE id=?3 AND state='running'",
                params![now, bounded(elapsed), id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub(super) fn interrupt(&self, reason: &str) -> Result<()> {
        self.connection.execute("UPDATE focus_sessions SET state='interrupted', ended_ms=checkpoint_ms, end_reason=?1 WHERE state='running'", [reason])?;
        Ok(())
    }
    pub(super) fn accept_recovery(&self) -> Result<()> {
        self.connection.execute(
            "UPDATE focus_sessions SET state='stopped' WHERE state='interrupted'",
            [],
        )?;
        Ok(())
    }
    pub fn snapshot(&self) -> Result<Snapshot> {
        let mut recent = Vec::new();
        let mut statement = self
            .connection
            .prepare("SELECT activity_key,used_order FROM focus_recent ORDER BY used_order DESC")?;
        let rows =
            statement.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (key, order) = row?;
            recent.push(RecentUse {
                key: serde_json::from_str(&key)?,
                order,
            });
        }
        let mut tracks = Vec::new();
        let mut statement = self.connection.prepare(
            "SELECT id,started_ms,elapsed_ms,activity FROM focus_sessions WHERE state='running' ORDER BY started_ms,id",
        )?;
        let rows = statement.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (id, start_ms, elapsed, activity) = row?;
            tracks.push(Track {
                id,
                start_ms,
                elapsed_ms: elapsed.max(0) as u64,
                activity: serde_json::from_str(&activity)?,
            });
        }
        // One pass over the history for the saved total, the count and pending review. The total
        // counts each moment once (ADR-0045), which without overlap is the plain sum.
        let mut saved = Vec::new();
        let mut review = false;
        let mut statement = self
            .connection
            .prepare("SELECT id,started_ms,ended_ms,elapsed_ms,state FROM focus_sessions")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            match row.get_ref(4)?.as_str()? {
                "stopped" => saved.push((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, i64>(3)?.max(0) as u64,
                )),
                "interrupted" => review = true,
                _ => {}
            }
        }
        drop(rows);
        drop(statement);
        let count = saved.len() as i64;
        let total = reports::saved_total(&saved);
        Ok(Snapshot {
            running: !tracks.is_empty(),
            active_start_ms: tracks.first().map(|t| t.start_ms),
            elapsed_ms: tracks.last().map_or(0, |t| t.elapsed_ms),
            tracks,
            total_ms: total,
            daily_project_ms: None,
            daily_all_ms: None,
            completed: count.max(0) as u64,
            needs_review: review,
            activity: self.selected()?,
            change_mode: self.change_mode()?,
            split_on_day: self.split_on_day()?,
            parallel: self.parallel()?,
            recent,
            projects: self.catalog()?,
            legacy_projects: migrate::legacy_projects(&self.connection)?,
        })
    }

    /// `live` holds the elapsed time of each running interval, by ID, as of `now`.
    pub(super) fn report(
        &self,
        request: &reports::Request,
        now: Moment,
        live: &[(i64, u64)],
    ) -> Result<reports::Report> {
        let (range, records) = self.report_records(request, now, Some(live))?;
        let mut report = reports::compute(range, records, now.wall_ms);
        report.use_current_titles(&self.current_titles()?);
        Ok(report)
    }
    /// Without `live`, as for an export, a running interval counts up to its last checkpoint.
    pub(super) fn report_records(
        &self,
        request: &reports::Request,
        now: Moment,
        live: Option<&[(i64, u64)]>,
    ) -> Result<(reports::Range, Vec<reports::Record>)> {
        let range = reports::Range::new(request)?;
        let mut statement = self.connection.prepare(REPORT_ROWS)?;
        let raw =
            statement.query_map(params![range.start_ms, range.end_ms, now.wall_ms], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                ))
            })?;
        let mut raw = raw.collect::<std::result::Result<Vec<_>, _>>()?;
        raw.sort_unstable_by_key(|row| row.0);
        drop(statement);
        // Release the export snapshot's read lock before JSON decoding or output formatting.
        if live.is_none() {
            self.connection.execute_batch("COMMIT")?;
        }
        let mut records = Vec::new();
        for (id, start_ms, mut end_ms, elapsed, state, activity, reason, checkpoint) in raw {
            let state = match state.as_str() {
                "stopped" => reports::State::Saved,
                "running" => reports::State::Running,
                "interrupted" => reports::State::Review,
                _ => return Err(reject("errors.unknown_history_state").into()),
            };
            let activity: Activity = serde_json::from_str(&activity)?;
            activity.validate()?;
            if state == reports::State::Running && live.is_none() {
                end_ms = checkpoint;
            }
            let live_ms = live
                .filter(|_| state == reports::State::Running)
                .and_then(|live| live.iter().find(|(running, _)| *running == id))
                .map(|&(_, ms)| ms);
            records.push(reports::Record {
                id,
                start_ms,
                end_ms,
                elapsed_ms: live_ms.unwrap_or(elapsed.max(0) as u64),
                state,
                activity,
                reason,
            });
        }
        Ok((range, records))
    }
}

/// Read one immutable checkpoint snapshot without migrations, recovery writes or UI row limits.
pub fn export_snapshot(path: &Path, request: &reports::Request) -> Result<reports::Report> {
    let connection = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    connection.busy_timeout(Duration::from_millis(250))?;
    if connection.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?
        != migrate::SCHEMA_VERSION
    {
        return Err(reject("errors.unsupported_history_export").into());
    }
    connection.execute_batch("BEGIN")?;
    let _: Option<i64> = connection
        .query_row("SELECT id FROM focus_sessions LIMIT 1", [], |r| r.get(0))
        .optional()?;
    let now = Moment {
        wall_ms: now_ms(),
        mono_ms: 0,
    };
    let store = Store::wrap(connection);
    let titles = store.current_titles()?;
    let (range, records) = store.report_records(request, now, None)?;
    let mut report = reports::compute_all(range, records, now.wall_ms);
    report.use_current_titles(&titles);
    Ok(report)
}
