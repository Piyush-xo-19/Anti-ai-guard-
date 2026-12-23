//! Pure competition-session state. No I/O, clocks, alerts or process control.
//!
//! The caller classifies evidence and authenticates organizers. Nothing in the
//! CLI uses this module yet, and diagnostic reports still issue no eligibility.

use crate::model::ProcessInstance;

/// shortcut: evidence past this count is still applied, but its repeats are not
/// suppressed. Raise it if a real session gets near the limit.
const MAX_SEEN: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    NotVerified,
    Verified,
    ActionRequired,
    /// The flag organizers see. It changes nothing on the participant's device.
    Suspended,
    UnderReview,
}

/// Something the agent observed. No signal can clear a suspension or a review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    PreflightPassed,
    /// Reviewed session evidence. A diagnostic closure rule alone does not qualify.
    ProhibitedExecution {
        rule_id: String,
        instance: ProcessInstance,
    },
    AmbiguousExecution {
        rule_id: String,
        instance: ProcessInstance,
    },
    MonitoringUnavailable,
    AuditUnavailable,
    LeaseExpired,
    ParticipantStopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrganizerDecision {
    GrantVerification,
    OpenReview,
    /// Returns to Not Verified. A new preflight and grant are still required.
    Reinstate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    PreflightPassed,
    ProhibitedExecution,
    AmbiguousIdentity,
    MonitoringUnavailable,
    AuditUnavailable,
    LeaseExpired,
    ParticipantStopped,
    VerificationGranted,
    ReviewOpened,
    Reinstated,
}

/// `from` equals `to` when new evidence arrives without changing the status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition {
    pub revision: u64,
    pub from: SessionStatus,
    pub to: SessionStatus,
    pub reason: Reason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Applied(Transition),
    /// This exact evidence was already applied.
    Duplicate,
    /// The organizer decided on an older revision and must look again.
    StaleRevision,
    NotAllowed,
}

/// The single owner of one session's local status.
#[derive(Debug)]
pub struct SessionController {
    status: SessionStatus,
    revision: u64,
    preflight_ready: bool,
    seen: Vec<Signal>,
}

impl Default for SessionController {
    fn default() -> Self {
        Self {
            status: SessionStatus::NotVerified,
            revision: 0,
            preflight_ready: false,
            seen: Vec::new(),
        }
    }
}

impl SessionController {
    pub fn status(&self) -> SessionStatus {
        self.status
    }

    /// Increases with every applied transition and never goes back.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn observe(&mut self, signal: Signal) -> Outcome {
        use SessionStatus::*;
        let held = matches!(self.status, Suspended | UnderReview);
        // Without a stable identity a launch cannot be confirmed, only reviewed.
        let signal = match signal {
            Signal::ProhibitedExecution { rule_id, instance }
                if !instance.has_stable_identity() =>
            {
                Signal::AmbiguousExecution { rule_id, instance }
            }
            signal => signal,
        };
        let (to, reason) = match signal {
            Signal::PreflightPassed => {
                if held || self.status == Verified {
                    return Outcome::NotAllowed;
                }
                let outcome = self.transition(NotVerified, Reason::PreflightPassed);
                self.preflight_ready = true;
                return outcome;
            }
            Signal::LeaseExpired => {
                if self.status != Verified {
                    return Outcome::NotAllowed;
                }
                return self.transition(NotVerified, Reason::LeaseExpired);
            }
            Signal::ParticipantStopped => {
                let to = if held { self.status } else { NotVerified };
                return self.transition(to, Reason::ParticipantStopped);
            }
            Signal::AmbiguousExecution { .. } => (ActionRequired, Reason::AmbiguousIdentity),
            Signal::ProhibitedExecution { .. } => (Suspended, Reason::ProhibitedExecution),
            Signal::MonitoringUnavailable => (Suspended, Reason::MonitoringUnavailable),
            Signal::AuditUnavailable => (Suspended, Reason::AuditUnavailable),
        };
        if self.seen.contains(&signal) {
            return Outcome::Duplicate;
        }
        if self.seen.len() < MAX_SEEN {
            self.seen.push(signal);
        }
        let to = match self.status {
            Suspended | UnderReview => self.status,
            Verified => to,
            NotVerified | ActionRequired => ActionRequired,
        };
        self.transition(to, reason)
    }

    /// `revision` is the one the organizer was looking at. The caller must have
    /// authenticated the organizer and matched the decision to this session.
    pub fn decide(&mut self, revision: u64, decision: OrganizerDecision) -> Outcome {
        use SessionStatus::*;
        if revision != self.revision {
            return Outcome::StaleRevision;
        }
        match (decision, self.status) {
            (OrganizerDecision::GrantVerification, NotVerified) if self.preflight_ready => {
                self.transition(Verified, Reason::VerificationGranted)
            }
            (OrganizerDecision::OpenReview, ActionRequired | Suspended) => {
                self.transition(UnderReview, Reason::ReviewOpened)
            }
            (OrganizerDecision::Reinstate, Suspended | UnderReview) => {
                self.transition(NotVerified, Reason::Reinstated)
            }
            _ => Outcome::NotAllowed,
        }
    }

    fn transition(&mut self, to: SessionStatus, reason: Reason) -> Outcome {
        let from = self.status;
        self.status = to;
        self.revision += 1;
        self.preflight_ready = false;
        if to == SessionStatus::NotVerified {
            // A new attempt must report a tool that is still running.
            self.seen.clear();
        }
        Outcome::Applied(Transition {
            revision: self.revision,
            from,
            to,
            reason,
        })
    }
}
