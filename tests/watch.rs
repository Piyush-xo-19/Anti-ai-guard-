//! Scans and a fake monitor connected to a real saved session. No process is inspected.
mod support;

use anti_ai_guard::audit::AuditedSession;
use anti_ai_guard::model::*;
use anti_ai_guard::runtime::session::{run_observed, Clock, Config};
use anti_ai_guard::runtime::source::EventSource;
use anti_ai_guard::runtime::{LossReporting, ProcessEvent, SourceError};
use anti_ai_guard::scan::ScanResult;
use anti_ai_guard::session::{OrganizerDecision::*, SessionStatus, Signal};
use anti_ai_guard::watch::{observe, preflight, reopen, running_tools};
use std::cell::Cell;
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use support::{new_log, Folder};

const ID: &str = "fixture-session";
const PROCESSES: CoverageTarget = CoverageTarget {
    collector: Collector::ProcessSnapshot,
    scope: ScopeId(1),
};
const INVENTORY: CoverageTarget = CoverageTarget {
    collector: Collector::InstallationInventory,
    scope: ScopeId(2),
};

fn covered(target: CoverageTarget, gaps: Vec<GapReason>) -> CollectorCoverage {
    CollectorCoverage {
        target,
        state: if gaps.is_empty() {
            CoverageState::Inspected
        } else {
            CoverageState::Partial
        },
        gaps,
    }
}

fn evaluated(coverage: Vec<CollectorCoverage>, observations: Vec<Observation>) -> ScanResult {
    let scope = |target: CoverageTarget, kind| DeclaredScope {
        id: target.scope,
        kind,
        label: "fixture".into(),
    };
    ScanResult {
        diagnostic: anti_ai_guard::policy::evaluate(Snapshot {
            scan_id: "scan-1-1".into(),
            observed_at_ms: 1,
            platform: Platform {
                os: OperatingSystem::Windows11,
                build: None,
                architecture: Architecture::X64,
                inspection_mode: InspectionMode::StandardUser,
            },
            scopes: vec![
                scope(PROCESSES, ScopeKind::CurrentSessionProcesses),
                scope(INVENTORY, ScopeKind::InstallationRoot),
            ],
            requested: coverage.iter().map(|entry| entry.target).collect(),
            execution: ScanExecution::Finished,
            coverage,
            observations,
        }),
        metrics: Default::default(),
        location_links: vec![],
    }
}

/// A complete scan of processes and installations.
fn scan(observations: Vec<Observation>) -> ScanResult {
    let coverage = vec![covered(PROCESSES, vec![]), covered(INVENTORY, vec![])];
    evaluated(coverage, observations)
}

/// Found by its name only, unless a rule with this approval matched.
fn running(approval: Option<RuleApproval>) -> Observation {
    Observation {
        scope: PROCESSES.scope,
        source: ObservationSource::ProcessSnapshot,
        kind: ObservationKind::Process {
            instance: ProcessInstance {
                boot_id: Some("synthetic-boot".into()),
                pid: 7,
                start_time: Some(100),
            },
            state: ProcessState::AliveAtSnapshot,
        },
        identity: IdentityAssessment {
            tool: Some(ToolIdentity {
                id: "claude-code".into(),
                category: ToolCategory::CodingAssistant,
            }),
            class: match approval {
                Some(_) => EvidenceClass::Corroborated,
                None => EvidenceClass::Candidate,
            },
            rule_match: approval.map(|approval| RuleMatch {
                catalog_version: "fixture".into(),
                rule_id: "fixture.rule".into(),
                rule_version: "1".into(),
                approval,
            }),
        },
    }
}

fn installed(tool: &str) -> Observation {
    let mut observation = running(None);
    observation.scope = INVENTORY.scope;
    observation.source = ObservationSource::PackageMetadata;
    observation.kind = ObservationKind::Installation;
    observation.identity.tool.as_mut().unwrap().id = tool.into();
    observation
}

fn verified() -> (Folder, AuditedSession) {
    let (folder, path) = new_log();
    let session = verified_at(&path);
    (folder, session)
}

fn verified_at(path: &Path) -> AuditedSession {
    let mut session = AuditedSession::create(path, ID).unwrap();
    for signal in preflight(&scan(vec![])) {
        assert_eq!(observe(&mut session, signal), None);
    }
    session.decide(1, GrantVerification).unwrap();
    assert_eq!(session.session().status(), SessionStatus::Verified);
    session
}

