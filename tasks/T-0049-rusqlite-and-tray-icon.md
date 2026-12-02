# T-0049: Update rusqlite and tray-icon

Status: done.
Dependencies: T-0048.

## Goal

Take the crate updates that Dependabot pull requests #11 and #12 propose: `tray-icon` 0.27 and `rusqlite`
0.43. Neither request can be merged as it is, since the first needs a code change and both need new
license notices.

## Scope

- `rusqlite` 0.41.1 to 0.43.0, with `libsqlite3-sys` 0.40.0. The bundled SQLite stays 3.54.1: its
  `sqlite3.c` is byte-identical in both `libsqlite3-sys` versions. No schema change.
- `tray-icon` 0.26.1 to 0.27.0 with `muda` 0.22.0, whose menu event handler is now passed in an `Arc`.
- The embedded license notices, regenerated with `release_tools.py update-notices`.
- Part of 0.26.6, which stays unbuilt; no release. Jiff 1.0 is T-0050.

## Acceptance criteria

- [x] Both crates are at the new versions, and the Windows dependency tree changes in nothing else.
- [x] Formatting, Clippy, all tests and the release tool checks pass.
- [x] A history written with either version opens, upgrades and reads the same with the other.
- [x] The notices match the new dependency graph.
- [x] ADR-0041 records that `glib` is now a fixed release.

## Checks

- `cargo tree` for `x86_64-pc-windows-msvc` differs in four packages only: `rusqlite`, `libsqlite3-sys`,
  `tray-icon` and `muda`. The rest of the `Cargo.lock` change is the Linux GTK stack, and the notices
  differ in the same four lines.
- `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`
  (250 passed) locally.
- With `target/docs-venv`: `release_tools.py check-notices` and `check-version`,
  `scripts/test_release_tools.py`, and `scripts/test-release-output.ps1`.
- A temporary example, built once at the earlier commit and once with this change, exchanged synthetic
  histories both ways. Schemas one to three with 2000 sessions each were upgraded, and a schema five
  history was left by `abort` with its commits only in the write-ahead log. Row digests, totals, report
  totals, `integrity_check` and `foreign_key_check` were the same in every combination. It is not in the
  repository.
- From the changelogs, not measured here: `tray-icon` 0.27 stops a timer that used CPU after the cursor
  left the tray icon on Windows, and `rusqlite` 0.43 rejects empty SQL, which the tests do not meet.

- In the running Development build of both tasks on 2026-12-02, with the owner's permission: the tray icon
  with its D badge in the overflow area, its menu, Start from the menu, the running icon, Stop by a double
  click, and one click that brings back a window hidden to the tray. One 10-second session was saved with
  the reason `stop`. CPU use was 1.2% of one core before hovering over the icon, 1.1% right after the
  cursor left it and 0.5% later. Exit from the menu closed the application in about 0.3 seconds, and the
  history passed `integrity_check` afterwards with all 98 sessions. Show brought back a window hidden to
  the tray.

## Handoff

Pushed to `main` on 2026-12-02 with T-0050; CI and CodeQL passed there. Dependabot closed #10 and #11, and
#12 was closed with a note. Dependabot lists no open alert, and the `glib` alert stays dismissed.
Both are in 0.26.7, published on 2026-12-02; 0.26.6 was built and never published.

Not checked: the CPU use of the earlier version for comparison, and a tray icon shown on the taskbar
rather than in the overflow area.
