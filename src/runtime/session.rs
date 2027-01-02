//! Bounded monitor lifecycle, scheduling and recovery independent of OS transport.
use super::source::EventSource;
use super::{
    Health, HealthReducer, Loss, RunId, RuntimeEvent, SourceError, SourceGeneration, StreamId,
};
use crate::session::Signal;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// A source that worked for this long gets all its restarts back. Otherwise a few failures,
/// hours apart, would end the monitoring of a long event.
const STEADY: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    duration: Duration,
    rescan: Duration,
    retries: u8,
}
impl Config {
    pub fn new(
        consent: bool,
        seconds: u64,
        rescan_seconds: u64,
        retries: u8,
    ) -> Result<Self, crate::ArgumentError> {
        if !consent
            || !(1..=3600).contains(&seconds)
            || !(1..=60).contains(&rescan_seconds)
            || retries > 3
        {
            return Err(crate::ArgumentError::Unsupported);
        }
        Ok(Self {
            duration: Duration::from_secs(seconds),
            rescan: Duration::from_secs(rescan_seconds),
            retries,
        })
    }
    /// A whole event, watched in one run. The diagnostic monitor command stays bounded
    /// to an hour.
    pub fn for_event(consent: bool, seconds: u64) -> Result<Self, crate::ArgumentError> {
        if !consent || !(1..=24 * 3600).contains(&seconds) {
            return Err(crate::ArgumentError::Unsupported);
        }
        Ok(Self {
            duration: Duration::from_secs(seconds),
            rescan: Duration::from_secs(10),
            retries: 3,
        })
    }
    pub fn duration(&self) -> Duration {
        self.duration
    }
}

pub trait Clock {
    fn now(&self) -> Duration;
    fn sleep(&mut self, wait: Duration);
}
pub struct RealtimeClock(Instant);
impl Default for RealtimeClock {
    fn default() -> Self {
        Self(Instant::now())
    }
}
impl Clock for RealtimeClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
    fn sleep(&mut self, wait: Duration) {
        std::thread::sleep(wait);
    }
}

#[derive(Clone, Copy)]
pub enum FailurePhase {
    Subscription,
    Baseline,
    Observation,
    Rescan,
}

pub struct ResultSummary {
    pub generations: u32,
    pub rescans: u32,
    pub received: u64,
    pub too_short: u64,
    pub historical_gap: bool,
    pub first_loss: Option<Loss>,
    pub last_error: Option<SourceError>,
    pub health_at_stop: Health,
    pub cancelled: bool,
    pub elapsed: Duration,
    pub cleanup_ok: bool,
    pub unavailable: bool,
    pub failure_phase: Option<FailurePhase>,
    pub latest_snapshot: Option<crate::report::PublicReport>,
}

pub fn run_with(
    config: Config,
    source: &mut impl EventSource,
    clock: &mut impl Clock,
    cancelled: &AtomicBool,
) -> ResultSummary {
    run_observed(config, source, clock, cancelled, &mut |_| {})
}

/// Also hands over what a session has to know, while the monitor runs. Every scan
/// repeats what still holds, so a session that is cleared too early is flagged again;
/// the session ignores exact repeats. The last signal always says that nothing is
/// watched any more, and why, so that no session stays verified without a monitor.
pub fn run_observed(
    config: Config,
    source: &mut impl EventSource,
    clock: &mut impl Clock,
    cancelled: &AtomicBool,
    observe: &mut dyn FnMut(Signal),
) -> ResultSummary {
    run_watched(config, source, clock, cancelled, observe, &mut || {})
}

