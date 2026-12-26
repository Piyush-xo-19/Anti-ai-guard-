# Anti-AI Guard

The [project handoff](docs/handoff/PROJECT-HANDOFF.md) and [PDF](docs/handoff/Anti-AI-Guard-Handoff.pdf) capture the 7 December milestone plan, architecture diagrams and transfer checklist. The experimental monitor has since merged in [PR #56](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/56). See [project status](PROJECT_STATUS.md) for later changes and outstanding desktop tests.

**An open-source monitoring system for programming competitions that ban AI assistance.**

![Status: candidate preflight](https://img.shields.io/badge/status-candidate_preflight-amber)
![Planned platforms: Windows and Linux](https://img.shields.io/badge/planned_platforms-Windows_%7C_Linux-blue)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

Anti-AI Guard exists so participants can enjoy coding the manual way. During a competition they may use documentation, the internet, GitHub, terminals, compilers and package managers, but no AI help of any kind: no AI coding assistants, no AI chat apps and no locally running AI models. See the [no-AI competition rule](docs/decisions.md#no-ai-help-during-competitions-2026-12-20).

The design combines a pre-event software inventory, runtime observation of recognized coding assistants, and a competition-session policy. Participants retain control of their personal laptops.

> **Current stage: M2 preflight and experimental M3 runtime diagnostics.** Consented bounded installation inventory and current-session process-name candidates work with text/JSON output. The process scan also finds common AI chat apps and local AI runtimes by [program name](docs/process-snapshots.md#known-program-names). M2.6 validation tooling is available, but the full Windows 11 desktop exit gate remains incomplete. A guarded boot adapter and four [pinned native identity rules](docs/artifact-identity.md) are implemented; unpinned variants remain candidates. The finite WMI monitor is experimental. An event tracing source that counts lost events, an organizers' screen, an encrypted connection and the participant's [`join` command](docs/m5-plan.md#m55-rules) exist; they have not run on two computers. An installer and a supported release remain pending.

The reports use [JSON schema v2](docs/report-schema-v2.md), preserving FILETIME
identity as a decimal string and distinguishing operational gaps from expected
identity limitations. M3.1 has begun with Windows 11 event source access checks.
The current standard-user account was denied the filtered WMI subscriptions
and provider-free real-time ETW session creation.
[M3.1 results](docs/test-cases/runs/2026-11-15-m3-1-access.md)

M3.2 runtime contracts are merged. M3.4 adds bounded event buffering and
baseline evidence reconciliation exercised with synthetic inputs. The elevated
Windows 11 delivery trial is deferred.
[M3.2 cases](docs/test-cases/m3-2.md) | [M3.4 cases](docs/test-cases/m3-4.md)

## Explore the project

- [Experimental monitor command and runtime report](docs/runtime-monitor.md)
- [Current status and milestone plan](PROJECT_STATUS.md)
- [Accepted decisions and open proposals](docs/decisions.md)
- [M2 implementation plan](docs/m2-plan.md)
- [Remaining M2 completion work](docs/m2-completion.md)
- [M2 closure and M3 delivery queue](docs/delivery-plan.md)
- [M3 runtime plan](docs/m3-plan.md)
- [M3 source research and experiment checklist](docs/m3-source-review.md)
- [Build, run and test the CLI](docs/development.md)
- [Shared contracts and synthetic diagnostic example](docs/shared-contracts.md)
- [Bounded Windows installation inventory](docs/installation-inventory.md)
- [Current-session process snapshots](docs/process-snapshots.md)
- [Pinned native artifact identity pilot](docs/artifact-identity.md)
- [Guarded boot identity and limits](docs/boot-identity.md)
- [Combined scans and text/JSON reports](docs/diagnostic-reports.md)
- [Public JSON schema v2 and compatibility](docs/report-schema-v2.md)
- [Validation evidence and remaining M2 gates](docs/validation/README.md)
- [Test cases, current coverage and dated runs](docs/test-cases/README.md)
- [Competition policy](#competition-policy)
- [How it is intended to work](#how-it-is-intended-to-work)
- [Proposed architecture](#proposed-architecture)
- [Detailed v1 architecture](docs/architecture-v1.md)
- [Windows prototype coverage](docs/coverage-matrix.md)
- [Acceptance plan](docs/acceptance-plan.md)
- [Scope and privacy](#scope-and-privacy)
- [Development roadmap](#development-roadmap)
- [Working in small chunks](#working-in-small-chunks)
- [Contributing](CONTRIBUTING.md)

## Why this project exists

Restricting AI coding assistance involves more than checking which applications are installed. Coding assistants can run as desktop applications, CLI tools, package-manager entry points, or background services. Meanwhile, participants legitimately need Python, Node.js, npm, pip and compilers, and may have AI tools installed for work outside the competition.

Anti-AI Guard separates **installation**, **observed execution**, and **policy decisions**. It targets recognized tools and explainable evidence without treating an entire development environment as prohibited.

The earlier design discussion used the name **Anti-LLM Guard**. This repository uses **Anti-AI Guard** for the same project.

## Competition policy

### Policy A: installation is allowed; prohibited execution is restricted

Participants may keep previously installed AI tools: coding assistants, AI chat apps and local AI runtimes. Installation alone is not a violation; running them during a competition is.

| Observation | Intended response |
| --- | --- |
| A recognized AI tool is installed but inactive | Inventory only; organizers see it as information, never an alert; no installation-based penalty |
| A recognized AI tool is running before admission | Request closure and repeat the relevant checks |
| Prohibited execution is confirmed during a verified session | Record evidence, flag the participant (suspend verified status), and alert both the participant and organizers; an organizer reviews in person |
| Evidence is ambiguous | Request review; no automatic disqualification |
| A local AI runtime (for example Ollama or LM Studio) is installed, or a model file is present | Inventory separately; no automatic violation |
| A local AI runtime is running during a verified session | Prohibited while running, like any other AI tool; no approved-project exception |
| Essential monitoring becomes unavailable | End verified status with a distinct monitoring-failure reason |

Internet access, documentation, GitHub, Git, npm, pip, compilers, and traditional non-AI autocomplete remain permitted. Python, Node.js, interpreters, model files or a listening port alone never establish a violation.

**The system will not automatically uninstall software, delete files, or terminate personal applications.** Competition penalties and disqualification remain organizer decisions under published rules.

## How it is intended to work

1. **Enroll and consent.** The participant joins an event, sees its rules and inspection scope, and explicitly accepts monitoring.
2. **Check capabilities.** The agent checks platform support, inspection permissions, collector readiness, and policy/signature validity.
3. **Start observation before scanning.** Runtime observation starts before the initial scan completes, reducing the admission gap.
4. **Run preflight.** Targeted collectors inventory supported installations, observable active processes and services, approved storage, and known model directories. Events arriving during the scan are reconciled.
5. **Evaluate admission.** Installed inactive tools remain inventory findings. Active prohibited tools require closure. Incomplete required coverage cannot produce a verified session.
6. **Monitor the session.** Recognized process launches, health checks, storage events, and periodic targeted rescans feed the detection and policy engines.
7. **Explain and review.** Findings produce a reasoned session decision and a minimal audit record. Organizer-authorized reinstatement requires a fresh preflight.

This is **detection followed by competition-session enforcement**. It is not guaranteed operating-system execution prevention: a process may start and perform work before it is detected.

## Proposed architecture

The endpoint is planned as a **Rust agent running in user mode**, with separate Windows and Linux collectors. A custom kernel driver is outside v1.

The first prototype targets **native Windows 11**; Windows 10 is best-effort after its end of support, and Linux follows later in v1. Standard-user inspection is the proposed first baseline, with access gaps disclosed and optional elevated diagnostics investigated separately. These are implementation targets, not validated platform support. See the [coverage contract](docs/coverage-matrix.md) and [acceptance plan](docs/acceptance-plan.md).

Read the [detailed v1 architecture draft](docs/architecture-v1.md) for module contracts, admission and runtime flows, evidence handling, verification leases, permission boundaries, recovery behavior, and decisions awaiting review.

```mermaid
flowchart LR
    os["Windows / Linux observations"] --> agent["Rust monitoring agent"]
    participant["Participant application"] <-->|"Authenticated local IPC"| agent
    agent --> local[("Local audit and offline queue")]
    agent <-->|"Authenticated encrypted sync"| backend["Organizer backend — proposed"]
    organizer["Organizer console — proposed"] <-->|"Review and event policy"| backend
    backend --> records[("Event records and audit")]
```

| Component | Responsibility |
| --- | --- |
| Platform collectors | Observe installations, processes, services, storage, and targeted model artifacts; report visibility gaps |
| Detection and correlation engine | Combine supported executable identity, package metadata, hashes, entry points, and process context |
| Policy and session controller | Apply event rules to evidence, admission, and health; explain each state transition |
| Health supervisor | Track collector continuity, permission loss, event loss, policy validity, and logging failures |
| Local event store | Retain minimal evidence and queue synchronization within a defined retention limit |
| Participant application | Present consent, findings, closure requests, notifications, and monitoring status |
| Organizer backend and console | Manage enrollment, policy distribution, heartbeats, authoritative event records, and review |

The backend is proposed as one application with a relational database; its implementation stack and first-release scope remain open. These are module boundaries, not a commitment to separate microservices.

[Open the editable architecture draft in FigJam](https://www.figma.com/board/khHS1yqPXt0D38dX142iFe). This README remains the public entry point if access to the board is restricted.

### Session eligibility

| State | Meaning |
| --- | --- |
| **Not Verified** | Admission has not passed, or the session has stopped |
| **Verified** | Admission passed and required monitoring is operational |
| **Action Required** | A preflight conflict, coverage gap, or ambiguous policy issue needs attention |
| **Suspended** | Confirmed prohibited execution or essential monitoring loss ended verified status |
| **Under Review** | An authorized organizer is evaluating evidence and context |

Monitoring health and network connectivity are tracked separately from eligibility. An offline queue does not, by itself, authorize offline participation. Missing heartbeats must eventually expire organizer-facing verification; the deadline and reconnection rules still need agreement.

## Scope and privacy

### Planned v1 coverage

- Inventory supported installations of Codex CLI, Claude Code, OpenCode, Cursor, and subsequently documented coding tools.
- Observe recognized native, package-manager-launched, and background execution paths where platform telemetry supports them.
- Inventory local AI runtimes such as Ollama and LM Studio and desktop AI chat apps separately from coding assistants, and treat their execution during a session as prohibited.
- Inspect known, scoped model directories for artifact indicators without reading model contents.
- Observe supported mass-storage attachment and removal, distinguishing storage from ordinary USB input devices.
- Maintain health reporting, local audit records, and participant-facing explanations.

These are coverage goals, not a statement that all versions or installation methods are detectable. A platform and installation-variant matrix must define supported cases before implementation claims are made.

### Privacy commitments

What the current program reads, keeps and sends, and how that is checked, is on the
[privacy page](docs/privacy.md). The commitments:

- Explicit participant consent and a disclosed inspection scope.
- No keystroke capture, terminal-history collection, source-code capture, or personal-document inspection in v1.
- Targeted discovery rather than whole-disk content scanning.
- Do not read process command lines; they can contain private paths, tokens and personal data. Identity uses executable metadata, hashes, parent processes and services.
- Minimal evidence: timestamps, relevant identity, rule/policy versions, observation source, evidence class, execution status, and policy action.
- Bounded retention, controlled organizer access, and a documented review process.
- Participants can stop monitoring; doing so ends verification without preventing normal computer use.

### Known limits

Known signatures can miss renamed, modified, or custom agents. Generic Python or Node.js programs can call model APIs without revealing whether they assist coding or implement a legitimate project feature.

User-mode monitoring cannot guarantee integrity against hostile administrator/root access. Some metadata requires additional privileges. Polling can miss short-lived processes, so event telemetry, reconciliation, and measured coverage are needed. Incomplete inspection must be reported explicitly.

Browser assistance, IDE extension controls, VM/WSL/container coverage, and activity on separate devices are not covered by the initial endpoint design. Detecting an IDE process does not establish which of its features was used. Organizers are expected to block AI websites and cloud AI services through DNS filtering on the venue network; that control is outside the agent and can be bypassed by a phone hotspot, encrypted DNS or a VPN. A program that runs a model inside its own process (for example a Python script) cannot be reliably detected.

## Development roadmap

See [PROJECT_STATUS.md](PROJECT_STATUS.md) for current progress, the [decision log](docs/decisions.md) for agreed choices and pending reviews, and the [M2 plan](docs/m2-plan.md) for the proposed implementation chunks. These are public contributor references; no private maintainer tracker is required.

The maintainer started bounded Windows 11 M3.1 trials while M2 validation
continues. Windows 10 is best-effort and no longer required for M2 acceptance
([decision](docs/decisions.md#windows-10-best-effort-windows-11-the-required-desktop-2026-12-19)).
[M2 checklist](docs/m2-completion.md) · [M3 plan](docs/m3-plan.md)

Each milestone will be split further into reviewable changes. The status column distinguishes implemented preflight pieces from pending validation and later planned functionality.

| Milestone | Deliverable | Status |
| --- | --- | --- |
| **M0 — Public foundation** | README, MIT license, contribution workflow, and architecture draft | Complete |
| **M1 — Coverage and design** | Windows 11 target matrix (Windows 10 best-effort), proposed privilege scope, evidence rules and acceptance plan | Documents ready for review; tests not run |
| **M2 — Read-only preflight** | Rust structure, detection interfaces, installation/process inventory, reports, and tests | Collectors, reports and four native identity pins implemented; full boot/desktop acceptance incomplete |
| **M3 — Runtime observation** | Process-event collectors, reconciliation, health checks, and failure reporting | Experimental WMI adapter, finite lifecycle, reconciliation, recovery and runtime reports implemented. Desktop source validation remains open. |
| **M4 — Session and audit** | Policy transitions, bounded local persistence, notifications, and synchronization contract | [In progress](docs/m4-plan.md): session state machine, local audit log, alert rules, the agent's side of the [sync contract](docs/sync-contract-v1.md) and the connection to the monitor are implemented, and the participant's command of M5 uses them. [Some decisions](docs/m4-plan.md#still-open) are open. |
| **M5 — Organizer workflow** | Enrollment, heartbeats, evidence review, and participant/organizer interfaces | [Started](docs/m5-plan.md): the organizers' side of the sync contract, their screen (`organizer`), enrollment and an encrypted connection (`enroll`, `--listen`), an event source that counts lost process events and the participant's command (`join`) are implemented. No run with two computers yet. |
| **M6 — Controlled validation** | Windows/Linux acceptance results, measured performance, privacy checks, and release documentation | [Started](docs/m6-plan.md): checks that hold the program to [what it says it reads, keeps and sends](docs/privacy.md), a [package](docs/m6-plan.md#m62-package-and-guides) with guides for [organizers](docs/guide-organizer.md) and [participants](docs/guide-participant.md) and [measurements](docs/m6-plan.md#m63-measurements) are implemented. The runs on real computers are not done, and nothing is released. |

Windows 11 is the required first-prototype desktop platform; Windows 10 is best-effort. M2.3 uses the current token without elevation, explicit bounded roots and candidate-only identity. Desktop lab releases, x64 validation, process privilege coverage and strong-identity predicates remain review/validation gates for those capabilities. Exact validated builds, later Linux configurations, offline verification rules, backend release scope and whole-application versus feature-level IDE restrictions remain open at their relevant milestones.

The initial engineering targets are at least 95% recall for supported known-agent cases, below 2% false positives across representative benign sessions, and detection of observable prohibited launches within five seconds. **A [first measurement](docs/m6-plan.md#m63-measurements) meets them with harmless stand-ins on Windows Server. They are not measured with real tools or on Windows 11.**

## Working in small chunks

We will build this project incrementally:

1. Define one concrete outcome and its acceptance criteria.
2. Make a focused change with an understandable diff.
3. Run checks appropriate to that change and report what remains untested.
4. Review the result, update the roadmap or decisions, and make a descriptive commit.
5. Push a focused PR, wait for CI and CodeRabbit to finish, address applicable findings, then merge before the next agreed chunk.

Use short-lived branches and pull requests as collaboration grows. Commit messages should explain the change, for example `docs: define process evidence rules` or `feat: add read-only package inventory`. Working features will be documented only after they exist and are validated.

The implemented foundation can be built and run after installing the pinned Rust toolchain and a C compiler:

```powershell
cargo fetch --locked
cargo build --locked --offline
.\target\debug\anti-ai-guard.exe --help
.\target\debug\anti-ai-guard.exe --version
```

See [development instructions](docs/development.md) for prerequisites, checks and known environment limitations. `scan --consent` now combines explicitly selected roots and/or `--processes`; add `--json` for structured output. For installation candidates, run `anti-ai-guard.exe inventory --consent --npm-prefix "C:\approved\npm-prefix"` with a root you choose. See the [inventory scope and limits](docs/installation-inventory.md); installation is never proof of execution.

To exercise M2.2 with hard-coded synthetic data and no device inspection, run `cargo run --locked --offline --example diagnostic`. See the [shared-contract guide](docs/shared-contracts.md) for its output and identity/coverage boundaries.

## Contributing

Architecture feedback, platform research, acceptance scenarios, and documentation improvements are welcome now. Please read [CONTRIBUTING.md](CONTRIBUTING.md) before proposing a change.

Use synthetic or redacted examples in public issues. Do not upload participant inventories, private command lines, credentials, model prompts, or personal files.

## License

[MIT](LICENSE) — Copyright (c) 2026 Piyush Gupta.
