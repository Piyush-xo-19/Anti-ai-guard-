//! The organizers' screen: a web page that only this computer can open. Whoever needs someone
//! comes first and in full, and everyone else takes one line. It offers only the decisions
//! that a laptop would accept. The page has no scripts.

use crate::audit::{cause_name, clock_ms};
use crate::organizer::{
    decision_from_name, now_ms, own_catalog, ChangeView, Organizer, OrganizerError, SessionView,
};
use crate::session::{Cause, OrganizerDecision, SessionStatus};
use ring::rand::{SecureRandom, SystemRandom};
use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_HEAD_BYTES: usize = 8 * 1024;
const MAX_BODY_BYTES: usize = 4 * 1024;
const MAX_OPEN: usize = 16;
/// How long one request may take to arrive, however slowly it comes.
const PATIENCE: Duration = Duration::from_secs(5);
/// The rows shown for each participant, newest first, and every older alert. The database
/// keeps every change.
const SHOWN_ROWS: usize = 20;
/// shortcut: this many changes and this many alerts are read, and a row counts only those,
/// so that one laptop with a long history cannot slow the page down. Raise it if one tool
/// gets near.
const READ_CHANGES: i64 = 1000;
const DECISIONS: [(OrganizerDecision, &str); 3] = [
    (OrganizerDecision::GrantVerification, "Grant verification"),
    (OrganizerDecision::OpenReview, "Open a review"),
    (OrganizerDecision::Reinstate, "Reinstate"),
];
/// A page shows its own text and nothing else.
const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'";
const START: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>Anti-AI Guard: organizer</title><style>\
body{font-family:system-ui,sans-serif;max-width:60rem;margin:0 auto;padding:1rem;color:#111;background:#fff}\
section{border:1px solid #bbb;border-radius:6px;padding:0 1rem 1rem;margin:1rem 0}\
section.attention{border:2px solid #b00020}.warn{color:#b00020}\
h2 small{font-weight:normal;color:#555}\
form{display:inline-block;margin:0 .5rem .5rem 0}table{border-collapse:collapse;width:100%}\
td,th{border-top:1px solid #ddd;padding:.25rem .5rem;text-align:left}tr.alert{background:#fdecee}\
td form,td p{margin:0}.seats small{display:none}\
</style>";

/// A new secret for the screen's address.
pub fn new_key() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| io::Error::other("no random numbers"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Serves the screen until the program is stopped. Refuses a listener that another
/// computer could reach.
pub fn serve(
    listener: TcpListener,
    organizer: Arc<Mutex<Organizer>>,
    key: String,
) -> io::Result<()> {
    let address = listener.local_addr()?;
    if !address.ip().is_loopback() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // Each connection holds a copy until it ends, however it ends.
    let open = Arc::new(());
    let key = Arc::new(key);
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            // The computer is short of something. Asking again at once would not help.
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        // Browsers open spare connections, so each gets its own thread, up to a limit.
        if Arc::strong_count(&open) > MAX_OPEN {
            continue;
        }
        let (organizer, key, open) = (organizer.clone(), key.clone(), open.clone());
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = connection(stream, &organizer, &key, address.port());
            drop(open);
        });
    }
    Ok(())
}

fn connection(
    mut stream: TcpStream,
    organizer: &Mutex<Organizer>,
    key: &str,
    port: u16,
) -> io::Result<()> {
    stream.set_write_timeout(Some(PATIENCE))?;
    let request = read_request(&mut stream, PATIENCE)?;
    let answer = match organizer.lock() {
        Ok(mut organizer) => respond(&mut organizer, &request, key, port, now_ms()),
        Err(_) => error("500 Internal Server Error"),
    };
    stream.write_all(answer.as_bytes())
}

/// One request with its body, both of bounded size.
fn read_request(stream: &mut TcpStream, patience: Duration) -> io::Result<String> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let began = Instant::now();
    let mut request = Vec::new();
    let mut buffer = [0; 1024];
    loop {
        if let Some(at) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&request[..at]);
            let length = header(&head, "content-length").unwrap_or("0");
            let length: usize = length.parse().map_err(|_| invalid())?;
            if length > MAX_BODY_BYTES {
                return Err(invalid());
            }
            if let Some(whole) = request.get(..at + 4 + length) {
                return Ok(String::from_utf8_lossy(whole).into_owned());
            }
        } else if request.len() > MAX_HEAD_BYTES {
            return Err(invalid());
        }
        // With no time left, this is an error too.
        stream.set_read_timeout(Some(patience.saturating_sub(began.elapsed())))?;
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        request.extend_from_slice(&buffer[..read]);
    }
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.split("\r\n").skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then_some(value.trim())
    })
}

