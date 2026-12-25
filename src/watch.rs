//! Connects scans and the monitor to one session: findings become saved changes, and
//! alerts become text for the participant. Nothing in the CLI uses this module yet.

use crate::alert::participant_text;
use crate::audit::{AuditError, AuditedSession};
use crate::model::{Collector, CoverageState, GapReason, ObservationKind, RuleApproval};
use crate::policy::SuggestedAction;
use crate::scan::ScanResult;
use crate::session::{Cause, Outcome, Signal, Transition};
use std::path::Path;

/// The AI tools a scan saw running. Only a rule that was reviewed as session evidence
/// confirms a tool. Everything else asks an organizer to look.
pub fn running_tools(scan: &ScanResult) -> Vec<Signal> {
    let report = &scan.diagnostic;
    let findings = report.snapshot.observations.iter().zip(&report.suggestions);
    findings
        .filter_map(|(observation, suggestion)| {
            let ObservationKind::Process { instance, .. } = &observation.kind else {
                return None;
            };
            let rule = observation.identity.rule_match.as_ref();
            let confirmed = match suggestion.action {
                SuggestedAction::InventoryOnly | SuggestedAction::NoAction => return None,
                SuggestedAction::RequestReview | SuggestedAction::RecheckProcess => false,
                SuggestedAction::RequestClosureAndRescan => {
                    rule.is_some_and(|rule| rule.approval == RuleApproval::SessionEvidence)
                }
            };
            let tool = observation.identity.tool.as_ref();
            let tool_id = tool.map_or("unknown", |tool| &tool.id).into();
            let rule_id = rule
                .map_or(crate::processes::NAME_RULE_ID, |rule| &rule.rule_id)
                .into();
            let instance = instance.clone();
            Some(if confirmed {
                Signal::ProhibitedExecution {
                    tool_id,
                    rule_id,
                    instance,
                }
            } else {
                Signal::AmbiguousExecution {
                    tool_id,
                    rule_id,
                    instance,
                }
            })
        })
        .collect()
}

/// What a check before the session found: everything that stands in the way, or a pass
/// with the installed AI tools. That list is what the scan found, not proof that
/// nothing else is installed.
pub fn preflight(scan: &ScanResult) -> Vec<Signal> {
    let snapshot = &scan.diagnostic.snapshot;
    let mut signals = running_tools(scan);
    if !snapshot.coverage.iter().any(|coverage| {
        coverage.target.collector == Collector::ProcessSnapshot
            && match coverage.state {
                CoverageState::Inspected => coverage.gaps.is_empty(),
                // A program that ended while it was looked at does not run any more.
                CoverageState::Partial => coverage.gaps == [GapReason::ProcessExited],
                _ => false,
            }
    }) {
        signals.push(Signal::MonitoringUnavailable);
    }
    if signals.is_empty() {
        let installed = snapshot.observations.iter().filter_map(|observation| {
            let tool = observation.identity.tool.as_ref()?;
            (observation.kind == ObservationKind::Installation).then(|| tool.id.clone())
        });
        let mut installed: Vec<_> = installed.collect();
        installed.sort();
        installed.dedup();
        signals.push(Signal::PreflightPassed { installed });
    }
    signals
}

/// Saves one finding and returns the alert the participant must see, if there is one.
/// The organizers get the same change through the outbox.
pub fn observe(session: &mut AuditedSession, signal: Signal) -> Option<String> {
    let already_failed = session.failed();
    match session.observe(signal) {
        Ok(Outcome::Applied(change)) => change.alert.then(|| participant_text(&change)),
        Ok(_) => None,
        // Nothing is saved after the first failure. `reopen`, or the call that hit it,
        // reported it.
        Err(_) if already_failed => None,
        Err(_) => Some(unsaved(session)),
    }
}

/// Continues a session after the agent stopped, and returns the alert the participant
/// must see, if there is one: the restart ended a verified session, or the log has no
/// room left.
pub fn reopen(path: &Path, id: &str) -> Result<(AuditedSession, Option<String>), AuditError> {
    let session = AuditedSession::open(path, id)?;
    let alert = if session.failed() {
        Some(unsaved(&session))
    } else {
        // The restart is the last saved change.
        let restart = session.pending().last().map(|entry| &entry.transition);
        restart.filter(|change| change.alert).map(participant_text)
    };
    Ok((session, alert))
}

/// Nothing was saved, so there is no change to show. The organizers see the failure in
/// the next message.
pub(crate) fn unsaved(session: &AuditedSession) -> String {
    let status = session.session().status();
    participant_text(&Transition {
        revision: session.session().revision(),
        from: status,
        to: status,
        cause: Cause::Signal(Signal::AuditUnavailable),
        alert: true,
    })
}
