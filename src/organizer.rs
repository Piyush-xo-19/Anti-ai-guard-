//! The organizers' side of the sync contract: what every laptop reported, what that
//! means now, and the decisions waiting to go back.
//!
//! The rules are in docs/sync-contract-v1.md. Nothing here listens on a network:
//! `connection` does, and passes on a message only for the laptop that holds the
//! session's token.
//! A message is still a claim from the participant's own laptop, not proof.

use crate::audit::{cause_name, clock_ms, names_bytes, status_from_name, MAX_TEXT_BYTES};
use crate::session::{Cause, OrganizerDecision, SessionStatus};
use crate::sync::{Action, Decision, Reply, MAX_CHANGES, VERSION};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

const MAX_MESSAGE_BYTES: usize = 64 * 1024;
const MAX_ID_BYTES: usize = 128;
/// A laptop's log stops at 1 MiB, which holds about 13,000 short changes.
const MAX_ROWS: i64 = 20_000;
/// A status expires when its laptop is silent this long. Laptops should send every 5 s.
pub const LEASE_MS: u64 = 30_000;
/// A late message can carry an older revision. A log that stays behind this long lost
/// changes.
const BEHIND_MS: u64 = 10_000;
const CAUSES: [&str; 12] = [
    "PreflightPassed",
    "ProhibitedExecution",
    "AmbiguousExecution",
    "MonitoringUnavailable",
    "AuditUnavailable",
    "LeaseExpired",
    "ParticipantStopped",
    "MonitoringEnded",
    "AgentRestarted",
    "GrantVerification",
    "OpenReview",
    "Reinstate",
];

const SCHEMA: &str = "
    CREATE TABLE session (
        id TEXT PRIMARY KEY,
        revision INTEGER NOT NULL DEFAULT 0,
        status TEXT,
        -- 0: every change was saved. 1: one cannot be saved now. 2: one could not be,
        -- before the laptop's program started again.
        log_failed INTEGER NOT NULL DEFAULT 0,
        -- A suspension or review that came with a failed save. No change will carry it, so
        -- it stays here until the organizers reinstate.
        unsaved_status TEXT,
        catalog_version TEXT,
        silent_ms INTEGER NOT NULL DEFAULT 0,
        behind_since_ms INTEGER,
        gap INTEGER NOT NULL DEFAULT 0,
        altered INTEGER NOT NULL DEFAULT 0,
        decision TEXT,
        decision_revision INTEGER,
        token TEXT NOT NULL,
        -- Where the participant sits. Someone who is enrolled again has the same seat twice,
        -- so that the older entry keeps its alerts.
        seat INTEGER
    ) STRICT;
    CREATE TABLE identity (certificate BLOB NOT NULL, key BLOB NOT NULL) STRICT;
    CREATE TABLE change (
        -- The order of arrival.
        place INTEGER PRIMARY KEY,
        session_id TEXT NOT NULL,
        revision INTEGER NOT NULL,
        at_ms INTEGER NOT NULL,
        status TEXT NOT NULL,
        cause TEXT NOT NULL,
        alert INTEGER NOT NULL,
        tool_id TEXT,
        rule_id TEXT,
        installed TEXT,
        received_ms INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX change_order ON change (session_id, revision);
    CREATE TABLE decision (
        session_id TEXT NOT NULL,
        at_ms INTEGER NOT NULL,
        revision INTEGER NOT NULL,
        action TEXT NOT NULL,
        -- The newest change that was stored when it was made.
        last_change INTEGER NOT NULL,
        taken INTEGER NOT NULL DEFAULT 0
    ) STRICT;
    CREATE INDEX decision_order ON decision (session_id);
    PRAGMA user_version = 5;";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrganizerError {
    /// Too long, malformed, not enrolled, or for another version or session. Nothing
    /// was stored.
    Rejected,
    /// The decision does not fit what the laptop last reported, or a change or another
    /// decision was stored after the organizer looked.
    NotAllowed,
    /// The database is missing, damaged, full or in use.
    Storage,
}

impl From<rusqlite::Error> for OrganizerError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}

