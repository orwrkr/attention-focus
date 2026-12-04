//! Parallel tracking (ADR-0045): several running intervals, one per project and task pair.
use super::*;
use rusqlite::params;

/// A session's activity title, state, end, elapsed time and end reason.
type Session = (String, String, Option<i64>, i64, Option<String>);

/// Every session, oldest first.
fn sessions(engine: &Engine) -> Vec<Session> {
    engine
        .store
        .connection
        .prepare(
            "SELECT activity,state,ended_ms,elapsed_ms,end_reason FROM focus_sessions ORDER BY id",
        )
        .unwrap()
        .query_map([], |r| {
            let activity: String = r.get(0)?;
            let activity: Activity = serde_json::from_str(&activity).unwrap();
            Ok((
                activity.label().to_owned(),
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
            ))
        })
        .unwrap()
        .map(|r| r.unwrap())
        .collect()
}
fn parallel_engine(dir: &Path) -> Engine {
    let mut engine = engine(dir);
    engine
        .apply(Some(Command::SetParallel(true)), at(0))
        .unwrap();
    engine
}
fn start(engine: &mut Engine, title: &str, now: Moment) {
    engine
        .apply(Some(Command::Start(activity(title))), now)
        .unwrap();
}
fn titles(state: &Snapshot) -> Vec<String> {
    state
        .tracks
        .iter()
        .map(|track| track.activity.label().to_owned())
        .collect()
}
fn error(result: Result<bool>, key: &'static str) {
    assert_eq!(
        result.unwrap_err().to_string(),
        crate::i18n::message(key, &[])
    );
}

#[test]
fn the_option_is_off_by_default_and_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = engine(dir.path());
    assert!(!engine.snapshot(at(0)).unwrap().parallel);
    start(&mut engine, "First", at(0));
    error(
        engine.apply(Some(Command::Start(activity("Second"))), at(1)),
        "errors.already_running",
    );
    engine.apply(Some(Command::Stop), at(2)).unwrap();
    engine
        .apply(Some(Command::SetParallel(true)), at(3))
        .unwrap();
    drop(engine);
    let engine = super::engine(dir.path());
    assert!(engine.snapshot(at(4)).unwrap().parallel);
}

#[test]
fn tracks_start_and_stop_on_their_own_and_keep_their_own_time() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = parallel_engine(dir.path());
    start(&mut engine, "First", at(0));
    start(&mut engine, "Second", at(1_000));
    start(&mut engine, "Third", at(2_500));
    let state = engine.snapshot(at(3_000)).unwrap();
    assert_eq!(titles(&state), ["First", "Second", "Third"]);
    assert_eq!(
        state
            .tracks
            .iter()
            .map(|t| t.elapsed_ms)
            .collect::<Vec<_>>(),
        [3_000, 2_000, 500]
    );
    assert_eq!(state.active_start_ms, Some(at(0).wall_ms));
    assert_eq!(state.elapsed_ms, 500, "the newest track");
    assert_eq!(
        state.activity,
        activity("Third"),
        "the last start is selected"
    );
    error(
        engine.apply(Some(Command::Start(activity("Second"))), at(3_500)),
        "errors.activity_running",
    );
    // Later starts do not delay the checkpoint, which records each track's own time.
    for second in 4..=13 {
        engine.apply(None, at(second * 1_000)).unwrap();
    }
    let stored: Vec<i64> = sessions(&engine).iter().map(|s| s.3).collect();
    assert_eq!(stored, [10_000, 9_000, 7_500]);
    let second = state.tracks[1].id;
    engine
        .apply(Some(Command::StopTrack(second)), at(14_000))
        .unwrap();
    error(
        engine.apply(Some(Command::StopTrack(second)), at(14_500)),
        "errors.no_session_stop",
    );
    let state = engine.snapshot(at(14_500)).unwrap();
    assert_eq!(titles(&state), ["First", "Third"]);
    assert_eq!(state.completed, 1);
    assert_eq!(state.total_ms, 13_000);
    for second in 15..=20 {
        engine.apply(None, at(second * 1_000)).unwrap();
    }
    engine.apply(Some(Command::Stop), at(20_000)).unwrap();
    let end = Some(at(20_000).wall_ms);
    let stop = Some("stop".to_owned());
    assert_eq!(
        sessions(&engine),
        [
            ("First".into(), "stopped".into(), end, 20_000, stop.clone()),
            (
                "Second".into(),
                "stopped".into(),
                Some(at(14_000).wall_ms),
                13_000,
                stop.clone()
            ),
            ("Third".into(), "stopped".into(), end, 17_500, stop),
        ]
    );
    assert!(!engine.snapshot(at(20_000)).unwrap().running);
}

