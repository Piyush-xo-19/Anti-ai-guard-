use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::session::{
    OrganizerDecision::*, Outcome, Reason, SessionController, SessionStatus::*, Signal, Transition,
};

fn instance(pid: u32, start_time: Option<u64>) -> ProcessInstance {
    ProcessInstance {
        boot_id: Some("synthetic-boot".into()),
        pid,
        start_time,
    }
}

fn prohibited(pid: u32) -> Signal {
    Signal::ProhibitedExecution {
        rule_id: "fixture.rule".into(),
        instance: instance(pid, Some(100)),
    }
}

fn ambiguous(pid: u32) -> Signal {
    Signal::AmbiguousExecution {
        rule_id: "fixture.rule".into(),
        instance: instance(pid, Some(100)),
    }
}

fn verified() -> SessionController {
    let mut session = SessionController::default();
    session.observe(Signal::PreflightPassed);
    session.decide(session.revision(), GrantVerification);
    assert_eq!(session.status(), Verified);
    session
}

fn suspended() -> SessionController {
    let mut session = verified();
    session.observe(prohibited(7));
    assert_eq!(session.status(), Suspended);
    session
}

#[test]
fn verification_needs_a_passed_preflight_and_a_current_grant() {
    let mut session = SessionController::default();
    assert_eq!(session.decide(0, GrantVerification), Outcome::NotAllowed);
    session.observe(Signal::PreflightPassed);
    assert_eq!(session.status(), NotVerified);
    assert_eq!(session.decide(0, GrantVerification), Outcome::StaleRevision);
    assert_eq!(
        session.decide(1, GrantVerification),
        Outcome::Applied(Transition {
            revision: 2,
            from: NotVerified,
            to: Verified,
            reason: Reason::VerificationGranted,
        })
    );
}

#[test]
fn a_problem_after_preflight_cancels_the_pending_grant() {
    for signal in [
        prohibited(7),
        ambiguous(7),
        Signal::MonitoringUnavailable,
        Signal::AuditUnavailable,
    ] {
        let mut session = SessionController::default();
        session.observe(Signal::PreflightPassed);
        session.observe(signal);
        assert_eq!(session.status(), ActionRequired);
        assert_eq!(
            session.decide(session.revision(), GrantVerification),
            Outcome::NotAllowed
        );
        session.observe(Signal::PreflightPassed);
        session.decide(session.revision(), GrantVerification);
        assert_eq!(session.status(), Verified);
    }
}

#[test]
fn verified_sessions_follow_the_published_transition_table() {
    for (signal, status, reason) in [
        (prohibited(7), Suspended, Reason::ProhibitedExecution),
        (
            Signal::MonitoringUnavailable,
            Suspended,
            Reason::MonitoringUnavailable,
        ),
        (
            Signal::AuditUnavailable,
            Suspended,
            Reason::AuditUnavailable,
        ),
        (ambiguous(7), ActionRequired, Reason::AmbiguousIdentity),
        (Signal::LeaseExpired, NotVerified, Reason::LeaseExpired),
        (
            Signal::ParticipantStopped,
            NotVerified,
            Reason::ParticipantStopped,
        ),
    ] {
        let mut session = verified();
        assert_eq!(
            session.observe(signal),
            Outcome::Applied(Transition {
                revision: 3,
                from: Verified,
                to: status,
                reason,
            })
        );
    }
}

#[test]
fn a_launch_without_stable_identity_is_never_a_confirmed_violation() {
    let mut session = verified();
    session.observe(Signal::ProhibitedExecution {
        rule_id: "fixture.rule".into(),
        instance: instance(7, None),
    });
    assert_eq!(session.status(), ActionRequired);
}

#[test]
fn no_signal_clears_a_suspension_or_a_review() {
    let mut review = suspended();
    review.decide(review.revision(), OpenReview);
    for mut session in [suspended(), review] {
        let held = session.status();
        for signal in [
            Signal::PreflightPassed,
            Signal::LeaseExpired,
            Signal::ParticipantStopped,
            Signal::MonitoringUnavailable,
            ambiguous(8),
            prohibited(9),
        ] {
            session.observe(signal);
            assert_eq!(session.status(), held);
        }
        assert_eq!(
            session.decide(session.revision(), GrantVerification),
            Outcome::NotAllowed
        );
    }
}

#[test]
fn reinstatement_still_needs_a_new_preflight_and_grant() {
    let mut session = suspended();
    session.decide(session.revision(), OpenReview);
    session.decide(session.revision(), Reinstate);
    assert_eq!(session.status(), NotVerified);
    assert_eq!(
        session.decide(session.revision(), GrantVerification),
        Outcome::NotAllowed
    );
}

#[test]
fn replayed_or_outdated_decisions_change_nothing() {
    let mut session = suspended();
    let looked_at = session.revision();
    session.observe(prohibited(8));
    for decision in [Reinstate, OpenReview, GrantVerification] {
        assert_eq!(session.decide(looked_at, decision), Outcome::StaleRevision);
    }
    assert_eq!(session.status(), Suspended);
}

#[test]
fn repeats_are_suppressed_but_distinct_launches_are_not() {
    let mut session = suspended();
    let revision = session.revision();
    assert_eq!(session.observe(prohibited(7)), Outcome::Duplicate);
    assert_eq!(session.revision(), revision);
    assert!(matches!(
        session.observe(prohibited(8)),
        Outcome::Applied(_)
    ));
    let reused_pid = Signal::ProhibitedExecution {
        rule_id: "fixture.rule".into(),
        instance: instance(7, Some(200)),
    };
    assert!(matches!(session.observe(reused_pid), Outcome::Applied(_)));
}

#[test]
fn confirming_an_ambiguous_process_is_new_evidence() {
    let mut session = verified();
    session.observe(ambiguous(7));
    assert!(matches!(
        session.observe(prohibited(7)),
        Outcome::Applied(_)
    ));
}

#[test]
fn a_tool_still_running_after_reinstatement_suspends_again() {
    let mut session = suspended();
    session.decide(session.revision(), Reinstate);
    session.observe(Signal::PreflightPassed);
    session.decide(session.revision(), GrantVerification);
    session.observe(prohibited(7));
    assert_eq!(session.status(), Suspended);
}
