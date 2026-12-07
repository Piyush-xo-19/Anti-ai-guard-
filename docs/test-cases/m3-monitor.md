# M3 monitor integration cases

```powershell
cargo test --locked --offline --test monitor
cargo test --locked --offline --test reconciliation
```

| Case | Entry point and expected outcome |
| --- | --- |
| M3.3-CONSENT | WmiSource::new(false) refuses before a helper can start. |
| M3.3-DENIED | Fake start AccessDenied produces Unavailable, no baseline and no automatic retry. A real host run is recorded separately. |
| M3.5-LIFECYCLE | Injected clock demonstrates source startup, baseline, periodic rescan, deadline and owned cleanup. |
| M3.5-CANCEL | Cancellation before startup performs no source work. Stop during backoff prevents another attachment. |
| M3.5-RESCAN | Later snapshots preserve original baseline provenance and remain bounded and atomic. |
| M3.6-RECOVERY | Disconnect retries in a new generation with a fresh baseline, while historical gap stays set. |
| M3.6-EXHAUST | Retry exhaustion stays incomplete. Failed cleanup prevents another source attachment. |
| M3.6-OVERFLOW | Transport overflow remains typed loss and unknown source loss visibility remains distinct. |
| M3.7-PRIVACY | Runtime text/JSON omit synthetic raw identity and preserve NotIssued eligibility. |
| M3.7-CLI | Explicit consent, process scope, experimental source and bounded duration are required. Invalid values stay out of errors. |

These are deterministic source/clock fixtures. Successful real Windows receipt,
source-side filtering behavior, loss notification, cancellation under blocked OS
calls and the Windows 10/11 corpus remain M3.8 desktop work.
