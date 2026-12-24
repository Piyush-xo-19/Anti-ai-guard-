//! The text messages between one agent and the organizers. Nothing here sends or
//! receives: the caller needs an authenticated connection to them.
//!
//! The contract is docs/sync-contract-v1.md. Nothing in the CLI uses it yet.

use crate::audit::{cause_name, evidence, installed, status_name, AuditError, AuditedSession};
use crate::session::{OrganizerDecision, Outcome};
use serde::{Deserialize, Serialize};

pub(crate) const VERSION: u32 = 1;
/// The rest waits for the next message.
pub(crate) const MAX_CHANGES: usize = 100;
/// The organizers refuse a message over 64 KiB. This leaves room for the rest of it.
const MAX_CHANGE_BYTES: usize = 60 * 1024;
const MAX_REPLY_BYTES: usize = 4096;

#[derive(Serialize)]
struct Message<'a> {
    version: u32,
    session_id: &'a str,
    catalog_version: Option<&'static str>,
    revision: u64,
    log_failed: bool,
    status: &'static str,
    changes: Vec<Change<'a>>,
}

/// All that leaves the device about a change. The boot token, PID and process start
/// time stay in the local log, where the revision finds them.
#[derive(Serialize)]
struct Change<'a> {
    revision: u64,
    at_ms: u64,
    status: &'static str,
    cause: &'static str,
    alert: bool,
    tool_id: Option<&'a str>,
    rule_id: Option<&'a str>,
    installed: Option<&'a [String]>,
}

/// The organizers' answer. `organizer` writes it and `receive` reads it.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reply {
    pub(crate) version: u32,
    pub(crate) session_id: String,
    pub(crate) acknowledged: Option<u64>,
    pub(crate) decision: Option<Decision>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Decision {
    pub(crate) revision: u64,
    pub(crate) action: Action,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(crate) enum Action {
    GrantVerification,
    OpenReview,
    Reinstate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncError {
    /// Too long, malformed, or for another version or session. It changed nothing.
    Rejected,
    Audit(AuditError),
}

impl From<AuditError> for SyncError {
    fn from(error: AuditError) -> Self {
        Self::Audit(error)
    }
}

/// Names the rules that decide which running tools are reported: the approved builds and the
/// program names. The organizers compare it with their own before they grant verification.
pub(crate) fn rules_version() -> Option<&'static str> {
    static VALUE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    VALUE
        .get_or_init(|| {
            let catalog = crate::catalog::get().ok()?;
            let names = crate::processes::NAME_RULE_ID;
            Some(format!("{}.{names}", catalog.catalog_version))
        })
        .as_deref()
}

/// The current status and the oldest unconfirmed changes. With no changes it is a
/// heartbeat. Changes repeat in every message until the organizers confirm them.
pub fn message(session: &AuditedSession) -> String {
    let mut bytes = 0;
    let changes = session.pending().iter().take(MAX_CHANGES).map(|entry| {
        let change = &entry.transition;
        let evidence = evidence(&change.cause);
        Change {
            revision: change.revision,
            at_ms: entry.at_ms,
            status: status_name(change.to),
            cause: cause_name(&change.cause),
            alert: change.alert,
            tool_id: evidence.map(|(tool_id, _, _)| tool_id),
            rule_id: evidence.map(|(_, rule_id, _)| rule_id),
            installed: installed(&change.cause),
        }
    });
    // The log saves no change that is too large to fit here on its own.
    let changes = changes.take_while(|change| {
        bytes += serde_json::to_string(change)
            .expect("fixed change fields serialize")
            .len()
            + 1;
        bytes <= MAX_CHANGE_BYTES
    });
    serde_json::to_string(&Message {
        version: VERSION,
        session_id: session.id(),
        catalog_version: rules_version(),
        revision: session.session().revision(),
        log_failed: session.failed(),
        status: status_name(session.session().status()),
        changes: changes.collect(),
    })
    .expect("fixed message fields serialize")
}

/// Applies a reply and returns what became of the decision in it, if there was one.
/// The caller must have authenticated the organizers. After `SyncError::Audit` the
/// acknowledgment can already be saved; applying the reply again is harmless.
pub fn receive(session: &mut AuditedSession, reply: &str) -> Result<Option<Outcome>, SyncError> {
    if reply.len() > MAX_REPLY_BYTES {
        return Err(SyncError::Rejected);
    }
    let reply: Reply = serde_json::from_str(reply).map_err(|_| SyncError::Rejected)?;
    if reply.version != VERSION || reply.session_id != session.id() {
        return Err(SyncError::Rejected);
    }
    if let Some(revision) = reply.acknowledged {
        session.acknowledge(revision)?;
    }
    let Some(Decision { revision, action }) = reply.decision else {
        return Ok(None);
    };
    let decision = match action {
        Action::GrantVerification => OrganizerDecision::GrantVerification,
        Action::OpenReview => OrganizerDecision::OpenReview,
        Action::Reinstate => OrganizerDecision::Reinstate,
    };
    Ok(Some(session.decide(revision, decision)?))
}
