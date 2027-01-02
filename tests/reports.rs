use anti_ai_guard::{
    model::*,
    parse_args, policy, report,
    scan::{self, Metrics, ScanResult},
    Command,
};
use std::sync::atomic::AtomicBool;

fn fixture() -> ScanResult {
    let scope = ScopeId(1);
    let target = CoverageTarget {
        collector: Collector::InstallationInventory,
        scope,
    };
    ScanResult {
        diagnostic: policy::evaluate(Snapshot {
            scan_id: "scan-1234-1".into(),
            observed_at_ms: 1234,
            platform: Platform {
                os: OperatingSystem::Windows11,
                build: Some("26200".into()),
                architecture: Architecture::X64,
                inspection_mode: InspectionMode::StandardUser,
            },
            scopes: vec![DeclaredScope {
                id: scope,
                kind: ScopeKind::InstallationRoot,
                label: "private-folder-fake-secret".into(),
            }],
            requested: vec![target],
            execution: ScanExecution::Finished,
            coverage: vec![CollectorCoverage {
                target,
                state: CoverageState::Inspected,
                gaps: vec![],
            }],
            observations: vec![Observation {
                scope,
                source: ObservationSource::PackageMetadata,
                kind: ObservationKind::Installation,
                identity: IdentityAssessment {
                    tool: Some(ToolIdentity {
                        id: "codex-cli".into(),
                        category: ToolCategory::CodingAssistant,
                    }),
                    class: EvidenceClass::Candidate,
                    rule_match: None,
                },
            }],
        }),
        metrics: Metrics::default(),
        location_links: vec![],
        processes_complete: false,
    }
}

#[test]
fn text_and_json_share_identity_action_scope_and_coverage() {
    let result = fixture();
    let public = report::project(&result);
    let json: serde_json::Value = serde_json::from_str(&public.json()).unwrap();
    let text = public.text();
    assert_eq!(&json, public.value());
    assert_eq!(json["eligibility"], "NotIssued");
    assert_eq!(json["findings"][0]["action"], "InventoryOnly");
    assert_eq!(
        json["findings"][0]["indicator_rule_id"],
        "npm-package-name-indicators-v1"
    );
    for token in [
        "scan-1234-1",
        "InspectedRequestedScope",
        "Candidate",
        "InventoryOnly",
        "codex-cli",
        "26200",
    ] {
        assert!(text.contains(token));
    }
    assert_eq!(public.exit_code(), 0);
}

#[test]
fn a_start_time_on_linux_is_no_windows_time() {
    for (os, build, creation) in [
        (OperatingSystem::Windows11, "26200", "918273".into()),
        (OperatingSystem::Linux, "24.04", serde_json::Value::Null),
    ] {
        let mut result = fixture();
        let snapshot = &mut result.diagnostic.snapshot;
        snapshot.platform.os = os;
        snapshot.platform.build = Some(build.into());
        snapshot.observations[0].kind = ObservationKind::Process {
            instance: ProcessInstance {
                boot_id: Some("fixture.boot".into()),
                pid: 77,
                start_time: Some(918273),
            },
            state: ProcessState::AliveAtSnapshot,
        };
        let public = report::project(&result);
        assert_eq!(public.value()["platform"]["build"], build);
        let process = &public.value()["findings"][0]["process"];
        assert_eq!(process["creation_filetime"], creation);
        assert_eq!(process["boot_identity_available"], true);
    }
}

#[test]
fn all_free_text_identity_labels_builds_and_rule_strings_are_minimized() {
    let mut result = fixture();
    let secret = "fake-private-token-7c6";
    result.diagnostic.snapshot.scan_id = secret.into();
    result.diagnostic.snapshot.platform.build = Some(secret.into());
    result.diagnostic.snapshot.observations[0]
        .identity
        .tool
        .as_mut()
        .unwrap()
        .id = secret.into();
    result.diagnostic.snapshot.observations[0]
        .identity
        .rule_match = Some(RuleMatch {
        catalog_version: secret.into(),
        rule_id: secret.into(),
        rule_version: secret.into(),
        approval: RuleApproval::Unreviewed,
    });
    let public = report::project(&result);
    for text in [public.json(), public.text()] {
        assert!(!text.contains(secret));
        assert!(!text.contains("private-folder-fake-secret"));
    }
    assert_eq!(public.value()["findings"][0]["tool_id"], "unknown");
    assert_eq!(public.value()["platform"]["build"], serde_json::Value::Null);
}

