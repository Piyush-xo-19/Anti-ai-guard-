# M5.2 enrollment and encrypted connection run

- Date: 2026-12-24 (Asia/Calcutta)
- Revision: `71c3067e8020d71388a380642667fe439bfb1b52`
  The run used these same sources just before they were committed.
- Host: Windows 11 build 26300, x64, standard user
- Toolchain: Rust 1.99.1, `x86_64-pc-windows-gnu`; SQLite and ring compiled with Zig 0.15.2
- Libraries: rustls 0.23.49 with ring 0.17.14, rcgen 0.14.12
- Setup: real session logs and event databases; connections to this computer's own
  address only, so no firewall change was needed
- Procedure: [M5 cases](../m5.md#m52-enrollment-and-encrypted-connection)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M5.2 exchange, refusals, commands and arguments | PASS | `tests/connection.rs` and `tests/cli.rs` |
| Full Rust suite | PASS | 235 tests and doctests passed, six intentionally ignored |
| Format, strict Clippy and strict rustdoc | PASS | No findings |
| Two computers on a network | NOT RUN | No participant command yet |

On 2026-12-25 the time limit of a connection began to cover sending as well as receiving. Two
tests were added: one for this limit, which failed on the older code, and one for the limit of
64 connections, which fails if that limit is raised. The suite passed (247, six ignored).