/// What the address of every page of the screen has in it.
#[derive(Clone, Copy)]
struct Address<'a> {
    key: &'a str,
    /// The page does not reload by itself. Otherwise someone with a keyboard or a screen
    /// reader would have to start at its top again every five seconds.
    still: bool,
}

impl Address<'_> {
    /// The page with everyone, or with one participant only.
    fn of(self, laptop: Option<&str>) -> String {
        let mut address = format!("/?key={}", self.key);
        if let Some(laptop) = laptop {
            address += "&laptop=";
            for byte in laptop.bytes() {
                let _ = match byte {
                    b'-' | b'0'..=b'9' | b'a'..=b'z' => write!(address, "{}", byte as char),
                    byte => write!(address, "%{byte:02x}"),
                };
            }
        }
        if self.still {
            address += "&still=yes";
        }
        address
    }
}

/// The answer to one request. Everything that a stranger could send is refused here.
pub fn respond(
    organizer: &mut Organizer,
    request: &str,
    key: &str,
    port: u16,
    now_ms: u64,
) -> String {
    let (head, body) = request.split_once("\r\n\r\n").unwrap_or((request, ""));
    // A web site can point its own name at this computer. It must not get in.
    let host = header(head, "host").unwrap_or_default();
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return error("403 Forbidden");
    }
    let mut first = head.split("\r\n").next().unwrap_or_default().split(' ');
    let method = first.next().unwrap_or_default();
    let target = first.next().unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let form = match (method, path) {
        ("GET", "/") => query,
        ("POST", "/decide") => body,
        _ => return error("404 Not Found"),
    };
    // Without the key, no other page in the browser can read or decide anything.
    if field(form, "key").as_deref() != Some(key) {
        return error("403 Forbidden");
    }
    let still = field(form, "still").is_some();
    let address = Address { key, still };
    if method == "POST" {
        return decide(organizer, form, address, now_ms);
    }
    let (laptop, stale) = (field(form, "laptop"), field(form, "note").is_some());
    match page(organizer, address, laptop.as_deref(), now_ms, stale) {
        Ok(Some(page)) => answer("200 OK", "", &page),
        Ok(None) => error("404 Not Found"),
        Err(_) => error("500 Internal Server Error"),
    }
}

fn decide(organizer: &mut Organizer, form: &str, address: Address, now_ms: u64) -> String {
    let session = field(form, "session");
    let seen = field(form, "seen").and_then(|text| text.parse().ok());
    let decision = field(form, "decision").and_then(|name| decision_from_name(&name));
    let (Some(session), Some(seen), Some(decision)) = (session, seen, decision) else {
        return error("400 Bad Request");
    };
    // The list moves when it reloads, so a click can land beside the button that was meant.
    if field(form, "sure").is_none() {
        let Ok(sessions) = organizer.sessions(now_ms) else {
            return error("500 Internal Server Error");
        };
        let Some(view) = sessions.iter().find(|view| view.id == session) else {
            return error("400 Bad Request");
        };
        let page = format!(
            "{START}</head><body><h1>Is this the right participant?</h1><h2>{}</h2>{} \
             <a href=\"{}\">Back, decide nothing</a></body></html>",
            name(view),
            button(address, &session, seen, decision, true),
            escape(&address.of(None))
        );
        return answer("200 OK", "", &page);
    }
    let note = match organizer.decide(&session, seen, decision, now_ms) {
        Ok(()) => "",
        Err(OrganizerError::NotAllowed) => "&note=stale",
        Err(_) => return error("500 Internal Server Error"),
    };
    answer(
        "303 See Other",
        &format!("Location: {}{note}\r\n", address.of(None)),
        "",
    )
}

