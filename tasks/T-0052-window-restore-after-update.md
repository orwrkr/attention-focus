# T-0052: Restore the Window Position and Size After an Update

Status: in_progress.
Dependencies: T-0006, T-0022, T-0023.

## Goal

After the owner replaced Production 0.26.5 with 0.26.7 (2026-12-02), the window came back at the default size
in the center instead of its saved position and size. The owner reports the same after earlier updates,
after leaving through Exit, and once after an ordinary restart of 0.26.7. An update and a restart must
both keep them.

## Scope

- Find the cause, and restore the saved position and size after any normal exit.
- Keep the repair of collapsed, off-screen and maximized geometry from T-0022 and T-0023.
- Version 0.26.8.

## Finding

Hiding to the tray minimizes the window first (ADR-0026). On its automatic save and on exit, eframe 0.37
stores the window as it is, without checking for a minimized one, and `hide` even asks for a save after the
window is hidden. That leaves a position far outside the screen and an empty size in `window.ron`, and
the next start repairs it to the default size in the center, as ADR-0021 does for collapsed geometry.
T-0022 had found 64 by 64 at position zero and repaired the symptom. An update needs an exit, usually from
the tray, so it looked like an update problem. This comes from reading the code and is not yet
reproduced in a real window.

## Acceptance criteria

- [ ] The cause is reproduced in the real window with the earlier build.
- [ ] With the fix, exiting from the tray and starting again keeps the position and size.
- [ ] A maximized window comes back maximized, and Restore returns to its earlier geometry.
- [x] Collapsed geometry is still repaired, with tests.
- [x] Formatting, Clippy and all tests pass.

## Checks

- `src/window_memory.rs` keeps the settings of a window that is not minimized and writes them over eframe's
  (ADR-0044). Its tests cover exit from the tray, a run that stays hidden, a maximized window, and a file
  that an earlier version damaged.
- `cargo fmt --check`, Clippy and `cargo test --locked` (254 passed), `release_tools.py check-notices` and
  `check-version`, and `scripts/test_release_tools.py`. `egui-winit` becomes a direct dependency and adds no
  package, so the notices are unchanged.

## Handoff

Next: with the owner's permission, reproduce in Development with the earlier build and check the fix in the
real window. 0.26.8 is not built for release.
