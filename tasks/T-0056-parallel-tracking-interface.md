# T-0056: Parallel Tracking: Window, Tray and Release

Status: in progress.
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
- [x] Every language has the new text; Arabic follows the rules in `src/i18n.rs`.
- [ ] The guide describes the option and how totals count, and its PDF pages are reviewed.
- [ ] The real window and tray show it in Development, with the owner's permission.
- [ ] Formatting, Clippy, all tests and `scripts/verify-release.ps1` pass.

## Progress

Done in the code, with automated checks (2026-12-04):

- Settings: **Track several activities at once**, with an info mark. It is disabled while more than one
  activity runs, and the change-mode option is disabled while it is on, because it applies only without it.
- Window: with the option on, **Running activities** lists the tracks newest first, each with its time and
  **Stop**, and **Stop all** appears for two or more. The picker only selects; the first counter card and
  the main button follow the selected activity, stopping its track or starting it beside the others.
  The list lives in `counters::running_tracks`, so it is tested without a desktop.
- Tray: the menu reads **Stop all tracking** while several run, and the tooltip names the running
  activities newest first within 127 units; the double click still stops all or starts the selection.
- Text: seven new keys and a revised Running now hint in all 13 languages.
- Guide: a section on the option, the tray, the totals, the charts and history correction; the site's
  feature list.

## Checks

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`: 277 library tests
  passed, including `running_tracks_list_newest_first_and_stop_one_or_all` (headless clicks on Stop and
  Stop all) and `with_parallel_tracking_the_tooltip_names_every_running_activity_newest_first` (every
  language within the Windows limit).

## Handoff

Next: the desktop check in Development with the owner's permission, covering the owner's flow and the
charts with overlap (T-0055); then version 0.27.0 with the reportlab update from Dependabot PR #13,
`scripts/build.ps1`, the guide's PDF pages and `scripts/verify-release.ps1`.
