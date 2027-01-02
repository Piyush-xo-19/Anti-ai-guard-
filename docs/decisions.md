# Project decision log

Updated: 2027-01-01 | Status: accepted choices and open proposals

[Public status](../PROJECT_STATUS.md) | [Architecture](architecture-v1.md) | [Coverage contract](coverage-matrix.md) | [M2 plan](m2-plan.md)

This log makes project direction understandable without access to private notes. Accepted decisions reflect maintainer instructions or established project requirements. Proposed decisions are not silently treated as approved or implemented. Validation results are separate from design approval.

## Accepted decisions

| Decision | Agreed direction | Consequence |
| --- | --- | --- |
| ADR-001: v1 execution environment | Ring 3/user mode; no custom kernel driver in v1 | Use supported OS observations; disclose limits rather than promise kernel-level prevention |
| ADR-002: Policy A | Inactive installed AI tools may remain; running any AI tool is prohibited during verified events (scope widened 2026-12-20) | Separate inventory, execution evidence, eligibility and organizer penalties |
| Endpoint language | Rust | Rust supplies bounded installation/process candidates and diagnostic reports; strong identity and desktop acceptance remain open |
| First prototype platforms | Native Windows 11 required; Windows 10 best-effort (revised 2026-12-19) | Windows 11 desktop evidence gates M2/M3; Windows 10 results are optional and never a support claim; Linux came later, and the [first version is for both](#one-first-version-for-windows-and-linux-2027-01-02) |
| Open-source license | MIT | Public contributions follow the repository license |
| Delivery workflow | Small, reviewable chunks with relevant checks and descriptive commits | Do not build the full product in one unreviewable change |
| Milestone ordering | Review scope before the affected implementation chunk | M2.1 foundation and M2.2 synthetic shared contracts authorized on 2026-10-29; inspection-specific privilege/lab/identity decisions remain pending before collection |
| M2.3 implementation scope | Maintainer authorized bounded installation inventory on 2026-10-29 | Explicit bin/npm-prefix roots, opt-in PATH, current token without elevation, candidate-only metadata; no production strong-identity approval |
| M2.4/M2.5/M2.6 authorization | Maintainer requested these chunks in order on 2026-10-29, with separate commits | Current-session read-only native candidates, integrated diagnostic reports and available validation; no invented boot/strong identity or desktop test results |
| Participant safeguards | Explicit consent and scoped inspection; no automatic uninstall, deletion, termination or disqualification | Preserve normal device use and provide explainable findings/review |
| Privacy boundary | No keystrokes, terminal history, source-code or personal-document capture in v1 | Collect only relevant metadata and redact sensitive launch information |
| Public planning | Publish milestone status, decisions and implementation plans | Contributors must not depend on the maintainer's ignored tracker |
| Feature delivery | One feature, build, run, essential tests, then push and independent testing | Testers/contributors report reproducible issues; critical and dependency-blocking bugs are fixed before building on them |

M2.1 authorization covers CLI/project setup, and the subsequent M2.2 authorization covers shared types and diagnostic evaluation of synthetic preclassified inputs. Neither approves standard-user/elevated collection coverage, x64 test configurations, real strong-identity predicates or automatic competition enforcement. The subsequent M2.3 authorization covers the narrow installation scope documented in the [inventory guide](installation-inventory.md). It does not settle real-artifact identity, exact desktop validation or process privilege coverage. The milestone plan otherwise remains unchanged.

M2.2 implements the existing diagnostic-only boundary: separate inventory/execution/coverage, retain versioned rule references and require review for incomplete identity. Rule approval in the shared type means approval for a diagnostic closure suggestion only. It is not catalog authentication or authorization to suspend a competition session. M4.5 adds a second, separate approval for [session evidence](m4-plan.md#m45-rules), which the four built-in rules have since 2026-12-27. See the [shared-contract guide](shared-contracts.md) for the implemented behavior and fixture boundary.

Administrator elevation is not a switch to Ring 0. Any later elevation proposal still needs a narrow purpose, explicit capability reporting and review.

## Open architecture decisions

These IDs correspond to the architecture document. A resolved part of a decision does not imply all related details are settled.

| ID | Area | Current decision / proposal | What remains |
| --- | --- | --- | --- |
| V1-D01 | Platform scope | Windows 11 required; Windows 10 best-effort: accepted 2026-12-19. Then Ubuntu 24.04 LTS or newer on Intel or AMD: [accepted 2027-01-01](#first-windows-then-linux-and-what-an-event-keeps-2027-01-01) | Proposed x64/lab releases need review; supported builds require actual results |
| V1-D02 | Privileges | Standard-user M2 baseline proposed; elevated diagnostics optional to investigate. On Linux the participant's program runs with `sudo`: [accepted 2027-01-01](#first-windows-then-linux-and-what-an-event-keeps-2027-01-01) | Review the scope and metadata gaps before M2; investigate event-source permissions in M3; a verified session needs [live events](#m5-starts-with-live-events-and-two-computers-2026-12-24), and with them administrator rights |
| V1-D03 | Organizer authority | Organizers grant, review and reinstate since [M5.1](m5-plan.md#m51-rules). On their page a status expires after 30 seconds of silence. The verification itself does not end, and a person goes and looks: [accepted 2027-01-01](#first-windows-then-linux-and-what-an-event-keeps-2027-01-01). Standalone scanner diagnostic only | Whether real events need a stricter rule |
| V1-D04 | Offline operation | A laptop without a connection keeps watching and sends its record later. There is no deadline: [accepted 2027-01-01](#first-windows-then-linux-and-what-an-event-keeps-2027-01-01) | The 30 seconds until a laptop counts as silent were chosen for testing |
| V1-D05 | IDE restriction | Using AI editors during a competition breaks the no-AI rule; whole-app versus feature restriction unresolved (2026-12-20) | Decide after a small offline end-to-end test of the project; do not claim assistant-feature enforcement from an IDE process name |
| V1-D06 | Runtime/storage approvals | Local AI runtimes prohibited while running, no approved-project exception (accepted 2026-12-20); storage declarations proposed | Define storage approval fields, reviewer authority and unapproved-device policy |
| V1-D07 | Evidence lifecycle | Minimal redacted evidence and bounded storage required; each session log stops at 1 MiB (2026-12-23). The organizers delete an event's data after 30 days, and only they read it: [accepted 2027-01-01](#first-windows-then-linux-and-what-an-event-keeps-2027-01-01) | The guides say so from [M7.5](m7-plan.md#m75-after-the-event) on |
| V1-D08 | Packaging/stack | Rust endpoint agreed; SQLite for the local audit log (accepted 2026-12-23); other technology choices remain proposals | Choose dependencies for each chunk; backend/UI framework and agent packaging later |
| V1-D09 | Signature governance | Versioned identity rules proposed; suspending someone needs a separate rule approval, which the four pinned versions for Windows have (2026-12-27). The four for Linux (2027-01-02) only ask an organizer to look | Whether those for Linux count as proof too; review trusted artifacts/predicates before positive identity claims; signing/revocation ownership before distribution |

## M1-to-M2 review gate

Review these documents together:

1. [Coverage matrix](coverage-matrix.md): OS/mode scope, tool variants, evidence and gaps.
2. [Acceptance plan](acceptance-plan.md): positive/negative cases, privacy, failure behavior and required results.
3. [M2 plan](m2-plan.md): bounded implementation chunks and exclusions.

Approval should name the privilege baseline, lab scope, identity expectations and first implementation chunk. No test outcome, continuous monitoring guarantee or complete Windows support claim follows merely from approval.

## Recording future changes

For a material choice, record its status, date, concrete decision, rationale, consequences and evidence or review reference. For changes to a trust boundary, privileges, privacy scope or event policy, explain the impact before implementation. Keep earlier decisions discoverable when superseding them.

Update the architecture/coverage document and public status in the same focused documentation change when a decision affects them. Do not copy private handoff notes or personal machine inventories into this log.

## Public report wire contract (accepted 2026-10-30)

The existing M2.5 `serde_json` dependency and minimized `PublicReport` projection
remain the serialization path. Shared snapshots and arbitrary upstream strings
are not serialized directly. [Schema v1](report-schema-v1.md) freezes field shapes,
nulls, enum spellings and compatibility rules. Breaking wire changes require a
schema-version bump; policy and indicator versions remain separate. A shared
synthetic fixture must match the committed JSON/text golden files on every CI OS.
This resolves issue #9 without expanding collection or enforcement scope.

## Typed public DTOs (accepted 2026-10-30, issue #15)

Use direct `serde` with its `derive` feature for private public-output DTOs only.
This enables the already locked serde/proc-macro packages; it adds no new package
versions. Explicit serde renames decouple wire enum names from Debug. Text renders
from the typed minimized DTO, and `value()` remains a compatibility view built
from that DTO. Shared raw snapshot types do not derive serialization. The v1
JSON/text golden files must remain byte-identical in this refactor.

## Report schema v2 (accepted 2026-10-30, issues #14/#16)

Emit `creation_filetime` as a decimal string or null to preserve process identity
through JSON parsers that use doubles. This is a breaking type change and bumps
the public wire schema to 2. Internal shared-model schema version 1 is separate.
Add a required `operational_gaps` boolean: expected MissingBootIdentity limitations
alone do not indicate operational failure, but coverage remains incomplete and
exit 3. Errors, cancellation, invalid contracts and truncation are operational.
Unknown diagnostic reasons default to operational. No new clean/eligible status,
automatic control or collection scope follows. See [schema v2](report-schema-v2.md).

The #15 refactor commit preserves v1 goldens exactly; the subsequent v2 migration
intentionally updates goldens and the harness contract check. Validation evidence
artifact schemas remain version 1 because their formats did not change.

## M2 closure before M3 (accepted 2026-11-01)

The maintainer requested completing remaining M2 work before M3 implementation and confirmed only the current Windows 11 desktop is available. Publish the [M2 closure checklist](m2-completion.md) and [eight proposed M3 chunks](m3-plan.md), retaining all existing identity/boot and two-desktop acceptance requirements. Documentation planning does not waive a gate or choose a runtime source. M3 implementation is not authorized to proceed past this condition while M2 is incomplete.

The maintainer also requires CI and CodeRabbit to finish before merging, with applicable findings addressed. A cancelled or skipped review is not an approval; report and resolve the reason before merging.

## M2 boot identity implementation (2026-11-01)

The maintainer authorized the remaining identity work and available Windows 11
validation. Use a fixed self-process telemetry header for device-local OS boot
metadata; dynamically resolve the native query and accept only the validated
header-only capability. Do not request variable telemetry payload or foreign
argv. Unsupported layouts/statuses leave an explicit gap. The known overflow
header behavior is experimental per tested build, not a universal API guarantee.
[Boot identity design and limits](boot-identity.md) records the source and tests.
Restart/restore/Windows 10 evidence remains pending; this does not close M2.

## M2 pinned native identity pilot (2026-11-01)

Use reviewed compile-time SHA-256/size pins from official release provenance, with
Windows CNG hashing (since 2026-12-31 the library ring, which came with the encrypted
connection), retained no-reparse/no-write-sharing file guards, native image
file binding and live instance rechecks. Initial rule: Codex CLI0.166.0 x64 only.
No external catalog, runtime updater, broad hash scan or extra dependency is added.
Read-only QUERY_INFORMATION is attempted for the binding capability, with limited
query fallback; no process memory/control right is requested by the collector.
Native information class44 is experimental and empirically validated, not an
advertised public Win32 contract. Positive target and negative scanner controls
must pass; unsupported/denied behavior cannot promote identity. See [design](artifact-identity.md).
Add optional allowlisted artifact rule/catalog fields within schema v2; replace
the obsolete no-catalog limitation in goldens. Eligibility/actions remain diagnostic.
This does not certify injection resistance, unpinned variants or desktop completion.

## Native artifact scope expansion (2026-11-02)

The maintainer requested remaining M2 work with Windows 10 VM work deferred.
Freeze four native x64 pins in [ground truth](validation/native-artifacts.md),
retain differing provenance, and use existing exact digest/image-binding
predicates. OpenCode generations stay separate; no broader scanning or process
control follows. M2 still needs its remaining acceptance evidence; no M3 code.

## Continued milestone delivery (2026-11-06)

The maintainer authorized planning and carrying forward remaining M2 and then M3
work while busy. The [delivery queue](delivery-plan.md) makes the order, concrete
outcomes and machine-dependent tests public. Preserve small tested commits,
completed CI/CodeRabbit before merge, the existing M2-before-M3 entry gate and
the deferred Windows 10 evidence. General continuation does not turn unexecuted
acceptance into a pass or silently waive the two-desktop requirement. M3 source
research is preparation. After M2 closes and the experiment scope/privacy/privilege
review passes, bounded M3.1 trials may produce capability evidence and a source
decision. That evidence and the reviewed API/dependency choice gate M3.3 adapter
delivery, rather than blocking the experiments that establish them. No runtime
source is selected by the planning documents.

## Windows 11 first for M3 entry (2026-11-14)

The maintainer asked to finish the Windows 11 tests before starting M3 and to
defer Windows 10 until a VM is available. This changes the order of work:
Windows 10 results are not required to begin the bounded Windows 11 M3.1
experiments after Windows 11 closeout and experiment scope review. Windows 10
remains a prototype target and is still required for full two-platform M2
acceptance. Unexecuted cases stay open; the decision grants no support claim
and does not waive M3 source privacy, privilege or adapter review.

## M3.1 permission trial (2026-11-15)

The maintainer requested starting M3.1 while the remaining M2 cases stay open.
The first trial uses the Windows 11 standard-user token, filtered WMI queries,
and a temporary ETW control probe with zero providers. Both WMI process-event
subscriptions and ETW session creation were denied. Runtime source selection
remains open pending evidence for an alternative that fits the permission
model. Retain the M2 acceptance requirements and the M3.3 adapter review.
[Lab results](test-cases/runs/2026-11-15-m3-1-access.md)

## M3.2 while Windows delivery testing is deferred (2026-11-16)

The maintainer deferred the elevated ETW delivery trial until an authorized,
isolated Windows 11 lab is available and asked to continue development.
M3.2 may proceed with synthetic process events and health signals.
M3.1 source selection, permission evidence and the M3.3 adapter gate remain
open, as do the outstanding M2 desktop cases.
[M3 plan](m3-plan.md) | [Synthetic cases](test-cases/m3-2.md)

## M3.4 reconciliation while desktop testing is deferred (2026-11-24)

The maintainer requested further delivery while VM testing remains unavailable.
Proceed with the source-independent M3.4 buffering and baseline reconciliation
core, using synthetic runtime events and snapshots. M3.1 delivery evidence,
source selection and the M3.3 Windows adapter remain open. Integration with
the live source still follows its privilege and privacy review.
[M3.4 cases](test-cases/m3-4.md)

## Experimental M3 implementation review (2026-12-07)

The maintainer requested the remaining M3 implementation. Add an explicitly selected experimental WMI adapter using the current token, projected numeric metadata and the five fixed current-session native selectors. Loss visibility remains Unknown and WMI event time supplies no creation identity. Subscription access on the recorded host is denied. No elevation or access-policy change is performed. Source readiness/delivery, raw receipt scope, loss and cleanup still require actual desktop evidence before a supported-adapter claim. The finite lifecycle, rescan, generation recovery and separate runtime wire contract have deterministic fixtures. M3 acceptance stays open.

[Runtime contract](runtime-monitor.md)

## Windows 10 best-effort; Windows 11 the required desktop (2026-12-19)

The maintainer revised the first-prototype platform decision. Windows 10
reached end of support on 14 October 2025, and its consumer Extended Security
Updates ended in October 2026. Developing and validating new security tooling
against an unpatched OS is a poor use of limited lab time, and the deferred
Windows 10 VM had left full M2 acceptance without a path to closure.
[Windows 10 lifecycle](https://learn.microsoft.com/en-us/lifecycle/products/windows-10-home-and-pro)

- Native Windows 11 is the only required desktop platform for M2 and M3
  acceptance.
- Windows 10 is best-effort. The CLI is not blocked there, and reports still
  record the OS family. Windows 10 is never labeled supported or validated.
- Windows 10 lab results, if a disposable machine becomes available, may be
  recorded as additional evidence under their own exact configuration. They are
  not an acceptance gate. The Windows 10 rows in the lab template are optional.
- All other gates are unchanged. This decision does not close M2: the remaining
  Windows 11 desktop, identity, boot, privacy and failure cases still need their
  own evidence or an explicit, recorded scope decision.

This supersedes the Windows 10 and two-desktop requirements in the earlier
entries above (including 2026-11-01, 2026-11-06 and 2026-11-14) and in the
accepted-decision table. Earlier dated records are preserved as history.

## M4 starts before M2 and M3 close (2026-12-23)

The maintainer authorized M4 code while M2 and M3 acceptance is still open. The
remaining M2 desktop checks (Fast Startup, privacy and failure cases) are
postponed, because they involve restarts and administrator commands on the only
available laptop. This supersedes the earlier rule to finish
M2 acceptance first. It closes no M2 or M3 gate, and those milestones stay
incomplete. M4 work uses ordinary code and synthetic tests, delivered in the
[M4 plan](m4-plan.md) chunks.

## SQLite for the local audit log (2026-12-23)

The maintainer chose an embedded SQLite database over an append-only file. It
provides atomic saves, recovery after a crash, a size limit and a file lock that
the project would otherwise have to write and test itself.

- **Dependency.** `rusqlite` 0.44 with the `bundled` feature, which compiles
  SQLite 3.55.0 from source. Every build then uses the same SQLite, whatever is
  installed on the laptop.
- **Cost.** Eleven packages are added to `Cargo.lock`: six go into the library
  and five are only used while building. All are MIT or Apache-2.0, and SQLite
  is public domain. The OSV database listed no known advisories for these
  versions on 2026-12-23.
- **Building.** A C compiler is now required; see
  [development](development.md#prerequisites).
- **Stored fields.** `src/audit.rs` lists every column. Shared types still do not
  derive serialization.
- **Limits.** One file per session, up to 1 MiB. Retention and deletion stay open
  under V1-D07. The rules are in the [M4 plan](m4-plan.md#m42-rules).

## Chat apps and local AI by program name (2026-12-23)

The maintainer agreed to detect running AI chat apps and local AI runtimes now, before
M2 closes. This closes no M2 or M3 gate.

- **By name only.** A program with a [known name](process-snapshots.md#known-program-names)
  is a candidate, like a coding assistant without a pinned file. It asks an organizer to
  look and never suspends anyone.
- **Same treatment.** The policy no longer ignores a local AI runtime. It treats coding
  assistants, chat apps and local runtimes alike (`policy-a-diagnostic-v2`).
- **Not included.** Installed chat apps and runtimes that are not running are not listed.
  AI editors stay open (V1-D05). No real app was tested.

## A restart alerts but does not suspend (2026-12-24)

A saved suspension survives a restart. One that could not be saved, for example
because the disk is full, does not: the log then only shows a verified session
and a restart, exactly as after a crash.

- **Decision.** A restart during a verified session ends the verification. It is
  an alert for the participant and the organizers from M4.3 on, and does not
  suspend the session. A new preflight and an organizer's grant are enough to
  continue.
- **Why.** Suspending after every restart would also flag participants whose
  laptop crashed or restarted.
- **Accepted risk.** After a failed save and a restart, the lost suspension can
  be passed over by an ordinary grant. Organizers should look at the laptop
  before they grant verification again after such an alert. Since 2026-12-29 their
  page keeps saying that the laptop could not save a change, also after its program
  starts again. That needs one message of the failure to have reached them.

## M5 starts, with live events and two computers (2026-12-24)

The maintainer asked for M5 to start now, so that the project can be tested as a
whole. Two choices for the first test:

- **Live events.** A verified session needs live process events, not only regular
  scans. The experimental WMI source cannot tell whether it lost events, so M5 adds an
  ETW source that can. It needs administrator rights (V1-D02).
- **Two computers.** Participant and organizer run on different computers on one
  network. The connection between them must be encrypted and authenticated.

No full test from start to end is possible until both exist. M2, M3 and M4 acceptance
stays open. The chunks are in the [M5 plan](m5-plan.md).

The connection uses rustls with the ring library, and rcgen makes each event's
certificate (the maintainer approved downloading them on 2026-12-24). rustls marks
ring as lacking post-quantum key exchange; the alternative needs more build tools.

## AI tools of every Windows account count (2026-12-26)

M2 looked only at the Windows session in which the program itself runs. An AI tool in a
second account that is signed in at the same time, or one that runs as a Windows service,
raised no proper alert.

- **Decision.** Such a tool raises the same alert as one in the participant's own account.
  An organizer looks at the laptop and decides.
- **How.** Scans and live events cover every session. Windows does not let the program open
  most programs of another account. Of these it takes the name and the start time from
  Windows' own list of programs.
- **Not used.** The debug privilege would open them. It would also allow reading and
  changing every program.
- **Accepted risk.** Microsoft does not document where the start time is in that list and
  can change it. A test compares it with the documented one. If the list cannot be read,
  the tool is still named, but without its start time.

## The monitor keeps no list of programs (2026-12-27)

M3.4 kept up to 512 programs and the numbers of 4,096 events. Only the length of the first
list was ever used, in the diagnostic report.

- **Problem.** Once a list was full, the monitor reported lost monitoring until the end of
  the run, although it missed nothing. An AI tool that keeps restarting could fill it. That
  laptop could then not stay verified.
- **Decision.** Both lists and the code around them are removed. The event source still
  starts before the first scan, and what it noticed meanwhile is read after that scan. Every
  event and every scan names the tools that it finds.
- **Effect.** The runtime report has version 2, without `evidence_records`.

## One source of live events (2026-12-27)

The diagnostic `monitor` command still used the first event source of December: Windows
Management Instrumentation (WMI), read by a hidden PowerShell program. `join` has used
Windows event tracing since M5.4.

- **Problem.** The WMI source could not tell what it missed, so no report of `monitor` was
  ever complete, and `monitor` said nothing about what `join` relies on. Starting
  PowerShell took seconds, in CI sometimes so many that the test failed.
- **Decision.** `monitor` uses the source of `join`. The WMI source with its script, the
  option `--source`, the state "cannot tell what it missed" and the two experiments of M3.1
  are deleted. Commit `c5af71f` still has them.
- **Effect.** A run of `monitor` can be complete, and the program starts no other program
  any more. Both commands use the same trace, so only one of them can watch a computer at a
  time. `monitor` needs administrator rights. Without them Windows refused WMI too.

## No AI help during competitions (2026-12-20)

The maintainer clarified the purpose of the project: participants should enjoy
coding the manual way, so a competition allows no AI help at all. The internet,
GitHub, documentation and ordinary development tools stay permitted.

- **Scope.** The restriction covers every AI assistant, not only coding
  assistants: AI coding CLIs, desktop AI chat apps (for example the Claude or
  ChatGPT desktop apps) and locally running AI models. This widens ADR-002;
  Policy A's structure is unchanged.
- **Installed versus running.** Installed but inactive AI tools remain
  inventory findings with no penalty. A running AI tool at admission requires
  closure before admission; one that starts during a verified session leads to
  evidence, participant notification, suspension and organizer review.
- **v1 is a monitoring and alert system.** When a running AI tool is
  detected during a verified session, the agent flags the participant
  (Suspended is a status organizers see) and alerts both the participant and
  the organizers. An organizer goes to the participant in person, reviews the
  situation and asks them to close the tool. The agent never closes, blocks or
  changes anything on the participant's laptop.
- **Installed tools are information.** AI tools found installed but not
  running at the preliminary check may serve other work. Organizers see them
  as information (installed, not running), never as an alert or a flag.
- **Local AI runtimes.** Ollama, LM Studio, llama.cpp servers, Jan, GPT4All and
  similar runtimes are prohibited while running during a session. There is no
  approved-AI-project exception. Interpreters, model files or a listening port
  alone still establish nothing.
- **Browser AI.** Organizers block AI websites and cloud AI services through DNS
  filtering on the venue network. This control is outside the agent. A phone
  hotspot, encrypted DNS or a VPN can bypass it, so the event rules and
  invigilation must cover those routes. The agent does not inspect browsers.
- **AI code editors.** Using AI editors during a competition breaks the rule.
  Whether to restrict the whole application or only its AI features stays open
  (V1-D05) until a small offline end-to-end test of the project. Until then a
  running AI editor is a review finding, never silently allowed.
- **No command lines.** Command lines are not read in v1; identity uses
  executable metadata, hashes, parent processes and services. This supersedes
  the optional launch-metadata enrichment in the architecture and coverage
  documents.
- **No execution blocking on personal laptops.** v1 does not install OS
  application-control policies (Windows App Control, AppLocker, AppArmor or
  SELinux) on participant devices. Participants administer their own laptops
  and can remove such policies, a faulty policy can break the device, and the
  participant safeguards exclude blocking personal applications. Organizers
  running the event on lab machines they manage may apply such policies through
  their own IT tooling, outside the agent.

Known limit: a program that runs a model inside its own process, such as a
Python script, cannot be reliably detected. Running AI chat apps and local runtimes
are detected [by program name](#chat-apps-and-local-ai-by-program-name-2026-12-23) since
2026-12-23.

## An exact version match counts as proof (2026-12-27)

- **Decision** by the maintainer: the four pinned versions of Codex, Claude Code and
  OpenCode are session evidence. A match ends a verified session: it becomes Suspended,
  and the participant and the organizers are alerted. An organizer still reviews in
  person. The tool closes and blocks nothing.
- **Why.** The other choice was to delete the check, which until now gave the same alert
  as finding the tool by its name.
- **Limits.** Only these four versions match; every update of a tool ends its match, and
  the tool is then found by name, which asks an organizer to look. A match shows that the
  exact published program ran, not that anyone used it for the event.
- **Catalog version** `windows-artifact-pins-2026-12-27-v3`: organizers and laptops with
  different rules cannot verify each other.

## First Windows, then Linux, and what an event keeps (2027-01-01)

- **Decision** by the maintainer: version 0.1 is for Windows 11 and comes after
  [M7](m7-plan.md). Version 0.2 adds Ubuntu 24.04 LTS or newer on Intel or AMD, where the
  participant's program runs with `sudo` ([M8](m8-plan.md)). Mac has no plan yet.
- **Seats.** The program knows the number of a seat, never a name. The laptop does not
  send it.
- **Data.** The organizers delete an event's data 30 days after the event, unless they told
  the participants otherwise. Only the organizers read it.
- **Silence.** A laptop that stops reporting does not lose its verification by itself. The
  organizers' page shows it after 30 seconds, and a person goes and looks.
- **Alerts.** A participant sees an alert in front of the other windows, and as text in the
  program's window as before.
- **Why this order.** M7 changes what organizers and participants do on the day. If it came
  after the runs on real computers, they would have to be repeated.

## One first version, for Windows and Linux (2027-01-02)

- **Decision** by the maintainer: nothing is published before [M7](m7-plan.md),
  [M8](m8-plan.md) and the [runs on real computers](m6-plan.md#m64-what-is-left-to-run) are
  done. The first version, 0.1, is then for both systems.
- This replaces the two versions in the decision of 2027-01-01. Its order of work stays: M7,
  then M8. The runs come last, because a change of the program would mean to run them again.
