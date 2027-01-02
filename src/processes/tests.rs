use super::*;
use std::collections::VecDeque;

struct Fake {
    rows: VecDeque<Row>,
    captures: usize,
    queries: usize,
    cancel_on_next: Option<std::sync::Arc<AtomicBool>>,
    failure: Option<GapReason>,
    metadata_failure: Option<GapReason>,
    start: Option<u64>,
    image: Option<PathBuf>,
    gaps: Vec<GapReason>,
    exited: bool,
    boot_id: Option<String>,
}
impl Fake {
    fn new() -> Self {
        Self {
            rows: VecDeque::from([
                row(1, "codex.exe"),
                row(2, "claude.exe"),
                row(3, "node.exe"),
            ]),
            captures: 0,
            queries: 0,
            cancel_on_next: None,
            failure: None,
            metadata_failure: None,
            start: Some(10),
            image: Some(PathBuf::from(if cfg!(windows) {
                r"C:\fixture\codex.exe"
            } else {
                "/fixture/codex.exe"
            })),
            gaps: vec![],
            exited: false,
            boot_id: None,
        }
    }
}
impl Provider for Fake {
    fn capture(&mut self) -> Result<Context, GapReason> {
        self.captures += 1;
        if let Some(reason) = self.failure {
            Err(reason)
        } else {
            Ok(Context {
                checkpoint: 1000,
                boot_id: self.boot_id.clone(),
            })
        }
    }
    fn next(&mut self) -> Result<Option<Row>, GapReason> {
        if let Some(cancel) = &self.cancel_on_next {
            cancel.store(true, Ordering::Relaxed);
        }
        Ok(self.rows.pop_front())
    }
    fn metadata(
        &mut self,
        _: u32,
        _budget: &mut EnrichmentBudget<'_>,
    ) -> Result<Metadata, GapReason> {
        self.queries += 1;
        if let Some(reason) = self.metadata_failure {
            return Err(reason);
        }
        Ok(Metadata {
            identity: None,
            start: self.start,
            image: self.image.clone(),
            state: if self.exited {
                ProcessState::ExitedDuringEnrichment
            } else {
                ProcessState::AliveAtSnapshot
            },
            gaps: self.gaps.clone(),
        })
    }
}
fn row(pid: u32, name: &str) -> Row {
    Row {
        pid,
        names: vec![name.into()],
        gap: None,
    }
}
fn request(limits: Limits) -> ProcessRequest {
    ProcessRequest::new(true, ScopeId(1), limits).unwrap()
}
fn run(fake: &mut Fake) -> ProcessResult {
    collect_with(
        &request(Limits::default()),
        &AtomicBool::new(false),
        None,
        fake,
    )
}

#[test]
fn a_slow_fingerprint_leaves_the_list_complete() {
    struct Slow(Fake);
    impl Provider for Slow {
        fn capture(&mut self) -> Result<Context, GapReason> {
            self.0.capture()
        }
        fn next(&mut self) -> Result<Option<Row>, GapReason> {
            self.0.next()
        }
        fn metadata(
            &mut self,
            pid: u32,
            budget: &mut EnrichmentBudget<'_>,
        ) -> Result<Metadata, GapReason> {
            // Longer than the whole time for the list.
            std::thread::sleep(Duration::from_millis(600));
            assert!(budget.deadline > Instant::now());
            self.0.metadata(pid, budget)
        }
    }
    let limits = Limits {
        max_elapsed: Duration::from_millis(500),
        ..Limits::default()
    };
    let cancelled = AtomicBool::new(false);
    let mut fake = Fake::new();
    // Without a path, the one fake image does not have to fit both names.
    fake.image = None;
    let result = collect_with(&request(limits), &cancelled, None, &mut Slow(fake));
    assert!(result.complete);
    assert_eq!(result.findings.len(), 2);
    assert!(!result.coverage.gaps.contains(&GapReason::BudgetExceeded));
}