#[test]
fn toggle_stops_every_track_or_starts_the_selection() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = parallel_engine(dir.path());
    start(&mut engine, "First", at(0));
    start(&mut engine, "Second", at(1_000));
    engine.apply(Some(Command::Toggle), at(2_000)).unwrap();
    assert!(!engine.snapshot(at(2_000)).unwrap().running);
    assert_eq!(engine.snapshot(at(2_000)).unwrap().completed, 2);
    engine.apply(Some(Command::Toggle), at(3_000)).unwrap();
    assert_eq!(titles(&engine.snapshot(at(3_000)).unwrap()), ["Second"]);
}

#[test]
fn the_picker_only_selects_and_the_option_stays_on_while_tracks_run() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = parallel_engine(dir.path());
    start(&mut engine, "First", at(0));
    start(&mut engine, "Second", at(1_000));
    engine
        .apply(Some(Command::ChangeActivity(activity("Third"))), at(2_000))
        .unwrap();
    engine
        .apply(Some(Command::Select(activity("Fourth"))), at(2_500))
        .unwrap();
    let state = engine.snapshot(at(3_000)).unwrap();
    assert_eq!(titles(&state), ["First", "Second"]);
    assert_eq!(state.activity, activity("Fourth"));
    error(
        engine.apply(Some(Command::Switch(activity("Fifth"))), at(3_000)),
        "errors.parallel_switch",
    );
    error(
        engine.apply(Some(Command::SetParallel(false)), at(3_000)),
        "errors.parallel_tracks_running",
    );
    assert!(engine.snapshot(at(3_000)).unwrap().parallel);
    let first = engine.snapshot(at(3_000)).unwrap().tracks[0].id;
    engine
        .apply(Some(Command::StopTrack(first)), at(4_000))
        .unwrap();
    engine
        .apply(Some(Command::SetParallel(false)), at(4_000))
        .unwrap();
    // One interval keeps running, and the usual rules apply to it again.
    error(
        engine.apply(Some(Command::Start(activity("Sixth"))), at(5_000)),
        "errors.already_running",
    );
    engine
        .apply(Some(Command::Switch(activity("Sixth"))), at(6_000))
        .unwrap();
    assert_eq!(titles(&engine.snapshot(at(6_000)).unwrap()), ["Sixth"]);
    assert_eq!(sessions(&engine)[1].4.as_deref(), Some("switch"));
}

