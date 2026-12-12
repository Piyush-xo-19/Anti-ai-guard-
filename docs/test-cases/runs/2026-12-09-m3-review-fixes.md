# M3 runtime review regressions on 9 December 2026

Source revision: [1028f91](https://github.com/Piyush-xo-19/Anti-ai-guard-/commit/1028f91c14b02eaa37981ecd7220a0f5f45b6eee), based on ce8cfec in [PR #56](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/56).
The reviewed source files were tested in the maintainer's working tree, which
also contains the separate handoff documentation. GitHub publication uses the
connector because local Git metadata writes are restricted. The evidence
follow-up changes documentation only.

## Scope and corrections

- Keep accepted readiness/reconciliation health independent of terminal stop.
- Preserve a final ReconciliationLimit when the next clock read reaches deadline.
- Exclude process evidence received at or after the deadline.
- Read sticky transport loss after shutdown joins its reader, without draining
  late events. Keep the receiver alive through the join to avoid false send loss.
- Preserve helper Failed and AccessDenied errors as separate public values.
- The Windows-only import issue was already fixed in ce8cfec. The parser is now
  compiled on Windows and in unit tests, including Linux's shared-code checks.

## Commands and outcomes

Local environment: Windows 11 registry release 26H2, build 26300.9974, native x64,
StandardUser, pinned Rust 1.99.1 Windows GNU.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo build --locked --offline
# RUSTDOCFLAGS=-D warnings
cargo doc --no-deps --locked --offline
cargo test --locked --offline --lib --test monitor --test runtime --test reconciliation
cargo test --locked --offline
anti-ai-guard monitor --consent --processes --source wmi-experimental --duration-secs 3 --retries 0 --json
```

| Check | Expected | Actual |
| --- | --- | --- |
| Formatting, strict Clippy, locked build, strict rustdoc | No errors | PASS |
| Focused library/runtime/monitor/reconciliation selection | Preserve existing contracts and new boundary cases | PASS: 76 tests, four explicit opt-in ignores |
| Monitor fixture count | Existing eight plus five boundary/error regressions | PASS: 13 monitor tests |
| Real helper protocol parser | Failed stays Failed, denial stays AccessDenied, errors consume no receipts | PASS: one new source unit test |
| Final reconciliation loss | Degraded and ReconciliationLimit survive the next deadline advance | PASS |
| Delayed baseline | Unknown readiness remains ContinuityUnknown; unfinished observable baseline cannot become Healthy | PASS |
| Deadline event | No evidence insertion or reconciliation loss from a late event | PASS |
| Delayed rescan with sticky overflow | QueueOverflow, Degraded, historical gap and exit 3 for observable and unknown sources | PASS |
| Full default local suite | Complete all existing fixtures | BLOCKED: inventory fixture cannot access its approved test root through restricted ancestors; first assertion fails, then seven cases encounter the shared poisoned lock. No inventory code or guards changed. |
| Actual current-token WMI attempt | Typed denied result if subscription is unavailable; owned cleanup | AccessDenied during Subscription, one generation, zero events/rescans/evidence, no baseline, cleanup true, elapsed 640 ms, NotIssued, incomplete, exit 3 |
| Successful desktop delivery/scope/loss and active cleanup | Controlled source and real Windows ground truth | NOT RUN: subscription remains denied; no automatic elevation or access-policy changes |
| Windows 10 and broader Windows 11 runtime matrix | Documented desktop acceptance cases | NOT RUN: Windows 10 VM remains deferred; other desktop cases remain open |

Hosted full-suite CI and completed CodeRabbit review must be checked on the final
PR head. The local permission-denial result is not successful event delivery.
These changes do not complete M3 or establish runtime performance targets.

[Case index](../m3-monitor.md) | [Runtime contract](../../runtime-monitor.md)
