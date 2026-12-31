# Sync contract, version 1

Updated: 2026-12-24 (Asia/Calcutta)
State: implemented on the agent's side in `src/sync.rs` and on the organizers' side
in `src/organizer.rs`, and carried by the encrypted connection in
`src/connection.rs`. No run between two computers has happened.

[M4 plan](m4-plan.md) | [Architecture](architecture-v1.md#11-synchronization-protocol)

The agent sends a message, and the organizers answer with a reply. Both are JSON
text. The commands `join` and `organizer` use version 1, so any change to a field or a
name needs a new version number.

## Message from the agent

One message is both the heartbeat and the delivery of changes. `changes` is empty
when the organizers have confirmed everything.

```json
{
  "version": 1,
  "session_id": "example-session",
  "catalog_version": "example-catalog",
  "revision": 3,
  "log_failed": false,
  "status": "Suspended",
  "changes": [
    {
      "revision": 3,
      "at_ms": 1798025400000,
      "status": "Suspended",
      "cause": "ProhibitedExecution",
      "alert": true,
      "tool_id": "claude-code",
      "rule_id": "example.rule",
      "installed": null
    }
  ]
}
```

| Field | Meaning |
| --- | --- |
| `session_id` | Given at enrollment, at most 128 bytes. It must be a random value, not a name |
| `catalog_version` | The built-in rules that decide which running tools are reported: the approved builds and the program names, in one value. Null if they cannot be read |
| `revision` | The last change saved on the laptop |
| `log_failed` | A change could not be saved. `status` already counts that, but `revision` does not |
| `status` | NotVerified, Verified, ActionRequired, Suspended or UnderReview |
| `changes` | The oldest unconfirmed changes, in order, at most 100, and only as many as fit in 64 KiB. The rest follow in later messages |
| `changes[].at_ms` | The laptop's clock, in UTC milliseconds. For people to read, not for ordering |
| `changes[].status` | The status after this change |
| `changes[].cause` | PreflightPassed, ProhibitedExecution, AmbiguousExecution, MonitoringUnavailable, AuditUnavailable, LeaseExpired, ParticipantStopped, MonitoringEnded, AgentRestarted, GrantVerification, OpenReview or Reinstate |
| `changes[].alert` | True: tell the organizers now. False: information |
| `changes[].tool_id`, `rule_id` | Set for the two execution causes, otherwise null |
| `changes[].installed` | AI tools that are installed but not running. Set for PreflightPassed, otherwise null |

The boot token, PID and process start time stay on the laptop. An organizer who
needs them can find the change in the local log by its revision. A message never
holds a path, file name, user name or command line.

## Reply from the organizers

```json
{
  "version": 1,
  "session_id": "example-session",
  "acknowledged": 3,
  "decision": {
    "revision": 3,
    "action": "OpenReview"
  }
}
```

| Field | Meaning |
| --- | --- |
| `acknowledged` | Every change the agent sent up to this revision is stored. Optional |
| `decision` | GrantVerification, OpenReview or Reinstate, with the revision the organizer was looking at. Optional |

The agent refuses a whole reply that is longer than 4 KiB, malformed, has an
unknown field, or names another version or session.

## Rules for the organizer side

1. Accept messages only from the enrolled agent, over an encrypted connection.
   Refuse anything longer than 64 KiB, and a change whose tool ID, rule ID and
   installed names pass 4 KiB, counting 3 bytes more for each name. An agent saves
   no such change.
2. Store a change when its revision is one more than the last stored one. If the
   revision jumps, changes are missing: store it and show the gap. If the revision
   is already stored, ignore an equal change. A different one means that the
   laptop's log was changed: show that too.
3. Confirm a revision only after storing it, and nothing past the last change of a
   message that carries changes, or past a jump between its changes. The agent
   repeats unconfirmed changes and never sends confirmed ones again.
4. Messages can arrive late. Take the status from the one with the highest
   `revision`. For equal revisions, `log_failed: true` is the newer one. Keep showing
   that a change could not be saved, also after a later message says `false`: that one
   comes from a program that started again, and the change is still missing. If the
   revision stays below the last stored one for 10 seconds, part of the laptop's
   log is gone: show that, do not trust the status, and offer no decision.
5. Take a decision only when the change at the agent's revision is stored, and no
   change and no other decision was stored after the organizer looked. Repeat it until
   a change with it arrives or the revision moves on. That is harmless, because the agent
   rejects an old revision. Drop it sooner if the laptop's history changed, or a
   later report would no longer allow it to be offered. Send it only with a message
   that has its revision and leaves the agent nothing unsent: one without changes,
   or whose last change has that revision. An older copy of a log can reach the same
   revision with other content, which shows only as its changes arrive.
6. Silence is not good news. A status must expire when messages stop. When a verified
   laptop is back, show how long it was silent.
7. A message is a claim from the participant's own laptop, not proof.
8. Check `catalog_version` before granting verification. An agent with older rules
   does not know newer tools.
9. An alert is open until the agent takes a decision that was made after the alert
   arrived: the change after the decision's revision has that decision as its cause.
   Go by the order of arrival, because a changed log can send a new alert under an old
   revision. A new status alone does not answer an alert, because the participant can
   cause one by stopping the agent.
10. Only the organizers verify, reinstate and end a review, so check these statuses against
    their own decisions. Take `Verified` only at the revision after their grant, and only
    if the grant was not dropped before that. Once `Suspended` or `UnderReview` is stored,
    take only these two until they decide to reinstate. An agent keeps to this by itself. A
    report that does not comes from a changed program or log: show that, go on with what
    the decisions say, and offer nothing but a reinstatement. It counts from the moment
    they decide it, because an agent with a new log refuses it. A `Suspended` or
    `UnderReview` that comes with `log_failed: true` lasts in the same way, although no
    change carries it. One with a revision below that of their last reinstatement is late,
    and settled. An honest agent forgets it when it starts again, and can have a new grant
    before a late one arrives, so that alone is no sign of a changed program or log.

An agent also refuses a decision that does not fit the status, such as a grant
when the last change is not a passed preflight. It does not report the refusal, so
an organizer screen should offer only decisions that fit.

## Not in this contract

Enrollment, credentials and encryption are the [M5.2 rules](m5-plan.md#m52-rules). The
organizers' [store](m5-plan.md#m51-rules) lets a status expire after 30 seconds of
silence, and the [participant loop](m5-plan.md#m55-rules) sends again after a failure.
