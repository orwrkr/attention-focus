# ADR-0045: Parallel Tracking

Date: 2026-12-04.
Status: accepted.
Basis: the owner's request to track several projects and tasks at once, and their answers on 2026-12-04;
replaces the rule of one active session from ADR-0008, and the rule that intervals never overlap from
ADR-0030 and ADR-0039, for profiles that turn the option on. T-0053 to T-0056.

## Context

The owner works on one thing, moves to a second while the first continues in the background, then to a
third while both continue, and so on. The application allows one running interval: a unique index admits
one running row, the engine keeps one start moment, a switch closes the running interval, manual intervals
may not overlap anything, and every total is a plain sum, which is correct only because nothing overlaps.
The table, the charts, the daily counters, the window and the tray all show one activity.

Each interval is already a row of its own, with its own start, end, elapsed time and activity snapshot, so
overlapping rows need little from storage. The decisions are about counting and about the interface.

## Decision

**An option, off by default.** Settings gain Parallel tracking, kept with the other tracking preferences in
the history. While it is off, the application behaves as before: one running interval, switching, and no
overlap anywhere. It cannot be turned off while more than one interval runs.

**Independent tracks.** With the option on, Start adds the selected activity as a new running interval
beside the others, and each running interval stops on its own. The project and task picker then only
chooses the next activity and never changes a running interval; the change mode applies only while the
option is off. To change what a track records, stop it and start another. Stop all ends every track at one
boundary.

**An activity never overlaps itself.** One project and task pair (or unassigned focus) has at most one
running interval, and no two intervals of the same pair overlap, so its own total is never counted twice.
Different tasks of one project may run together, as may different projects.

**Counting.** Each activity receives the full time it ran. A total over several activities, such as a
project over its tasks, a day, a period, or Today, is the time covered: a moment that several intervals
share counts once. That moment is taken from the interval that started first, and on equal starts the one
with the lower ID, so a total is additive across adjacent ranges and calendar boundaries exactly as before.
In a report, saved intervals carry a shared moment before running ones, so Saved focus is
the time saved intervals cover and Running now is what running intervals add; Needs review is counted
the same way on its own. Without overlap the covered time equals the plain sum, so existing totals do not
change. Where intervals
overlap, rows add up to more than their total; the report states how much of the total had more than one
activity running, and that rows may add up to more.

**Shared events.** Checkpoints, the day split, an interruption by lock, suspend, a clock or heartbeat
problem, a Windows session end, Exit and crash recovery act on every running interval at the same boundary
and in one transaction. Each interval keeps its own monotonic start, so its elapsed time stays its own.
Review after an interruption covers all of them, and nothing restarts on its own, as before.

**History correction.** With the option on, a new or moved interval may overlap other activities but not
the same activity, and giving an interval another project or task is checked in the same way. With it
off, any overlap is still refused, and an activity change alone is not checked, as before. History that already overlaps stays valid
after the option is turned off.

**Storage.** Schema six adds the option to `focus_preferences` and replaces the index that admits one
running row with one that admits one running row per project and task pair, read from the activity
snapshot. No row is converted. The upgrade makes a backup first and runs in one transaction, like the
upgrades before it.

**Interface.** The window lists the running tracks, each with its time and a Stop button, and the main
button starts the selected activity beside them. The tray icon shows tracking while any track runs, its
tooltip counts and names them within the Windows limit of 127 characters, without one session time, and a
double click stops every track, or starts the selected activity when none runs. The timeline draws
overlapping intervals in separate lanes of a day, and the other charts show covered time as their totals.
In By day a column is as tall as the day's covered time, and where projects overlap their parts share it
in proportion to each project's full time, as the owner chose on 2026-12-04, rather than by the interval
that started first, which would give background work the time spent on what was started later; the
single-day bar shows the same shares. A draft added on empty timeline space starts only where no interval
is. The details belong to T-0055 and T-0056.

## Alternatives

- Dividing shared time equally between the activities: totals would add up to real time, but every share
  would be an arbitrary figure. The owner chose full time for each activity.
- Tracks that start and stop only together: simpler to count, but it does not fit work that continues in
  the background while other work begins and ends.
- Parallel tracking always on: it would change the main workflow and the meaning of totals for anyone who
  does not need it.
- Showing both ways of counting with a switch in reports: twice the totals to verify and explain, for no
  stated need. The storage is the same either way, so a later change needs no migration.
- Taking each shared moment from the largest of the overlapping intervals: totals would no longer add up
  across adjacent ranges, because a maximum is not additive.
- A separate table for running tracks: a second source for what `focus_sessions` already records, which
  every query would have to join.

## Consequences

The project's accounting principle becomes "an activity never overlaps itself, and a total counts each
moment once"; `docs/PRODUCT.md` and `AGENTS.md` say so. An older EXE refuses schema six with the existing
"newer history" error, and going back needs the `focus-before-v6-` backup, losing anything recorded since.
Totals keep their current values for history without overlap, while tests of overlap now need the covered
time and the per-activity time to be verified separately. The snapshot that the interface reads carries a
list of running tracks instead of one. Exports keep one row per interval, and their totals gain the time
with more than one activity running. The first release with the change is 0.27.0.
