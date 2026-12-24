# M4.6 chat apps and local AI run

- Date: 2026-12-23 (Asia/Calcutta)
- Revision: `9ac4bc97fb27d7d90b0f4d48db892bfc3a1aa730`. The local run used the same
  sources just before they were committed, so the checkout held those uncommitted
  changes. CI used clean checkouts
- Local host: Windows 11 build 26300, x64, standard user
- CI hosts: Windows Server 2022 and 2025, x64, administrator, and Linux
- Toolchain: Rust 1.99.1. Locally `x86_64-pc-windows-gnu`, with SQLite 3.55.0 compiled
  with Zig 0.15.2
- Setup: harmless copies of the test program under the names of known tools. No AI tool
  was started
- Procedure: [M4 cases](../m4.md#m46-chat-apps-and-local-ai)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M4.6 names, candidates, reports, policy and session | PASS | `src/processes/tests.rs`, `tests/processes.rs`, `tests/contracts.rs` and `tests/watch.rs`, locally and in CI |
| M4.6-LIVE and M3.3-LIVE on Windows Server 2022 and 2025 | PASS | The start and the stops of the copies arrived in both CI jobs |
| M4.6-LIVE and M3.3-LIVE on this Windows 11 account | DENIED | Windows refuses the live events to a standard user. The test checks only that |
| M3.3-SCOPE | PASS | `src/runtime/source.rs`. A stop from another session is dropped |
| Full Rust suite | PASS | 211 tests and doctests passed, six intentionally ignored |
| Format, strict Clippy, strict rustdoc and the helper cleanup checks | PASS | No findings |
| The real chat apps and local AI programs | NOT RUN | One of the postponed desktop checks. The names come from [public sources](../../process-snapshots.md#known-program-names) |
| Live events on a Windows 11 desktop | NOT RUN | Needs an administrator account, so it is postponed too |

## Stop events

The live test failed at first, because no stop event ever arrived. A
[temporary probe](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51387158117)
on Windows Server 2025 then listed what Windows sends for a copy named
`koboldcpp-nocuda.exe`:

| Event | Session | Name |
| --- | --- | --- |
| Start | The program's own | `koboldcpp-nocuda.exe` |
| Stop | 0 | `koboldcpp-nocu` |

The old query asked for stops in the program's own session and with the full name, so it
could never match one. After the fix the test passes on both Windows Server versions. The
probe is not part of the project.

A stop with session 0 can also come from another session, so the monitor counts it only for
a program that it saw in its own session.
