# M2.6: validation evidence and remaining M2 gates

The maintainer authorized M2.6 with M2.4/M2.5, retaining separate commits. The available fixture checks are implemented. **Full M2.6 desktop acceptance, and therefore full M2 completion, remain incomplete.** A hosted Windows Server check is not Windows 10/11 desktop validation.

## Repeat the fixture checks

See the [test-case index and dated runs](../test-cases/README.md) to navigate
the cases and their outcomes. This folder retains earlier validation artifacts
and lab procedures.

The commands are in the [development guide](../development.md#required-checks-for-each-feature-chunk). CI runs the same ones on `windows-2022` and `windows-2025`, and shows their output. These are server environments. Current tests include a controlled self-built process named `codex.exe`, fake argument privacy, separate installation/process policy semantics, PID/image races, cancellation, reparse/sharing boundaries and text/JSON consistency. No real coding assistant is launched in fixture tests.

Until 2026-12-27 a script ran them and kept only a summary, [like this one](fixtures-2026-10-30.json). It hid why a test failed, so it was removed.

## Desktop lab record

[windows-lab-template.json](windows-lab-template.json) lists all 33 original acceptance IDs with `NOT RUN`, plus separate Windows 10/11 configurations. Since 2026-12-19 only the Windows 11 configuration gates acceptance; the Windows 10 configuration is optional best-effort evidence. Copy the template into ignored reports and record exact edition/release/build/architecture, actual token mode, source revision/dirty state, collector/rule/catalog versions and per-tool acquisition/version/trusted-artifact ground truth. Keep trial outputs private and minimized. A template or fixture pass is never a completed lab result.

Follow [acceptance-plan.md](../acceptance-plan.md) and [coverage-matrix.md](../coverage-matrix.md). Resolve which rows/variants are required before promoting a configuration. FUT rows belong to later milestones; exploratory variants must not silently become guaranteed coverage. Record blocked/failed/not-run trials explicitly, rather than dropping them from recall calculations.

## Why the milestone stays open

- The remaining required Windows 11 desktop cases are incomplete. (No Windows 10 lab was available; since 2026-12-19 Windows 10 is optional best-effort evidence and does not keep M2 open.)
- The normal-access Windows 11 fixture suite passes; restricted sandbox access is a separate historical limitation. Controlled native-image subcases have results, but full desktop acceptance is incomplete.
- Four exact native artifact pins exist. Other versions and renamed/custom/interpreter-hosted assistants are not validated.
- The [Windows 11 restart comparison](../test-cases/runs/2026-11-14-windows-11.md) passed, and the [sleep/resume comparison](../test-cases/runs/2026-11-14-windows-11-resume.md) passed. Fast Startup and restore remain pending.
- Exact lab/privilege/variant requirements still need review before any support claim.

See [results.md](results.md) for exact available checks and commits. No 95% recall, 2% false-positive or five-second runtime target is claimed. M3 continuous observation has not started. Do not mark M2 complete until the declared baseline's real-tool/OS/privacy/failure gates have recorded outcomes and the unresolved identity/coverage requirements are settled.

## Current closure work - 2026-11-01

Follow the [M2 completion checklist](../m2-completion.md) before starting [M3 implementation](../m3-plan.md). Only Windows 11 is currently available. A normal-access local rerun passed the complete synthetic suite (80 tests and two doctests), including all seven filesystem fixtures. The same filesystem suite still fails under restricted ancestor-directory access; no guard or policy was bypassed. The direct PowerShell harness was not rerun. See the dated results entry for the distinction. Real-tool trials, trusted identity/boot requirements and the remaining Windows 11 desktop cases remain outstanding. Windows 10 became best-effort on 2026-12-19 and is no longer an acceptance gate.

See the [partial native identity pilot](identity-pilot-2026-11-01.json) for the
first pinned Codex Windows11 subcases. It records its own source/scope and leaves
M2 incomplete. It does not replace the original unexecuted two-desktop template.

The [four-native record](native-matrix-2026-11-02.json) and
[actual npm metadata/dependency-image record](npm-inventory-2026-11-02.json)
add dated partial Windows11 subcases. Their clean source revisions, exact pins,
setup limitations and still-unexecuted scenarios are retained per record.

A pass of the fixture checks says nothing about real assistants, and the native
and npm records above are not passes of full rows.

See the [launcher/headless snapshot lab](launcher-lab.md) and
[manual boot-transition protocol](boot-transition-lab.md) for opt-in reproduction.
Both helpers are compiled only into Windows tests; default CI does not run real
assistants or change machine power state.