/// A tool whose name takes up this many bytes of the log.
fn long_name(pid: u32, length: usize) -> Signal {
    Signal::AmbiguousExecution {
        tool_id: "x".repeat(length),
        rule_id: "fixture.rule".into(),
        instance: ProcessInstance {
            boot_id: None,
            pid,
            start_time: None,
        },
    }
}

/// Time moves only when the monitor waits. The last scan repeats. Like the real source,
/// an unfinished scan is an error, and so is no scan at all.
struct Fake {
    now: Rc<Cell<Duration>>,
    reporting: LossReporting,
    disconnects_once: bool,
    cannot_stop: bool,
    scans: VecDeque<ScanResult>,
    latest: Option<ScanResult>,
}
fn fake(scans: Vec<ScanResult>) -> Fake {
    Fake {
        now: Rc::default(),
        reporting: LossReporting::Observable,
        disconnects_once: false,
        cannot_stop: false,
        scans: scans.into(),
        latest: None,
    }
}
impl EventSource for Fake {
    fn start(&mut self, _: Duration) -> Result<LossReporting, SourceError> {
        Ok(self.reporting)
    }
    fn poll(&mut self, wait: Duration) -> Result<Option<ProcessEvent>, SourceError> {
        if std::mem::take(&mut self.disconnects_once) {
            return Err(SourceError::Disconnected);
        }
        self.now.set(self.now.get() + wait);
        Ok(None)
    }
    fn snapshot(&mut self, _: &AtomicBool) -> Result<Vec<ProcessInstance>, SourceError> {
        let scan = self.scans.front().ok_or(SourceError::Failed)?.clone();
        if self.scans.len() > 1 {
            self.scans.pop_front();
        }
        let finished = scan.diagnostic.snapshot.execution == ScanExecution::Finished;
        let observations = scan.diagnostic.snapshot.observations.iter();
        let instances = observations.filter_map(|observation| match &observation.kind {
            ObservationKind::Process { instance, .. } => Some(instance.clone()),
            ObservationKind::Installation => None,
        });
        let instances = instances.collect();
        self.latest = Some(scan);
        finished.then_some(instances).ok_or(SourceError::Failed)
    }
    fn take_scan(&mut self) -> Option<ScanResult> {
        self.latest.take()
    }
    fn stop(&mut self) -> Result<(), SourceError> {
        (!self.cannot_stop).then_some(()).ok_or(SourceError::Failed)
    }
}
struct FakeClock(Rc<Cell<Duration>>);
impl Clock for FakeClock {
    fn now(&self) -> Duration {
        self.0.get()
    }
    fn sleep(&mut self, wait: Duration) {
        self.0.set(self.0.get() + wait);
    }
}

/// Four seconds of monitoring with a scan every second and one retry.
fn monitor(mut source: Fake, cancelled: bool, observe: &mut dyn FnMut(Signal)) {
    let config = Config::new(true, 4, 1, 1).unwrap();
    let mut clock = FakeClock(source.now.clone());
    let cancelled = AtomicBool::new(cancelled);
    run_observed(config, &mut source, &mut clock, &cancelled, observe);
}

#[test]
fn only_reviewed_session_evidence_confirms_a_tool() {
    let reviewed = || running(Some(RuleApproval::SessionEvidence));
    let mut exited = reviewed();
    let mut without_boot = reviewed();
    let mut other = reviewed();
    if let ObservationKind::Process { state, .. } = &mut exited.kind {
        *state = ProcessState::ExitedDuringEnrichment;
    }
    if let ObservationKind::Process { instance, .. } = &mut without_boot.kind {
        instance.boot_id = None;
    }
    other.identity.tool.as_mut().unwrap().category = ToolCategory::Other;
    let named = |category| {
        let mut observation = running(None);
        observation.identity.tool.as_mut().unwrap().category = category;
        observation
    };
    for (observation, confirmed) in [
        (named(ToolCategory::ChatAssistant), Some(false)),
        (named(ToolCategory::LocalInferenceRuntime), Some(false)),
        (reviewed(), Some(true)),
        (running(Some(RuleApproval::DiagnosticClosure)), Some(false)),
        (running(Some(RuleApproval::Unreviewed)), Some(false)),
        (running(None), Some(false)),
        (exited, Some(false)),
        (without_boot, Some(false)),
        (other, None),
        (installed("claude-code"), None),
    ] {
        let signals = running_tools(&scan(vec![observation.clone()]));
        assert_eq!(signals.len(), usize::from(confirmed.is_some()));
        let actual = signals
            .first()
            .map(|signal| matches!(signal, Signal::ProhibitedExecution { .. }));
        assert_eq!(actual, confirmed, "{observation:?}");
    }
}

