# How the program is built

Updated: 2027-01-02 (Asia/Calcutta)

This page describes the code as it is, for people who want to change it. What comes next,
with its design, is in the [M7 plan](m7-plan.md) (easier event day) and the
[M8 plan](m8-plan.md) (Linux). The [v1 architecture](architecture-v1.md) is an older
proposal for the whole product, not a description of this code.

## One program, two sides

`anti-ai-guard join` runs on each participant's laptop, `anti-ai-guard organizer` on one
computer of the organizers. Both are the same file. There is no server on the internet.
Before the event, `enroll` writes the join files. After it, `summary` writes one page.

```mermaid
flowchart LR
    subgraph laptop["Participant's laptop: join"]
        installed["inventory:<br/>what is installed"]
        running["processes:<br/>what runs now"]
        live["runtime, etw:<br/>what starts"]
        watch["watch:<br/>findings become signals"]
        session["session:<br/>the status"]
        log[("audit:<br/>the laptop's log")]
        text["alert:<br/>text for the participant"]
        talk["participant, sync:<br/>messages"]
    end
    subgraph desk["Organizers' computer: organizer"]
        rules["organizer:<br/>checks every claim"]
        event[("the event's file")]
        page["screen:<br/>page in the browser"]
    end
    installed --> watch
    running --> watch
    live --> watch
    watch --> session --> log
    log --> text
    log --> talk
    talk <-->|"connection: TLS 1.3"| rules
    rules <--> event
    rules <--> page
```

From a started program to a red page:

```mermaid
sequenceDiagram
    participant W as Windows
    participant E as runtime, etw
    participant S as watch, session, audit
    participant O as organizer
    participant P as Page
    W->>E: a program started
    Note over E: Not a known name: dropped at once
    E->>S: signal with tool, rule and process
    Note over S: The new status counts only once it is saved
    S-->>S: the alert comes in front of the participant's other windows
    S->>O: every change that is not confirmed yet
    Note over O: Checks secret, order and status, then stores
    O-->>S: what is stored, and a decision if one waits
    Note over O: Within a second: a sound, and a line with the seat
    P->>O: loads again every 5 seconds
    O-->>P: this laptop needs someone
```

Besides that, `runtime` looks at all running programs again every 10 seconds, in case an
event was missed.

## The parts

All in `src/`. The tests have the same name in `tests/` or are in the file itself, unless
another name is given.

| Part | Job |
| --- | --- |
| `main.rs`, `lib.rs` | The commands and their options. Tests: `arguments`, `cli` |
| `start.rs` | After a double-click, or one command on Linux: which join file it is, the yes, and on Windows the new start as administrator, which runs `join`. Tests: `start`, `linux` |
| `processes/` | Which known AI tools run now. `mod.rs` has the names and the rules, `windows.rs` asks Windows, `linux.rs` asks Linux. Tests: `processes`, `linux` |
| `inventory/` | Which known tools are installed, only as information. `mod.rs` has the names and the rules. `windows.rs` and `linux.rs` open folders without following links. Tests: `inventory`, and in the files |
| `runtime.rs`, `runtime/` | Live events. `source.rs` says what a source must offer, `etw.rs` and `etw.c` are the one for Windows, `proc_events.rs` is the one for Linux, and `inbox.rs` is what both share. `session.rs` decides when to look at everything again, `report.rs` is the report of `monitor`. Tests: `runtime`, `monitor`, `linux` |
| `catalog.rs`, `artifact/` | Exact versions, by the fingerprint of the file. The list is in `catalog/`. `mod.rs` compares, and `windows.rs` proves which file a program runs. On Linux, `processes/linux.rs` just asks for it. Tests: in the files |
| `scan.rs`, `policy.rs`, `report.rs` | One look at the computer, what it suggests, and its report. Tests: `contracts`, `reports` |
| `model.rs`, `platform.rs`, `boot.rs`, `cancellation.rs` | Words that all parts share, the version of the system, its last start, Ctrl+C |
| `watch.rs` | Turns findings into signals |
| `session.rs` | The status and its rules. No files, no clock, no network |
| `audit.rs` | The laptop's log. A change takes effect only once it is saved |
| `alert.rs` | What the participant reads, and the message in front of the other windows. On Linux the terminal rings instead |
| `participant.rs` | A whole run on the laptop. One thread watches, one talks to the organizers, one writes to the window, and one shows alerts in front, so that none has to wait for another |
| `sync.rs` | The text of messages and replies |
| `connection.rs` | Join files, and both ends of the encrypted connection |
| `organizer.rs` | The event's file, and the rules for every message and decision |
| `screen.rs` | Who needs someone, and why: the organizers' page and the lines in their terminal. On the page they come first and in full, and everyone else takes one line. It has no scripts, and only the organizers' own computer can open it. After the event, the same sections in the order of the seats become the page of `summary` |
| `lab.rs`, `test_folder.rs` | Helpers for tests. Not part of the finished program |

