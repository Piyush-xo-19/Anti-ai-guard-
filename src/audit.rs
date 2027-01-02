//! The saved record of one session. A change takes effect only once it is saved.
//!
//! Each saved change is both the audit record and the outbox entry for the
//! organizers, so the two cannot disagree. One file holds one session.
//!
//! The file sits on the participant's own computer. It survives a crash, but it is
//! not tamper-proof.

use crate::model::ProcessInstance;
use crate::session::{
    Cause, OrganizerDecision, Outcome, SessionController, SessionStatus, Signal, Transition,
};
use rusqlite::{params, Connection, ErrorCode, OpenFlags, Row};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_BYTES: u32 = 1 << 20;
/// A very long ID would fill its page. A full log would then have no room to save what
/// the organizers confirm.
const MAX_ID_BYTES: usize = 128;
/// The tool and rule IDs and the installed names of one change. A change with much
/// more could never fit in a message to the organizers.
pub(crate) const MAX_TEXT_BYTES: usize = 4096;

/// Everything stored is listed here. No path, file name, user or command line.
const SCHEMA: &str = "
    CREATE TABLE session (id TEXT NOT NULL, acknowledged INTEGER NOT NULL) STRICT;
    CREATE TABLE event (
        revision INTEGER PRIMARY KEY,
        at_ms INTEGER NOT NULL,
        status TEXT NOT NULL,
        cause TEXT NOT NULL,
        installed TEXT,
        tool_id TEXT,
        rule_id TEXT,
        boot_id TEXT,
        pid INTEGER,
        start_time INTEGER
    ) STRICT;
    PRAGMA user_version = 1;";

/// Holds no path or raw database message, so it is safe to show in a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditError {
    /// The log or the session ID is over its size limit, or the disk is full.
    Full,
    /// Damaged, inconsistent, or written for another session or version.
    Corrupt,
    /// Missing, taken, in use by another agent, not writable, or already failed.
    Unavailable,
}

impl From<rusqlite::Error> for AuditError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DiskFull) => Self::Full,
            // `Unknown` is a missing table or column. No code means a saved value is missing
            // or has the wrong type.
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase | ErrorCode::Unknown)
            | None => Self::Corrupt,
            Some(_) => Self::Unavailable,
        }
    }
}

/// A saved change the organizers have not confirmed yet. The session ID and the
/// revision identify it, so sending it twice is harmless. This is the local form:
/// the boot token in it must not leave the device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Wall clock, for human review only. The revision gives the order.
    pub at_ms: u64,
    pub transition: Transition,
}

/// The only owner of a session's status and of its file.
pub struct AuditedSession {
    db: Connection,
    id: String,
    session: SessionController,
    outbox: Vec<Entry>,
    failed: bool,
}

impl AuditedSession {
    /// Starts a new session. Refuses a file that already holds anything, and an ID
    /// longer than 128 bytes.
    pub fn create(path: &Path, id: &str) -> Result<Self, AuditError> {
        if id.len() > MAX_ID_BYTES {
            return Err(AuditError::Full);
        }
        let mut db = connect(path, OpenFlags::SQLITE_OPEN_CREATE)?;
        if db.pragma_query_value(None, "schema_version", |row| row.get::<_, u32>(0))? != 0 {
            return Err(AuditError::Unavailable);
        }
        let setup = db.transaction()?;
        setup.execute_batch(SCHEMA)?;
        setup.execute("INSERT INTO session VALUES (?1, 0)", [id])?;
        setup.commit()?;
        #[cfg(unix)]
        give_to_participant(path);
        Ok(Self {
            db,
            id: id.into(),
            session: SessionController::default(),
            outbox: Vec::new(),
            failed: false,
        })
    }

