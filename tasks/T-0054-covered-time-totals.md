# T-0054: Parallel Tracking: Covered-Time Totals

Status: done.
Dependencies: T-0053.

## Goal

Make every total over several activities count each moment once, as ADR-0045 decides, while each
activity keeps its full time.

## Scope

- Reports: task rows keep full time; project rows, day totals and the period total become covered time.
  A shared moment comes from the interval that started first, then the lower ID. The report also states
  the time with more than one activity running.
- Today counters in the engine: the day total and the project total as covered time.
- Exports: one row per interval as before; Markdown totals and the CSV summary follow the report, with the
  time in parallel. Export text stays English.
- History without overlap keeps exactly its current totals.

## Acceptance criteria

- [x] Without overlap, every total equals the plain sum, and existing report tests pass unchanged.
      Two tests changed because their data overlapped by accident of construction; see Result.
- [x] With overlap, covered totals add up exactly across adjacent minute ranges, days and calendar
      boundaries, and never exceed the wall-clock span of the range.
- [x] Task rows show full time; the project, day and period totals show covered time; the time in parallel
      is stated.
- [x] Today agrees with a report of the same day.
- [x] Formatting, Clippy and all tests pass.

## Result

- `reports::pieces` divides covered time into pieces, each carried by one interval: the lowest key among
  the intervals covering that moment. Each piece takes its time from the carrier's recorded elapsed
  time with the existing cumulative rounding, so totals stay additive. Totals rank saved intervals before
  running ones, then the earlier start, then the lower ID: Saved focus is exactly what saved intervals
  cover, and Running now is what running intervals add to it. Needs review is counted the same way on its
  own. ADR-0045 now says so.
- The report gains `parallel_ms`, the part of the total with more than one interval running. The window
  shows it under Running now, with an info mark, only when it is above zero; the new text is in every
  language. Task rows keep full time, and project rows are each project's covered time.
- Today in the engine reads the day's saved rows once and adds the running tracks, counting each moment
  once like a report of the day. The cached rows no longer depend on the selected project.
- The all-time total in the snapshot counts each moment once. Rows without a valid interval keep counting
  their recorded time, as before. It is computed in Rust in the same single pass over the history.
- Markdown exports add a sentence with the time in parallel only when there is some, so exports without
  overlap keep their text. CSV gains the column `More than one activity ms` after the other summary
  columns, which moves the session columns one place to the right.
- Two older tests used overlapping intervals without meaning to: the report test of separate review and
  live time now places its third interval after the second, and the long-period day test now compares each
  day with covered time, which it now exercises across daylight saving changes. The T-0053 test of live
  time per track now expects the covered total.

## Checks

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`: 272 library tests
  passed, including:
  - `pieces_carry_each_shared_moment_by_the_lowest_key`;
  - `overlapping_totals_count_each_moment_once_and_add_up_across_calendar_boundaries`: four activities
    overlapping one another in five zones with daylight saving changes, a skipped date and a half-hour
    shift; days, single-day reports and random adjacent minute windows add up to the total; with
    recorded time equal to the wall span, every total, each day and the time in parallel match a brute-force
    count and never exceed the range;
  - `a_running_interval_adds_to_saved_time_only_what_it_does_not_share`;
  - `today_and_the_all_time_total_count_each_moment_once_like_a_report` (engine and store);
  - `exports_state_the_time_with_more_than_one_activity`.
- `examples/history_scaling.rs` at 10 years x 50 sessions a day (182,500), committed version and then this
  change on the same machine, median milliseconds: start 146 -> 156, stop 92 -> 92, whole-period export
  664 -> 723. These differences are within the run-to-run variation noted in T-0046.

## Unverified

- The report window with overlapping history, which needs the option's control from T-0056 and the
  owner's permission for desktop work.
- Charts still add overlapping time; T-0055 makes them follow these totals.

## Handoff

T-0055 next. T-0056 should revise the Running now hint for several tracks.
