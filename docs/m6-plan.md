# M6 plan: controlled validation and release

Updated: 2026-12-25 (Asia/Calcutta)
State: M6.1 (privacy checks) and M6.2 (package and guides) are implemented. The other
chunks are planned.

[Status](../PROJECT_STATUS.md) | [M5 plan](m5-plan.md) | [Privacy](privacy.md) | [Handoff](handoff/PROJECT-HANDOFF.md#10-m6-controlled-validation-and-release)

## Outcome and boundary

A version that a real competition can try: checked for what it reads and keeps, easy to
copy to a laptop, explained on one page for each side, measured, and with its limits
written down. M6 adds no new way of detecting anything.

## Chunks

| Chunk | Deliverable | Acceptance |
| --- | --- | --- |
| M6.1 | Privacy checks | **Implemented.** A page that says what the program reads, keeps and sends, and tests that hold the program to it, on the finished program and after a full run |
| M6.2 | Package and guides | **Implemented.** One zip with the program, the licenses and a short guide for [organizers](guide-organizer.md) and for [participants](guide-participant.md), built by CI. The program needs no library that does not belong to Windows. Removing it means deleting the folder |
| M6.3 | Measurements | On a declared list of programs: the time from start to alert, missed and false alerts, processor time, memory, the time of a scan and how the files grow. The tests fail when a target is missed |
| M6.4 | Acceptance and release | The postponed runs on real computers: Windows 11 as administrator, two computers on one network, and the open M2 and M3 desktop cases. Then the exact tested setups and the known limits are published |

M6.1 to M6.3 need no administrator rights on a desktop and no second computer. CI runs the
parts that need an administrator, on Windows Server. That is not evidence for Windows 11.

The targets for M6.3 come from the [README](../README.md#development-roadmap): at least
95% of supported tools noticed, less than 2% false alerts in ordinary use, and an alert
within five seconds.

## M6.2: package and guides

| Piece | Behavior |
| --- | --- |
| [`scripts/package.ps1`](../scripts/package.ps1) | Builds the optimized program and the zip. It stops if the program needs a library that does not belong to Windows, or if a library in the program has no license file. Then it starts the program from an unpacked copy |
| The zip | The program, both guides as text files, this project's license, and the licenses of the libraries and of the Rust library |
| CI | Runs the program from start to end with the optimized build, then makes the zip with Visual C++ and keeps it with the run, under "Artifacts". GitHub shows its SHA-256 there, and downloading it needs a GitHub account. Nothing is released |
| The guides | A test checks that the program accepts their commands. The end-to-end test settles a case as the guide for organizers says |
| Closing the program's window | Asks it to end like Ctrl+C. Windows allows only a few seconds and can end it before it has finished, so the guide for participants says to use Ctrl+C. Before, Windows ended it at once, so nothing ended its trace |

There is no installer: the program is one file and needs none. On the organizers' computer
Windows keeps the firewall permission after the folder is gone.

Not shown yet: a start on a computer that never had developer tools, and a run in which
people follow the guides. Both belong to the [run on two computers](test-cases/m5.md#m5-on-two-computers).

## Still open

- **Linux.** The roadmap names Windows and Linux, and no Linux collector exists. The
  proposal is a first release for Windows only.
- **Other Windows sessions.** An AI tool of a second account that is signed in at the same
  time, or one that runs as a Windows service, raises no alert. That limit comes from M2,
  which had no administrator rights. The proposal is to report these tools too.
- **How long the organizers keep an event's data, and who may read it** (V1-D07).
- **Signing.** The program is not signed. Windows can warn when a downloaded copy is
  started. With Smart App Control, Windows
  [blocks](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/appcontrol)
  unsigned programs that it does not know, so such a laptop cannot take part. Both guides
  say to try it before the day.
- Everything that the [M5 plan](m5-plan.md#still-open) lists as open.