#[test]
fn a_process_is_fingerprinted_once_and_a_failure_is_tried_again() {
    let seen = Mutex::new(BTreeMap::new());
    let failed = remembered(&seen, (1, 10), || {
        Err::<Option<u8>, _>(GapReason::BudgetExceeded)
    });
    assert_eq!(failed, Err(GapReason::BudgetExceeded));
    // Not recognized, for example because Windows denied the file at that moment.
    assert_eq!(remembered(&seen, (1, 10), || Ok(None)), Ok(None));
    assert_eq!(remembered(&seen, (1, 10), || Ok(Some(7))), Ok(Some(7)));
    let again = remembered(&seen, (1, 10), || panic!("read again"));
    assert_eq!(again, Ok(Some(7)));
    // The same process ID that started at another time is another program.
    assert_eq!(remembered(&seen, (1, 11), || Ok(Some(8))), Ok(Some(8)));
}

#[test]
fn cancellation_during_enumeration_stops_further_queries() {
    let flag = std::sync::Arc::new(AtomicBool::new(false));
    let mut fake = Fake::new();
    fake.cancel_on_next = Some(flag.clone());
    let result = collect_with(&request(Limits::default()), &flag, None, &mut fake);
    assert_eq!(result.execution, ScanExecution::Cancelled);
    assert!(result.coverage.gaps.contains(&GapReason::Cancelled));
    assert_eq!(fake.queries, 0);
    assert_eq!(result.queried, 0);
    assert!(result.findings.is_empty());
}

#[test]
fn zero_creation_time_is_a_missing_identity() {
    let mut fake = Fake::new();
    fake.boot_id = Some("fixture.boot".into());
    fake.start = Some(0);
    let result = run(&mut fake);
    assert!(result
        .coverage
        .gaps
        .contains(&GapReason::MissingStartIdentity));
    assert_eq!(result.execution, ScanExecution::Partial);
    let ObservationKind::Process { instance, .. } = &result.findings[0].observation.kind else {
        panic!("expected candidate");
    };
    assert_eq!(instance.start_time, None);
}

#[test]
fn cancellation_during_enrichment_stops_before_the_next_candidate() {
    struct CancellingProvider<'a> {
        inner: Fake,
        cancelled: &'a AtomicBool,
    }

    impl Provider for CancellingProvider<'_> {
        fn capture(&mut self) -> Result<Context, GapReason> {
            self.inner.capture()
        }

        fn next(&mut self) -> Result<Option<Row>, GapReason> {
            self.inner.next()
        }

        fn metadata(
            &mut self,
            pid: u32,
            budget: &mut EnrichmentBudget<'_>,
        ) -> Result<Metadata, GapReason> {
            let metadata = self.inner.metadata(pid, budget);
            self.cancelled.store(true, Ordering::Relaxed);
            metadata
        }
    }

    let cancelled = AtomicBool::new(false);
    let mut inner = Fake::new();
    inner.boot_id = Some("fixture.boot".into());
    let mut provider = CancellingProvider {
        inner,
        cancelled: &cancelled,
    };
    let result = collect_with(&request(Limits::default()), &cancelled, None, &mut provider);
    assert_eq!(result.execution, ScanExecution::Cancelled);
    assert_eq!(result.coverage.state, CoverageState::Partial);
    assert_eq!(result.coverage.gaps, vec![GapReason::Cancelled]);
    assert_eq!(result.enumerated, 1);
    assert_eq!(provider.inner.queries, 1);
    assert_eq!(provider.inner.rows.len(), 2);
}

#[test]
fn consent_cancel_and_zero_budgets_precede_native_capture() {
    assert!(ProcessRequest::new(false, ScopeId(1), Limits::default()).is_err());
    assert!(ProcessRequest::new(true, ScopeId(0), Limits::default()).is_err());
    let mut fake = Fake::new();
    let cancelled = collect_with(
        &request(Limits::default()),
        &AtomicBool::new(true),
        None,
        &mut fake,
    );
    assert_eq!(fake.captures, 0);
    assert_eq!(cancelled.execution, ScanExecution::Cancelled);
    for limits in [
        Limits {
            max_entries: 0,
            ..Limits::default()
        },
        Limits {
            max_candidates: 0,
            ..Limits::default()
        },
        Limits {
            max_elapsed: Duration::ZERO,
            ..Limits::default()
        },
    ] {
        let result = collect_with(&request(limits), &AtomicBool::new(false), None, &mut fake);
        assert_eq!(fake.captures, 0);
        assert!(result.coverage.gaps.contains(&GapReason::BudgetExceeded));
    }
}