    /// Continues a session after the agent stopped, for whatever reason. The
    /// restart is saved first, so a session never comes back as Verified. A log without
    /// room for that has `failed`, and opens only to send what it holds. A missing file
    /// is an error, not a clean new session.
    pub fn open(path: &Path, id: &str) -> Result<Self, AuditError> {
        let db = connect(path, OpenFlags::empty())?;
        if db.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))? != 1 {
            return Err(AuditError::Corrupt);
        }
        let (saved_id, acknowledged, sessions) = db.query_row(
            "SELECT id, acknowledged, count(*) FROM session",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)? as u64,
                    row.get::<_, u32>(2)?,
                ))
            },
        )?;
        let (session, mut outbox) = replay(&db)?;
        // `create` never writes a longer ID. See `MAX_ID_BYTES`.
        let id_fits = id.len() <= MAX_ID_BYTES;
        if sessions != 1 || saved_id != id || !id_fits || acknowledged > session.revision() {
            return Err(AuditError::Corrupt);
        }
        outbox.retain(|entry| entry.transition.revision > acknowledged);
        let mut opened = Self {
            db,
            id: saved_id,
            session,
            outbox,
            failed: false,
        };
        match opened.observe(Signal::AgentRestarted) {
            // Without room for the restart nothing more is accepted, as after any change
            // that was not saved. What was saved before can still go to the organizers.
            Ok(_) | Err(AuditError::Full) => Ok(opened),
            Err(error) => Err(error),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Read-only. Changes go through `observe` and `decide` so they are saved.
    pub fn session(&self) -> &SessionController {
        &self.session
    }

    /// A change could not be saved. Nothing more is accepted until the log is
    /// reopened.
    pub fn failed(&self) -> bool {
        self.failed
    }

    pub fn observe(&mut self, signal: Signal) -> Result<Outcome, AuditError> {
        self.apply(|session| session.observe(signal))
    }

    pub fn decide(
        &mut self,
        revision: u64,
        decision: OrganizerDecision,
    ) -> Result<Outcome, AuditError> {
        self.apply(|session| session.decide(revision, decision))
    }

    fn apply(
        &mut self,
        change: impl FnOnce(&mut SessionController) -> Outcome,
    ) -> Result<Outcome, AuditError> {
        if self.failed {
            return Err(AuditError::Unavailable);
        }
        let mut next = self.session.clone();
        let outcome = change(&mut next);
        if let Outcome::Applied(transition) = &outcome {
            let entry = Entry {
                at_ms: clock_ms(),
                transition: transition.clone(),
            };
            let saved = if text_bytes(&entry.transition.cause) > MAX_TEXT_BYTES {
                Err(AuditError::Full)
            } else {
                save(&self.db, &entry).map_err(AuditError::from)
            };
            if let Err(error) = saved {
                // The change is dropped, but verification still ends. Reopening
                // the file is the only way back.
                self.failed = true;
                self.session.audit_failed();
                return Err(error);
            }
            self.outbox.push(entry);
        }
        self.session = next;
        Ok(outcome)
    }

    /// Saved changes the organizers have not confirmed, oldest first. Still
    /// readable after a failed save.
    pub fn pending(&self) -> &[Entry] {
        &self.outbox
    }

    /// The organizers stored everything up to `revision`. A repeated or unknown
    /// revision is ignored.
    pub fn acknowledge(&mut self, revision: u64) -> Result<(), AuditError> {
        if let Some(last) = self
            .outbox
            .iter()
            .position(|entry| entry.transition.revision == revision)
        {
            self.db
                .execute("UPDATE session SET acknowledged = ?1", [revision as i64])?;
            self.outbox.drain(..=last);
        }
        Ok(())
    }
}

fn connect(path: &Path, create: OpenFlags) -> Result<Connection, AuditError> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | create)?;
    // A second agent must not share the file, so there is nothing to wait for.
    db.busy_timeout(Duration::ZERO)?;
    db.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    let page_bytes: u32 = db.pragma_query_value(None, "page_size", |row| row.get(0))?;
    let limit = MAX_BYTES / page_bytes;
    // SQLite answers with a higher limit if the database is already larger. It does not
    // count bytes after the last page, so the file is checked too.
    let applied: u32 =
        db.pragma_update_and_check(None, "max_page_count", limit, |row| row.get(0))?;
    let file = fs::metadata(path).map_err(|_| AuditError::Unavailable)?;
    if limit != applied || file.len() > MAX_BYTES.into() {
        return Err(AuditError::Corrupt);
    }
    Ok(db)
}

/// With `sudo`, the log would belong to the administrator instead of the person whose record
/// it is. SQLite gives its own files beside it to the same account.
#[cfg(unix)]
fn give_to_participant(path: &Path) {
    let number = |name| std::env::var(name).ok()?.parse().ok();
    let _ = std::os::unix::fs::lchown(path, number("SUDO_UID"), number("SUDO_GID"));
}

/// Rebuilds the session by applying every saved change in order. If the result does
/// not match what was saved, the log is refused. This finds damage and gaps, not a
/// careful edit or changes removed from the end.
fn replay(db: &Connection) -> Result<(SessionController, Vec<Entry>), AuditError> {
    let mut session = SessionController::default();
    let mut entries = Vec::new();
    let mut query = db.prepare("SELECT * FROM event ORDER BY revision")?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let outcome = match read_cause(row)? {
            Cause::Signal(signal) => session.observe(signal),
            Cause::Decision(decision) => session.decide(session.revision(), decision),
        };
        match outcome {
            Outcome::Applied(transition)
                if transition.revision == row.get::<_, i64>("revision")? as u64
                    && status_name(transition.to) == row.get::<_, String>("status")? =>
            {
                entries.push(Entry {
                    at_ms: row.get::<_, i64>("at_ms")? as u64,
                    transition,
                });
            }
            _ => return Err(AuditError::Corrupt),
        }
    }
    Ok((session, entries))
}

fn text_bytes(cause: &Cause) -> usize {
    let ids = evidence(cause).map_or(0, |(tool_id, rule_id, _)| tool_id.len() + rule_id.len());
    ids + names_bytes(installed(cause).unwrap_or_default())
}

/// What installed names count towards `MAX_TEXT_BYTES`. Quotes and a comma count too, so
/// that many empty names are not free.
pub(crate) fn names_bytes(names: &[String]) -> usize {
    names.iter().map(|name| name.len() + 3).sum()
}

