# M5.5 participant loop run

- Date: 2026-12-24 (Asia/Calcutta)
- Revision: `e012051369636fbf5bc7e507c2023cf51d14c370`. The run used these same sources just
  before they were committed. The checkout therefore held those uncommitted changes.
- Host: Windows 11 build 26300, x64, standard user
- Toolchain: Rust 1.99.1, `x86_64-pc-windows-gnu`; SQLite 3.55.0 compiled with Zig 0.15.2
- Setup: real session logs and event databases on the local disk; no network
- Procedure: [M5 cases](../m5.md#m55-participant-loop)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M5.5 flow, lost connection and refused watch | PASS | `tests/participant.rs` |
| Full Rust suite | PASS | 231 tests and doctests passed, six intentionally ignored |
| Format, strict Clippy and strict rustdoc | PASS | No findings |
| With the live event source | NOT RUN | It needs administrator rights |
| A command, and two computers | NOT APPLICABLE | M5.2 |
