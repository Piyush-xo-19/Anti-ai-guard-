//! Separate minimized runtime wire contract. No raw observations are serialized.
use super::session::{FailurePhase, ResultSummary};
use super::{Degradation, Health, Loss, SourceError};
use serde::Serialize;

#[derive(Serialize)]
pub struct PublicRuntimeReport {
    pub report_kind: &'static str,
    pub schema_version: u32,
    pub source: &'static str,
    pub eligibility: &'static str,
    pub scope: &'static str,
    pub stopped: bool,
    pub stop_reason: &'static str,
    pub health_at_stop: &'static str,
    pub historical_gap: bool,
    pub loss: Option<&'static str>,
    pub source_error: Option<&'static str>,
    pub failure_phase: Option<&'static str>,
    pub cleanup_ok: bool,
    pub generations: u32,
    pub rescans: u32,
    pub received_events: String,
    pub evidence_records: usize,
    pub elapsed_ms: String,
    pub complete: bool,
    latest_snapshot: Option<serde_json::Value>,
}
fn loss_name(loss: Loss) -> &'static str {
    match loss {
        Loss::SourceReported => "SourceReported",
        Loss::TransportFailed => "TransportFailed",
        Loss::QueueOverflow => "QueueOverflow",
        Loss::ReceiptLimit => "ReceiptLimit",
        Loss::ReconciliationLimit => "ReconciliationLimit",
        Loss::InvalidMetadata => "InvalidMetadata",
        Loss::BaselineFailed => "BaselineFailed",
    }
}
fn error_name(error: SourceError) -> &'static str {
    match error {
        SourceError::AccessDenied => "AccessDenied",
        SourceError::Disconnected => "Disconnected",
        SourceError::Unsupported => "Unsupported",
        SourceError::Failed => "Failed",
        SourceError::QueueOverflow => "QueueOverflow",
    }
}
pub fn project(summary: &ResultSummary) -> PublicRuntimeReport {
    let health = match summary.health_at_stop {
        Health::Starting => "Starting",
        Health::Healthy => "Healthy",
        Health::Degraded(Degradation::ContinuityUnknown) => "ContinuityUnknown",
        Health::Degraded(_) => "Degraded",
        Health::Unavailable(_) => "Unavailable",
        Health::Stopped(_) => "Stopped",
    };
    PublicRuntimeReport {
        report_kind: "runtime-diagnostic",
        schema_version: 1,
        source: "wmi-experimental",
        eligibility: "NotIssued",
        scope: "known native name selectors in every Windows session",
        stopped: true,
        stop_reason: if summary.cancelled {
            "Cancelled"
        } else if summary.unavailable {
            "SourceUnavailable"
        } else {
            "Deadline"
        },
        health_at_stop: health,
        historical_gap: summary.historical_gap,
        loss: summary.first_loss.map(loss_name),
        source_error: summary.last_error.map(error_name),
        failure_phase: summary.failure_phase.map(|phase| match phase {
            FailurePhase::Subscription => "Subscription",
            FailurePhase::Baseline => "Baseline",
            FailurePhase::Observation => "Observation",
            FailurePhase::Rescan => "Rescan",
        }),
        cleanup_ok: summary.cleanup_ok,
        generations: summary.generations,
        rescans: summary.rescans,
        received_events: summary.received.to_string(),
        evidence_records: summary.records,
        elapsed_ms: summary.elapsed.as_millis().to_string(),
        complete: summary.health_at_stop == Health::Healthy
            && !summary.historical_gap
            && !summary.cancelled
            && summary.cleanup_ok
            && summary.last_error.is_none(),
        latest_snapshot: summary
            .latest_snapshot
            .as_ref()
            .map(|report| report.value().clone()),
    }
}
impl PublicRuntimeReport {
    pub fn exit_code(&self) -> u8 {
        if self.complete {
            0
        } else {
            3
        }
    }
    pub fn json(&self) -> String {
        serde_json::to_string(self).expect("fixed runtime DTO serializes") + "\n"
    }
    pub fn text(&self) -> String {
        let mut text = format!("Anti-AI Guard runtime diagnostic\nSource {}\nHealth {}\nStopped {}\nHistorical gap {}\nCleanup {}\nEvents {}\nEvidence records {}\nEligibility {}\n",
            self.source, self.health_at_stop, self.stop_reason, self.historical_gap,
            self.cleanup_ok, self.received_events, self.evidence_records, self.eligibility);
        text.push_str(&format!(
            "Source error {}\nFailure phase {}\nLoss {}\n",
            self.source_error.unwrap_or("None"),
            self.failure_phase.unwrap_or("None"),
            self.loss.unwrap_or("None")
        ));
        if let Some(findings) = self
            .latest_snapshot
            .as_ref()
            .and_then(|report| report["findings"].as_array())
        {
            for finding in findings {
                text.push_str(&format!(
                    "Snapshot finding {} {} {}\n",
                    finding["tool_id"].as_str().unwrap_or("unknown"),
                    finding["evidence_class"].as_str().unwrap_or("Candidate"),
                    finding["action"].as_str().unwrap_or("RequestReview")
                ));
            }
        }
        text
    }
}