fn save(db: &Connection, entry: &Entry) -> rusqlite::Result<()> {
    let transition = &entry.transition;
    let evidence = evidence(&transition.cause);
    let instance = evidence.map(|(_, _, instance)| instance);
    db.execute(
        "INSERT INTO event VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            transition.revision as i64,
            entry.at_ms as i64,
            status_name(transition.to),
            cause_name(&transition.cause),
            installed(&transition.cause).map(|tools| serde_json::json!(tools).to_string()),
            evidence.map(|(tool_id, _, _)| tool_id),
            evidence.map(|(_, rule_id, _)| rule_id),
            instance.and_then(|instance| instance.boot_id.as_deref()),
            instance.map(|instance| instance.pid),
            // SQLite integers are signed. Reading casts back to the same value.
            instance.and_then(|instance| instance.start_time.map(|time| time as i64)),
        ],
    )?;
    Ok(())
}

fn read_cause(row: &Row) -> Result<Cause, AuditError> {
    let instance = || -> rusqlite::Result<ProcessInstance> {
        Ok(ProcessInstance {
            boot_id: row.get("boot_id")?,
            pid: row.get("pid")?,
            start_time: row
                .get::<_, Option<i64>>("start_time")?
                .map(|time| time as u64),
        })
    };
    Ok(match row.get::<_, String>("cause")?.as_str() {
        "PreflightPassed" => Cause::Signal(Signal::PreflightPassed {
            installed: serde_json::from_str(&row.get::<_, String>("installed")?)
                .map_err(|_| AuditError::Corrupt)?,
        }),
        "ProhibitedExecution" => Cause::Signal(Signal::ProhibitedExecution {
            tool_id: row.get("tool_id")?,
            rule_id: row.get("rule_id")?,
            instance: instance()?,
        }),
        "AmbiguousExecution" => Cause::Signal(Signal::AmbiguousExecution {
            tool_id: row.get("tool_id")?,
            rule_id: row.get("rule_id")?,
            instance: instance()?,
        }),
        "MonitoringUnavailable" => Cause::Signal(Signal::MonitoringUnavailable),
        "AuditUnavailable" => Cause::Signal(Signal::AuditUnavailable),
        "LeaseExpired" => Cause::Signal(Signal::LeaseExpired),
        "ParticipantStopped" => Cause::Signal(Signal::ParticipantStopped),
        "MonitoringEnded" => Cause::Signal(Signal::MonitoringEnded),
        "AgentRestarted" => Cause::Signal(Signal::AgentRestarted),
        "GrantVerification" => Cause::Decision(OrganizerDecision::GrantVerification),
        "OpenReview" => Cause::Decision(OrganizerDecision::OpenReview),
        "Reinstate" => Cause::Decision(OrganizerDecision::Reinstate),
        _ => return Err(AuditError::Corrupt),
    })
}

pub(crate) fn status_name(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::NotVerified => "NotVerified",
        SessionStatus::Verified => "Verified",
        SessionStatus::ActionRequired => "ActionRequired",
        SessionStatus::Suspended => "Suspended",
        SessionStatus::UnderReview => "UnderReview",
    }
}

pub(crate) fn status_from_name(name: &str) -> Option<SessionStatus> {
    use SessionStatus::*;
    [
        NotVerified,
        Verified,
        ActionRequired,
        Suspended,
        UnderReview,
    ]
    .into_iter()
    .find(|status| status_name(*status) == name)
}

/// This computer's clock, for times that people read. Anyone can set it, so nothing is
/// measured with it.
pub(crate) fn clock_ms() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default().as_millis() as u64
}

pub(crate) fn cause_name(cause: &Cause) -> &'static str {
    match cause {
        Cause::Signal(signal) => match signal {
            Signal::PreflightPassed { .. } => "PreflightPassed",
            Signal::ProhibitedExecution { .. } => "ProhibitedExecution",
            Signal::AmbiguousExecution { .. } => "AmbiguousExecution",
            Signal::MonitoringUnavailable => "MonitoringUnavailable",
            Signal::AuditUnavailable => "AuditUnavailable",
            Signal::LeaseExpired => "LeaseExpired",
            Signal::ParticipantStopped => "ParticipantStopped",
            Signal::MonitoringEnded => "MonitoringEnded",
            Signal::AgentRestarted => "AgentRestarted",
        },
        Cause::Decision(OrganizerDecision::GrantVerification) => "GrantVerification",
        Cause::Decision(OrganizerDecision::OpenReview) => "OpenReview",
        Cause::Decision(OrganizerDecision::Reinstate) => "Reinstate",
    }
}

/// The tool, the rule and the process of a detection.
pub(crate) fn evidence(cause: &Cause) -> Option<(&str, &str, &ProcessInstance)> {
    match cause {
        Cause::Signal(
            Signal::ProhibitedExecution {
                tool_id,
                rule_id,
                instance,
            }
            | Signal::AmbiguousExecution {
                tool_id,
                rule_id,
                instance,
            },
        ) => Some((tool_id, rule_id, instance)),
        _ => None,
    }
}

pub(crate) fn installed(cause: &Cause) -> Option<&[String]> {
    match cause {
        Cause::Signal(Signal::PreflightPassed { installed }) => Some(installed),
        _ => None,
    }
}
