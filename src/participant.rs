//! The participant's side of one event: report the check, then watch the laptop and keep
//! the organizers informed until the run ends or the participant stops. The caller
//! supplies the connection. No command uses this module yet.

use crate::alert::participant_text;
use crate::audit::AuditedSession;
use crate::runtime::session::{run_observed, Config, RealtimeClock, ResultSummary};
use crate::runtime::source::EventSource;
use crate::session::{Outcome, Signal};
use crate::sync::{message, receive, SyncError};
use crate::watch;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const UNREACHABLE: &str = "The organizers cannot be reached. Monitoring continues, and your \
                           record stays on this laptop until they can.";
const REACHED: &str = "The organizers can be reached again.";
const UNSENT: &str = "Part of your record has not reached the organizers. Show them this laptop.";

/// Shows the participant one line.
pub type Tell<'a> = dyn FnMut(&str) + Send + 'a;

/// The way to the organizers, and to the person at the laptop.
pub struct Link<'a> {
    /// Sends one message and returns the reply, or nothing when the organizers cannot be
    /// reached. The connection must authenticate them.
    pub exchange: &'a mut (dyn FnMut(&str) -> Option<String> + Send),
    pub tell: &'a mut Tell<'a>,
    /// How often to send when nothing new happens. The organizers treat a laptop as
    /// silent after 30 seconds.
    pub every: Duration,
}

/// Runs until the monitor ends: by its duration, by `cancelled`, or because it cannot
/// watch any more. `check` is what `watch::preflight` returned just before.
pub fn run(
    session: &mut AuditedSession,
    check: Vec<Signal>,
    source: &mut impl EventSource,
    config: Config,
    link: Link,
    cancelled: &AtomicBool,
) -> ResultSummary {
    let Link {
        exchange,
        tell,
        every,
    } = link;
    // Selecting text in a console window can hold up whoever writes to it. A thread of its
    // own writes, so that this cannot hold up the reports.
    let (lines, shown) = mpsc::channel::<String>();
    let mut say = move |line: &str| drop(lines.send(line.to_owned()));
    for signal in check {
        record(session, signal, &mut say);
    }
    let (send, signals) = mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(move || shown.iter().for_each(|line| tell(&line)));
        // The monitor stays on this thread. A slow connection must not hold it up.
        scope.spawn(move || {
            let link = Link {
                exchange,
                tell: &mut say,
                every,
            };
            keep(session, signals, link);
        });
        let mut forward = move |signal| {
            let _ = send.send(signal);
        };
        let mut clock = RealtimeClock::default();
        let summary = run_observed(config, source, &mut clock, cancelled, &mut forward);
        // Closing the channel ends the other threads.
        drop(forward);
        summary
    })
}

/// Records what the monitor reports and talks to the organizers.
fn keep(session: &mut AuditedSession, signals: Receiver<Signal>, mut link: Link) {
    let mut reachable = true;
    let mut due = Instant::now();
    loop {
        match signals.recv_timeout(due.saturating_duration_since(Instant::now())) {
            // The organizers hear about anything new at once.
            Ok(signal) => {
                if record(session, signal, link.tell) {
                    due = Instant::now();
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if Instant::now() >= due {
            let changed = sync(session, &mut link, &mut reachable);
            due = Instant::now() + if changed { Duration::ZERO } else { link.every };
        }
    }
    // What the end of the monitor changed must still reach the organizers.
    for _ in 0..3 {
        sync(session, &mut link, &mut reachable);
        if reachable && session.pending().is_empty() {
            return;
        }
    }
    (link.tell)(UNSENT);
}

/// Saves one finding, tells the participant what they need to know, and says whether the
/// organizers have something new to hear.
fn record(session: &mut AuditedSession, signal: Signal, tell: &mut Tell) -> bool {
    let passed = matches!(signal, Signal::PreflightPassed { .. });
    let (revision, failed) = (session.session().revision(), session.failed());
    let alert = watch::observe(session, signal);
    let changed = session.session().revision() != revision;
    match alert {
        Some(alert) => tell(&alert),
        // A passed check is no alert, but the participant waits for its result.
        None if passed && changed => {
            if let Some(entry) = session.pending().last() {
                tell(&participant_text(&entry.transition));
            }
        }
        None => {}
    }
    changed || failed != session.failed()
}

/// One message to the organizers and their answer. Says whether the answer changed the
/// session.
fn sync(session: &mut AuditedSession, link: &mut Link, reachable: &mut bool) -> bool {
    let failed = session.failed();
    let answer = (link.exchange)(&message(session));
    let answer = answer.map(|reply| receive(session, &reply));
    // A reply that makes no sense is as good as none.
    let answered = !matches!(answer, None | Some(Err(SyncError::Rejected)));
    if answered != *reachable {
        *reachable = answered;
        (link.tell)(if answered { REACHED } else { UNREACHABLE });
    }
    let mut changed = false;
    // A decision that the laptop took is news for the participant.
    if let Some(Ok(Some(Outcome::Applied(change)))) = answer {
        (link.tell)(&participant_text(&change));
        changed = true;
    }
    if !failed && session.failed() {
        (link.tell)(&watch::unsaved(session));
        changed = true;
    }
    changed
}
