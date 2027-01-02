//! The organizers' screen: a web page that only this computer can open. It shows every
//! participant and offers only the decisions that their laptop would accept. The page
//! has no scripts.

use crate::audit::cause_name;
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
const START: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>Anti-AI Guard: organizer</title><style>\
body{font-family:system-ui,sans-serif;max-width:60rem;margin:0 auto;padding:1rem;color:#111;background:#fff}\
section{border:1px solid #bbb;border-radius:6px;padding:0 1rem 1rem;margin:1rem 0}\
section.attention{border:2px solid #b00020}.warn{color:#b00020}\
h2 small{font-weight:normal;color:#555}\
form{display:inline-block;margin:0 .5rem .5rem 0}table{border-collapse:collapse;width:100%}\
td,th{border-top:1px solid #ddd;padding:.25rem .5rem;text-align:left}tr.alert{background:#fdecee}\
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
    if method == "POST" {
        return decide(organizer, form, key, now_ms);
    }
    match page(organizer, key, now_ms, field(form, "note").is_some()) {
        Ok(page) => answer("200 OK", "", &page),
        Err(_) => error("500 Internal Server Error"),
    }
}

fn decide(organizer: &mut Organizer, form: &str, key: &str, now_ms: u64) -> String {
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
            "{START}</head><body><h1>Is this the right participant?</h1>{}{} \
             <a href=\"/?key={}\">Back, decide nothing</a></body></html>",
            heading(view),
            button(key, &session, seen, decision, true),
            escape(key)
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
        &format!("Location: /?key={key}{note}\r\n"),
        "",
    )
}

/// The button for a decision. The first press only asks whether they are `sure`.
fn button(key: &str, id: &str, seen: u64, decision: OrganizerDecision, sure: bool) -> String {
    let label = DECISIONS.iter().find(|(known, _)| *known == decision);
    let sure = if sure {
        "<input type=\"hidden\" name=\"sure\" value=\"yes\">"
    } else {
        ""
    };
    format!(
        "<form method=\"post\" action=\"/decide\">\
         <input type=\"hidden\" name=\"key\" value=\"{}\">\
         <input type=\"hidden\" name=\"session\" value=\"{}\">\
         <input type=\"hidden\" name=\"seen\" value=\"{seen}\">{sure}\
         <button name=\"decision\" value=\"{}\">{}</button></form>",
        escape(key),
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
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; \
         form-action 'self'; frame-ancestors 'none'\r\n\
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
    told: &mut Vec<String>,
) -> Result<Vec<String>, OrganizerError> {
    let before = std::mem::replace(told, reasons(organizer, now_ms)?);
    let new = told.iter().filter(|line| !before.contains(line));
    Ok(new.cloned().collect())
}

/// Every reason to look at a laptop now, for the same laptops as on the page.
fn reasons(organizer: &Organizer, now_ms: u64) -> Result<Vec<String>, OrganizerError> {
    let mut lines = Vec::new();
    for session in organizer.sessions(now_ms)? {
        let mut why = Vec::new();
        if is_flagged(&session) || session.unanswered {
            let newest = organizer.newest_changes(&session.id, 1)?;
            why.push(match newest.iter().find(|change| change.alert) {
                Some(alert) => {
                    let tool = alert.tool_id.as_deref().unwrap_or_default();
                    // A laptop can claim any text, and a terminal obeys control characters.
                    let tool = tool.chars().filter(char::is_ascii_graphic).take(60);
                    let what = words(&alert.cause) + ", " + &tool.collect::<String>();
                    what.trim_end_matches(", ").to_owned()
                }
                // The change behind the status is still on its way, or it was not saved.
                None => status_words(&session),
            });
        }
        why.extend(troubles(&session).map(str::to_owned));
        let place = match session.seat {
            Some(seat) => format!("Seat {seat} ({})", session.id),
            None => session.id,
        };
        lines.extend(why.iter().map(|why| format!("{place}: {why}")));
    }
    Ok(lines)
}

fn status_words(session: &SessionView) -> String {
    match session.status {
        None => "No message yet".into(),
        Some(status) => words(&format!("{status:?}")),
    }
}

fn page(
    organizer: &Organizer,
    key: &str,
    now_ms: u64,
    stale: bool,
) -> Result<String, OrganizerError> {
    let mut sessions = organizer.sessions(now_ms)?;
    // Those who need a person now come first. Someone who left with an open alert must not
    // hide them. Then laptops that were away. Otherwise the order of the seats stays.
    sessions.sort_by_key(|s| (!has_problem(s), !s.unanswered, s.silent_ms == 0));
    let attention = sessions.iter().filter(|s| needs_attention(s)).count();
    let mut page = String::from(START);
    if attention > 0 {
        // For organizers who have another tab in front.
        page = page.replacen("<title>", &format!("<title>({attention}) "), 1);
    }
    // Reload the plain address, so that a note does not stay. The key is hex digits.
    let _ = write!(
        page,
        "<meta http-equiv=\"refresh\" content=\"5;url=?key={}\"></head><body>\
         <h1>Anti-AI Guard: organizer</h1>",
        escape(key)
    );
    let _ = write!(
        page,
        "<p>Participants: {}. Needing attention: {attention}. This page reloads every \
         5 seconds.</p>",
        sessions.len()
    );
    if stale {
        page += "<p class=\"warn\">That decision no longer fitted. Look at the current state \
                 and decide again.</p>";
    }
    let zone = organizer.time_zone()?;
    for session in &sessions {
        participant(&mut page, organizer, session, key, zone)?;
    }
    page += "</body></html>";
    Ok(page)
}

/// How the organizers find a participant: by the seat, if there is one. The ID is also in the
/// window of the laptop, so that they can compare it there.
fn heading(session: &SessionView) -> String {
    let id = escape(&session.id);
    match session.seat {
        Some(seat) => format!("<h2>Seat {seat} <small>{id}</small></h2>"),
        None => format!("<h2>{id}</h2>"),
    }
}

fn participant(
    page: &mut String,
    organizer: &Organizer,
    session: &SessionView,
    key: &str,
    zone: i64,
) -> Result<(), OrganizerError> {
    let class = if needs_attention(session) {
        " class=\"attention\""
    } else {
        ""
    };
    let status = status_words(session);
    let reporting = if session.current {
        "reporting"
    } else {
        "silent"
    };
    let _ = write!(
        page,
        "<section{class}>{}<p><strong>{status}</strong> ({reporting})</p>",
        heading(session)
    );
    let other_catalog = session.catalog_version.as_deref();
    let other_catalog = other_catalog.is_some_and(|version| Some(version) != own_catalog());
    for (shown, warning) in [
        (
            session.silent && session.status.is_some(),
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
            let _ = write!(page, "<p class=\"warn\">{warning}</p>");
        }
    }
    if session.silent_ms > 0 {
        let (number, unit) = match session.silent_ms / 1000 {
            seconds @ ..120 => (seconds, "seconds"),
            seconds => (seconds / 60, "minutes"),
        };
        let _ = write!(
            page,
            "<p class=\"warn\">The laptop was silent for {number} {unit} in total while it was \
             verified.</p>"
        );
    }
    for (decision, label) in DECISIONS {
        if session.waiting == Some(decision) {
            let _ = write!(page, "<p>Sent until the laptop takes it: {label}.</p>");
        } else if organizer.fits(session, decision) {
            *page += &button(key, &session.id, session.stored, decision, false);
        }
    }
    let decisions = organizer.decisions(&session.id)?;
    if !decisions.is_empty() {
        let decisions: Vec<_> = decisions
            .iter()
            .map(|made| format!("{} {}", time(made.at_ms, zone), words(&made.action)))
            .collect();
        let _ = write!(
            page,
            "<p>Decided so far (this computer's clock): {}. The table shows which ones the \
             laptop took.</p>",
            escape(&decisions.join(", "))
        );
    }
    let changes = organizer.newest_changes(&session.id, READ_CHANGES)?;
    if changes.iter().filter(|change| change.alert).count() as i64 >= READ_CHANGES {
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
            if place >= SHOWN_ROWS && !alert {
                continue;
            }
            let (change, first) = (&changes[0], &changes[changes.len() - 1]);
            let class = if alert { " class=\"alert\"" } else { "" };
            let (mut at, last) = (time(first.at_ms, zone), time(change.at_ms, zone));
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
            // Installed tools are information, not an alert.
            let installed = change.installed.as_deref();
            let installed: Vec<String> = installed
                .and_then(|list| serde_json::from_str(list).ok())
                .unwrap_or_default();
            let mut tool = change.tool_id.clone().unwrap_or_default();
            if !installed.is_empty() {
                tool = format!("Installed: {}", installed.join(", "));
            }
            let _ = write!(
                page,
                "<tr{class}><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                at,
                escape(&words(&change.status)),
                escape(&what),
                escape(&tool)
            );
        }
        *page += "</table>";
    }
    *page += "</section>";
    Ok(())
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
