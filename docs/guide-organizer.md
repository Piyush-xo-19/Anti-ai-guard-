# Anti-AI Guard: guide for organizers

The program shows you on whose laptop an AI tool runs. It decides nothing: a person goes
to the laptop, looks, and decides.

No competition has used it yet. Try all of this with two computers before the day.

## What it does not see

- AI websites in a browser. Block them on the venue's network, through DNS. A phone
  hotspot or a VPN still gets around that.
- AI features inside other programs, such as a code editor.
- AI tools that are not on its list:
  <https://github.com/Piyush-xo-19/Anti-ai-guard-/blob/main/docs/process-snapshots.md>
- A tool under another name, and a participant who hides one with administrator rights.
- On Ubuntu, a tool that ends within a second.
- Phones, other computers, virtual machines and WSL.

So you still need people in the room.

## You need

- One Windows 11 computer for the organizers. It stays on during the event.
- A network on which the laptops can reach that computer. Many guest networks prevent
  this.
- An address for that computer that stays the same. It is written into every join file.
- The folder with `anti-ai-guard.exe`, from the zip of a test run of the `main` branch on
  GitHub. Other builds hold changes that nobody has approved yet, and participants run the
  program as administrator.
- For participants with Ubuntu 24.04 or newer, the `.tar.gz` of the same run. No real laptop
  has used it yet, so try one before you rely on it.

## Before the day

1. Open a terminal in the folder with `anti-ai-guard.exe`. `ipconfig` shows the
   computer's address as "IPv4 Address". The commands here use 192.168.1.5.
2. Number the seats, and write down who sits where: the program knows no names. With
   several rooms, begin each with its own hundred, such as 101 and 201. Put a card with the
   number on each table. Someone who has to change the table takes the card along.
3. Make a join file for each seat, and for a few more than you need. `--new` starts the
   event's file, `event.db`.

       .\anti-ai-guard.exe enroll --new --database event.db --address 192.168.1.5:8471 --seats 1-45 --out seats

   The folder `seats` then holds `seat-001.json` to `seat-045.json`.
4. For another room, type the command again, with its numbers and without `--new`.
5. Give each participant the package for their system, and only the join file of their own
   seat. The guide for participants is in both packages. Pass on the one for Ubuntu as it is:
   unpacked on Windows, its program may not start any more. Never pass on `event.db`: it
   holds everyone's secrets.
6. Ask them to try the program at home, as their guide says. It is not signed, and on some
   laptops Windows blocks such programs. Plan another way to check those laptops.
7. Tell them how long you will keep the data.

## On the day

1. Start the organizer. When Windows asks, allow it on private networks only. The event's
   network must be set to "Private" in the Windows network settings of this computer.

       .\anti-ai-guard.exe organizer --database event.db --listen 192.168.1.5:8471

2. Open the printed address in a browser on this computer. Do not show the address to
   anyone: whoever has it can decide here.
3. A participant who is ready appears under "Not verified" with "Preflight passed" and a
   button. If the line says "There was an alert before.", click the seat to see what it was.
   If all is well, press "Grant verification". Each button asks once more: compare the seat,
   then press again. The next participant is then on top. The page shows the seat of the join
   file that a laptop uses. To see whether it is really there, compare the ID beside the seat
   with the first line of the participant's window.
4. Keep the page in view. Those who need someone are at the top, with a red border. Everyone
   else takes one line, and a click on the seat shows everything about that laptop. Among
   the verified ones, laptops that were silent for a while come first.

   The page reloads every five seconds. With a keyboard or a screen reader, press "Stop
   reloading" first, because each reload starts at the top again. New alerts then appear only
   in the terminal, until you load the page again.
5. Turn the sound of this computer on. When a laptop starts to need someone, the terminal
   rings once and says the seat and why, such as "Seat 12 (laptop-...): Ambiguous execution,
   ollama". The name of the browser tab then starts with the number of such laptops. Try the
   sound before the day: with a participant's laptop that you verified, press Ctrl+C there.

## What you see, and what to do

- Under "Verified", without a red sentence: all is well.
- "No message yet": nobody has used the join file of this seat.
- "No message yet since this program was started again": wait half a minute. Laptops that are
  still there report within seconds.
- "Verified (silent)": no message for 30 seconds. The laptop sleeps, has no network, or
  the program was stopped. Go and look. If all laptops turn silent at once, look at your own
  computer and the network first. Several computers together can also block it on purpose.
