# M3 monitor integration cases

```powershell
cargo test --locked --offline --test monitor
cargo test --locked --offline --test reconciliation
cargo test --locked --offline --lib runtime::source::tests
cargo test --locked --offline --test processes live_events
```

| Case | Entry point and expected outcome |
| --- | --- |
| M3.3-CONSENT | WmiSource::new(false) refuses before a helper can start. |
| M3.3-DENIED | Fake start AccessDenied produces Unavailable, no baseline and no automatic retry. A real host run is recorded separately. |
| M3.3-LIVE | `live_events_include_a_known_program_where_windows_allows_them` runs harmless copies of the test program under known names, one from before the monitor starts and one from after. The real source must report the stop of both, and the start of the second, with the right PID. A standard account is denied, and the test then checks only that. In CI a denial fails the test. |
| M3.3-SCOPE | Stops of a program that was not seen, or of an earlier holder of the PID, do not count. A stop that is read before its own start follows that start. A stop pushed out of the list of waiting stops is reported as a queue overflow, and the stream goes on. |
| M3.5-LIFECYCLE | Injected clock demonstrates source startup, baseline, periodic rescan, deadline and owned cleanup. |
| M3.5-CANCEL | Cancellation before startup performs no source work. Stop during backoff prevents another attachment. |
| M3.5-RESCAN | Later snapshots preserve original baseline provenance and remain bounded and atomic. |
| M3.6-RECOVERY | Disconnect retries in a new generation with a fresh baseline, while historical gap stays set. |
| M3.6-EXHAUST | Retry exhaustion stays incomplete. Failed cleanup prevents another source attachment. |
| M3.6-STEADY | A source that fails again and again gets all its retries back whenever it worked for a minute after its first scan in between, and not after 59 seconds. A scan that takes a minute and then fails, the first or a later one, gives none back. Without retries it is never started again. |
| M3.6-OVERFLOW | Transport overflow remains typed loss and unknown source loss visibility remains distinct. |
| M3.7-PRIVACY | Runtime text/JSON omit synthetic raw identity and preserve NotIssued eligibility. |
| M3.7-CLI | Explicit consent, process scope, experimental source and bounded duration are required. Invalid values stay out of errors. |
| M3.5-HEALTH-BOUNDARY | `baseline_crossing_deadline_preserves_readiness_health_without_publishing_it`, `final_reconciliation_loss_survives_the_following_deadline_advance` and `event_received_at_deadline_cannot_create_reconciliation_evidence` use an injected clock to preserve accepted health across stop, retain a final capacity loss and reject evidence at the deadline. |
| M3.6-SHUTDOWN-LOSS | `shutdown_collects_sticky_overflow_after_a_rescan_crosses_deadline` delays the second snapshot past the deadline and exposes sticky overflow only after stop. Observable and unknown upstream loss modes must both retain QueueOverflow, Degraded health and exit 3 without draining events. |
| M3.3-HELPER-ERROR | `runtime::source::tests::helper_errors_preserve_failure_kind_without_receipts` exercises the real protocol parser with Failed, AccessDenied and unknown errors. `observation_failure_remains_failed_in_the_public_report` checks the public error and phase. |

The [December audit cases](runs/2026-12-12-project-audit.md) add cancelled
acquisitions, rejected baselines and rescans, helper exit status, watcher
cleanup and transport error classification.

Except for M3.3-LIVE, these are deterministic source/clock fixtures. Real receipt is
shown only on Windows Server in CI. Receipt on a Windows 11 desktop, loss notification,
cancellation under blocked OS calls and the Windows 11 corpus remain M3.8 desktop work.