/// The button for a decision. The first press only asks whether they are `sure`.
fn button(
    address: Address,
    id: &str,
    seen: u64,
    decision: OrganizerDecision,
    sure: bool,
) -> String {
    let label = DECISIONS.iter().find(|(known, _)| *known == decision);
    let mut more = String::new();
    for (name, set) in [("sure", sure), ("still", address.still)] {
        if set {
            more += &format!("<input type=\"hidden\" name=\"{name}\" value=\"yes\">");
        }
    }
    format!(
        "<form method=\"post\" action=\"/decide\">\
         <input type=\"hidden\" name=\"key\" value=\"{}\">\
         <input type=\"hidden\" name=\"session\" value=\"{}\">\
         <input type=\"hidden\" name=\"seen\" value=\"{seen}\">{more}\
         <button name=\"decision\" value=\"{}\">{}</button></form>",
        escape(address.key),
        escape(id),
        cause_name(&Cause::Decision(decision)),
        label.map_or("", |(_, label)| label)
    )
}

/// One field of a query or form, decoded.
fn field(form: &str, name: &str) -> Option<String> {
    let value = form.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == name).then_some(value)
    })?;
    let mut bytes = value.bytes();
    let mut decoded = Vec::new();
    while let Some(byte) = bytes.next() {
        decoded.push(match byte {
            b'+' => b' ',
            b'%' => {
                let hex = [bytes.next()?, bytes.next()?];
                u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?
            }
            byte => byte,
        });
    }
    String::from_utf8(decoded).ok()
}

fn answer(status: &str, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\n{headers}Content-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nCache-Control: no-store\r\n\
         Content-Security-Policy: {POLICY}; form-action 'self'; frame-ancestors 'none'\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

fn error(status: &str) -> String {
    answer(status, "", status)
}

/// Whether an organizer should look at this participant.
fn needs_attention(session: &SessionView) -> bool {
    has_problem(session) || session.unanswered
}

/// Whether the status or the record itself is a reason to look.
fn has_problem(session: &SessionView) -> bool {
    is_flagged(session) || troubles(session).next().is_some()
}

fn is_flagged(session: &SessionView) -> bool {
    use SessionStatus::*;
    matches!(
        session.status,
        Some(ActionRequired | Suspended | UnderReview)
    )
}

/// The reasons to look that are not in the status, in a few words each.
fn troubles(session: &SessionView) -> impl Iterator<Item = &'static str> {
    let away = session.status == Some(SessionStatus::Verified) && session.silent;
    let unsaved = session.log_failed || session.failed_before;
    [
        (away, "No message for 30 seconds or more"),
        (unsaved, "The laptop could not save a change"),
        (
            session.log_lost,
            "The laptop's log is behind what it sent before",
        ),
        (session.gap, "Some changes never arrived"),
        (
            session.altered,
            "The laptop contradicts what it sent before",
        ),
    ]
    .into_iter()
    .filter_map(|(found, trouble)| found.then_some(trouble))
}

/// What the organizers' terminal has to say since the last call: a line for each new reason
/// to look at a laptop. `told` holds the reasons of that call, so that each is said once for
/// as long as it lasts.
pub fn news(
    organizer: &Organizer,
    now_ms: u64,
    told: &mut Vec<(String, i64)>,
) -> Result<Vec<String>, OrganizerError> {
    let before = std::mem::replace(told, reasons(organizer, now_ms)?);
    let new = told.iter().filter(|reason| !before.contains(reason));
    Ok(new.map(|(line, _)| line.clone()).collect())
}