#[test]
fn known_programs_are_candidates_and_interpreters_are_not() {
    let mut fake = Fake::new();
    fake.image = None;
    let result = run(&mut fake);
    assert_eq!(result.findings.len(), 2);
    assert_eq!(fake.queries, 2);
    assert_eq!(
        result.findings[0].observation.identity.class,
        EvidenceClass::Candidate
    );
    assert_eq!(result.findings[0].observation.identity.rule_match, None);
    assert!(result
        .coverage
        .gaps
        .contains(&GapReason::MissingBootIdentity));
    assert_eq!(
        crate::policy::suggest_action(&result.findings[0].observation).action,
        crate::policy::SuggestedAction::RequestReview
    );
    for name in [
        "node.exe",
        "npm.exe",
        "npx.exe",
        "python.exe",
        "git.exe",
        "echo codex.exe",
        "notcodex.exe",
        // GPT4All, but also any chat program that a participant wrote.
        "chat.exe",
        // LM Studio's command line, but also a service on many Intel laptops.
        "lms.exe",
    ] {
        assert_eq!(known_tool(OsStr::new(name)), None);
    }
}

#[test]
fn known_names_belong_to_one_tool_also_when_linux_cuts_them() {
    let mut seen = std::collections::BTreeSet::new();
    for (id, _, names) in KNOWN_TOOLS {
        for name in names {
            assert!(seen.insert(name.to_ascii_lowercase()), "{name}");
            let cut = &name[..name.len().min(15)];
            for name in [name, cut] {
                let tool = known_tool(OsStr::new(name));
                assert_eq!(tool.map(|(id, _)| id), Some(id), "{name}");
            }
        }
    }
    for name in ["koboldcpp-linu", "koboldcpp-linux-", "codex-x86_64-unk"] {
        assert_eq!(known_tool(OsStr::new(name)), None);
    }
}

#[test]
fn a_program_is_found_by_either_of_its_names() {
    for names in [["claude", "2.1.34"], ["node", "claude"]] {
        // Linux did not tell a third one.
        for gap in [None, Some(GapReason::AccessDenied)] {
            let mut fake = Fake::new();
            fake.boot_id = Some("fixture.boot".into());
            fake.image = Some("claude".into());
            let names = names.map(OsString::from).into();
            fake.rows = VecDeque::from([Row { pid: 7, names, gap }]);
            let result = run(&mut fake);
            let tool = result.findings[0].observation.identity.tool.as_ref();
            assert_eq!(tool.unwrap().id, "claude-code");
            // The finding says it all.
            assert!(result.complete && result.coverage.gaps.is_empty());
        }
    }
}

#[test]
fn a_program_with_an_unknown_name_may_be_any_tool() {
    let mut fake = Fake::new();
    fake.boot_id = Some("fixture.boot".into());
    fake.rows[2].gap = Some(GapReason::AccessDenied);
    fake.image = None;
    let result = run(&mut fake);
    assert_eq!(result.findings.len(), 2);
    assert_eq!(result.coverage.gaps, [GapReason::AccessDenied]);
    assert!(!result.complete);
}

#[test]
fn running_chat_apps_and_local_ai_are_named_candidates_for_review() {
    let programs = [
        ("chatgpt.exe", "chatgpt", ToolCategory::ChatAssistant),
        (
            "OLLAMA APP.EXE",
            "ollama",
            ToolCategory::LocalInferenceRuntime,
        ),
    ];
    let mut fake = Fake::new();
    fake.image = None;
    fake.rows = programs
        .iter()
        .zip(3..)
        .map(|((name, ..), pid)| row(pid, name))
        .collect();
    let result = run(&mut fake);
    assert_eq!(result.findings.len(), programs.len());
    for (finding, (_, id, category)) in result.findings.iter().zip(programs) {
        let identity = &finding.observation.identity;
        let tool = identity.tool.as_ref().unwrap();
        assert_eq!((tool.id.as_str(), tool.category), (id, category));
        assert_eq!(identity.class, EvidenceClass::Candidate);
        assert_eq!(identity.rule_match, None);
        assert_eq!(
            crate::policy::suggest_action(&finding.observation).action,
            crate::policy::SuggestedAction::RequestReview
        );
    }
}

