# M4.4 sync contract run

- Date: 2026-12-23 (Asia/Calcutta)
- Revision: `4e9f4fd2be542c0230fca956a6ee105767bc77c1`. The run used these same sources just before they were committed.
  The checkout therefore held those uncommitted changes. Each later run named here
  used the sources of the named commit, with no other changes to tracked files.
- Host: Windows 11 build 26300, x64, standard user
- Toolchain: Rust 1.99.1, `x86_64-pc-windows-gnu`; SQLite 3.55.0 compiled with Zig 0.15.2
- Setup: synthetic changes in real database files, and a stand-in for the organizers.
  No network
- Procedure: [M4 cases](../m4.md#m44-sync-contract)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M4.4 sync contract | PASS | All five tests in `tests/sync.rs` |
| Full Rust suite | PASS | 192 tests and doctests passed, six intentionally ignored |
| Format, strict Clippy and strict rustdoc | PASS | No findings |
| A real server, connection, credentials or expiry | NOT APPLICABLE | M5 |

In an earlier run all test programs ran at the same time. Two tests in
`tests/processes.rs` then failed, because another program that was scanning
processes still held their files. That file needs to run on its own, as it does
under `cargo test`. It passed five of five runs alone, and in the run above.

The M4.1 review fixes were merged after this run. At
`3de4b43f1af3277e285a4490ddf55756df616110` the full suite passed again with
196 tests and doctests, and format, strict Clippy and strict rustdoc had no findings.

A later trial put 18 deliberate faults into `src/sync.rs`. Five of them passed
the tests: a wrong alert flag, a missing list of installed tools, an extra field in
a decision, and a grant or a reinstatement taken for a review. Since
`b0301657343a1c23f3352c8243c43e7febec12ec` the tests notice all 18. The
suite passed with 197 tests and doctests, and the other checks had no findings.

A review found that 100 changes could still be more than 64 KiB. Since
`834767cce26a033370706013f43cbff888ff26de`, a message is limited by bytes too. The suite
passed with 199 tests and doctests on 24 December, and the other checks had no
findings.