/// Every reason to look at a laptop now, for the same laptops as on the page. The number tells
/// an alert from an earlier one with the same words, which a decision has settled.
fn reasons(organizer: &Organizer, now_ms: u64) -> Result<Vec<(String, i64)>, OrganizerError> {
    let mut lines = Vec::new();
    for session in organizer.sessions(now_ms)? {
        let mut why = Vec::new();
        if is_flagged(&session) || session.unanswered {
            for (cause, tool, place) in organizer.open_alerts(&session.id)? {
                let tool = tool.unwrap_or_default();
                // A laptop can claim any text, and a terminal obeys control characters.
                let tool = tool.chars().filter(char::is_ascii_graphic).take(60);
                let what = words(&cause) + ", " + &tool.collect::<String>();
                why.push((what.trim_end_matches(", ").to_owned(), place));
            }
            if why.is_empty() {
                // The change behind the status is still on its way, or it was not saved.
                why.push((status_words(&session), 0));
            }
        }
        why.extend(troubles(&session).map(|trouble| (trouble.to_owned(), 0)));
        let place = match session.seat {
            Some(seat) => format!("Seat {seat} ({})", session.id),
            None => session.id,
        };
        let line = |(why, number)| (format!("{place}: {why}"), number);
        lines.extend(why.into_iter().map(line));
    }
    Ok(lines)
}

fn status_words(session: &SessionView) -> String {
    match session.status {
        None => "No message yet".into(),
        Some(status) => words(&format!("{status:?}")),
    }
}

/// The page with everyone, or with only the participant named. None if nobody has that name.
fn page(
    organizer: &Organizer,
    address: Address,
    laptop: Option<&str>,
    now_ms: u64,
    stale: bool,
) -> Result<Option<String>, OrganizerError> {
    let sessions = organizer.sessions(now_ms)?;
    let attention = sessions.iter().filter(|s| needs_attention(s)).count();
    let mut page = String::from(START);
    if attention > 0 {
        // For organizers who have another tab in front.
        page = page.replacen("<title>", &format!("<title>({attention}) "), 1);
    }
    let (reloads, other) = if address.still {
        (
            "<strong class=\"warn\">does not reload by itself</strong>",
            "Reload every 5 seconds",
        )
    } else {
        // Reload the plain address, so that a note does not stay.
        let plain = escape(&address.of(laptop));
        page += &format!("<meta http-equiv=\"refresh\" content=\"5;url={plain}\">");
        ("reloads every 5 seconds", "Stop reloading")
    };
    let changed = Address {
        still: !address.still,
        ..address
    };
    let _ = write!(
        page,
        "</head><body><h1>Anti-AI Guard: organizer</h1><p>Participants: {}. Needing attention: \
         {attention}. This page {reloads}. <a href=\"{}\">{other}</a></p>",
        sessions.len(),
        escape(&changed.of(laptop))
    );
    if stale {
        page += "<p class=\"warn\">That decision no longer fitted. Look at the current state \
                 and decide again.</p>";
    }
    if let Some(laptop) = laptop {
        let Some(session) = sessions.iter().find(|session| session.id == laptop) else {
            return Ok(None);
        };
        let everyone = escape(&address.of(None));
        page += &format!("<p><a href=\"{everyone}\">All participants</a></p>");
        participant(&mut page, organizer, session, Some(address))?;
    } else {
        everyone(&mut page, organizer, sessions, address)?;
    }
    page += "</body></html>";
    Ok(Some(page))
}