/// One participant as the organizers see them now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionView {
    pub id: String,
    /// The number of the seat, if the organizers gave one. The laptop does not know it.
    pub seat: Option<u16>,
    /// The last reported status, unless `overruled`. None before the first message.
    pub status: Option<SessionStatus>,
    /// The laptop claims to be verified without a grant, or no longer suspended without a
    /// reinstatement. `status` then follows from the organizers' own decisions.
    pub overruled: bool,
    /// It is `overruled` only for what it could not save. An honest laptop forgets that when
    /// its program starts again.
    pub forgot: bool,
    pub revision: u64,
    /// Heard from within `LEASE_MS`. Without this the status is no longer true.
    pub current: bool,
    /// No message for `LEASE_MS`. After a restart of this program, that counts from its start,
    /// or every laptop would look silent then.
    pub silent: bool,
    /// The laptop cannot save changes now, so it would take no decision.
    pub log_failed: bool,
    /// It could not save one earlier, and its program has started again since.
    pub failed_before: bool,
    /// The laptop's log is behind what it sent before. Do not trust the status.
    pub log_lost: bool,
    /// Some changes never arrived.
    pub gap: bool,
    /// A change arrived again with other content, or the laptop was `overruled` but not
    /// `forgot`.
    pub altered: bool,
    /// An alert came after the last decision that the laptop took. A laptop that stops or
    /// starts again does not answer it, and neither does a decision that was dropped.
    pub unanswered: bool,
    /// How long it was silent while verified, in silences of `LEASE_MS` or more.
    pub silent_ms: u64,
    /// How many changes and decisions are stored. Every new one raises it, also another
    /// version of an old change.
    pub stored: u64,
    pub catalog_version: Option<String>,
    pub waiting: Option<OrganizerDecision>,
}

/// One saved change of a participant, oldest revision first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeView {
    pub revision: u64,
    /// The laptop's clock. For people to read, not for ordering.
    pub at_ms: u64,
    pub status: String,
    pub cause: String,
    pub alert: bool,
    pub tool_id: Option<String>,
    pub rule_id: Option<String>,
    /// A JSON list of installed AI tools, on a passed check.
    pub installed: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Message {
    version: u32,
    session_id: String,
    catalog_version: Option<String>,
    revision: u64,
    log_failed: bool,
    status: String,
    changes: Vec<Change>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    revision: u64,
    at_ms: u64,
    status: String,
    cause: String,
    alert: bool,
    tool_id: Option<String>,
    rule_id: Option<String>,
    installed: Option<Vec<String>>,
}

/// One decision of the organizers, also one that was dropped or replaced later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionView {
    /// The clock of the organizers' computer.
    pub at_ms: u64,
    /// The laptop's revision that it was about.
    pub revision: u64,
    pub action: String,
}

/// The time for every `now_ms` below. It only goes on while this program runs, and nobody can
/// set it, unlike the computer's clock.
pub fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// The only writer of the event's database.
pub struct Organizer {
    db: Connection,
    /// When each laptop was last heard from. It changes with every message, so it is not
    /// worth a write to the disk.
    seen: HashMap<String, u64>,
}

impl Organizer {
    /// Starts the database of a new event. Refuses a file that already holds anything.
    pub fn create(path: &Path) -> Result<Self, OrganizerError> {
        let mut db = connect(path, OpenFlags::SQLITE_OPEN_CREATE)?;
        if db.pragma_query_value(None, "schema_version", |row| row.get::<_, u32>(0))? != 0 {
            return Err(OrganizerError::Storage);
        }
        let identity = crate::connection::new_identity().map_err(|_| OrganizerError::Storage)?;
        let setup = db.transaction()?;
        setup.execute_batch(SCHEMA)?;
        setup.execute("INSERT INTO identity VALUES (?1, ?2)", identity)?;
        setup.commit()?;
        let seen = HashMap::new();
        Ok(Self { db, seen })
    }

    /// Continues an event. A missing file is an error, not a clean new event.
    pub fn open(path: &Path) -> Result<Self, OrganizerError> {
        let db = of_this_version(connect(path, OpenFlags::empty())?)?;
        // `now_ms` starts again with every program. A log that was behind counts as lost from
        // the first moment until it has caught up.
        db.execute(
            "UPDATE session SET behind_since_ms = min(behind_since_ms, ?1)",
            [-(BEHIND_MS as i64)],
        )?;
        let seen = HashMap::new();
        Ok(Self { db, seen })
    }

