# M8.1 running programs on Linux run

- Date: 2027-01-02 (Asia/Calcutta)
- Revision: `6d1fc8fc7ff536e7a7f9896d25a6c7a853636464`. On GitHub's Ubuntu it ran with a
  temporary workflow on top, which is not part of the project
- Hosts: GitHub-hosted Ubuntu 24.04.5 and 26.04.1, x64, both with kernel 7.0, as a standard
  user and as administrator; GitHub-hosted Windows Server 2022 and 2025; Windows 11 build
  26300, x64, standard user
- Toolchain: Rust 1.99.1, `x86_64-unknown-linux-gnu`, MSVC on Windows Server and
  `x86_64-pc-windows-gnu` locally
- Procedure: [M8.1 cases](../m8.md#m81-running-programs)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M8.1-NAMES, M8.1-ACCOUNT, M8.1-HIDDEN, M8.1-FILES, M8.1-ENDED | PASS | [Both versions of Ubuntu](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53284489018) |
| M8.1-START, M8.1-RULES, M8.1-REPORT | PASS | The same, and locally on Windows |
| 31 deliberate mistakes in copies of the code | 30 noticed | The same run, and [one again in another form](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53285010274). Not noticed: reading the start time only once. It matters if a process number goes to another program while the scan reads, and no test can bring that about |
| Full Rust suite | PASS | [All CI jobs](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53284489016); locally 296 passed, eight intentionally ignored |
| A real AI tool, a laptop with Ubuntu, a real WSL | NOT RUN | The first two are part of M8.6. Of WSL, only the name of its kernel was made up |

An earlier trial found a file that the privacy page did not name: the C library reads the
memory map of the program itself. The page has it now.