#[test]
fn failed_snapshot_is_not_empty_success() {
    let mut fake = Fake::new();
    fake.failure = Some(GapReason::AccessDenied);
    let result = run(&mut fake);
    assert!(result.findings.is_empty());
    assert_eq!(result.execution, ScanExecution::Failed);
    assert_eq!(result.coverage.state, CoverageState::Unavailable);
    // Capture never supplied context: report the real failure, not an inferred
    // boot-capability verdict based on the fake provider's default value.
    assert_eq!(result.coverage.gaps, vec![GapReason::AccessDenied]);
}

#[test]
fn boot_capability_gap_does_not_depend_on_snapshot_contents() {
    for boot in [None, Some(" "), Some("fixture.boot-1")] {
        for basename in [None, Some("node.exe"), Some("codex.exe")] {
            let mut fake = Fake::new();
            fake.boot_id = boot.map(str::to_owned);
            fake.rows = basename.into_iter().map(|name| row(1, name)).collect();
            let result = run(&mut fake);
            let missing = boot.is_none_or(|id| id.trim().is_empty());
            assert_eq!(
                result.coverage.gaps,
                if missing {
                    vec![GapReason::MissingBootIdentity]
                } else {
                    vec![]
                }
            );
            assert_eq!(
                result.coverage.state,
                if missing {
                    CoverageState::Partial
                } else {
                    CoverageState::Inspected
                }
            );
            assert_eq!(
                result.execution,
                if missing {
                    ScanExecution::Partial
                } else {
                    ScanExecution::Finished
                }
            );
            assert_eq!(
                result.findings.len(),
                usize::from(basename == Some("codex.exe"))
            );
            assert_eq!(fake.queries, result.findings.len());
        }
    }
}

#[test]
fn exited_denied_and_changed_processes_remain_distinct() {
    for reason in [
        GapReason::ProcessExited,
        GapReason::AccessDenied,
        GapReason::ProcessIdentityChanged,
    ] {
        let mut fake = Fake::new();
        fake.metadata_failure = Some(reason);
        let result = run(&mut fake);
        assert!(result.coverage.gaps.contains(&reason));
        if reason == GapReason::AccessDenied {
            assert_eq!(result.findings.len(), 2);
            assert!(result
                .coverage
                .gaps
                .contains(&GapReason::MissingStartIdentity));
        } else {
            assert!(result.findings.is_empty());
        }
    }
    let mut fake = Fake::new();
    fake.exited = true;
    let result = run(&mut fake);
    assert_eq!(
        crate::policy::suggest_action(&result.findings[0].observation).action,
        crate::policy::SuggestedAction::RecheckProcess
    );
}

#[test]
fn a_scan_is_incomplete_only_if_it_may_have_missed_a_program() {
    use GapReason::*;
    let complete = |change: &dyn Fn(&mut Fake)| {
        let mut fake = Fake::new();
        fake.rows.truncate(1);
        change(&mut fake);
        run(&mut fake).complete
    };
    // The boot token is always missing here. This is a tool that runs from a USB stick.
    assert!(complete(&|fake| fake.gaps = vec![Unsupported]));
    for reason in [AccessDenied, CollectorFailed, ProcessExited] {
        assert!(complete(&|fake| fake.metadata_failure = Some(reason)));
    }
    assert!(!complete(
        &|fake| fake.metadata_failure = Some(ProcessIdentityChanged)
    ));
    assert!(!complete(
        &|fake| fake.image = Some("replacement.exe".into())
    ));
    assert!(!complete(&|fake| fake.rows[0].pid = 0));
    assert!(!complete(&|fake| fake.failure = Some(AccessDenied)));
}

#[test]
fn pid_reuse_and_image_races_cannot_reuse_snapshot_identity() {
    let mut newer = Fake::new();
    newer.start = Some(1001);
    newer.image = None;
    let mut replaced = Fake::new();
    replaced.image = Some(PathBuf::from("replacement.exe"));
    let mut malformed = Fake::new();
    malformed.image = Some(PathBuf::new());
    for mut fake in [newer, replaced, malformed] {
        let result = run(&mut fake);
        assert!(result.findings.is_empty());
        assert!(result
            .coverage
            .gaps
            .contains(&GapReason::ProcessIdentityChanged));
    }
}

#[test]
fn a_known_program_that_starts_during_the_scan_is_found() {
    let mut fake = Fake::new();
    fake.rows.truncate(1);
    fake.boot_id = Some("fixture.boot".into());
    fake.start = Some(1001);
    let result = run(&mut fake);
    assert_eq!(result.coverage.gaps, vec![]);
    let ObservationKind::Process { instance, .. } = &result.findings[0].observation.kind else {
        panic!("expected a program");
    };
    assert_eq!(instance.start_time, Some(1001));
}

