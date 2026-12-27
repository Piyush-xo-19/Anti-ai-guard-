//! The participant's side of one event: report the check, then watch the laptop and keep
//! the organizers informed until the run ends or the participant stops. The caller
//! supplies the connection. No command uses this module yet.

use crate::alert::participant_text;
use crate::audit::AuditedSession;
use crate::model::ProcessInstance;
use crate::runtime::session::{run_observed, Config, RealtimeClock, ResultSummary};
use crate::runtime::source::EventSource;
use crate::runtime::{Loss, LossReporting, ProcessEvent, SourceError};
use crate::scan::ScanResult;
use crate::session::{Outcome, Signal};
use crate::sync::{message, receive, SyncError};
use crate::watch;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::Mutex;
use std::time::Duration;

const UNREACHABLE: &str = "The organizers cannot be reached. Monitoring continues, and your \
                           record stays on this laptop until they can.";
const REACHED: &str = "The organizers can be reached again.";
const UNSENT: &str = "Part of your record has not reached the organizers. Show them this laptop.";

/// Shows the participant one line.
pub type Tell<'a> = dyn FnMut(&str) + Send + 'a;

/// The way to the organizers, and to the person at the laptop. Both functions must return
/// within a bounded time, also when they fail: `run` waits for them before it ends.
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
    let session = &Mutex::new(session);
    // One waiting notice is enough: the next message carries everything new.
    let (notice, news) = mpsc::sync_channel(1);
    std::thread::scope(|scope| {
        scope.spawn(move || shown.iter().for_each(|line| tell(&line)));
        // A message can hang for many seconds. The monitor stays on this thread and records
        // what it finds, so that neither the watch nor an alert waits for that.
        let mut say_too = say.clone();
        scope.spawn(move || {
            let link = Link {
                exchange,
                tell: &mut say_too,
                every,
            };
            keep(session, news, link);
        });
        let scanned = notice.clone();
        let mut observe = move |signal| {
            if record(&mut session.lock().unwrap(), signal, &mut say) {
                let _ = notice.try_send(());
            }
        };
        let mut clock = RealtimeClock::default();
        let mut watched = Watched { source, scanned };
        let summary = run_observed(config, &mut watched, &mut clock, cancelled, &mut observe);
        // Closing its channels ends the other threads.
        drop(watched);
        drop(observe);
        summary
    })
}

/// Talks to the organizers until the monitor ends, and then sends them the rest.
fn keep(session: &Mutex<&mut AuditedSession>, news: Receiver<()>, mut link: Link) {
    let mut reachable = true;
    let mut wait = Duration::ZERO;
    // Nothing goes out before the watch has scanned once or has something to report, so that
    // no grant can reach a laptop that is not watched yet.
    let _ = news.recv();
    // The organizers hear about anything new at once.
    while news.recv_timeout(wait) != Err(RecvTimeoutError::Disconnected) {
        let more = sync(session, &mut link, &mut reachable);
        wait = if more { Duration::ZERO } else { link.every };
    }
    // What the end of the monitor changed must still reach the organizers. A long record
    // takes more than one message, so only those that achieve nothing count.
    let mut tries = 3;
    while tries > 0 {
        let more = sync(session, &mut link, &mut reachable);
        // `more` also covers a save that failed just now: the organizers must hear of it.
        if reachable && !more && session.lock().unwrap().pending().is_empty() {
            return;
        }
        tries -= i32::from(!more);
    }
    (link.tell)(UNSENT);
}

/// The event source, which also says when a scan of the watch is through.
struct Watched<'a, S> {
    source: &'a mut S,
    scanned: SyncSender<()>,
}

impl<S: EventSource> EventSource for Watched<'_, S> {
    fn start(&mut self, remaining: Duration) -> Result<LossReporting, SourceError> {
        self.source.start(remaining)
    }
    fn poll(&mut self, wait: Duration) -> Result<Option<ProcessEvent>, SourceError> {
        self.source.poll(wait)
    }
    fn take_signals(&mut self) -> Vec<Signal> {
        self.source.take_signals()
    }
    fn snapshot(&mut self, cancelled: &AtomicBool) -> Result<Vec<ProcessInstance>, SourceError> {
        let scanned = self.source.snapshot(cancelled);
        if scanned.is_ok() {
            let _ = self.scanned.try_send(());
        }
        scanned
    }
    fn take_scan(&mut self) -> Option<ScanResult> {
        self.source.take_scan()
    }
    fn stop(&mut self) -> Result<(), SourceError> {
        self.source.stop()
    }
    fn transport_loss(&self) -> Option<Loss> {
        self.source.transport_loss()
    }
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

/// One message to the organizers and their answer. The session stays free while it is on its
/// way. Says whether another one should follow at once: the answer changed the session, or
/// the message held only the first part of what is unsent.
fn sync(session: &Mutex<&mut AuditedSession>, link: &mut Link, reachable: &mut bool) -> bool {
    let oldest = |session: &AuditedSession| Some(session.pending().first()?.transition.revision);
    let (text, before) = {
        let session = session.lock().unwrap();
        (message(&session), oldest(&session))
    };
    let answer = (link.exchange)(&text);
    let mut session = session.lock().unwrap();
    let failed = session.failed();
    let answer = answer.map(|reply| receive(&mut session, &reply));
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
        (link.tell)(&watch::unsaved(&session));
        changed = true;
    }
    let left = oldest(&session);
    changed || (left.is_some() && left != before)
}