/// What happened at an event that is over, as a page for a file: everyone in the order of the
/// seats, with every change and decision, and without anything to press.
pub fn summary(organizer: &Organizer) -> Result<String, OrganizerError> {
    // Long after the last message, so that a log that stayed behind counts as lost.
    let sessions = organizer.sessions(u32::MAX.into())?;
    let (mut sections, mut alerts, mut unheard) = (String::new(), vec![], vec![]);
    for session in &sessions {
        if session.status.is_none() {
            unheard.push(name(session));
            continue;
        }
        let newest = organizer.newest_changes(&session.id, 1)?;
        if newest.iter().any(|change| change.alert) {
            alerts.push(name(session));
        }
        participant(&mut sections, organizer, session, None)?;
    }
    let list = |names: &[String]| match names {
        [] => "none".to_owned(),
        names => names.join(", "),
    };
    Ok(format!(
        "{}<meta http-equiv=\"Content-Security-Policy\" content=\"{POLICY}\"></head><body>\
         <h1>Anti-AI Guard: event</h1>\
         <p>Made on {} by version {} of the program. Join files: {}.</p>\
         <p>With an alert: {}.</p><p>Never reported: {}.</p>{sections}</body></html>",
        START.replacen("organizer", "event", 1),
        organizer.date(clock_ms())?,
        crate::VERSION,
        sessions.len(),
        list(&alerts),
        list(&unheard)
    ))
}

/// Whoever needs someone, in full. Then everyone else, in one line each.
fn everyone(
    page: &mut String,
    organizer: &Organizer,
    mut sessions: Vec<SessionView>,
    address: Address,
) -> Result<(), OrganizerError> {
    // Someone who left with an open alert must not hide those who need a person now. Laptops
    // that were away come before the others. Otherwise the order of the seats stays.
    sessions.sort_by_key(|s| (!has_problem(s), !s.unanswered, s.silent_ms == 0));
    let (mut waiting, mut verified, mut unheard) = (vec![], vec![], vec![]);
    for session in &sessions {
        match session.status {
            _ if needs_attention(session) => participant(page, organizer, session, Some(address))?,
            Some(SessionStatus::Verified) => verified.push(session),
            Some(_) => waiting.push(session),
            None => unheard.push(link(address, session)),
        }
    }
    // First those who can be verified now. Once it is decided, the next one is on top.
    waiting.sort_by_cached_key(|session| {
        let grant = OrganizerDecision::GrantVerification;
        session.waiting == Some(grant) || !organizer.fits(session, grant)
    });
    lines(page, organizer, "Not verified", &waiting, address)?;
    lines(page, organizer, "Verified", &verified, address)?;
    if !unheard.is_empty() {
        let (count, links) = (unheard.len(), unheard.join(", "));
        *page += &format!("<h2>No message yet: {count}</h2><p class=\"seats\">{links}</p>");
    }
    Ok(())
}

/// How the organizers find a participant: by the seat, if there is one. The ID is also in the
/// window of the laptop, so that they can compare it there.
fn name(session: &SessionView) -> String {
    let id = escape(&session.id);
    match session.seat {
        Some(seat) => format!("Seat {seat} <small>{id}</small>"),
        None => id,
    }
}

/// The name, which opens everything that is known about this participant.
fn link(address: Address, session: &SessionView) -> String {
    let address = escape(&address.of(Some(&session.id)));
    format!("<a href=\"{address}\">{}</a>", name(session))
}

/// A table with one line for each of these participants: the newest change, and what can be
/// decided.
fn lines(
    page: &mut String,
    organizer: &Organizer,
    title: &str,
    sessions: &[&SessionView],
    address: Address,
) -> Result<(), OrganizerError> {
    if sessions.is_empty() {
        return Ok(());
    }
    let zone = organizer.time_zone()?;
    let _ = write!(
        page,
        "<h2>{title}: {}</h2><table><tr><th>Participant</th><th>Time (laptop's clock)</th>\
         <th>What happened</th><th>Tool</th><th>Decision</th></tr>",
        sessions.len()
    );
    for session in sessions {
        // The newest change, and the newest alert if there ever was one.
        let changes = organizer.newest_changes(&session.id, 1)?;
        let (at, cause, tool) = changes.first().map_or(Default::default(), |change| {
            (time(change.at_ms, zone), words(&change.cause), tool(change))
        });
        let mut notes = warnings(session, true);
        if changes.iter().any(|change| change.alert) {
            notes.push("There was an alert before.".into());
        }
        let notes = notes
            .iter()
            .map(|note| format!("<p class=\"warn\">{note}</p>"));
        let _ = write!(
            page,
            "<tr><th scope=\"row\">{}</th><td>{at}</td><td>{}{}</td><td>{}</td><td>{}</td></tr>",
            link(address, session),
            escape(&cause),
            notes.collect::<String>(),
            escape(&tool),
            buttons(organizer, session, address)
        );
    }
    *page += "</table>";
    Ok(())
}

