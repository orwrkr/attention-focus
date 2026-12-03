# T-0054: Parallel Tracking: Covered-Time Totals

Status: backlog.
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

- [ ] Without overlap, every total equals the plain sum, and existing report tests pass unchanged.
- [ ] With overlap, covered totals add up exactly across adjacent minute ranges, days and calendar
      boundaries, and never exceed the wall-clock span of the range.
- [ ] Task rows show full time; the project, day and period totals show covered time; the time in parallel
      is stated.
- [ ] Today agrees with a report of the same day.
- [ ] Formatting, Clippy and all tests pass.

## Checks

Not started.

## Handoff

Waits for T-0053.
