# T-0053: Parallel Tracking: Storage and Engine

Status: in_progress.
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

- [ ] With the option off, existing tests pass without changing what they assert.
- [ ] With it on, three activities run at once; stopping one leaves the others with their own elapsed
      time, and checkpoints keep each one's time.
- [ ] A day start, a lock, a clock or heartbeat problem, Exit and crash recovery end or split every running
      interval at the same boundary, in one transaction.
- [ ] The same project and task cannot run twice, in the engine and through the database index.
- [ ] A manual interval may overlap another activity only with the option on, and never the same one.
- [ ] Turning the option off is refused while more than one interval runs.
- [ ] Upgrades from every older schema reach six with a backup, and history is unchanged.
- [ ] Formatting, Clippy and all tests pass.

## Checks

Not started.

## Handoff

Next step: schema six and its upgrade tests.
