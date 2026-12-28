# M6.3 measurements run

- Date: 2026-12-25 (Asia/Calcutta)
- Revision: `7b66949ac739158ed7d8d223ed5105cb226938dd`
- Hosts: GitHub-hosted Windows Server 2022 and 2025 as administrator
  ([pull request run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51822053032), [push run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51822015963));
  Windows 11 build 26300, x64, standard user
- Toolchain: Rust 1.99.1, MSVC in CI and `x86_64-pc-windows-gnu` locally
- Setup: the optimized program; harmless copies of the test program under the known names;
  connections to the computer's own address only
- Procedure: [M6 cases](../m6.md#m63-measurements)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M6.3-NOTICED, M6.3-QUIET, M6.3-LIGHT, M6.3-HALL | PASS | CI, Windows Server 2022. The numbers are in the log of the package job |
| The same with an earlier version of the test, for the [numbers in the plan](../../m6-plan.md#m63-measurements) | PASS | [Four runs](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51820478556), two of them on Windows Server 2025. [Two more](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51821389535) gave similar ones: the slowest alert after 2.3 s, and at least 478 laptops |
| Deliberate breaks | PASS | In the [same run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51821389535) the test failed twice, as it must: one known name was missing from the program's list, and Git was on it |
| M6.3-HALL without its limit | PASS | Local run |
| Full Rust suite | PASS | All CI jobs; locally 252 passed, seven intentionally ignored |
| Windows 11 desktop as administrator | NOT RUN | No administrator run on a desktop |
| Real AI tools | NOT RUN | The copies only have their names |

## 2026-12-26: the hall test, eight laptops at a time

- Revision: the checkout that became `71e9d3a`, run before it was committed; "the older
  version" below is that of its parent
- Host: Windows 11 desktop, `x86_64-pc-windows-gnu`, a build without optimizations

On 2026-12-26 one address got at most 16 connections at once
([issue 94](https://github.com/Piyush-xo-19/Anti-ai-guard-/issues/94)). The 40 laptops of
M6.3-HALL share an address, so eight of them now send at a time. The older version gave 1,481
and 1,403 laptops, and this one 1,472 and 1,534. The suite passed (272, seven ignored).