#[test]
fn bounded_enumeration_discloses_truncation() {
    let result = collect_with(
        &request(Limits {
            max_entries: 1,
            ..Limits::default()
        }),
        &AtomicBool::new(false),
        None,
        &mut Fake::new(),
    );
    assert_eq!(result.enumerated, 1);
    assert!(result.coverage.gaps.contains(&GapReason::BudgetExceeded));
}

#[test]
fn installation_location_link_never_upgrades_process_identity() {
    let path = if cfg!(windows) {
        PathBuf::from("C:/fixture/")
    } else {
        PathBuf::from("/fixture")
    };
    let req = inventory::InventoryRequest::new(
        true,
        vec![inventory::InventoryRoot {
            path,
            kind: inventory::RootKind::BinDirectory,
        }],
        inventory::Limits::default(),
    )
    .unwrap();
    let installed = inventory::InventoryResult {
        scopes: vec![],
        coverage: vec![],
        execution: ScanExecution::Finished,
        probes: 1,
        bytes_read: 0,
        findings: vec![inventory::InstallationFinding {
            selector: "codex.exe",
            package_version: None,
            observation: Observation {
                scope: ScopeId(1),
                source: ObservationSource::ExecutableArtifact,
                kind: ObservationKind::Installation,
                identity: IdentityAssessment {
                    tool: Some(ToolIdentity {
                        id: "codex-cli".into(),
                        category: ToolCategory::CodingAssistant,
                    }),
                    class: EvidenceClass::Candidate,
                    rule_match: None,
                },
            },
        }],
    };
    let result = collect_with(
        &request(Limits::default()),
        &AtomicBool::new(false),
        Some(InventoryLink {
            request: &req,
            result: &installed,
        }),
        &mut Fake::new(),
    );
    assert_eq!(result.findings[0].installation_indicator, Some(0));
    assert_eq!(
        result.findings[0].observation.identity.class,
        EvidenceClass::Candidate
    );
    assert!(result.findings[0].observation.identity.rule_match.is_none());
}

#[test]
fn exact_entry_and_candidate_limits_do_not_claim_truncation() {
    for max_candidates in [1, 2] {
        for extra in [false, true] {
            let mut fake = Fake::new();
            fake.rows = VecDeque::from([row(1, "codex.exe")]);
            if extra {
                fake.rows.push_back(row(3, "node.exe"));
            }
            let result = collect_with(
                &request(Limits {
                    max_entries: 1,
                    max_candidates,
                    ..Limits::default()
                }),
                &AtomicBool::new(false),
                None,
                &mut fake,
            );
            assert_eq!(
                result.coverage.gaps.contains(&GapReason::BudgetExceeded),
                extra
            );
            assert_eq!(result.complete, !extra);
            assert_eq!(result.enumerated, 1);
            assert_eq!(result.queried, 1);
        }
    }
    let mut fake = Fake::new();
    fake.rows = VecDeque::from([row(1, "codex.exe")]);
    let result = collect_with(
        &request(Limits {
            max_entries: 10,
            max_candidates: 1,
            ..Limits::default()
        }),
        &AtomicBool::new(false),
        None,
        &mut fake,
    );
    assert!(!result.coverage.gaps.contains(&GapReason::BudgetExceeded));
    assert_eq!(result.findings.len(), 1);
    assert!(result
        .coverage
        .gaps
        .contains(&GapReason::MissingBootIdentity));
}

#[test]
fn available_boot_identity_is_attached_without_fabricating_a_fallback() {
    let mut fake = Fake::new();
    fake.boot_id = Some("fixture.boot-1".into());
    let result = run(&mut fake);
    assert!(!result
        .coverage
        .gaps
        .contains(&GapReason::MissingBootIdentity));
    let ObservationKind::Process { instance, .. } = &result.findings[0].observation.kind else {
        panic!("process fixture")
    };
    assert_eq!(instance.boot_id.as_deref(), Some("fixture.boot-1"));
    assert!(instance.has_stable_identity());
    let fallback = run(&mut Fake::new());
    assert!(fallback
        .coverage
        .gaps
        .contains(&GapReason::MissingBootIdentity));
}
