# T-0056: Parallel Tracking: Window, Tray and Release

Status: done.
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

- [x] With the option off, the window and tray look and act as in 0.26.8.
- [x] With it on, the owner's flow works: start A, start B while A runs, start C, stop A, stop all.
- [x] Every language has the new text; Arabic follows the rules in `src/i18n.rs`.
- [x] The guide describes the option and how totals count, and its PDF pages are reviewed.
- [x] The real window and tray show it in Development, with the owner's permission.
- [x] Formatting, Clippy, all tests and `scripts/verify-release.ps1` pass.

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
- Tooltip, after the desktop check: with several activities running it gives their number and drops the
  **Session** line, which would belong to only one of them, so the names have more room. A single running
  activity keeps its session time.

## Desktop check

In Development, with the owner's permission (2026-12-04), in Russian, on synthetic history:

- Settings: the option turned on and off; while on, the change-mode option was disabled.
- The owner's flow: Landing page (A), then Checkout flow of the same project (B) while A ran, then
  Unassigned focus (C). Choosing B or C left the running tracks alone and turned the main button into
  **Start tracking**; each start added a row, newest first, and **Stop all** appeared with the second.
  Stopping A from its row saved it (98 to 99 sessions); **Stop all** saved B and C (101 sessions).
- Today for all projects stayed equal to the covered time: 00:01:41 with three tracks when A, the
  earliest, had run 00:01:41, and 00:06:11 after Stop all, the time from A's start.
- Tray: the menu read Show Focus (development), **Stop all tracking**, Exit while three ran. The tooltip,
  read through UI Automation, showed only a fragment of the first name after the times, which led to the
  change above.
- Report: **With more than one activity** with its info mark; Running now and Saved focus as expected.
  Timeline: today's row grew to three lanes; the hint of the middle one named Checkout flow, running.
  By day: today's hint listed each project's own time and the time with more than one activity.
- Screenshots are in the ignored `local/tools/shots/` (p0 to p22). Development was exited from its tray.

## Release

0.27.0 holds T-0053 to T-0057 and ReportLab 5.1.2 for the PDF tools (Dependabot PR #13), which exports the
guide byte-identically to 5.1.0. `scripts/build.ps1` built both EXEs, the notices and
`dist/AttentionFocus-0.27.0/` with `User-Guide-0.27.0.pdf`; `scripts/verify-release.ps1` passed.
Nothing is tagged, pushed or published.

## Checks

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`: 277 library tests
  passed, including `running_tracks_list_newest_first_and_stop_one_or_all` (headless clicks on Stop and
  Stop all) and `with_parallel_tracking_the_tooltip_names_every_running_activity_newest_first` (every
  language within the Windows limit, the number of tracks, no Session line with several).
- `scripts/build.ps1` and `scripts/verify-release.ps1` for 0.27.0: allowlist, fingerprint, hashes,
  manifest, icon sizes and file metadata.
- The guide PDF, 13 pages: the new section, the tray, totals, charts and corrections pages reviewed.

## Unverified

- The counted tooltip was changed after the desktop check and is covered only by tests.
- The tray double click with several tracks, and a click on **Stop all tracking**, which was only read.
- With the option off, the tray was not opened in this check; its text is covered by tests.
- Midnight, locking, sleep and recovery with several tracks are covered only by the T-0053 tests.
- The tray icon's UI Automation name begins with the startup text "opening history" before the current
  tooltip. Seen in Development and not investigated; it probably predates this task.
- PDF layout: pages 3 and 8 hold only a few lines because chapters start on a new page, and two chapters
  start mid-page with no space above their heading, as in 0.26.8.

## Handoff

Done. `main` was pushed with the owner's permission on 2026-12-05, but the owner holds the release: they
will use 0.27.0 first, in case something important turns up. Tagging `v0.27.0` and publishing need their
instruction. The project site keeps its published text until then, so that it does not describe a feature
no release has: at the release, restore the two `site/index.html` items from commit `325b74a` (**Several
at once, if you want.** and the Corrections wording), which deploys the site. For the next version's
guide: say that the CSV column **More than one activity ms** and a Markdown sentence state the time
shared by several activities; it was left out because 0.27.0 was already built and stamped.