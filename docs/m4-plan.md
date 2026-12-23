# M4 plan: session and audit

Updated: 2026-12-23 (Asia/Calcutta)
State: M4.1 is implemented as a library module with synthetic tests. Nothing in
the CLI uses it, and reports still say eligibility is NotIssued.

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
| M4.2 | Bounded local audit log and outbox | A transition and its outbox entry are saved together; crash, corrupt, full and replay cases pass; a restart never resumes Verified |
| M4.3 | Alerts for participant and organizers | A flag alerts both; installed tools are information only; repeats do not alert again |
| M4.4 | Synchronization contract | Versioned, bounded messages with ordered, repeat-safe delivery, tested without a server |
| M4.5 | Connect the monitor to the session | Reviewed session evidence reaches the controller; candidates can only request review; monitoring loss is visible |

## M4.1 rules

| Situation | Result |
| --- | --- |
| Preflight passed and the organizer grants the current revision | Verified |
| Prohibited tool, monitoring loss or audit loss while Verified | Suspended |
| The same before verification | Action Required, and the preflight must be repeated |
| Ambiguous tool, or a launch without a stable process identity | Action Required, never Suspended |
| An ambiguous tool ended a Verified session, and a tool is confirmed, or monitoring or the audit is lost, before an organizer decides again | Suspended, the same as in the other order. A new preflight does not change this |
| Lease expired, or the participant stopped monitoring, while Verified | Not Verified. Only a Verified session has a lease, so a lease expiry in any other status is ignored |
| Later evidence while Suspended or Under Review | Status stays; new evidence is still recorded |
| Organizer reinstates | Not Verified; a new preflight and grant are required |

A session remembers its evidence until it returns to Not Verified. After 1,024
pieces it keeps only evidence that changes the status. The rest is dropped, and
the caller is told so. A flood of launches cannot outdate an organizer's
decision. A tool that still runs after a reinstatement is found again.

Every applied change raises the revision. An organizer decision names the
revision it was based on, so a replayed decision, or one made before newer
evidence arrived, is rejected. The caller must authenticate the organizer and
match the decision to the session; that is M5 work.

The existing `DiagnosticClosure` rule approval is not session evidence. M4.5
needs a separate reviewed approval before a detection can suspend anyone.

## Decisions needed before M4.2

- Storage: an append-only file, or an embedded database such as SQLite, which
  adds a dependency.
- How long records are kept, the size limit, and deletion after the event
  (V1-D07).
