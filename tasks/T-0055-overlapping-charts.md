# T-0055: Parallel Tracking: Charts With Overlap

Status: done.
Dependencies: T-0054.

## Goal

Draw overlapping intervals readably, and keep the charts in agreement with the covered-time totals of
T-0054.

## Scope

- Timeline: overlapping intervals of a day in separate lanes, with hover and menus still finding the right
  interval; Add on empty space only where the new interval would be allowed.
- By day: the column height is the day's covered time; how project parts are drawn when they add up to more
  is decided here, and recorded in ADR-0045 or a new ADR.
- Weekly rhythm: covered time, so an hour never holds more than an hour.
- Several running intervals on one day.

## Acceptance criteria

- [x] No interval hides another on the timeline, and hover and menus reach each one.
- [x] Chart totals equal the report's covered totals across calendar boundaries.
- [x] Without overlap, every chart looks as before.
- [ ] The real window shows it, with the owner's permission for desktop work. Left for the desktop check
      of T-0056, where the option can first be turned on.
- [x] Formatting, Clippy and all tests pass.

## Decision

The owner chose on 2026-12-04 how By day divides a column where projects overlap: in proportion to each
project's full time. A column stays as tall as the day's covered time, and Alpha and Beta that ran two
hours each, one of them together, draw one and a half hours each in a three-hour column. The single-day
bar shows the same shares. The alternative, drawing each shared moment with the interval that started
first, matched the totals' arithmetic but gave background work the time spent on what was started later.
ADR-0045 records it.

## Result

- `reports::Chart`: each segment has a lane, the lowest one free at its start on its day, decided by real
  time, so intervals that only touch, or that share clock times when daylight saving ends, stay in one lane
  as before. A day has as many lanes as it needs.
- A day's total is its covered time, with the time in parallel beside it. Its parts are each project's own
  time, in which its overlapping tasks count once, finished first and then what running intervals add;
  a day can hold several running parts. `ChartDay::scaled_ends` scales the parts to the total. Review
  time, the weekly rhythm and the series totals count each moment once.
- `charts.rs`: a row of the timeline is as tall as its lanes, hover picks the nearest mark in both
  directions, and a right click on empty space offers a draft only where no interval is, so the draft is
  allowed whatever its activity and whether or not the option is on. By day stacks the scaled parts,
  the day's details and the single-day bar state the time with more than one activity, and the shares
  in the single-day bar are of the parts' full time.

## Checks

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`: 275 library tests
  passed, including:
  - `charts_with_overlap_follow_the_report_and_keep_each_interval_in_a_free_lane`: four overlapping
    activities in three zones with daylight saving changes; day totals, time in parallel and the rhythm
    equal the report, each day and its time in parallel match a brute-force count, project parts and series
    totals are each project's covered time, scaled parts fill the column, an hour of the rhythm never holds
    more than an hour, and segments sharing a lane never overlap;
  - `overlapping_intervals_get_lanes_inside_a_taller_row`;
  - `overlapping_projects_share_their_column_in_proportion_to_their_full_time`, which also draws the
    single-day bar headlessly;
  - the existing chart test now also checks one lane per day and parts that add up to the total without
    overlap.

## Unverified

- The charts in the real window with overlapping history; the option has no control until T-0056.
- The cost of charts for a multi-year period was not measured again; the work per interval is the same as
  before, plus one sort.

## Handoff

T-0056 next: the window, the tray, the setting, languages, the guide and release 0.27.0.