#[test]
fn a_check_passes_only_after_a_complete_process_scan_without_ai_tools() {
    let found = || vec![installed("opencode-v1"), installed("codex-cli")];
    let twice = [found(), found()].concat();
    let passed = [Signal::PreflightPassed {
        installed: vec!["codex-cli".into(), "opencode-v1".into()],
    }];
    assert_eq!(preflight(&scan(twice.clone())), passed);
    // The list of installed tools is information, so a gap there blocks nothing.
    let gap = vec![GapReason::MissingRoot];
    let coverage = vec![covered(PROCESSES, vec![]), covered(INVENTORY, gap)];
    assert_eq!(preflight(&evaluated(coverage, twice.clone())), passed);
    // Neither does a tool that ended just then.
    let ended = covered(PROCESSES, vec![GapReason::ProcessExited]);
    assert_eq!(preflight(&evaluated(vec![ended], twice)), passed);

    let tool = preflight(&scan(vec![running(None)]));
    assert!(matches!(tool[..], [Signal::AmbiguousExecution { .. }]));
    let blind = [Signal::MonitoringUnavailable];
    let gaps = vec![GapReason::ProcessExited, GapReason::AccessDenied];
    let partial = covered(PROCESSES, gaps);
    assert_eq!(preflight(&evaluated(vec![partial], vec![])), blind);
    let skipped = covered(INVENTORY, vec![]);
    assert_eq!(preflight(&evaluated(vec![skipped], vec![])), blind);
}

#[test]
fn a_running_tool_alerts_the_participant_and_the_organizers() {
    for (approval, words, cause, status, status_after) in [
        (
            None,
            "A program that looks like claude-code is running.",
            "AmbiguousExecution",
            "ActionRequired",
            "NotVerified",
        ),
        (
            Some(RuleApproval::SessionEvidence),
            "claude-code is running. AI tools are not allowed",
            "ProhibitedExecution",
            "Suspended",
            "Suspended",
        ),
    ] {
        let (_folder, mut session) = verified();
        let scans = vec![scan(vec![]), scan(vec![running(approval)])];
        let mut alerts = Vec::new();
        monitor(fake(scans), false, &mut |signal| {
            alerts.extend(observe(&mut session, signal));
        });
        // Several scans saw the tool, but that is one alert.
        assert_eq!(alerts.len(), 1, "{alerts:?}");
        assert!(alerts[0].starts_with(words), "{alerts:?}");

        let sent = anti_ai_guard::sync::message(&session);
        let sent: serde_json::Value = serde_json::from_str(&sent).unwrap();
        let changes = sent["changes"].as_array().unwrap();
        let causes: Vec<_> = changes.iter().map(|change| &change["cause"]).collect();
        assert_eq!(
            causes,
            [
                "PreflightPassed",
                "GrantVerification",
                cause,
                "MonitoringEnded"
            ]
        );
        assert_eq!(changes[2]["status"], status);
        assert_eq!(changes[2]["alert"], true);
        assert_eq!(changes[3]["alert"], false);
        assert_eq!(sent["status"], status_after);
    }
}

const LOST: &str = "Monitoring is not working. Your session is flagged. An organizer will come \
                    to you.";

