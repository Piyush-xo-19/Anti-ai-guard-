# Anti-AI Guard: guide for participants

AI help is not allowed in this competition. This program tells the organizers when an AI
tool runs on your laptop. You start it yourself, and you can stop it at any time.

## What it does

- It looks at which programs run. Everything about programs that are not AI tools is
  dropped at once.
- When you start it, it also looks for Codex, Claude Code and OpenCode in the folders in
  which your laptop looks for programs. The organizers see which of them are installed.
  That alone is no problem.
- It tells the organizers which AI tool it found and when, and whether it still works.
  They also see for how long your laptop did not report. On their page you are the number
  of your seat, not a name.
- It does not read what you type, your screen, your documents, your browser, or what a
  program was started with.
- It closes, blocks and changes nothing, and it installs nothing.

The full list of what it reads, keeps and sends is here:
<https://github.com/Piyush-xo-19/Anti-ai-guard-/blob/main/docs/privacy.md>

## You need

- Windows 11, or Ubuntu 24.04 or newer, on an Intel or AMD processor.
- An account that can run programs as administrator. Only an administrator can see every
  program that starts.
- The folder with the program. Its name is `anti-ai-guard.exe`, which Windows may show
  without `.exe`, or `anti-ai-guard` on Ubuntu. If you got a package, unpack it first:
  right-click the zip file and choose "Extract all", or on Ubuntu the `.tar.gz` file and
  "Extract".
- A file from the organizers that is only yours. Its name has the number of your seat. Here
  it is `seat-012.json`. Whoever has it can report in your place, so do not pass it on.

Before the day, try whether the program runs. On Windows, right-click it, choose "Run as
administrator" and agree. On Ubuntu, do step 3 below. If the program writes a text, it
works. Close the window. Without your yes, the program reads and sends nothing.

The program is not signed, so Windows may first say that it protected your PC. If you have
the program from the organizers, choose "More info" and then "Run anyway". If there is no
such button, or something else is missing, tell the organizers before the day. Do not
change your security settings for it.

## Start

1. Close AI tools. Chat apps and Ollama can keep running without a window. On Windows, look
   near the clock. On Ubuntu, this command stops Ollama until the laptop starts again:
   `sudo systemctl stop ollama`. A tool that is installed and does not run is fine. If
   another account is signed in on the laptop, sign it out: its AI tools count as well.
2. Put your file in the folder with the program.
3. On Windows, double-click the program. On Ubuntu, right-click an empty place in the folder,
   choose "Open in Terminal", and type this. It asks for your password, and shows nothing
   while you type that.

       sudo env "PATH=$PATH" ./anti-ai-guard

4. The program says what it reads, keeps and sends. If you agree, type `yes` and press Enter.
5. Only on Windows, you are asked whether the app may make changes to your device. Choose
   "Yes". Windows asks this for every program with administrator rights, and this one still
   changes nothing. It goes on in a new window.
6. Wait for "The check passed", and then for "An organizer verified your session". Keep
   the window open.

If the double-click does not work on Windows, a command does the same:

1. Right-click the folder with the program and choose "Copy as path".
2. Right-click the Start button, choose "Terminal (Admin)" and agree when Windows asks.
3. Type `cd` and a space, press Ctrl+V, then Enter.
4. Type this with the number of your own file, then Enter. With `--consent` you agree to
   what is described above.

       .\anti-ai-guard.exe join --consent --include-path --file seat-012.json

## What it tells you

All of it is in the program's window. On Windows, an alert also comes in front of your other
windows, and stays there until you press OK. That only closes the message. On Ubuntu, the
window only rings, so keep it in view.

- "An organizer verified your session. Monitoring is on." All is well.
- "... is running", or "A program that looks like ... is running". Close that program. If
  you do not see it, sign out every other account, or restart the laptop and begin again
  with step 1. If you were not verified yet, press Ctrl+C and start the program again.
  Otherwise an organizer comes to you. If it is not an AI tool, show them: a person decides,
  never the program.
- "The organizers cannot be reached." Keep the window open and look at your Wi-Fi. Your
  record stays on the laptop and is sent later.
- "Monitoring is not working." Tell an organizer.

If the window was closed or the laptop restarted, begin again with step 1, in the same
folder. Your record goes on in the file beside your own. An organizer has to verify you
again.

## Afterwards

1. Press Ctrl+C and wait for "Monitoring has ended." Without Ctrl+C, it ends after 8
   hours. Do not close the window before that: the program may then end before the organizers
   have everything, and you would not see it.
2. If the window was closed early, or it said that part of your record has not reached the
   organizers, keep the folder: what is missing is still in it. Show them the laptop. When
   their computer can be reached, close AI tools, start the program again, wait half a
   minute and press Ctrl+C. Repeat until it says "Monitoring has ended." without saying
   that part of your record has not reached them. If a line that starts with "error:"
   appears instead, keep the folder and tell them.
3. Delete the folder when the organizers say so. Nothing else was put on your laptop.

The organizers delete what your laptop sent them 30 days after the event, unless they told
you another time.
