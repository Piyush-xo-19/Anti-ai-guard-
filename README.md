# Anti-AI Guard

**An open-source monitoring system for programming competitions that ban AI assistance.**

![Status: in development](https://img.shields.io/badge/status-in_development-orange)
![Planned platforms: Windows and Linux](https://img.shields.io/badge/planned_platforms-Windows_%7C_Linux-blue)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

Anti-AI Guard exists so participants can enjoy coding the manual way. During a competition they may use documentation, the internet, GitHub, terminals, compilers and package managers, but no AI help of any kind: no AI coding assistants, no AI chat apps and no locally running AI models. See the [no-AI competition rule](docs/decisions.md#no-ai-help-during-competitions-2026-12-20).

Each participant starts the program on their own laptop and can stop it at any time. When a known AI tool runs there, the participant and the organizers are told, and an organizer goes to look. The program closes, blocks and changes nothing, and a person decides.

> **Current stage: built and tested, not released, and not used in a competition yet.**
>
> - One program does both sides: the [check and the monitoring](docs/guide-participant.md) on a laptop with Windows or Ubuntu, and the [organizers' page](docs/guide-organizer.md) on a computer with Windows, with an [encrypted connection](docs/m5-plan.md#m52-rules) between them. It finds AI tools by their [program names](docs/process-snapshots.md#known-program-names), in every account of the laptop.
> - Automated tests run both sides from start to end on Windows Server and on Ubuntu, as administrator, with harmless programs under the names of AI tools. There, an alert usually takes about [two seconds on Windows](docs/m6-plan.md#m63-measurements) and [less than a tenth of a second on Ubuntu](docs/m8-plan.md#m85-package-guide-measurements).
> - Not done yet: a run on two computers, live monitoring on Windows 11, a laptop with Ubuntu, and an event with real AI tools. See [what is left to run](docs/m6-plan.md#m64-what-is-left-to-run).

## Try it on one computer

You need the [build tools](docs/development.md#prerequisites), and no AI tool may run. In a terminal in the project folder:

```powershell
cargo build --release --locked
cd target\release
.\anti-ai-guard.exe enroll --new --database event.db --address 127.0.0.1:8471 --seats 12 --out seats
.\anti-ai-guard.exe organizer --database event.db --listen 127.0.0.1:8471
```

Open the printed address in a browser. Then join as a participant, in a second terminal in the same folder, opened as administrator:

```powershell
.\anti-ai-guard.exe join --consent --include-path --file seats\seat-012.json
```

Press "Grant verification" on the page, and once more on the page that asks. Then start a harmless stand-in for an AI tool in a third terminal in that folder. It is a copy of this program under another name:

```powershell
Copy-Item anti-ai-guard.exe ollama.exe
.\ollama.exe organizer --new --database other.db --port 8480
```

Both sides show the alert. Ctrl+C ends each program. The guides for [organizers](docs/guide-organizer.md) and [participants](docs/guide-participant.md) describe a real event.

## Explore the project

- [Guide for organizers](docs/guide-organizer.md) and [guide for participants](docs/guide-participant.md)
- [How the program is built](docs/structure.md): its parts, what passes between them, and how to take part
- [What the program reads, keeps and sends](docs/privacy.md)
- [Diagnostic monitor command and runtime report](docs/runtime-monitor.md)
- [Current status and milestone plan](PROJECT_STATUS.md)
- [Accepted decisions and open proposals](docs/decisions.md)
- [M2 implementation plan](docs/m2-plan.md)
- [Remaining M2 completion work](docs/m2-completion.md)
- [M2 closure and M3 delivery queue](docs/delivery-plan.md)
- [M3 runtime plan](docs/m3-plan.md)
- [M3 source research and experiment checklist](docs/m3-source-review.md)
- [M4](docs/m4-plan.md), [M5](docs/m5-plan.md) and [M6 plan](docs/m6-plan.md)
- Next, each step with its design: [M7, an easier event day](docs/m7-plan.md), and [M8, Linux](docs/m8-plan.md)
- [Project handoff](docs/handoff/PROJECT-HANDOFF.md) and [PDF](docs/handoff/Anti-AI-Guard-Handoff.pdf): the plan and diagrams as of 7 December 2026
- [Build, run and test the CLI](docs/development.md)
- [Shared contracts and synthetic diagnostic example](docs/shared-contracts.md)
- [Bounded Windows installation inventory](docs/installation-inventory.md)
- [Process snapshots](docs/process-snapshots.md)
- [Pinned native artifact identity pilot](docs/artifact-identity.md)
- [Guarded boot identity and limits](docs/boot-identity.md)
- [Combined scans and text/JSON reports](docs/diagnostic-reports.md)
- [Public JSON schema v2 and compatibility](docs/report-schema-v2.md)
- [Validation evidence and remaining M2 gates](docs/validation/README.md)
- [Test cases, current coverage and dated runs](docs/test-cases/README.md)
- [Competition policy](#competition-policy)
- [How it is intended to work](#how-it-is-intended-to-work)
- [Architecture](#architecture)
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

This is the whole design. Not implemented yet: signed event policies (step 2), and services, storage devices and model folders (steps 4 and 6).

1. **Enroll and consent.** The participant joins an event, sees its rules and inspection scope, and explicitly accepts monitoring.
2. **Check capabilities.** The agent checks platform support, inspection permissions, collector readiness, and policy/signature validity.
3. **Start observation before scanning.** Runtime observation starts before the initial scan completes, reducing the admission gap.
4. **Run preflight.** Targeted collectors inventory supported installations, observable active processes and services, approved storage, and known model directories. Events that arrive during the scan are read after it.
5. **Evaluate admission.** Installed inactive tools remain inventory findings. Active prohibited tools require closure. Incomplete required coverage cannot produce a verified session.
6. **Monitor the session.** Recognized process launches, health checks, storage events, and periodic targeted rescans feed the detection and policy engines.
7. **Explain and review.** Findings produce a reasoned session decision and a minimal audit record. Organizer-authorized reinstatement requires a fresh preflight.

This is **detection followed by competition-session enforcement**. It is not guaranteed operating-system execution prevention: a process may start and perform work before it is detected.

## Architecture

The program on the laptop is a **Rust agent running in user mode**. It finds running and installed AI tools on Windows and on [Linux](docs/process-snapshots.md#on-linux). A custom kernel driver is outside v1.

The first version is for **Windows 11 and Ubuntu 24.04 or newer** ([decision](docs/decisions.md#one-first-version-for-windows-and-linux-2027-01-02)); Windows 10 is best-effort after its end of support. A scan works for a standard user and says what it could not see. The participant's command needs administrator rights, because Windows tells only administrators which programs start, and Linux tells only them which file each program is. These are implementation targets, not validated platform support. See the [coverage contract](docs/coverage-matrix.md) and [acceptance plan](docs/acceptance-plan.md).

[How the program is built](docs/structure.md) shows the code as it is, with diagrams. The [detailed v1 architecture draft](docs/architecture-v1.md) is the older proposal for the whole product: module contracts, admission and runtime flows, evidence handling, verification leases, permission boundaries, recovery behavior, and decisions awaiting review.

```mermaid
flowchart LR
    os["Observations of Windows or Linux"] --> agent["Participant's laptop: join"]
    agent <--> participant["Participant's window"]
    agent --> local[("Record on the laptop")]
    agent <-->|"Encrypted, authenticated"| backend["Organizers' computer: organizer"]
    organizer["Organizers' page in a browser"] <-->|"Review and decisions"| backend
    backend --> records[("The event's file")]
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

Both sides are one program. The organizers' side keeps an event in one SQLite file. These are module boundaries, not separate services.

[Open the editable architecture draft in FigJam](https://www.figma.com/board/khHS1yqPXt0D38dX142iFe). This README remains the public entry point if access to the board is restricted.

### Session eligibility

| State | Meaning |
| --- | --- |
| **Not Verified** | Admission has not passed, or the session has stopped |
| **Verified** | Admission passed and required monitoring is operational |
| **Action Required** | A preflight conflict, coverage gap, or ambiguous policy issue needs attention |
| **Suspended** | Confirmed prohibited execution or essential monitoring loss ended verified status |
| **Under Review** | An authorized organizer is evaluating evidence and context |

Monitoring health and network connectivity are tracked separately from eligibility. An offline queue does not, by itself, authorize offline participation. The organizers' page shows a laptop as silent after 30 seconds without a message, and the laptop sends what it kept once it is connected again. The page then says for how long a verified laptop was silent. A longer silence does not end the verification by itself: a person goes and looks ([decision](docs/decisions.md#first-windows-then-linux-and-what-an-event-keeps-2027-01-01)).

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

User-mode monitoring cannot guarantee integrity against hostile administrator/root access. Some metadata requires additional privileges. Polling can miss short-lived processes, so event telemetry, regular scans, and measured coverage are needed. Incomplete inspection must be reported explicitly.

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
| **M3 — Runtime observation** | Process-event collectors, health checks, and failure reporting | Live events from Windows, finite lifecycle, recovery and runtime reports implemented. Desktop source validation remains open. |
| **M4 — Session and audit** | Policy transitions, bounded local persistence, notifications, and synchronization contract | [In progress](docs/m4-plan.md): session state machine, local audit log, alert rules, the agent's side of the [sync contract](docs/sync-contract-v1.md) and the connection to the monitor are implemented, and the participant's command of M5 uses them. [Some decisions](docs/m4-plan.md#still-open) are open. |
| **M5 — Organizer workflow** | Enrollment, heartbeats, evidence review, and participant/organizer interfaces | [Started](docs/m5-plan.md): the organizers' side of the sync contract, their screen (`organizer`), enrollment and an encrypted connection (`enroll`, `--listen`), an event source that counts lost process events and the participant's command (`join`) are implemented. No run with two computers yet. |
| **M6 — Controlled validation** | Windows/Linux acceptance results, measured performance, privacy checks, and release documentation | [Started](docs/m6-plan.md): checks that hold the program to [what it says it reads, keeps and sends](docs/privacy.md), a [package](docs/m6-plan.md#m62-package-and-guides) with guides for [organizers](docs/guide-organizer.md) and [participants](docs/guide-participant.md) and [measurements](docs/m6-plan.md#m63-measurements) are implemented. The runs on real computers are not done, and nothing is released. |
| **M7 — Easier event day** | Seat numbers, alerts that nobody misses, a page for a full room, a start with a double-click, a summary, and a step that prepares a release | [Started, with the design of each step](docs/m7-plan.md): one command enrolls a whole room, and the organizers' page shows the seat. An alert rings on the organizers' computer and comes in front of the participant's other windows. On the page, those who need someone come first, and everyone else takes one line. Participants start with a double-click. After the event, one command writes a page with every alert and decision by seat |
| **M8 — Linux laptops** | The participant's program for Ubuntu | [Started, with the design of each step](docs/m8-plan.md): a participant's session works from start to end on GitHub's Ubuntu, with the same messages as on Windows. In a trial there, the real Codex, Claude Code and OpenCode were recognized by their exact version. There is a package, and the guide for participants has both systems. A run on a real laptop is missing |

The first version, **0.1**, will be for Windows 11 and Ubuntu. It comes after M8 and the [runs on real computers](docs/m6-plan.md#m64-what-is-left-to-run). AI features in code editors, a signed program and Mac come later and have no plan yet.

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

The program can be built and run after installing the pinned Rust toolchain and a C compiler:

```powershell
cargo fetch --locked
cargo build --locked --offline
.\target\debug\anti-ai-guard.exe --help
.\target\debug\anti-ai-guard.exe --version
```

See [development instructions](docs/development.md) for prerequisites, checks and known environment limitations. `scan --consent` now combines explicitly selected roots and/or `--processes`; add `--json` for structured output. For installation candidates, run `anti-ai-guard.exe inventory --consent --npm-prefix "C:\approved\npm-prefix"` with a root you choose. See the [inventory scope and limits](docs/installation-inventory.md); installation is never proof of execution.

To exercise M2.2 with hard-coded synthetic data and no device inspection, run `cargo run --locked --offline --example diagnostic`. See the [shared-contract guide](docs/shared-contracts.md) for its output and identity/coverage boundaries.

## Contributing

Code, architecture feedback, platform research, acceptance scenarios, and documentation improvements are welcome. [How to take part](docs/structure.md#how-to-take-part) says how to choose a piece of work. Please read [CONTRIBUTING.md](CONTRIBUTING.md) before proposing a change.

Use synthetic or redacted examples in public issues. Do not upload participant inventories, private command lines, credentials, model prompts, or personal files.

## License

[MIT](LICENSE) — Copyright (c) 2026 Piyush Gupta.
