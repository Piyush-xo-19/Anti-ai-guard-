# Project status and milestone plan

Updated: 2027-01-02 (Asia/Calcutta)

**M2.4 process candidates and M2.5 integrated reports are implemented. M2.6 validation tooling is implemented; full desktop acceptance and full M2 completion remain INCOMPLETE.**

[README](README.md) | [How the program is built](docs/structure.md) | [Decisions](docs/decisions.md) | [M2 plan](docs/m2-plan.md) | [M2 closure checklist](docs/m2-completion.md) | [M3 plan](docs/m3-plan.md) | [Validation evidence](docs/validation/README.md) | [Results](docs/validation/results.md)

## Implemented and checked

- M0: public repository, MIT license, contribution workflow and architecture entry points.
- M1: architecture, coverage matrix and 33-case acceptance plan prepared; lab/privilege/variant/strong-identity reviews remain open where relevant.
- M2.1: pinned Rust CLI foundation and reproducible checks.
- M2.2: separate installation/process observations, evidence classes, coverage and diagnostic Policy A.
- M2.3: explicit consent and bounded bin/npm-prefix/PATH inventory, no-reparse/sharing guards, minimized output, candidate-only identity.
- M2.4: known native process-name candidates (since M6.5 in every Windows session), limited metadata queries, PID/image races and weak same-location installation linkage. Missing boot identity stays a gap.
- M2.5: explicitly scoped combined scans, one bounded minimized text/JSON projection, cooperative cancellation and synthetic public examples. Eligibility is always NotIssued.
- M2.6 tooling: fixture checks on two hosted Windows Servers, and a template containing both desktop OS configurations and all 33 NOT RUN scenarios. Their first run passed 64 tests on each; see [permanent sanitized evidence](docs/validation/fixtures-2026-10-30.json).

