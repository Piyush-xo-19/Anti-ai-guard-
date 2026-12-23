# M4.5 monitor and session run

- Date: 2026-12-23 (Asia/Calcutta)
- Revision: `00aa1d04a392c67c2d19a1a91ce930fde9aa24f6`, with no uncommitted changes to tracked files
- Host: Windows 11 build 26300, x64, standard user
- Toolchain: Rust 1.99.1, `x86_64-pc-windows-gnu`; SQLite 3.55.0 compiled with Zig 0.15.2
- Setup: a stand-in for the Windows source and the clock, with real session logs on the
  local disk
- Procedure: [M4 cases](../m4.md#m45-monitor-and-session)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M4.5 monitor and session | PASS | All seven tests in `tests/watch.rs` and two catalog tests |
| Tests notice broken rules | PASS | Eight deliberate one-line faults in the new code. Each one failed at least one test in `tests/watch.rs` |
| Full Rust suite | PASS | 205 tests and doctests passed, six intentionally ignored |
| Format, strict Clippy and strict rustdoc | PASS | No findings |
| Real AI tools or the real Windows source with a session | NOT RUN | One of the postponed desktop checks |
| A session that stays verified on a standard account | NOT POSSIBLE YET | The current source cannot tell whether it lost events, which counts as monitoring loss. See [what is still open](../../m4-plan.md#still-open) |

The faults were tried on the same M4.5 code just before it was committed.

Later the same day, `1acd7a3090ca604d5be213b581408c735fdb4986` added
`watch::reopen`, because a restart alerted only the organizers. A second trial put
32 deliberate faults into `src/watch.rs` and `src/runtime/session.rs`. The tests
notice all but five. Four of those remove a check that another line repeats. The
fifth matters only for a running tool that is not an AI tool, and the scan does not
look for any. The suite passed with 207 tests and doctests, and the other checks
had no findings.
