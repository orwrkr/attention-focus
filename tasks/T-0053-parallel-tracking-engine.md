# T-0053: Parallel Tracking: Storage and Engine

Status: done.
Dependencies: ADR-0045.

## Goal

Let the history and the engine hold several running intervals at once, as ADR-0045 decides, while a
profile with the option off behaves exactly as before.

## Scope

- Schema six: the Parallel tracking preference in `focus_preferences`, off by default, and one running
  row per project and task pair in place of the index that admits one running row. Backup first and one
  transaction, with upgrades tested from every older schema.
- The engine keeps a start moment for each running interval. With the option on, Start adds the selected
  activity, a command stops one interval, and another stops all. Toggle stops all, or starts the selected
  activity when none runs. Switch and the change modes apply only with the option off.
- Checkpoints, the day split, interruptions, Exit and crash recovery act on every running interval at one
  boundary, in one transaction, each with its own elapsed time.
- The option cannot be turned off while more than one interval runs.
- Manual intervals: with the option on, only an overlap with the same activity is refused.
- The snapshot carries the running intervals. The interface keeps working with the option off; showing
  several tracks is T-0056.
- `docs/ARCHITECTURE.md`: timer semantics and persistence model.

Out of scope: covered-time totals (T-0054), charts (T-0055), the window, tray, setting control, languages
and guide (T-0056), and a release.

## Plan

1. Schema six and its upgrade tests.
2. Running intervals in the store and the engine, with the option off first, so every existing test
   still passes unchanged.
3. The commands and shared events with the option on, and the history correction rule.
4. The snapshot, and the smallest interface adaptation that keeps the window working.

## Acceptance criteria

- [x] With the option off, existing tests pass without changing what they assert.
- [x] With it on, three activities run at once; stopping one leaves the others with their own elapsed
      time, and checkpoints keep each one's time.
- [x] A day start, a lock, a clock or heartbeat problem, Exit and crash recovery end or split every running
      interval at the same boundary, in one transaction.
- [x] The same project and task cannot run twice, in the engine and through the database index.
- [x] A manual interval may overlap another activity only with the option on, and never the same one.
- [x] Turning the option off is refused while more than one interval runs.
- [x] Upgrades from every older schema reach six with a backup, and history is unchanged.
- [x] Formatting, Clippy and all tests pass.

## Result

- Schema six (`src/tracking/migrate.rs`) adds `focus_preferences.parallel`, off, and replaces
  `one_running` with `one_running_activity`, a unique index on the quoted project ID and task of
  running rows. The store still starts nothing while a row runs when the option is off, so the old
  guarantee holds there.
- The engine keeps a start for each running interval (`Running` in `src/tracking/engine.rs`). New
  commands: `StopTrack(id)` and `SetParallel`. `Stop`, `Toggle`, `Exit`, interruptions, checkpoints
  and the day split act on every running interval; the store's `finish`, `checkpoint` and
  `split_day` take one part per interval inside one transaction.
- With the option on, `Select` and `ChangeActivity` only save the next activity, and `Switch` is
  refused. Renaming a project retitles every running interval of it.
- Manual intervals: with the option on, the overlap check only looks at the same project and task,
  and also applies when an edit gives an interval another project or task (ADR-0045 updated).
- A new start no longer delays the checkpoint of intervals already running, and a stop sent with
  an ID from just before a day split still reaches the interval's continuation.
- The snapshot has `tracks` and `parallel`; `running`, `active_start_ms` and `elapsed_ms` keep their
  meaning without the option. Reports take each running interval's live time by ID.
- Three new error texts in every language: `errors.activity_running`, `errors.parallel_switch`,
  `errors.parallel_tracks_running`.
- `docs/ARCHITECTURE.md`: persistence model, schema six and the timer table.

## Checks

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`: 266 library tests
  passed, 13 of them new in `src/tracking/tests/parallel.rs`.
- Existing tests changed only where the interface changed or the newest schema is named: the report
  helper now passes live time by interval (`ReportOne`), `engine.started` became `engine.started()`,
  "reaches five" became the current schema version, and the schema four fixture also removes what
  schema six adds (`SCHEMA_FIVE`), so it is a real schema four database.
- An independent review of the diff (a Sonnet subagent, given the ADR and the rules, not this
  card's conclusions) found no correctness bug; its two minor notes, the delayed checkpoint and the
  stale ID after a split, are fixed above and tested.
- The schema six SQL, applied with Python's SQLite 3.50.4 to a copy of the Development history (98
  sessions, schema five), upgraded it and passed `PRAGMA integrity_check`. Only counts were printed.

## Unverified

- The real application has not opened the Development history at schema six; the window shows
  nothing new yet.
- With the option on, Today and report totals still add overlapping time twice (T-0054), and the
  interface shows one activity (T-0056). The option has no control yet, so it stays off.

## Handoff

Next step: T-0054, covered-time totals in reports, exports and Today.
