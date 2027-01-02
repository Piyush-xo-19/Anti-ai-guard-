# M8.2 live events on Linux run

- Date: 2027-01-02 (Asia/Calcutta)
- Revision: `8469d12c3db9da6ca682c8b75161c0840a040f17`. On GitHub's computers it ran with a
  temporary workflow on top, which is not part of the project
- Hosts: GitHub-hosted Ubuntu 24.04.5 and 26.04.1, x64, both with kernel 7.0, as
  administrator and as a standard user; GitHub-hosted Windows Server 2022 and 2025; Windows 11
  build 26300, x64, standard user
- Toolchain: Rust 1.99.1, `x86_64-unknown-linux-gnu`, MSVC on Windows Server and
  `x86_64-pc-windows-gnu` locally
- Procedure: [M8.2 cases](../m8.md#m82-live-events)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M8.2-START, M8.2-FLOOD, M8.2-HELD, M8.2-HIDDEN, M8.2-FILES, M8.2-SECOND | PASS | Both versions of Ubuntu, in [all CI jobs](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53299046350) |
| M8.2-RULES | PASS | The same, and locally on Windows |
| How many were found in the flood | All ten that stayed, the last one, and 199 or 200 of the 200 that ended at once | Every run, among them [this one](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53299046338). One to seven programs ended before they could be read |
| 37 deliberate mistakes in copies of the code | 36 noticed | [33 at first](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53288519916), and three more [with the checks that were added for them](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53294362087). The last one took away a check for administrator rights. Everything still passed, because the first full look refuses in the same way, so that check is gone |
| Full Rust suite | PASS | [All CI jobs](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53299046350) and the [rehearsal of a release](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53299046356); locally 296 passed, eight intentionally ignored |
| The full Rust suite again and again, on twelve computers with Windows Server | 61 of 61 runs PASS | [These runs](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53299046389). [Before](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53297567560), 2 of 64 had failed, because two tests sometimes took the same port. Now every test has ports of its own |
| A real AI tool, a laptop with Ubuntu, several hours | NOT RUN | M8.6 |