- "Action required" or "Suspended": go and look. The top line of the table says why:
  - "Prohibited execution": the program is exactly one of the versions of Codex, Claude Code
    or OpenCode that this product knows byte for byte. A verified session becomes
    "Suspended" by itself. Still go and look. On Ubuntu, such a version is only an "Ambiguous
    execution".
  - "Ambiguous execution": a program with the name of an AI tool ran. A name alone proves
    nothing. For both, "(10 processes)" is usually one app that was
    started once. If you do not see the tool, it may run in another account that is signed in
    on the laptop, or without a window.
  - "Monitoring unavailable": the program could not watch. Often it was not started as
    administrator.
- "Not verified" with "Participant stopped": they stopped the program.
- "Installed: claude-code" in the table: that AI tool is on the laptop, but none ran during
  the check. This is only information. The program looks for Codex, Claude Code and OpenCode,
  and not in every folder, so a laptop without this line can still have AI tools.
- "An alert is still waiting for a decision": the red lines in the table say what happened.
  Stopping or restarting the program does not settle an alert. Your decision does: for
  someone who is "Not verified" now, that is "Grant verification" after a new check. Someone
  who left stays in the list, so at the end of the event everyone is in it.
- "The laptop was silent for 20 minutes in total while it was verified": ask where it was.
  On a phone hotspot, for example, AI websites are not blocked. If every laptop says the
  same, your own computer slept or the network was down.
- A red sentence about missing changes, or about a laptop that contradicts what it sent or
  claims a status that you did not give: its record cannot be trusted. Someone may have
  deleted its file or changed the program. Go and look. If the page offers only "Reinstate",
  press it once the case is settled. The participant then starts the program again.
- "The laptop could not save a change": what it found then can be missing from the table. Go
  and look, for example for a full disk. No decision is possible until the participant has
  pressed Ctrl+C and started the program again. If their window then says "The session
  record cannot be saved." once more, enroll them again, as described below. Otherwise one
  restart was enough: this sentence stays on the page, so go by the status and the buttons.
- "The laptop's log is behind what it sent before": the record on the laptop was deleted or
  replaced, or the program was started in another folder. The record is beside the join
  file, and its name has the participant's ID, such as `laptop-91613dd5.db`. No decision is
  possible until they start the program in the folder with the old record. If that is gone,
  look at the laptop. If all is well, enroll them again, as described below.

To settle a case, press "Open a review" if the page offers it, and look at the laptop. If
all is well, press "Reinstate". While the program runs on the laptop, it takes a decision
within seconds. After that, the page shows the next step:

- "Grant verification": press it.
- "Open a review": the table says what is wrong now. Settle that in the same way.
- "Not verified" without a button: the participant presses Ctrl+C and starts the program
  again. Then press "Grant verification".

To add a participant during the event, give them a join file that is left. If there is
none, stop the organizer with Ctrl+C, enroll another seat, and start it again. The laptops
connect again by themselves. The page has a new address.

To enroll someone again, do the same with their own number and a new folder, such as
`--seats 12 --out again`. The new join file takes the place of the old one in their folder.
The old record stays there, and a new one begins. The page then shows the seat twice,
because the old entry stays in the list.

Always go on with the same `event.db`. An older copy misses later reports and decisions.

## Afterwards

Keep your organizer running until every participant's program has said "Monitoring has
ended." without saying that part of their record has not reached you. Only then let them
delete their folder: until then, it holds the only copy of what is missing. If a laptop
cannot get there, have its folder kept and stop anyway: a later run can still send the rest
to an organizer started with the same `event.db`.

This shows that what was saved has arrived, not that nothing was missed.

Then stop with Ctrl+C, and write one page about the whole event:

    .\anti-ai-guard.exe summary --database event.db --out event.html

Open `event.html` in a browser. It starts with the seats that had an alert and those that
never reported. Below, in the order of the seats, is every change and every decision, with
its date. It has no names and no secrets, but only organizers should read it. An alert is a
reason to ask, not proof that someone cheated.

`event.db` holds the same, and also the secrets of the join files. 30 days after the event,
or when you told the participants, delete `event.db`, `event.html`, the join files, your list
of names and every copy, and empty the recycle bin. If someone still questions a result
then, tell the participants before you keep the files for longer.

The program itself is only its folder. Windows also remembers that you allowed it on the
network. You can undo that under "Allow an app through Windows Firewall".
