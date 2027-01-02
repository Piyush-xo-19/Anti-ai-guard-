# M8 plan: participants with Linux

Updated: 2027-01-02 (Asia/Calcutta)
State: accepted 2027-01-01. M8.1 to M8.5 are implemented. Linux does not count as supported before the run on a real laptop (M8.6).

[Status](../PROJECT_STATUS.md) | [How the program is built](structure.md) | [M7 plan](m7-plan.md) | [Privacy](privacy.md) | [Known program names](process-snapshots.md#known-program-names)

## Outcome and boundary

A participant with a Linux laptop takes part in the same event as everyone else: the same
check before the start, the same alerts, the same page for the organizers.

The organizers' program, the connection, the record and the rules stay as they are. The
parts that look at the computer are missing. On Windows they are about one sixth of the
code.

Supported at first: Ubuntu 24.04 LTS or newer on an Intel or AMD processor. Other Linux
systems may work, but nobody checks them.

## Chunks

| Chunk | Deliverable | Acceptance |
| --- | --- | --- |
| [M8.1](#m81-running-programs) Running programs | **Implemented** ([cases](test-cases/m8.md)). `scan` names the known AI tools that run on Linux, in every account | Harmless stand-ins under every known name are found: started through a link, in a second account and in a container. A test watches what the program opens of other programs. Their command line and environment are never among it |
| [M8.2](#m82-live-events) Live events | **Implemented** ([cases](test-cases/m8.md#m82-live-events)). `monitor` hears of every start. The chunk began with a trial on GitHub's Ubuntu | An alert within five seconds. After a flood of starts, no known tool that ran for a second or longer is missing. One that ends sooner may be missed, and is counted. Without the rights for it, in a container or in WSL, it says that it cannot monitor |
| [M8.3](#m83-the-participants-program) The participant's program | **Implemented** ([cases](test-cases/m8.md#m83-the-participants-program)). `join` works from start to end | The laptop sends the same messages as one with Windows, so that an event can have both. The end-to-end and privacy tests run on Linux too. Closing the window ends the program cleanly. The log belongs to the participant, not to the administrator |
| [M8.4](#m84-installed-tools-and-exact-versions) Installed tools and exact versions | **Implemented** ([cases](test-cases/m8.md#m84-installed-tools-and-exact-versions)). The list of installed tools, for information, and the fingerprints of exact versions for Linux | The folders of the person who typed `sudo` count, not those of the administrator. No fingerprint suspends anyone before the maintainer has decided so (V1-D09) |
| [M8.5](#m85-package-guide-measurements) Package, guide, measurements | **Implemented** ([cases](test-cases/m8.md#m85-package-guide-and-measurements)). A `.tar.gz` with the program, the licenses and both guides, which have a part for Linux | It starts on a fresh Ubuntu 24.04. The [measurements](m6-plan.md#m63-measurements) pass with the same limits |
| M8.6 A real laptop | A run on an Ubuntu laptop with real AI tools, in one event with a Windows laptop | The same as in the [runs on Windows](m6-plan.md#m64-what-is-left-to-run). Until then, Linux does not count as supported |

M8.1 to M8.5 need no Linux laptop: on GitHub's computers a test
[can be administrator](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
M8.6 needs one. After it and the [runs on Windows](m6-plan.md#m64-what-is-left-to-run), the
first version, 0.1, can be published for both systems.

## Decisions in this plan

Accepted by the maintainer on 2027-01-01.

| Question | Decision |
| --- | --- |
| Which Linux? (V1-D01) | Ubuntu 24.04 LTS or newer on Intel or AMD |
| With administrator rights? (V1-D02) | Yes, with `sudo`, as on Windows. Without them, the program could not tell which files the programs of other accounts are |
| Which source of live events? | The kernel's process messages. If the trial of M8.2 fails: [`fanotify`](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html), which reports every program file that is started |
| New libraries? | None. `libc`, which the project has already, is enough |

## How Linux differs

| Question | Windows today | Linux |
| --- | --- | --- |
| Which programs run? | A list from Windows | The folder `/proc`, in which every running program has a folder |
| Which one starts now? | Live events, only for administrators | [Messages from the kernel](https://github.com/torvalds/linux/blob/v6.6/drivers/connector/cn_proc.c). Older kernels send them only to administrators, 6.6 to everyone |
| Did a message get lost? | Windows counts them | The kernel [reports a full queue](https://man7.org/linux/man-pages/man7/netlink.7.html). Then the program looks at everything again, as today |
| What is a program called? | The name of its file | The name of its file, and [the name it was started with](https://man7.org/linux/man-pages/man5/proc_pid_comm.5.html), cut to 15 characters |
| And in another account? | The name, and more as administrator | The name, and [the file only as administrator](https://man7.org/linux/man-pages/man5/proc_pid_exe.5.html) |

- **Both names count.** Claude Code is a link called `claude` to a file in
  [a folder with versions](https://code.claude.com/docs/en/setup). By its file alone, as on
  Windows, the program could miss it.
- **Names change.** A tool that runs in Node starts as `node` and can name itself later. The
  kernel sends a message for that too.
- **Ollama starts with the computer.** Its installer
  [creates a service](https://github.com/ollama/ollama/blob/968b8f9f975b499a9dc03ead0d45443593c5eff0/scripts/install.sh)
  with an account of its own. The guide has to say how to stop it before the check.
- **Chat apps exist there too.** ChatGPT has
  [an app for Linux](https://www.omgubuntu.co.uk/2026/08/chatgpt-desktop-app-linux-preview)
  since August 2026. Every name needs a source, as on Windows.
- **Containers and WSL.** The kernel sends its messages only to programs of the real system.
  Elsewhere the program has to say that it cannot monitor, and never that all is well.
- **Very short programs.** One that ends at once can be gone before its name is read.
  [M8.2](#m82-live-events) says what happens then.

## Design

### What a system has to offer

[How the program is built](structure.md) explains the parts. Everything that asks the
system goes through these places. The first three are traits already, so Linux is one more
implementation of each.

| Place | What it gives | Windows | Linux, new |
| --- | --- | --- | --- |
| `Provider` in `processes/mod.rs` | The running programs, one after the other, and details of a known one | `processes/windows.rs` | `processes/linux.rs` |
| `EventSource` in `runtime/source.rs` | Live events, lost ones, and a full look in between | `runtime/etw.rs`, `etw.c` | `runtime/proc_events.rs` |
| `InventoryFs`, `RootReader` in `inventory/mod.rs` | Folders and files, without following links | `inventory/windows.rs` | `inventory/linux.rs` |
| `matching` in `artifact/mod.rs` | Whether a running program is an exact known version | `artifact/windows.rs` | `version` in `processes/linux.rs` |
| `platform::current` | The system, its version, and whether the program is administrator | `platform.rs` | The same file |
| `ProcessInstance` in `model.rs` | Boot ID, process number and start time, so that two programs are never mixed up | `boot.rs`, `processes/windows.rs` | `/proc/sys/kernel/random/boot_id`, `/proc/PID/stat` |

```mermaid
flowchart TD
    subgraph shared["The same for every system"]
        names["Known names and rules<br/>processes/mod.rs"]
        monitor["When to look again<br/>runtime/session.rs"]
        rest["watch, session, audit, sync, connection"]
    end
    subgraph windows["Windows"]
        w1["processes/windows.rs"]
        w2["runtime/etw.rs"]
        w3["inventory/windows.rs"]
    end
    subgraph linux["Linux"]
        l1["processes/linux.rs<br/>M8.1"]
        l2["runtime/proc_events.rs<br/>M8.2"]
        l3["inventory/linux.rs<br/>M8.4"]
    end
    w1 & l1 --> names
    w2 & l2 --> monitor
    w3 & l3 --> rest
    names --> rest
    monitor --> rest
```

### M8.1: running programs

| Where | Change |
| --- | --- |
| `processes/mod.rs` | `KNOWN_TOOLS` gets the names for Linux beside those for Windows. Every build has both, because the two sides of an event compare the version of the rules. `Row` gets a second name. A known name with more than 15 characters is also compared in its short form |
| `processes/linux.rs` | For each number in `/proc`: `comm` for the name it was started with, `exe` for its file, `stat` for its start |
| `platform.rs` | The system from `/etc/os-release`, and whether the program is administrator |
| [`privacy.md`](privacy.md), [Known program names](process-snapshots.md#known-program-names) | What is read on Linux, and a source for every name |

- A process number can be used again. The start time in `stat` shows it: only if it is the
  same before and after, the details belong to the program that was listed.
- The start time counts from the last start of the computer, not from a time of day. That
  would move when somebody sets the clock. The field `creation_filetime` of the report
  stays empty on Linux.
- `cmdline`, `environ`, `maps` and `mem` of another program are never opened. A test runs the
  program under `strace` and compares every file that it opens with the
  [list](privacy.md#what-it-reads-on-linux).
- In a container, in WSL, and where Linux hides the programs of other accounts, the scan
  says so instead of listing the few programs that it sees.

### M8.2: live events

```mermaid
flowchart TD
    kernel["Kernel: a program started, renamed itself or ended"] --> source["runtime/proc_events.rs"]
    source -->|"the queue was full"| lost["Loss: look at everything again"]
    source -->|"started"| read["Read comm and exe"]
    source -->|"renamed itself"| known{"A known name?"}
    read --> known
    known -->|"no"| drop["Dropped at once"]
    known -->|"yes"| signal["Signal, as on Windows"]
    source -->|"a known one ended"| ended["Ended"]
    read -->|"gone, after a second or more"| lost
```

- **Start.** Open the socket, ask for the messages, and wait two seconds for the kernel's
  answer. In a container the kernel
  [does not answer](https://github.com/torvalds/linux/blob/v6.6/drivers/connector/cn_proc.c),
  so no answer means `Unsupported`. WSL is refused by the name of its kernel, because it
  cannot see the programs of Windows. Only then comes the first full look, so that nothing
  can start in between unseen.
- **Loss.** `ENOBUFS` means that messages are gone. `poll` then answers with
  `QueueOverflow`, so that `runtime/session.rs` looks at everything again at once, as on
  Windows. `transport_loss` keeps the loss for the report.
- **Too short to read.** The message has no name in it, and an ordinary command is often gone
  before its name is read. Nobody can use an AI tool that quickly. So such a start is no gap
  if the program lived for less than a second, by the times that the kernel writes into the
  messages for its start and its end. The report says how many there were, and the guide for
  organizers will say that such a start can be missed. If it lived longer, or if that is not
  known, this program was too slow. Then it counts as a lost message, as on Windows.
- **Which source.** `join` and `monitor` name `LiveSource`, which is the source of the system
  that the program was built for. `runtime/inbox.rs` has what both sources need: the way of
  an event to the monitor, and the full looks in between.
- **The trial.** A test on GitHub's Ubuntu starts 2,000 short programs and, between them,
  stand-ins for known tools. Ten of them stay for a second, and every one has to be found.
  200 end at once. At least 95% of these have to be found, which is the
  [target for finding a tool](architecture-v1.md#18-quality-and-validation-gates). In every
  run so far, all ten and at least 199 of the 200 were found.
- **A known limit.** A tool that puts another program in its own place at once (`exec`) can
  be taken for that program, because its name is read a moment later. If a tool hides that
  way, `fanotify` can take over as the source: its message comes with the program's open
  file.

### M8.3: the participant's program

Not every Linux desktop opens a terminal after a
[double-click](m7-plan.md#m74-start-with-a-double-click). One command takes its place, and
the program then finds the join file and asks the same question:

```text
sudo env "PATH=$PATH" ./anti-ai-guard
```

| Where | Change |
| --- | --- |
| `main.rs` | Without options, this command does what a double-click does on Windows. Without `sudo`, the program names the command and does nothing else. Texts that speak of Windows |
| `cancellation.rs` | Closing the terminal ends the program like Ctrl+C |
| `audit.rs` | With `sudo`, the log goes to the person who typed it |
| `alert.rs` | An alert is text and the terminal's bell. A message in front of other windows needs the desktop of another account, so it stays out at first |
| `tests/end_to_end.rs`, `tests/privacy.rs` | Run on Linux too, as administrator |

### M8.4: installed tools and exact versions

- **Folders.** The command above keeps the participant's own `PATH`. Without it, `sudo`
  would show only the administrator's folders. `inventory/linux.rs` opens each folder on the
  way without following links. A link with a known name counts as installed, and nothing
  behind it is opened.
- **Exact versions.** `/proc/PID/exe` opens the very file that runs, also if it was renamed
  since. That is simpler than on Windows, where the program has to prove that a path is
  that file. The [rules](artifact-identity.md#on-linux) say what else has to hold.
- **One catalog.** `catalog/artifacts.json` has the versions of both systems, and
  each entry names its system. With two lists, the two sides of an event would have
  different versions, and nobody with Linux could be verified.

### M8.5: package, guide, measurements

`scripts/package.ps1` makes both packages, each on its own system, so that they cannot drift
apart. It builds the program, stops if a library is needed that a fresh Ubuntu does not
have, adds the licenses and guides, and starts the program from an unpacked copy. CI runs it
on the oldest supported Ubuntu, because a program that is built on a newer one may not start
there. The release of [M7.6](m7-plan.md#m76-ready-to-publish) has both packages.

The package is a `.tar.gz` and not a zip, because a zip can lose the right to start the
program. For the same reason, organizers pass it on as it is.

`tests/measurements.rs` runs on Ubuntu too, with the limits of Windows. These numbers come from
[four runs](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53325762242) of
the optimized program on 2027-01-02, as administrator, on GitHub's computers: two with Ubuntu
24.04 and two with 26.04. CI measures again each time, as on Windows.

| What | Limit | Measured |
| --- | --- | --- |
| Missed programs: each run starts 60 stand-ins, ten at once, under the names for Linux | At least 95% noticed | 240 started, none missed |
| From start to alert | 5 seconds | Usually 0.05 s, slowest 0.1 s. Linux tells of each start at once. Windows passes its messages on once a second |
| From start to the organizers' page, for all ten of a round | 5 seconds | Slowest 0.3 s. A browser loads the page every 5 seconds, which can come on top |
| False alerts: each run starts at least 149 ordinary programs, here 156 | Less than 2% | 624 started, none caused an alert |
| Processor time | 2% of one processor | Participant at most 0.21%, organizer at most 0.16% |
| Memory | 50 MB | Participant 6 MB, organizer 7 MB |
| The check at the start | None | At most 0.01 s |

What these numbers [do not show](m6-plan.md#m63-measurements) is the same as on Windows: that a
real AI tool has one of these names, and how it is on a slow laptop or in a real network.

## Left out

- Everything that the [guide for organizers](guide-organizer.md#what-it-does-not-see) lists
  as not visible stays so on Linux: AI websites, renamed programs, virtual machines.
- Mac. Live monitoring there needs
  [a permission that Apple grants](https://developer.apple.com/forums/thread/129007) to a
  developer. Without it, a program can only look at short intervals.