    /// Opens the file of an event that is over and changes nothing in it. Refused while an
    /// organizer's program has it.
    pub fn read(path: &Path) -> Result<Self, OrganizerError> {
        // Not read-only for SQLite: after a crash it first has to undo what was half written.
        let db = of_this_version(connect(path, OpenFlags::empty())?)?;
        db.pragma_update(None, "query_only", true)?;
        let seen = HashMap::new();
        Ok(Self { db, seen })
    }

    /// Adds a participant and returns their new secret token. The ID must be random, not
    /// a name.
    pub fn enroll(&mut self, session_id: &str) -> Result<String, OrganizerError> {
        if session_id.is_empty() || session_id.len() > MAX_ID_BYTES {
            return Err(OrganizerError::Rejected);
        }
        let token = crate::screen::new_key().map_err(|_| OrganizerError::Storage)?;
        let added = self.db.execute(
            "INSERT OR IGNORE INTO session (id, token) VALUES (?1, ?2)",
            [session_id, &token],
        )?;
        (added == 1)
            .then_some(token)
            .ok_or(OrganizerError::Rejected)
    }

    /// Stores where a participant sits.
    pub fn seat(&mut self, session_id: &str, seat: u16) -> Result<(), OrganizerError> {
        self.db.execute(
            "UPDATE session SET seat = ?2 WHERE id = ?1",
            (session_id, seat),
        )?;
        Ok(())
    }

    /// Keeps what `work` stores only if all of it succeeds.
    pub(crate) fn all_or_nothing<T>(
        &mut self,
        work: impl FnOnce(&mut Self) -> Result<T, OrganizerError>,
    ) -> Result<T, OrganizerError> {
        self.db.execute_batch("BEGIN")?;
        let done = work(self);
        let end = if done.is_ok() { "COMMIT" } else { "ROLLBACK" };
        self.db.execute_batch(end)?;
        done
    }

    /// Whether `token` is the one in this participant's join file.
    pub fn knows(&self, session_id: &str, token: &str) -> Result<bool, OrganizerError> {
        let stored: Option<String> = self
            .db
            .query_row(
                "SELECT token FROM session WHERE id = ?1",
                [session_id],
                |row| row.get(0),
            )
            .optional()?;
        // Compares every byte, so that timing does not show how much matched.
        Ok(stored.is_some_and(|stored| {
            let pairs = stored.bytes().zip(token.bytes());
            stored.len() == token.len() && pairs.fold(0, |differ, (a, b)| differ | (a ^ b)) == 0
        }))
    }