/// What an organizer has to know besides the status, during the event or after it.
fn warnings(session: &SessionView, live: bool) -> Vec<String> {
    let other_catalog = session.catalog_version.as_deref();
    let other_catalog = other_catalog.is_some_and(|version| Some(version) != own_catalog());
    let mut warnings = Vec::new();
    for (shown, warning) in [
        (
            !live && session.status == Some(SessionStatus::Verified),
            "The end of monitoring was never reported.",
        ),
        (
            !session.current && !session.silent && session.status.is_some(),
            "No message yet since this program was started again.",
        ),
        (
            live && session.silent && session.status.is_some(),
            "No message for 30 seconds or more, so this status may no longer be true.",
        ),
        (
            session.unanswered && session.waiting.is_none(),
            "An alert is still waiting for a decision.",
        ),
        (
            session.log_failed || session.failed_before,
            "The laptop could not save a change.",
        ),
        (
            session.log_lost,
            "The laptop's log is behind what it sent before. Do not trust the status. No \
             decision is possible until the participant goes on with the log file that they \
             used before. If that file is gone, enroll them again.",
        ),
        (session.gap, "Some changes never arrived."),
        (
            session.altered,
            "The laptop contradicts what it sent before, or claims a status that no organizer \
             gave it.",
        ),
        (other_catalog, "The laptop uses another list of AI tools."),
    ] {
        if shown {
            warnings.push(warning.to_owned());
        }
    }
    if session.silent_ms > 0 {
        let (number, unit) = match session.silent_ms / 1000 {
            seconds @ ..120 => (seconds, "seconds"),
            seconds => (seconds / 60, "minutes"),
        };
        warnings.push(format!(
            "The laptop was silent for {number} {unit} in total while it was verified."
        ));
    }
    warnings
}

/// The decisions that the laptop would take now, and the one that is on its way.
fn buttons(organizer: &Organizer, session: &SessionView, address: Address) -> String {
    let mut buttons = String::new();
    for (decision, label) in DECISIONS {
        if session.waiting == Some(decision) {
            buttons += &format!("<p>Sent until the laptop takes it: {label}.</p>");
        } else if organizer.fits(session, decision) {
            buttons += &button(address, &session.id, session.stored, decision, false);
        }
    }
    buttons
}

