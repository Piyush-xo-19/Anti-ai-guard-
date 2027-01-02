//! Bounded native selectors for the programs of every account, with a reviewed artifact
//! identity pilot for Windows. Never reads command lines, environment, memory, modules or
//! terminal contents; never controls processes.
#[cfg(any(target_os = "linux", all(windows, test)))]
#[cfg_attr(windows, allow(dead_code))]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::{sees_all, started, tool};
#[cfg(not(target_os = "linux"))]
mod windows;
#[cfg(windows)]
pub(crate) use windows::listed_name;

use crate::{inventory, model::*};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The time that one scan may spend on fingerprints. It is apart from `Limits::max_elapsed`,
/// which is for the list: a program whose fingerprint is not done stays a candidate.
const FINGERPRINT_TIME: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_entries: usize,
    pub max_candidates: usize,
    pub max_elapsed: Duration,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_entries: 4096,
            max_candidates: 512,
            max_elapsed: Duration::from_secs(2),
        }
    }
}
#[derive(Clone, Debug)]
pub struct ProcessRequest {
    scope: ScopeId,
    limits: Limits,
}
impl ProcessRequest {
    pub fn new(
        consent: bool,
        scope: ScopeId,
        limits: Limits,
    ) -> Result<Self, inventory::RequestError> {
        if !consent {
            return Err(inventory::RequestError::ConsentRequired);
        }
        if scope.0 == 0 {
            return Err(inventory::RequestError::InvalidScope);
        }
        if limits.max_entries > 16384
            || limits.max_candidates > 512
            || limits.max_elapsed > Duration::from_secs(10)
        {
            return Err(inventory::RequestError::InvalidLimits);
        }
        Ok(Self { scope, limits })
    }
}

pub struct InventoryLink<'a> {
    pub request: &'a inventory::InventoryRequest,
    pub result: &'a inventory::InventoryResult,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessFinding {
    pub observation: Observation,
    /// Only a weak same-declared-location association in this report. No artifact
    /// identity or package-to-process proof; installation cannot upgrade identity.
    pub installation_indicator: Option<usize>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessResult {
    pub scope: DeclaredScope,
    pub coverage: CollectorCoverage,
    pub findings: Vec<ProcessFinding>,
    pub execution: ScanExecution,
    /// Whether the whole list was read and no known name in it was skipped, except for
    /// programs that had ended. What is not known about a finding does not matter here.
    pub complete: bool,
    pub enumerated: usize,
    pub queried: usize,
}

struct Row {
    pid: u32,
    /// Windows gives a program one name, Linux up to two.
    names: Vec<OsString>,
    /// Why another name of it could not be read.
    gap: Option<GapReason>,
}
struct Context {
    checkpoint: u64,
    boot_id: Option<String>,
}
// Artifact enrichment is currently implemented only by the Windows adapter.
#[cfg_attr(not(windows), allow(dead_code))]
struct EnrichmentBudget<'a> {
    cancelled: &'a AtomicBool,
    deadline: Instant,
    selected_tool_id: &'static str,
    expected_basename: &'a OsStr,
    checkpoint: u64,
    remaining_artifact_bytes: &'a mut u64,
}
impl EnrichmentBudget<'_> {
    // A reused PID can point to a different executable by the time it is
    // opened. Check before image file I/O and again when consuming metadata.
    fn check_snapshot(&self, start: Option<u64>, image: Option<&Path>) -> Result<(), GapReason> {
        let same = match image {
            // The program itself has the name. It counts, even if it is newer than the
            // snapshot.
            Some(path) => path
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case(self.expected_basename)),
            None => start.is_none_or(|time| time <= self.checkpoint),
        };
        same.then_some(()).ok_or(GapReason::ProcessIdentityChanged)
    }
}
struct Metadata {
    start: Option<u64>,
    image: Option<PathBuf>,
    state: ProcessState,
    gaps: Vec<GapReason>,
    identity: Option<IdentityAssessment>,
}
trait Provider {
    fn capture(&mut self) -> Result<Context, GapReason>;
    fn next(&mut self) -> Result<Option<Row>, GapReason>;
    fn metadata(
        &mut self,
        pid: u32,
        budget: &mut EnrichmentBudget<'_>,
    ) -> Result<Metadata, GapReason>;
}

