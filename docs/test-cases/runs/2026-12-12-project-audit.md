# Repository audit · 12 December 2026

The audit started from [57e5907](https://github.com/Piyush-xo-19/Anti-ai-guard-/commit/57e5907de25d29f16c6c896c0a40405f5baecb97).
All paths, identifiers, watcher failures and cancellation signals in the
regressions are synthetic or belong to the test fixtures. The two PowerShell
checks do not start a live collector.

## Cases and expected outcomes

| Case | Reproduction and pass condition | Entry point |
| --- | --- | --- |
| INV-32 | Keep a reader open on a fixture ancestor with read, write and delete sharing allowed. The child still produces one indicator. An actual conflicting file writer reports SharingConflict. Junctions stay outside scope. | `cargo test --test inventory` |
| INV-36 | Start with a zero total budget, then exhaust the budget on the first manifest. No further roots or probes run and every skipped scope records BudgetExceeded. | `cargo test --lib exhausted_total_budget` |
| INV-39/40 | Use separate path components containing percent signs, then a single component containing an unresolved variable. Accept the first and reject the second for PATH and both explicit root kinds. Preserve the original PATH index. | `cargo test --lib inventory::tests` |
| CLI-38 | In an isolated Unix test process, raise SIGINT and SIGTERM. The shared flag stays set until the session ends and the previous handler is restored. | `cargo test --test cancellation` on Unix |
| VAL-58/59 | Simulate a failed build, invalid Git identity, changed golden capitalization, and malformed or extended JSON. Skip execution on build failure, reject invalid reports and publish only approved platform fields. | `scripts/test-validate-windows.ps1` |
| FIXTURE-60 | Panic while holding an isolated ordering mutex. The next caller can acquire it and still excludes other users. | `cargo test --test inventory a_panicking_fixture` |
| M3-61/62 | Cancel during a poll or snapshot, cross a deadline, then provide an oversized baseline or rescan. Exclude late data, retain accepted evidence and stop the failed baseline generation before polling. | `cargo test --test monitor` |
| PROC-63 | Cancel during enumeration or session lookup. No subsequent metadata query or finding is allowed. | `cargo test --lib cancellation_during_enumeration` |
| PROC-64/65 | Supply zero identifiers, an empty or changed basename, or creation after the snapshot. Reject unstable correlations, keep missing identity explicit and discard changed candidates. | `cargo test --test contracts zero_process` and `cargo test --lib processes::tests` |
| M3-66 | Make a synthetic helper exit unsuccessfully. Inject watcher stop and disposal failures independently and together. Attempt cleanup on both watchers and propagate any failure. | `cargo test --lib runtime::source` and `scripts/test-wmi-cleanup.ps1` |
| M3-67 | Feed an overlong, truncated or invalid UTF-8 frame, a broken reader, a disconnected channel and a full queue. Only the full queue may report QueueOverflow. | `cargo test --lib runtime::source` |

## Results before integrating the other open pull requests

Windows x64, Rust 1.99.1 GNU. The locked offline suite passed **162 tests**
including doctests, with zero failures and five intentionally ignored helpers
or labs. Formatting, Clippy with warnings denied, locked build, rustdoc with
warnings denied and both synthetic examples passed. The validation and watcher
scripts passed under Windows PowerShell 5.1 and PowerShell 7.

The initial restricted run could not create the temporary junction. All ten
inventory integration tests subsequently passed with normal filesystem access.
The reader in INV-32 grants broad sharing but requests only read access. This
case does not reproduce a persistent writer or a denied directory permission.
The scanner still retains its checked directory handles throughout each read.

The [hosted run for 0795c28](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/48977663948)
passed the Unix signal test on Linux. Windows Server 2022 and 2025 each
reported 162 passed, zero failed and five ignored. These checks do not verify
successful desktop WMI delivery, an on-host PID turnover race or the deferred
Windows 10 matrix. No live subscription, reboot or privilege change was needed.

## Integration with the merged handoff and owned-process tests

After integrating `dda2a56` from [PR #52](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/52),
the Windows GNU run passed **163 tests** with zero failures and five ignored.
The combined suite includes cancellation during enumeration, session lookup
and enrichment. Formatting, strict Clippy, build, strict rustdoc and both
synthetic examples passed again.
