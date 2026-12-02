# ADR-0044: Window Geometry Only From a Window That Is Not Minimized

Date: 2026-12-02.
Status: accepted.
Basis: T-0052. Extends ADR-0021.

## Context

Hiding to the tray minimizes the window and then hides it, because hidden alone does not stop rendering in
the pinned eframe (ADR-0026). eframe saves the window settings on a timer and on exit, reading the window
as it is, with no check for a minimized one. Windows reports such a window at about -32000 with an empty
client area. Exiting from the tray therefore replaced the saved position and size with that, and the repair
of ADR-0021 turned it into the default size in the center at the next start. An update needs an exit, so
it looked like an update problem.

## Decision

- `WindowMemory` keeps the last settings that a window that was not minimized reported, read on each frame
  with `egui_winit::WindowSettings`, the type that eframe itself stores.
- `App::save` runs after eframe has written its value, and writes the remembered settings over it. With
  nothing usable to remember it removes the value, so the next start centers the default size.
- A saved size of 64 points or less is not restored, since eframe raises an empty size to 64.
- `egui-winit` 0.37 becomes a direct dependency. eframe already builds it, so no package is added. Update
  it together with eframe.

## Alternatives

- **Not minimizing before hiding** would bring back rendering of a hidden window, which ADR-0026 stops.
- **Reading the normal position with `GetWindowPlacement`** needs work-area, frame and DPI conversions.
- **Copying the text that eframe last saved** is stale when the window is hidden within the 30 seconds
  between automatic saves.

## Consequences

The geometry comes back after an exit from the tray or the taskbar, also when the window was maximized. A
file that an earlier version damaged cannot be restored, so the first start of the fixed version still shows
the default size in the center.
