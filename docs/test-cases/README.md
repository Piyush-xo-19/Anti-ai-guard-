# Test cases and run records

Start here to see what is being tested, how to reproduce it, and what remains
open. The [acceptance plan](../acceptance-plan.md#4-acceptance-cases) defines the
expected behavior and the original case IDs. The [M2 case index](m2.md) maps work
to those IDs, executable tests, and evidence. The
[M3.1 lab index](m3-1.md) describes the deleted labs for Windows source access and ETW delivery.
The [M3.2 case index](m3-2.md) covers the synthetic runtime contracts.
The [M3.4 cases](m3-4.md) were removed with their module.

The [monitor case index](m3-monitor.md) covers the command, lifecycle, recovery and runtime output.
The [M4 case index](m4.md) covers the session state, the audit log, the alerts, the
sync contract, the connection to the monitor, and the detection of chat apps and local AI.
The [M5 case index](m5.md) covers the organizers' side, the connection, the screen, the participant loop and the live events.
The [M6 case index](m6.md) covers the privacy checks, the package, the measurements, every Windows account and the libraries.
The [M7 case index](m7.md) covers the seats, the alerts, the page for a full room, the start with a double-click, the page after the event and the release step.
The [M8 case index](m8.md) covers Linux.

## Latest runs

| Date | Run | Outcome |
| --- | --- | --- |
| 2027-01-02 | [M8.5 package, guide and measurements on Linux](runs/2027-01-02-m8-5-package.md) | The package starts on a fresh Ubuntu 24.04 and 26.04, and an alert usually comes 0.05 seconds after a tool starts, PASS in CI. No real laptop, and nobody has followed the guide |
| 2027-01-02 | [M8.4 installed tools and exact versions on Linux](runs/2027-01-02-m8-4-installed.md) | On Ubuntu 24.04 and 26.04 the real Codex, Claude Code and OpenCode are found as installed, and recognized by their exact versions while they run, PASS in CI. No login and no real laptop |
| 2027-01-02 | [M8.3 the participant's program on Linux](runs/2027-01-02-m8-3-participant.md) | On Ubuntu 24.04 and 26.04 one command takes part in an event, from the check to a new start after a review, and a closed terminal ends it cleanly, PASS in CI. No real laptop, and nobody has followed the guide |
| 2027-01-02 | [M8.2 live events on Linux](runs/2027-01-02-m8-2-live-events.md) | On Ubuntu 24.04 and 26.04 a monitor hears of stand-ins as they start, also between 2,000 short programs, and says when it missed something, PASS in CI. No real AI tool and no real laptop |
| 2027-01-02 | [M8.1 running programs on Linux](runs/2027-01-02-m8-1-running-programs.md) | On Ubuntu 24.04 and 26.04 a scan finds stand-ins under every known name, in another account and in a container, and says so where it cannot see everything, PASS in CI. No real AI tool and no real laptop |
| 2027-01-02 | [M7.6 release rehearsal](runs/2027-01-02-m7-6-release.md) | The zip that passed the checks would go into the draft, PASS in CI. No tag and no draft was made |
| 2027-01-02 | [M7.5 summary page](runs/2027-01-02-m7-5-summary.md) | One page has every change and every decision of an event, PASS locally and in CI. Nobody has used it after a real event, and it was not printed |
| 2027-01-02 | [M7.4 double-click](runs/2027-01-02-m7-4-double-click.md) | A yes and the join file beside the program lead to monitoring, PASS in CI as administrator. Without the yes the join file is not read, PASS locally and in CI. No real double-click on Windows 11 and no question of Windows |
| 2027-01-02 | [M7.3 full room](runs/2027-01-02-m7-3-full-room.md) | With 100 made-up laptops, the alerts are at the top and the page answers in 0.1 seconds, PASS locally and in CI, also with 40 made-up laptops on one computer. No real room and no real screen reader |
| 2027-01-02 | [M7.2 alerts](runs/2027-01-02-m7-2-alerts.md) | An alert rings once for the organizers and comes in front for the participant, PASS locally and in CI as administrator. No real run on Windows 11 and no real room |
| 2027-01-01 | [M7.1 seats](runs/2027-01-01-m7-1-seats.md) | One command enrolls a room and the page shows the seats, PASS locally and in CI, also with 40 made-up laptops on one computer. No second computer and no real room |
| 2026-12-27 | [M6.7 audit fixes](runs/2026-12-27-m6-7-audit-fixes.md) | 5,000 programs in ten made-up minutes are no loss, and messages without news write nothing, PASS locally and in CI. The real `monitor` command ends with a complete report as administrator in CI. No long event with real programs was run |
| 2026-12-26 | [M6.6 libraries](runs/2026-12-26-m6-6-libraries.md) | The audit fails with the old serde_json and passes with the new one, PASS in CI. The weekly run starts once it is on main |
| 2026-12-26 | [M6.5 every Windows account](runs/2026-12-26-m6-5-every-account.md) | A known name in another Windows session is found, live and by a scan, PASS as administrator on Windows Server in CI. No second person signed in, and no Windows 11 as administrator |
| 2026-12-25 | [M6.3 measurements](runs/2026-12-25-m6-3-measurements.md) | All limits PASS with harmless programs under known names on Windows Server in CI. No real AI tool, and no Windows 11 as administrator |
| 2026-12-25 | [M6.2 package and guides](runs/2026-12-25-m6-2-package.md) | The zip, the commands in the guides and settling a case PASS in CI. Nobody has followed the guides yet, and no computer without developer tools was used |
| 2026-12-25 | [M6.1 privacy checks](runs/2026-12-25-m6-1-privacy.md) | The finished program, and the files, organizers' page and participant's lines of a full run PASS as administrator on Windows Server in CI; no desktop as administrator |
| 2026-12-24 | [M5.5 participant command](runs/2026-12-24-m5-5-join.md) | From join to a flagged program PASS as administrator on Windows Server in CI; no desktop or second computer |
| 2026-12-24 | [M5.2 encrypted connection](runs/2026-12-24-m5-2-connection.md) | Exchange, refusals and commands PASS on this computer's own address; no second computer |
| 2026-12-24 | [M5.5 participant loop](runs/2026-12-24-m5-5-participant.md) | Grant, alert and lost-connection cases PASS locally, with a made-up event source |
| 2026-12-24 | [M5.3 organizers' screen](runs/2026-12-24-m5-3-screen.md) | Access, display and decisions PASS locally, also looked at in one browser with made-up participants |
| 2026-12-24 | [M5.4 live events](runs/2026-12-24-m5-4-etw-source.md) | Events as administrator PASS on Windows Server in CI, denied on a standard Windows 11 account. No loss was forced |
| 2026-12-24 | [M5.1 organizers' store](runs/2026-12-24-m5-1-organizer-store.md) | The organizers' rules PASS with the real agent code and messages passed in memory; no network or screen exists yet |
| 2026-12-23 | [M4.6 chat apps and local AI](runs/2026-12-23-m4-6-chat-and-local-ai.md) | Detection by program name PASS with harmless copies. Real start and stop events PASS on Windows Server in CI, denied on a standard Windows 11 account. No real app was run |
| 2026-12-23 | [M4.5 monitor and session](runs/2026-12-23-m4-5-monitor-session.md) | Findings and monitoring loss reach a session PASS with a stand-in for the Windows source; no real source or tool was used |
| 2026-12-23 | [M4.4 sync contract](runs/2026-12-23-m4-4-sync-contract.md) | Message contract PASS against a stand-in for the organizers; no network or server exists yet |
| 2026-12-23 | [M4.3 alert rules](runs/2026-12-23-m4-3-alerts.md) | Alert rules and participant wording PASS with synthetic changes; nothing is shown or sent yet |
| 2026-12-23 | [M4.2 audit log](runs/2026-12-23-m4-2-audit-log.md) | Nine tests on real database files PASS, including a killed writer; full disk and power cut not run |
| 2026-12-23 | [M4.1 session state](runs/2026-12-23-m4-1-session-state.md) | 13 synthetic session tests PASS after the review fixes; not connected to any detection |
| 2026-12-23 | [NEG-02 full-session Node/npm rerun](runs/2026-12-23-neg-02-node-npm.md) | Two of two attempts PASS with complete coverage; other NEG-02 tools not run |
| 2026-12-20 | [Protected app image](runs/2026-12-20-protected-image.md) | Denied app image no longer makes the session scan Partial |
| 2026-12-12 | [Repository audit and regressions](runs/2026-12-12-project-audit.md) | Windows fixtures, monitor boundary checks, process identity and synthetic evidence validation |
| 2026-12-09 | [M3 runtime review regressions](runs/2026-12-09-m3-review-fixes.md) | 76 focused tests pass; deadline health and shutdown loss fixed; desktop delivery still denied |
| 2026-12-07 | [M3 monitor checks](runs/2026-12-07-m3-monitor.md) | Selected tests pass; host subscription denied; full local fixture suite blocked |
| 2026-11-24 | [M3.4 synthetic reconciliation](runs/2026-11-24-m3-4-reconciliation.md) | 11 reconciliation cases and 131 total tests PASS; live integration pending |
| 2026-11-16 | [M3.2 synthetic runtime contracts](runs/2026-11-16-m3-2-runtime-contracts.md) | Nine runtime fixtures PASS; elevated Windows delivery deferred |
| 2026-11-15 | [M3.1 ETW lab preparation](runs/2026-11-15-m3-1-etw-lab.md) | Strict build and host controls PASS; elevated delivery NOT RUN |
| 2026-11-15 | [M3.1 Windows 11 permission results](runs/2026-11-15-m3-1-access.md) | WMI start/stop subscriptions and ETW session creation denied |
| 2026-11-14 | [Windows 11 resume on build 26300.9974](runs/2026-11-14-windows-11-resume.md) | Resume PASS after a fresh checkpoint on the updated build |
| 2026-11-14 | [Windows 11 owned-process validation](runs/windows-11-owned-control.md) | Owned Node/npm, CLI privacy and cooperative cancellation passed; full session remains incomplete |
| 2026-11-14 | [Windows 11 restart and desktop checks](runs/2026-11-14-windows-11.md) | Restart, default suite and pinned tool subcases PASS; benign Node/npm BLOCKED by partial coverage |
| 2026-11-06 | [Four package launchers and benign Node/npm](../validation/launcher-regression-2026-11-06.json) | Five passing subcases on the earlier Windows 11 build |

Earlier trials remain in the [validation archive](../validation/README.md).
Executable integration tests stay in [`tests/`](../../tests/), and Rust unit
tests stay beside the code they exercise. This folder holds the human-readable
case index and dated run records.

## How to maintain this folder

For each change, add or update the case in its milestone index. Reuse the
acceptance ID where one exists; give distinct variants their own subcase labels.
List the setup, command or test entry point, and expected outcome. Mark an
active check as **IN PROGRESS** until it has a recorded outcome, then link its
dated run in [`runs/`](runs/).

For each run, record its date, exact revision, whether the checkout was clean,
OS release/build and inspection mode when relevant, expected and actual
results, and what the evidence covers. Use **PASS**, **FAIL**, **BLOCKED**,
**NOT RUN**, or **NOT APPLICABLE** with a reason. A partial subcase or fixture
pass does not close its parent desktop row. Add a new run when rerunning a case
so earlier results remain traceable to their original build and source.

Publish only synthetic inputs and minimized evidence. Raw reports, logs,
participant paths/arguments and private checkpoint data stay outside Git.
