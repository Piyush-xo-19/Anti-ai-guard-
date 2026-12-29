//! The words of the reports. Each stands here once, so text and JSON cannot differ, and one
//! that the program does not have does not compile. A renamed word is a changed format.
use super::*;

/// `Name: Enum { words of the enum; a word of the report alone }`
macro_rules! words {
    ($($name:ident: $from:ident { $($word:ident),+ $(; $own:ident)? })+) => {
        $(
            pub(super) enum $name {
                $($word,)+
                $($own)?
            }
            impl From<$from> for $name {
                fn from(value: $from) -> Self {
                    match value {
                        $($from::$word => Self::$word,)+
                    }
                }
            }
            impl fmt::Display for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str(match self {
                        $(Self::$word => stringify!($word),)+
                        $(Self::$own => stringify!($own),)?
                    })
                }
            }
            impl Serialize for $name {
                fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                    to.collect_str(self)
                }
            }
        )+
        #[cfg(test)]
        pub(super) const WORDS: &[&[&str]] =
            &[$(&[$(stringify!($word),)+ $(stringify!($own))?]),+];
    };
}

words! {
    Os: OperatingSystem { Windows10, Windows11, WindowsServer, Linux, Unknown }
    Arch: Architecture { X64, Arm64, X86, Unknown }
    Mode: InspectionMode { StandardUser, ElevatedDiagnostic, Unknown }
    ScopeType: ScopeKind { InstallationRoot, AllSessionProcesses }
    CollectorType: Collector { InstallationInventory, ProcessSnapshot, RuntimeEvents }
    CollectorState: CoverageState {
        Inspected, Partial, Unavailable, NotRequested, OutsideMilestone
    }
    Gap: GapReason {
        AccessDenied, ProcessExited, MissingStartIdentity, ScopeBoundary, BudgetExceeded,
        Cancelled, CollectorFailed, Unsupported, InvalidMetadata, MissingRoot, InvalidScope,
        SharingConflict, MissingBootIdentity, ProcessIdentityChanged,
        ArtifactIdentityUnavailable
    }
    Execution: ScanExecution { Finished, Partial, Failed, Cancelled }
    Coverage: CoverageSummary { InspectedRequestedScope, Incomplete, NotRequested }
    Source: ObservationSource { PackageMetadata, ExecutableArtifact, ProcessSnapshot }
    Evidence: EvidenceClass { InventoryIndicator, Candidate, Corroborated, ConfirmedSupported }
    State: ProcessState { AliveAtSnapshot, ExitedDuringEnrichment }
    ActionWire: SuggestedAction {
        InventoryOnly, NoAction, RequestReview, RequestClosureAndRescan, RecheckProcess
    }
    Reason: ActionReason {
        InstallationIsNotExecution, NoRecognizedIdentity, IdentityNeedsReview,
        NotACodingAssistant, SupportedAssistantObserved, ProcessNoLongerPresent,
        MissingProcessIdentity, ObservationOutsideScope, InvalidObservationSource;
        MissingSuggestion
    }
    ConcernReason: CoverageConcernReason {
        InvalidScanId, CollectorOutsideMilestone, UnrequestedRecord, ScanNotFinished,
        InvalidScope, DuplicateRequest, MissingRecord, DuplicateRecord, CollectorIncomplete,
        ObservationOutsideScope, MissingProcessIdentity, ProcessExited,
        InvalidObservationSource
    }
}