#[test]
fn a_session_never_stays_verified_without_a_working_monitor() {
    let clean = || fake(vec![scan(vec![])]);
    let unsure = Fake {
        reporting: LossReporting::Unknown,
        ..clean()
    };
    let recovers = Fake {
        disconnects_once: true,
        ..clean()
    };
    let stuck = Fake {
        cannot_stop: true,
        ..clean()
    };
    let ended = "The planned monitoring time is over. You are not verified. Run the check \
                 again, or ask an organizer for help.";
    let stopped = "You stopped monitoring. You are not verified. Run the check again, \
                   or ask an organizer for help.";
    use Signal::{MonitoringEnded, MonitoringUnavailable, ParticipantStopped};
    for (name, source, cancelled, expected, second, last) in [
        (
            "failed",
            fake(vec![]),
            false,
            LOST,
            0,
            MonitoringUnavailable,
        ),
        ("recovers", recovers, false, LOST, 0, MonitoringEnded),
        ("unsure", unsure, false, LOST, 0, MonitoringEnded),
        ("stuck", stuck, false, LOST, 4, MonitoringEnded),
        ("ended", clean(), false, ended, 4, MonitoringEnded),
        ("stopped", clean(), true, stopped, 0, ParticipantStopped),
    ] {
        let (_folder, mut session) = verified();
        let now = source.now.clone();
        let (mut alerts, mut signals) = (Vec::new(), Vec::new());
        monitor(source, cancelled, &mut |signal| {
            signals.push(signal.clone());
            let text = observe(&mut session, signal);
            alerts.extend(text.map(|text| (text, now.get().as_secs())));
        });
        assert_eq!(alerts, [(expected.to_string(), second)], "{name}");
        assert_eq!(signals.last(), Some(&last), "{name}");
        assert_ne!(session.session().status(), SessionStatus::Verified);
    }
}

#[test]
fn a_tool_in_an_unfinished_scan_is_still_reported() {
    let mut unfinished = scan(vec![running(None)]);
    unfinished.diagnostic.snapshot.execution = ScanExecution::Partial;
    let (_folder, mut session) = verified();
    let mut alerts = Vec::new();
    monitor(fake(vec![unfinished]), false, &mut |signal| {
        alerts.extend(observe(&mut session, signal));
    });
    assert_eq!(alerts.len(), 2, "{alerts:?}");
    assert!(alerts[0].starts_with("A program that looks like claude-code is running."));
    assert_eq!(alerts[1], LOST);
}

#[test]
fn a_tool_that_keeps_running_is_flagged_again_after_a_reinstatement() {
    let (_folder, mut session) = verified();
    let mut alerts = 0;
    let scans = vec![scan(vec![running(Some(RuleApproval::SessionEvidence))])];
    monitor(fake(scans), false, &mut |signal| {
        let tool = matches!(signal, Signal::ProhibitedExecution { .. });
        if observe(&mut session, signal).is_some() && tool {
            alerts += 1;
            if alerts == 1 {
                let revision = session.session().revision();
                session.decide(revision, Reinstate).unwrap();
            }
        }
    });
    assert_eq!(alerts, 2);
}

#[test]
fn the_participant_is_told_when_the_record_cannot_be_saved() {
    let (_folder, mut session) = verified();
    assert_eq!(
        observe(&mut session, long_name(7, 2 << 20)).as_deref(),
        Some(
            "The session record cannot be saved. Your session is flagged. An organizer will \
             come to you."
        )
    );
    // Nothing more can be saved, but the participant already knows that.
    assert_eq!(observe(&mut session, Signal::MonitoringUnavailable), None);
}

#[test]
fn the_participant_is_told_what_a_restart_ended() {
    let (_folder, path) = new_log();
    drop(verified_at(&path));
    let (session, alert) = reopen(&path, ID).unwrap();
    assert_eq!(
        alert.as_deref(),
        Some(
            "Monitoring was restarted. You are not verified. Run the check again, or ask an \
             organizer for help."
        )
    );
    drop(session);
    // The next restart ends nothing.
    let (mut session, alert) = reopen(&path, ID).unwrap();
    assert_eq!(alert, None);

    // Fill the log. A few restarts then use up its last page.
    let mut pid = 7;
    while session.observe(long_name(pid, 3900)).is_ok() {
        pid += 1;
    }
    let alert = loop {
        drop(session);
        let alert;
        (session, alert) = reopen(&path, ID).unwrap();
        if session.failed() {
            break alert;
        }
        assert_eq!(alert, None);
    };
    assert_eq!(
        alert.as_deref(),
        Some(
            "The session record cannot be saved. You are not verified. Run the check again, \
             or ask an organizer for help."
        )
    );
    assert_eq!(observe(&mut session, Signal::MonitoringUnavailable), None);
}
