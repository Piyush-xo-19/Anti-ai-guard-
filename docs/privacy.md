# What the program reads, keeps and sends

Updated: 2027-01-02 (Asia/Calcutta)

For participants and organizers. It describes the `join`, `enroll` and `organizer`
commands.

[README](../README.md) | [Guide for participants](guide-participant.md) | [Guide for organizers](guide-organizer.md) | [M6 plan](m6-plan.md)

## In short

- It looks for running AI tools on a participant's laptop, only after they typed "yes" or
  `--consent`, and only while its window is open. Nothing is installed, and nothing starts
  by itself.
- It never reads what you type, your screen, your clipboard, your documents, your
  browser, or what a program was started with.
- It closes, blocks and changes nothing.
- You can stop it at any time with Ctrl+C or by closing its window. That ends your
  verification and nothing else. Ctrl+C is safer: after the window is closed, the program
  has only a few seconds to send the rest.

## What it reads on the laptop

This is for Windows. [Linux](#what-it-reads-on-linux) has a list of its own.

| What | Why |
| --- | --- |
| After a double-click: the names of the files in its own folder. Before the yes, this is all that it reads | To find the join file |
| The names of the running programs, in every Windows account that is signed in and of Windows itself. As administrator, also the file path of each program that starts, as Windows reports it | To find known AI tools. Everything about other programs is dropped at once |
| Of a program with the name of a known AI tool: its file path, when it started, and for Codex, Claude Code and OpenCode the program file itself. Where Windows refuses this, as for most programs of another account, only when it started | To tell the real tool from another program with that name |
| In the folders that you name with `--bin-root` or `--npm-prefix`, and with `--include-path` in those in which Windows looks for programs (PATH): whether Codex, Claude Code or OpenCode is there, and the name and version in its package description | To list installed AI tools. This is information, not an alert |
| The version of Windows, whether the program runs as administrator, and Windows' own number for the time since it last started | To know what the check could see, and to tell two programs with the same number apart |

## What it keeps and sends

| Where | What |
| --- | --- |
| The session log on the laptop, beside the join file or at `--log` | The random ID of the session, and for each change: the time, the status, the cause, the AI tool and the rule that found it, that program's process number and start time, the number for the last start of the system, and after a passed check the installed AI tools |
| The messages to the organizers, encrypted | The random ID of the session, the version of the tool list, and for each change: the time, the status, the cause, the AI tool, the rule and the installed AI tools of a passed check |
| The event's database on the organizer's computer | The messages, when they arrived, for how long a verified laptop was silent in all, the organizers' decisions, the numbers of the seats, and the secrets that let the laptops connect |
| The page that `summary` writes after the event | For each participant: the number of the seat, the random ID, every change with its time, the status, the cause and the AI tool, for how long a verified laptop was silent, what is missing in its record, and the organizers' decisions. No secret, network address or certificate |
| The join file | The random ID, a secret, the organizer's address and the event's certificate. The number of the seat is only in its name, and the laptop does not send it |

None of these holds a name of a person or computer, a file path, a command line, or the
account in which a tool ran. The organizers need their own list of who sits at
which seat, and that list is not part of the program. While a laptop is connected, the
organizer's computer sees its network address. The program uses it only to limit the
connections of one address, and does not save it.

The program deletes nothing. The log, the database and the page stay until someone deletes
the files. The rule for the organizers: they delete the database and the page
[30 days after the event](decisions.md#first-windows-then-linux-and-what-an-event-keeps-2027-01-01),
unless they told the participants otherwise.

## How this is checked

All of this happens on Windows and on Linux.

- `tests/privacy.rs` searches the finished program. Every way to read keys, the
  clipboard, other windows, the screen, or another program's memory or command line
  needs a function, field or file of the system that would be in it by name. None is.
- The same test compares the source with the lists below, so that a new function of the
  system is noticed and reviewed. It also fails if a file of the source other than
  `start.rs` can start a program. What that one starts is described below.
- `tests/end_to_end.rs` runs the whole product, finds an installed tool and a running
  program in folders with a marked name, the program also with a marked option, and then
  searches everything that was stored and shown for the marks, the user name and the
  computer name. It also checks that the program that was found still runs, and that
  nothing goes on listening.
- On Linux, `tests/linux.rs` watches the program with `strace`, and compares the files that
  it opens with the list below.

These tests look for what we thought of. They do not replace reading a change to the
source.

## The Windows functions it uses

| For | Functions |
| --- | --- |
| Listing the running programs | `CreateToolhelp32Snapshot`, `Process32FirstW`, `Process32NextW` |
| Looking at one program. The access that it asks for cannot read memory, stop the program or change it | `OpenProcess`, `GetProcessTimes`, `QueryFullProcessImageNameW`, `WaitForSingleObject`, `GetExitCodeProcess`, `CloseHandle` |
| When a program started that Windows does not let it open. It asks for Windows' list of all programs (class 5) and takes the start time of that one | `NtQuerySystemInformation` |
| Whether a file is the one that a program runs (class 44), and the start of Windows from the program's own record (class 64) | `NtQueryInformationProcess`, `GetCurrentProcess` |
| Hearing of programs that start and stop, and whether one runs in the same Windows session | `ProcessIdToSessionId`, `StartTraceW`, `EnableTraceEx2`, `OpenTraceW`, `ProcessTrace`, `ControlTraceW`, `CloseTrace`, `TdhGetPropertySize`, `TdhGetProperty` |
| The version of Windows, and the program's own rights | `RtlGetVersion`, `OpenProcessToken`, `GetTokenInformation` |
| Whether a folder is on a disk of this computer | `GetDriveTypeW` |
| Showing an alert in front of the other windows. The program hands Windows the text and gets nothing back. It cannot see those windows | `WTSSendMessageW` |
| Starting itself once more as administrator, after a double-click and the yes. Windows asks the person first | `ShellExecuteW` |
| Whether its window closes together with it. Then it waits for Enter at the end, and keys that were pressed in that window before do not count | `GetConsoleProcessList`, `FlushConsoleInputBuffer` |
| The time, Ctrl+C, errors, and finding the functions above | `GetSystemTimePreciseAsFileTime`, `SetConsoleCtrlHandler`, `GetLastError`, `GetModuleHandleW`, `GetProcAddress`, `LoadLibraryExW`, `FreeLibrary` |

Files, the console and the network are used through Rust's standard library. The library
`ring`, which also encrypts the connection, computes the fingerprints of program files and
gets the random numbers from Windows.

The program starts no other program. After a double-click it starts only itself once more,
because Windows gives administrator rights only to a new start.

## What it reads on Linux

Before the yes, it reads only the names of the files in its own folder, and two files about
itself: `/proc/self/exe` and `/proc/self/maps`. After it, it opens the join file there, writes
the session log beside it, and opens the other files of this list. Only then does it look at
other programs. N is the number of a running one.

| File | Why |
| --- | --- |
| `/proc/self/exe` | Where its own folder is |
| `/dev/urandom` | The library for the log asks for a random number |
| `/proc` | Which programs run |
| `/proc/N/comm`, `/proc/N/exe` | Of each program: the name it was started with, and where its file is. Everything about other programs is dropped at once. Of a program with the name of Codex, Claude Code or OpenCode also the program file itself, to tell a known version from another program with that name |
| `/proc/N/task`, `/proc/N/task/N/exe` | Where the file of a program is whose first thread has ended, from its other threads. Parts of the kernel look the same, so it asks there too |
| `/proc/N/stat` | Of a program with the name of a known AI tool: when it started. Of the first program of the computer: whether Linux hides the programs of other accounts |
| `/proc/self/ns/pid`, `/proc/sys/kernel/osrelease` | Whether it runs in a container or in WSL, where it cannot see every program |
| `/proc/sys/kernel/random/boot_id` | Linux' own number for its last start |
| `/etc/os-release` | The version of Ubuntu |
| `/proc/self/maps` | The C library looks where the program's own memory is |

To list installed AI tools, it looks into the folders in which the terminal looks for
programs (PATH), and into those that you name with `--bin-root` or `--npm-prefix`: whether
Codex, Claude Code or OpenCode is there, and the name and version in its package
description. It does not follow links, and it does not look at other files. This is
information, not an alert.

It also listens to the messages that the kernel sends about all programs. It uses the
number of a program, the time, whether it started or ended, and a new name that it gave
itself. Everything else in the messages is dropped at once.

With `sudo`, the log would belong to the administrator. So the program gives it to the
person who typed `sudo`. It learns their number from `SUDO_UID` and `SUDO_GID`.

For an alert, it only rings the bell of its terminal. It has no access to the desktop, and
it starts no program.

| For | Functions |
| --- | --- |
| The messages of the kernel, and when they came | `socket`, `setsockopt`, `bind`, `clock_gettime` |
| Whether it has administrator rights | `geteuid` |
| Opening those folders without following a link (`openat2`) | `syscall` |
| Ctrl+C, a request to end, and a terminal that was closed | `sigaction`, `sigemptyset` |
