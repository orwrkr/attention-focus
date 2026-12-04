# T-0055: Parallel Tracking: Charts With Overlap

Status: ready.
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

- [ ] No interval hides another on the timeline, and hover and menus reach each one.
- [ ] Chart totals equal the report's covered totals across calendar boundaries.
- [ ] Without overlap, every chart looks as before.
- [ ] The real window shows it, with the owner's permission for desktop work.
- [ ] Formatting, Clippy and all tests pass.

## Checks

Not started.

## Handoff

T-0054 is done: `reports::pieces` gives the covered pieces and their carriers, and the report's day and
period totals use them. `ChartDay::total_ms` and the chart series still add overlapping time.
