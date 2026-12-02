# T-0052: Restore the Window Position and Size After an Update

Status: backlog.
Dependencies: T-0006, T-0022, T-0023.

## Goal

After the owner replaced Production 0.26.5 with 0.26.7 (2026-12-02), the window did not come back at its
saved position and size. An update must keep both, as an ordinary restart does.

## Scope

- Find the cause by reproducing the update in Development with a copy of synthetic window state.
- Restore the saved position and size after an update, and keep the repair of collapsed or off-screen
  geometry.
- Planned for the next version after 0.26.7.

## Plan

1. Ask the owner what was seen: the default size, the center of the screen, or another place; whether the
   window was maximized, snapped or hidden in the tray when the old version exited; and whether a plain
   restart of one version restores it.
2. Compare `window.ron` before and after in Development, and the first start of the new EXE.
3. Fix the cause and cover it with a test.

Not verified, only places to look at: `constrain_window_bounds` in `src/platform.rs` recenters a window whose
top left corner is at or beyond the corner of the work area, and eframe stores the geometry in
`window.ron` beside the history, whose last save depends on how the old version ended.

## Acceptance criteria

- [ ] The cause is reproduced or ruled out with evidence, not assumed.
- [ ] After replacing the EXE, the saved position and size return, also on a display with another scale.
- [ ] Collapsed, off-screen and maximized geometry is still repaired, as in T-0022 and T-0023.
- [ ] Formatting, Clippy and all tests pass.

## Checks

None yet.

## Handoff

Recorded at the owner's request on 2026-12-02; no work started.
