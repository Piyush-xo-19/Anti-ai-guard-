# M7 plan: an easier event day

Updated: 2027-01-02 (Asia/Calcutta)
State: accepted 2027-01-01. M7.1 to M7.5 are implemented, and of M7.6 the step that prepares a release.

[Status](../PROJECT_STATUS.md) | [How the program is built](structure.md) | [M6 plan](m6-plan.md) | [M8 plan: Linux](m8-plan.md) | [Guide for organizers](guide-organizer.md)

## Outcome and boundary

The organizers enroll a whole room at once and know at which seat an alert is. A
participant starts with a double-click.

M7 adds no new way of detecting anything, and the program still decides nothing.

M7 comes before the [runs on real computers](m6-plan.md#m64-what-is-left-to-run). If the
program changed after them, they would have to be run again.

## Chunks

| Chunk | Today | Deliverable | Acceptance |
| --- | --- | --- | --- |
| [M7.1](#m71-seats) Seats | One command for each participant. The organizers write down who has which ID and look it up when an alert comes | **Implemented.** One command makes the join files of a room. The page shows the seat | If a step fails, nothing stays behind, not even a new database. A seat is a number, so that no name gets in |
| [M7.2](#m72-alerts-that-nobody-misses) Alerts that nobody misses | The organizers' page changes without a sound. A participant sees an alert only if they look at the program's window | **Implemented.** A sound for the organizers. A message in front of the other windows for the participant | One alert, one sound, although the page reloads every five seconds. Monitoring goes on while the message is open |
| [M7.3](#m73-a-page-for-a-full-room) A page for a full room | Every laptop takes a whole section, also if all is well | **Implemented.** A laptop that is fine takes one line. Those that need someone come first, with what helps to decide | With 100 laptops, every alert is at the top and the page answers within a second. It works with a keyboard and a screen reader |
| [M7.4](#m74-start-with-a-double-click) Start with a double-click | A participant opens a terminal as administrator and types two commands | **Implemented.** A double-click on the program, in a folder with a join file. It says what it reads, asks for a yes, lets Windows ask for administrator rights, and starts | Without a yes, it reads nothing. Without a join file, or with several, it says what to do. Today's commands keep working |
| [M7.5](#m75-after-the-event) After the event | The record is a database. Only the program can show it | **Implemented.** `summary` writes one page with every alert and decision by seat | It holds what the organizers' page showed, and nothing else |
| [M7.6](#m76-ready-to-publish) Ready to publish | A zip exists only as part of a test run on GitHub | **Implemented, except for the libraries.** A step on GitHub prepares the release of a version as a draft | Nobody else sees the draft before the maintainer publishes it. Public before that are the tag and, as for every run, the zip that the checks keep: with a GitHub account, everyone can download it |

After M7.6 comes [M8](m8-plan.md), and then the runs on real computers. The first version,
0.1, is for Windows and Ubuntu.

## Decisions in this plan

Accepted by the maintainer on 2027-01-01.

| Question | Decision |
| --- | --- |
| May the program know who sits where? | It knows the seat's number, never a name. The laptop does not send it |
| How long is an event's data kept, and who may read it? (V1-D07) | 30 days, unless the organizers tell the participants otherwise. Then the organizers delete the file. Only they read it |
| Does a laptop that stays silent lose its verification? (V1-D03) | Not by itself. The page shows it after 30 seconds, and a person goes and looks |
| How does a participant see an alert? | In front of the other windows, and as text in the program's window as before |

## Design

[How the program is built](structure.md) explains the parts that are named here.

```mermaid
flowchart LR
    enroll["enroll --seats 1-40<br/>M7.1"] --> files["seat-001.json ... seat-040.json"]
    enroll --> event[("The event's file:<br/>ID, secret, seat")]
    files -->|"one for each laptop"| start["A double-click starts join<br/>M7.4"]
    start -->|"messages, without the seat"| organizer["organizer"]
    start --> box["Message in front, M7.2"]
    organizer <--> event
    organizer --> page["Page in groups, M7.3"]
    organizer --> bell["Sound and one line, M7.2"]
    event --> summary["summary, M7.5"]
```

### M7.1: seats

```text
anti-ai-guard enroll --database event.db [--new] --address IP:PORT --seats 1-40 --out FOLDER
```

| Where | Change |
| --- | --- |
| `lib.rs` | `--seats N` or `--seats N-M`, from 1 to 999. `--out` then names a folder. Without `--seats`, one participant without a seat is enrolled, as today |
| `connection.rs` | `enroll` makes `seat-001.json`, `seat-002.json` and so on. Always three digits, so that the files are in order |
| `organizer.rs` | A column `seat INTEGER` in the table `session`, and `seat` in `SessionView`. A seat can be there twice: someone who is enrolled again keeps the number, and the older entry keeps its alerts. The event's file gets version 5. An event that began with version 4 is finished with the program that began it |
| `screen.rs` | "Seat 12" is the heading, with the ID beside it, also on the page that asks once more. Seats are in order, after those that need someone |

All or nothing: the empty join files come first, so that a taken name stops everything
early. Then comes the database, then all laptops in one transaction, then the contents of
the files, and the commit is last. When a step fails, the program deletes the files that
this run made, and the database if this run made it. `organizer --new` opens its ports
before it makes the database, for the same reason
([issue 104](https://github.com/Piyush-xo-19/Anti-ai-guard-/issues/104)).

The guide says to make a few spare seats: `enroll` cannot add anyone while the organizers'
program runs, because only one program can use the event's file.

### M7.2: alerts that nobody misses

| Where | Change |
| --- | --- |
| `screen.rs` | The title of the page starts with the number of laptops that need someone. `news` gives a line with the seat for each new reason to look at a laptop. Both use the rule that already puts these laptops at the top of the page |
| `main.rs`, `organizer` | A thread asks for `news` every second, prints it, and rings the terminal's bell once for all of it |
| `organizer.rs` | `silent` in `SessionView`. After a restart of the organizers' program, silence counts from its start. Otherwise every laptop would ring then |
| `participant.rs` | The person at the laptop gets a line together with whether it is an alert |
| `alert.rs` | For an alert, `WTSSendMessageW` lets Windows show the text in front of the other windows until the person presses OK. The program does not wait for that. Only `join` in a window of its own does this, not one whose output goes to a file |
| [`privacy.md`](privacy.md) | The new function in the list, which a test compares with the code |

A reason is told once for as long as it lasts: the same tool does not ring twice, another
one does, also if many are found at once. After an organizer settled the case, the same one
rings again. The organizers' own decisions do not ring.

`WTSSendMessageW` instead of the usual `MessageBoxW`: that one is in `user32.dll`, with which
a program could also read keys and other windows. The
[privacy test](privacy.md#how-this-is-checked) fails if this library is in the program, and
that stays so. The message does not take the keyboard, so nobody closes it by typing on. An
alert comes once for each tool, so messages do not pile up.

### M7.3: a page for a full room

| Group, from the top | Shown as |
| --- | --- |
| Needs someone | A whole section: the reason, the buttons, the history. New alerts come first, then those under review, then someone who left with an open alert |
| Not verified | One line for each laptop: seat, newest change, button. Those who can be verified now come first. Once that is decided, the line goes to the end, so the next one is on top |
| Verified | One line: seat and since when. Laptops that were silent for a while come first |
| No message yet | The seats only, in one line |

- A line also has the warnings of its laptop, and says if there was an alert before. The seat
  is a link to everything about that laptop: `/?key=...&laptop=ID`.
- **Stop reloading.** A reload every five seconds puts someone with a keyboard or a screen
  reader back to the top. With this link the page stands still, also through a decision.
  New alerts then show only in the terminal, so the page says in red that it stands still.
- The page stays without scripts and loads nothing from elsewhere.
- A test with 100 laptops, each with 1,000 changes, measures the answer.

### M7.4: start with a double-click

Without options, and with a join file beside it, the program asks for consent. Then it
starts itself once more, as `join` for that file and with administrator rights.

```mermaid
flowchart TD
    start["Started without options"] --> file{"How many join files<br/>are beside the program?"}
    file -->|"none"| help["Says to put the file there.<br/>In a terminal: the help, as today"]
    file -->|"several"| which["Says to leave only one"]
    file -->|"one"| ask["Says what it reads,<br/>keeps and sends"]
    ask -->|"anything but yes"| nothing["Reads nothing, ends"]
    ask -->|"yes, typed"| rights["Starts itself again.<br/>Windows asks for the rights"]
    rights -->|"refused"| how["Says that it cannot<br/>monitor without them"]
    rights -->|"allowed"| join["join --consent --include-path<br/>--file seat-012.json"]
```

| Where | Change |
| --- | --- |
| `lib.rs` | `Command::Start` when there are no options |
| `start.rs`, `main.rs` | The questions above. `ShellExecuteW` with `runas` starts the same file as `join`, with full paths. If a window belongs only to this program, it waits for Enter before it closes, so that the last lines can be read |
| `lib.rs`, `main.rs` | `join` needs no `--log` any more. Without it, the log is beside the join file, under the session's ID |
| [`privacy.md`](privacy.md) | "Starts no other program" gets one exception: the program starts itself, because Windows gives these rights only to a new start. `ShellExecuteW` comes into the list of functions |

- It looks only in its own folder, and only at names: `seat-`, anything, `.json`. So a copy
  that a browser saved as `seat-012 (1).json` counts too, and no other document is opened.
- A second double-click goes on with the same log, and so does the typed command. The log has
  the session's ID in its name and not the seat, because someone who is enrolled again gets
  a join file with the same seat. That one needs a new log, and the old one has to stay.
- A program that already has these rights, for example after "Run as administrator", goes on
  in the same window.
- Keys that were pressed in the window during the event do not close it at the end. If the
  person closes the window or Windows shuts down, the program does not wait for Enter.
- **Why not a program that always asks for these rights?** The organizers' commands would no
  longer work in a normal terminal.
- If Windows asks for the password of another account, the list of installed tools is the one
  of that account. That list is only information. Running tools are found in every account.

### M7.5: after the event

```text
anti-ai-guard summary --database event.db --out event.html
```

| Where | Change |
| --- | --- |
| `lib.rs`, `main.rs` | The command. It never replaces a file, and it needs the organizers' program to be closed |
| `organizer.rs` | Opens the event's file and changes nothing in it |
| `screen.rs` | The sections of the page without buttons, in the order of the seats, with every change and its date. At the top, the seats with an alert and those that never reported |
| Both guides | The data is kept for 30 days, and how to delete it |

- The page has no secret, no network address and no certificate in it. The privacy test
  searches it like everything else that the program writes.
- It says what was known at the end: for someone who is still "Verified", that the end of
  monitoring was never reported. Whether a laptop reports or is silent now is left out.
- The times in a table come from the laptop's clock, and those of the decisions from the
  organizers', as on the page during the event. The time zone is that of the computer on
  which `summary` runs.
- After a crash or a power cut, a write that was cut off is undone first, as at the next start
  of the organizers' program. Nothing else in the file changes.
- An entry is a join file. Someone who was enrolled again is there twice.

### M7.6: ready to publish

| Where | Change |
| --- | --- |
| `.github/workflows/release.yml` | For a tag such as `v0.1.0`: runs all checks, takes the packages that they made and tested, looks whether the tag is the version of the program, and makes a release with the packages and their SHA-256 as a **draft** |
| [The text of the release](release-notes.md) | The tested setups, the known limits, and that the program is not signed |
| [How to release a version](development.md#release-a-version) | Each step. The known names and the exact versions are looked at again just before, because these tools change every week |
| `Cargo.lock` | **Open:** newer versions of three libraries whose versions were withdrawn ([issue 113](https://github.com/Piyush-xo-19/Anti-ai-guard-/issues/113)). The weekly check then also fails for withdrawn versions |

- Only the job that makes the draft may write to the repository. GitHub has no right for
  releases alone, so that job runs nothing of the project or its libraries.
- A pull request that changes the workflow or the text rehearses everything except the draft.

## Still open

- **One decision for everyone who passed the check?** Today each laptop takes two clicks:
  the button, and the question whether it is the right participant. For a room of 40 that is
  80. The proposal: one page lists the seats of all that passed, never had an alert and are
  reporting, and asks once. It needs the maintainer's decision, because nobody would look at
  each of them any more.

## Left out

- Accounts for several organizers, and a server on the internet. One computer in the room
  is enough for a first event.
- AI features in code editors (V1-D05). The decision needs run 4 of the
  [runs on real computers](m6-plan.md#m64-what-is-left-to-run).
- Signing the program. It needs a certificate in the maintainer's name. Until then,
  [Windows can warn or block](m6-plan.md#still-open).
