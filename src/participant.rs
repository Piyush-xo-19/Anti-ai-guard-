//! The participant's side of one event: report the check, then watch the laptop and keep
//! the organizers informed until the run ends or the participant stops. The caller
//! supplies the connection.

use crate::alert::participant_text;
use crate::audit::AuditedSession;
use crate::runtime::session::{run_watched, Config, RealtimeClock, ResultSummary};
use crate::runtime::source::EventSource;
use crate::session::{Outcome, Signal};
use crate::sync::{message, receive, SyncError};
use crate::watch;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::Mutex;
use std::time::Duration;

const UNREACHABLE: &str = "The organizers cannot be reached. Monitoring continues, and your \
                           record stays on this laptop until they can.";
const REACHED: &str = "The organizers can be reached again.";
const UNSENT: &str = "Part of your record has not reached the organizers. Show them this laptop.";

type Exchange<'a> = dyn FnMut(&str) -> Option<String> + Send + 'a;
/// Takes one line for the participant, and whether it is an alert.
type Say<'a> = dyn FnMut(&str, bool) + 'a;

/// The way to the organizers, and to the person at the laptop. All functions must return
/// within a bounded time, also when they fail: `run` waits for them before it ends.
pub struct Link<'a> {
    /// Sends one message and returns the reply, or nothing when the organizers cannot be
    /// reached. The connection must authenticate them.
    pub exchange: &'a mut Exchange<'a>,
    /// Writes one line, also each alert.
    pub tell: &'a mut (dyn FnMut(&str) + Send),
    /// Shows an alert in front of the other windows.
    pub alert: &'a mut (dyn FnMut(&str) + Send),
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
        alert,
        every,
    } = link;
    // Selecting text in a console window can hold up whoever writes to it. A thread of its
    // own writes, so that this holds up neither the reports nor an alert in front.
    let (lines, written) = mpsc::channel::<String>();
    let (alerts, shown) = mpsc::channel::<String>();
    let mut say = move |line: &str, is_alert| {
        if is_alert {
            let _ = alerts.send(line.to_owned());
        }
        let _ = lines.send(line.to_owned());
    };
    for signal in check {
        record(session, signal, &mut say);
    }
    let session = &Mutex::new(session);
    // One waiting notice is enough: the next message carries everything new.
    let (notice, news) = mpsc::sync_channel(1);
    std::thread::scope(|scope| {
        scope.spawn(move || written.iter().for_each(|line| tell(&line)));
        scope.spawn(move || shown.iter().for_each(|line| alert(&line)));
        // A message can hang for many seconds. The monitor stays on this thread and records
        // what it finds, so that neither the watch nor an alert waits for that.
        let mut say_too = say.clone();
        scope.spawn(move || keep(session, news, exchange, &mut say_too, every));
        let mut first_scan = Some(notice.clone());
        let mut observe = move |signal| {
            if record(&mut session.lock().unwrap(), signal, &mut say) {
                let _ = notice.try_send(());
            }
        };
        let mut clock = RealtimeClock::default();
        let mut watching = move || {
            if let Some(first) = first_scan.take() {
                let _ = first.try_send(());
            }
        };
        let summary = run_watched(
            config,
            source,
            &mut clock,
            cancelled,
            &mut observe,
            &mut watching,
        );
        // Closing its channels ends the other threads.
        drop(watching);
        drop(observe);
        summary
    })
}

/// Talks to the organizers until the monitor ends, and then sends them the rest.
fn keep(
    session: &Mutex<&mut AuditedSession>,
    news: Receiver<()>,
    exchange: &mut Exchange,
    say: &mut Say,
    every: Duration,
) {
    let mut reachable = true;
    let mut wait = Duration::ZERO;
    // Nothing goes out before a first scan is accepted or there is something to report, so that
    // no grant can reach a laptop that is not watched yet.
    let _ = news.recv();
    // The organizers hear about anything new at once.
    while news.recv_timeout(wait) != Err(RecvTimeoutError::Disconnected) {
        let more = sync(session, exchange, say, &mut reachable);
        wait = if more { Duration::ZERO } else { every };
    }
    // What the end of the monitor changed must still reach the organizers. A long record
    // takes more than one message, so only those that achieve nothing count.
    let mut tries = 3;
    // A network that is just coming back needs a moment.
    let mut pause = every / 2;
    loop {
        let more = sync(session, exchange, say, &mut reachable);
        // `more` also covers a save that failed just now: the organizers must hear of it.
        if reachable && !more && session.lock().unwrap().pending().is_empty() {
            return;
        }
        if !more {
            tries -= 1;
            if tries == 0 {
                break;
            }
            std::thread::sleep(pause);
            pause *= 2;
        }
    }
    say(UNSENT, false);
}

/// Saves one finding, tells the participant what they need to know, and says whether the
/// organizers have something new to hear.
fn record(session: &mut AuditedSession, signal: Signal, say: &mut Say) -> bool {
    let passed = matches!(signal, Signal::PreflightPassed { .. });
    let (revision, failed) = (session.session().revision(), session.failed());
    let alert = watch::observe(session, signal);
    let changed = session.session().revision() != revision;
    match alert {
        Some(alert) => say(&alert, true),
        // A passed check is no alert, but the participant waits for its result.
        None if passed && changed => {
            if let Some(entry) = session.pending().last() {
                say(&participant_text(&entry.transition), false);
            }
        }
        None => {}
    }
    changed || failed != session.failed()
}

/// One message to the organizers and their answer. The session stays free while it is on its
/// way. Says whether another one should follow at once: the answer changed the session, or
/// the message held only the first part of what is unsent.
fn sync(
    session: &Mutex<&mut AuditedSession>,
    exchange: &mut Exchange,
    say: &mut Say,
    reachable: &mut bool,
) -> bool {
    let oldest = |session: &AuditedSession| Some(session.pending().first()?.transition.revision);
    let (text, before) = {
        let session = session.lock().unwrap();
        (message(&session), oldest(&session))
    };
    let answer = exchange(&text);
    let mut session = session.lock().unwrap();
    let failed = session.failed();
    let answer = answer.map(|reply| receive(&mut session, &reply));
    // A reply that makes no sense is as good as none.
    let answered = !matches!(answer, None | Some(Err(SyncError::Rejected)));
    if answered != *reachable {
        *reachable = answered;
        say(if answered { REACHED } else { UNREACHABLE }, false);
    }
    let mut changed = false;
    // A decision that the laptop took is news for the participant.
    if let Some(Ok(Some(Outcome::Applied(change)))) = answer {
        say(&participant_text(&change), false);
        changed = true;
    }
    if !failed && session.failed() {
        say(&watch::unsaved(&session), true);
        changed = true;
    }
    let left = oldest(&session);
    changed || (left.is_some() && left != before)
}
