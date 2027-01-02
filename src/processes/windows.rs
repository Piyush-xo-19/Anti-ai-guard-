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
pub(crate) use native::listed_name;
#[cfg(windows)]
pub(super) use native::NativeProvider;

#[cfg(windows)]
mod native {
    use super::*;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    /// The pinned tools that were recognized, by process ID and start time. A running program
    /// keeps its image, so the file is read once and not at every scan.
    static SEEN: Mutex<BTreeMap<(u32, u64), IdentityAssessment>> = Mutex::new(BTreeMap::new());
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
        fn GetExitCodeProcess(handle: Handle, code: *mut u32) -> i32;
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
    /// A program that is ending has an exit code before Windows signals its end. In between,
    /// Windows refuses other questions about it as if the rights were missing.
    fn ended(process: &Owned) -> bool {
        let mut code = 0;
        // SAFETY: the handle is open, and code points to writable storage.
        unsafe {
            WaitForSingleObject(process.0, 0) == 0
                || GetExitCodeProcess(process.0, &mut code) != 0 && code != 259
        }
    }
    /// The name and start time of a program in Windows' own list of all programs.
    /// `stop` says why not to ask Windows again.
    fn entry(
        pid: u32,
        stop: impl Fn() -> Option<GapReason>,
    ) -> Result<Option<(OsString, u64)>, GapReason> {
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
                0xC000_0004 if size < 1 << 26 => {
                    if let Some(reason) = stop() {
                        return Err(reason);
                    }
                    list = vec![0; list.len() * 2];
                }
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
                return Ok(Some((OsString::from_wide(found), listed.start)));
            }
            if listed.next == 0 {
                return Ok(None);
            }
            entry = unsafe { entry.byte_add(listed.next as usize) };
        }
    }
    /// What the list says of a program that Windows does not let us open. Most programs of
    /// another account are closed even to an administrator. The privilege that opens them
    /// would also allow reading and changing every program, so it is not used.
    fn listed(
        pid: u32,
        name: &OsStr,
        stop: impl Fn() -> Option<GapReason>,
    ) -> Result<Metadata, GapReason> {
        let (found, start) = entry(pid, stop)?.ok_or(GapReason::ProcessExited)?;
        if !found.eq_ignore_ascii_case(name) {
            return Err(GapReason::ProcessIdentityChanged);
        }
        Ok(Metadata {
            start: Some(start),
            // Its folder is not known.
            image: Some(name.into()),
            state: ProcessState::AliveAtSnapshot,
            gaps: vec![],
            identity: None,
        })
    }
    /// The name of a running program, if it is still the one that started at `created`.
    pub(crate) fn listed_name(pid: u32, created: u64) -> Option<Vec<u16>> {
        let (name, start) = entry(pid, || None).ok()??;
        (start == created).then(|| name.encode_wide().collect())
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
                // Never the reason of a single program that ended: the list is incomplete.
                return Err(GapReason::CollectorFailed);
            }
            let len = entry
                .exe
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(entry.exe.len());
            Ok(Some(Row {
                pid: entry.pid,
                names: vec![OsString::from_wide(&entry.exe[..len])],
                gap: None,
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
                return match error() {
                    GapReason::AccessDenied => listed(pid, budget.expected_basename, || {
                        if budget.cancelled.load(Ordering::Relaxed) {
                            Some(GapReason::Cancelled)
                        } else {
                            (Instant::now() >= budget.deadline).then_some(GapReason::BudgetExceeded)
                        }
                    }),
                    reason => Err(reason),
                };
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
            if let Err(reason) = budget.check_snapshot(start, image.as_deref()) {
                return Err(if ended(&handle) {
                    GapReason::ProcessExited
                } else {
                    reason
                });
            }
            let state = match unsafe { WaitForSingleObject(handle.0, 0) } {
                0 => ProcessState::ExitedDuringEnrichment,
                258 => ProcessState::AliveAtSnapshot,
                _ => {
                    gaps.push(error());
                    ProcessState::AliveAtSnapshot
                }
            };
            let alive = state == ProcessState::AliveAtSnapshot;
            let identity = match (start.filter(|_| alive), &image) {
                (Some(started), Some(path)) => remembered(&SEEN, (pid, started), || {
                    crate::artifact::inspect(
                        handle.0,
                        path,
                        budget.selected_tool_id,
                        budget.cancelled,
                        budget.deadline,
                        budget.remaining_artifact_bytes,
                    )
                })
                .unwrap_or_else(|reason| {
                    gaps.push(reason);
                    None
                }),
                _ => None,
            };
            // Recheck liveness after bounded hashing; never turn an exited
            // process into a live closure suggestion. What could not be read of it
            // is no gap of its own then.
            let state = if ended(&handle) {
                gaps.clear();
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
    fn of_a_program_that_ended_only_the_end_is_reported() {
        let program = std::env::current_exe().unwrap();
        let mut command = std::process::Command::new(&program);
        let null = std::process::Stdio::null;
        // It ends at once, because this option does not exist.
        let started = command
            .arg("--no-such-option")
            .stdout(null())
            .stderr(null());
        let mut child = started.spawn().unwrap();
        child.wait().unwrap();
        let mut budget = EnrichmentBudget {
            cancelled: &AtomicBool::new(false),
            deadline: Instant::now() + Duration::from_secs(10),
            selected_tool_id: "chatgpt",
            expected_basename: program.file_name().unwrap(),
            checkpoint: u64::MAX,
            remaining_artifact_bytes: &mut 0,
        };
        let mut provider = NativeProvider::default();
        assert!(provider.capture().is_ok());
        // It can still be opened, because `child` holds it.
        let ended = provider.metadata(child.id(), &mut budget);
        let ended = ended.unwrap_or_else(|reason| panic!("{reason:?}"));
        assert_eq!(ended.state, ProcessState::ExitedDuringEnrichment);
        assert_eq!(ended.gaps, vec![]);
        // Newer than the snapshot, and nothing shows its name any more.
        budget.checkpoint = 0;
        let newer = provider.metadata(child.id(), &mut budget);
        assert!(matches!(newer, Err(GapReason::ProcessExited)));
    }

    #[test]
    fn a_listed_program_is_the_one_with_that_name() {
        let program = std::env::current_exe().unwrap();
        let (pid, name) = (std::process::id(), program.file_name().unwrap());
        let go_on = || None;
        let found = listed(pid, name, go_on).unwrap_or_else(|reason| panic!("{reason:?}"));
        assert!(found.start > Some(0));
        // So it also counts if it is newer than the snapshot.
        assert_eq!(found.image.as_deref(), Some(Path::new(name)));
        let other = listed(pid, OsStr::new("ollama.exe"), go_on);
        assert!(matches!(other, Err(GapReason::ProcessIdentityChanged)));
        let none = listed(u32::MAX, name, go_on);
        assert!(matches!(none, Err(GapReason::ProcessExited)));
        // The name of a live event that came without one, only for the same program.
        let (start, name) = (found.start.unwrap(), name.encode_wide().collect());
        assert_eq!(listed_name(pid, start), Some(name));
        assert_eq!(listed_name(pid, start + 1), None);
        assert_eq!(listed_name(u32::MAX, start), None);
    }
}