    /// The event's certificate and private key, both DER.
    pub fn identity(&self) -> Result<(Vec<u8>, Vec<u8>), OrganizerError> {
        let identity = self
            .db
            .query_row("SELECT certificate, key FROM identity", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
        Ok(identity)
    }

    /// Stores a message from the laptop enrolled as `session_id`, and returns the
    /// reply. A change is confirmed only after it is stored. Most messages say nothing new;
    /// they must change no row, or each of them waits for the disk.
    pub fn receive(
        &mut self,
        session_id: &str,
        message: &str,
        now_ms: u64,
    ) -> Result<String, OrganizerError> {
        let message = parse(session_id, message)?;
        let save = self.db.transaction()?;
        let stored = save
            .query_row(
                "SELECT revision, log_failed FROM session WHERE id = ?1",
                [session_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((revision, failure)): Option<(i64, i64)> = stored else {
            return Err(OrganizerError::Rejected);
        };
        // After a restart of this program, a silence counts from its start. The organizers'
        // view tells whether the laptop was verified, because it can only claim that.
        let silence = now_ms.saturating_sub(self.seen.get(session_id).copied().unwrap_or(0));
        let silence = if silence >= LEASE_MS
            && Self::views(&save, &self.seen, Some(session_id), now_ms)?[0].status
                == Some(SessionStatus::Verified)
        {
            silence as i64
        } else {
            0
        };
        let (mut rows, mut newest) = save.query_row(
            "SELECT count(*), coalesce(max(revision), 0) FROM change WHERE session_id = ?1",
            [session_id],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )?;
        let (mut gap, mut altered) = (false, false);
        for change in &message.changes {
            let number = change.revision as i64;
            let installed = change.installed.as_ref();
            let installed = installed.map(|tools| serde_json::json!(tools).to_string());
            let content = params![
                session_id,
                number,
                change.at_ms as i64,
                change.status,
                change.cause,
                change.alert,
                change.tool_id,
                change.rule_id,
                installed,
            ];
            let (same_revision, equal) = save.query_row(
                "SELECT count(*), coalesce(sum(at_ms = ?3 AND status = ?4 AND cause = ?5
                     AND alert = ?6 AND tool_id IS ?7 AND rule_id IS ?8 AND installed IS ?9), 0)
                 FROM change WHERE session_id = ?1 AND revision = ?2",
                content,
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            )?;
            if equal > 0 {
                continue;
            }
            // Another version of a stored change is kept too, so no alert is lost.
            altered |= same_revision > 0;
            gap |= number - newest > 1;
            if rows >= MAX_ROWS {
                return Err(OrganizerError::Storage);
            }
            save.execute(
                "INSERT INTO change VALUES (NULL, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    session_id,
                    number,
                    change.at_ms as i64,
                    change.status,
                    change.cause,
                    change.alert,
                    change.tool_id,
                    change.rule_id,
                    installed,
                    clock_ms() as i64,
                ],
            )?;
            rows += 1;
            newest = newest.max(number);
        }
        let claimed = message.revision as i64;
        // With nothing left to send, the laptop says that all of it is stored here.
        gap |= message.changes.is_empty() && claimed > newest;
        // Messages can arrive late. The highest revision wins, and for equal ones a
        // failed log is the newer report.
        if claimed > revision || (claimed == revision && (message.log_failed || failure != 1)) {
            // A program that started again saves again. The missing change stays missing.
            let failure = match (message.log_failed, failure) {
                (true, _) => 1,
                (false, 0) => 0,
                (false, _) => 2,
            };
            save.execute(
                "UPDATE session SET revision = ?2, status = ?3, log_failed = ?4,
                     catalog_version = ?5
                 WHERE id = ?1
                     AND (revision, status, log_failed, catalog_version) IS NOT (?2, ?3, ?4, ?5)",
                params![
                    session_id,
                    claimed,
                    message.status,
                    failure,
                    message.catalog_version,
                ],
            )?;
        }
        // Only if one of the five really changes. A report of a failed save counts also if
        // it arrives late.
        save.execute(
            "UPDATE session SET gap = gap OR ?3, altered = altered OR ?4,
                 behind_since_ms = CASE WHEN ?5 THEN coalesce(behind_since_ms, ?2) END,
                 silent_ms = silent_ms + ?6,
                 log_failed = CASE WHEN ?7 AND log_failed = 0 THEN 2 ELSE log_failed END
             WHERE id = ?1 AND (gap < ?3 OR altered < ?4 OR ?6 > 0 OR (?7 AND log_failed = 0)
                 OR (behind_since_ms IS NULL) = ?5)",
            params![
                session_id,
                now_ms as i64,
                gap,
                altered,
                claimed < revision,
                silence,
                message.log_failed
            ],
        )?;
        // A report from before the last reinstatement is late, and settled.
        if message.log_failed {
            save.execute(
                "UPDATE session SET unsaved_status = ?2
                 WHERE id = ?1 AND ?2 IN ('Suspended', 'UnderReview')
                     AND unsaved_status IS NOT ?2
                     AND ?3 >= (SELECT coalesce(max(revision), 0) FROM decision
                         WHERE session_id = ?1 AND action = 'Reinstate')",
                params![session_id, message.status, claimed],
            )?;
        }
        // A decision is repeated until the revision moves on. The laptop took it if its next
        // change says so. A changed history takes away what it rested on.
        if !altered {
            save.execute(
                "UPDATE decision SET taken = 1 WHERE session_id = ?1
                     AND revision = (SELECT decision_revision FROM session WHERE id = ?1)
                     AND EXISTS (SELECT 1 FROM change WHERE session_id = ?1
                         AND revision = decision.revision + 1 AND cause = decision.action)",
                [session_id],
            )?;
        }
        save.execute(
            "UPDATE session SET decision = NULL, decision_revision = NULL
             WHERE id = ?1 AND (revision > decision_revision OR ?2)",
            params![session_id, altered],
        )?;
        // Before the report is stored for good, so that a crash cannot keep a decision which
        // this report takes the ground from.
        let mut session = Self::views(&save, &self.seen, Some(session_id), now_ms)?.remove(0);
        // `seen` does not have this message yet.
        session.current = true;
        let decision = Self::decision_to_send(&save, &session)?;
        // Only a changed program or log gets here, so it stays marked.
        if session.overruled && !session.forgot && !session.altered {
            save.execute("UPDATE session SET altered = 1 WHERE id = ?1", [session_id])?;
        }
        save.commit()?;
        // A message that could not be stored does not count as heard from.
        self.seen.insert(session_id.into(), now_ms);
        // A decision goes out only to a laptop at its revision, with a report that leaves it
        // nothing unsent. An older copy of its log can reach the same revision with other
        // content, which shows only as the changes arrive.
        let last = message.changes.last();
        let all_sent = last.is_none_or(|change| change.revision == message.revision);
        // Confirm only what this message carried, and stop at a jump inside it: the laptop
        // drops every change up to the confirmed one. A rolled-back log reuses revisions,
        // so the stored ones say nothing about what it has not sent yet.
        let unbroken = message
            .changes
            .iter()
            .zip(0..)
            .take_while(|(change, place)| change.revision == message.changes[0].revision + place);
        let carried = unbroken.last().map(|(change, _)| change.revision as i64);
        let confirmed = carried.unwrap_or_else(|| newest.min(claimed));
        Ok(serde_json::to_string(&Reply {
            version: VERSION,
            session_id: session_id.into(),
            acknowledged: (confirmed > 0).then_some(confirmed as u64),
            decision: decision.filter(|offer| all_sent && offer.revision == message.revision),
        })
        .expect("fixed reply fields serialize"))
    }

