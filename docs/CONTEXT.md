# Current Context

Updated: 2026-12-05. History lives in Git and the task cards, and decisions in the ADRs.

## Current state

A local Windows tray application in Rust, using egui/eframe, tray-icon and bundled SQLite. Current
release: 0.26.8 (2026-12-02), with T-0052. 0.27.0, with parallel tracking (T-0053 to T-0056) and T-0057,
is built and verified locally (2026-12-04) but not tagged or published. 0.26.7 (2026-12-02) held T-0048
to T-0051, and 0.26.5 (2026-11-09) T-0046 and T-0047; 0.26.3 was the first published release
(2026-11-06). 0.26.4, built with T-0046 alone, and 0.26.6, built with T-0048 to T-0050, were never
published. The owner runs 0.26.8 as Production since 2026-12-02, by their report; 0.26.3 upgraded the
real history to schema five, and 0.26.5 switched it to the write-ahead log, confirmed from the file
header. The application owns its project and task list (ADR-0031); MetaPlan is gone, apart from the
conversion of older history in `src/tracking/migrate.rs`.

Recent work:

- ADR-0045: parallel tracking, decided with the owner on 2026-12-04 and planned as T-0053 to
  T-0056: an option, off by default, for independent tracks; each activity gets its full time, and
  a total counts each moment once.
- T-0053: schema six and several running intervals in the store and engine; the option has no
  control yet and stays off, so the application behaves as in 0.26.8.
- T-0054: reports, exports, Today and the all-time total count each moment once, while task rows
  keep each activity's full time; the report states the time with more than one activity running.
- T-0055: charts with overlap: lanes on the timeline, covered time in By day and the weekly rhythm,
  and By day parts in proportion to each project's full time, as the owner chose.
- T-0056: the option in Settings, the Running activities list with Stop and Stop all, the main button
  that follows the selection, the tray's Stop all tracking and a tooltip that counts and names the
  tracks; checked in the Development window and tray with the owner's permission. ReportLab 5.1.2.
- T-0057: a tray icon or tooltip change that Explorer refuses while the system is busy (error 1460,
  seen in Production 0.26.8) is retried, and its error shows only when it lasts ten seconds.
- T-0052: exiting while the window is hidden or minimized no longer loses its
  position and size (ADR-0044).
- T-0051: the largest total in the By day chart no longer covers the hours on the axis.
- T-0050: Jiff 1.0.3. All zones from 1995 through 2045 give the same results, except Cuba from
  2026-11-01, which IANA 2026f changed.
- T-0049: `rusqlite` 0.43 and `tray-icon` 0.27 with `muda` 0.22; the bundled SQLite is unchanged.
- T-0048: `pypdf` dropped from the PDF tools, since no script imports it; the guide exports
  byte-identically without it. It is in 0.26.7.
- T-0047: the history uses a write-ahead log with FULL sync: Start and Stop commit in 2 to 4 ms
  instead of about 9 ms, and no longer slow to seconds when memory is short (ADR-0043).
- T-0046: reduced report and snapshot costs as history grows, without a schema change (ADR-0042).
- T-0045: Dependabot and CodeQL set up, and the PDF tools updated for their alerts (ADR-0041).
- T-0044: a Project site link in About, opened in the default browser through the shell (ADR-0040),
  shipped in 0.26.3. The site is live at https://orwrkr.github.io/attention-focus/.
- T-0043: a static project site in `site/`, deployed by GitHub Pages once the repository is public
  (ADR-0040).
- T-0019: edit, delete and add intervals from menus on the timeline and session rows, with an audit
  table and schema five (ADR-0039).
- T-0042: neutral license wording in every language, aligned marks, complete file properties, and a
  notice for the statically linked Microsoft runtime (ADR-0038). MIT stays.
- T-0041: an About button, and "i" marks with balloons in place of explanatory text (ADR-0037). Use
  `ui_support::with_info` for a new explanation.
- T-0040: a release is one EXE that holds its licenses and shows them, with no ZIP (ADR-0036). An
  installer is deferred.
- T-0039: thirteen interface languages including Arabic (ADR-0035). Text is composed in logical
  order and painted for egui at the last moment; see `src/i18n.rs` before touching interface text.
- T-0038: one scroll bar style, light, dark and system themes, the interval option in Settings
  (ADR-0034), checked in the real window.
- T-0036: timeline, by-day and weekly rhythm charts in reports (ADR-0032).
- T-0037: release workflow and preparation for free signing through SignPath Foundation
  (ADR-0033). Blocked until the repository is public and has a first release.