/// The rule behind a finding by program name. Change it together with `KNOWN_TOOLS`, or
/// with where these names are looked for. Version 4 knows the names on Linux.
pub(crate) const NAME_RULE_ID: &str = "process-basename-indicators-v4";
/// Tool, category and program names, compared without regard to case. Those with `.exe` are
/// for Windows, the others for Linux. A name proves nothing, so it only asks an organizer to
/// look. The sources, and the names that were left out on purpose, are in
/// docs/process-snapshots.md.
pub(crate) const KNOWN_TOOLS: [(&str, ToolCategory, &[&str]); 12] = [
    (
        "codex-cli",
        ToolCategory::CodingAssistant,
        &[
            "codex.exe",
            "codex-x86_64-pc-windows-msvc.exe",
            "codex-aarch64-pc-windows-msvc.exe",
            "codex",
            "codex-x86_64-unknown-linux-musl",
            "codex-aarch64-unknown-linux-musl",
        ],
    ),
    (
        "claude-code",
        ToolCategory::CodingAssistant,
        &["claude.exe", "claude", "claude-desktop"],
    ),
    (
        "opencode-unknown-generation",
        ToolCategory::CodingAssistant,
        &[
            "opencode.exe",
            "opencode",
            ".opencode",
            "opencode2-node",
            ".opencode-node",
        ],
    ),
    (
        "chatgpt",
        ToolCategory::ChatAssistant,
        &["ChatGPT.exe", "ChatGPT"],
    ),
    (
        "copilot",
        ToolCategory::ChatAssistant,
        &["Copilot.exe", "mscopilot.exe", "copilot"],
    ),
    ("gemini", ToolCategory::ChatAssistant, &["Gemini.exe"]),
    (
        "perplexity",
        ToolCategory::ChatAssistant,
        &["Perplexity.exe"],
    ),
    (
        "ollama",
        ToolCategory::LocalInferenceRuntime,
        &["ollama.exe", "ollama app.exe", "ollama"],
    ),
    (
        "lm-studio",
        ToolCategory::LocalInferenceRuntime,
        &["LM Studio.exe", "llmster.exe", "lm-studio", "llmster"],
    ),
    (
        "llama-cpp",
        ToolCategory::LocalInferenceRuntime,
        &[
            "llama-server.exe",
            "llama-cli.exe",
            "llama.exe",
            "llama-server",
            "llama-cli",
            "llama",
        ],
    ),
    (
        "jan",
        ToolCategory::LocalInferenceRuntime,
        &[
            "Jan-Desktop.exe",
            "jan.exe",
            "jan-cli.exe",
            "Jan-Desktop",
            "jan",
            "jan-cli",
        ],
    ),
    (
        "koboldcpp",
        ToolCategory::LocalInferenceRuntime,
        &[
            "koboldcpp.exe",
            "koboldcpp-nocuda.exe",
            "koboldcpp-oldpc.exe",
            "koboldcpp-arm64.exe",
            "koboldcpp.sh",
            "koboldcpp-linux-x64",
            "koboldcpp-linux-x64-nocuda",
            "koboldcpp-linux-x64-oldpc",
            "koboldcpp-linux-x64-rocm",
        ],
    ),
];
pub(crate) fn known_tool(name: &OsStr) -> Option<(&'static str, ToolCategory)> {
    // Linux cuts the name that a program was started with to 15 letters.
    let fits = |known: &&str| {
        let short = known.get(..15).unwrap_or(known);
        name.eq_ignore_ascii_case(known) || name.eq_ignore_ascii_case(short)
    };
    KNOWN_TOOLS
        .iter()
        .find(|(.., names)| names.iter().any(fits))
        .map(|(id, category, _)| (*id, *category))
}
/// Answers from `seen`, or asks `read` and remembers what it recognized. Everything else,
/// such as a file that could not be read, is asked again at the next scan.
#[cfg_attr(not(windows), allow(dead_code))]
fn remembered<T: Clone>(
    seen: &Mutex<BTreeMap<(u32, u64), T>>,
    process: (u32, u64),
    read: impl FnOnce() -> Result<Option<T>, GapReason>,
) -> Result<Option<T>, GapReason> {
    let known = seen
        .lock()
        .ok()
        .and_then(|seen| seen.get(&process).cloned());
    if known.is_some() {
        return Ok(known);
    }
    let answer = read()?;
    if let (Some(answer), Ok(mut seen)) = (&answer, seen.lock()) {
        // Far more than one event day starts of the pinned versions. Without the entries,
        // the next scan only reads the files once more.
        if seen.len() >= 4096 {
            seen.clear();
        }
        seen.insert(process, answer.clone());
    }
    Ok(answer)
}
fn add_gap(result: &mut ProcessResult, reason: GapReason) {
    if !result.coverage.gaps.contains(&reason) {
        result.coverage.gaps.push(reason);
    }
    result.coverage.state = CoverageState::Partial;
}