Four reviewed native artifact pins and a guarded device-local boot adapter exist. Other variants remain candidates. A finite diagnostic monitor connects live events, runtime health, rescans, recovery and reports. The organizers' store and screen (M5.1, M5.3), the encrypted connection (M5.2), an event tracing source that counts lost events (M5.4), which the monitor uses too, and the participant's command (M5.5) exist; no run with two computers has happened. There is no installer: the [package](docs/m6-plan.md#m62-package-and-guides) is a zip, and a `.tar.gz` for Linux. Installed inventory never proves execution, and eligibility stays NotIssued.

## Milestones

| Milestone | State | Remaining exit condition |
| --- | --- | --- |
| M0: public foundation | Complete | Maintain documentation |
| M1: coverage/design | Documents prepared; relevant reviews open | Review exact lab/privilege/variant and strong-identity requirements |
| M2: read-only preflight | Bounded preflight and four native pins available; NOT complete | Trusted identity/boot requirements and required Windows 11 real-tool/privacy/failure lab outcomes |
| M3: runtime observation | Runtime contracts, finite lifecycle, recovery and reports implemented, with the event source of M5.4. | Successful source receipt/scope/loss/cleanup evidence and Windows 11 runtime matrix |
| M4: sessions/audit | Started 2026-12-23: [M4.1 session state machine, M4.2 audit log, M4.3 alert rules, M4.4 sync contract and M4.5 connection to the monitor](docs/m4-plan.md) implemented with synthetic tests, and used by the participant's command of M5. [M4.6](docs/m4-plan.md#m46-rules) finds running chat apps and local AI by program name | A run against real processes and apps, and [open decisions](docs/m4-plan.md#still-open): log retention (V1-D07). Since 2026-12-27 an exact match of a pinned version may suspend |
| M5: organizer workflow | Started 2026-12-24: [M5.1 store and rules, M5.2 connection and enrollment, M5.3 screen, M5.4 live events and M5.5 participant command](docs/m5-plan.md), implemented with tests | A two-computer run |
| M6: controlled validation | Started 2026-12-25: [M6.1 privacy checks, M6.2 package and guides, M6.3 measurements, M6.5 every Windows account, M6.6 libraries and M6.7 audit fixes](docs/m6-plan.md) implemented | The runs on real computers |
| M7: easier event day | [Started](docs/m7-plan.md) 2027-01-01: M7.1 seats, M7.2 alerts that nobody misses, M7.3 a page for a full room, M7.4 a start with a double-click, M7.5 a page about the whole event, implemented with tests, and the release step of M7.6 | Three withdrawn libraries of M7.6 ([issue 113](https://github.com/Piyush-xo-19/Anti-ai-guard-/issues/113)) |
| M8: Linux laptops | [Started](docs/m8-plan.md) 2027-01-02: M8.1, the scan for running programs, M8.2, live events, M8.3, the participant's program, M8.4, installed tools and exact versions, and M8.5, the package with its guide and measurements, implemented with tests on GitHub's Ubuntu | A run on a real Ubuntu laptop (M8.6). After that and the runs of M6 on Windows, version 0.1 can be published for both systems |

There has been no run on a real Ubuntu laptop yet, so Linux does not count as supported. Windows 11 is the required desktop target and Windows 10 is best-effort (2026-12-19); hosted Windows Server jobs do not establish desktop support.

## Available evidence

The [12 December audit](docs/test-cases/runs/2026-12-12-project-audit.md)
records the inventory, process identity, cancellation, monitor and validation
regressions. [PR #52](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/52)
merged the owned-process and resume evidence. Its controlled Node/npm result
does not establish coverage of the whole Windows session.

| Chunk | Commit / check | Actual result |
| --- | --- | --- |
| M2.1 | [72d62a4](https://github.com/Piyush-xo-19/Anti-ai-guard-/commit/72d62a4416f0b860c5c016c7d7dc8cb958a19fdc), [CI](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/40752729560) | Seven CLI tests and hosted checks passed |
| M2.2 | [c3b9c1a](https://github.com/Piyush-xo-19/Anti-ai-guard-/commit/c3b9c1ad5aa1c73ec33322dd1596072a00c1be40), [CI](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/40757983515) | 26 tests and example passed |
| M2.3 | [faa7ba2](https://github.com/Piyush-xo-19/Anti-ai-guard-/commit/faa7ba252b47c5a36771efbed6fbe8da28dcc668), [CI](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/40926226920) | 46 hosted tests passed; seven filesystem cases blocked locally |
| M2.4 | [9888b70](https://github.com/Piyush-xo-19/Anti-ai-guard-/commit/9888b70f4122794b0ee94c86b3ef2746d943494e), [CI](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/40929011706) | 55 hosted tests passed, one controlled-child helper ignored |
| M2.5 | [87772a3](https://github.com/Piyush-xo-19/Anti-ai-guard-/commit/87772a3a176e77e08400175d10bb0a8a33b95de9), [CI](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/40931370505) | 64 hosted tests passed, one helper ignored |
| M2.6 fixture automation | [5b07c93](https://github.com/Piyush-xo-19/Anti-ai-guard-/commit/5b07c934f24d9f81855fa7acdba5b4868972bf07), fixes through [f4270a2](https://github.com/Piyush-xo-19/Anti-ai-guard-/commit/f4270a2f28a64c278622f6c1638dc2cfa0ffa43a), [matrix CI](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/40933806067) | Both server jobs PASS: 64 tests each plus harness checks; full M2 desktop gate INCOMPLETE |
| Local available checks | Windows 11 build 26200, X64 compiled target, StandardUser, Rust 1.99.1 GNU | Format/lint/build and 57 selected tests passed; one helper ignored |
| Historical local restrictions (2026-10-30) | [Validation review](docs/validation/README.md) | Restricted filesystem checks and direct harness invocation blocked then; see the 2026-11-01 fixture rerun below |

The ignored local tracker is optional maintainer context. All contributor-facing decisions, plans, commands and remaining gates are public. The desktop scenarios are not complete across variants; partial real-artifact subcases are recorded separately from synthetic fixtures. The recall, false-positive and launch-latency targets are met only with stand-ins on Windows Server ([M6.3](docs/m6-plan.md#m63-measurements)), not with real tools or on Windows 11.

## Next work

Next are the [runs on real computers](docs/m6-plan.md#m64-what-is-left-to-run) (M6.4), which
include the open desktop cases of M2 and M3. The rest of this section is the state of those
two milestones.

The [complete handoff](docs/handoff/PROJECT-HANDOFF.md) covers every milestone,
the v1 scope, future-version proposals and the existing architecture diagrams.
The [diagnostic monitor command](docs/runtime-monitor.md) is implemented while
desktop source validation remains open.

The [M3.2 fixture suite](docs/test-cases/m3-2.md) covers readiness, baseline,
explicit loss and stop. The M3.4 reconciler was
[removed](docs/decisions.md#the-monitor-keeps-no-list-of-programs-2026-12-27).
The elevated Windows 11 delivery trial is deferred until a suitable lab is
available. Delivery evidence on Windows 11 is required before the adapter of M3.3,
now the [event source of M5.4](docs/m5-plan.md#m54-rules), can be considered supported.

The first standard-user trial recorded access denials for WMI process start and
stop subscriptions and ETW session creation, so the event source needs administrator
rights. M2 Windows 11 desktop cases stay
open. [M3.1 results](docs/test-cases/runs/2026-11-15-m3-1-access.md)
[M2 checklist](docs/m2-completion.md)

## Chat apps and local AI - 2026-12-23

The process scan now also finds nine common AI chat apps and local AI runtimes by
[program name](docs/process-snapshots.md#known-program-names). A match asks an organizer to
look and never suspends anyone. It was tested with harmless copies under such names, not
with the real apps. Installed apps that are not running are not listed.

The same change fixed the experimental monitor, which never received a stop event. CI now
checks real start and stop events on Windows Server. A standard Windows 11 account is still
denied. [Run record](docs/test-cases/runs/2026-12-23-m4-6-chat-and-local-ai.md)

## Benign Node/npm full-session pass - 2026-12-23

The NEG-02 Node/npm subcase, blocked since 14 November, passed twice on Windows 11
build 26300 with complete session coverage and no assistant finding on the owned
processes. The fix stops a protected app image from making the scan Partial.
Other NEG-02 tools (`npm install`, pip, Python training, Git, a compiler) are not
run yet, and M2 stays open. [Run record](docs/test-cases/runs/2026-12-23-neg-02-node-npm.md)

## No-AI competition rule - 2026-12-20

The maintainer widened the competition rule from AI coding assistants to all AI
help: AI coding CLIs, desktop AI chat apps and locally running AI models are
prohibited while running during a session, with no approved-project exception.
Installed but inactive tools stay inventory-only. Venue DNS filtering covers
browser AI outside the agent; AI editors stay open until an offline end-to-end
test; command lines are not read; v1 installs no execution-blocking policies on
personal laptops. This was a documentation and policy decision; detection of AI
chat apps and local runtimes by program name followed on 2026-12-23.
[Decision](docs/decisions.md#no-ai-help-during-competitions-2026-12-20)

## Windows 10 best-effort - 2026-12-19

The maintainer made Windows 11 the only required desktop platform for M2 and M3
acceptance. Windows 10 reached end of support in October 2025 and its consumer
security updates ended in October 2026. Windows 10 is now best-effort: the CLI
is not blocked there, optional results may be recorded under their own exact
configuration, and Windows 10 is never labeled supported. This removes the
deferred Windows 10 VM as an M2 blocker. It does not close M2; the remaining
Windows 11 identity, boot, benign, privacy and failure cases are unchanged.
Earlier dated entries below keep their original wording as history.
[Platform decision](docs/decisions.md#windows-10-best-effort-windows-11-the-required-desktop-2026-12-19)

## Issue maintenance - 2026-10-30

Regression fixes for #1/#3/#4/#5/#6 validate metadata and active coverage claims, distinguish unsupported collectors, normalize boot-ID boundaries and emit each concern once per target/reason. All 24 contract tests passed locally; hosted verification and remaining issue work follow in focused commits. These changes do not complete the outstanding M2 desktop/strong-identity gates.

### CI and report contract follow-up

- Added shared-code Linux CI and strict rustdoc on every CI OS (#7); no Linux collector support claimed.
- Formalized schema v1 compatibility and retained the existing minimized serde_json boundary (#9).
- Added a shared synthetic example/golden test; arbitrary free-text minimization stays covered.
- Windows local checks: 65 selected tests plus two doctests pass; strict Clippy and rustdoc pass.
- [Maintenance CI for 8bae7e6](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/40938599135) passed: 74 tests/doctests on each Windows Server runner (one controlled-child helper ignored), 65 on Ubuntu. Format, strict Clippy/rustdoc, build and synthetic examples passed. These results cover issues #1-#9; see [PR #19](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/19).
- M2 desktop/strong-identity exit gates remain incomplete.

## Issue follow-up #10-#18

Scope/help errors, root normalization/location matching, broken-pipe status,
cancellation documentation and exact-budget handling are corrected. The report
uses typed serde DTOs with explicit wire names. The refactor preserved v1 goldens;
[subsequent schema v2](docs/report-schema-v2.md) changes FILETIME to a decimal
string and adds `operational_gaps` without weakening incomplete coverage or
eligibility rules. Local: 73 selected tests and two doctests pass, with strict
Clippy/rustdoc/formatting. [Hosted v2 CI](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/40940449420) passed on source 4a68d19: 82 tests/doctests on each Windows Server runner (one controlled-child helper ignored), 72 on Ubuntu. All format/lint/build/rustdoc/example and Windows harness checks passed. See [PR #20](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/20). M2 desktop gates remain open.

## M2 closure review - 2026-11-01

The maintainer requested M2 completion before M3 implementation and confirmed only the current Windows 11 desktop is available. [M2 completion work](docs/m2-completion.md) records six ordered closure steps; [M3 planning](docs/m3-plan.md) describes eight queued chunks, not implemented features.

The complete existing fixture suite now passes locally with normal directory access: 80 tests plus two doctests (82 total), zero failures and one intentionally ignored controlled-child helper. The seven filesystem cases still fail in the restricted sandbox but pass outside that restriction; no directory guard, ACL or script policy was changed. Format, strict Clippy and strict rustdoc pass. Host: Windows 11 25H2 build 26200.9711; native test output reported StandardUser. These are controlled synthetic fixtures, not pinned real-tool desktop acceptance. Strong identity, trusted boot correlation and the required real-tool/Windows 10 lab gates remain open. M2 is INCOMPLETE and M3 code has not started.

## M2 robustness follow-up - 2026-11-01

[PR #25](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/25) fixes empty PATH
segments without adding current-directory scope, preserves original invalid-entry
indices, and makes reported boot availability agree with normalized model identity.
Review follow-ups allow an empty PATH when explicit valid roots remain and reject
unexpanded Windows percent-variable expressions in PATH entries, as documented.
The schema-heading correction is merged in PR #24 (#23). No trusted boot source
or strong identity matcher is introduced by these consistency fixes.

Local full suite: 84 tests plus two doctests (86 total), zero failures, one
intentionally ignored controlled-child helper; format and strict Clippy pass.
Hosted checks and CodeRabbit for the updated PR must complete before merge.
M2 closure still requires the remaining identity/boot and two-desktop lab work.

## M2 boot adapter - 2026-11-01

A [fixed self-header boot adapter](docs/boot-identity.md) now supplies device-local OS boot metadata when its strict capability checks succeed. It requests no variable payload or foreign process data and retains MissingBootIdentity on failure. Windows 11 same-boot controlled checks pass; actual restart/restore and Windows 10 trials remain pending. Trusted artifact/image identity is the next separate chunk. M2 is still incomplete and M3 has not started.

## M2 pinned artifact pilot - 2026-11-01

A compiled [single-artifact catalog](catalog/artifacts.json) and
[guarded native matcher](docs/artifact-identity.md) now support Codex CLI0.166.0
Windows x64 under strict capability/digest/file-binding/lifetime checks. Unpinned
variants remain candidates. The boot adapter merged in PR#26 after all seven
checks including CodeRabbit passed. One controlled suspended-image Windows11
real-artifact trial passed; broader real-tool, reboot/restore and Windows10 trials
remain pending. M2 and M3 status are unchanged: M2 incomplete, M3 not started.

## Four native pins and controlled Windows 11 evidence - 2026-11-02

The [frozen native scope](docs/validation/native-artifacts.md) now covers Codex,
Claude and both OpenCode generations. [Eight native subcases](docs/validation/native-matrix-2026-11-02.json)
passed (four inactive inventory, four owned suspended images). The default suite passed 98
tests/doctests; two helper/lab tests are intentionally ignored. No full
row/interactive/performance claim follows. Windows 10 VM work is deferred by the
maintainer; remaining M2 work continues and M3 is not started. Main protection
is active, independently verified through the GitHub ruleset API.

Four pinned npm metadata subcases and four directly observed package-native
dependency images also pass; see [package evidence](docs/validation/npm-inventory-2026-11-02.json).
Lifecycle scripts were disabled, so ordinary package-launcher/runner behavior
remains unvalidated. These results do not close full INST-02/RUN-02 rows.

## M2 scope and failure regressions - 2026-11-02

Windows reserved device names and illegal path components are rejected before
I/O. Invalid scope IDs cannot link to the first root. Totally unavailable
inventory reports Failed; mixed coverage reports Partial. At this stage, the
full local suite passed 101 tests/doctests, with two intentionally ignored tests.
Formatting, strict Clippy and strict rustdoc checks passed. The inventory guide
documents consent, privacy, exit codes and unchanged literal-percent handling.

The standalone Codex download names now have exact inventory selectors, matching
the existing process selectors (#34). A filesystem regression verifies candidate
installation evidence with zero content bytes read. An ARM64 filename does not
establish ARM64 scanner support. This follow-up passed 102 tests/doctests, with
zero failures and two intentionally ignored tests; formatting and strict Clippy
and rustdoc checks passed.

CodeRabbit identified cancellation arriving during the final failed root open.
The collector now reports Cancelled while retaining Unavailable and AccessDenied
details. A deterministic regression covers that race. The full local suite now
passes 103 tests/doctests, with zero failures and two intentionally ignored tests.
Formatting, strict Clippy and strict rustdoc checks passed. Review completion
remains mandatory before merge.

## Launcher and boot-transition validation tooling - 2026-11-03

An opt-in [npm launcher lab](docs/validation/launcher-lab.md) verifies frozen
entrypoints, isolated profiles, an owned process tree and the actual scanner
report. All four launcher trials passed during development; committed-source
evidence follows separately. This is a controlled headless version-query
snapshot, not interactive coding or daemon-mode acceptance.

A [private boot checkpoint](docs/validation/boot-transition-lab.md) can compare
the existing self-header provider before and after a deliberate power transition.
It never changes the machine power state. Actual restart/restore and Windows 10
results are still pending. M2 remains incomplete and M3 has not started.

[Committed-source launcher and checkpoint evidence](docs/validation/launcher-boot-2026-11-03.json)
now records four passing npm entrypoint trials, a same-boot comparison and three
expected checkpoint rejection cases. The default suite passes 106 tests/doctests,
with zero failures and five intentionally ignored labs/helpers. Actual machine
power transitions remain pending; no private baseline was published.

The [real denied-directory control](docs/validation/negative-controls-2026-11-03.json)
passes. The earlier Node/npm negative verdict was withdrawn; the
[completion-checked rerun](docs/validation/node-complete-2026-11-03.json) passes
with Finished execution, Inspected coverage and zero gaps. A
temporary denied empty directory reports explicit AccessDenied/incomplete
coverage. Its original ACL was restored, recovery was verified and the empty
fixture was removed. Existing user directory permissions were not changed.

Final lab QA searches decoded nested JSON values for private paths and boot
tokens, so JSON backslash escaping cannot hide a value from the check. The four
real launcher trials pass with these assertions. The local default suite now
passes 107 tests/doctests, with zero failures and five intentionally ignored
labs/helpers; formatting, strict Clippy and strict rustdoc checks pass. Earlier
evidence records retain their original source revisions and test counts.

## M2 CLI consistency - 2026-11-06

All three collection subcommands accept `-h` as well as `--help` without consent
or collection. Explicit roots reach lexical deduplication before the 32 distinct
root/selector limit is enforced; the independent 131-token CLI bound remains.
The combined PATH error now explains that explicit roots share that same limit.
These corrections address #29, #31 and #37. Pure scope boundary tests and CLI
integration checks pass; the full local suite passes 110 tests/doctests, with
zero failures and five intentionally ignored helpers/labs. Formatting, strict
Clippy and rustdoc pass. M2 desktop gates remain open; M3 implementation is queued.

## M2 boot capability coverage - 2026-11-06

After a successful process capture, missing or blank boot correlation is reported
once for the collector, including empty and benign-only snapshots (#35). It no
longer depends on encountering a candidate. Capture errors retain their actual
failure without an inferred boot verdict. This preserves partial coverage and
does not create assistant findings or operational-failure evidence. Nine pure
boot/contents combinations and the capture-failure regression pass. The full
local suite passes 111 tests/doctests, zero failures, five intentionally ignored
helpers/labs; formatting, strict Clippy and rustdoc pass. Physical transition and
remaining desktop acceptance remain separate gates.

## Public delivery queue and acceptance refresh - 2026-11-06

[PR #48](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/48) and
[PR #49](https://github.com/Piyush-xo-19/Anti-ai-guard-/pull/49) merged after all
seven final-head checks passed, including CodeRabbit; neither had unresolved
review findings. They close #29/#31/#37 and #35 respectively.

The [public delivery queue](docs/delivery-plan.md) maps M2's remaining case groups,
external dependencies and eight subsequent M3 deliverables. The
[source-research note](docs/m3-source-review.md) records documented WMI/ETW
constraints and a bounded experiment protocol; it selects no source and runs no
collector. The inventory guide now explains probe-scoped manifest handles (#42),
and schema v2 documents its existing `MissingSuggestion` fallback (#44).

The [clean-source launcher rerun](docs/validation/launcher-regression-2026-11-06.json)
passes all four real entrypoint positives and the completion-checked Node/npm
negative after the coverage fix. The full fixture suite passes 111 tests/doctests,
with five intentional ignored labs/helpers. Physical boot transitions and
remaining Windows 11 desktop cases still require evidence; Windows 10 is deferred.
M2 remains incomplete and M3 implementation has not started. No boot checkpoint
was overwritten and no power transition was initiated.

## Windows 11 restart and test-case tracking - 2026-11-14

- [x] Compare the November 3 checkpoint after the maintainer confirmed Windows
  restarts. The boot identity changed on Windows 11 25H2 build 26200.9974, and
  the private checkpoint remained unchanged.
- [x] Run the default locked suite on the updated build: 111 tests/doctests
  passed, 0 failed, 5 intentionally ignored.
- [x] Add a [public test-case folder](docs/test-cases/README.md) with the M2
  index, a maintenance workflow, and the [dated run record](docs/test-cases/runs/2026-11-14-windows-11.md).
- [x] Rerun the four pinned native/npm tool subcases and owned scope/denial controls.
- [x] Obtain a complete scan for the benign Node/npm control; both attempts
  returned partial coverage on this build. Passed on 2026-12-23 after the
  protected-image fix.
- [ ] Record remaining boot and Windows 11 desktop acceptance cases.
- [ ] Run the deferred Windows 10 desktop matrix.

Windows 10 desktop evidence remains required for full M2 acceptance.
The maintainer authorized bounded M3.1 work while M2 desktop cases remain open.

## Windows 11 permission diagnosis and controlled checks - 2026-11-14

- [x] Isolate the permission gap to a guarded ancestor open in the protected
  Windows package directory. Keep `AccessDenied` visible in the production
  session scan.
- [x] Complete a separate owned-job Node/npm control, with both interpreters
  alive and no assistant finding. The full-session verdict remains blocked.
- [x] Check that real CLI output omits a synthetic argument secret and fixture
  paths, and that cooperative cancellation stops before the next candidate.
- [x] Confirm sleep and resume preserve boot identity on the updated Windows
  11 build. See the [resume evidence](docs/test-cases/runs/2026-11-14-windows-11-resume.md).
- [ ] Record Fast Startup and restore observations and review the remaining
  desktop acceptance gaps before closing M2.

See the [test record](docs/test-cases/runs/windows-11-owned-control.md) for
setup and limits. The local suite passed 112 tests/doctests; five opt-in
helpers/labs were intentionally ignored.

## M3 runtime review follow-up - 2026-12-09

PR #56 now preserves accepted health across startup/deadline transitions,
retains sticky transport overflow through shutdown, and keeps helper failure
kinds distinct. Six new regression tests cover these cases and the late-event
boundary. Focused local checks passed 76 tests, with four opt-in ignores;
formatting, strict Clippy, build and strict rustdoc passed. The full local suite
still encounters the existing inventory ancestor-access restriction.

The current-token host rerun returned subscription AccessDenied, zero events
and successful owned-helper cleanup. Successful desktop delivery, scope/loss
and active cleanup evidence, Windows 10/11 matrix cases and final PR review
remain open. M3 is not complete. See the [dated review-fix run](docs/test-cases/runs/2026-12-09-m3-review-fixes.md).
