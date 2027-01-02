# M6 plan: controlled validation and release

Updated: 2026-12-27 (Asia/Calcutta)
State: M6.1 (privacy checks), M6.2 (package and guides), M6.3 (measurements), M6.5
(every Windows account), M6.6 (libraries) and M6.7 (audit fixes) are implemented. M6.4 is
planned.

[Status](../PROJECT_STATUS.md) | [M5 plan](m5-plan.md) | [Privacy](privacy.md) | [Handoff](handoff/PROJECT-HANDOFF.md#10-m6-controlled-validation-and-release)

## Outcome and boundary

A version that a real competition can try: checked for what it reads and keeps, easy to
copy to a laptop, explained on one page for each side, measured, and with its limits
written down. M6 adds no new way of detecting anything. It only looks in every Windows
account instead of one.

## Chunks

| Chunk | Deliverable | Acceptance |
| --- | --- | --- |
| M6.1 | Privacy checks | **Implemented.** A page that says what the program reads, keeps and sends, and tests that hold the program to it, on the finished program and after a full run |
| M6.2 | Package and guides | **Implemented.** One zip with the program, the licenses and a short guide for [organizers](guide-organizer.md) and for [participants](guide-participant.md), built by CI. The program needs no library that does not belong to Windows. Removing it means deleting the folder |
| M6.3 | Measurements | **Implemented.** On a declared list of programs: the time from start to alert, missed and false alerts, processor time, memory, the time of the check and how the files grow. The tests fail when a target is missed |
| M6.4 | Acceptance and release | The postponed runs on real computers: Windows 11 as administrator, two computers on one network, and the open M2 and M3 desktop cases. Then the exact tested setups and the known limits are published |
| M6.5 | Every Windows account | **Implemented.** A known AI tool raises an alert in whichever Windows account it runs, and also if it runs as a Windows service |
| M6.6 | Libraries | **Implemented.** No library with a known flaw. A [check](development.md#required-checks-for-each-feature-chunk) looks for new ones every week and whenever a library changes |
| M6.7 | Audit fixes | **Implemented.** Five findings of a review of the whole program. The monitor [keeps no list](decisions.md#the-monitor-keeps-no-list-of-programs-2026-12-27) that a long event could fill. A message without news makes the organizers' computer [write nothing](m5-plan.md#m51-rules). CI shows why a test failed. Text and JSON of a report take [each word](report-schema-v2.md#stable-spelling-and-meanings) from one place. `monitor` and `join` use [the same event source](decisions.md#one-source-of-live-events-2026-12-27) |

Only M6.4 needs administrator rights on a desktop or a second computer. CI runs the parts
that need an administrator, on Windows Server. That is not evidence for Windows 11.

The targets for M6.3 come from the [README](../README.md#development-roadmap): at least
95% of supported tools noticed, less than 2% false alerts in ordinary use, and an alert
within five seconds.

## M6.2: package and guides

| Piece | Behavior |
| --- | --- |
| [`scripts/package.ps1`](../scripts/package.ps1) | Builds the optimized program and the zip, and since 2027-01-02 [the package for Linux](m8-plan.md#m85-package-guide-measurements) too. It stops if the program needs a library that does not belong to Windows, or if a library in the program has no license file. Then it starts the program from an unpacked copy |
| The zip | The program, both guides as text files, this project's license, and the licenses of the libraries and of the Rust library |
| CI | Runs the program from start to end with the optimized build, then makes the zip with Visual C++ and keeps it with the run, under "Artifacts". GitHub shows its SHA-256 there, and downloading it needs a GitHub account. Nothing is released |
| The guides | A test checks that the program accepts their commands. The end-to-end test settles a case as the guide for organizers says |
| Closing the program's window | Asks it to end like Ctrl+C. Windows allows only a few seconds and can end it before it has finished, so the guide for participants says to use Ctrl+C. Before, Windows ended it at once, so nothing ended its trace |

There is no installer: the program is one file and needs none. On the organizers' computer
Windows keeps the firewall permission after the folder is gone.

Not shown yet: a start on a computer that never had developer tools, and a run in which
people follow the guides. Both belong to the [run on two computers](test-cases/m5.md#m5-on-two-computers).

## M6.3: measurements

`tests/measurements.rs` runs the real program and fails when a limit is passed. The numbers
come from [four runs](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51820478556) of the optimized program on 2026-12-25, as administrator, on
GitHub's computers: two with Windows Server 2022 and two with 2025. CI measures again each
time and prints the numbers in the log of the package job, in lines with `MEASURED`.

| What | How | Limit | Measured |
| --- | --- | --- | --- |
| Missed programs | Each run starts 60 stand-ins, twelve at once: harmless programs under the [24 known names](process-snapshots.md#known-program-names) | At least 95% noticed | 240 started, none missed |
| From start to alert | The same starts, until the participant's window shows the alert | 5 seconds | Usually 2.1 s, slowest 3.1 s |
| From start to the organizers' page | All twelve of a round | 5 seconds | Slowest 3.2 s, measured with a check that the rows of an earlier round could also satisfy. Since 2026-12-29 every round waits for rows of its own and fails above 5 seconds. A browser loads the page every 5 seconds, which can come on top |
| False alerts | Each run starts at least 149 ordinary programs, here 189: Git, Node, npm, Python, compilers, PowerShell and others | Less than 2% | 756 started, none caused an alert |
| Processor time | Both programs over the whole run | 2% of one processor | Participant at most 0.4%, organizer at most 0.3% |
| Memory | The most that each program used | 50 MB | Participant 8 MB, organizer 7 MB |
| The check at the start | From the `join` command until it has passed | None | At most 0.1 s. Since 2026-12-26 it also searches PATH: on a Windows 11 laptop it then usually took 0.05 s, and 0.2 s the first time |
| Files | Their size before and after | Ordinary work adds nothing | Nothing. 72 changes added 12 KB on the laptop and 8 KB at the organizer |
| Laptops for one organizer | 40 laptops send without a pause, all on one computer. Since 2026-12-26 eight of them at a time, because [one address gets 16 connections](m5-plan.md#m52-rules) | 200 laptops | An estimate: 469 or more, worked out from how fast the 40 were answered, for laptops that each send once every 5 seconds. 469 laptops were never connected. Measured with all 40 at a time; both ways gave about the same on a Windows 11 laptop. There the estimate rose from 1,700 to 4,200 on 2026-12-27, when messages without news stopped waiting for the disk |

These are counts for these lists on these computers, and not a statistical guarantee: the
starts repeat the same names and commands, so they are not independent. In each run only the
first stand-ins start in a verified session: the first alert ends the verification, and the
laptop is watched the same way afterwards.

The numbers do not show:

- That a real AI tool has one of the known names. The stand-ins only carry them. What is
  [not found at all](process-snapshots.md#known-program-names), such as a renamed program,
  is not in the count.
- How it is on Windows 11, on a slow laptop, or in a competition with an editor and a
  browser open. That belongs to M6.4.
- What a real network with many laptops does.

## M6.5: every Windows account

Before, only the AI tools of the participant's own Windows account counted. The maintainer
[decided](decisions.md#ai-tools-of-every-windows-account-count-2026-12-26) that all count.

| Situation | Behavior |
| --- | --- |
| A known AI tool runs in another account that is signed in, or as a Windows service | The same alert as in the participant's account. It does not say which account |
| Windows does not let the program open that tool. This is usual for another account, even as administrator | Its name and its start time from Windows' own list of programs are enough. Its file is not looked at |
| Such a tool starts | Noticed at once. If Windows does not name its file, the name comes from that list. If the name cannot be had from it, for instance because the program has ended, it counts as a lost event, as in the participant's account |
| A laptop still has a program from before this change | It cannot be verified, because it looks for less. A verification that it already has stays |

Shown in CI, on Windows Server: a stand-in that Windows itself runs in another session. A
second person who is signed in on Windows 11 is part of run 3 below.

## M6.4: what is left to run

Each of these needs a person at a real computer. In this order, because each builds on the
one before:

| Run | Needs | What it shows |
| --- | --- | --- |
| 1. The tests as administrator, below | One Windows 11 computer on which no AI tool runs | Live events, the whole run and the measurements on Windows 11 |
| 2. [Two computers](test-cases/m5.md#m5-on-two-computers), with the zip and both guides | A second Windows 11 computer, one Wi-Fi network, and an organizer who has never seen the page | That people can use it, from the double-click and the questions of Windows to the end, also with a screen reader, and a real connection that breaks and returns |
| 3. Real AI tools: start an event again as the guides say and grant verification. Then start each one that is at hand, look at the alert, close it. Start one of them in a second Windows account too, and switch back to the first | The two computers of run 2 | That the [known names](process-snapshots.md#known-program-names) are the real ones, and that every account counts |
| 4. A code editor with AI features | The same | What the program sees of it, for the decision on editors (V1-D05) |
| 5. The open cases of the [M2 checklist](m2-completion.md) and the [M3 plan](m3-plan.md) | A computer that may be restarted | Boot identity and the remaining variants |

For run 1, open a terminal as administrator in the project folder:

```powershell
$env:CI = '1'
cargo test --release --locked --test processes --test end_to_end --test measurements -- --nocapture
```

With `CI` set, the tests do not skip what needs an administrator. They take about three
minutes and start harmless programs under the names of AI tools. One of them runs as a
temporary scheduled task, which the test deletes. Windows starts it only on mains power. At
the end of the full run, a message about "ollama" comes in front: press OK.

After these runs and the one on a [Linux laptop](m8-plan.md#chunks), the first version is
published, with the exact tested setups and the known limits.

## Still open

- **Linux.** The participant's program has a package, but no run on a real laptop. That is
  the last step of the [M8 plan](m8-plan.md), and the first version waits for it.
- **Signing.** The program is not signed. Windows can warn when a downloaded copy is
  started. With Smart App Control, Windows
  [blocks](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/appcontrol)
  unsigned programs that it does not know, so such a laptop cannot take part. Both guides
  say to try it before the day.
- Everything that the [M5 plan](m5-plan.md#still-open) lists as open.
