# M4.1 session state run

- Date: 2026-12-23 (Asia/Calcutta)
- Revision: `06c7aaca826f5974db81a8d7b60f3e8d40d9d7ff`. The run used these same sources just before they were committed.
  The checkout therefore held those uncommitted changes. Each later run named here
  used the sources of the named commit, with no other changes to tracked files.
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

## Rerun after the review

- Revision: `0deb642ea52f73aab288235bd6729bdbd15f370f`. Same host, toolchain and setup, on the same day.
- Reason: a passed preflight or a stop closed the interval that an ambiguous tool had
  opened, and past 1,024 pieces of evidence every repeat outdated the organizers'
  decisions. The new cases M4.1-INTERVAL and M4.1-FLOOD fail on the previous revision
  and pass on this one.

| Check | Outcome | Evidence |
| --- | --- | --- |
| M4.1 session state | PASS | All 13 tests in `tests/session.rs` |
| Full Rust suite | PASS | 177 tests and doctests passed, five intentionally ignored |
| Format, strict Clippy and strict rustdoc | PASS | No findings |

`636ef63f1059a6b56a9904c28b0e16701356ecc2` then gave dropped evidence its own outcome. The
same checks passed again with the same numbers.

`1b70b8e548d97f46473fe134055395a04e5f3e02` corrected two sentences about these cases
and added one check to M4.1-FLOOD. Everything passed again with the same numbers.
