# Runtime diagnostic

`monitor` watches for a while which AI tools start and stop on this computer, and prints a
report. It has no organizer and no session. It uses the same event source and the same loop
as `join`, so it can test live events on a computer: if a known AI tool starts or stops
during the run, `received_events` counts it.
One case is not counted: a tool that ran before the monitoring began and stops while the
first scan is still reading.

| | Windows | Linux |
| --- | --- | --- |
| Source | [Event tracing](m5-plan.md#m54-rules) | The [messages of the kernel](m8-plan.md#m82-live-events) about programs |
| Needs | An administrator terminal | `sudo`. In a container and in WSL it says `Unsupported` |
| Shown in CI | On Windows Server 2022 and 2025, the start and the stop of a harmless program with a known name arrive | On Ubuntu 24.04 and 26.04 too, also from other accounts, from a container and in a flood of programs |
| Not shown yet | Windows 11 with administrator rights. A standard account is denied, and the report says so | A laptop with Ubuntu |
| Beside `join` | No: both use the same trace, and the later one takes it over. The other one then reports a gap, and a gap ends a participant's verification | Yes. Any number can watch at the same time |

## Commands and consent

```powershell
anti-ai-guard monitor --help
anti-ai-guard monitor --consent --processes --duration-secs 30 --json
```

On Linux, the second one is `sudo ./anti-ai-guard monitor` with the same options.

A finite duration of 1–3600 seconds is required. Rescans default to five seconds
and accept 1–60 seconds. Recovery defaults to two retries in a row and accepts 0–3.
Missing consent or scope and invalid arguments return 2 before collection.
The command needs administrator rights, but it never asks for them.

The source counts only starts and stops of the
[program names](process-snapshots.md#known-program-names) that the process scan uses, in
every account. What it reads is listed for [Windows](privacy.md#what-it-reads-on-the-laptop)
and for [Linux](privacy.md#what-it-reads-on-linux).

## Lifecycle and limits

The driver confirms source acceptance, captures a baseline, reads events,
and performs timed rescans. Rescans reuse M2's scan and public
report projection. A capture that is not
[complete](process-snapshots.md#complete-scans) is a gap.
Only a completed baseline can complete startup. The monitor counts the events but
[keeps no list](decisions.md#the-monitor-keeps-no-list-of-programs-2026-12-27) of them or
of programs, so a long run cannot fill one. Up to 1,024 events can wait for the monitor.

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
returns after the deadline. Late process events are not counted.
Shutdown waits for the reader and then asks for losses, so one that becomes known only as
the run ends still counts. On Linux, the reader first takes the messages that wait already.

The monitor checks the clock and cancellation after each source call. Events
returned at the deadline or after cancellation do not increase the event
count. A late snapshot cannot replace the last accepted report.
If a baseline fails, polling cannot start in that generation.

The first loss survives shutdown:

| Loss | On Windows | On Linux |
| --- | --- | --- |
| `InvalidMetadata` | An event that cannot be read | The same |
| `SourceReported` | Windows lost events or buffers | A number is missing between the messages. Or a program was there for a second or longer, and it was gone before its name was read |
| `TransportFailed` | Someone else stopped the trace | The connection to the kernel broke |
| `QueueOverflow` | More than 1,024 events waited for the monitor | The same, or the kernel's own queue was full |

On Linux, a program that ends within a second can be gone before its name is read. Nobody
uses an AI tool that quickly, so this is no loss. `too_short_to_read` counts these programs.
A tool can also make a copy of itself (`fork`), which is no start of a program and no event.
The tool has been reported by then, and the next full look finds the copy.

A trace that cannot be stopped marks cleanup incomplete and ends the run. The monitor never
ends an observed program.

## Runtime report schema 3

The runtime report has `report_kind=runtime-diagnostic` and its own schema version,
which is 3 since 2027-01-02. `source` is `event-tracing` on Windows and `process-connector`
on Linux, and `too_short_to_read` is new. Version 1 also had `evidence_records`, and the
source and the health of the
[removed WMI source](decisions.md#one-source-of-live-events-2026-12-27). M2's report has its
own number and remains the point-in-time contract. Runtime fields cover
source, scope, stopped state, stop reason, last active health, historical gap,
loss, latest source error and failure phase, cleanup outcome, generation, rescan
and event counts, elapsed time, completeness and eligibility.

Counters that may require full integer precision are decimal strings. Public
output omits raw boot tokens, paths and command lines. The optional
latest_snapshot embeds only M2's existing minimized public projection, including
its findings and coverage.
Historical gaps and total received events describe the whole invocation.

Text and JSON use the same minimized projection. Eligibility is always NotIssued.
Runtime exit 0 is a complete run, and a test expects it of the real command as
administrator in CI. Exit 3 records incomplete, unavailable or cancelled observation.
Exit 1 is an output failure.

[Runtime tests](test-cases/m3-monitor.md) and [those for Linux](test-cases/m8.md#m82-live-events)
[Source research](m3-source-review.md)
