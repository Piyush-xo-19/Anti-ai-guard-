//! Whether a running program is exactly one of the versions in the catalog. Its file is only
//! read, and only if it has the size of one of them.
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::inspect;

use crate::{catalog, model::*, processes::EnrichmentBudget};
use ring::digest::{Context, SHA256};
use std::fs::File;
use std::io::Read;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// A finished fingerprint as the catalog writes it.
fn hex(hash: Context) -> String {
    let digest = hash.finish();
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Locked install locations such as the WindowsApps folder deny this token. Treat
/// that like an unpinned artifact: the process stays a review candidate and the
/// snapshot's coverage is unaffected. Every other failure stays a gap.
pub(crate) fn unless_denied<T>(opened: Result<T, GapReason>) -> Result<Option<T>, GapReason> {
    match opened {
        Ok(value) => Ok(Some(value)),
        Err(GapReason::AccessDenied) => Ok(None),
        Err(reason) => Err(reason),
    }
}

/// `open` gives the program's file, and what has to stay open so that nobody replaces it
/// meanwhile. `runs` says whether the program runs this very file, now.
pub(crate) fn matching(
    catalog: &catalog::Catalog,
    budget: &mut EnrichmentBudget<'_>,
    open: impl FnOnce() -> Result<(File, Vec<File>), GapReason>,
    runs: impl Fn(&File) -> Result<bool, GapReason>,
) -> Result<Option<IdentityAssessment>, GapReason> {
    let stop = || {
        if budget.cancelled.load(Ordering::Relaxed) {
            Err(GapReason::Cancelled)
        } else if Instant::now() >= budget.deadline {
            Err(GapReason::BudgetExceeded)
        } else {
            Ok(())
        }
    };
    stop()?;
    let pins = || catalog.pins(budget.selected_tool_id);
    if pins().next().is_none() {
        return Ok(None);
    }
    let Some((mut file, _guards)) = unless_denied(open())? else {
        return Ok(None);
    };
    let about = file.metadata().map_err(|_| GapReason::CollectorFailed)?;
    let bytes = about.len();
    // Avoid reading any content when no reviewed pin has this exact size.
    if !pins().any(|pin| pin.bytes == bytes) {
        return Ok(None);
    }
    if bytes > *budget.remaining_artifact_bytes {
        return Err(GapReason::BudgetExceeded);
    }
    if !runs(&file)? {
        return Err(GapReason::ArtifactIdentityUnavailable);
    }
    let mut hash = Context::new(&SHA256);
    let mut buffer = [0u8; 65536];
    let mut read = 0u64;
    loop {
        stop()?;
        let length = file
            .read(&mut buffer)
            .map_err(|_| GapReason::CollectorFailed)?;
        if length == 0 {
            break;
        }
        *budget.remaining_artifact_bytes = budget
            .remaining_artifact_bytes
            .checked_sub(length as u64)
            .ok_or(GapReason::BudgetExceeded)?;
        read += length as u64;
        if read > bytes {
            return Err(GapReason::InvalidMetadata);
        }
        hash.update(&buffer[..length]);
    }
    stop()?;
    if read != bytes || !runs(&file)? {
        return Err(GapReason::ProcessIdentityChanged);
    }
    let digest = hex(hash);
    let found = pins().find(|pin| pin.bytes == bytes && pin.sha256 == digest);
    Ok(found.map(|pin| catalog::assessment(pin, catalog)))
}

/// The built-in catalog, in which every version is this file.
#[cfg(test)]
pub(crate) fn catalog_of(file: &[u8]) -> catalog::Catalog {
    let text = include_str!("../../catalog/artifacts.json");
    let mut catalog: catalog::Catalog = serde_json::from_str(text).unwrap();
    let mut hash = Context::new(&SHA256);
    hash.update(file);
    let digest = hex(hash);
    for pin in &mut catalog.artifacts {
        (pin.bytes, pin.sha256) = (file.len() as u64, digest.clone());
    }
    catalog
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use std::cell::Cell;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    /// The file `abc`.
    fn open() -> Result<(File, Vec<File>), GapReason> {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("guard-file-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, "abc").unwrap();
        let file = File::open(&path).unwrap();
        // It stays readable while it is open.
        std::fs::remove_file(path).unwrap();
        Ok((file, vec![]))
    }

    /// The rule for a program with Codex's name, and how many bytes of its file were read.
    /// `change` can take something from the ten bytes and ten seconds that it may use.
    fn look(
        catalog: &Catalog,
        change: impl FnOnce(&mut EnrichmentBudget<'_>),
        open: impl FnOnce() -> Result<(File, Vec<File>), GapReason>,
        runs: impl Fn(&File) -> Result<bool, GapReason>,
    ) -> (Result<Option<String>, GapReason>, u64) {
        let mut room = 10;
        let mut budget = EnrichmentBudget {
            cancelled: &AtomicBool::new(false),
            deadline: Instant::now() + Duration::from_secs(10),
            selected_tool_id: "codex-cli",
            expected_basename: "codex".as_ref(),
            checkpoint: 0,
            remaining_artifact_bytes: &mut room,
        };
        change(&mut budget);
        let before = *budget.remaining_artifact_bytes;
        let found = matching(catalog, &mut budget, open, runs);
        let rule = found.map(|found| found.map(|tool| tool.rule_match.unwrap().rule_id));
        (rule, before - room)
    }

    #[test]
    fn a_program_is_a_known_version_only_if_its_whole_file_is_the_same() {
        let rule = if cfg!(windows) {
            "codex-win-x64-0.166.0-sha256-v1"
        } else {
            "codex-linux-x64-0.166.0-sha256-v1"
        };
        let same = look(&catalog_of(b"abc"), |_| (), open, |_| Ok(true));
        assert_eq!(same, (Ok(Some(rule.into())), 3));
        let mut other = catalog_of(b"abc");
        for pin in &mut other.artifacts {
            pin.sha256.replace_range(63.., "e");
        }
        let changed = look(&other, |_| (), open, |_| Ok(true));
        assert_eq!(changed, (Ok(None), 3));
        // A file of another size is not read at all.
        let longer = look(&catalog_of(b"abcd"), |_| (), open, |_| Ok(true));
        assert_eq!(longer, (Ok(None), 0));
    }

    #[test]
    fn a_program_has_to_run_the_file_before_and_after_it_is_read() {
        let never = look(&catalog_of(b"abc"), |_| (), open, |_| Ok(false));
        assert_eq!(never, (Err(GapReason::ArtifactIdentityUnavailable), 0));
        let once = Cell::new(true);
        let changed = look(
            &catalog_of(b"abc"),
            |_| (),
            open,
            |_| Ok(once.replace(false)),
        );
        assert_eq!(changed, (Err(GapReason::ProcessIdentityChanged), 3));
    }

    #[test]
    fn no_file_is_opened_without_a_reason_or_time_for_it() {
        let opened = || -> Result<(File, Vec<File>), GapReason> { panic!("opened") };
        let runs = |_: &File| Ok(true);
        let stopped =
            |budget: &mut EnrichmentBudget<'_>| budget.cancelled.store(true, Ordering::Relaxed);
        let late = |budget: &mut EnrichmentBudget<'_>| budget.deadline = Instant::now();
        let other = |budget: &mut EnrichmentBudget<'_>| budget.selected_tool_id = "ollama";
        let small = |budget: &mut EnrichmentBudget<'_>| *budget.remaining_artifact_bytes = 2;
        let catalog = catalog_of(b"abc");
        let gap = |reason| (Err(reason), 0);
        assert_eq!(
            look(&catalog, stopped, opened, runs),
            gap(GapReason::Cancelled)
        );
        assert_eq!(
            look(&catalog, late, opened, runs),
            gap(GapReason::BudgetExceeded)
        );
        assert_eq!(look(&catalog, other, opened, runs), (Ok(None), 0));
        assert_eq!(
            look(&catalog, small, open, runs),
            gap(GapReason::BudgetExceeded)
        );
    }

    #[test]
    fn a_denied_image_location_is_an_unconfirmed_candidate_not_a_gap() {
        assert_eq!(unless_denied::<()>(Err(GapReason::AccessDenied)), Ok(None));
        assert_eq!(unless_denied(Ok(7)), Ok(Some(7)));
        for reason in [
            GapReason::SharingConflict,
            GapReason::ScopeBoundary,
            GapReason::MissingRoot,
            GapReason::CollectorFailed,
        ] {
            assert_eq!(unless_denied::<()>(Err(reason)), Err(reason));
        }
    }

    #[test]
    fn a_fingerprint_matches_the_standard_vectors_in_any_pieces() {
        for (input, expected) in [
            (
                b"".as_slice(),
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                b"abc".as_slice(),
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
        ] {
            let mut hash = Context::new(&SHA256);
            for byte in input {
                hash.update(&[*byte]);
            }
            assert_eq!(hex(hash), expected);
        }
    }
}
