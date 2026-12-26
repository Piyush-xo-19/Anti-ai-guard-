# M6.7 audit fixes run

- Date: 2026-12-27 (Asia/Calcutta)
- Revision: `b9f14cc78dafa4cad6d61156cae530286986e8a8`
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