    /// The waiting decision for a reply. One that could not be offered now is dropped.
    fn decision_to_send(
        db: &Connection,
        session: &SessionView,
    ) -> Result<Option<Decision>, OrganizerError> {
        let Some(waiting) = session.waiting else {
            return Ok(None);
        };
        if !Self::allowed(db, session, waiting) {
            db.execute(
                "UPDATE session SET decision = NULL, decision_revision = NULL WHERE id = ?1",
                [&session.id],
            )?;
            return Ok(None);
        }
        // It is for the current revision: a higher one drops it.
        Ok(Some(Decision {
            revision: session.revision,
            action: action(waiting),
        }))
    }

    /// Every participant of the event, in the order of enrollment.
    pub fn sessions(&self, now_ms: u64) -> Result<Vec<SessionView>, OrganizerError> {
        Self::views(&self.db, &self.seen, None, now_ms)
    }

    /// Everyone's view, or only that of the participant named.
    fn views(
        db: &Connection,
        seen: &HashMap<String, u64>,
        only: Option<&str>,
        now_ms: u64,
    ) -> Result<Vec<SessionView>, OrganizerError> {
        use SessionStatus::*;
        // A decision that the laptop took answers the alerts which were stored when it was
        // made. A suspension ends as soon as they decide so, because a laptop with a new log
        // would never take that. What arrives later counts again, whatever its revision.
        let mut query = db.prepare(
            "SELECT id, status, revision, log_failed, catalog_version, silent_ms,
                 behind_since_ms, gap, altered, decision,
                 (SELECT count(*) FROM change WHERE session_id = session.id)
                     + (SELECT count(*) FROM decision WHERE session_id = session.id),
                 EXISTS (SELECT 1 FROM change WHERE session_id = session.id AND alert
                     AND place > coalesce((SELECT max(last_change) FROM decision
                         WHERE session_id = session.id AND taken), 0)),
                 EXISTS (SELECT 1 FROM decision WHERE session_id = session.id AND taken
                     AND action = 'GrantVerification' AND revision = session.revision - 1),
                 (SELECT status FROM change WHERE session_id = session.id
                     AND status IN ('Suspended', 'UnderReview')
                     AND place > coalesce((SELECT max(last_change) FROM decision
                         WHERE session_id = session.id AND action = 'Reinstate'), 0)
                     ORDER BY place DESC LIMIT 1),
                 unsaved_status, seat
             FROM session WHERE ?1 IS NULL OR id = ?1 ORDER BY seat IS NULL, seat, rowid",
        )?;
        let rows = query.query_map([only], |row| {
            let status = |column: usize| -> rusqlite::Result<Option<SessionStatus>> {
                let name = row.get::<_, Option<String>>(column)?;
                Ok(name.as_deref().and_then(status_from_name))
            };
            let (claimed, saved) = (status(1)?, status(13)?);
            let held = saved.or(status(14)?);
            // The laptop is verified only until its next change.
            let granted = row.get::<_, bool>(12)?;
            let log_failed = row.get::<_, i64>(3)? == 1;
            let status = match claimed {
                Some(NotVerified | Verified | ActionRequired) if held.is_some() => held,
                Some(Verified) if !granted => Some(NotVerified),
                claimed => claimed,
            };
            let overruled = status != claimed;
            let id: String = row.get(0)?;
            let seen = seen.get(&id).copied();
            let behind = row.get::<_, Option<i64>>(6)?;
            let waiting = row.get::<_, Option<String>>(9)?;
            Ok(SessionView {
                status,
                overruled,
                // An honest laptop that has started again says that it is verified only after a
                // new grant, and never while its log fails.
                forgot: overruled
                    && saved.is_none()
                    && (claimed != Some(Verified) || (granted && !log_failed)),
                revision: row.get::<_, i64>(2)? as u64,
                current: seen.is_some_and(|seen| now_ms.saturating_sub(seen) < LEASE_MS),
                silent: now_ms.saturating_sub(seen.unwrap_or(0)) >= LEASE_MS,
                id,
                seat: row.get(15)?,
                log_failed,
                failed_before: row.get::<_, i64>(3)? == 2,
                // Signed, because a start before this program is below zero.
                log_lost: behind.is_some_and(|since| now_ms as i64 - since >= BEHIND_MS as i64),
                gap: row.get(7)?,
                altered: row.get(8)?,
                unanswered: row.get(11)?,
                silent_ms: row.get::<_, i64>(5)? as u64,
                stored: row.get::<_, i64>(10)? as u64,
                catalog_version: row.get(4)?,
                waiting: waiting.as_deref().and_then(decision_from_name),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// All changes of a participant, oldest first.
    pub fn changes(&self, session_id: &str) -> Result<Vec<ChangeView>, OrganizerError> {
        let mut changes = self.newest_changes(session_id, MAX_ROWS)?;
        changes.reverse();
        Ok(changes)
    }

    /// The newest `count` changes of a participant and the newest `count` alerts, newest
    /// first.
    pub fn newest_changes(
        &self,
        session_id: &str,
        count: i64,
    ) -> Result<Vec<ChangeView>, OrganizerError> {
        let mut query = self.db.prepare(
            "SELECT revision, at_ms, status, cause, alert, tool_id, rule_id, installed
             FROM change WHERE place IN (SELECT place FROM change WHERE session_id = ?1
                     ORDER BY revision DESC, place DESC LIMIT ?2)
                 OR place IN (SELECT place FROM change WHERE session_id = ?1 AND alert
                     ORDER BY revision DESC, place DESC LIMIT ?2)
             ORDER BY revision DESC, place DESC",
        )?;
        let rows = query.query_map(params![session_id, count], |row| {
            Ok(ChangeView {
                revision: row.get::<_, i64>(0)? as u64,
                at_ms: row.get::<_, i64>(1)? as u64,
                status: row.get(2)?,
                cause: row.get(3)?,
                alert: row.get(4)?,
                tool_id: row.get(5)?,
                rule_id: row.get(6)?,
                installed: row.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// What was found since the organizers last settled the case: the cause and the tool, each
    /// pair once, newest first, and the place of its first change. All known tools together
    /// have fewer than a hundred. A modified program can claim any number, and then a pair that
    /// fell out of the newest hundred does not come back.
    pub fn open_alerts(
        &self,
        session_id: &str,
    ) -> Result<Vec<(String, Option<String>, i64)>, OrganizerError> {
        let mut query = self.db.prepare(
            "SELECT cause, tool_id, min(place) FROM change WHERE session_id = ?1 AND alert
                 AND place > coalesce((SELECT max(last_change) FROM decision
                     WHERE session_id = ?1 AND taken AND action <> 'OpenReview'), 0)
             GROUP BY cause, tool_id ORDER BY min(place) DESC LIMIT 100",
        )?;
        let rows = query.query_map([session_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The time zone of this computer, in seconds to add to UTC.
    pub fn time_zone(&self) -> Result<i64, OrganizerError> {
        let seconds = "SELECT strftime('%s', 'now', 'localtime') - strftime('%s', 'now')";
        Ok(self.db.query_row(seconds, [], |row| row.get(0))?)
    }

    /// The date and time of a moment, in the time zone of this computer.
    pub fn date(&self, at_ms: u64) -> Result<String, OrganizerError> {
        let seconds = (at_ms / 1000) as i64;
        let date = "SELECT datetime(?1, 'unixepoch', 'localtime')";
        let date: Option<String> = self.db.query_row(date, [seconds], |row| row.get(0))?;
        // A laptop can claim a moment that no calendar has.
        Ok(date.unwrap_or_else(|| "unknown".into()))
    }

    /// Every decision for a participant, oldest first.
    pub fn decisions(&self, session_id: &str) -> Result<Vec<DecisionView>, OrganizerError> {
        let mut query = self.db.prepare(
            "SELECT at_ms, revision, action FROM decision WHERE session_id = ?1 ORDER BY rowid",
        )?;
        let rows = query.query_map([session_id], |row| {
            Ok(DecisionView {
                at_ms: row.get::<_, i64>(0)? as u64,
                revision: row.get::<_, i64>(1)? as u64,
                action: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Whether the organizers may send this decision now. The laptop refuses one that
    /// does not fit, without saying so, so only these should be offered. `session` must
    /// be a view of now: an old view still says that the laptop is current.
    pub fn fits(&self, session: &SessionView, decision: OrganizerDecision) -> bool {
        Self::allowed(&self.db, session, decision)
    }

    fn allowed(db: &Connection, session: &SessionView, decision: OrganizerDecision) -> bool {
        use SessionStatus::*;
        // The change behind the status can still be on its way, after older ones.
        let Ok((versions, cause)) = db.query_row(
            "SELECT count(*), min(cause) FROM change WHERE session_id = ?1 AND revision = ?2",
            params![session.id, session.revision as i64],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?)),
        ) else {
            return false;
        };
        // A laptop with a lost log is at an older revision and would refuse any decision.
        if versions == 0 || session.log_failed || session.log_lost {
            return false;
        }
        // It would refuse this one too, but the organizers' own record needs it.
        if session.overruled && decision != OrganizerDecision::Reinstate {
            return false;
        }
        match decision {
            OrganizerDecision::GrantVerification => {
                session.status == Some(NotVerified)
                    && session.current
                    // An older catalog does not know newer tools.
                    && own_catalog().is_some_and(|own| session.catalog_version.as_deref() == Some(own))
                    // It is a passed check, and nothing else claims to be that change.
                    && versions == 1
                    && cause.as_deref() == Some("PreflightPassed")
            }
            OrganizerDecision::OpenReview => {
                matches!(session.status, Some(ActionRequired | Suspended))
            }
            OrganizerDecision::Reinstate => {
                matches!(session.status, Some(Suspended | UnderReview))
            }
        }
    }

    /// Queues a decision for the laptop. `seen` is the `stored` that the organizer was
    /// looking at, so nothing that arrived since is decided unread, and no newer decision
    /// is replaced. The caller must have authenticated the organizer.
    pub fn decide(
        &mut self,
        session_id: &str,
        seen: u64,
        decision: OrganizerDecision,
        now_ms: u64,
    ) -> Result<(), OrganizerError> {
        let session = Self::views(&self.db, &self.seen, Some(session_id), now_ms)?.pop();
        let Some(session) = session.filter(|session| self.fits(session, decision)) else {
            return Err(OrganizerError::NotAllowed);
        };
        // The same decision again, such as a second click, is already on its way.
        if session.waiting == Some(decision) {
            return Ok(());
        }
        if session.stored != seen {
            return Err(OrganizerError::NotAllowed);
        }
        let revision = session.revision as i64;
        let name = cause_name(&Cause::Decision(decision));
        let save = self.db.transaction()?;
        save.execute(
            "INSERT INTO decision (session_id, at_ms, revision, action, last_change)
             VALUES (?1, ?2, ?3, ?4, (SELECT max(place) FROM change))",
            params![session_id, clock_ms() as i64, revision, name],
        )?;
        save.execute(
            "UPDATE session SET decision = ?2, decision_revision = ?3,
                 unsaved_status = CASE WHEN ?2 <> 'Reinstate' THEN unsaved_status END
             WHERE id = ?1",
            params![session_id, name, revision],
        )?;
        save.commit()?;
        Ok(())
    }
}

fn connect(path: &Path, create: OpenFlags) -> Result<Connection, OrganizerError> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | create)?;
    // A second server must not answer for the same event, and there is nothing to wait
    // for. The mode alone takes no lock; this transaction takes it, and it is then kept.
    db.busy_timeout(std::time::Duration::ZERO)?;
    db.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    db.execute_batch("BEGIN EXCLUSIVE; COMMIT")?;
    Ok(db)
}

/// Another version of this program would not understand its own file here.
fn of_this_version(db: Connection) -> Result<Connection, OrganizerError> {
    let version: u32 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version != 5 {
        return Err(OrganizerError::Storage);
    }
    Ok(db)
}

/// The rules that this build of the organizer knows.
pub(crate) fn own_catalog() -> Option<&'static str> {
    crate::sync::rules_version()
}

fn parse(session_id: &str, text: &str) -> Result<Message, OrganizerError> {
    if text.len() > MAX_MESSAGE_BYTES {
        return Err(OrganizerError::Rejected);
    }
    let message: Message = serde_json::from_str(text).map_err(|_| OrganizerError::Rejected)?;
    let known = |status: &str| status_from_name(status).is_some();
    // SQLite integers are signed.
    let fits = |number: u64| i64::try_from(number).is_ok();
    let mut last = 0;
    let changes_fit = message.changes.iter().all(|change| {
        let ordered = change.revision > last;
        last = change.revision;
        ordered
            && change.revision <= message.revision
            && fits(change.at_ms)
            && known(&change.status)
            && CAUSES.contains(&change.cause.as_str())
            && text_fits(change)
    });
    if message.version != VERSION
        || message.session_id != session_id
        || !fits(message.revision)
        || !known(&message.status)
        || message.changes.len() > MAX_CHANGES
        || !changes_fit
    {
        return Err(OrganizerError::Rejected);
    }
    Ok(message)
}

/// The limit of the laptop's own log, so no honest change is refused. Without it one
/// laptop could fill the event's file with its `MAX_ROWS` changes.
fn text_fits(change: &Change) -> bool {
    let id = |id: &Option<String>| id.as_ref().map_or(0, String::len);
    let names = change.installed.as_deref().unwrap_or_default();
    id(&change.tool_id) + id(&change.rule_id) + names_bytes(names) <= MAX_TEXT_BYTES
}

fn action(decision: OrganizerDecision) -> Action {
    match decision {
        OrganizerDecision::GrantVerification => Action::GrantVerification,
        OrganizerDecision::OpenReview => Action::OpenReview,
        OrganizerDecision::Reinstate => Action::Reinstate,
    }
}

pub(crate) fn decision_from_name(name: &str) -> Option<OrganizerDecision> {
    [
        OrganizerDecision::GrantVerification,
        OrganizerDecision::OpenReview,
        OrganizerDecision::Reinstate,
    ]
    .into_iter()
    .find(|decision| cause_name(&Cause::Decision(*decision)) == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_message_without_news_changes_no_row() {
        let mut organizer = Organizer::create(Path::new(":memory:")).unwrap();
        organizer.enroll("a").unwrap();
        let mut message = json!({
            "version": 1, "session_id": "a", "catalog_version": "old-catalog", "revision": 1,
            "log_failed": false, "status": "NotVerified",
            "changes": [{
                "revision": 1, "at_ms": 1, "status": "NotVerified", "cause": "PreflightPassed",
                "alert": false, "tool_id": null, "rule_id": null, "installed": [],
            }],
        });
        for (field, value) in [
            ("version", json!(1)),
            ("changes", json!([])),
            // Without a grant.
            ("status", json!("Verified")),
            // Changes are missing.
            ("revision", json!(3)),
            ("log_failed", json!(true)),
            // The log is behind.
            ("revision", json!(2)),
        ] {
            message[field] = value;
            let text = message.to_string();
            organizer.receive("a", &text, 0).unwrap();
            let rows = organizer.db.total_changes();
            organizer.receive("a", &text, 1).unwrap();
            assert_eq!(organizer.db.total_changes(), rows, "{text}");
        }
        let seen = &organizer.sessions(BEHIND_MS).unwrap()[0];
        assert!(seen.altered && seen.gap && seen.log_failed && seen.log_lost);
    }
}
