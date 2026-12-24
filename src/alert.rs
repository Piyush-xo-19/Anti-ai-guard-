//! What the participant is told about a saved change. The organizers get the change
//! itself through the outbox. Nothing here shows or sends anything yet.

use crate::session::{Cause, OrganizerDecision, SessionStatus, Signal, Transition};

/// Says what was seen and what to do next. It never says that anyone cheated.
pub fn participant_text(change: &Transition) -> String {
    let what = match &change.cause {
        Cause::Signal(Signal::PreflightPassed { .. }) => {
            return "The check passed. Wait for an organizer to start your session.".into();
        }
        Cause::Signal(Signal::ProhibitedExecution { tool_id, .. }) => {
            format!("{tool_id} is running. AI tools are not allowed in this competition. Please close it.")
        }
        Cause::Signal(Signal::AmbiguousExecution { tool_id, .. }) => {
            format!("A program that looks like {tool_id} is running. It could not be identified for certain.")
        }
        Cause::Signal(Signal::MonitoringUnavailable) => "Monitoring is not working.".into(),
        Cause::Signal(Signal::AuditUnavailable) => "The session record cannot be saved.".into(),
        Cause::Signal(Signal::LeaseExpired) => {
            "The organizers could not be reached for too long.".into()
        }
        Cause::Signal(Signal::ParticipantStopped) => "You stopped monitoring.".into(),
        Cause::Signal(Signal::MonitoringEnded) => "The planned monitoring time is over.".into(),
        Cause::Signal(Signal::AgentRestarted) => "Monitoring was restarted.".into(),
        Cause::Decision(OrganizerDecision::GrantVerification) => {
            "An organizer verified your session.".into()
        }
        Cause::Decision(OrganizerDecision::OpenReview) => {
            "An organizer is reviewing your session.".into()
        }
        Cause::Decision(OrganizerDecision::Reinstate) => "An organizer closed the review.".into(),
    };
    let next = match change.to {
        SessionStatus::NotVerified | SessionStatus::ActionRequired => {
            "You are not verified. Run the check again, or ask an organizer for help."
        }
        SessionStatus::Verified => "Monitoring is on.",
        SessionStatus::Suspended => "Your session is flagged. An organizer will come to you.",
        SessionStatus::UnderReview => "Wait for the organizer.",
    };
    format!("{what} {next}")
}
