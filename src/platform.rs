//! Read-only OS/build and current-token metadata. Unknown values remain unknown.
use crate::model::*;

pub fn current() -> Platform {
    let architecture = if cfg!(target_arch = "x86_64") {
        Architecture::X64
    } else if cfg!(target_arch = "aarch64") {
        Architecture::Arm64
    } else if cfg!(target_arch = "x86") {
        Architecture::X86
    } else {
        Architecture::Unknown
    };
    let (os, build, inspection_mode) = native();
    Platform {
        os,
        build,
        architecture,
        inspection_mode,
    }
}
/// A function of Windows that is looked up only when it is needed. Its library stays loaded.
#[cfg(windows)]
pub(crate) fn look_up(function: &std::ffi::CStr, library: &str) -> Option<*mut std::ffi::c_void> {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }
    const ONLY_FROM_WINDOWS: u32 = 0x800;
    let name: Vec<u16> = library.encode_utf16().chain([0]).collect();
    // SAFETY: a name that ends with a zero.
    let library = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), ONLY_FROM_WINDOWS) };
    if library.is_null() {
        return None;
    }
    // SAFETY: a loaded library and a name that ends with a zero.
    let address = unsafe { GetProcAddress(library, function.as_ptr().cast()) };
    (!address.is_null()).then_some(address)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn native() -> (OperatingSystem, Option<String>, InspectionMode) {
    (OperatingSystem::Unknown, None, InspectionMode::Unknown)
}

/// Whether it has the rights of the administrator on Linux. It reads no file for that, so it
/// can ask before the participant agreed.
pub fn with_sudo() -> bool {
    #[cfg(unix)]
    // SAFETY: it only returns a number of this process.
    return unsafe { libc::geteuid() } == 0;
    #[cfg(not(unix))]
    false
}

#[cfg(target_os = "linux")]
fn native() -> (OperatingSystem, Option<String>, InspectionMode) {
    let about = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let mode = if with_sudo() {
        InspectionMode::ElevatedDiagnostic
    } else {
        InspectionMode::StandardUser
    };
    (OperatingSystem::Linux, ubuntu(&about), mode)
}

/// The version of Ubuntu from os-release(5). None for any other Linux, where the same number
/// means something else.
#[cfg(any(target_os = "linux", test))]
fn ubuntu(about: &str) -> Option<String> {
    let value = |key| {
        let line = about.lines().find_map(|line| line.strip_prefix(key))?;
        Some(line.trim_matches('"').to_owned())
    };
    value("ID=").filter(|system| system == "ubuntu")?;
    value("VERSION_ID=")
}

#[cfg(windows)]
fn native() -> (OperatingSystem, Option<String>, InspectionMode) {
    use std::ffi::c_void;
    #[repr(C)]
    struct Version {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        csd: [u16; 128],
        sp_major: u16,
        sp_minor: u16,
        suite: u16,
        product: u8,
        reserved: u8,
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
        fn GetTokenInformation(
            token: *mut c_void,
            class: u32,
            info: *mut c_void,
            len: u32,
            returned: *mut u32,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }
    // SAFETY: repr(C) version structure has only integer fields; its size is
    // initialized for RtlGetVersion before the API writes it.
    let mut version: Version = unsafe { std::mem::zeroed() };
    version.size = std::mem::size_of::<Version>() as u32;
    let module_name: Vec<u16> = "ntdll.dll".encode_utf16().chain(Some(0)).collect();
    // SAFETY: only the already-loaded system module is consulted; no DLL search
    // or load occurs. The function is optional and the module is never unloaded.
    let module = unsafe { GetModuleHandleW(module_name.as_ptr()) };
    let address = if module.is_null() {
        std::ptr::null_mut()
    } else {
        unsafe { GetProcAddress(module, c"RtlGetVersion".as_ptr().cast()) }
    };
    let status = if address.is_null() {
        -1
    } else {
        // SAFETY: this exact export uses the documented NTSTATUS/version-info
        // system ABI; Version is the matching initialized repr(C) structure.
        let get_version: unsafe extern "system" fn(*mut Version) -> i32 =
            unsafe { std::mem::transmute(address) };
        unsafe { get_version(&mut version) }
    };
    let (os, build) = if status == 0 {
        (
            if version.product != 1 {
                OperatingSystem::WindowsServer
            } else if version.major == 10 && version.build >= 22000 {
                OperatingSystem::Windows11
            } else if version.major == 10 {
                OperatingSystem::Windows10
            } else {
                OperatingSystem::Unknown
            },
            Some(version.build.to_string()),
        )
    } else {
        (OperatingSystem::Unknown, None)
    };
    let mut token = std::ptr::null_mut();
    // SAFETY: -1 is the documented current-process pseudo handle; TOKEN_QUERY
    // is the only requested access. Output pointers refer to live local storage.
    let mode = if unsafe { OpenProcessToken(-1isize as *mut c_void, 8, &mut token) } != 0 {
        let mut elevation = 0u32;
        let mut returned = 0u32;
        let ok = unsafe {
            GetTokenInformation(
                token,
                20,
                (&mut elevation as *mut u32).cast(),
                4,
                &mut returned,
            )
        };
        unsafe {
            CloseHandle(token);
        }
        if ok == 0 || returned != 4 {
            InspectionMode::Unknown
        } else if elevation != 0 {
            InspectionMode::ElevatedDiagnostic
        } else {
            InspectionMode::StandardUser
        }
    } else {
        InspectionMode::Unknown
    };
    (os, build, mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ubuntu_has_a_version() {
        let ubuntu_24 = "PRETTY_NAME=\"Ubuntu 24.04.3 LTS\"\nVERSION_ID=\"24.04\"\nID=ubuntu\n";
        let mint = "ID=linuxmint\nID_LIKE=\"ubuntu debian\"\nVERSION_ID=\"22.1\"\n";
        for (about, version) in [(ubuntu_24, Some("24.04")), (mint, None), ("", None)] {
            assert_eq!(ubuntu(about).as_deref(), version, "{about}");
        }
    }
}
