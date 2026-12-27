# M3 monitor integration cases

```powershell
cargo test --locked --offline --test monitor
cargo test --locked --offline --lib runtime
cargo test --locked --offline --test processes where_windows_allows
```

| Case | Entry point and expected outcome |
| --- | --- |
| M3.3-CONSENT | `EtwSource::new(false)` refuses before a trace can start. |
| M3.3-DENIED | Fake start AccessDenied produces Unavailable, no baseline and no automatic retry. A real host run is recorded separately. |
| M3.3-LIVE | The cases of the [event source](m5.md#m54-live-events). A standard account is denied, and the tests then check only that. In CI a denial fails them. |
| M3.5-LIFECYCLE | Injected clock demonstrates source startup, baseline, periodic rescan, deadline and owned cleanup. |
| M3.5-CANCEL | Cancellation before startup performs no source work. Stop during backoff prevents another attachment. |
| M3.5-RESCAN | `late_or_cancelled_rescan_preserves_last_accepted_report`: a rescan that is late or cancelled does not replace the last report. |
| M3.5-MANY | `any_number_of_programs_is_no_loss`: 5,000 programs start during a run of ten minutes. All are counted, nothing is reported as lost, and the report is complete. |
| M3.6-RECOVERY | Disconnect retries in a new generation with a fresh baseline, while historical gap stays set. |
| M3.6-EXHAUST | Retry exhaustion stays incomplete. Failed cleanup prevents another source attachment. |
| M3.6-STEADY | A source that fails again and again gets all its retries back whenever it worked for a minute after its first scan in between, and not after 59 seconds. A scan that takes a minute and then fails, the first or a later one, gives none back. Without retries it is never started again. |
| M3.6-OVERFLOW | A full queue is a typed loss. It still counts after the source recovered, so the run is not complete. |
| M3.7-PRIVACY | Runtime text/JSON omit synthetic raw identity and preserve NotIssued eligibility. |
| M3.7-CLI | Explicit consent, process scope and bounded duration are required. Invalid values stay out of errors. |
| M3.7-LIVE | `the_monitor_command_watches_where_windows_allows_it` runs the real command for five seconds. As administrator the report is complete and the exit code 0. A standard account gets AccessDenied and 3. |
| M3.5-HEALTH-BOUNDARY | `baseline_crossing_deadline_preserves_readiness_health_without_publishing_it` and `an_event_received_at_the_deadline_is_not_counted` use an injected clock to preserve accepted health across stop and to leave out an event at the deadline. |
| M3.6-SHUTDOWN-LOSS | `shutdown_collects_sticky_overflow_after_a_rescan_crosses_deadline` delays the second snapshot past the deadline and exposes sticky overflow only after stop. The run must retain QueueOverflow, Degraded health and exit 3 without draining events. |
| M3.3-ERROR | `observation_failure_remains_failed_in_the_public_report` checks the public error and phase. |

The [December audit cases](runs/2026-12-12-project-audit.md) add cancelled
acquisitions and failed baselines. Their cases of the WMI helper are
[gone with it](../decisions.md#one-source-of-live-events-2026-12-27).

Except for the two LIVE cases, these are deterministic source/clock fixtures. Real receipt is
shown only on Windows Server in CI. Receipt on a Windows 11 desktop, loss notification,
cancellation under blocked OS calls and the Windows 11 corpus remain M3.8 desktop work.
