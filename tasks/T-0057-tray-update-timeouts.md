# T-0057: Tray Updates That Time Out While the System Is Busy

Status: done.
Dependencies: T-0007; T-0021.

## Goal

The owner saw "Cannot update tray icon: ... (os error 1460)" in Production 0.26.8 while the system was
heavily loaded and slow (2026-12-04). A busy moment must not leave an error behind, or a tray icon that
shows the wrong state.

## Finding

Error 1460 is `ERROR_TIMEOUT`. `tray-icon` changes the icon and tooltip through `Shell_NotifyIconW`, which
hands the change to Explorer and fails when Explorer does not answer in time. While tracking, the
animated tray icon changes about once a second, so a slow system makes such a failure likely. The window
then set its error line and treated the change as applied:

- the error stayed in the window after the system recovered, until the next command cleared it;
- a refused change was not tried again, so a refusal on Stop could leave the running icon in the tray
  until the next start, against the rule that only the tray icon shows the state honestly;
- the tooltip was sent on every state event, about once a second while tracking, even when unchanged.

## Scope

- Retry a refused icon or tooltip change, at most once a second, until it applies.
- Show the error only when changes keep failing for ten seconds, and clear it when one applies, unless
  another error has replaced it.
- Send the tooltip only when its text changes.

## Acceptance criteria

- [x] A refused change is retried after a second, not on every frame, and a newer change waits for the
      same delay.
- [x] A failure shows nothing for ten seconds; a lasting one shows its error, and the next success
      clears it.
- [x] Without failures, the icon and tooltip change as before.
- [x] Formatting, Clippy and all tests pass.

## Result

`TrayUpdate` in `src/tray_interaction.rs` holds what last applied, when to retry and since when changes
have failed. The window's `update_tray` in `src/main.rs` sends the icon and the tooltip through it each
frame, and `tray_outcome` sets or clears the error line. A failure asks for a repaint after the retry
delay, so a retry also happens while the window is hidden.

## Checks

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`: 267 library tests
  passed, including `a_refused_tray_update_is_retried_and_reported_only_when_it_lasts`.

## Unverified

- A real `ERROR_TIMEOUT` cannot be caused on demand; the retry path is covered only by the test.
- The tray in the real Development window, which needs the owner's permission for desktop work.

## Handoff

Ships with the next release. `main` already holds schema six (T-0053), so a release before 0.27.0
would need its own branch from `v0.26.8`; that is the owner's choice.