#[test]
fn incomplete_empty_reports_and_cancellation_cannot_look_complete() {
    for execution in [
        ScanExecution::Partial,
        ScanExecution::Failed,
        ScanExecution::Cancelled,
    ] {
        let mut result = fixture();
        result.diagnostic.snapshot.observations.clear();
        result.diagnostic.snapshot.execution = execution;
        result.diagnostic = policy::evaluate(result.diagnostic.snapshot);
        let public = report::project(&result);
        assert_eq!(public.exit_code(), 3);
        assert_eq!(public.value()["coverage"], "Incomplete");
        assert!(public.text().contains(&format!("{execution:?}")));
        assert_eq!(public.value()["eligibility"], "NotIssued");
    }
}

#[test]
fn oversized_reports_are_bounded_and_explicitly_incomplete() {
    let mut result = fixture();
    let observation = result.diagnostic.snapshot.observations[0].clone();
    result.diagnostic.snapshot.observations = vec![observation; 600];
    result.diagnostic = policy::evaluate(result.diagnostic.snapshot);
    let public = report::project(&result);
    assert_eq!(public.value()["findings"].as_array().unwrap().len(), 512);
    assert_eq!(public.value()["report_truncated"], true);
    assert_eq!(public.exit_code(), 3);
    assert!(public.text().contains("ReportTruncated"));
    assert!(public.json().len() < 1024 * 1024);
}

#[test]
fn invalid_combined_scope_is_rejected_before_process_collection() {
    let args = ["scan", "--consent", "--processes", "--bin-root", "relative"];
    let Command::Collect(options) = parse_args(args.map(Into::into)).unwrap() else {
        panic!("collection expected");
    };
    assert!(scan::run(options, None, &AtomicBool::new(false)).is_err());
}

#[test]
fn pre_cancelled_scan_returns_explicit_cancelled_scopes_without_native_collection() {
    let Command::Collect(options) =
        parse_args(["scan", "--consent", "--processes"].map(Into::into)).unwrap()
    else {
        panic!("collection expected");
    };
    let result = scan::run(options, None, &AtomicBool::new(true)).unwrap();
    assert_eq!(
        result.diagnostic.snapshot.execution,
        ScanExecution::Cancelled
    );
    assert_eq!(result.metrics.process_entries, 0);
    assert_eq!(report::project(&result).exit_code(), 3);
}

#[test]
fn bad_path_environment_is_ignored_without_opt_in_and_rejected_with_it() {
    let args = ["scan", "--consent", "--processes", "--include-path"];
    let Command::Collect(options) = parse_args(args.map(Into::into)).unwrap() else {
        panic!("collection expected");
    };
    assert!(scan::run(
        options,
        Some(std::ffi::OsStr::new("relative")),
        &AtomicBool::new(false)
    )
    .is_err());
    let Command::Collect(options) =
        parse_args(["scan", "--consent", "--processes"].map(Into::into)).unwrap()
    else {
        panic!("collection expected");
    };
    assert!(scan::run(
        options,
        Some(std::ffi::OsStr::new("relative")),
        &AtomicBool::new(true)
    )
    .is_ok());
}

#[path = "../examples/support/report_fixture.rs"]
mod published_synthetic;

#[test]
fn published_schema_v2_fixture_matches_json_and_text_golden_files() {
    let public = report::project(&published_synthetic::fixture());
    assert_eq!(public.value()["schema_version"], 2);
    assert_eq!(
        public.json(),
        include_str!("../docs/examples/diagnostic.synthetic.json").replace("\r\n", "\n")
    );
    assert_eq!(
        public.text(),
        include_str!("../docs/examples/diagnostic.synthetic.txt").replace("\r\n", "\n")
    );
    assert_eq!(public.exit_code(), 3);
}

#[test]
fn filetime_identity_survives_standard_json_consumers_without_rounding() {
    for time in [133000000000000001_u64, 133000000000000002, u64::MAX] {
        let mut result = published_synthetic::fixture();
        let ObservationKind::Process { instance, .. } =
            &mut result.diagnostic.snapshot.observations[1].kind
        else {
            panic!("process fixture")
        };
        instance.start_time = Some(time);
        let parsed: serde_json::Value =
            serde_json::from_str(&report::project(&result).json()).unwrap();
        let wire_time = parsed["findings"][1]["process"]["creation_filetime"]
            .as_str()
            .unwrap();
        assert_eq!(wire_time.parse::<u64>().unwrap(), time);
        assert_eq!(wire_time, time.to_string());
    }
}

