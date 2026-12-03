//! The clock-injected timer: applies commands and detects clock or heartbeat problems.
use super::{Activity, ActivityKey, ChangeMode, Command, Moment, Result, Snapshot, Store, reject};
use crate::reports;
use rusqlite::params;

/// Saved sessions that reach into a day, read through the end index.
pub(super) const DAILY_ROWS: &str = "SELECT started_ms,ended_ms,elapsed_ms,activity FROM focus_sessions WHERE state='stopped' AND started_ms<?2 AND ended_ms>?1";

/// A running interval: its row, and where it started on both clocks.
#[derive(Clone, Copy, Debug)]
pub(super) struct Running {
    pub(super) id: i64,
    pub(super) start: Moment,
}
pub struct Engine {
    pub(super) store: Store,
    /// Running intervals, oldest first. Without parallel tracking there is at most one.
    pub(super) tracks: Vec<Running>,
    /// Rows that the latest day split closed, each with the row that continues it, so a command
    /// sent with an ID from just before the split still reaches the running interval.
    continued: Vec<(i64, i64)>,
    pub(super) observed: Moment,
    checkpoint_mono: u64,
    pub(super) daily_cache: std::cell::RefCell<Option<DailyTotals>>,
    /// Stored state reused between commands, so idle ticks do not repeat every query.
    stored: std::cell::RefCell<Option<Snapshot>>,
    /// Calendar override for tests; otherwise the current system zone is read when needed.
    pub(super) zone: Option<jiff::tz::TimeZone>,
}
pub(super) struct DailyTotals {
    begin: i64,
    end: i64,
    key: ActivityKey,
    project_ms: u64,
    all_ms: u64,
}
impl Engine {
    pub fn new(store: Store, now: Moment) -> Self {
        Self {
            store,
            tracks: Vec::new(),
            continued: Vec::new(),
            observed: now,
            checkpoint_mono: now.mono_ms,
            daily_cache: std::cell::RefCell::new(None),
            stored: std::cell::RefCell::new(None),
            zone: None,
        }
    }
    pub(super) fn tracking(&self) -> bool {
        !self.tracks.is_empty()
    }
    /// Where the oldest running interval started.
    pub(super) fn started(&self) -> Option<Moment> {
        self.tracks.first().map(|track| track.start)
    }
    fn zone(&self) -> jiff::tz::TimeZone {
        self.zone.clone().unwrap_or_else(jiff::tz::TimeZone::system)
    }
    /// Windows can step a clock back slightly when it synchronizes. While tracking, wall time
    /// then continues from the latest observation by monotonic time, so a saved interval
    /// always spans its elapsed time and the next one cannot overlap it.
    pub(super) fn on_timeline(&self, now: Moment) -> Moment {
        if self.tracks.is_empty() {
            return now;
        }
        let continued = i128::from(self.observed.wall_ms) + i128::from(now.mono_ms)
            - i128::from(self.observed.mono_ms);
        Moment {
            wall_ms: i64::try_from(continued).map_or(now.wall_ms, |wall| now.wall_ms.max(wall)),
            ..now
        }
    }
    pub fn snapshot(&self, now: Moment) -> Result<Snapshot> {
        self.snapshot_in_zone(now, self.zone())
    }
    pub(super) fn snapshot_in_zone(
        &self,
        now: Moment,
        zone: jiff::tz::TimeZone,
    ) -> Result<Snapshot> {
        let now = self.on_timeline(now);
        let mut snapshot = match self.stored.borrow().as_ref() {
            Some(stored) => stored.clone(),
            None => self.store.snapshot()?,
        };
        self.stored
            .borrow_mut()
            .get_or_insert_with(|| snapshot.clone());
        for track in &mut snapshot.tracks {
            if let Some(running) = self.tracks.iter().find(|r| r.id == track.id) {
                track.elapsed_ms = now.mono_ms.saturating_sub(running.start.mono_ms);
            }
        }
        if let Some(newest) = snapshot.tracks.last() {
            snapshot.elapsed_ms = newest.elapsed_ms;
        }
        let daily = (|| -> Result<(u64, u64)> {
            let day = jiff::Timestamp::from_millisecond(now.wall_ms)?
                .to_zoned_datetime(zone.clone())
                .date();
            let begin = day
                .to_zoned_datetime(zone.clone())?
                .start_of_day()?
                .timestamp()
                .as_millisecond();
            let end = day
                .tomorrow()?
                .to_zoned_datetime(zone)?
                .start_of_day()?
                .timestamp()
                .as_millisecond();
            let mut key = snapshot.activity.key();
            key.task = None;
            let mut cache = self.daily_cache.borrow_mut();
            if cache
                .as_ref()
                .is_none_or(|entry| entry.begin != begin || entry.end != end || entry.key != key)
            {
                let mut total = 0u64;
                let mut all = 0u64;
                let mut query = self.store.connection.prepare(DAILY_ROWS)?;
                let rows = query.query_map(params![begin, end], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                })?;
                for row in rows {
                    let (start_ms, end_ms, elapsed, text) = row?;
                    let activity: Activity = serde_json::from_str(&text)?;
                    let matches_project = activity.key().project == key.project;
                    let allocated = reports::allocated(
                        &reports::Record {
                            id: 0,
                            start_ms,
                            end_ms,
                            elapsed_ms: elapsed.max(0) as u64,
                            state: reports::State::Saved,
                            activity,
                            reason: String::new(),
                        },
                        begin,
                        end,
                    );
                    all = all.saturating_add(allocated);
                    if matches_project {
                        total = total.saturating_add(allocated);
                    }
                }
                *cache = Some(DailyTotals {
                    begin,
                    end,
                    key: key.clone(),
                    project_ms: total,
                    all_ms: all,
                });
            }
            let mut total = cache.as_ref().unwrap().project_ms;
            let mut all = cache.as_ref().unwrap().all_ms;
            for track in &snapshot.tracks {
                let Some(running) = self.tracks.iter().find(|r| r.id == track.id) else {
                    continue;
                };
                let live = reports::allocated(
                    &reports::Record {
                        id: 0,
                        start_ms: running.start.wall_ms,
                        end_ms: now.wall_ms,
                        elapsed_ms: track.elapsed_ms,
                        state: reports::State::Running,
                        activity: track.activity.clone(),
                        reason: String::new(),
                    },
                    begin,
                    end,
                );
                if track.activity.key().project == key.project {
                    total = total.saturating_add(live);
                }
                all = all.saturating_add(live);
            }
            Ok((total, all))
        })();
        // A broken historical row must not prevent publishing successful Start/Stop state.
        if let Ok((project, all)) = daily {
            snapshot.daily_project_ms = Some(project);
            snapshot.daily_all_ms = Some(all);
        }
        Ok(snapshot)
    }
    /// Returns true only after a successful explicit exit.
    pub fn apply(&mut self, command: Option<Command>, now: Moment) -> Result<bool> {
        if command
            .as_ref()
            .is_some_and(|c| !matches!(c, Command::Report { .. }))
        {
            self.daily_cache.borrow_mut().take();
            self.stored.borrow_mut().take();
        }
        // A queued lifecycle boundary can predate the last observation, moving both clocks
        // back together, so only divergence between them counts as a clock change.
        let mono_delta = i128::from(now.mono_ms) - i128::from(self.observed.mono_ms);
        let wall_delta = i128::from(now.wall_ms) - i128::from(self.observed.wall_ms);
        if self.tracking() && (mono_delta > 30_000 || (wall_delta - mono_delta).abs() > 5_000) {
            self.store.interrupt("clock_or_heartbeat")?;
            self.tracks.clear();
            self.stored.borrow_mut().take();
        }
        let now = self.on_timeline(now);
        if mono_delta >= 0 {
            self.observed = now;
        }
        let split = self.split_at_day_starts(now);
        // The time of the one running interval; only used without parallel tracking.
        let elapsed = self
            .started()
            .map(|start| now.mono_ms.saturating_sub(start.mono_ms));
        let tick = command.is_none();
        match command {
            Some(Command::SaveInterval(edit)) => self.store.save_interval(&edit, now.wall_ms)?,
            Some(Command::DeleteInterval { id, recorded }) => {
                self.store.delete_interval(id, recorded, now.wall_ms)?;
            }
            Some(Command::Start(activity)) => {
                if self.tracking() && !self.store.parallel()? {
                    return Err(reject("errors.already_running").into());
                }
                self.start(now, &activity, None)?;
            }
            Some(Command::Switch(activity)) => {
                if self.store.parallel()? {
                    return Err(reject("errors.parallel_switch").into());
                }
                let elapsed = elapsed.ok_or_else(|| reject("errors.start_before_switch"))?;
                if self.store.selected()? != activity {
                    self.start(now, &activity, Some(elapsed))?;
                }
            }
            Some(Command::Select(activity)) => {
                if self.tracking() && !self.store.parallel()? {
                    return Err(reject("errors.use_switch").into());
                }
                self.store.select(&activity)?;
            }
            // With parallel tracking, a picker change only chooses the next activity.
            Some(Command::ChangeActivity(activity)) => {
                if let Some(elapsed) = elapsed
                    && !self.store.parallel()?
                {
                    if self.store.selected()? != activity {
                        match self.store.change_mode()? {
                            ChangeMode::NewInterval => self.start(now, &activity, Some(elapsed))?,
                            ChangeMode::EditCurrent => {
                                self.store.check_startable(&activity)?;
                                self.store.reassign(&activity, now.wall_ms, elapsed)?;
                                self.checkpoint_mono = now.mono_ms;
                            }
                        }
                    }
                } else {
                    if self.store.needs_review()? {
                        return Err(reject("errors.review_before_change").into());
                    }
                    self.store.select(&activity)?;
                }
            }
            Some(Command::SetChangeMode(mode)) => {
                self.store.connection.execute(
                    "UPDATE focus_preferences SET split_on_change=?1 WHERE singleton=1",
                    [mode == ChangeMode::NewInterval],
                )?;
            }
            Some(Command::SetSplitOnDay(enabled)) => {
                self.store.connection.execute(
                    "UPDATE focus_preferences SET split_on_day=?1 WHERE singleton=1",
                    [enabled],
                )?;
            }
            Some(Command::SetParallel(enabled)) => {
                if !enabled && self.tracks.len() > 1 {
                    return Err(reject("errors.parallel_tracks_running").into());
                }
                self.store.connection.execute(
                    "UPDATE focus_preferences SET parallel=?1 WHERE singleton=1",
                    [enabled],
                )?;
            }
            Some(Command::AddProjects(titles)) => self.store.add_projects(&titles)?,
            Some(Command::RenameProject { id, title }) => self.store.rename_project(id, &title)?,
            Some(Command::SetProjectArchived { id, archived }) => {
                self.store.set_project_archived(id, archived)?;
            }
            Some(Command::DeleteProject(id)) => self.store.delete_project(id)?,
            Some(Command::AddTasks { project, titles }) => {
                self.store.add_tasks(project, &titles)?;
            }
            Some(Command::SetTaskDone {
                project,
                title,
                done,
            }) => self.store.set_task_done(project, &title, done)?,
            Some(Command::DeleteTask { project, title }) => {
                self.store.delete_task(project, &title)?;
            }
            Some(Command::Stop) => self.stop(now, "stop", false)?,
            Some(Command::StopTrack(id)) => {
                let id = self
                    .continued
                    .iter()
                    .find(|(closed, _)| *closed == id)
                    .map_or(id, |&(_, row)| row);
                let index = self
                    .tracks
                    .iter()
                    .position(|track| track.id == id)
                    .ok_or_else(|| reject("errors.no_session_stop"))?;
                let start = self.tracks[index].start;
                self.store.finish(
                    &[(id, now.wall_ms, now.mono_ms.saturating_sub(start.mono_ms))],
                    "stop",
                )?;
                self.tracks.remove(index);
            }
            Some(Command::Toggle) => {
                if self.tracking() {
                    self.stop(now, "stop", false)?;
                } else {
                    self.start(now, &self.store.selected()?, None)?;
                }
            }
            // A boundary captured just before a queued start still ends that interval.
            Some(Command::Interrupt { reason, .. }) => self.stop(now, reason, true)?,
            Some(Command::AcceptRecovery) => self.store.accept_recovery()?,
            Some(Command::Exit) => {
                self.stop(now, "exit", false)?;
                return Ok(true);
            }
            Some(Command::Report { .. }) | None => {
                if self.tracking() && now.mono_ms.saturating_sub(self.checkpoint_mono) >= 10_000 {
                    let parts: Vec<_> = self
                        .tracks
                        .iter()
                        .map(|track| (track.id, now.mono_ms.saturating_sub(track.start.mono_ms)))
                        .collect();
                    self.store.checkpoint(now.wall_ms, &parts)?;
                    self.checkpoint_mono = now.mono_ms;
                }
            }
        }
        // A failed split retries on each tick, where it is reported after checkpointing.
        // Commands and reports proceed regardless: reports clip unsplit intervals correctly.
        if tick {
            split?;
        }
        Ok(false)
    }
    /// While enabled, intervals never span a local day start. Each passed start closes every
    /// running interval that began before it and continues each from that boundary, in one
    /// transaction. Monotonic elapsed time is divided rather than recalculated, so the parts
    /// always add up to the same duration. Recovery cases such as long gaps were already
    /// interrupted before reaching this point.
    fn split_at_day_starts(&mut self, now: Moment) -> Result<()> {
        let zone = self.zone();
        let passed = |start: Moment| {
            reports::next_day_start(start.wall_ms, &zone).filter(|&day| day < now.wall_ms)
        };
        // Every interval that began before the earliest passed day start crosses that start.
        let next = |tracks: &[Running]| tracks.iter().filter_map(|t| passed(t.start)).min();
        if next(&self.tracks).is_none() || !self.store.split_on_day()? {
            return Ok(());
        }
        self.continued.clear();
        while let Some(boundary) = next(&self.tracks) {
            let behind = (now.wall_ms - boundary) as u64;
            let at = now.mono_ms.saturating_sub(behind);
            let crossing: Vec<(usize, u64)> = self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, track)| track.start.wall_ms < boundary)
                .map(|(index, track)| (index, at.max(track.start.mono_ms)))
                .collect();
            let parts: Vec<_> = crossing
                .iter()
                .map(|&(index, mono_ms)| {
                    let track = self.tracks[index];
                    (
                        track.id,
                        mono_ms - track.start.mono_ms,
                        now.mono_ms.saturating_sub(mono_ms),
                    )
                })
                .collect();
            let continued = self.store.split_day(boundary, now.wall_ms, &parts)?;
            for (&(index, mono_ms), id) in crossing.iter().zip(continued) {
                let closed = self.tracks[index].id;
                // Several passed day starts chain: the first row maps to the newest one.
                for entry in &mut self.continued {
                    if entry.1 == closed {
                        entry.1 = id;
                    }
                }
                self.continued.push((closed, id));
                self.tracks[index] = Running {
                    id,
                    start: Moment {
                        wall_ms: boundary,
                        mono_ms,
                    },
                };
            }
            self.checkpoint_mono = now.mono_ms;
            self.daily_cache.borrow_mut().take();
            self.stored.borrow_mut().take();
        }
        Ok(())
    }
    fn start(&mut self, now: Moment, activity: &Activity, switching: Option<u64>) -> Result<()> {
        self.store.check_startable(activity)?;
        let id = self.store.begin(now.wall_ms, activity, switching)?;
        if switching.is_some() {
            self.tracks.clear();
        }
        // A new row is durable from its start; the others keep their checkpoint cadence.
        if self.tracks.is_empty() {
            self.checkpoint_mono = now.mono_ms;
        }
        self.tracks.push(Running { id, start: now });
        Ok(())
    }
    /// Stop every running interval at one boundary, in one transaction. `at_least_start` keeps a
    /// boundary captured before an interval's start from ending it before it began.
    fn stop(&mut self, now: Moment, reason: &str, at_least_start: bool) -> Result<()> {
        let stops: Vec<_> = self
            .tracks
            .iter()
            .map(|track| {
                let end = if at_least_start {
                    now.wall_ms.max(track.start.wall_ms)
                } else {
                    now.wall_ms
                };
                (
                    track.id,
                    end,
                    now.mono_ms.saturating_sub(track.start.mono_ms),
                )
            })
            .collect();
        if stops.is_empty() {
            return Ok(());
        }
        self.store.finish(&stops, reason)?;
        self.tracks.clear();
        Ok(())
    }
}
