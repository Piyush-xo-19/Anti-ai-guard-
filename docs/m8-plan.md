# M8 plan: participants with Linux

Updated: 2027-01-01 (Asia/Calcutta)
State: proposed. Nothing here is built.

[Status](../PROJECT_STATUS.md) | [Versions](../README.md#development-roadmap) | [M7 plan](m7-plan.md) | [Privacy](privacy.md) | [Known program names](process-snapshots.md#known-program-names)

## Outcome and boundary

A participant with a Linux laptop takes part in the same event as everyone else: the same
check before the start, the same alerts, the same page for the organizers.

The organizers' program, the connection, the record and the rules stay as they are. The
parts that look at the computer are missing. On Windows they are about one sixth of the
code.

Supported at first: Ubuntu 24.04 LTS or newer on an Intel or AMD processor. Other Linux
systems may work, but nobody checks them.

## How it would see AI tools

| Question | Windows today | Linux |
| --- | --- | --- |
| Which programs run? | A list from Windows | The folder `/proc`, in which every running program has a folder |
| Which one starts now? | Live events, only for administrators | [Messages from the kernel](https://github.com/torvalds/linux/blob/v6.6/drivers/connector/cn_proc.c). Older kernels send them only to administrators, 6.6 to everyone |
| Did a message get lost? | Windows counts them | The kernel [reports a full queue](https://man7.org/linux/man-pages/man7/netlink.7.html). Then the program looks at everything again, as today |
| What is a program called? | The name of its file | The name of its file, and [the name it was started with](https://man7.org/linux/man-pages/man5/proc_pid_comm.5.html), cut to 15 characters |
| And in another account? | The name, and more as administrator | The name, and [the file only as administrator](https://man7.org/linux/man-pages/man5/proc_pid_exe.5.html) |

What makes Linux different:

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
- **Very short programs.** One that ends at once can be gone before its name is read. M8.2
  measures how short that is.

## Chunks

| Chunk | Deliverable | Acceptance |
| --- | --- | --- |
| M8.1 Running programs | `scan` names the known AI tools that run on Linux, in every account | Harmless stand-ins under every known name are found: started through a link, in a second account and in a container. A test watches what the program opens of other programs. Their command line and environment are never among it |
| M8.2 Live events | `monitor` hears of every start. The chunk begins with a trial on GitHub's Ubuntu | An alert within five seconds. After a flood of starts, no known tool is missing. Without the rights for it, in a container or in WSL, it says that it cannot monitor |
| M8.3 The participant's program | `join` works from start to end | The laptop sends the same messages as one with Windows, so that an event can have both. The end-to-end and privacy tests run on Linux too. Closing the window ends the program cleanly. The log belongs to the participant, not to the administrator |
| M8.4 Installed tools and exact versions | The list of installed tools, for information, and the fingerprints of exact versions for Linux | The folders of the person who typed `sudo` count, not those of the administrator. No fingerprint suspends anyone before the maintainer has decided so (V1-D09) |
| M8.5 Package, guide, measurements | A `.tar.gz` with the program, the licenses and both guides, which get a part for Linux | It starts on a fresh Ubuntu 24.04. The [measurements](m6-plan.md#m63-measurements) pass with the same limits |
| M8.6 A real laptop | A run on an Ubuntu laptop with real AI tools, in one event with a Windows laptop | The same as in the [runs on Windows](m6-plan.md#m64-what-is-left-to-run). Until then, Linux does not count as supported |

M8.1 to M8.5 need no Linux laptop: on GitHub's computers a test
[can be administrator](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
M8.6 needs one. Then version 0.2 can be published.

## Decisions in this plan

| Question | Proposal |
| --- | --- |
| Which Linux? (V1-D01) | Ubuntu 24.04 LTS or newer on Intel or AMD |
| With administrator rights? (V1-D02) | Yes, with `sudo`, as on Windows. Without them, the program could not tell which files the programs of other accounts are |
| Which source of live events? | The kernel's process messages. If the trial of M8.2 fails: [`fanotify`](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html), which reports every program file that is started |
| New libraries? | None. `libc`, which the project has already, is enough |

## Left out

- Everything that the [guide for organizers](guide-organizer.md#what-it-does-not-see) lists
  as not visible stays so on Linux: AI websites, renamed programs, virtual machines.
- Mac. Live monitoring there needs
  [a permission that Apple grants](https://developer.apple.com/forums/thread/129007) to a
  developer. Without it, a program can only look at short intervals.
