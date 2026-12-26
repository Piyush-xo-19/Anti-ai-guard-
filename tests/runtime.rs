use anti_ai_guard::runtime::{
    Degradation, Health, HealthReducer, Loss, LossReporting, Outcome, RunId, RuntimeEvent,
    SourceError, SourceGeneration, StopReason, StreamId,
};
use std::time::Duration;

const STREAM: StreamId = StreamId {
    run: RunId(11),
    generation: SourceGeneration(3),
};
const READY: RuntimeEvent = RuntimeEvent::SourceReady(LossReporting::Observable);
const BASELINE: RuntimeEvent = RuntimeEvent::BaselineComplete;

fn reducer() -> HealthReducer {
    HealthReducer::new(STREAM, Duration::from_secs(8))
}

fn apply(reducer: &mut HealthReducer, received_ms: u64, event: &RuntimeEvent) -> Outcome {
    reducer.apply(STREAM, Duration::from_millis(received_ms), event)
}

#[test]
fn health_requires_a_baseline_after_readiness() {
    let mut monitor = reducer();
    assert_eq!(monitor.health(), Health::Starting);
    assert_eq!(
        apply(&mut monitor, 1, &BASELINE),
        Outcome::BaselineBeforeReadiness
    );
    assert_eq!(apply(&mut monitor, 2, &READY), Outcome::Applied);
    assert_eq!(
        apply(&mut monitor, 1, &BASELINE),
        Outcome::BaselineBeforeReadiness
    );
    assert_eq!(monitor.health(), Health::Starting);
    assert_eq!(apply(&mut monitor, 3, &BASELINE), Outcome::Applied);
    assert_eq!(monitor.health(), Health::Healthy);
}

#[test]
fn baseline_and_later_readiness_signals_cannot_hide_unknown_loss_reporting() {
    let mut monitor = reducer();
    let unknown = RuntimeEvent::SourceReady(LossReporting::Unknown);
    assert_eq!(apply(&mut monitor, 1, &unknown), Outcome::Applied);
    assert_eq!(apply(&mut monitor, 2, &BASELINE), Outcome::Applied);
    assert_eq!(apply(&mut monitor, 3, &READY), Outcome::AlreadyReady);
    assert_eq!(
        monitor.health(),
        Health::Degraded(Degradation::ContinuityUnknown)
    );
    assert_eq!(monitor.first_loss(), None);
}

#[test]
fn foreign_runs_and_generations_do_not_change_health() {
    let mut monitor = reducer();
    let other_generation = StreamId {
        generation: SourceGeneration(2),
        ..STREAM
    };
    let other_run = StreamId {
        run: RunId(12),
        ..STREAM
    };
    for other in [other_generation, other_run] {
        assert_eq!(
            monitor.apply(other, Duration::from_millis(1), &READY),
            Outcome::OtherStream
        );
        assert_eq!(
            monitor.apply(
                other,
                Duration::MAX,
                &RuntimeEvent::Loss(Loss::SourceReported)
            ),
            Outcome::OtherStream
        );
    }
    assert_eq!(monitor.health(), Health::Starting);
    assert_eq!(apply(&mut monitor, 2, &READY), Outcome::Applied);
}

#[test]
fn reported_loss_and_queue_overflow_survive_later_markers_and_stop() {
    for loss in [Loss::SourceReported, Loss::QueueOverflow] {
        let mut monitor = reducer();
        assert_eq!(apply(&mut monitor, 1, &READY), Outcome::Applied);
        assert_eq!(apply(&mut monitor, 2, &BASELINE), Outcome::Applied);
        assert_eq!(monitor.health(), Health::Healthy);

        assert_eq!(
            apply(&mut monitor, 3, &RuntimeEvent::Loss(loss)),
            Outcome::Applied
        );
        assert_eq!(apply(&mut monitor, 4, &BASELINE), Outcome::Applied);
        assert_eq!(
            monitor.health(),
            Health::Degraded(Degradation::Interrupted(loss))
        );

        monitor.cancel();
        assert_eq!(monitor.health(), Health::Stopped(StopReason::Cancelled));
        assert_eq!(monitor.first_loss(), Some(loss));
        assert_eq!(apply(&mut monitor, 5, &READY), Outcome::Inactive);
    }
}

#[test]
fn unavailable_source_requires_a_new_generation() {
    let mut monitor = reducer();
    let denied = RuntimeEvent::SourceUnavailable(SourceError::AccessDenied);
    assert_eq!(apply(&mut monitor, 1, &denied), Outcome::Applied);
    assert_eq!(apply(&mut monitor, 2, &READY), Outcome::Inactive);
    assert_eq!(apply(&mut monitor, 3, &BASELINE), Outcome::Inactive);
    assert_eq!(
        monitor.health(),
        Health::Unavailable(SourceError::AccessDenied)
    );
}

#[test]
fn deadline_discards_events_at_the_boundary_and_closes_silent_runs() {
    let mut at_deadline = reducer();
    assert_eq!(apply(&mut at_deadline, 8_000, &READY), Outcome::Inactive);
    assert_eq!(at_deadline.health(), Health::Stopped(StopReason::Deadline));

    let mut silent = reducer();
    silent.advance(Duration::from_millis(7_999));
    assert_eq!(silent.health(), Health::Starting);
    silent.advance(Duration::from_secs(8));
    silent.cancel();
    assert_eq!(silent.health(), Health::Stopped(StopReason::Deadline));
    assert_eq!(apply(&mut silent, 2, &READY), Outcome::Inactive);
}
