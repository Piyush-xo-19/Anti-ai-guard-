# M5 plan: organizer workflow

Updated: 2026-12-24 (Asia/Calcutta)
State: M5.1 (the organizers' store), M5.2 (enrollment and the encrypted connection),
M5.3 (the organizers' screen), M5.4 (live events) and M5.5 (the participant's command)
are implemented. No run with two computers has happened yet; its
[steps](test-cases/m5.md#m5-on-two-computers) are written.

[Status](../PROJECT_STATUS.md) | [Sync contract](sync-contract-v1.md) | [M4 plan](m4-plan.md) | [Decision](decisions.md#m5-starts-with-live-events-and-two-computers-2026-12-24)

## Outcome and boundary

An organizer on their own computer sees the status and alerts of each participant's
laptop, and grants verification, opens a review or reinstates. The participant sees
the same alerts. Nothing closes, blocks or changes anything on a participant's laptop.

## Decided for the first test

- A session needs live process events; regular scans alone are not enough. The
  WMI source of M3 could not tell whether it missed events, so M5.4 added one that can.
  It needs administrator rights.
- Participant and organizer use two computers on one network, so the connection must
  be encrypted and authenticated.

A full test from start to end is possible only after M5.5.

## Chunks

| Chunk | Deliverable | Acceptance |
| --- | --- | --- |
| M5.1 | The organizers' store and rules | **Implemented.** Messages of the real agent code are stored, confirmed and judged; only fitting decisions are offered |
| M5.2 | Enrollment and encrypted connection | **Implemented.** One join file for each participant; an organizer command that listens and an agent client; wrong or missing credentials are refused |
| M5.3 | Organizer screen | **Implemented.** A page that only the organizer's computer can open: participants, alerts, changes and the fitting decisions. Built before M5.2 |
| M5.4 | Live events that report their own losses | **Implemented.** An ETW source whose lost events are counted, tested as administrator in CI. Built before M5.2 |
| M5.5 | Participant command | **Implemented.** Check, watch, send and show alerts. The run from start to end on two computers has not happened |

## M5.1 rules

The organizers' rules of the [sync contract](sync-contract-v1.md#rules-for-the-organizer-side),
in `src/organizer.rs`.

| Situation | Result |
| --- | --- |
| A message that is over 64 KiB, malformed, with an unknown field or value, with over 4 KiB of IDs and names in one change, for another session or version, or from a participant who is not enrolled | Refused. Nothing is stored |
| A change arrives | It is stored before it is confirmed. Nothing past what the message carried, or past a jump inside it, is confirmed |
| A revision arrives again with the same content | Ignored |
| A message says nothing new, as most do | Nothing is written to the disk. When a laptop was last heard from is only kept in memory |
| A revision arrives again with other content | Both are kept, and the session is marked altered |
| A laptop says that it is verified without the organizers' grant, also after a grant that was dropped before the laptop took it, or no longer suspended or under review without their reinstatement | Not believed. It counts as not verified, or as still suspended or under review, and the session is marked altered. Only a reinstatement is offered, and it counts without the laptop, whose log may be a new one |
| A laptop is suspended or under review and could not save that, and then starts again without it | It counts as still suspended or under review until a reinstatement. The session is not marked altered for that |
| A revision is skipped, or the laptop says that changes are stored which are not | The session is marked as having a gap |
| The laptop's revision stays below the stored one for 10 seconds, or was below it when the organizer's program was started again | The session is marked as a lost log, the older status is not taken, and no decision is offered. The page says how to go on: with the old log file, or with a new enrollment |
| No message for 30 seconds, or none since the organizer's program was started | The status is no longer current |
| A verified laptop reports again after a silence of 30 seconds or more | The time is added to its earlier silences and kept. What came before a restart of the organizer's program is not counted, and neither is the silence of a laptop that only says it is verified |
| A change is an alert | It is open until the laptop takes a decision that was made after the change arrived. An older one does not count, whatever the revisions say. Stopping, starting again or a new check does not answer it, and neither does a decision that was dropped |
| Someone sets the clock of the organizer's computer | These times stay right. They are measured with the time since the program started. The computer's clock only gives the times that people read |
| A decision | Offered only if it fits the newest status that the laptop reported, and the change behind that status has arrived. Refused if something happened after the organizer looked: a report stored a change or moved the laptop's revision, which a repeated report does not, or another decision was made. The same decision again adds nothing. A grant also needs a current session, a passed check at that revision and the same tool catalog. It is repeated until the revision moves on. It is dropped sooner if the laptop's history changed or it could no longer be offered, in one step with storing the report that shows this. It goes out only with a report that has its revision and leaves the laptop nothing unsent |

Each event has one SQLite file, open in one program at a time. It holds what the
messages hold, and every decision with its time, also one that was dropped or replaced.
All of it can be read again. More than 20,000 stored changes for one participant are refused.

An event must go on with its current file, never with an older copy. A copy misses later
decisions, and changes that the laptops no longer send because they were confirmed. Nothing may
show that: a session is marked as having a gap only if a revision is missing. The laptop's own
log still holds its changes.

## M5.2 rules

`enroll --database PATH [--new] --address IP:PORT --out FILE` adds one participant, and
with [`--seats`](m7-plan.md#m71-seats) a whole room.
`organizer --database PATH --listen IP:PORT` takes their laptops' messages beside the
screen. The code is in `src/connection.rs`: TLS 1.3 with rustls and a certificate made
for each event.

| Situation | Result |
| --- | --- |
| Enrolling | A random ID and a secret token, written with the organizer's address and the event's certificate to a new join file. A file is never written over |
| A laptop with its join file | Its message is stored and answered |
| A wrong token, an unknown ID, or no encryption | Nothing is stored and there is no reply |
| Another computer posing as the organizer | The laptop refuses it: it trusts only the event's certificate |
| A slow or silent connection | Dropped after 10 seconds. At most 64 are open at once, and 16 from one address, so that one address cannot keep the others out. Several addresses together still can, also when one computer has them all. All laptops then turn silent on the screen |
| The organizer changes a decision that is already on its way | The laptop can still take the first one, and then the second one is dropped. The screen shows the laptop's new status, and the organizer can decide again |

- The join file is a participant's secret. Whoever holds it can report as that laptop,
  so it goes to that participant only.
- The event database holds the certificate's private key and every token. It stays on
  the organizer's computer.
- Only one program can use the database, so enroll before starting the organizer. To
  add a laptop later, stop the organizer, enroll and start it again.
- The first time the organizer listens, Windows asks to let it through the firewall.
  Allow private networks only.

## M5.3 rules

`anti-ai-guard organizer --database PATH [--new] [--port N]` serves the screen of one
event and prints its address. `--new` starts the event's database; without it the file
must exist. The code is in `src/screen.rs`.

| Situation | Result |
| --- | --- |
| A request from this computer with the key in the address | The page |
| No key or a wrong one, or an address under another name | Refused |
| A participant needs attention: action required, suspended, under review, a damaged or lost log, or verified and silent | Listed first |
| An alert is still open, but the status no longer shows it, for example because the participant stopped | Needs attention too, and is listed next, with a sentence that says so. Someone who left stays there: a laptop that no longer runs the program takes no decision |
| A laptop was silent while it was verified, and is back | Listed after those, with the total time |
| A decision that the laptop would accept | Offered as a button. A queued one is shown until the laptop takes it. Every decision so far stays in view with its time |
| Someone presses a button | A page asks whether this is the right participant. The decision is made only when they press again there, because the list can move just before a click |
| A decision from a page that is out of date | Not taken, and the page says so |
| The same change several times in a row, for example because one app is many processes | One line with the first and the last time and the number |
| A long history | The 20 newest lines, and every older alert. After 1,000 alerts only the newest 1,000 are shown, with a sentence that says so |
| Text from a laptop | Shown as text, never as part of the page |

Since [M7.3](m7-plan.md#m73-a-page-for-a-full-room), only those who need someone are shown in
full. Everyone else takes one line, with a link to the rest.

The page has no scripts and reloads every 5 seconds. It listens on `127.0.0.1` only, for
at most 16 connections at once. A request has 5 seconds to arrive.
The key changes each time the organizer command starts; anyone who can read this
computer's screen or browser history can use it until then. Times in the table are the
laptop's clock, and those of decisions the organizer's. Both are in the time zone of the
organizer's computer.

## M5.4 rules

`src/runtime/etw.rs` reads the process events of Windows event tracing. The calls to
Windows are in `src/runtime/etw.c`, compiled by `build.rs`.

| Situation | Result |
| --- | --- |
| No administrator rights | Access denied, and nothing is watched |
| A known AI program starts, in any Windows session | A start event with the PID, the creation time and, if Windows gave one, the boot token, and a finding that asks an organizer to look, also if the program ends before the next scan. If the watch ends just then, the finding comes without the event |
| It stops | A stop event, which the monitor only counts. Stops of other processes are dropped. So is a stop just when a scan finds the program for the first time; the finding itself is reported |
| It starts or stops just while a scan runs | The scan goes on, and the monitoring too |
| Windows reports lost events or buffers, its own queue is full, or an event cannot be read | A monitoring gap, which ends verification. The monitor starts a new trace, at most three times in a row |
| Someone else stops the trace | Noticed, and reported as a gap, also when it happens as the run ends |
| The watch ends | Windows gets up to 2 seconds to report the last starts. If it takes longer, that is a gap |
| A second monitor starts | It takes the trace over, and the first one reports a gap. Only one can watch. The first one's next attempt takes the trace back, so then both report gaps |
| A trace is left over from a run that crashed | Stopped, and a new one is started |

Of a start the source reads the program path, never a command line. It saves and reports
nothing about other programs. An administrator of the laptop can still stop or change the
trace; not every kind of tampering is noticed.

## M5.5 rules

`join --consent --file FILE` is the participant's command, and it needs administrator
rights. The log is beside the join file, or at `--log PATH`. Since
[M7.4](m7-plan.md#m74-start-with-a-double-click), a double-click starts the same. Its loop
is `src/participant.rs`, with the check of `watch::preflight`, the live events of M5.4 and
the connection of M5.2. The check covers
the running programs, and the installation places given with `--bin-root`,
`--npm-prefix` or `--include-path`. The last one means the folders in PATH, at most the
last 32. An entry that cannot be searched is skipped and stops nobody from joining,
because installed tools are only information.

| Situation | Result |
| --- | --- |
| The check passed | Recorded with the installed tools that it found, and sent once the first scan of the watch is accepted, so that no grant reaches a laptop that is not watched yet. The participant is told to wait for an organizer |
| Ctrl+C during the check | Neither a pass nor a failure is recorded, only that the participant stopped. A tool that the check saw before that is still reported |
| The watch reports something | Recorded, told to the participant if it is an alert, and sent at once |
| A detail of a running tool cannot be read, for example because it runs from a USB stick | The tool is reported like any other, and the watch goes on |
| A message to the organizers hangs | What the watch finds is still saved and told at once. The organizers get it with the next message that gets through |
| Nothing new | A message at a fixed interval, shorter than the organizers' 30 seconds |
| The organizers cannot be reached, or their reply makes no sense | The participant is told once, and again when they are back. The watch and the record continue |
| An organizer's decision arrives | Applied if it still fits, and the participant is told |
| The participant's window takes no output, for example while they select text in it | The watch and the reports go on. The lines follow later |
| A long record is unsent, for example after the network was down | The messages follow each other at once until all of it has arrived |
| The run ends | The rest is sent the same way. After three messages that achieve nothing, with pauses of 2.5 and 5 seconds between them, the participant is told to show the laptop. A save that fails with the last reply is sent as well. If a save fails during the run, `join` ends with exit code 3 |

One run lasts 8 hours unless `--duration-secs` says otherwise, at most 24, or until
Ctrl+C. Closing the window counts as Ctrl+C, but Windows then allows only about five
seconds to send the rest. Starting it again with the same log continues the session,
and the restart is reported. It scans the processes every 10 seconds. A failed event source
is started again up to three times in a row. One that then works for a minute after its first scan gets all three
back, so failures that are hours apart do not end the watch. Every gap is reported, and `join` then ends with exit code 3. The connection
runs beside the watch, so a slow network delays neither the watch nor an alert on the laptop.

## Still open

- Organizer accounts, and a reason for each decision. The first screen is for one
  organizer on their own computer.
- The 30 seconds were chosen for testing (V1-D04). How long an event's data is kept, and
  what a longer silence means, was decided on 2027-01-01 in the
  [M7 plan](m7-plan.md#decisions-in-this-plan).
- After a gap in the watch, the session cannot be verified again before the next run, because
  only the start of a run does the check that this needs.
- Everything that the [M4 plan](m4-plan.md#still-open) lists as open.