#[test]
fn a_day_start_splits_every_track_at_one_boundary_with_divided_time() {
    let dir = tempfile::tempdir().unwrap();
    let midnight = instant("2026-10-27T00:00:00Z");
    let start_ms = midnight - 60_000;
    let clock = Clock {
        anchor_ms: start_ms,
    };
    let mut engine = clocked_engine(dir.path(), clock, "UTC");
    engine
        .apply(Some(Command::SetParallel(true)), clock.moment(start_ms))
        .unwrap();
    start(&mut engine, "First", clock.moment(start_ms));
    for second in 1..=30 {
        engine
            .apply(None, clock.moment(start_ms + second * 1_000))
            .unwrap();
    }
    start(&mut engine, "Second", clock.moment(midnight - 30_000));
    for second in 31..=60 {
        engine
            .apply(None, clock.moment(start_ms + second * 1_000))
            .unwrap();
    }
    let before = engine.snapshot(clock.moment(midnight)).unwrap();
    engine.apply(None, clock.moment(midnight + 700)).unwrap();
    let day = Some("day_boundary".to_owned());
    assert_eq!(
        sessions(&engine),
        [
            (
                "First".into(),
                "stopped".into(),
                Some(midnight),
                60_000,
                day.clone()
            ),
            (
                "Second".into(),
                "stopped".into(),
                Some(midnight),
                30_000,
                day
            ),
            ("First".into(), "running".into(), None, 700, None),
            ("Second".into(), "running".into(), None, 700, None),
        ]
    );
    let state = engine.snapshot(clock.moment(midnight + 1_000)).unwrap();
    assert_eq!(titles(&state), ["First", "Second"]);
    assert!(state.tracks.iter().all(|t| t.start_ms == midnight));
    assert!(state.tracks.iter().all(|t| t.elapsed_ms == 1_000));
    // The continuations stop on their own, even when the window still shows the IDs from
    // before the split.
    assert_ne!(before.tracks[1].id, state.tracks[1].id);
    engine
        .apply(
            Some(Command::StopTrack(before.tracks[1].id)),
            clock.moment(midnight + 2_000),
        )
        .unwrap();
    assert_eq!(
        titles(&engine.snapshot(clock.moment(midnight + 2_000)).unwrap()),
        ["First"]
    );
}

#[test]
fn a_day_start_splits_only_the_tracks_that_cross_it() {
    let dir = tempfile::tempdir().unwrap();
    let midnight = instant("2026-10-27T00:00:00Z");
    let start_ms = midnight - 10_000;
    let clock = Clock {
        anchor_ms: start_ms,
    };
    let mut engine = clocked_engine(dir.path(), clock, "UTC");
    engine
        .apply(Some(Command::SetParallel(true)), clock.moment(start_ms))
        .unwrap();
    start(&mut engine, "Before", clock.moment(start_ms));
    // A track that starts after the boundary, in the same command that first passes it.
    engine
        .apply(
            Some(Command::Start(activity("After"))),
            clock.moment(midnight + 500),
        )
        .unwrap();
    let rows = sessions(&engine);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].2, Some(midnight));
    assert_eq!(rows[0].3, 10_000);
    assert_eq!(rows[1].0, "Before");
    assert_eq!(rows[2].0, "After");
    let state = engine.snapshot(clock.moment(midnight + 500)).unwrap();
    assert_eq!(
        state.tracks.iter().map(|t| t.start_ms).collect::<Vec<_>>(),
        [midnight, midnight + 500]
    );
}

#[test]
fn interruptions_exit_and_crash_end_every_track_together() {
    for reason in ["lock", "suspend"] {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = parallel_engine(dir.path());
        start(&mut engine, "First", at(0));
        start(&mut engine, "Second", at(1_000));
        engine
            .apply(
                Some(Command::Interrupt {
                    reason,
                    boundary: None,
                    done: None,
                }),
                at(3_000),
            )
            .unwrap();
        let rows = sessions(&engine);
        assert!(rows.iter().all(|r| r.1 == "stopped"
            && r.2 == Some(at(3_000).wall_ms)
            && r.4.as_deref() == Some(reason)));
        assert_eq!(rows.iter().map(|r| r.3).collect::<Vec<_>>(), [3_000, 2_000]);
        assert!(!engine.snapshot(at(4_000)).unwrap().running);
    }
    // A missed heartbeat ends every track at its last checkpoint, for review.
    let dir = tempfile::tempdir().unwrap();
    let mut engine = parallel_engine(dir.path());
    start(&mut engine, "First", at(0));
    start(&mut engine, "Second", at(1_000));
    engine.apply(None, at(6_000)).unwrap();
    engine.apply(None, at(11_000)).unwrap();
    engine.apply(None, at(50_000)).unwrap();
    let rows = sessions(&engine);
    assert!(rows.iter().all(|r| r.1 == "interrupted"
        && r.2 == Some(at(11_000).wall_ms)
        && r.4.as_deref() == Some("clock_or_heartbeat")));
    let state = engine.snapshot(at(50_000)).unwrap();
    assert!(state.needs_review && !state.running);
    error(
        engine.apply(Some(Command::Start(activity("Third"))), at(50_000)),
        "errors.review_before_start",
    );
    // Exit stops every track, and a crash leaves every one for review.
    for crash in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = parallel_engine(dir.path());
        start(&mut engine, "First", at(0));
        start(&mut engine, "Second", at(1_000));
        engine.apply(None, at(6_000)).unwrap();
        engine.apply(None, at(11_000)).unwrap();
        if !crash {
            assert!(engine.apply(Some(Command::Exit), at(12_000)).unwrap());
        }
        drop(engine);
        let engine = super::engine(dir.path());
        let rows = sessions(&engine);
        let expected = if crash {
            ("interrupted", at(11_000).wall_ms, "crash")
        } else {
            ("stopped", at(12_000).wall_ms, "exit")
        };
        assert!(rows.iter().all(|r| r.1 == expected.0
            && r.2 == Some(expected.1)
            && r.4.as_deref() == Some(expected.2)));
    }
}

