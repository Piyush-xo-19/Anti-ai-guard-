# M4.1 session state run

- Date: 2026-12-23 (Asia/Calcutta)
- Revision: `06c7aaca826f5974db81a8d7b60f3e8d40d9d7ff`. The run used these same sources just before they were committed.
- Host: Windows 11 build 26300, x64, standard user
- Toolchain: Rust 1.99.1, `x86_64-pc-windows-gnu`
- Setup: synthetic signals, decisions and process instances only
- Procedure: [M4 cases](../m4.md)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M4.1 session state | PASS | All ten tests in `tests/session.rs` |
| Full Rust suite | PASS | 174 tests and doctests passed, five intentionally ignored |
| Format and strict Clippy | PASS | No findings |
| Rustdoc | NOT RUN locally | The Linux CI job builds it with warnings denied |
| Real detections reaching the session | NOT APPLICABLE | Nothing is connected until M4.5 |

## Rerun after a fix

- Revision: `77ad032342ab918071791feec1e384d7f3dbfa07`. Same host, toolchain and setup, on the same day.
- Reason: a tool that was confirmed after an ambiguous sighting left the session at
  Action Required. The new case M4.1-ORDER fails on the first revision and passes
  on this one.

| Check | Outcome | Evidence |
| --- | --- | --- |
| M4.1 session state | PASS | All 11 tests in `tests/session.rs` |
| Full Rust suite | PASS | 175 tests and doctests passed, five intentionally ignored |
| Format, strict Clippy and strict rustdoc | PASS | No findings |