- T-0034: preparation for publishing. What remains needs the owner.
- T-0035: application-owned projects and tasks, replacing MetaPlan (ADR-0031).
- T-0033: intervals split at the local day start by default; totals audited (ADR-0029).
- Second launches show the window, queued commands, small clock corrections (ADR-0030).

Commits are signed with the owner's SSH key through an `includeIf` in the global Git
configuration, and GitHub shows them as verified. The repository `orwrkr/attention-focus` became
public on 2026-11-06. CI passed there on its first run. Version tags start at
`v0.1.0` and skip 0.20.0 to 0.24.0, whose commits hold the release workflow, so a tag would start a
build. `v0.24.1` was the first release build. Its draft and the `v0.24.2` draft were deleted, and
The `v0.25.2`, `v0.26.1` and `v0.26.2` drafts were deleted as well; their tags remain. `v0.26.3`
was verified and published, unsigned. `v0.26.5` was verified the same way, its draft's hashes,
version and source fingerprint matching the local build, and published unsigned as the latest
release with a section on its changes. `v0.26.7` was checked and published unsigned in the same way on
2026-12-02, at tag commit `ee6c30d`, and `v0.26.8` on the same day, at `dc1d8f3`.
0.26.0, 0.26.4 and 0.26.6 were built but never tagged.

The ignored `local/` directory holds useful context that does not belong in a public repository:
machine notes, prepared application answers, helper tools and retired logs. Clones do not have
it, and nothing tracked depends on it.

## Environment notes

Production runs from a separate folder outside this repository, and is upgraded by the owner.
Never operate it; use Development. Its data directory may be read only for a specific reason,
preferably from a static backup, and such checks must print only counts.

Ask the owner before each session of desktop work and screenshots, and whether right now is a good
moment, even for Development. End it immediately after that set of actions. Never force-kill or
close Production. Do not interrupt the owner's working machine to test power or session events, and
do not change the Windows app mode.

## Unverified behavior

- A long real history and a multi-year report period in the real UI (T-0046); By day still lays out
  every day each frame and was not measured.
- The theme following a change of the Windows app mode (T-0038).
- Six languages in the real window, the tray in other languages, and typed Arabic or Chinese (T-0039).
- The marks that appear only in the change mode, with no projects or with interrupted time (T-0041).
- The running interval and review outlines on charts in the real window (T-0036).
- The project panel and note conversion in the running application (T-0035).
- Real tray foreground behavior and a real midnight crossing (T-0031, T-0033).
- The real upgrade to schema four is confirmed only by the running version and its backup file.
- Signing in the release workflow (T-0037). Its unsigned path ran for `v0.24.1`, `v0.24.2`,
  `v0.25.2`, `v0.26.1`, `v0.26.2` and `v0.26.3`; `v0.26.3` was published unsigned.
- Whose license covers Visual Studio Enterprise on GitHub's runner (ADR-0038).
- Parallel tracking: the tray double click and Stop all tracking clicked, the counted tooltip on the
  desktop, and midnight, locking, sleep and recovery with several tracks outside tests (T-0056).
- Multiple monitors and DPI combinations, real sleep/hibernate/logoff/shutdown, clean machines,
  native reduced-motion switching and hardware GPU use (T-0002).

## Exact next step

0.26.8 is published, and the owner reports that its window keeps its place in Production.
T-0053 to T-0057 are done, and 0.27.0 is built in `dist/AttentionFocus-0.27.0/` and verified; `main`
is pushed (2026-12-05). The owner uses 0.27.0 before it is published, and 0.27.0 converts the history
to schema six with a backup, which 0.26.8 cannot open. Next: act on what the owner finds; with their
instruction, tag `v0.27.0` and publish its release as for 0.26.8, and restore the site's two items for
parallel tracking (T-0056 handoff). Any change
to a release input now needs 0.27.1, since 0.27.0 is stamped. T-0034 also remains in progress,
waiting for the owner.
See [tasks/INDEX.md](../tasks/INDEX.md) for T-0034 and T-0037; the SignPath application is postponed
by the owner (2026-11-06). Research compatibility before any further migration.

Keep one primary task active. Publish only through scripts/build.ps1, preserving the canonical
EXE path; a locked output must fail without alternate copies. Every shipped change requires
a consistent Cargo version, both builds and a freshly verified release folder and PDF.
