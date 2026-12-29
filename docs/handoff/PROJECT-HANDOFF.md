# Anti-AI Guard project handoff

Prepared on 7 December 2026 for the incoming project owner.

**12 December handoff update.** [PR #56](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/56)
merged after the seven checks passed. Start with the [current progress log](../../PROJECT_STATUS.md)
and the [9 December regression record](../test-cases/runs/2026-12-09-m3-review-fixes.md).
The [PDF](Anti-AI-Guard-Handoff.pdf) preserves the 7 December snapshot.
For owned-process and resume evidence, check [PR #52](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/52).

**19 December platform update.** Windows 11 is now the only required desktop
platform; Windows 10 is best-effort. Where this guide says Windows 10/11 is
required, read the [platform decision](../decisions.md#windows-10-best-effort-windows-11-the-required-desktop-2026-12-19).

**27 December update.** The M3.4 reconciler and the receipt IDs, which this guide describes
in sections 7 and 13, were [removed](../decisions.md#the-monitor-keeps-no-list-of-programs-2026-12-27).
So were the WMI source, the option `--source` and `scripts/labs/` of sections 7, 14 and 20.
`monitor` now uses [Windows event tracing](../decisions.md#one-source-of-live-events-2026-12-27).

Repository baseline reviewed for this handoff is commit `569294f`. M3.2 and the synthetic M3.4 reconciliation core are merged. The accompanying December implementation adds an experimental Windows source, monitor lifecycle, rescans, recovery and runtime reports. The M2 desktop acceptance matrix and M3 successful Windows event-source delivery tests remain open. Section 20 records the new implementation and its validation limits.

## 1. Start here

Anti-AI Guard is an open-source project for programming competitions that restrict AI-generated coding assistance. A consenting endpoint agent inventories supported installations, observes supported execution evidence, and explains coverage gaps. The planned complete product adds competition sessions, durable audit records, organizer review, and verification leases.

The first prototype targets native Windows 10 and Windows 11. Rust is the endpoint language. The agent runs in Ring 3, or user mode. Administrator elevation changes permissions while the process remains in user mode. Linux is an agreed later v1 target. MIT is the selected license.

The incoming developer should start with the milestone map below, run the existing checks, read the runtime contracts, and preserve the distinction between implemented behavior and platform evidence. The current CLI issues diagnostic reports with `NotIssued` eligibility. Backend, participant application, organizer console, installation service, and release packaging remain future work.

### Handoff package

- This guide explains the project, every milestone, the v1 scope, later-release proposals, and the remaining decisions.
- The diagrams section preserves the Mermaid sources already checked into the repository.
- The diagram source files remain editable in `docs/diagrams/`.
- The FigJam board provides editable views of the proposed complete system.
- Public procedures and run evidence live in `docs/test-cases/` and `docs/validation/`.
- `PROJECT_STATUS.local.md` is a private maintainer checklist. It must stay ignored and outside shared Git history.

[Repository](https://github.com/Piyush-xo-19/Anti-ai-guard-)  
[Editable FigJam board](https://www.figma.com/board/khHS1yqPXt0D38dX142iFe)

## 2. Product policy and boundaries

### Policy A

An inactive installed coding assistant is allowed. Installation evidence belongs in the inventory. Observed execution requires sufficient identity evidence and an applicable published event rule before it can support a competition decision.

The planned response to confirmed prohibited execution during a verified session is an evidence record, participant notification, and suspension of verification. Organizer review governs competition penalties. Ambiguous identity requires review. Missing monitoring capability requires a distinct coverage or health explanation.

Normal terminals, Git, npm, pip, compilers, traditional autocomplete, and legitimate model development remain usable. An interpreter, package runner, model file, or listening port by itself cannot establish prohibited coding assistance.

### Privacy and participant control

Consent precedes inspection. Scope must be explicit. The agent uses bounded metadata collection and discards personal paths and other unnecessary information from public reports. The design excludes keystrokes, terminal history, source-code capture, personal-document inspection, prompt inspection, and traffic decryption.

Participants can stop monitoring. The product does not automatically uninstall tools, delete files, terminate personal applications, or disqualify competitors. Owned test-process cleanup in lab fixtures is separate from product behavior.

### Evidence and process identity

A process PID can be reused. The existing `ProcessInstance` compares PID, a compatible nonblank boot identifier, and creation identity. Complete matching evidence can identify the same instance. Missing identity remains indeterminate.

The evidence classes are inventory indicator, candidate, corroborated, and confirmed supported. A basename, writable package record, or path alone stays a candidate. Four reviewed native x64 pins exist for specific versions of Codex CLI, Claude Code, and two OpenCode generations. Those pins are narrow known-artifact rules. Catalog fields record exact versions, sizes, digests, provenance, and diagnostic approval.

[Policy and decisions](../decisions.md)  
[Identity pilot](../artifact-identity.md)  
[Boot identity](../boot-identity.md)

## 3. Complete milestone map

A milestone is an outcome with an acceptance gate. M2.1 and M3.1 are implementation chunks within milestones. They are independent of release numbers such as v1 and v2.

| Milestone | Purpose | Verified state at the reviewed baseline | What closes it |
| --- | --- | --- | --- |
| M0 | Public project foundation | Repository, MIT license, README and contribution workflow are published | Maintain a usable public entry point |
| M1 | Coverage and system design | Architecture, coverage contract, decision log and acceptance plan exist | Review open platform, privilege, evidence and retention decisions |
| M2 | Read-only preflight | Inventory, process snapshots, artifact pins and reports implemented | Required Windows 10/11 desktop, variant, identity, failure and privacy outcomes |
| M3 | Runtime observation | Health contracts and synthetic baseline reconciliation merged | Working reviewed event source, lifecycle, recovery, reports and desktop runtime evidence |
| M4 | Competition session and audit | Planned | Serialized policy/session transitions, durable audit/outbox and restart recovery |
| M5 | Organizer and participant workflow | Proposed architecture | Enrollment, policy distribution, verification leases, authorized review and interfaces |
| M6 | Controlled validation and release | Planned | Supported-platform evidence, measured quality, packaging and release review |

M2 and M3 remain open. Green fixture CI establishes the behavior covered by those tests. Desktop support claims require results on the named desktop configuration.

## 4. M0 public foundation

M0 gives collaborators a public repository they can understand and contribute to. It includes the README, MIT license, contribution expectations, ignore rules, and a documented incremental delivery workflow.

Completed work includes the connected Git repository, public introduction, private progress tracker, and the removal of `AGENTS.md` from tracked public files. Both `AGENTS.md` and `PROJECT_STATUS.local.md` remain local-only. Generated tools, private reports, test checkpoints and temporary lab installations are ignored.

Keep future work in reviewable branches and descriptive commits. Include the relevant public status and test-case updates with each feature. Current contribution rules require CI and a completed CodeRabbit review before merging.

## 5. M1 coverage and system design

M1 defines what the project intends to observe and what evidence supports its decisions. It produced the architecture draft, Windows coverage matrix, 33-case acceptance plan, diagram sources, editable FigJam views, and a decision log.

The architecture covers endpoint modules, consent, process identity, capability discovery, admission, runtime policy, health, local audit, synchronization, organizer APIs, IPC, signatures, inference/runtime declarations, removable storage, failure handling, and validation.

The initial prototype is Windows first. Windows 10 and Windows 11 desktop testing are distinct requirements. Ring 3 is accepted. Exact supported releases and privilege configurations depend on measured results. Several complete-product choices remain proposals, including persistence technology, backend and UI stacks, retention rules, and verification lease timing.

The existing acceptance plan includes installation, scope, execution, identity, benign activity, failure, privacy, safety and report cases. FUT cases belong to later capabilities. Each required tool and installation method needs its own subcase evidence.

[Architecture](../architecture-v1.md)  
[Coverage matrix](../coverage-matrix.md)  
[Acceptance plan](../acceptance-plan.md)

## 6. M2 read-only preflight

M2 is an on-demand diagnostic scan. It observes supported installations and processes visible during the scan and produces scoped reports. It establishes the collection and evidence foundation for later monitoring.

### M2.1 Rust project and reproducible checks

Build the Rust package, command parsing, help/version behavior, pinned toolchain and reproducible CI. This chunk is implemented. The project uses Rust 1.99.1. Help, version and argument errors perform no collection.

Maintain locked dependency builds, formatting, strict Clippy, tests, examples and documentation checks. The local toolchain manager previously displayed an application-error dialog. The working isolated compiler can be invoked directly as documented.

### M2.2 Shared observations and diagnostic policy

Define platform, scope, observations, evidence classes, process-instance correlation, coverage and diagnostic actions. This chunk is implemented with synthetic contracts.

Installation and process observations remain distinct. The evaluator can suggest review or closure when supported predicates justify it, and eligibility stays `NotIssued`. Constructing a synthetic assessment does not prove a detector can recognize a real installation.

### M2.3 Bounded installation inventory

Inspect approved bin directories, npm prefixes and explicitly selected PATH roots using fixed selectors. This chunk is implemented with consent, path validation, bounded reads and reparse protections.

Required behavior includes explicit access failures and incomplete coverage. The scanner never runs discovered assistants or package lifecycle scripts to identify them. An installation candidate cannot be promoted to execution evidence.

### M2.4 Process snapshots and identity correlation

Enumerate current-session process candidates and enrich supported metadata. This chunk is implemented, with later guarded native artifact and boot-correlation additions.

The collector handles access denial, exited processes, start-identity gaps, PID races, image binding and unknown variants. Four compile-time native pins provide stronger evidence for their exact artifacts. Broader installation variants and real desktop behavior remain validation work.

### M2.5 Integrated reports

Combine explicitly selected filesystem and process scopes into one bounded text/JSON result. This chunk is implemented.

The current public M2 schema is version 2. Process creation FILETIME is a decimal string to preserve integer precision through JSON consumers. Operational gaps remain distinct from expected identity limitations. Output redaction, truncation, cancellation and closed-pipe behavior have tests.

### M2.6 Windows integration evidence and review

Run the declared desktop and variant matrix, publish minimized results, and decide which configurations are supportable. Automation and partial evidence exist. Full acceptance remains incomplete.

Windows Server CI executes fixture checks. It does not replace Windows 10 or Windows 11 desktop trials. The Windows 10 VM was deferred. Windows 11 restart and selected real-tool cases have public records. Resume and owned-process work is present in the separate PR #52 branch at the reviewed baseline and must be reconciled with its current review/merge state.

### M2 remaining work

Complete the required desktop/variant ledger, the blocked complete-session benign control, remaining privacy/failure/no-mutation checks, and any boot cases applicable to the chosen release configuration. Fast Startup was unavailable in the recorded host configuration. Restore needs a suitable controlled lab. Preserve the old records and add a dated rerun.

[M2 plan](../m2-plan.md)  
[M2 completion checklist](../m2-completion.md)  
[M2 test index](../test-cases/m2.md)

## 7. M3 runtime observation

M3 extends snapshots with supported process events and explicit monitoring health. Its implementation sequence contains eight chunks. Source selection and actual event visibility remain central engineering questions.

### M3.1 Source capability experiment and selection

Compare documented Windows event sources. Record provider/API, privileges, receipt scope, readiness, timestamp meaning, loss visibility and cleanup. Choose a source only to the extent supported by evidence.

Completed work includes the standard-user WMI and provider-free ETW permission probes and a prepared elevated ETW lab. On the recorded Windows 11 build, filtered WMI start/stop subscriptions and real-time ETW session creation returned access denial. The ETW executable builds and its consent/token guards pass. Successful elevated delivery, loss and cleanup remain untested.

The next owner must run the approved lab in an isolated Windows environment, retain ground-truth counts, and record denied configurations. Source UTC timestamps must remain separate from local monotonic deadlines. WMI process-event timestamps are event-generation times and do not provide stable process-creation identity.

### M3.2 Runtime contracts and health reducer

Define typed process starts/stops, run/source generation IDs, receipt IDs, optional observation time, monotonic receive time, loss markers and deadlines. This chunk is merged.

The health states are Starting, Healthy, Degraded, Unavailable and Stopped. Healthy requires actual source readiness, a subsequent reconciled baseline and observable loss reporting with no reported interruption. Unknown continuity stays degraded. Receipt IDs deduplicate delivery and carry no process identity.

The synthetic tests cover delayed baseline markers, duplicates, reordered receipts, missing identity, PID reuse, stream isolation, memory limits, loss, source failure and stopping.

### M3.3 Bounded Windows event adapter

Provide the actual reviewed Windows source behind a narrow interface. It must minimize fields immediately, enforce consent and scope, use a bounded callback transport, report overflow, and clean up only owned resources.

The adapter needs successful start/stop event evidence, permission-denial behavior, readiness proof, cancellation and source-specific cleanup tests. An accepted API call alone cannot establish future event delivery. A source may receive metadata from a broader area than the adapter returns. Its raw receipt boundary must be reviewed and disclosed before use.

This was pending at the reviewed baseline. The implementation notes accompanying this handoff state the exact newly delivered scope.

### M3.4 Listener-first baseline reconciliation

Confirm source readiness, start a bounded baseline snapshot, and buffer events observed around the snapshot. Reconcile by stable instance identity while keeping uncertain evidence separate. The source-independent core is merged.

The core caps pending events, evidence records, receipt IDs and retained boot-token sizes. It merges baseline/start/stop flags only for complete matching process instances. Short-lived processes absent from the snapshot can retain received event evidence. PID reuse and missing start/boot identity remain distinct. Overflow and failed baseline publication preserve degraded health. Live source integration remains separate work.

Evidence flags describe observed facts. They do not assert that a process is currently alive.

### M3.5 Monitor lifecycle and targeted rescans

Add a consented monitor command with a finite duration, monotonic scheduling, cooperative cancellation and bounded cleanup. The source must be ready before baseline capture. Use the existing approved scopes and M2 identity logic for targeted rescans.

The acceptance cases cover startup, baseline, observation, manual stop, duration expiry, source failure and cleanup. Help and invalid arguments must perform no collection. Synchronous OS calls impose practical cancellation limits that require disclosure and testing.

### M3.6 Loss detection and bounded recovery

Handle source disconnects, reported loss, queue overflow, permission changes, enrichment failures and retry exhaustion as health evidence. Recovery uses bounded retry/backoff, a new source generation and a new reconciled baseline.

Retain the earlier uncertain interval after recovery. A later successful snapshot cannot reconstruct short-lived activity missed during the gap. Participant stop during recovery must cancel retries. Durable process restart recovery belongs to M4.

### M3.7 Runtime reports and CLI integration

Define a separate minimized runtime report with source capability, generation, elapsed interval, evidence counts/findings, gaps, current/stopped health and truncation indicators. Text and JSON must derive from the same public projection.

Specify the runtime wire contract explicitly. M2 schema v2 remains a point-in-time report contract. Keep raw command lines, environment, personal paths, arbitrary source strings and boot identifiers out of public output. Event receipt never grants competition eligibility.

### M3.8 Desktop evidence and milestone review

Run the declared Windows 10/11 token/build matrix with pinned tools, benign development activity and failure injection. Include short-lived execution, source loss, permission failure, reconciliation, bounds, cleanup and no-mutation cases.

Record true ground-truth launch counts and all misses. Define clocks and denominators before measuring detection latency or recall. The architecture targets of 95% recall, below 2% false positives and observation within five seconds are unachieved targets. Full M3 closure requires the actual required platform and privacy evidence.

### M3 handoff checklist

- [x] Typed runtime contracts and health reducer merged through PR #54.
- [x] Synthetic buffering and baseline reconciliation merged through PR #55.
- [x] Public test cases and clean-source run records exist.
- [ ] Complete actual successful source delivery, scope, loss and cleanup evidence.
- [x] Integrate an experimental source, lifecycle, rescans, recovery and reports through the monitor CLI. See section 20 for the implementation and its limits.
- [ ] Run the required Windows 10/11 runtime matrix.
- [ ] Review M3 closure with exact support claims.

[M3 plan](../m3-plan.md)  
[Source capability research](../m3-source-review.md)  
[Runtime cases](../test-cases/m3-2.md)  
[Reconciliation cases](../test-cases/m3-4.md)

## 8. M4 competition session and durable audit

M4 connects diagnostic evidence to a serialized local competition-session controller and reliable persistence. This milestone is planned. Its internal chunk numbers have not been accepted. The following work packages explain the intended scope.

### Session state and authority

Define event session identity, policy revision, consent revision and allowed state transitions. Separate eligibility from monitoring health and connectivity. Only the session controller mutates local eligibility. Backend authority and organizer actions must be authenticated.

Implement preflight conflict handling, supported prohibited-execution suspension, health-related suspension, participant stop and an authorized reinstatement path requiring fresh preflight.

### Audit and outbox

Select an embedded transactional store after reviewing lifecycle and security requirements. SQLite is a candidate in the architecture. Commit a minimized finding, session transition and outbox entry atomically.

Define event IDs, sequence numbers, schema versions, policy/catalog references, retention rules and failure behavior. Storage full, write failure or corruption must produce explicit loss of required audit capability.

### Crash and restart recovery

Test power/process interruption at every transaction boundary. Ensure duplicate delivery is idempotent and partially committed transitions cannot appear valid. Reopen only after inspecting persisted state and obtaining required fresh authorization.

Acceptance requires deterministic transition tests, crash/replay/overflow cases, privacy checks and demonstrated retention deletion. Durable audit integrity improves traceability within the stated endpoint trust boundary.

## 9. M5 organizer and participant workflow

M5 connects participants and organizers through a backend application and interfaces. It remains proposed architecture. Backend language, hosting, relational database product and UI frameworks are open decisions.

### Enrollment and configuration

Define event creation, participant enrollment, scoped consent, versioned event policy and catalog distribution. Validate configuration expiry, signature trust and rollback behavior. Pin active-session versions and define emergency update behavior.

### Ingestion and heartbeats

Upload minimized outbox batches through an authenticated encrypted connection. Validate event ownership, schema and sequence. Deduplicate event IDs and return acknowledgments and authoritative session revisions.

Define backend verification leases, heartbeat deadlines, reconnect grace and stale status. A silent or sleeping endpoint must cease appearing currently verified after the agreed deadline. Offline admission and continuing verification require an explicit policy decision.

### Organizer review

Implement authorized review of findings, coverage failures and appeals. Record reviewer identity, decision, reason and revision. A recovery signal or participant closing a tool cannot automatically clear a suspension.

### Participant application and local IPC

Provide event rules, consent, findings, required actions, monitoring status, stop and review requests. Use authenticated local IPC with narrow operations. The UI cannot grant verification.

### Organizer console

Provide event policy configuration, enrollment visibility, freshness/health status and review workflows. Enforce role-based authorization and organizer audit history.

Acceptance covers end-to-end admission, suspension, stale leases, duplicate uploads, authorization failures, review and fresh-preflight reinstatement.

## 10. M6 controlled validation and release

M6 establishes the supported release contract. It combines broader platform evidence, measured quality, security/privacy review and delivery packaging.

### Coverage and quality

Run every required supported OS, privilege, tool version and installation variant independently. Include active/inactive tools, background variants, benign runtimes, renamed artifacts, spoofed metadata, file replacement, exiting processes and PID reuse.

Measure recall, false positives, launch-to-observation latency, CPU, memory, scan duration and disk growth on a declared corpus. Preserve misses in denominators and report uncertainty.

### Security and privacy

Test unauthorized IPC, unauthorized organizer actions, stale/replayed policy, revoked signatures, process/collector failure, output redaction, bounded logs, retention deletion and supported upgrade/rollback scenarios.

### Packaging and operations

Choose participant-visible install, update, stop and uninstall behavior. Document dependencies, supported builds, privilege requirements, recovery procedures, diagnostics and known limitations. Verify that uninstall/stop preserves normal computer use.

### Release review

Publish the exact tested configurations and the unresolved limitations. The release gate depends on evidence and accepted scope. The project should not claim whole-device absence of AI activity or universal assistant detection.

## 11. Version 1 scope

The current Cargo package is `0.1.0-alpha.1`. Its package version, M2 report schema version 2, internal contract versions and the planned product v1 are separate concepts.

The existing architecture describes a broad complete-product v1. Completing M3 produces the runtime-observation layer of that design. M4–M6 carry the remaining competition-product work.

| Area | Planned v1 scope | Present implementation |
| --- | --- | --- |
| Execution environment | Rust user-mode endpoint | Rust diagnostic CLI |
| Windows platforms | Native Windows 10 and Windows 11 with declared support matrix | Windows collector implementation and partial Windows 11 evidence |
| Linux | Later v1 target after Windows work | Shared-code CI, no Linux collector |
| Known coding assistants | Supported native/package-manager/background variants under explicit rules | Four native pins and fixed installation/process selectors |
| Consent and bounded inspection | Scoped participant-approved metadata | Implemented for preflight, runtime scope under development |
| Runtime observation | Reviewed source, baseline reconciliation and health | Contracts and synthetic reconciliation merged |
| Service/runtime/model indicators | Relevant scoped metadata with contextual declarations | Proposed |
| Removable storage | Mass-storage observations and approval workflow | Proposed |
| Session authority | Serialized local state with backend lease freshness | Proposed |
| Audit and synchronization | Transactional local audit/outbox and idempotent ingestion | Proposed |
| Interfaces | Participant application and organizer console | Proposed |
| Catalog governance | Versioning, trust, signing/revocation and approved rules | Compile-time reviewed pins, broader governance open |
| Release assurance | Platform evidence, privacy/security tests and measurements | Partial labs and fixture CI |

### Exclusions from the agreed v1 design

Browser-content inspection, IDE feature-level controls, custom network inspection, separate-device monitoring, VM/WSL/container coverage, CPU/GPU inference-intent analysis and a custom kernel driver are outside the current v1 design. Arbitrary custom assistants and unpinned modified variants have no universal detection guarantee.

## 12. Later versions and unresolved product roadmap

The repository has no accepted v2 or v3 release specification. Future-version labels below are handoff proposals to help the next owner plan. They require review before becoming commitments.

### Stabilization after the Windows runtime prototype

Complete the remaining desktop matrix, runtime source decision, privacy review and performance evidence. Finish M4–M6 for the agreed product scope. Choose the minimum releasable platform set explicitly if the team changes the broad v1 architecture.

### Candidate v1 follow-up work

Expand validated known-tool variants, complete the Linux target if retained in v1, improve catalog maintenance, and strengthen accessibility, packaging and operational documentation. The exact support matrix and release boundaries require agreement.

### Candidate v2 scope

Potential areas include broader tested OS/architecture coverage, organization administration, scalable event operations, improved catalog update and revocation workflows, richer review/appeal tooling, and deployment integrations. Each capability needs its own identity, privacy, authorization and validation design.

### Separate research proposals

Browser/IDE feature controls, container/WSL/VM visibility and optional privileged helpers require separate threat models and explicit scope decisions. They are research options. A custom kernel component would change the accepted v1 boundary and needs a separate architecture and security review.

### Roadmap decisions for the next owner

Confirm the v1 release boundary, minimum supported Windows builds, Linux scheduling, required privileges, offline policy, catalog authority, evidence retention, backend/UI technology and packaging. Then assign version numbers and dates. Current documentation supplies neither an agreed launch date nor a funded delivery schedule.

## 13. System architecture and module ownership

### Endpoint collection and evidence

`inventory` validates declared roots and applies bounded fixed selectors. `processes` selects current-session native candidates and enriches identity under bounded permissions. `artifact` supplies guarded native matching. `boot` produces device-local experimental boot metadata. `catalog` validates compile-time pins and rules.

`model` holds in-memory observations, evidence classes, correlation and coverage. `policy` evaluates diagnostic suggestions. `scan` coordinates selected collectors. `report` minimizes and renders the M2 public wire contract. `cancellation` bridges console cancellation.

### Runtime layer

`runtime.rs` defines streams, generations, events, receipts and health. `runtime/reconcile.rs` provides bounded buffering and baseline evidence reconciliation. A real source must supply reviewed receipt scope, readiness, source errors and loss signals. The next runtime modules connect lifecycle, rescan scheduling, recovery and report projection.

### Proposed session and organizer layer

The session controller consumes findings and health, serializes decisions, writes transactional audit/outbox records and exchanges authenticated messages with the backend. A backend application owns enrollment, leases, ingestion and authorized review. The organizer console and participant application expose those contracts.

### Identity and policy flow

Installation evidence can strengthen context without proving execution. Process-event receipt can establish that a source observed a launch while creation identity or artifact identity remains unknown. Strong known-tool classification requires the reviewed predicates. Competition authority remains a later session/backend decision.

## 14. Source and document map

| Location | Purpose |
| --- | --- |
| README.md | Public introduction, working commands and roadmap |
| PROJECT_STATUS.md | Shared milestone progress and evidence references |
| docs/decisions.md | Accepted decisions, changes and open architecture questions |
| docs/architecture-v1.md | Proposed complete-product architecture |
| docs/coverage-matrix.md | Platform/tool/privilege scope |
| docs/acceptance-plan.md | Original case definitions |
| docs/m2-plan.md and docs/m2-completion.md | M2 chunks and outstanding acceptance |
| docs/m3-plan.md and docs/m3-source-review.md | Runtime chunks and source research |
| docs/diagrams/ | Editable Mermaid architecture sources |
| docs/test-cases/ | Human-readable procedures and dated test records |
| docs/validation/ | Earlier minimized lab evidence and protocols |
| src/ | Rust implementation |
| tests/ | Executable integration tests |
| examples/ | Synthetic examples and diagnostic fixtures |
| scripts/labs/ | Explicit opt-in lab tooling |
| catalog/ | Exact native artifact and launcher ground truth |
| .github/workflows/ | Hosted fixture and shared-code checks |
| reports/ and .tools/ | Ignored local data, tools and artifacts |

### Private material

Share the repository and this handoff, plus only the specific minimized artifacts needed for reproduction. Keep local status, agent instructions, raw reports, personal paths, command lines, credentials and boot checkpoints private.

## 15. Build and run

Use a Windows development environment with the pinned Rust toolchain. The normal MSVC route requires the Visual Studio C++ build tools and Windows SDK. Since 23 December 2026 every build also needs a C compiler, because SQLite is compiled from source; see the [prerequisites](../development.md#prerequisites). The existing isolated local checks use Windows GNU. Contributors with their own standard toolchain can follow the normal commands.

```powershell
rustup toolchain install 1.99.1 --profile minimal --component rustfmt --component clippy
cargo fetch --locked
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo build --locked --offline
cargo test --locked --offline
cargo doc --no-deps --locked --offline
```

Working baseline commands include the following.

```powershell
.\target\debug\anti-ai-guard.exe --help
.\target\debug\anti-ai-guard.exe --version
.\target\debug\anti-ai-guard.exe inventory --consent --npm-prefix "C:\approved\npm"
.\target\debug\anti-ai-guard.exe processes --consent --json
.\target\debug\anti-ai-guard.exe scan --consent --bin-root "C:\approved\bin" --processes --json
```

Replace the sample root with a deliberately approved local path. Consent and explicit scope are required. A partial/unavailable diagnostic is an expected possible result.

The preflight CLI generally returns 0 for a completed diagnostic, 2 for rejected arguments or scope, and 3 for incomplete collection. Output failure returns 1. Consult the exact command/report contract for each path.

[Development setup](../development.md)  
[Inventory guide](../installation-inventory.md)  
[Process snapshot guide](../process-snapshots.md)  
[M2 report contract](../report-schema-v2.md)

## 16. Evidence and current validation gaps

The latest merged baseline has 131 passing tests/doctests with five intentional ignores in its recorded Windows GNU run. PR #55 passed all seven required GitHub checks, including CodeRabbit. This count belongs to its recorded source and may increase with later changes.

The event-source access trial is an access result. The elevated ETW lab build is a build and guard result. Synthetic runtime/reconciliation tests are contract evidence. Native pinned-tool, launcher and benign controls cover their specific recorded populations and builds.

PR #52 contains additional owned-population, CLI privacy, cancellation and sleep/resume work outside the reviewed main baseline. Its final-head review and merge status should be checked before the incoming owner relies on that evidence as merged code.

Windows 10 desktop tests, successful elevated Windows 11 ETW delivery, loss/cleanup trials, broader benign/failure cases and runtime performance measurements remain open. Deferred testing must stay visible in support and milestone wording.

## 17. Practical transfer to the next developer

1. Clone the repository and record the exact starting commit.
2. Read this guide, the current public status and the decision log.
3. Build with the pinned toolchain and run the required checks.
4. Review outstanding PRs and their final-head CI/review state.
5. Reproduce synthetic runtime and reconciliation tests before editing behavior.
6. Read the source capability record and choose a suitable authorized lab.
7. Complete source scope/readiness/loss/cleanup evidence.
8. Finish the runtime adapter/lifecycle/recovery/report integration and desktop cases.
9. Record a reviewed M3 closeout before proceeding to durable session work.
10. Continue with one bounded feature, its tests, documentation and review at a time.

The next owner needs repository write access and any explicitly transferred organizer/design permissions. GitHub and Figma access are separate. A shared document link does not transfer an account connection.

## 18. Risk and decision register

| Topic | Current issue | Required decision or evidence |
| --- | --- | --- |
| Event permissions | Standard-user probes denied tested configurations | Actual supported source/token configuration |
| Event continuity | Zero known loss cannot establish universal delivery | Reviewed source loss contract and controlled trials |
| Short-lived activity | Processes may exit before enrichment | Missing identity remains explicit |
| Benign complete-session control | Access denial on the recorded updated desktop | Complete bounded-scope evidence with truthful limitations |
| Process identity | PID/path/name can be reused or forged | Compatible instance evidence and approved artifact predicates |
| Catalog maintenance | Four exact artifact pins age over time | Reviewed update/provenance/governance policy |
| Windows 10 | Desktop evidence deferred | Separate reproducible lab run |
| Linux | Later target with shared-code CI only | Collector design and real platform matrix |
| Session authority | Backend/lease rules proposed | Authenticated state/revision and freshness decisions |
| Offline behavior | Grace and admission rules open | Explicit participant/organizer policy |
| Persistence | Transactional store and retention unselected | Schema, crash cases, retention and deletion review |
| Endpoint trust | User owns administrator/root boundary | Documented guarantees and limitations |
| Release scope | Complete v1 broader than the current prototype | Reviewed minimum release and support contract |

## 19. Architecture diagrams

The following figures preserve the diagram sources in the repository. They describe the proposed v1 system unless a caption states an implemented boundary. M4/M5 backend authority and persistence shown in these figures remain planned.

The original FigJam board also contains the system overview, endpoint pipeline, session-state draft and decision/invariant notes. The links in the diagram index open the editable board. Preserve this access for the next maintainer.

### Public system overview

Source is README.md.

```mermaid
flowchart LR
    os["Windows / Linux observations"] --> agent["Rust monitoring agent"]
    participant["Participant application"] <-->|"Authenticated local IPC"| agent
    agent --> local[("Local audit and offline queue")]
    agent <-->|"Authenticated encrypted sync"| backend["Organizer backend — proposed"]
    organizer["Organizer console — proposed"] <-->|"Review and event policy"| backend
    backend --> records[("Event records and audit")]
```

### Deployment boundaries

Source is docs/architecture-v1.md.

```mermaid
flowchart LR
    participant["Participant application"] <-->|"Authenticated local IPC"| agent["Rust user-mode agent"]
    os["Supported OS observations"] --> agent
    agent --> local[("Local audit and outbox")]
    agent <-->|"Authenticated encrypted connection"| backend["Single organizer backend"]
    organizer["Organizer console"] <-->|"Authorized event operations"| backend
    backend --> database[("Event and review database")]
```

### Competition-time decision flow

Source is docs/architecture-v1.md.

```mermaid
flowchart LR
    observation["New OS observation"] --> normalize["Normalize and correlate"]
    normalize --> finding["Classify identity and execution"]
    finding --> policy["Evaluate event rules and health"]
    policy --> controller["Serialize session decision"]
    controller --> audit["Persist redacted event and transition"]
    audit --> notify["Notify participant"]
    audit --> outbox["Synchronize with organizer"]
    health["Coverage or logging failure"] --> controller
```

### coverage health

Source is docs/diagrams/coverage-health.mmd.

```mermaid
flowchart LR
    startup["Start required collectors"] --> probe{"Required coverage available?"}
    probe -->|"No"| noAdmission["Refuse verified admission"]
    probe -->|"Yes"| snapshot["Scan and reconcile"]
    snapshot --> admission{"Admission and lease valid?"}
    admission -->|"No"| action["Explain required actions"]
    admission -->|"Yes"| verified["Effective Verified"]
    verified --> telemetry["Observe health and continuity"]
    telemetry --> check{"Required coverage still valid?"}
    check -->|"No"| invalidate["Invalidate local verification"]
    check -->|"Yes"| renewal["Renew backend lease"]
    renewal --> fresh{"Lease still fresh?"}
    fresh -->|"No"| stale["Organizer marks stale"]
    fresh -->|"Yes"| verified
    stopped["Agent stops or laptop sleeps"] --> expiry["Backend lease expires"]
    expiry --> stale
    invalidate --> suspended["Suspend with health reason"]
    stale --> recheck["Require new preflight"]
    suspended --> review["Authorize recovery or review"]
    review --> recheck
    action --> recheck
    recheck -.-> startup
    style verified fill:#CDF4D3,stroke:#66D575
    style invalidate fill:#FFCDC2,stroke:#FF7556
    style stale fill:#FFECBD,stroke:#FFC943
    style noAdmission fill:#FFECBD,stroke:#FFC943
```

### evidence sync

Source is docs/diagrams/evidence-sync.mmd.

```mermaid
flowchart LR
    source["Transient OS metadata"] --> minimize["Normalize and redact locally"]
    minimize --> classify["Attach process instance and rule"]
    classify --> decide["Evaluate event policy"]
    decide --> transaction["Commit audit and outbox"]
    transaction --> batch["Read bounded event batch"]
    batch --> upload["Upload with session credential"]
    upload --> validate{"Ownership and schema valid?"}
    validate -->|"No"| reject["Reject and report health issue"]
    validate -->|"Yes"| deduplicate["Deduplicate event IDs"]
    deduplicate --> persist["Persist authoritative records"]
    persist --> ack["Return accepted IDs and revision"]
    ack --> mark["Mark outbox delivered"]
    mark --> retention["Apply retention policy"]
    outage["Connection unavailable"] --> retry["Bounded retry and backoff"]
    retry -.-> upload
    overflow["Audit full or corrupt"] --> stop["End verification"]
    transaction -.->|"Write failure"| stop
    retry -->|"Queue limit reached"| stop
    reject --> stop
    style minimize fill:#C2E5FF,stroke:#3DADFF
    style stop fill:#FFCDC2,stroke:#FF7556
    style retention fill:#CDF4D3,stroke:#66D575
```

### preflight admission

Source is docs/diagrams/preflight-admission.mmd.

```mermaid
sequenceDiagram
    participant ParticipantApp
    participant LocalAgent
    participant Collectors
    participant LocalAudit
    participant Backend
    ParticipantApp->>LocalAgent: Accept event scope and request preflight
    LocalAgent->>Backend: Enroll and retrieve versioned policy
    Backend-->>LocalAgent: Session identity and validated configuration
    LocalAgent->>Collectors: Probe mandatory coverage and start events
    Collectors-->>LocalAgent: Ready checkpoint or explicit capability gap
    LocalAgent->>Collectors: Snapshot processes and scoped inventory
    Collectors-->>LocalAgent: Findings and events observed during scan
    LocalAgent->>LocalAgent: Reconcile identity, coverage and event order
    LocalAgent->>LocalAudit: Commit admission report and outbox
    LocalAgent->>Backend: Submit report and checkpoint for admission
    Backend-->>LocalAgent: Revision-bound lease or refusal reasons
    LocalAgent->>LocalAgent: Check intervening events and current health
    LocalAgent-->>ParticipantApp: Show effective status and required actions
```

### runtime enforcement

Source is docs/diagrams/runtime-enforcement.mmd.

```mermaid
sequenceDiagram
    participant OSCollectors
    participant Detection
    participant SessionController
    participant LocalAudit
    participant ParticipantApp
    participant Backend
    OSCollectors->>Detection: Process instance and available identity evidence
    Detection->>SessionController: Supported execution finding with rule version
    SessionController->>SessionController: Apply event policy and invalidate local verification
    SessionController->>LocalAudit: Commit finding, decision, revision and outbox
    LocalAudit-->>SessionController: Durable commit acknowledged
    SessionController-->>ParticipantApp: Suspended with reason and review route
    LocalAudit->>Backend: Send idempotent event batch
    Backend->>Backend: Persist evidence and authoritative suspension
    Backend-->>LocalAudit: Accepted event IDs and session revision
    ParticipantApp->>Backend: Request organizer review
    Backend-->>ParticipantApp: Authorized decision and explanation
    Backend-->>SessionController: Reinstatement authorization requires fresh preflight
```

### Original FigJam system overview

Source is FigJam node graph exported 7 December 2026.

```mermaid
flowchart TB
    n1_3["Participant application"]
    n1_6["Rust monitoring agent"]
    n1_9["Organizer console"]
    n1_13["Enrollment, heartbeats and review"]
    n1_17["Authenticated event API"]
    n1_20["Policies, consent and audit database"]
    n1_3 -->|"Enroll and consent"| n1_17
    n1_6 -->|"Sync evidence and health"| n1_17
    n1_9 -->|"Review sessions"| n1_17
    n1_17 -->|"Dispatch requests"| n1_13
    n1_13 -->|"Read and persist"| n1_20

```

### Original FigJam endpoint pipeline

Source is FigJam node graph exported 7 December 2026.

```mermaid
flowchart TB
    n2_32["Installation and model inventory"]
    n2_35["Process and service observations"]
    n2_38["Mass-storage observations"]
    n2_42["Normalize observations"]
    n2_45["Coverage and permission report"]
    n2_48["Versioned signature catalog"]
    n2_51["Identify and correlate"]
    n2_54["Evidence classification"]
    n2_57["Inventory only"]
    n2_60["Candidate needs review"]
    n2_63["Confirmed execution finding"]
    n2_66["Versioned event policy"]
    n2_69["Evaluate policy and health"]
    n2_72["Collector health supervisor"]
    n2_75["Update local session eligibility"]
    n2_78["Persist redacted audit events"]
    n2_81["Queue backend synchronization"]
    n2_84["Notify participant"]
    n2_87["Participant application"]
    n2_32 --> n2_42
    n2_35 --> n2_42
    n2_38 --> n2_42
    n2_42 -->|"Available evidence"| n2_51
    n2_42 -->|"Visibility gaps"| n2_45
    n2_48 -->|"Identity rules"| n2_51
    n2_51 --> n2_54
    n2_54 -->|"Installed or model artifact"| n2_57
    n2_54 -->|"Ambiguous identity"| n2_60
    n2_54 -->|"Supported identity active"| n2_63
    n2_57 --> n2_78
    n2_60 --> n2_69
    n2_63 --> n2_69
    n2_45 --> n2_69
    n2_72 -->|"Readiness and failures"| n2_69
    n2_66 -->|"Competition rules"| n2_69
    n2_69 --> n2_75
    n2_87 -->|"Consent and scan requests"| n2_75
    n2_75 --> n2_78
    n2_75 --> n2_84
    n2_78 --> n2_81

```

### Original FigJam session lifecycle

Source is FigJam node graph exported 7 December 2026.

```mermaid
flowchart TB
    n3_133["Start"]
    n3_134["Not Verified"]
    n3_139["Verified"]
    n3_142["Action Required"]
    n3_145["Suspended"]
    n3_148["Under Review"]
    n3_133 --> n3_134
    n3_134 -->|"Preflight and monitoring pass"| n3_139
    n3_134 -->|"Active tool or incomplete coverage"| n3_142
    n3_142 -->|"Recheck passes"| n3_139
    n3_139 -->|"Confirmed prohibited execution"| n3_145
    n3_139 -->|"Essential monitoring lost"| n3_145
    n3_139 -->|"Ambiguous policy conflict"| n3_142
    n3_142 -->|"Review requested"| n3_148
    n3_145 -->|"Organizer reviews evidence"| n3_148
    n3_148 -->|"Reinstatement authorized"| n3_134
    n3_148 -->|"Suspension upheld"| n3_145
    n3_139 -->|"Session stopped"| n3_134
    n3_142 -->|"Monitoring stopped"| n3_134

```

### Full editable-board archive

The full board image includes all nine numbered views and review notes. The exported node graph preserves the labels and connections used for the three reconstructed original views.

[Open editable board](https://www.figma.com/board/khHS1yqPXt0D38dX142iFe?node-id=0-1)
[Node graph archive](figures/figjam-source.xml)

## 20. December runtime implementation and handoff state

The new monitor command connects the source interface, source-generation health,
baseline reconciliation, timed rescans, bounded retry and the runtime projection.
The experimental Windows adapter uses a current-session WMI helper. Its five
fixed basenames match M2's native selector set. The helper projects only process
ID, session ID and event-generation time and verifies the session before output.
It uses the current token, with explicit consent and no automatic elevation.

The source declares unknown loss visibility. It therefore stays incomplete even
when subscription and delivery succeed. WMI event timestamps remain separate
from process creation identity. Event-only records keep missing identity.

M3.5 now has a bounded monitor invocation, periodic rescans and cooperative stop.
M3.6 has bounded backoff, generation replacement, retry exhaustion and historical
gap retention. M3.7 has a separate runtime schema 1, text/JSON projection and the
latest minimized M2 snapshot report. Existing M2 schema 2 is preserved.

Eight deterministic monitor cases and a rescan-provenance case cover these paths.
Format, strict Clippy, build and strict rustdoc pass. The selected 85 integration
tests pass locally. The default suite also encountered the existing inventory
fixtures' ancestor-access restrictions in this execution environment. Its
sharing-conflict assertion failed, and the remaining shared-lock cases then
reported poisoned-lock failures. At code commit `ce8cfec`, all six hosted Rust
CI jobs passed across the Windows fixtures and Linux shared contracts. CodeRabbit
review was still running when this handoff was prepared. Hosted fixtures do not
close the Windows desktop event-delivery gate.

A consented three-second host attempt returned AccessDenied during subscription,
zero events, no baseline and successful owned-helper cleanup. It returned exit 3
with NotIssued eligibility. This is permission-denial evidence. Successful
desktop receipt, source-side scope, loss, cleanup under active delivery,
short-lived recall and the Windows 10/11 matrix remain outstanding.

Full M3 acceptance remains open. The incoming owner should use the experimental
command and its fixtures to continue integration, then close the platform cases
before claiming a supported runtime monitor.

```powershell
anti-ai-guard monitor --consent --processes --source wmi-experimental --duration-secs 30 --json
```

The experimental monitor is now on `main`. Use the current guides below for the
command, report contract and repeatable tests.

[Runtime command and wire contract](../runtime-monitor.md) · [Monitor case index](../test-cases/m3-monitor.md)
