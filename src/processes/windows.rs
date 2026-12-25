use super::*;

#[cfg(not(windows))]
#[derive(Default)]
pub(super) struct NativeProvider {
    _unsupported: (),
}
#[cfg(not(windows))]
impl Provider for NativeProvider {
    fn capture(&mut self) -> Result<Context, GapReason> {
        Err(GapReason::Unsupported)
    }
    fn next(&mut self) -> Result<Option<Row>, GapReason> {
        Err(GapReason::Unsupported)
    }
    fn metadata(
        &mut self,
        _: u32,
        _budget: &mut EnrichmentBudget<'_>,
    ) -> Result<Metadata, GapReason> {
        Err(GapReason::Unsupported)
    }
}

#[cfg(windows)]
pub(super) use native::NativeProvider;

#[cfg(windows)]
mod native {
    use super::*;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStringExt;
    type Handle = *mut c_void;
    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        exe: [u16; 260],
    }
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    impl FileTime {
        fn value(self) -> u64 {
            ((self.high as u64) << 32) | self.low as u64
        }
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
        fn Process32FirstW(snapshot: Handle, entry: *mut Entry) -> i32;
        fn Process32NextW(snapshot: Handle, entry: *mut Entry) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn GetSystemTimePreciseAsFileTime(time: *mut FileTime);
        fn GetProcessTimes(
            process: Handle,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn QueryFullProcessImageNameW(
            process: Handle,
            flags: u32,
            image: *mut u16,
            size: *mut u32,
        ) -> i32;
        fn WaitForSingleObject(handle: Handle, millis: u32) -> u32;
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn NtQuerySystemInformation(
            class: u32,
            list: *mut c_void,
            size: u32,
            needed: *mut u32,
        ) -> i32;
    }
    /// An entry in Windows' list of all programs. Microsoft does not document where the
    /// start time is, so a test compares it with the documented one.
    #[repr(C)]
    struct Listed {
        next: u32,
        threads: u32,
        counters: [u64; 3],
        start: u64,
        times: [u64; 2],
        name_bytes: u16,
        name_room: u16,
        name: *const u16,
        priority: i32,
        pid: usize,
    }
    struct Owned(Handle);
    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: this owns a valid, non-inherited handle.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    fn error() -> GapReason {
        match std::io::Error::last_os_error().raw_os_error() {
            Some(5) => GapReason::AccessDenied,
            Some(87 | 1168) => GapReason::ProcessExited,
            _ => GapReason::CollectorFailed,
        }
    }
    /// When a program started that Windows does not let us open. Most programs of another
    /// account are closed even to an administrator. The privilege that opens them would
    /// also allow reading and changing every program, so it is not used.
    fn listed_start(pid: u32, name: &OsStr) -> Result<u64, GapReason> {
        let mut list = vec![0u64; 1 << 16];
        loop {
            let size = std::mem::size_of_val(&list[..]) as u32;
            // SAFETY: a writable buffer of that size. 5 asks for all programs.
            let status = unsafe {
                NtQuerySystemInformation(5, list.as_mut_ptr().cast(), size, std::ptr::null_mut())
            };
            match status as u32 {
                0 => break,
                // Too small. 64 MB are far more than Windows needs for 16384 programs.
                0xC000_0004 if size < 1 << 26 => list = vec![0; list.len() * 2],
                _ => return Err(GapReason::CollectorFailed),
            }
        }
        let mut entry = list.as_ptr().cast::<Listed>();
        loop {
            // SAFETY: Windows filled the list with complete, aligned entries. Each says how
            // far the next one is, and its name is in the same list.
            let listed = unsafe { &*entry };
            if listed.pid == pid as usize && !listed.name.is_null() {
                let units = listed.name_bytes as usize / 2;
                let found = unsafe { std::slice::from_raw_parts(listed.name, units) };
                return if OsString::from_wide(found).eq_ignore_ascii_case(name) {
                    Ok(listed.start)
                } else {
                    Err(GapReason::ProcessIdentityChanged)
                };
            }
            if listed.next == 0 {
                return Err(GapReason::ProcessExited);
            }
            entry = unsafe { entry.byte_add(listed.next as usize) };
        }
    }
    #[derive(Default)]
    pub(crate) struct NativeProvider {
        snapshot: Option<Owned>,
        first: bool,
    }
    impl Provider for NativeProvider {
        fn capture(&mut self) -> Result<Context, GapReason> {
            let mut checkpoint = FileTime::default();
            // SAFETY: valid output pointer; process-only snapshot flags, no heaps/modules.
            let handle = unsafe {
                GetSystemTimePreciseAsFileTime(&mut checkpoint);
                CreateToolhelp32Snapshot(2, 0)
            };
            if handle as isize == -1 {
                return Err(error());
            }
            self.snapshot = Some(Owned(handle));
            self.first = true;
            Ok(Context {
                checkpoint: checkpoint.value(),
                boot_id: crate::boot::current().ok(),
            })
        }
        fn next(&mut self) -> Result<Option<Row>, GapReason> {
            let handle = self.snapshot.as_ref().ok_or(GapReason::CollectorFailed)?.0;
            // SAFETY: Entry is repr(C), all-zero bit patterns are valid integers;
            // size is initialized before the API can write the complete structure.
            let mut entry: Entry = unsafe { zeroed() };
            entry.size = size_of::<Entry>() as u32;
            let ok = unsafe {
                if self.first {
                    Process32FirstW(handle, &mut entry)
                } else {
                    Process32NextW(handle, &mut entry)
                }
            };
            self.first = false;
            if ok == 0 {
                if std::io::Error::last_os_error().raw_os_error() == Some(18) {
                    return Ok(None);
                }
                return Err(error());
            }
            let len = entry
                .exe
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(entry.exe.len());
            Ok(Some(Row {
                pid: entry.pid,
                basename: OsString::from_wide(&entry.exe[..len]),
            }))
        }
        fn metadata(
            &mut self,
            pid: u32,
            budget: &mut EnrichmentBudget<'_>,
        ) -> Result<Metadata, GapReason> {
            // Read-only query information (with limited-query fallback) and synchronize. No VM-read,
            // terminate, suspend, injection or write rights are ever requested.
            // QUERY_INFORMATION enables the native image-file binding check;
            // denied access falls back to the existing limited-query path.
            let pinned_selector = crate::catalog::get().is_ok_and(|c| {
                c.artifacts
                    .iter()
                    .any(|p| crate::catalog::selector_matches(budget.selected_tool_id, &p.tool_id))
            });
            let access = (if pinned_selector { 0x1400 } else { 0x1000 }) | 0x100000;
            let mut handle = unsafe { OpenProcess(access, 0, pid) };
            if handle.is_null() && pinned_selector {
                handle = unsafe { OpenProcess(0x1000 | 0x100000, 0, pid) };
            }
            if handle.is_null() {
                let reason = error();
                if reason != GapReason::AccessDenied {
                    return Err(reason);
                }
                return Ok(Metadata {
                    start: Some(listed_start(pid, budget.expected_basename)?),
                    image: None,
                    state: ProcessState::AliveAtSnapshot,
                    gaps: vec![],
                    identity: None,
                });
            }
            let handle = Owned(handle);
            let (mut creation, mut exit, mut kernel, mut user) = (
                FileTime::default(),
                FileTime::default(),
                FileTime::default(),
                FileTime::default(),
            );
            let mut gaps = vec![];
            let start = if unsafe {
                GetProcessTimes(handle.0, &mut creation, &mut exit, &mut kernel, &mut user)
            } != 0
            {
                Some(creation.value()).filter(|time| *time != 0)
            } else {
                gaps.push(error());
                None
            };
            let mut image = vec![0u16; 32768];
            let mut len = image.len() as u32;
            let image =
                if unsafe { QueryFullProcessImageNameW(handle.0, 0, image.as_mut_ptr(), &mut len) }
                    != 0
                {
                    if len as usize > image.len() {
                        gaps.push(GapReason::InvalidMetadata);
                        None
                    } else {
                        Some(PathBuf::from(OsString::from_wide(&image[..len as usize])))
                    }
                } else {
                    gaps.push(error());
                    None
                };
            budget.check_snapshot(start, image.as_deref())?;
            let state = match unsafe { WaitForSingleObject(handle.0, 0) } {
                0 => ProcessState::ExitedDuringEnrichment,
                258 => ProcessState::AliveAtSnapshot,
                _ => {
                    gaps.push(error());
                    ProcessState::AliveAtSnapshot
                }
            };
            let identity = if state == ProcessState::AliveAtSnapshot && start.is_some() {
                if let Some(path) = &image {
                    match crate::artifact::inspect(
                        handle.0,
                        path,
                        budget.selected_tool_id,
                        budget.cancelled,
                        budget.deadline,
                        budget.remaining_artifact_bytes,
                    ) {
                        Ok(identity) => identity,
                        Err(reason) => {
                            gaps.push(reason);
                            None
                        }
                    }
                } else {
                    None
                }
            } else {
                None
            };
            // Recheck liveness after bounded hashing; never turn an exited
            // process into a live closure suggestion.
            let state = if unsafe { WaitForSingleObject(handle.0, 0) } == 0 {
                ProcessState::ExitedDuringEnrichment
            } else {
                state
            };
            Ok(Metadata {
                identity,
                start,
                image,
                state,
                gaps,
            })
        }
    }

    #[cfg(test)]
    #[test]
    fn a_listed_start_belongs_to_the_program_with_that_name() {
        let program = std::env::current_exe().unwrap();
        let (pid, name) = (std::process::id(), program.file_name().unwrap());
        assert!(listed_start(pid, name).is_ok_and(|start| start > 0));
        assert_eq!(
            listed_start(pid, OsStr::new("ollama.exe")),
            Err(GapReason::ProcessIdentityChanged)
        );
        assert_eq!(listed_start(u32::MAX, name), Err(GapReason::ProcessExited));
    }
}
