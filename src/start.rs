//! For someone who opens the program with a double-click, or on Linux without options: which
//! join file is theirs, whether they agree, and the rights that live monitoring needs.

use std::ffi::OsString;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

/// The files of this folder that are named like the join file of a seat. None is opened.
pub fn join_files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let name = entry?.file_name();
        let letters = name.to_string_lossy().to_ascii_lowercase();
        if letters.starts_with("seat-") && letters.ends_with(".json") {
            files.push(folder.join(name));
        }
    }
    Ok(files)
}

/// Whether the next line is a yes.
pub fn agrees(mut input: impl BufRead) -> bool {
    let mut answer = String::new();
    let _ = input.read_line(&mut answer);
    answer.trim().eq_ignore_ascii_case("yes")
}

/// The command in the participants' guide, for this file.
pub fn options(file: &Path) -> Vec<OsString> {
    let join = ["join", "--consent", "--include-path", "--file"].map(OsString::from);
    join.into_iter().chain([file.into()]).collect()
}

/// Starts a program with administrator rights, which Windows gives only to a new start and
/// only after the person agreed. The program gets a window of its own.
pub fn with_full_rights(program: &Path, options: &[OsString]) -> bool {
    #[cfg(windows)]
    {
        use std::ffi::{c_void, OsStr};
        use std::os::windows::ffi::OsStrExt;
        type Execute = unsafe extern "system" fn(
            window: *mut c_void,
            action: *const u16,
            program: *const u16,
            options: *const u16,
            folder: *const u16,
            show: i32,
        ) -> isize;
        const NORMAL_WINDOW: i32 = 1;
        let Some(address) = crate::platform::look_up(c"ShellExecuteW", "shell32.dll") else {
            return false;
        };
        // SAFETY: the documented form of this function.
        let execute: Execute = unsafe { std::mem::transmute(address) };
        let wide = |text: &OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
        // Windows takes one text. A file name can have spaces but no quotation mark.
        let mut line = OsString::new();
        for option in options {
            line.push("\"");
            line.push(option);
            line.push("\" ");
        }
        let (action, program, line) = ("runas".as_ref(), program.as_os_str(), line.as_os_str());
        let (action, program, line) = (wide(action), wide(program), wide(line));
        // SAFETY: the texts end with a zero and live longer than the call.
        let answer = unsafe {
            execute(
                std::ptr::null_mut(),
                action.as_ptr(),
                program.as_ptr(),
                line.as_ptr(),
                std::ptr::null(),
                NORMAL_WINDOW,
            )
        };
        // Up to 32 it is an error, such as a no to the question of Windows.
        answer > 32
    }
    #[cfg(not(windows))]
    {
        let _ = (program, options);
        false
    }
}

/// Whether the window belongs to this program alone. Then it closes when the program ends.
pub fn own_window() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetConsoleProcessList(processes: *mut u32, room: u32) -> u32;
        }
        let mut processes = [0; 2];
        // SAFETY: there is room for two numbers. The answer is how many programs there are.
        unsafe { GetConsoleProcessList(processes.as_mut_ptr(), 2) == 1 }
    }
    #[cfg(not(windows))]
    false
}

/// Waits for Enter. What was typed before does not count.
pub fn wait_for_enter() {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32")]
        extern "system" {
            fn FlushConsoleInputBuffer(input: *mut std::ffi::c_void) -> i32;
        }
        // SAFETY: the program's own input. If that is not a window, nothing happens.
        unsafe { FlushConsoleInputBuffer(io::stdin().as_raw_handle()) };
    }
    let _ = io::stdin().read_line(&mut String::new());
}