/// Like `run_observed`, and calls `watching` each time a first scan is accepted.
pub fn run_watched(
    config: Config,
    source: &mut impl EventSource,
    clock: &mut impl Clock,
    cancelled: &AtomicBool,
    observe: &mut dyn FnMut(Signal),
    watching: &mut dyn FnMut(),
) -> ResultSummary {
    static RUN: AtomicU64 = AtomicU64::new(1);
    let run = RunId(RUN.fetch_add(1, Ordering::Relaxed));
    let began = clock.now();
    let deadline = began.saturating_add(config.duration);
    let stopped = |at: Duration| at >= deadline || cancelled.load(Ordering::Relaxed);
    let mut summary = ResultSummary {
        generations: 0,
        rescans: 0,
        received: 0,
        too_short: 0,
        historical_gap: false,
        first_loss: None,
        last_error: None,
        health_at_stop: Health::Starting,
        cancelled: false,
        elapsed: Duration::ZERO,
        cleanup_ok: true,
        unavailable: false,
        failure_phase: None,
        latest_snapshot: None,
    };
    let mut restarts = 0;
    loop {
        let now = clock.now();
        if stopped(now) {
            break;
        }
        summary.generations += 1;
        let stream = StreamId {
            run,
            generation: SourceGeneration(summary.generations.into()),
        };
        let mut state = HealthReducer::new(stream, deadline);
        let mut error = None;
        let mut phase = FailurePhase::Subscription;
        let subscription = source.start();
        let ready_at = clock.now();
        if !stopped(ready_at) {
            match subscription {
                Ok(()) => {
                    state.apply(stream, ready_at, &RuntimeEvent::SourceReady);
                }
                Err(reason) => error = Some((ready_at, reason)),
            }
        }
        // The first capture must establish a live baseline before any poll or rescan.
        let mut next_rescan = None;
        // When the first scan came through. The restarts come back a minute after that.
        let mut watching_since = None;
        // Whether it had watched for a minute when the last operation began. The time that a
        // failing one blocks is no time of watching.
        let mut steady = false;
        while error.is_none() {
            let now = clock.now();
            if stopped(now) {
                break;
            }
            steady = watching_since.is_some_and(|since| now.saturating_sub(since) >= STEADY);
            if next_rescan.is_none_or(|due| now >= due) {
                if next_rescan.is_none() {
                    phase = FailurePhase::Baseline;
                } else {
                    phase = FailurePhase::Rescan;
                    summary.rescans += 1;
                }
                let snapshot = source.snapshot(cancelled);
                // Always consume the source's cached scan, including when the
                // synchronous capture crossed the observation boundary.
                let scan = source.take_scan();
                let captured_at = clock.now();
                if stopped(captured_at) {
                    // A failure as the run ends is still a loss. Stopping is not one.
                    if !cancelled.load(Ordering::Relaxed) {
                        error = snapshot.err().map(|reason| (captured_at, reason));
                    }
                    break;
                }
                for signal in scan.iter().flat_map(crate::watch::running_tools) {
                    observe(signal);
                }
                next_rescan = Some(captured_at.saturating_add(config.rescan));
                let event = match snapshot {
                    Ok(()) => {
                        if watching_since.is_none() {
                            watching();
                        }
                        watching_since.get_or_insert(captured_at);
                        RuntimeEvent::BaselineComplete
                    }
                    Err(reason) => {
                        error = Some((captured_at, reason));
                        RuntimeEvent::Loss(Loss::BaselineFailed)
                    }
                };
                state.apply(stream, captured_at, &event);
                if let Some(scan) = scan {
                    summary.latest_snapshot = Some(crate::report::project(&scan));
                }
                continue;
            }

            phase = FailurePhase::Observation;
            let poll = source.poll(Duration::from_millis(100).min(deadline.saturating_sub(now)));
            // Taken before the run can end below: the tool was found while this monitor
            // watched. Pressing Ctrl+C at that moment must not hide it.
            for signal in source.take_signals() {
                observe(signal);
            }
            let received_at = clock.now();
            if stopped(received_at) {
                if !cancelled.load(Ordering::Relaxed) {
                    error = poll.err().map(|reason| (received_at, reason));
                }
                break;
            }
            match poll {
                Ok(event) => {
                    summary.received += u64::from(event.is_some());
                    state.advance(received_at);
                }
                Err(reason) => {
                    error = Some((received_at, reason));
                    break;
                }
            }
            // Sources may return immediately. Bound idle/busy polling as well.
            clock.sleep(Duration::from_millis(10).min(deadline.saturating_sub(clock.now())));
        }
        let mut gap = false;
        if let Some((at, reason)) = error {
            if reason == SourceError::QueueOverflow {
                state.apply(stream, at, &RuntimeEvent::Loss(Loss::QueueOverflow));
            }
            state.apply(stream, at, &RuntimeEvent::SourceUnavailable(reason));
            summary.last_error = Some(reason);
            summary.failure_phase = Some(phase);
            gap = true;
        }
        summary.unavailable = error.is_some();
        summary.first_loss = summary.first_loss.or(state.first_loss());
        // Terminal status must not hide the health that the run had before it.
        summary.health_at_stop = state.active_health();
        // Stopping a source can take a while. The session hears of a loss before that.
        if gap {
            observe(Signal::MonitoringUnavailable);
        }
        state.cancel();
        if source.stop().is_err() {
            summary.cleanup_ok = false;
            gap = true;
        }
        summary.too_short += source.too_short();
        // A tool can start so late that its event comes only now.
        for signal in source.take_signals() {
            observe(signal);
        }
        // Inspect sticky status after the reader has joined. Do not count events
        // after the deadline.
        if let Some(loss) = source.transport_loss() {
            summary.first_loss.get_or_insert(loss);
            gap = true;
            if !matches!(summary.health_at_stop, Health::Unavailable(_)) {
                summary.health_at_stop = Health::Degraded(state.first_loss().unwrap_or(loss));
            }
        }
        if gap {
            summary.historical_gap = true;
            observe(Signal::MonitoringUnavailable);
        }
        if !summary.cleanup_ok {
            break;
        }
        if stopped(clock.now()) {
            break;
        }
        let Some((_, SourceError::Disconnected | SourceError::Failed | SourceError::QueueOverflow)) =
            error
        else {
            break;
        };
        if steady {
            restarts = 0;
        }
        if restarts == config.retries {
            break;
        }
        let backoff = Duration::from_millis(100u64 << restarts);
        restarts += 1;
        let until = clock.now().saturating_add(backoff).min(deadline);
        while clock.now() < until && !cancelled.load(Ordering::Relaxed) {
            clock.sleep(Duration::from_millis(20).min(until.saturating_sub(clock.now())));
        }
    }
    summary.cancelled = cancelled.load(Ordering::Relaxed);
    observe(if summary.cancelled {
        Signal::ParticipantStopped
    } else if clock.now() >= deadline {
        Signal::MonitoringEnded
    } else {
        Signal::MonitoringUnavailable
    });
    summary.elapsed = clock.now().saturating_sub(began);
    summary
}
