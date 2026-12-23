use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::session::{
    Cause, OrganizerDecision::*, Outcome, SessionController, SessionStatus::*, Signal, Transition,
};

fn instance(pid: u32, start_time: Option<u64>) -> ProcessInstance {
    ProcessInstance {
        boot_id: Some("synthetic-boot".into()),
        pid,
        start_time,
    }
}

fn preflight() -> Signal {
    Signal::PreflightPassed { installed: vec![] }
}

fn prohibited(pid: u32) -> Signal {
    Signal::ProhibitedExecution {
        tool_id: "fixture.tool".into(),
        rule_id: "fixture.rule".into(),
        instance: instance(pid, Some(100)),
    }
}

fn ambiguous(pid: u32) -> Signal {
    Signal::AmbiguousExecution {
        tool_id: "fixture.tool".into(),
        rule_id: "fixture.rule".into(),
        instance: instance(pid, Some(100)),
    }
}

fn verified() -> SessionController {
    let mut session = SessionController::default();
    session.observe(preflight());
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
    session.observe(preflight());
    assert_eq!(session.status(), NotVerified);
    assert_eq!(session.decide(0, GrantVerification), Outcome::StaleRevision);
    assert_eq!(
        session.decide(1, GrantVerification),
        Outcome::Applied(Transition {
            revision: 2,
            from: NotVerified,
            to: Verified,
            cause: Cause::Decision(GrantVerification),
            alert: false,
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
        session.observe(preflight());
        session.observe(signal);
        assert_eq!(session.status(), ActionRequired);
        assert_eq!(
            session.decide(session.revision(), GrantVerification),
            Outcome::NotAllowed
        );
        session.observe(preflight());
        session.decide(session.revision(), GrantVerification);
        assert_eq!(session.status(), Verified);
    }
}

#[test]
fn verified_sessions_follow_the_published_transition_table() {
    for (signal, status) in [
        (prohibited(7), Suspended),
        (Signal::MonitoringUnavailable, Suspended),
        (Signal::AuditUnavailable, Suspended),
        (ambiguous(7), ActionRequired),
        (Signal::LeaseExpired, NotVerified),
        (Signal::ParticipantStopped, NotVerified),
        (Signal::MonitoringEnded, NotVerified),
        (Signal::AgentRestarted, Suspended),
    ] {
        let mut session = verified();
        assert_eq!(
            session.observe(signal.clone()),
            Outcome::Applied(Transition {
                revision: 3,
                from: Verified,
                to: status,
                cause: Cause::Signal(signal),
                alert: true,
            })
        );
    }
}

#[test]
fn a_launch_without_stable_identity_is_never_a_confirmed_violation() {
    let mut session = verified();
    session.observe(Signal::ProhibitedExecution {
        tool_id: "fixture.tool".into(),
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
            preflight(),
            Signal::LeaseExpired,
            Signal::ParticipantStopped,
            Signal::MonitoringEnded,
            Signal::AgentRestarted,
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
        tool_id: "fixture.tool".into(),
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
fn findings_of_one_check_give_the_same_status_in_any_order() {
    for serious in [
        prohibited(7),
        Signal::MonitoringUnavailable,
        Signal::AuditUnavailable,
    ] {
        for order in [[ambiguous(7), serious.clone()], [serious, ambiguous(7)]] {
            let (mut during, mut before) = (verified(), SessionController::default());
            for signal in order.clone() {
                during.observe(signal.clone());
                before.observe(signal);
            }
            assert_eq!(during.status(), Suspended, "{order:?}");
            assert_eq!(before.status(), ActionRequired, "{order:?}");
        }
    }
}

#[test]
fn only_an_organizer_ends_the_interval_that_an_ambiguous_tool_opened() {
    for not_verified in [preflight(), Signal::ParticipantStopped] {
        let mut session = verified();
        session.observe(ambiguous(7));
        session.observe(not_verified);
        assert_eq!(session.status(), NotVerified);
        session.observe(prohibited(7));
        assert_eq!(session.status(), Suspended);
    }

    let mut session = verified();
    session.observe(ambiguous(7));
    session.decide(session.revision(), OpenReview);
    session.decide(session.revision(), Reinstate);
    session.observe(prohibited(8));
    assert_eq!(session.status(), ActionRequired);
}

#[test]
fn a_flood_of_launches_cannot_outdate_a_decision_or_hide_a_status_change() {
    let mut session = suspended();
    for pid in 1000..2100 {
        session.observe(prohibited(pid));
    }
    let looked_at = session.revision();
    assert_eq!(session.observe(prohibited(1000)), Outcome::Duplicate);
    for pid in 2100..2200 {
        assert_eq!(session.observe(prohibited(pid)), Outcome::NotKept);
    }
    assert!(matches!(
        session.decide(looked_at, Reinstate),
        Outcome::Applied(_)
    ));

    let mut session = verified();
    for pid in 1000..2100 {
        session.observe(ambiguous(pid));
    }
    assert_eq!(session.status(), ActionRequired);
    session.observe(prohibited(7));
    assert_eq!(session.status(), Suspended);
    assert_eq!(session.observe(prohibited(7)), Outcome::Duplicate);
}

#[test]
fn a_tool_still_running_after_reinstatement_suspends_again() {
    let mut session = suspended();
    session.decide(session.revision(), Reinstate);
    session.observe(preflight());
    session.decide(session.revision(), GrantVerification);
    session.observe(prohibited(7));
    assert_eq!(session.status(), Suspended);
}

fn alerts(session: &mut SessionController, signal: Signal) -> bool {
    match session.observe(signal) {
        Outcome::Applied(change) => change.alert,
        other => panic!("expected a change, got {other:?}"),
    }
}

fn other_tool() -> Signal {
    Signal::ProhibitedExecution {
        tool_id: "fixture.other".into(),
        rule_id: "fixture.rule".into(),
        instance: instance(10, Some(100)),
    }
}

#[test]
fn a_flood_of_one_tool_cannot_hide_another() {
    let mut session = suspended();
    for pid in 1000..2100 {
        session.observe(prohibited(pid));
    }
    assert!(alerts(&mut session, other_tool()));
    assert!(alerts(&mut session, Signal::MonitoringUnavailable));
    assert_eq!(session.observe(other_tool()), Outcome::Duplicate);
}

#[test]
fn each_tool_alerts_once_until_the_session_is_cleared() {
    let mut session = verified();
    assert!(alerts(&mut session, ambiguous(6)));
    assert!(alerts(&mut session, prohibited(7)), "now confirmed");
    // One app can start many processes. They are saved, but they are not news.
    assert!(!alerts(&mut session, prohibited(8)));
    assert!(!alerts(&mut session, ambiguous(9)));
    assert!(alerts(&mut session, other_tool()));

    assert_eq!(session.status(), Suspended);
    session.decide(session.revision(), Reinstate);
    assert!(alerts(&mut session, prohibited(7)), "still running");
}

#[test]
fn installed_tools_are_information_only() {
    let mut session = SessionController::default();
    let passed = Signal::PreflightPassed {
        installed: vec!["fixture.installed".into()],
    };
    assert!(!alerts(&mut session, passed));
    session.decide(session.revision(), GrantVerification);
    assert_eq!(session.status(), Verified);
}

#[test]
fn a_stop_or_restart_alerts_only_when_it_ends_a_verified_session() {
    for signal in [
        Signal::ParticipantStopped,
        Signal::MonitoringEnded,
        Signal::AgentRestarted,
    ] {
        assert!(alerts(&mut verified(), signal.clone()));
        assert!(!alerts(&mut suspended(), signal.clone()));
        assert!(!alerts(&mut SessionController::default(), signal));
    }
    // An ambiguous tool ended the verified session. The restart suspends it, once.
    let mut session = verified();
    session.observe(ambiguous(7));
    assert!(alerts(&mut session, Signal::AgentRestarted));
    assert!(!alerts(&mut session, Signal::AgentRestarted));
}