/// Everything that is known about one participant. Without an address it is for the summary:
/// every change, with its date, and nothing to press.
fn participant(
    page: &mut String,
    organizer: &Organizer,
    session: &SessionView,
    address: Option<Address>,
) -> Result<(), OrganizerError> {
    let zone = organizer.time_zone()?;
    let time = |at_ms| match address {
        Some(_) => Ok(time(at_ms, zone)),
        None => organizer.date(at_ms),
    };
    let class = if needs_attention(session) {
        " class=\"attention\""
    } else {
        ""
    };
    let status = status_words(session);
    let reporting = match address {
        None => "",
        Some(_) if session.current => " (reporting)",
        Some(_) => " (silent)",
    };
    let _ = write!(
        page,
        "<section{class}><h2>{}</h2><p><strong>{status}</strong>{reporting}</p>",
        name(session)
    );
    for warning in warnings(session, address.is_some()) {
        *page += &format!("<p class=\"warn\">{warning}</p>");
    }
    if let Some(address) = address {
        *page += &buttons(organizer, session, address);
    }
    let decisions = organizer.decisions(&session.id)?;
    if !decisions.is_empty() {
        let decisions = decisions
            .iter()
            .map(|made| Ok(format!("{} {}", time(made.at_ms)?, words(&made.action))))
            .collect::<Result<Vec<_>, OrganizerError>>()?;
        let _ = write!(
            page,
            "<p>Decisions (the organizers' clock): {}. The table shows which ones the \
             laptop took.</p>",
            escape(&decisions.join(", "))
        );
    }
    let read = address.map_or(i64::MAX, |_| READ_CHANGES);
    let changes = organizer.newest_changes(&session.id, read)?;
    if changes.iter().filter(|change| change.alert).count() as i64 >= read {
        let _ = write!(
            page,
            "<p class=\"warn\">Only the newest {READ_CHANGES} alerts are shown. The event's \
             file holds all of them.</p>"
        );
    }
    if !changes.is_empty() {
        *page += "<table><tr><th>Time (laptop's clock)</th><th>Status</th><th>What happened</th>\
                  <th>Tool</th></tr>";
        // One app can be many processes. Only the first is an alert, and the others must
        // not push it off the page.
        let same = |a: &ChangeView, b: &ChangeView| {
            (&a.status, &a.cause, &a.tool_id, &a.installed)
                == (&b.status, &b.cause, &b.tool_id, &b.installed)
        };
        for (place, changes) in changes.chunk_by(same).enumerate() {
            let alert = changes.iter().any(|change| change.alert);
            if address.is_some() && place >= SHOWN_ROWS && !alert {
                continue;
            }
            let (change, first) = (&changes[0], &changes[changes.len() - 1]);
            let class = if alert { " class=\"alert\"" } else { "" };
            let (mut at, last) = (time(first.at_ms)?, time(change.at_ms)?);
            if at != last {
                at = format!("{at} to {last}");
            }
            let mut what = words(&change.cause);
            if changes.len() > 1 {
                // Ten processes are usually one app, and not ten uses of it.
                let counted = if change.tool_id.is_some() {
                    "processes"
                } else {
                    "times"
                };
                what = format!("{what} ({} {counted})", changes.len());
            }
            let _ = write!(
                page,
                "<tr{class}><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                at,
                escape(&words(&change.status)),
                escape(&what),
                escape(&tool(change))
            );
        }
        *page += "</table>";
    }
    *page += "</section>";
    Ok(())
}

/// The tool behind a change. Installed tools are information, not an alert.
fn tool(change: &ChangeView) -> String {
    let installed = change.installed.as_deref();
    let installed: Vec<String> = installed
        .and_then(|list| serde_json::from_str(list).ok())
        .unwrap_or_default();
    if installed.is_empty() {
        return change.tool_id.clone().unwrap_or_default();
    }
    format!("Installed: {}", installed.join(", "))
}

/// The time of day, `zone` seconds ahead of UTC.
fn time(at_ms: u64, zone: i64) -> String {
    let seconds = (at_ms as i64 / 1000 + zone).rem_euclid(86_400);
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours:02}:{minutes:02}:{:02}", seconds % 60)
}

/// `ActionRequired` as "Action required".
fn words(name: &str) -> String {
    let mut words = String::new();
    for letter in name.chars() {
        if letter.is_ascii_uppercase() && !words.is_empty() {
            words.push(' ');
            words.push(letter.to_ascii_lowercase());
        } else {
            words.push(letter);
        }
    }
    words
}

/// Text from a laptop must never become part of the page's markup.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => escaped += "&amp;",
            '<' => escaped += "&lt;",
            '>' => escaped += "&gt;",
            '"' => escaped += "&quot;",
            '\'' => escaped += "&#39;",
            letter => escaped.push(letter),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_must_arrive_before_its_time_is_up() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut slow = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let mut stream = listener.accept().unwrap().0;
        let late = std::thread::spawn(move || {
            slow.write_all(b"GET / HTTP/1.1\r\n").unwrap();
            std::thread::sleep(Duration::from_secs(2));
            // The other side may be gone by now.
            let _ = slow.write_all(b"\r\n");
        });
        assert!(read_request(&mut stream, Duration::from_millis(200)).is_err());
        assert!(!late.is_finished(), "it waited for the rest");
    }
}
