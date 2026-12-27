//! Bounded monitor lifecycle, scheduling and recovery independent of OS transport.
use super::reconcile::{BaselineReconciler, ReconcileLimits};
use super::source::EventSource;
use super::{
    Degradation, Health, Limits, Loss, Outcome, RunId, RuntimeEvent, SourceError, SourceGeneration,
    StreamId,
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
    pub records: usize,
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

fn reconciler(stream: StreamId, deadline: Duration) -> BaselineReconciler {
    BaselineReconciler::new(
        stream,
        Limits {
            deadline,
            max_receipts: 4096.try_into().expect("nonzero constant"),
        },
        ReconcileLimits {
            max_pending: 256.try_into().expect("nonzero constant"),
            max_instances: 512.try_into().expect("nonzero constant"),
            max_boot_id_bytes: 128.try_into().expect("nonzero constant"),
        },
    )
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
        records: 0,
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
        let mut state = reconciler(stream, deadline);
        let mut error = None;
        let mut phase = FailurePhase::Subscription;
        let subscription = source.start(deadline.saturating_sub(now));
        let ready_at = clock.now();
        if !stopped(ready_at) {
            match subscription {
                Ok(reporting) => {
                    let _ = state.receive(stream, ready_at, &RuntimeEvent::SourceReady(reporting));
                }
                Err(reason) => error = Some((ready_at, reason)),
            }
        }
        // The first capture must establish a live baseline before any poll or rescan.
        let mut next_rescan = None;
        let mut reported = false;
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
            let rescan = next_rescan.is_none_or(|due| now >= due);
            // A recorded loss reaches the session at once, and again at every rescan.
            if (rescan || !reported) && matches!(state.active_health(), Health::Degraded(_)) {
                reported = true;
                observe(Signal::MonitoringUnavailable);
            }
            if rescan {
                let baseline = next_rescan.is_none();
                if baseline {
                    phase = FailurePhase::Baseline;
                    if !matches!(state.begin_baseline(stream, now), Ok(Outcome::Applied)) {
                        error = Some((now, SourceError::Failed));
                        break;
                    }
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
                match snapshot {
                    Ok(instances) if baseline => {
                        if !matches!(
                            state.finish_baseline(stream, captured_at, &instances),
                            Ok(Outcome::Applied)
                        ) {
                            error = Some((captured_at, SourceError::Failed));
                            break;
                        }
                        watching_since = Some(captured_at);
                        watching();
                    }
                    Ok(instances) => {
                        // A rejected rescan retains the prior live records and
                        // the reconciler records the loss for this generation.
                        if !matches!(
                            state.reconcile_rescan(stream, captured_at, &instances),
                            Ok(Outcome::Applied)
                        ) {
                            continue;
                        }
                    }
                    Err(reason) => {
                        state.report_baseline_failure(stream, captured_at);
                        error = Some((captured_at, reason));
                    }
                }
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
                Ok(Some(event)) => {
                    summary.received = summary.received.saturating_add(1);
                    let _ = state.receive(stream, received_at, &RuntimeEvent::Process(event));
                }
                Ok(None) => state.advance(received_at),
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
                let _ = state.receive(stream, at, &RuntimeEvent::Loss(Loss::QueueOverflow));
            }
            let _ = state.receive(stream, at, &RuntimeEvent::SourceUnavailable(reason));
            summary.last_error = Some(reason);
            summary.failure_phase = Some(phase);
            gap = true;
        }
        summary.unavailable = error.is_some();
        summary.records = state.records().len();
        summary.first_loss = summary.first_loss.or(state.first_loss());
        // Terminal status must not hide accepted startup or reconciliation health.
        let health = state.active_health();
        summary.health_at_stop = health;
        if state.first_loss().is_some()
            || matches!(health, Health::Degraded(_) | Health::Unavailable(_))
        {
            gap = true;
        }
        // Stopping a source can take a while. The session hears of a loss before that.
        if gap {
            observe(Signal::MonitoringUnavailable);
        }
        state.cancel();
        if source.stop().is_err() {
            summary.cleanup_ok = false;
            gap = true;
        }
        // A tool can start so late that its event comes only now.
        for signal in source.take_signals() {
            observe(signal);
        }
        // Inspect sticky status after the reader has joined. Do not count events
        // after the deadline, or mistake unknown upstream loss for no local loss.
        if let Some(loss) = source.transport_loss() {
            summary.first_loss.get_or_insert(loss);
            gap = true;
            if !matches!(summary.health_at_stop, Health::Unavailable(_)) {
                summary.health_at_stop =
                    Health::Degraded(Degradation::Interrupted(state.first_loss().unwrap_or(loss)));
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
