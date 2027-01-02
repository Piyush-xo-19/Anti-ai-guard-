Anti-AI Guard tells the organizers of a coding event when a known AI tool runs on a
participant's laptop. People look and decide. The program closes, blocks and changes nothing.

The zip is for Windows 11. The organizers need it, and most participants. The `.tar.gz` is for
participants with Ubuntu 24.04 or newer. Unpack the zip and begin with "Guide for organizers".

## Know this before you use it

- **The program is not signed.** Windows may say that it protected your PC, and on some
  laptops it does not let such programs start. `SHA256SUMS.txt` has the fingerprints of both
  packages. `Get-FileHash` in PowerShell, or `sha256sum` on Ubuntu, shows the one of your copy.
- **It finds tools by a list of names.** It does not find a program under another name, a tool
  that is not on the list, AI inside a code editor, or an AI website.
- **It runs on the participant's own laptop.** Whoever is administrator there can stop or
  change it. The organizers see that it stopped or is silent, and go and look.
- **No alert does not prove that no AI was used.** An alert does not prove that it was.

## Tested

- Both sides from start to end, as administrator, on Windows Server 2022 and 2025, and on
  Ubuntu 24.04 and 26.04, with harmless programs under the names of AI tools.
- On this Ubuntu, also the real Codex, Claude Code and OpenCode, without a login.
- Everything that needs no administrator rights, on Windows 11.

Not tested: live monitoring on Windows 11, a laptop with Ubuntu, two computers on one network,
real AI tools on Windows, and a real event.
