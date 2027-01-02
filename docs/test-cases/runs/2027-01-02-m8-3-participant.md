# M8.3 the participant's program on Linux run

- Date: 2027-01-02 (Asia/Calcutta)
- Revision: `f9b5f6e001e97e9eb255a7a6330ee18b77edcb31`. On GitHub's computers it ran with a
  temporary workflow on top, which is not part of the project
- Hosts: GitHub-hosted Ubuntu 24.04.5 and 26.04.1, x64, both with kernel 7.0, as
  administrator and as a standard user; GitHub-hosted Windows Server 2022 and 2025; Windows 11
  build 26300, x64, standard user
- Toolchain: Rust 1.99.1, `x86_64-unknown-linux-gnu`, MSVC on Windows Server and
  `x86_64-pc-windows-gnu` locally
- Procedure: [M8.3 cases](../m8.md#m83-the-participants-program)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M8.3-EVENT, M8.3-COMMAND, M8.3-ALERT, M8.3-CLOSED, M8.3-FILES | PASS | [Both versions of Ubuntu](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53302384639) |
| M8.3-PRIVACY, M8.3-SAME | PASS | The same, and locally on Windows |
| 12 deliberate mistakes in copies of the code | All noticed | The same run. [At first](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53298410210), one was not: a bell that also goes into a pipe. There is a check for it now |
| Full Rust suite | PASS | [All CI jobs](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53302384500) and the [rehearsal of a release](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53302384576); locally 296 passed, eight intentionally ignored |
| A laptop with Ubuntu, a person who follows the guide, a real AI tool | NOT RUN | M8.6 |

In the first of these runs, M8.3-FILES failed on Ubuntu 26.04 because of the test itself.
`strace` writes a call in two lines if another thread interrupts it, and the test took the
second line for a file. It leaves these lines out now.

After the review, `adb0330` corrected three mistakes of the program. A tool was not found if
its first thread had ended and others went on. If listening could not start again, programs
that were too short to read counted twice. And an alert that had left the newest hundred
could ring again. Each has a test, and the same checks
[passed again](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53305217813) on
both versions of Ubuntu. Four more deliberate mistakes in these places were all noticed.