#[test]
fn the_database_admits_one_running_row_per_activity() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = parallel_engine(dir.path());
    start(&mut engine, "First", at(0));
    let insert = |activity: &Activity| {
        engine.store.connection.execute(
            "INSERT INTO focus_sessions(started_ms,checkpoint_ms,state,activity) VALUES(?1,?1,'running',?2)",
            params![at(1).wall_ms, serde_json::to_string(activity).unwrap()],
        )
    };
    assert!(insert(&activity("First")).is_err());
    let mut other_task = activity("First");
    other_task.project.as_mut().unwrap().task = Some("Review".into());
    insert(&other_task).unwrap();
    let mut no_task = activity("First");
    no_task.project.as_mut().unwrap().task = None;
    insert(&no_task).unwrap();
    assert!(insert(&no_task).is_err());
    // A task literally named "null" is still a different task.
    let mut named_null = activity("First");
    named_null.project.as_mut().unwrap().task = Some("null".into());
    insert(&named_null).unwrap();
    insert(&Activity::default()).unwrap();
    assert!(insert(&Activity::default()).is_err());
}

#[test]
fn renaming_a_project_retitles_each_of_its_running_tracks() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = parallel_engine(dir.path());
    add(&mut engine, &["Example"]).unwrap();
    let id = project_id(&engine, "Example");
    engine
        .apply(
            Some(Command::AddTasks {
                project: id,
                titles: vec!["One".into(), "Two".into()],
            }),
            at(0),
        )
        .unwrap();
    for task in ["One", "Two"] {
        engine
            .apply(
                Some(Command::Start(chosen(&engine, "Example", Some(task)))),
                at(1_000),
            )
            .unwrap();
    }
    engine
        .apply(
            Some(Command::RenameProject {
                id,
                title: "Renamed".into(),
            }),
            at(2_000),
        )
        .unwrap();
    let state = engine.snapshot(at(2_000)).unwrap();
    assert_eq!(titles(&state), ["Renamed", "Renamed"]);
}

