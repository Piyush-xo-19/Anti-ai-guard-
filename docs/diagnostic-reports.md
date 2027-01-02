# M2.5: integrated diagnostic scans and reports

Authorized: 2026-10-29 | Public JSON schema version 2 | Diagnostic only

```powershell
.\target\debug\anti-ai-guard.exe inventory --consent --npm-prefix "C:\approved\npm-prefix" --json
.\target\debug\anti-ai-guard.exe processes --consent --json
.\target\debug\anti-ai-guard.exe scan --consent --bin-root "C:\approved\bin" --processes
```

Choose real roots you approve; the paths above are placeholders. `scan` combines only selected installation roots/PATH and/or `--processes`. It never silently enables another scope. Missing consent, empty scope, duplicate/unknown flags and invalid roots return 2 before collection. All roots are validated before platform/process metadata queries. Help/version remain non-inspecting.

`scan.rs` collects once, keeps installation/process observations separate, combines execution and per-scope coverage, and applies the pure M2.2 Policy A evaluator. A process-to-installation link refers only to an installation indicator at the same declared executable location; it never upgrades identity. There is no artifact-hash cache. Strong identity is limited to reviewed native artifact pins; matching live instances can receive diagnostic closure-and-rescan suggestions. Unpinned candidates still require review. No automatic process action, disqualification or competition verification is issued.

## One minimized projection

Text and JSON render the same `PublicReport` value. JSON stdout contains one parseable object and a final newline, with no progress messages mixed into it. Invalid invocations use generic stderr errors without argument values. Broken output pipes are handled without a panic. There is no automatic report-file writer, telemetry upload or unbounded local report store; shell redirection is a separate user choice.

The schema includes scan/time identifiers, platform build/compiled architecture/current-token mode, requested and declared scope references, collector states/gaps, execution versus coverage, findings/evidence/action reasons, weak location links, metrics and explicit limitations. Eligibility is always `NotIssued`. The reported OS version/token are metadata, not proof that the platform has passed desktop acceptance. Windows Server is distinguished from Windows 10/11; compiled architecture is not claimed as the host's native architecture under emulation.

The output projection never serializes a raw `Snapshot` or Debug dump. It replaces scope labels with generated labels, restricts tool IDs to known built-in IDs, retains numeric process identity fields, and discards full image/root paths, free-text labels, arbitrary upstream rule references, raw boot-ID strings and unrecognized identifiers. Numeric build values and generated scan-ID syntax are validated. Package versions are omitted from the unified public projection. This is deliberate output minimization, not a general-purpose secret detector.

Candidate findings carry static, versioned indicator-rule IDs (`npm-package-name-indicators-v1`, `native-file-name-indicators-v2`, `process-basename-indicators-v4`) and `name-and-package-indicators-v4` catalog metadata. Those rules identify candidates only; they are not authenticated strong-identity rules. Supplied upstream rule strings are not treated as trusted report identifiers.

Output is capped at 512 findings/links, 64 scopes/collector rows, 32 gaps per row and 1024 coverage concerns. Truncation is explicit and forces incomplete coverage/exit 3. Missing coverage, failed/cancelled collection and empty findings cannot be rendered as verified/clean results. Exit 0 means completed requested selector inspection without gaps; 3 means incomplete/failed/cancelled/truncated diagnostics; 1 means output failure; 2 means invalid invocation.

## Cancellation and timing

On Unix the CLI handles SIGINT and SIGTERM during a diagnostic session.
The handler sets the same cancellation flag as the Windows console handler.
Overlapping Unix sessions share this flag. Dropping the last session restores
the saved signal actions. This concerns CLI interruption only. Both collectors work on
Linux, the [process scan](process-snapshots.md#on-linux) and the
[list of installed tools](installation-inventory.md#on-linux).

Collectors accept a cooperative cancellation flag. The CLI registers a best-effort Windows Ctrl+C/Break handler when a console permits it; the handler only sets an atomic flag. A pre-cancelled invocation skips platform and collector queries, while reporting cancelled requested scopes. Checks occur between bounded operations; a synchronous native I/O call can still block past the elapsed budget. A console without handler support retains normal process interruption, without a guarantee of a final report. Library callers should supply their own cancellation flag for embedded/concurrent use.

`collection_elapsed_ms` uses a monotonic clock around metadata and collectors, before rendering. It is not runtime launch-detection latency, an external timestamp or evidence that performance targets were met.

## Reproducible synthetic examples

The [report fixture source](../examples/report_fixture.rs) uses hard-coded observations, PID 42 and timestamp 1234. It never inspects the machine:

```powershell
cargo run --locked --offline --example report_fixture
cargo run --locked --offline --example report_fixture -- --json
```

See [synthetic text](examples/diagnostic.synthetic.txt) and [synthetic JSON](examples/diagnostic.synthetic.json). They are generated examples, not evidence of real assistants or platform support. Twelve report tests cover text/JSON agreement, free-text/secret minimization, partial/failure/cancelled states, bounded truncation, invalid combined scope before process access, pre-cancellation explicit PATH opt-in, normalized boot-availability consistency and published golden-file agreement. Native/CLI and desktop evidence remain separately recorded in the validation review.

Identity remains limited to reviewed native artifact pins and a guarded device-local boot adapter, with restart/restore validation pending. Generic script hosts, arbitrary renamed/custom agents and continuous observation remain outside current coverage. Full Windows 11/pinned-artifact acceptance remains the M2.6 exit gate; Windows 10 is best-effort.

## Wire compatibility

[Schema v1](report-schema-v1.md) is a historical reference; current CLI output uses v2 only.

See [public JSON schema v2](report-schema-v2.md) for required fields, null handling,
stable names and version rules. The example and golden-file test share the same
synthetic input. CI checks both JSON and text, plus fake-secret minimization.

Schema v2 changes process creation_filetime to a decimal string (or null), avoiding identity rounding in JavaScript JSON.parse. It adds operational_gaps: false for expected boot-identity limitations alone, true for collection/validation errors, failure, cancellation or truncation. Coverage remains incomplete and exit 3 for boot-limited candidate findings. This signal never issues eligibility or upgrades candidate identity. Scripts must parse JSON to distinguish these cases; the exit-code contract is unchanged. See the schema migration notes.

The [pinned native identity pilot](artifact-identity.md) can now corroborate its single reviewed artifact when digest, protected file/image binding, process lifetime and boot identity permit. Optional artifact rule/catalog IDs are static allowlisted references shared by text/JSON; unpinned variants remain candidates. This does not grant eligibility or complete desktop acceptance.
