# M5 plan: organizer workflow

Updated: 2026-12-24 (Asia/Calcutta)
State: M5.1 (the organizers' store) and M5.4 (live events) are implemented and not yet
used by the CLI. Nothing listens on a network, and there is no screen or participant
command yet.

[Status](../PROJECT_STATUS.md) | [Sync contract](sync-contract-v1.md) | [M4 plan](m4-plan.md) | [Decision](decisions.md#m5-starts-with-live-events-and-two-computers-2026-12-24)

## Outcome and boundary

An organizer on their own computer sees the status and alerts of each participant's
laptop, and grants verification, opens a review or reinstates. The participant sees
the same alerts. Nothing closes, blocks or changes anything on a participant's laptop.

## Decided for the first test

- A session needs live process events; regular scans alone are not enough. The
  current WMI source cannot tell whether it missed events, so M5.4 adds one that can.
  It needs administrator rights.
- Participant and organizer use two computers on one network, so the connection must
  be encrypted and authenticated.

A full test from start to end is possible only after M5.5.

## Chunks

| Chunk | Deliverable | Acceptance |
| --- | --- | --- |
| M5.1 | The organizers' store and rules | **Implemented.** Messages of the real agent code are stored, confirmed and judged; only fitting decisions are offered |
| M5.2 | Enrollment and encrypted connection | One join file for each participant; an organizer command that listens and an agent client; wrong or missing credentials are refused |
| M5.3 | Organizer screen | A page that only the organizer's computer can open: participants, alerts, changes and the fitting decisions |
| M5.4 | Live events that report their own losses | **Implemented.** An ETW source whose lost events are counted, tested as administrator in CI. Built before M5.2 |
| M5.5 | Participant command | Check, watch, send and show alerts, from start to end on two computers |

## M5.1 rules

The organizers' rules of the [sync contract](sync-contract-v1.md#rules-for-the-organizer-side),
in `src/organizer.rs`.

| Situation | Result |
| --- | --- |
| A message that is over 64 KiB, malformed, with an unknown field or value, with over 4 KiB of IDs and names in one change, for another session or version, or from a participant who is not enrolled | Refused. Nothing is stored |
| A change arrives | It is stored before it is confirmed. Nothing past what the message carried, or past a jump inside it, is confirmed |
| A revision arrives again with the same content | Ignored |
| A revision arrives again with other content | Both are kept, and the session is marked altered |
| A revision is skipped, or the laptop says that changes are stored which are not | The session is marked as having a gap |
| The laptop's revision stays below the stored one for 10 seconds, or was below it when the organizer's program was started again | The session is marked as a lost log, the older status is not taken, and no decision is offered |
| No message for 30 seconds, or none since the organizer's program was started | The status is no longer current |
| Someone sets the clock of the organizer's computer | These times stay right. They are measured with the time since the program started. The computer's clock only gives the times that people read |
| A decision | Offered only if it fits the newest status that the laptop reported, and the change behind that status has arrived. Refused if something happened after the organizer looked: a report stored a change or moved the laptop's revision, which a repeated report does not, or another decision was made. The same decision again adds nothing. A grant also needs a current session, a passed check at that revision and the same tool catalog. It is repeated until the revision moves on. It is dropped sooner if the laptop's history changed or it could no longer be offered, in one step with storing the report that shows this. It goes out only with a report that has its revision and leaves the laptop nothing unsent |

Each event has one SQLite file, open in one program at a time. It holds what the
messages hold, and every decision with its time, also one that was dropped or replaced.
All of it can be read again. More than 20,000 stored changes for one participant are refused.

An event must go on with its current file, never with an older copy. A copy misses later
decisions, and changes that the laptops no longer send because they were confirmed. Nothing may
show that: a session is marked as having a gap only if a revision is missing. The laptop's own
log still holds its changes.

## M5.4 rules

`src/runtime/etw.rs` reads the process events of Windows event tracing. The calls to
Windows are in `src/runtime/etw.c`, compiled by `build.rs`.

| Situation | Result |
| --- | --- |
| No administrator rights | Access denied, and nothing is watched |
| A known AI program starts in this Windows session | A start event with the PID, the creation time and, if Windows gave one, the boot token, and a finding that asks an organizer to look, also if the program ends before the next scan or the watch ends just then |
| It stops | A stop event, for the monitor's own record. Stops of other processes are dropped. So is a stop just when a scan finds the program for the first time; the finding itself is reported |
| It starts or stops just while a scan runs | The scan goes on, and the monitoring too. This is the same with the older event source |
| Windows reports lost events or buffers, its own queue is full, or an event cannot be read | A monitoring gap, which ends verification. The monitor starts a new trace, at most three times |
| Someone else stops the trace | Noticed, and reported as a gap, also when it happens as the run ends |
| The watch ends | Windows gets up to 2 seconds to report the last starts. If it takes longer, that is a gap |
| A second monitor starts | It takes the trace over, and the first one reports a gap. Only one can watch. The first one's next attempt takes the trace back, so then both report gaps |
| A trace is left over from a run that crashed | Stopped, and a new one is started |

Of a start the source reads the program path, never a command line. It saves and reports
nothing about other programs. An administrator of the laptop can still stop or change the
trace; not every kind of tampering is noticed.

## Still open

- How long the organizers keep the data, and who may read it (V1-D07).
- Organizer accounts, and a reason for each decision. The first screen is for one
  organizer on their own computer.
- The 30 seconds were chosen for testing (V1-D04), and a long network failure during
  a competition has no rule yet.
- One run of the monitor lasts at most an hour. Each time it starts to watch, it takes at most
  4,096 events and keeps at most 512 processes. One more is a gap. The watch goes on, but the
  session needs a new check before an organizer can verify it again. The participant command
  (M5.5) has to cover a whole event, and must not do that check in a run with such a gap.
- Everything that the [M4 plan](m4-plan.md#still-open) lists as open.