#[test]
fn manual_intervals_overlap_only_other_activities_and_only_with_the_option() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = engine(dir.path());
    add(&mut engine, &["Alpha", "Beta"]).unwrap();
    let alpha = chosen(&engine, "Alpha", None);
    let beta = chosen(&engine, "Beta", None);
    let save =
        |engine: &mut Engine, id: Option<i64>, recorded, start: i64, end: i64, a: &Activity| {
            engine.apply(
                Some(Command::SaveInterval(IntervalEdit {
                    id,
                    recorded,
                    start_ms: start,
                    end_ms: end,
                    activity: a.clone(),
                    timezone: "UTC".into(),
                })),
                at(100_000),
            )
        };
    let base = at(0).wall_ms;
    save(&mut engine, None, None, base + 1_000, base + 5_000, &alpha).unwrap();
    assert!(save(&mut engine, None, None, base + 3_000, base + 8_000, &beta).is_err());
    engine
        .apply(Some(Command::SetParallel(true)), at(100_000))
        .unwrap();
    save(&mut engine, None, None, base + 3_000, base + 8_000, &beta).unwrap();
    let same = save(&mut engine, None, None, base + 4_000, base + 6_000, &alpha);
    assert!(same.unwrap_err().to_string().contains("overlap"));
    // Changing only the activity may not make an activity overlap itself either.
    let beta_id: i64 = engine
        .store
        .connection
        .query_row("SELECT MAX(id) FROM focus_sessions", [], |r| r.get(0))
        .unwrap();
    let recorded = Some((base + 3_000, base + 8_000));
    assert!(
        save(
            &mut engine,
            Some(beta_id),
            recorded,
            base + 3_000,
            base + 8_000,
            &alpha
        )
        .is_err()
    );
    let mut noted = beta.clone();
    noted.note = "Changed note".into();
    save(
        &mut engine,
        Some(beta_id),
        recorded,
        base + 3_000,
        base + 8_000,
        &noted,
    )
    .unwrap();
    // Touching is still allowed, and so is unassigned focus beside a project.
    save(&mut engine, None, None, base + 5_000, base + 6_000, &alpha).unwrap();
    save(
        &mut engine,
        None,
        None,
        base + 2_000,
        base + 4_000,
        &Activity::default(),
    )
    .unwrap();
    assert!(
        save(
            &mut engine,
            None,
            None,
            base + 3_500,
            base + 4_500,
            &Activity::default()
        )
        .is_err()
    );
}

#[test]
fn reports_give_each_running_track_its_own_live_time() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = parallel_engine(dir.path());
    start(&mut engine, "First", at(0));
    start(&mut engine, "Second", at(1_000));
    let state = engine.snapshot(at(3_000)).unwrap();
    let live: Vec<_> = state.tracks.iter().map(|t| (t.id, t.elapsed_ms)).collect();
    let request = whole_day("1970-01-01", "UTC");
    let report = engine.store.report(&request, at(3_000), &live).unwrap();
    // The total counts the shared two seconds once; each track keeps its own time.
    assert_eq!((report.running_ms, report.parallel_ms), (3_000, 2_000));
    let records: Vec<u64> = report.history.iter().map(|h| h.record.elapsed_ms).collect();
    assert_eq!(records, [2_000, 3_000], "newest first");
}

#[test]
fn schema_five_upgrade_backs_up_keeps_history_and_is_atomic_on_failure() {
    for fail in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("focus.sqlite3");
        let mut engine = engine(dir.path());
        start(&mut engine, "First", at(0));
        engine.apply(Some(Command::Stop), at(4_000)).unwrap();
        start(&mut engine, "Second", at(5_000));
        engine.apply(None, at(10_000)).unwrap();
        let store = engine.store;
        store.connection.execute_batch(SCHEMA_FIVE).unwrap();
        if fail {
            store
                .connection
                .execute_batch("CREATE TABLE one_running_activity(conflict TEXT);")
                .unwrap();
        }
        let history = |connection: &Connection| {
            stored_text(
                connection,
                "SELECT json_object('id',id,'start',started_ms,'end',ended_ms,'checkpoint',checkpoint_ms,'elapsed',elapsed_ms,'state',state,'activity',activity,'reason',end_reason) FROM focus_sessions ORDER BY id",
            )
        };
        let before = history(&store.connection);
        drop(store);
        let version = |connection: &Connection| {
            connection
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap()
        };
        let indexes = |connection: &Connection| {
            stored_text(
                connection,
                "SELECT name FROM sqlite_master WHERE type='index' AND tbl_name='focus_sessions' AND name LIKE 'one_running%' ORDER BY name",
            )
        };
        if fail {
            assert!(Store::open(&path).is_err());
            let connection = Connection::open(&path).unwrap();
            assert_eq!(version(&connection), 5);
            assert_eq!(history(&connection), before);
            assert_eq!(indexes(&connection), ["one_running"]);
        } else {
            let store = Store::open(&path).unwrap();
            assert_eq!(version(&store.connection), SCHEMA_VERSION);
            assert_eq!(indexes(&store.connection), ["one_running_activity"]);
            let state = store.snapshot().unwrap();
            assert!(!state.parallel);
            assert!(state.needs_review, "the running row was left by a crash");
            // Only the running row changes, and only as crash recovery does.
            let after = history(&store.connection);
            assert_eq!(after[0], before[0]);
            assert!(after[1].contains("\"state\":\"interrupted\""));
            assert!(after[1].contains("\"reason\":\"crash\""));
        }
        // Only this upgrade makes a backup; opening it later adds its own log files.
        assert_eq!(backup_files(dir.path(), "focus-before-").len(), 1);
        let backups = backup_files(dir.path(), "focus-before-v6-");
        assert_eq!(backups.len(), 1);
        let backup = Connection::open(&backups[0]).unwrap();
        assert_eq!(version(&backup), 5);
        assert_eq!(history(&backup), before);
    }
}

