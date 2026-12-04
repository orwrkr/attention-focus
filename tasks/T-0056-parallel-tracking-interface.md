# T-0056: Parallel Tracking: Window, Tray and Release

Status: ready.
Dependencies: T-0053, T-0054, T-0055.

## Goal

Give parallel tracking its controls and explanations, and release it as 0.27.0.

## Scope

- Settings: the Parallel tracking option with an info mark, and the message when it cannot be turned off.
- Window: the running tracks, each with its time and Stop; the main button starts the selected activity
  beside them; Stop all; the picker only chooses the next activity while the option is on.
- Tray: tracking while any track runs, a tooltip that names the tracks within 127 characters, a double
  click and menu that stop all or start the selected activity.
- Interface text in `locales/en.json` and every other language, including a Running now hint that fits
  several tracks: since T-0054 it is the time running intervals add to Saved focus.
- The user guide and its PDF, the project site if it lists features, and version 0.27.0 through
  `scripts/build.ps1`.

## Acceptance criteria

- [ ] With the option off, the window and tray look and act as in 0.26.8.
- [ ] With it on, the owner's flow works: start A, start B while A runs, start C, stop A, stop all.
- [ ] Every language has the new text; Arabic follows the rules in `src/i18n.rs`.
- [ ] The guide describes the option and how totals count, and its PDF pages are reviewed.
- [ ] The real window and tray show it in Development, with the owner's permission.
- [ ] Formatting, Clippy, all tests and `scripts/verify-release.ps1` pass.

## Checks

Not started.

## Handoff

T-0053 to T-0055 are done. The desktop check should also look at the charts with overlap (T-0055).
