# Experimental Windows runtime diagnostic

The monitor command connects the runtime health reducer, baseline reconciler,
bounded source transport, timed rescans, recovery and a separate runtime report.
The Windows source is experimental WMI. A standard Windows 11 account is denied the
subscription, which stays an explicit unavailable result. On the Windows Server 2022 and
2025 machines in CI, which run as administrator, the start and the stop of a harmless
program with a known name arrive. Delivery on a Windows 11 desktop remains unvalidated.

## Commands and consent

```powershell
anti-ai-guard monitor --help
anti-ai-guard monitor --consent --processes --source wmi-experimental --duration-secs 30 --json
```

A finite duration of 1–3600 seconds is required. Rescans default to five seconds
and accept 1–60 seconds. Recovery defaults to two retries in a row and accepts 0–3.
Missing consent, scope or source and invalid arguments return 2 before collection.
The experimental command starts an owned hidden Windows PowerShell helper using
the current token. It never requests elevation or changes WMI access policy.

The source uses projected process ID, session ID and event-generation FILETIME.
Both subscriptions ask only for the [program names](process-snapshots.md#known-program-names)
that the process scan uses. Starts are limited to the helper's Windows session, and the
helper checks the session of each one again before emitting numeric metadata.
It requests no command lines, documents, SIDs or executable paths.

Stops are different. On Windows Server 2025, a stop carried session 0 instead of the
program's own session, and only the first 14 characters of its name. The helper therefore
accepts session 0 for stops and compares the shortened names. Such a stop can come from
another session, for example from a second signed-in user. It holds a PID and a time, and
the monitor counts it only for a program that it saw running or starting in its own
session, and only if the stop is not older. Starts and stops are read one after the other,
so a stop that comes first waits for its start. At most 64 stops wait. If another one
arrives, the oldest is dropped and the run reports a queue overflow, although monitoring
goes on, because that stop may have been one of this session's.

Subscription acceptance follows successful access to both event enumerators.
It remains separate from successful fixture delivery. The source reports unknown
loss visibility. WMI event time remains observation time and supplies no stable
process-creation identity. Event-only records keep missing identity explicit.
The underlying source's receipt scope still requires controlled desktop evidence.

## Lifecycle and limits

The driver confirms source acceptance, captures a baseline, reconciles events,
and performs timed current-session rescans. Rescans reuse M2's scan and public
report projection. Existing evidence survives a rescan. A capture that is not
[complete](process-snapshots.md#complete-scans) is a gap.
Only a completed baseline can complete startup. Every generation uses at most
256 pending records, 512 evidence instances, 4096 receipt IDs and 128 bytes per
boot token. The helper transport has 256 bounded messages and a 128-byte line cap.

Disconnect, source failure and overflow may retry with 100, 200 and 400 ms backoff
inside the remaining run duration. A source that worked for 60 seconds gets all its
retries back. AccessDenied and Unsupported end the attempt.
Every attachment gets a new generation and baseline. Earlier gaps remain in the
run summary. Failed cleanup stops recovery. Cancellation interrupts retry waits.
Synchronous OS calls and process cleanup remain cooperative timing limits.

For a competition session, `run_observed` also hands over the running tools and
every loss while the monitor runs. The [M4 plan](m4-plan.md#m45-rules) has the rules.
The command does not use it.

Deadline and cancellation are lifecycle states, separate from accepted evidence
health. Reports retain readiness or degradation even when a baseline or rescan
returns after the deadline. Late process events remain excluded from evidence.
Shutdown joins the reader before disposing its bounded receiver and reads sticky
transport loss separately. Known local QueueOverflow remains visible even when
upstream loss reporting is unknown. It does not drain late events to learn status.
The helper's Failed and AccessDenied errors retain their distinct report values.

The monitor checks the clock and cancellation after each source call. Events
returned at the deadline or after cancellation do not increase the receipt
count. A late or rejected snapshot cannot replace the last accepted report.
If the reconciler rejects a baseline, polling cannot start in that generation.

The helper reader limits each frame to 128 bytes including the newline.
Malformed frames report `InvalidMetadata`. Read failures and a disconnected
receiver report `TransportFailed`. Only a full queue reports `QueueOverflow`.
The first loss survives shutdown.

The source helper receives EOF on stop and disposes owned watchers. After a
two-second cooperative wait, the parent can terminate its owned helper and marks
cleanup incomplete. It never terminates a participant's observed application.
The helper attempts stop and disposal for each watcher even if an earlier
operation fails. A nonzero helper exit marks cleanup incomplete and prevents
another subscription attempt.

## Runtime report schema 1

The runtime report has `report_kind=runtime-diagnostic` and its own schema version
1. M2's schema version 2 remains the point-in-time contract. Runtime fields cover
source, scope, stopped state, stop reason, last active health, historical gap,
loss, latest source error and failure phase, cleanup outcome, generation/rescan
counts, event and evidence counts, elapsed time, completeness and eligibility.

Counters that may require full integer precision are decimal strings. Public
output omits raw boot tokens, helper output, paths and command lines. The optional
latest_snapshot embeds only M2's existing minimized public projection, including
its findings and coverage. Evidence-record count belongs to the final generation.
Historical gaps and total received events describe the whole invocation.

Text and JSON use the same minimized projection. Eligibility is always NotIssued.
Runtime exit 3 records incomplete, unknown, unavailable or cancelled observation.
A source with unknown loss visibility remains incomplete even after receiving
events. Exit 1 is an output failure. A finite synthetic source can exercise the
successful complete diagnostic branch in tests.

[Runtime tests](test-cases/m3-monitor.md)
[Source research](m3-source-review.md)
[Microsoft start schema](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/krnlprov/win32-processstarttrace)
[Microsoft stop schema](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/krnlprov/win32-processstoptrace)
