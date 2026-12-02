# T-0051: Keep the Largest Total Off the Axis Labels

Status: done.
Dependencies: T-0036.

## Goal

In the By day chart, the total above the largest column is always shown, even when it is wider than its
column. It was kept inside the chart on the right but not on the left, so when the first day was the
largest, it covered the hours on the axis. Seen in the Development window while checking T-0050.

## Scope

- Keep that label inside the plot on both sides.
- Do not draw a neighbor's total where the largest one covers it.
- Version 0.26.7, since 0.26.6 was already built when the owner asked for this fix.

## Acceptance criteria

- [x] A test reproduces the overlap before the change and passes after it.
- [x] The label does not cross the axis hours or another total at several widths, periods and totals.
- [x] Formatting, Clippy, all tests and the release tool checks pass.

## Checks

- `the_largest_total_stays_clear_of_the_axis_hours_and_of_other_totals` failed on the earlier code with
  "5h 26m covers 6h" and passes now. It lays out three widths, periods of 2 to 92 days, the largest day
  first, second or last, and neighbors that are short or nearly as tall.
- `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`
  (251 passed).
- `scripts/build.ps1` and `scripts/verify-release.ps1` for 0.26.7.

## Handoff

Not checked: the chart in the real window after the fix; the test uses the real text layout. 0.26.7 also
holds T-0048 to T-0050 and was published on 2026-12-02. 0.26.6 was built with those three and never published.
