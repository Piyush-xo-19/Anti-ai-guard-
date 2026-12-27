//! Bounded current-session native selectors with a reviewed artifact identity pilot. Never reads command lines,
//! environment, memory, modules or terminal contents; never controls processes.
mod windows;

use crate::{inventory, model::*};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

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
    pub skipped_other_sessions: usize,
}

struct Row {
    pid: u32,
    basename: OsString,
}
struct Context {
    checkpoint: u64,
    boot_id: Option<String>,
    session: u32,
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
            // The opened program itself has the name. It counts, even if it is newer than
            // the snapshot.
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
    fn session(&mut self, pid: u32) -> Result<u32, GapReason>;
    fn metadata(
        &mut self,
        pid: u32,
        budget: &mut EnrichmentBudget<'_>,
    ) -> Result<Metadata, GapReason>;
}

/// The rule behind a finding by program name. Change it together with `KNOWN_TOOLS`.
pub(crate) const NAME_RULE_ID: &str = "process-basename-indicators-v2";
/// Tool, category and program names, compared without regard to case. A name proves
/// nothing, so it only asks an organizer to look. The sources, and the names that were
/// left out on purpose, are in docs/process-snapshots.md.
pub(crate) const KNOWN_TOOLS: [(&str, ToolCategory, &[&str]); 12] = [
    (
        "codex-cli",
        ToolCategory::CodingAssistant,
        &[
            "codex.exe",
            "codex-x86_64-pc-windows-msvc.exe",
            "codex-aarch64-pc-windows-msvc.exe",
        ],
    ),
    (
        "claude-code",
        ToolCategory::CodingAssistant,
        &["claude.exe"],
    ),
    (
        "opencode-unknown-generation",
        ToolCategory::CodingAssistant,
        &["opencode.exe"],
    ),
    ("chatgpt", ToolCategory::ChatAssistant, &["ChatGPT.exe"]),
    (
        "copilot",
        ToolCategory::ChatAssistant,
        &["Copilot.exe", "mscopilot.exe"],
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
        &["ollama.exe", "ollama app.exe"],
    ),
    (
        "lm-studio",
        ToolCategory::LocalInferenceRuntime,
        &["LM Studio.exe", "llmster.exe"],
    ),
    (
        "llama-cpp",
        ToolCategory::LocalInferenceRuntime,
        &["llama-server.exe", "llama-cli.exe", "llama.exe"],
    ),
    (
        "jan",
        ToolCategory::LocalInferenceRuntime,
        &["Jan-Desktop.exe", "jan.exe", "jan-cli.exe"],
    ),
    (
        "koboldcpp",
        ToolCategory::LocalInferenceRuntime,
        &[
            "koboldcpp.exe",
            "koboldcpp-nocuda.exe",
            "koboldcpp-oldpc.exe",
            "koboldcpp-arm64.exe",
        ],
    ),
];
pub(crate) fn known_tool(name: &OsStr) -> Option<(&'static str, ToolCategory)> {
    KNOWN_TOOLS
        .iter()
        .find(|(.., names)| names.iter().any(|known| name.eq_ignore_ascii_case(known)))
        .map(|(id, category, _)| (*id, *category))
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
            kind: ScopeKind::CurrentSessionProcesses,
            label: "current Windows session; known native name indicators".into(),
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
        skipped_other_sessions: 0,
    };
    let began = Instant::now();
    // A known name that led to no finding, although the program may still run.
    let mut missed = false;
    let mut remaining_artifact_bytes = 1024_u64 * 1024 * 1024;
    let stop = |entries: usize, candidates: usize| {
        if cancelled.load(Ordering::Relaxed) {
            Some(GapReason::Cancelled)
        } else if entries >= request.limits.max_entries
            || candidates >= request.limits.max_candidates
            || began.elapsed() >= request.limits.max_elapsed
        {
            Some(GapReason::BudgetExceeded)
        } else {
            None
        }
    };
    if let Some(reason) = stop(0, 0) {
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
                if let Some(reason) = stop(0, 0) {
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
                if let Some(reason) = stop(result.enumerated, result.findings.len()) {
                    add_gap(&mut result, reason);
                    break;
                }
                result.enumerated += 1;
                if !selected(row.pid) {
                    continue;
                }
                let Some((id, category)) = known_tool(&row.basename) else {
                    continue;
                };
                if row.pid == 0 {
                    add_gap(&mut result, GapReason::InvalidMetadata);
                    missed = true;
                    continue;
                }
                match provider.session(row.pid) {
                    Ok(session) if session != context.session => {
                        result.skipped_other_sessions += 1;
                        continue;
                    }
                    Ok(_) => {}
                    Err(reason) => {
                        add_gap(&mut result, reason);
                        missed |= reason != GapReason::ProcessExited;
                        continue;
                    }
                }
                if let Some(reason) = stop(0, 0) {
                    add_gap(&mut result, reason);
                    break;
                }
                result.queried += 1;
                let mut budget = EnrichmentBudget {
                    cancelled,
                    deadline: began + request.limits.max_elapsed,
                    selected_tool_id: id,
                    expected_basename: &row.basename,
                    checkpoint: context.checkpoint,
                    remaining_artifact_bytes: &mut remaining_artifact_bytes,
                };
                let metadata = match provider.metadata(row.pid, &mut budget) {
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
    } else if began.elapsed() >= request.limits.max_elapsed {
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
    collect_with(
        request,
        cancelled,
        inventory,
        &mut windows::NativeProvider::default(),
    )
}

#[cfg(test)]
mod tests;

/// Test-only selector fixture. The caller must establish its owned population
/// independently; a successful result says nothing about the full session.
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
    assert_eq!(
        result.skipped_other_sessions, 0,
        "owned job crossed session boundary"
    );
    result.scope.label = "test-owned process population only".into();
    result
}