fn collect_with(
    request: &ProcessRequest,
    cancelled: &AtomicBool,
    inventory: Option<InventoryLink<'_>>,
    provider: &mut impl Provider,
) -> ProcessResult {
    collect_selected(request, cancelled, inventory, provider, |_| true)
}

fn collect_selected(
    request: &ProcessRequest,
    cancelled: &AtomicBool,
    inventory: Option<InventoryLink<'_>>,
    provider: &mut impl Provider,
    selected: impl Fn(u32) -> bool,
) -> ProcessResult {
    let mut result = ProcessResult {
        scope: DeclaredScope {
            id: request.scope,
            kind: ScopeKind::AllSessionProcesses,
            label: "every account; known native name indicators".into(),
        },
        coverage: CollectorCoverage {
            target: CoverageTarget {
                collector: Collector::ProcessSnapshot,
                scope: request.scope,
            },
            state: CoverageState::Inspected,
            gaps: vec![],
        },
        findings: vec![],
        execution: ScanExecution::Finished,
        complete: false,
        enumerated: 0,
        queried: 0,
    };
    let began = Instant::now();
    // A known name that led to no finding, although the program may still run.
    let mut missed = false;
    let mut remaining_artifact_bytes = 1024_u64 * 1024 * 1024;
    // What was spent on single programs, which is not part of the time for the list.
    let mut enriching = Duration::ZERO;
    let listing = |enriching| began.elapsed().saturating_sub(enriching);
    let stop = |entries: usize, candidates: usize, enriching: Duration| {
        if cancelled.load(Ordering::Relaxed) {
            Some(GapReason::Cancelled)
        } else if entries >= request.limits.max_entries
            || candidates >= request.limits.max_candidates
            || listing(enriching) >= request.limits.max_elapsed
        {
            Some(GapReason::BudgetExceeded)
        } else {
            None
        }
    };
    if let Some(reason) = stop(0, 0, enriching) {
        add_gap(&mut result, reason);
    } else {
        let captured = provider.capture();
        if let Ok(context) = &captured {
            // Boot correlation is a collector capability, independent of which
            // candidates are present. Keep missing/blank identity explicit even
            // for an empty snapshot; never fabricate an uptime/clock fallback.
            if context
                .boot_id
                .as_ref()
                .is_none_or(|id| id.trim().is_empty())
            {
                add_gap(&mut result, GapReason::MissingBootIdentity);
            }
        }
        match captured {
            Err(reason) => {
                result.coverage.state = CoverageState::Unavailable;
                result.coverage.gaps.push(reason);
            }
            Ok(context) => loop {
                if let Some(reason) = stop(0, 0, enriching) {
                    add_gap(&mut result, reason);
                    break;
                }
                let row = match provider.next() {
                    Ok(Some(row)) => row,
                    Ok(None) => {
                        result.complete = !missed;
                        break;
                    }
                    Err(reason) => {
                        add_gap(&mut result, reason);
                        break;
                    }
                };
                // One bounded lookahead distinguishes exhaustion at the limit
                // from truncation. Never query/enrich the extra row.
                let seen = result.findings.len();
                if let Some(reason) = stop(result.enumerated, seen, enriching) {
                    add_gap(&mut result, reason);
                    break;
                }
                result.enumerated += 1;
                if !selected(row.pid) {
                    continue;
                }
                let known = |name| known_tool(name).map(|tool| (name, tool));
                let Some((name, (id, category))) = row.names.iter().find_map(|name| known(name))
                else {
                    if let Some(reason) = row.gap {
                        add_gap(&mut result, reason);
                        missed = true;
                    }
                    continue;
                };
                if row.pid == 0 {
                    add_gap(&mut result, GapReason::InvalidMetadata);
                    missed = true;
                    continue;
                }
                result.queried += 1;
                let asked = Instant::now();
                let mut budget = EnrichmentBudget {
                    cancelled,
                    deadline: asked + FINGERPRINT_TIME.saturating_sub(enriching),
                    selected_tool_id: id,
                    expected_basename: name,
                    checkpoint: context.checkpoint,
                    remaining_artifact_bytes: &mut remaining_artifact_bytes,
                };
                let answer = provider.metadata(row.pid, &mut budget);
                enriching += asked.elapsed();
                let metadata = match answer {
                    Ok(metadata) => metadata,
                    Err(
                        reason @ (GapReason::ProcessExited | GapReason::ProcessIdentityChanged),
                    ) => {
                        add_gap(&mut result, reason);
                        missed |= reason != GapReason::ProcessExited;
                        continue;
                    }
                    Err(reason) => {
                        add_gap(&mut result, reason);
                        Metadata {
                            start: None,
                            image: None,
                            state: ProcessState::AliveAtSnapshot,
                            gaps: vec![],
                            identity: None,
                        }
                    }
                };
                if let Err(reason) =
                    budget.check_snapshot(metadata.start, metadata.image.as_deref())
                {
                    add_gap(&mut result, reason);
                    missed = true;
                    continue;
                }
                for reason in &metadata.gaps {
                    add_gap(&mut result, *reason);
                }
                let start_time = metadata.start.filter(|time| *time != 0);
                if start_time.is_none() {
                    add_gap(&mut result, GapReason::MissingStartIdentity);
                }
                if metadata.state == ProcessState::ExitedDuringEnrichment {
                    add_gap(&mut result, GapReason::ProcessExited);
                }
                let installation_indicator = inventory.as_ref().and_then(|link| {
                    metadata
                        .image
                        .as_ref()
                        .and_then(|path| link.request.finding_at_path(link.result, path))
                });
                result.findings.push(ProcessFinding {
                    observation: Observation {
                        scope: request.scope,
                        source: ObservationSource::ProcessSnapshot,
                        kind: ObservationKind::Process {
                            instance: ProcessInstance {
                                boot_id: context.boot_id.clone(),
                                pid: row.pid,
                                start_time,
                            },
                            state: metadata.state,
                        },
                        identity: metadata.identity.unwrap_or_else(|| IdentityAssessment {
                            tool: Some(ToolIdentity {
                                id: id.into(),
                                category,
                            }),
                            class: EvidenceClass::Candidate,
                            rule_match: None,
                        }),
                    },
                    installation_indicator,
                });
            },
        }
    }
    if cancelled.load(Ordering::Relaxed) {
        add_gap(&mut result, GapReason::Cancelled);
    } else if listing(enriching) >= request.limits.max_elapsed {
        add_gap(&mut result, GapReason::BudgetExceeded);
    }
    if result.coverage.gaps.contains(&GapReason::Cancelled) {
        result.execution = ScanExecution::Cancelled;
    } else if result.coverage.state == CoverageState::Unavailable {
        result.execution = ScanExecution::Failed;
    } else if result.coverage.state != CoverageState::Inspected {
        result.execution = ScanExecution::Partial;
    }
    result
}

