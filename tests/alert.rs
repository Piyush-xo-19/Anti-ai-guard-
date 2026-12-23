//! The exact words a participant sees, in the order one session could show them.
use anti_ai_guard::alert::participant_text;
use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::session::{OrganizerDecision::*, Outcome, SessionController, Signal};

fn told(outcome: Outcome) -> String {
    match outcome {
        Outcome::Applied(change) => participant_text(&change),
        other => panic!("expected a change, got {other:?}"),
    }
}

fn instance() -> ProcessInstance {
    ProcessInstance {
        boot_id: Some("synthetic-boot".into()),
        pid: 7,
        start_time: Some(100),
    }
}

#[test]
fn a_participant_is_told_what_happened_and_what_to_do_next() {
    let mut session = SessionController::default();
    let preflight = Signal::PreflightPassed { installed: vec![] };
    let prohibited = Signal::ProhibitedExecution {
        tool_id: "claude-code".into(),
        rule_id: "fixture.rule".into(),
        instance: instance(),
    };
    let ambiguous = Signal::AmbiguousExecution {
        tool_id: "codex-cli".into(),
        rule_id: "fixture.rule".into(),
        instance: instance(),
    };

    assert_eq!(
        told(session.observe(ambiguous)),
        "A program that looks like codex-cli is running. It could not be identified for certain. \
         You are not verified. Run the check again, or ask an organizer for help."
    );
    assert_eq!(
        told(session.observe(preflight.clone())),
        "The check passed. Wait for an organizer to start your session."
    );
    assert_eq!(
        told(session.decide(2, GrantVerification)),
        "An organizer verified your session. Monitoring is on."
    );
    assert_eq!(
        told(session.observe(prohibited)),
        "claude-code is running. AI tools are not allowed in this competition. Please close it. \
         Your session is flagged. An organizer will come to you."
    );
    assert_eq!(
        told(session.decide(4, OpenReview)),
        "An organizer is reviewing your session. Wait for the organizer."
    );
    assert_eq!(
        told(session.decide(5, Reinstate)),
        "An organizer closed the review. You are not verified. Run the check again, or ask an \
         organizer for help."
    );
    session.observe(preflight.clone());
    session.decide(7, GrantVerification);
    assert_eq!(
        told(session.observe(Signal::LeaseExpired)),
        "The organizers could not be reached for too long. You are not verified. Run the check \
         again, or ask an organizer for help."
    );
    session.observe(preflight);
    session.decide(10, GrantVerification);
    assert_eq!(
        told(session.observe(Signal::MonitoringUnavailable)),
        "Monitoring is not working. Your session is flagged. An organizer will come to you."
    );
    assert_eq!(
        told(session.observe(Signal::AuditUnavailable)),
        "The session record cannot be saved. Your session is flagged. An organizer will come to \
         you."
    );
    assert_eq!(
        told(session.observe(Signal::AgentRestarted)),
        "Monitoring was restarted. Your session is flagged. An organizer will come to you."
    );
    assert_eq!(
        told(session.observe(Signal::ParticipantStopped)),
        "You stopped monitoring. Your session is flagged. An organizer will come to you."
    );
    assert_eq!(
        told(session.observe(Signal::MonitoringEnded)),
        "The planned monitoring time is over. Your session is flagged. An organizer will come to \
         you."
    );
}
