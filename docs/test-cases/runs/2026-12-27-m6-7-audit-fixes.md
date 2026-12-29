# M6.7 audit fixes run

- Date: 2026-12-27 (Asia/Calcutta)
- Revisions: `b9f14cc78dafa4cad6d61156cae530286986e8a8`, and for the second table
  `6cf8d70483a01819aecd21bd1c208be2df0170c4`
- Hosts: Windows 11 build 26300, x64, standard user; GitHub-hosted Windows Server 2022 and
  2025 and Ubuntu ([pull request run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/52013385225), [push run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/52013359376))
- Toolchain: Rust 1.99.1, `x86_64-pc-windows-gnu` locally and MSVC in CI
- Procedure: [monitor cases](../m3-monitor.md), [store cases](../m5.md#m51-organizers-store)
  and [M6.3-HALL](../m6.md#m63-measurements)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M3.5-MANY | PASS | CI and locally. With the same load, the code before reported lost monitoring 497 times in ten made-up minutes, from the 513th program on |
| M5.1-QUIET, M5.1-STALE, M5.1-CRASH | PASS | CI and locally |
| 2,000 messages without news, optimized program, two runs on Windows 11 | PASS | 0.39 and 0.41 ms for each, and nothing written. Before: 1.97 and 2.35 ms, with 7 writes and 8.7 KB for each |
| M6.3-HALL, two runs on Windows 11 | PASS | Fast enough for 4,203 and 4,298 laptops, slowest answer 53 and 46 ms. Before: 1,711 and 1,639 laptops, 116 and 87 ms |
| Wrong versions of the new code | PASS | 6 of the monitor and 12 of the store. Each failed a test |
| Full Rust suite | PASS | All CI jobs, now with plain commands on every system; locally 266 passed, eight intentionally ignored |
| The output of a failed test in CI | NOT RUN | No test failed |
| An event of many hours with real programs | NOT RUN | Needs a real computer, see [M6.4](../../m6-plan.md#m64-what-is-left-to-run) |

The second revision takes the words of a report from one place and lets `monitor` use the
event source of `join` ([pull request run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/52018968886), [push run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/52018964092)).

| Check | Outcome | Evidence |
| --- | --- | --- |
| [M3.7-LIVE](../m3-monitor.md) | PASS | In CI, as administrator, the real command watched for five seconds and ended with a complete report and exit code 0. Locally AccessDenied and 3 |
| [M5.4-LIVE](../m5.md#m54-live-events), now also with a program that ran before the source | PASS | CI |
| The words of a report against [their documentation](../../report-schema-v2.md#stable-spelling-and-meanings) | PASS | CI and locally, 81 words |
| Wrong versions of the new code | PASS | 4 of the words and 8 of the monitor. Each failed a test. A typo in one word no longer compiles |
| Full Rust suite | PASS | All CI jobs; locally 258 passed, eight intentionally ignored |
| `monitor` or live events on Windows 11 as administrator | NOT RUN | See [M6.4](../../m6-plan.md#m64-what-is-left-to-run) |

The third revision approves the four pinned versions as session evidence
([decision](../../decisions.md#an-exact-version-match-counts-as-proof-2026-12-27)).

| Check | Outcome | Evidence |
| --- | --- | --- |
| Every built-in rule is session evidence, and the approval reaches the assessment | PASS | `src/catalog.rs` |
| A confirmed tool flags the session, a tool known by name only asks for a review | PASS | `tests/watch.rs`, with made-up observations |
| Full Rust suite | PASS | Locally 259 passed, eight intentionally ignored |
| A real tool of a pinned version suspending a session | NOT RUN | It needs the real programs, see [the pilot](../../artifact-identity.md) |
