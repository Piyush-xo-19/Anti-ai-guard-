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

[Issue 94](https://github.com/Piyush-xo-19/Anti-ai-guard-/issues/94) was closed on 2026-12-26:
one computer could hold all 64 places. One address now gets 16 of them. The organizer's
program was run before and after the change on this computer, with 64 silent connections from
one of its own addresses. Before, a TLS connection from another one was refused; now it is
taken. Five wrong versions of the rule each failed a test. The suite passed (263, six
ignored). Several computers together, or one with several addresses, can still take all places.

Later that day the program began to listen for laptops before it shows the page's address.
Before, a wrong `--listen` address still printed the address of a page that never opened. The
test of the commands now covers this and fails on the older code. The suite passed (269, six
ignored).
