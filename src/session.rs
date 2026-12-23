//! Pure competition-session state. No I/O, clocks, alerts or process control.
//!
//! The caller classifies evidence and authenticates organizers. Nothing in the
//! CLI uses this module yet, and diagnostic reports still issue no eligibility.

use crate::model::ProcessInstance;

/// shortcut: past this count, evidence is kept only if it changes the status, so a
/// flood cannot outdate an organizer's decision. Raise it if a real session gets near.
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
    /// The agent started again. Nothing was watched while it was stopped, and a change
    /// that could not be saved is gone. A suspension may be among those, so a restart
    /// during a session counts as monitoring loss.
    AgentRestarted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrganizerDecision {
    GrantVerification,
    OpenReview,
    /// Returns to Not Verified. A new preflight and grant are still required.
    Reinstate,
}

/// Applying every cause in order to a new controller rebuilds the same state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    Signal(Signal),
    Decision(OrganizerDecision),
}

/// `from` equals `to` when new evidence arrives without changing the status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transition {
    pub revision: u64,
    pub from: SessionStatus,
    pub to: SessionStatus,
    pub cause: Cause,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Applied(Transition),
    /// This exact evidence was already applied.
    Duplicate,
    /// The session already has as much evidence as it keeps, and this would not change
    /// the status.
    NotKept,
    /// The organizer decided on an older revision and must look again.
    StaleRevision,
    NotAllowed,
}

/// The single owner of one session's local status.
#[derive(Clone, Debug)]
pub struct SessionController {
    status: SessionStatus,
    revision: u64,
    preflight_ready: bool,
    /// An ambiguous tool ended a verified session. Until an organizer decides again, a
    /// confirmed tool, a restart or a monitoring loss still counts as during the session.
    was_verified: bool,
    seen: Vec<Signal>,
}

impl Default for SessionController {
    fn default() -> Self {
        Self {
            status: SessionStatus::NotVerified,
            revision: 0,
            preflight_ready: false,
            was_verified: false,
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
        let to = match &signal {
            Signal::PreflightPassed if held || self.status == Verified => {
                return Outcome::NotAllowed;
            }
            // Only a verified session has a lease.
            Signal::LeaseExpired if self.status != Verified => return Outcome::NotAllowed,
            Signal::PreflightPassed | Signal::LeaseExpired => NotVerified,
            Signal::ParticipantStopped if held => self.status,
            Signal::ParticipantStopped => NotVerified,
            Signal::AgentRestarted if !held && (self.status == Verified || self.was_verified) => {
                Suspended
            }
            Signal::AgentRestarted => self.status,
            Signal::ProhibitedExecution { .. }
            | Signal::AmbiguousExecution { .. }
            | Signal::MonitoringUnavailable
            | Signal::AuditUnavailable => {
                if self.seen.contains(&signal) {
                    return Outcome::Duplicate;
                }
                let verified = self.status == Verified || self.was_verified;
                let to = match signal {
                    _ if held => self.status,
                    Signal::AmbiguousExecution { .. } => ActionRequired,
                    _ if verified => Suspended,
                    _ => ActionRequired,
                };
                if self.seen.len() >= MAX_SEEN && to == self.status {
                    return Outcome::NotKept;
                }
                self.seen.push(signal.clone());
                to
            }
        };
        let preflight_ready = signal == Signal::PreflightPassed;
        let outcome = self.transition(to, Cause::Signal(signal));
        self.preflight_ready = preflight_ready;
        outcome
    }

    /// A change could not be saved, which ends verification. The revision stays at the last
    /// saved change. Otherwise the next saved change would get the same one, and a decision
    /// about this state would count for that change.
    pub(crate) fn audit_failed(&mut self) {
        let revision = self.revision;
        self.observe(Signal::AuditUnavailable);
        self.revision = revision;
    }

    /// `revision` is the one the organizer was looking at. The caller must have
    /// authenticated the organizer and matched the decision to this session.
    pub fn decide(&mut self, revision: u64, decision: OrganizerDecision) -> Outcome {
        use SessionStatus::*;
        if revision != self.revision {
            return Outcome::StaleRevision;
        }
        let to = match (decision, self.status) {
            (OrganizerDecision::GrantVerification, NotVerified) if self.preflight_ready => Verified,
            (OrganizerDecision::OpenReview, ActionRequired | Suspended) => UnderReview,
            (OrganizerDecision::Reinstate, Suspended | UnderReview) => NotVerified,
            _ => return Outcome::NotAllowed,
        };
        self.transition(to, Cause::Decision(decision))
    }

    fn transition(&mut self, to: SessionStatus, cause: Cause) -> Outcome {
        let from = self.status;
        self.status = to;
        self.revision += 1;
        self.preflight_ready = false;
        self.was_verified = matches!(cause, Cause::Signal(_))
            && (self.was_verified
                || (from == SessionStatus::Verified && to == SessionStatus::ActionRequired));
        if to == SessionStatus::NotVerified {
            // A new attempt must report a tool that is still running.
            self.seen.clear();
        }
        Outcome::Applied(Transition {
            revision: self.revision,
            from,
            to,
            cause,
        })
    }
}
