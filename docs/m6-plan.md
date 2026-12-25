# M6 plan: controlled validation and release

Updated: 2026-12-25 (Asia/Calcutta)
State: M6.1 (privacy checks) is implemented. The other chunks are planned.

[Status](../PROJECT_STATUS.md) | [M5 plan](m5-plan.md) | [Privacy](privacy.md) | [Handoff](handoff/PROJECT-HANDOFF.md#10-m6-controlled-validation-and-release)

## Outcome and boundary

A version that a real competition can try: checked for what it reads and keeps, easy to
copy to a laptop, explained on one page for each side, measured, and with its limits
written down. M6 adds no new way of detecting anything.

## Chunks

| Chunk | Deliverable | Acceptance |
| --- | --- | --- |
| M6.1 | Privacy checks | **Implemented.** A page that says what the program reads, keeps and sends, and tests that hold the program to it, on the finished program and after a full run |
| M6.2 | Package and guides | One zip with the program, the licenses and a short guide for organizers and for participants, built by CI. It runs on a computer without developer tools. Removing it means deleting the folder |
| M6.3 | Measurements | On a declared list of programs: the time from start to alert, missed and false alerts, processor time, memory, the time of a scan and how the files grow. The tests fail when a target is missed |
| M6.4 | Acceptance and release | The postponed runs on real computers: Windows 11 as administrator, two computers on one network, and the open M2 and M3 desktop cases. Then the exact tested setups and the known limits are published |

M6.1 to M6.3 need no administrator rights on a desktop and no second computer. CI runs the
parts that need an administrator, on Windows Server. That is not evidence for Windows 11.

The targets for M6.3 come from the [README](../README.md#development-roadmap): at least
95% of supported tools noticed, less than 2% false alerts in ordinary use, and an alert
within five seconds.

## Still open

- **Linux.** The roadmap names Windows and Linux, and no Linux collector exists. The
  proposal is a first release for Windows only.
- **How long the organizers keep an event's data, and who may read it** (V1-D07).
- **Signing.** The program is not signed, so Windows can warn when a downloaded copy is
  started for the first time.
- Everything that the [M5 plan](m5-plan.md#still-open) lists as open.