#[test]
fn today_and_the_all_time_total_count_each_moment_once_like_a_report() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = parallel_engine(dir.path());
    let task = |name: &str| {
        let mut alpha = activity("Alpha");
        alpha.project.as_mut().unwrap().task = Some(name.into());
        alpha
    };
    let utc = || jiff::tz::TimeZone::UTC;
    engine
        .apply(Some(Command::Start(task("One"))), at(0))
        .unwrap();
    engine
        .apply(Some(Command::Start(task("Two"))), at(2_000))
        .unwrap();
    start(&mut engine, "Beta", at(3_000));
    let one = engine.snapshot_in_zone(at(4_000), utc()).unwrap().tracks[0].id;
    engine
        .apply(Some(Command::StopTrack(one)), at(5_000))
        .unwrap();
    // Alpha One saved over [0, 5 s); Alpha Two from 2 s and Beta from 3 s still run.
    let request = whole_day("1970-01-01", "UTC");
    let state = engine.snapshot_in_zone(at(8_000), utc()).unwrap();
    assert_eq!(state.activity.label(), "Beta");
    let live: Vec<_> = state.tracks.iter().map(|t| (t.id, t.elapsed_ms)).collect();
    let report = engine.store.report(&request, at(8_000), &live).unwrap();
    assert_eq!(
        (state.daily_all_ms, state.daily_project_ms),
        (Some(8_000), Some(5_000))
    );
    assert_eq!(
        Some(report.saved_ms + report.running_ms),
        state.daily_all_ms,
        "Today agrees with a report of the day"
    );
    assert_eq!(report.parallel_ms, 6_000, "two or more run from 2 s to 8 s");
    engine.apply(Some(Command::Stop), at(10_000)).unwrap();
    let state = engine.snapshot_in_zone(at(10_000), utc()).unwrap();
    let report = engine.store.report(&request, at(10_000), &[]).unwrap();
    // Each task keeps its full time, while every total counts the shared time once.
    let mut tasks: Vec<_> = report
        .groups
        .iter()
        .map(|g| (g.task.clone().unwrap_or_default(), g.saved_ms))
        .collect();
    tasks.sort();
    assert_eq!(
        tasks,
        [
            ("Draft \u{1f331}".to_owned(), 7_000),
            ("One".to_owned(), 5_000),
            ("Two".to_owned(), 8_000)
        ]
    );
    let mut projects: Vec<_> = report.projects.iter().map(|g| g.saved_ms).collect();
    projects.sort();
    assert_eq!(projects, [7_000, 10_000]);
    assert_eq!((report.saved_ms, report.parallel_ms), (10_000, 8_000));
    assert_eq!(
        state.total_ms, 10_000,
        "the all-time total counts each moment once"
    );
    assert_eq!(
        (state.daily_all_ms, state.daily_project_ms),
        (Some(10_000), Some(7_000))
    );
}
