# T-0052: Restore the Window Position and Size After an Update

Status: done.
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
the tray, so it looked like an update problem. The real window
confirmed it, as listed in the checks.

## Acceptance criteria

- [x] The cause is reproduced in the real window with the earlier build.
- [x] With the fix, exiting from the tray and starting again keeps the position and size.
- [x] A maximized window comes back maximized, and Restore returns to its earlier geometry.
- [x] Collapsed geometry is still repaired, with tests.
- [x] Formatting, Clippy and all tests pass.

## Checks

- `src/window_memory.rs` keeps the settings of a window that is not minimized and writes them over eframe's
  (ADR-0044). Its tests cover exit from the tray, a run that stays hidden, a maximized window, and a file
  that an earlier version damaged.
- `cargo fmt --check`, Clippy and `cargo test --locked` (254 passed), `release_tools.py check-notices` and
  `check-version`, and `scripts/test_release_tools.py`. `egui-winit` becomes a direct dependency and adds no
  package, so the notices are unchanged.
- The real Development window on 2026-12-02 at 150 percent on one screen, with the owner's permission. Each
  exit went through the tray menu, and `window.ron` was read after it:

  | State at exit | 0.26.7 debug build | 0.26.8 debug build |
  |---|---|---|
  | Hidden to the tray | saved -32000, -32000 and 0 by 0; default size in the center next | kept |
  | Minimized to the taskbar | saved the same | kept |
  | Open | kept | kept |
  | Hidden for 36 seconds, past the automatic save | not run | kept |
  | Maximized, then hidden | not run | maximized again; Restore returned to the earlier geometry |
  | Started in the tray and never shown | not run | kept |

  Hiding the window about 0.3 seconds after a move kept the new place. A start from the file that 0.26.7
  had damaged showed the default size in the center, as expected. A window started in the tray and then
  shown by a second launch took its saved place. Development was closed and its earlier `window.ron` put back.

## Limitations

- The owner does not remember whether the window was hidden when the ordinary restart lost its place, and
  the Production file was not read. With the window open, 0.26.7 restored it correctly in Development.
- A damaged file cannot be restored, so the first start of 0.26.8 may still show the default size.
- Several monitors, other scales and Windows shutdown were not checked (T-0002).

## Handoff

0.26.8 was built and verified with `scripts/build.ps1` and `scripts/verify-release.ps1`, and published
unsigned on 2026-12-02 from tag `v0.26.8` at `dc1d8f3`. The draft's files matched its manifest, and its
version and source fingerprint matched the local build. The owner reported the same day that the
window keeps its place in Production. Nothing is left in this task.