`tests/end_to_end.rs`, `tests/privacy.rs` and `tests/measurements.rs` run the finished
program. `scripts/package.ps1` makes the package for the system that it runs on. GitHub does
all of this for every pull request, with the workflows in `.github/workflows/`.

## The status of a participant

Only `session.rs` changes it. A signal comes from the laptop, a decision from an organizer.

```mermaid
stateDiagram-v2
    state "Not verified" as N
    state "Verified" as V
    state "Action required" as A
    state "Suspended" as S
    state "Under review" as R
    [*] --> N
    N --> V: the check passed, and an organizer grants
    N --> A: a known tool, or monitoring does not work
    A --> N: a new check passed, or the run ended
    V --> A: a tool found only by its name
    V --> S: an exact version, or monitoring was lost
    V --> N: stopped, restarted, or time over
    A --> S: the same, if it was verified before
    A --> R: an organizer opens a review
    S --> R: an organizer opens a review
    S --> N: an organizer reinstates
    R --> N: an organizer reinstates
```

No signal ends a suspension or a review. Only a person does. The picture leaves out rare
cases, and `tests/session.rs` has them.

## What is stored and sent

| What | Form | Written by |
| --- | --- | --- |
| Join file | JSON: address, random ID, secret, certificate | `enroll` |
| The laptop's log | SQLite, version 1: `session`, `event` | `join` |
| Message and reply | JSON, in the [sync contract](sync-contract-v1.md) | `join`, `organizer` |
| The event's file | SQLite, version 5: `session` with the number of the seat, `identity`, `change`, `decision` | `enroll`, `organizer` |
| The page about the event | HTML without scripts | `summary` |

[Privacy](privacy.md) lists every field. The program does not convert old files: an event
is finished with the version of the program that started it.

## Rules that every change keeps

1. **People decide.** The program closes, blocks and changes nothing.
2. **Saved first.** A status that is not in the log does not count.
3. **Gaps are said.** What the program could not see is reported, never left out.
4. **A name is no proof.** Only an exact version is. Everything else asks a person to look.
5. **A message is a claim.** It comes from the participant's own laptop, so `organizer.rs`
   checks it.
6. **No private data.** No command lines, keys, screens or documents. The privacy test
   fails otherwise.
7. **No other program is started.** After a double-click, the program starts only itself
   again, as administrator. The same test checks that.
8. **One place for each system.** What asks Windows is in a file of its own, and so is what
   asks Linux.

## Where a change goes

| To do this | Start here | Also needed |
| --- | --- | --- |
| Add the name of an AI tool | `KNOWN_TOOLS` in `processes/mod.rs` | The source in [Known program names](process-snapshots.md#known-program-names), and a new `NAME_RULE_ID`: both sides compare it |
| Add an exact version | `catalog/` | The steps in [Artifact identity](artifact-identity.md). Whether it may suspend someone is the maintainer's decision |
| Add a kind of signal | `Signal` in `session.rs` | Its name in `audit.rs`, its text in `alert.rs`, `CAUSES` in `organizer.rs`. The organizers' side refuses a name that it does not know |
| Read another file on Linux | `processes/linux.rs` | The list in [Privacy](privacy.md#what-it-reads-on-linux). A test compares it with what the program opens |
| Use another function of the system | The file that asks the system | The list for [Windows](privacy.md#the-windows-functions-it-uses) or [Linux](privacy.md#what-it-reads-on-linux). A test compares both with the code |
| Support another system | [What a system has to offer](m8-plan.md#what-a-system-has-to-offer) | The M8 plan |

## How to take part

1. Choose a chunk of the [M7](m7-plan.md#chunks) or [M8 plan](m8-plan.md#chunks), or an
   [open issue](https://github.com/Piyush-xo-19/Anti-ai-guard-/issues).
2. Say in an issue that you take it, and wait for an answer. Nobody should build it twice.
3. One pull request for each chunk, with its tests and documents. The
   [checks](development.md#required-checks-for-each-feature-chunk) have to pass.

The [contribution guide](../CONTRIBUTING.md) has the rest.
