//! A positive/negative check that a program runs the very file that was read.
use super::matching;
use crate::{catalog, inventory, model::*, processes::EnrichmentBudget};
use std::{ffi::c_void, fs::File, os::windows::io::AsRawHandle, path::Path};
type Handle = *mut c_void;
type Query = unsafe extern "system" fn(Handle, u32, *mut c_void, u32, *mut u32) -> i32;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
    fn GetCurrentProcess() -> Handle;
    fn WaitForSingleObject(handle: Handle, millis: u32) -> u32;
}
fn query() -> Result<Query, GapReason> {
    let name: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
    // SAFETY: already loaded OS module, fixed export; no DLL search path.
    let module = unsafe { GetModuleHandleW(name.as_ptr()) };
    if module.is_null() {
        return Err(GapReason::Unsupported);
    }
    let address = unsafe { GetProcAddress(module, c"NtQueryInformationProcess".as_ptr().cast()) };
    if address.is_null() {
        return Err(GapReason::Unsupported);
    }
    Ok(unsafe { std::mem::transmute::<*mut c_void, Query>(address) })
}
fn mapped(process: Handle, mut file: Handle) -> Result<bool, GapReason> {
    let query = query()?;
    let mut returned = 0;
    // Class 44 is a native compatibility capability, not a documented Win32
    // identity guarantee. It consumes the opened file handle as input. Only
    // exact success is positive; all unknown statuses reject strong identity.
    let status = unsafe {
        query(
            process,
            44,
            (&mut file as *mut Handle).cast(),
            std::mem::size_of::<Handle>() as u32,
            &mut returned,
        )
    };
    match status as u32 {
        0 => Ok(true),
        0xc0000001 => Ok(false),
        0xc0000022 => Err(GapReason::AccessDenied),
        _ => Err(GapReason::ArtifactIdentityUnavailable),
    }
}
/// Which version of the catalog a program is. `path` is where Windows says that its file is.
pub(crate) fn inspect(
    process: Handle,
    path: &Path,
    budget: &mut EnrichmentBudget<'_>,
) -> Result<Option<IdentityAssessment>, GapReason> {
    // A native class that succeeds for both target and this unrelated scanner
    // is not an identity test. Require the negative control as well as positive.
    let runs = |file: &File| {
        let file = file.as_raw_handle();
        // SAFETY: the caller keeps the process open.
        let (own, state) = unsafe { (GetCurrentProcess(), WaitForSingleObject(process, 0)) };
        const STILL_RUNS: u32 = 258;
        Ok(mapped(process, file)? && !mapped(own, file)? && state == STILL_RUNS)
    };
    matching(
        catalog::get()?,
        budget,
        || inventory::open_image(path),
        runs,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_binding_rejects_an_identical_file_copy() {
        use std::os::windows::fs::OpenOptionsExt;
        let current = std::env::current_exe().unwrap();
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/image-binding-fixture");
        std::fs::create_dir_all(&base).unwrap();
        let copy = base.join(format!("copy-{}.exe", std::process::id()));
        std::fs::copy(&current, &copy).unwrap();
        let open = |p: &Path| {
            std::fs::OpenOptions::new()
                .access_mode(0x001000a1)
                .share_mode(1)
                .open(p)
                .unwrap()
        };
        let original = open(&current);
        let duplicate = open(&copy);
        let process = unsafe { GetCurrentProcess() };
        assert!(mapped(process, original.as_raw_handle()).unwrap());
        assert!(!mapped(process, duplicate.as_raw_handle()).unwrap());
        drop(duplicate);
        std::fs::remove_file(copy).unwrap();
    }
}

#[test]
#[ignore = "explicit opt-in pinned official Windows artifact lab; never a default fixture"]
fn pinned_native_lab() {
    use ring::digest::{Context, SHA256};
    use std::{io::Read, os::windows::ffi::OsStrExt, sync::atomic::AtomicBool};
    assert_eq!(
        std::env::var("GUARD_PINNED_LAB_CONSENT").as_deref(),
        Ok("yes"),
        "explicit lab consent required"
    );
    let path = std::path::PathBuf::from(
        std::env::var_os("GUARD_PINNED_LAB_ARTIFACT").expect("pinned lab path required"),
    );
    let catalog = catalog::get().unwrap();
    let rule = std::env::var("GUARD_PINNED_LAB_RULE").expect("explicit catalog rule required");
    let pin = catalog
        .artifacts
        .iter()
        .find(|p| p.rule_id == rule)
        .expect("unknown lab rule; refusing launch");
    let mut artifact = inventory::open_image(&path).expect("guarded lab artifact unavailable");
    assert_eq!(
        artifact.0.metadata().unwrap().len(),
        pin.bytes,
        "lab artifact size mismatch"
    );
    let mut hash = Context::new(&SHA256);
    let mut buffer = [0; 65536];
    loop {
        let n = artifact.0.read(&mut buffer).unwrap();
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    let digest = super::hex(hash);
    assert!(
        digest == pin.sha256,
        "lab artifact digest mismatch; refusing launch"
    );
    #[repr(C)]
    struct Startup {
        size: u32,
        reserved: *mut u16,
        desktop: *mut u16,
        title: *mut u16,
        x: u32,
        y: u32,
        xsize: u32,
        ysize: u32,
        xchars: u32,
        ychars: u32,
        fill: u32,
        flags: u32,
        show: u16,
        reserved2: u16,
        bytes: *mut u8,
        input: Handle,
        output: Handle,
        error: Handle,
    }
    #[repr(C)]
    struct Process {
        process: Handle,
        thread: Handle,
        pid: u32,
        tid: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateProcessW(
            application: *const u16,
            command: *mut u16,
            process_attributes: *mut c_void,
            thread_attributes: *mut c_void,
            inherit: i32,
            flags: u32,
            environment: *mut c_void,
            cwd: *const u16,
            startup: *mut Startup,
            process: *mut Process,
        ) -> i32;
        fn ResumeThread(thread: Handle) -> u32;
        fn TerminateProcess(process: Handle, code: u32) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }
    struct OwnedLab(Process);
    impl Drop for OwnedLab {
        fn drop(&mut self) {
            unsafe {
                // Cleanup affects ONLY the exact process created by this opt-in test.
                ResumeThread(self.0.thread);
                if WaitForSingleObject(self.0.process, 10000) != 0 {
                    TerminateProcess(self.0.process, 1);
                    WaitForSingleObject(self.0.process, 5000);
                }
                CloseHandle(self.0.thread);
                CloseHandle(self.0.process);
            }
        }
    }
    let application: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut command: Vec<u16> = std::iter::once('"' as u16)
        .chain(path.as_os_str().encode_wide())
        .chain("\" --version\0".encode_utf16())
        .collect();
    let mut startup: Startup = unsafe { std::mem::zeroed() };
    startup.size = std::mem::size_of::<Startup>() as u32;
    let mut process: Process = unsafe { std::mem::zeroed() };
    // Start only the already pinned artifact, suspended for deterministic image
    // observation. It makes no paid/model request. Normal scanner never launches.
    assert_ne!(
        unsafe {
            CreateProcessW(
                application.as_ptr(),
                command.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
                0x08000004,
                std::ptr::null_mut(),
                std::ptr::null(),
                &mut startup,
                &mut process,
            )
        },
        0,
        "owned lab process creation failed"
    );
    let owned = OwnedLab(process);
    let request = crate::processes::ProcessRequest::new(
        true,
        ScopeId(1),
        crate::processes::Limits {
            max_elapsed: std::time::Duration::from_secs(10),
            ..Default::default()
        },
    )
    .unwrap();
    let result = crate::processes::collect(&request, &AtomicBool::new(false), None);
    let finding=result.findings.iter().find(|f|matches!(&f.observation.kind,ObservationKind::Process{instance,..} if instance.pid==owned.0.pid)).expect("owned pinned process was not observed");
    assert_eq!(
        finding.observation.identity.class,
        EvidenceClass::Corroborated
    );
    assert_eq!(
        finding.observation.identity.tool.as_ref().unwrap().id,
        pin.tool_id
    );
    assert_eq!(
        finding
            .observation
            .identity
            .rule_match
            .as_ref()
            .unwrap()
            .rule_id,
        pin.rule_id
    );
    let action = crate::policy::suggest_action(&finding.observation);
    assert_eq!(
        action.action,
        crate::policy::SuggestedAction::RequestClosureAndRescan
    );
    assert!(catalog::public_match(&finding.observation.identity).is_some());
    let diagnostic = crate::policy::evaluate(Snapshot {
        scan_id: "scan-1-1".into(),
        observed_at_ms: 0,
        platform: crate::platform::current(),
        scopes: vec![result.scope.clone()],
        requested: vec![result.coverage.target],
        execution: result.execution,
        coverage: vec![result.coverage.clone()],
        observations: vec![finding.observation.clone()],
    });
    assert_eq!(
        diagnostic.eligibility,
        crate::policy::Eligibility::NotIssued
    );
    let public = crate::report::project(&crate::scan::ScanResult {
        diagnostic,
        metrics: Default::default(),
        location_links: vec![],
        processes_complete: result.complete,
    });
    assert_eq!(
        public.value()["findings"][0]["artifact_rule_id"],
        pin.rule_id
    );
    assert!(public.text().contains(&pin.rule_id));
    println!("PINNED_LAB_CASE result=PASS tool={} version={} evidence=Corroborated action=RequestClosureAndRescan eligibility=NotIssued process_started_suspended=true", pin.tool_id, pin.tool_version);
    drop(owned);
    drop(artifact);
}