#[test]
fn known_identity_limit_is_distinct_from_operational_gaps_without_weakening_coverage() {
    fn boot_only() -> ScanResult {
        let mut result = published_synthetic::fixture();
        result.diagnostic.snapshot.coverage[1].gaps = vec![GapReason::MissingBootIdentity];
        result.diagnostic = policy::evaluate(result.diagnostic.snapshot);
        result
    }
    let healthy = report::project(&boot_only());
    assert_eq!(healthy.value()["operational_gaps"], false);
    assert_eq!(healthy.value()["coverage"], "Incomplete");
    assert_eq!(healthy.value()["collection_execution"], "Partial");
    assert_eq!(healthy.value()["eligibility"], "NotIssued");
    assert_eq!(healthy.exit_code(), 3);
    for gap in [
        GapReason::AccessDenied,
        GapReason::ProcessExited,
        GapReason::MissingStartIdentity,
        GapReason::ScopeBoundary,
        GapReason::BudgetExceeded,
        GapReason::Cancelled,
        GapReason::CollectorFailed,
        GapReason::Unsupported,
        GapReason::InvalidMetadata,
        GapReason::MissingRoot,
        GapReason::InvalidScope,
        GapReason::SharingConflict,
        GapReason::ProcessIdentityChanged,
        GapReason::ArtifactIdentityUnavailable,
    ] {
        let mut result = boot_only();
        result.diagnostic.snapshot.coverage[1].gaps.push(gap);
        result.diagnostic = policy::evaluate(result.diagnostic.snapshot);
        assert_eq!(
            report::project(&result).value()["operational_gaps"],
            true,
            "{gap:?}"
        );
    }
    for execution in [ScanExecution::Failed, ScanExecution::Cancelled] {
        let mut result = boot_only();
        result.diagnostic.snapshot.execution = execution;
        result.diagnostic = policy::evaluate(result.diagnostic.snapshot);
        assert_eq!(report::project(&result).value()["operational_gaps"], true);
    }
    let mut result = boot_only();
    let ObservationKind::Process { instance, .. } =
        &mut result.diagnostic.snapshot.observations[1].kind
    else {
        panic!("process fixture")
    };
    instance.start_time = None;
    result.diagnostic = policy::evaluate(result.diagnostic.snapshot);
    assert_eq!(report::project(&result).value()["operational_gaps"], true);
    let complete = report::project(&fixture());
    assert_eq!(complete.value()["operational_gaps"], false);
    assert_eq!(complete.exit_code(), 0);
}

#[test]
fn reported_boot_availability_agrees_with_normalized_identity() {
    for (boot, expected) in [
        (None, false),
        (Some(""), false),
        (Some(" \t\r\n"), false),
        (Some("\u{2003}"), false),
        (Some(" fixture.boot "), true),
    ] {
        let mut result = published_synthetic::fixture();
        let ObservationKind::Process { instance, .. } =
            &mut result.diagnostic.snapshot.observations[1].kind
        else {
            panic!("process fixture")
        };
        instance.boot_id = boot.map(str::to_owned);
        assert_eq!(instance.has_boot_identity(), expected);
        assert_eq!(instance.has_stable_identity(), expected);
        result.diagnostic = policy::evaluate(result.diagnostic.snapshot);
        let public = report::project(&result);
        assert_eq!(
            public.value()["findings"][1]["process"]["boot_identity_available"],
            expected
        );
        if !expected {
            assert_eq!(
                public.value()["findings"][1]["reason"],
                "MissingProcessIdentity"
            );
            assert_eq!(public.value()["findings"][1]["action"], "RequestReview");
        }
        assert!(!public.json().contains("fixture.boot"));
    }
}

#[test]
fn public_artifact_references_are_allowlisted_not_arbitrary_upstream_strings() {
    let catalog: serde_json::Value =
        serde_json::from_str(include_str!("../catalog/windows-artifacts.json")).unwrap();
    let pin = &catalog["artifacts"][0];
    let mut result = published_synthetic::fixture();
    let identity = &mut result.diagnostic.snapshot.observations[1].identity;
    identity.class = EvidenceClass::Corroborated;
    identity.rule_match = Some(RuleMatch {
        catalog_version: catalog["catalog_version"].as_str().unwrap().into(),
        rule_id: pin["rule_id"].as_str().unwrap().into(),
        rule_version: pin["rule_version"].as_str().unwrap().into(),
        approval: RuleApproval::DiagnosticClosure,
    });
    result.diagnostic = policy::evaluate(result.diagnostic.snapshot);
    let public = report::project(&result);
    assert_eq!(
        public.value()["findings"][1]["artifact_rule_id"],
        pin["rule_id"]
    );
    assert!(public.text().contains(pin["rule_id"].as_str().unwrap()));
    result.diagnostic.snapshot.observations[1]
        .identity
        .rule_match
        .as_mut()
        .unwrap()
        .rule_id = "fake-secret-upstream-rule".into();
    result.diagnostic = policy::evaluate(result.diagnostic.snapshot);
    let public = report::project(&result);
    assert!(public.value()["findings"][1]
        .get("artifact_rule_id")
        .is_none());
    assert!(!public.json().contains("fake-secret"));
    assert!(!public.text().contains("fake-secret"));
}
