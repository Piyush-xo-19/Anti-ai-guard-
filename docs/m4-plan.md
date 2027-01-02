# M4 plan: session and audit

Updated: 2026-12-30 (Asia/Calcutta)
State: M4.1 to M4.5 are implemented as library modules with synthetic tests, and the
participant's command `join` of [M5](m5-plan.md#m55-rules) uses them. M4.6 is part of every
process scan. Reports still say eligibility is NotIssued.
M4 is not finished: see [what is still open](#still-open).

[Status](../PROJECT_STATUS.md) | [Architecture](architecture-v1.md) | [Decision](decisions.md#m4-starts-before-m2-and-m3-close-2026-12-23)

## Outcome and boundary

M4 turns observations into a session status, keeps a small local record of why
it changed, and produces alerts for the participant and the organizers. It does
not close, block or change anything on the participant's device. The server,
enrollment, leases and the organizer screen belong to M5.

## Chunks

| Chunk | Deliverable | Acceptance |
| --- | --- | --- |
| M4.1 | Pure session state machine | **Implemented.** Published transitions, suspension that only an organizer decision clears, stale decisions rejected, repeats suppressed without hiding new launches |
| M4.2 | Bounded local audit log and outbox | **Implemented.** A transition and its outbox entry are saved together; crash, corrupt, full and replay cases pass; a restart never resumes Verified |
| M4.3 | Alerts for participant and organizers | **Implemented** as rules and wording; `join` and the organizers' page show them. A flag alerts both; installed tools are information only; repeats do not alert again |
| M4.4 | Synchronization contract | **Implemented** on the agent's side; the [connection of M5](m5-plan.md#m52-rules) carries the messages. Versioned, bounded messages with ordered, repeat-safe delivery and no boot tokens, tested without a server |
| M4.5 | Connect the monitor to the session | **Implemented** and tested with a stand-in for the Windows source. An exact match of one of the four pinned versions is session evidence (2026-12-27); everything else can only request review; monitoring loss is visible |
| M4.6 | Detect running chat apps and local AI | **Implemented** by program name, and tested with harmless copies under such names, not with the real apps. A match asks for a review and never suspends |

## M4.1 rules

| Situation | Result |
| --- | --- |
| Preflight passed and the organizer grants the current revision | Verified |
| Prohibited tool, monitoring loss or audit loss while Verified | Suspended |
| The same before verification | Action Required, and the preflight must be repeated |
| Ambiguous tool, or a launch without a stable process identity | Action Required, never Suspended |
| An ambiguous tool ended a Verified session, and a tool is confirmed, or monitoring or the audit is lost, before an organizer decides again | Suspended, the same as in the other order. A new preflight does not change this |
| Lease expired, the participant stopped monitoring, or the planned monitoring time is over, while Verified | Not Verified. Only a Verified session has a lease, so a lease expiry in any other status is ignored |
| Later evidence while Suspended or Under Review | Status stays; new evidence is still recorded |
| Organizer reinstates | Not Verified; a new preflight and grant are required |

A session remembers its evidence until it returns to Not Verified. After 1,024
pieces it keeps only evidence that changes the status or raises an alert: at most
two more per tool, one for monitoring loss and one for audit loss. The rest is
dropped, and the caller is told so. A flood of launches cannot outdate an
organizer's decision or hide a second tool. A tool that still runs after a
reinstatement is found again.

Every applied change raises the revision. An organizer decision names the
revision it was based on, so a replayed decision, or one made before newer
evidence arrived, is rejected. The caller must authenticate the organizer and
match the decision to the session; that is M5 work.

The `DiagnosticClosure` rule approval is not session evidence. A rule needs the
separate `SessionEvidence` approval before it can suspend anyone.

## M4.2 rules

Each session has one SQLite file. A saved change is one row, which is both the
audit record and the outbox entry, so they are always saved together.

| Situation | Result |
| --- | --- |
| A change is saved | It takes effect, then waits in the outbox until the organizers confirm it |
| A change cannot be saved: size limit, full disk, file error, or more than 4 KiB of IDs and names | It does not take effect and gets no revision. Verification ends, and nothing more is accepted until the log is reopened |
| The log is reopened but has no room for the restart | It says that it has failed and accepts nothing more, but what it holds can still go to the organizers |
| The agent restarts | The restart is saved as a change. Verified becomes Not Verified; Action Required, Suspended and Under Review stay. An earlier preflight no longer counts |
| The log is missing | An error, never a clean new session |
| The log cannot be read, its changes do not fit together, it is larger than the limit, or it belongs to another session or version | Refused, and its saved changes are left as they are for a person to look at |
| A second agent opens a log in use | Refused |
| The organizers confirm a revision | Everything up to it leaves the outbox. An unknown or repeated revision is ignored |

A row holds the revision, time, status and cause. For tool evidence it also
holds the tool ID, rule ID, boot token, PID and process start time. A passed
preflight lists the AI tools that are installed but not running. No row holds a
path, file name, user name or command line. The boot token, PID and start time
stay on the device; the M4.4 messages leave them out.

Limits:

- A log stops at 1 MiB. In a local trial 13,412 changes with short synthetic
  values fit. A log that reaches the limit cannot support verification.
- A session ID has at most 128 bytes. With a very long one, a full log could no
  longer save what the organizers confirmed.
- Damage in a part of the file that holds no saved change is not noticed. If a
  save was interrupted, SQLite undoes it the next time the log is opened, also in
  a log that is then refused. That needs write access and the `-journal` file, so
  the two files must stay together. If SQLite finds the journal but cannot undo
  the save, the log does not open. Without the journal it cannot know of the
  interrupted save, so a log that opens is no proof that it was undone.
- The log is not tamper-proof. The laptop's owner can make a careful edit or
  remove the last changes, and only a copy already sent to the organizers would
  show it.
- A change that could not be saved is lost at the next restart. The session then
  comes back unverified, but without that evidence. If the lost change was a
  suspension, a new preflight and grant are enough to continue. The maintainer
  [accepted this](decisions.md#a-restart-alerts-but-does-not-suspend-2026-12-24),
  so that a crash does not suspend anyone.
- The log shows when the agent started again, not exactly when it stopped. The
  gap can begin at any time after the previous change.

The organizers delete their data [30 days after the event](m7-plan.md#decisions-in-this-plan),
unless they told the participants otherwise. Participants delete the log with its folder when the organizers say so. Deleting a session's
record means deleting its file and the `-journal` file beside it. Nothing deletes them today.

## M4.3 rules

An alert always goes to the participant and the organizers together. Everything
else is information.

| Change | Alert |
| --- | --- |
| First sign of a tool, ambiguous or confirmed | Yes |
| A tool confirmed after it was only ambiguous | Yes |
| More processes of a tool that was already reported | No. They are saved as evidence |
| Monitoring loss or audit loss | Yes, once until the session is cleared |
| Lease expired, participant stopped, planned time over, or agent restarted | Only when it ends a Verified session |
| Preflight passed, with the list of installed tools | No |
| Organizer decisions | No |

A session is cleared when it returns to Not Verified. A tool that is still
running after that alerts again.

One alert per tool matters because a single app can start many processes.

The organizers get the saved change itself, marked as an alert or not. The
participant's wording is in `src/alert.rs`. It says what was seen and what to do
next, and never that anyone cheated.

If a change cannot be saved, the caller gets an error instead of a change. The
organizers see it as `log_failed` in the next message, and `watch::observe` tells
the participant once. After a restart, `watch::reopen` does that, and it also passes
on the alert for a verified session that the restart ended.

## M4.4 rules

The [sync contract](sync-contract-v1.md) lists every field and what the organizer
side must do with it. In short:

- One message carries the current status and the oldest unconfirmed changes: up to
  100, and no more than fit in 64 KiB. Without changes it is a heartbeat.
- The agent repeats a change until the organizers confirm it. The revision gives
  the order and makes a repeat harmless.
- A reply can confirm changes and carry one organizer decision. A reply that breaks
  the contract changes nothing.
- When the log fails, the message says so and names the last saved revision. A
  decision made about that state is refused, also after a restart.

Enrollment, credentials, encryption, retry timing and expiry are M5 work.

## M4.5 rules

The monitor hands over what it finds while it runs. `src/watch.rs` turns that into
session changes, and alerts into text for the participant.

| Found by a scan or the monitor | What the session gets |
| --- | --- |
| A running tool, confirmed by a rule that is approved as session evidence | A prohibited tool |
| A running tool known only by its name, matched by any other rule, without a stable process identity, or closed again during the scan | An ambiguous tool, so an organizer has to look |
| An installed tool that is not running | Information on a passed check |
| A scan that [may have missed a program](process-snapshots.md#complete-scans), or a source that fails, loses events, or cannot tell whether it lost any | Monitoring loss, also if the monitor recovers |
| The participant stops the monitor, or its planned time is over | The end of the verification, without a flag |

A check before the session passes only when the process scan is
[complete](process-snapshots.md#complete-scans) and no AI tool runs. A tool that ends
during the scan is an ambiguous tool, or it is not reported at all, because it does not
run any more. Which of the two depends on what Windows still tells about it. A gap in the
list of installed tools blocks nothing, because that list is information.

Every scan reports again what still holds. If an organizer clears a session while
the tool is still running, the next scan flags it again.

The four built-in rules for Windows are approved as session evidence since 2026-12-27
([decision](decisions.md#an-exact-version-match-counts-as-proof-2026-12-27)), so a match suspends
a verified session. They match four exact versions only; any other version is found by
name, which asks an organizer to look. The approval is a field of each rule in
`catalog/artifacts.json`, and a test makes a new rule need the same decision. The four
[for Linux](artifact-identity.md#on-linux) do not have it, so they ask an organizer to look.

Limits:

- A scan sees what is running at that moment. Live events are not matched to
  tools, so a tool that starts and closes between two scans is missed.
- The scan knows tools by the [names of their programs](process-snapshots.md#known-program-names).
  A renamed program, or one that is not on that list, is missed.
- The watch of `join` lasts 8 hours unless it is told otherwise, at most 24, and the
  verification ends with it.
- Nothing is watched before the monitor starts. The participant's watch of M5 starts
  right after the check, so what runs only in the moment between them is not seen. The
  first scan of the watch sees what still runs.
- If an organizer's decision cannot be saved, `sync::receive` returns an error, and
  `join` tells the participant.
- Nothing sends `Signal::LeaseExpired` ([V1-D03](decisions.md#open-architecture-decisions)).
  It does not say which lease ended. Whoever sends it has to check that, because a late
  timer from an old lease would end a newer verification.

## M4.6 rules

The process scan also looks for common AI chat apps and local AI runtimes. The
[list of program names](process-snapshots.md#known-program-names) has the source of each
name, and says what is not found.

| Running program | Result |
| --- | --- |
| A name on the list | A candidate. A report asks for a review, and a session gets an ambiguous tool, so an organizer has to look |
| Several programs of one tool | One alert, as in the [M4.3 rules](#m43-rules). Ollama can cause two, because it also runs `llama-server.exe` |
| Node, Python, Git, a compiler, or an unknown name | Nothing |

- A match says that the program runs, not that somebody used it. Some of these programs
  start with Windows. The event rules should ask participants to quit them before the
  check.
- The [monitor](runtime-monitor.md) watches for the same names.

## Still open

- **Which further versions may suspend someone?** The four exact-file rules for Windows do
  since 2026-12-27. Those for Linux and every newer version need the same decision (V1-D09).
- How long an event's data is kept, and how a participant sees an alert, was decided on
  2027-01-01 in the [M7 plan](m7-plan.md#decisions-in-this-plan).
- The connection to the monitor ran against real processes only on the Windows Server
  machines of CI, and the program names were not checked against the real apps. Both are
  postponed desktop checks.