pub fn collect(
    request: &ProcessRequest,
    cancelled: &AtomicBool,
    inventory: Option<InventoryLink<'_>>,
) -> ProcessResult {
    #[cfg(target_os = "linux")]
    use linux::NativeProvider;
    #[cfg(not(target_os = "linux"))]
    use windows::NativeProvider;
    collect_with(
        request,
        cancelled,
        inventory,
        &mut NativeProvider::default(),
    )
}

#[cfg(test)]
mod tests;

/// Test-only selector fixture. The caller must establish its owned population
/// independently; a successful result says nothing about the whole computer.
#[cfg(all(windows, test))]
pub(crate) fn collect_lab_population(request: &ProcessRequest, expected: &[u32]) -> ProcessResult {
    assert!(!expected.is_empty() && expected.windows(2).all(|pair| pair[0] < pair[1]));
    let observed = std::cell::RefCell::new(std::collections::BTreeSet::new());
    let mut result = collect_selected(
        request,
        &AtomicBool::new(false),
        None,
        &mut windows::NativeProvider::default(),
        |pid| {
            let selected = expected.binary_search(&pid).is_ok();
            if selected {
                observed.borrow_mut().insert(pid);
            }
            selected
        },
    );
    assert!(
        observed
            .into_inner()
            .into_iter()
            .eq(expected.iter().copied()),
        "snapshot did not contain the entire owned population"
    );
    result.scope.label = "test-owned process population only".into();
    result
}
