# M7 plan: an easier event day

Updated: 2027-01-01 (Asia/Calcutta)
State: proposed. Nothing here is built.

[Status](../PROJECT_STATUS.md) | [Versions](../README.md#development-roadmap) | [M6 plan](m6-plan.md) | [M8 plan: Linux](m8-plan.md) | [Guide for organizers](guide-organizer.md)

## Outcome and boundary

The organizers enroll a whole room at once and know at which seat an alert is. A
participant starts with a double-click. Then the first version can be published.

M7 adds no new way of detecting anything, and the program still decides nothing.

M7 comes before the [runs on real computers](m6-plan.md#m64-what-is-left-to-run). If the
program changed after them, they would have to be run again.

## Chunks

| Chunk | Today | Deliverable | Acceptance |
| --- | --- | --- | --- |
| M7.1 Seats | One command for each participant. The organizers write down who has which ID and look it up when an alert comes | `enroll --seats 1-40` makes the join files of a room, `seat-01.json` to `seat-40.json`. The page shows the seat beside the ID | One command makes all files. If a step fails, nothing stays behind, not even a new database ([issue 104](https://github.com/Piyush-xo-19/Anti-ai-guard-/issues/104)). Only numbers are accepted as a seat, so that no name gets in |
| M7.2 Alerts that nobody misses | The organizers' page changes without a sound. A participant sees an alert only if they look at the program's window | The organizers' program beeps once for each new alert, and the title of the page counts the laptops that need someone. On the laptop, Windows shows the alert in front of the other windows | One alert, one sound, although the page reloads every five seconds. Monitoring goes on while the message on the laptop is open |
| M7.3 A page for a full room | Every laptop takes a whole section, also if all is well | A laptop that is fine takes one line. Those that need someone come first, with what helps to decide | With 100 laptops, every alert is at the top and the page answers within a second. It works with a keyboard and a screen reader |
| M7.4 Start with a double-click | A participant opens a terminal as administrator and types two commands | A double-click on the program, in a folder with a join file. It says what it reads, asks for a yes, lets Windows ask for administrator rights, and starts | Without a yes, it reads nothing. Without a join file, or with several, it says what to do. Today's commands keep working |
| M7.5 After the event | The record is a database. Only the program can show it | `summary` writes one page with every alert and decision by seat, to print or to keep. Both guides say how long the data is kept | It holds what the organizers' page showed, and nothing else |
| M7.6 Ready to publish | A zip exists only as part of a test run on GitHub | The three withdrawn library versions are replaced ([issue 113](https://github.com/Piyush-xo-19/Anti-ai-guard-/issues/113)). The known names and exact versions of AI tools are checked again. A step on GitHub builds the zip of a version and prepares its release as a draft | Nothing is public before the maintainer publishes the draft. Its text lists the tested setups and the known limits |

After M7.6 come the runs on real computers, and then version 0.1.

## Decisions in this plan

| Question | Proposal |
| --- | --- |
| May the program know who sits where? | It knows the seat's number, never a name. The laptop does not send it |
| How long is an event's data kept, and who may read it? (V1-D07) | 30 days, unless the organizers tell the participants otherwise. Then the organizers delete the file. Only they read it |
| Does a laptop that stays silent lose its verification? (V1-D03, V1-D04) | Not by itself. The page shows it after 30 seconds, and a person goes and looks, as today |
| How does a participant see an alert? ([M4](m4-plan.md#still-open)) | In front of the other windows, and as text in the program's window as today |

## Left out

- Accounts for several organizers, and a server on the internet. One computer in the room
  is enough for a first event.
- AI features in code editors (V1-D05). The decision needs run 4 of the
  [runs on real computers](m6-plan.md#m64-what-is-left-to-run).
- Signing the program. It needs a certificate in the maintainer's name. Until then,
  [Windows can warn or block](m6-plan.md#still-open).
