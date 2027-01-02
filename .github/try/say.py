import json, os, re, sys
part = sys.argv[1]
keep = re.compile(r"^SAY |^MEASURED |^\d+ (caught|DOES|MISSED)|^error|^ +--> |panicked at|^ +left: |^ +right: |^test result|FAILED$|AssertionError")
text = re.sub(r"\x1b\[[0-9;]*m", "", open("out.txt", encoding="utf-8", errors="replace").read())
said, lines = [], text.splitlines()
for number, line in enumerate(lines):
    if keep.search(line) and line.strip() not in said:
        if "panicked at" in line and number + 1 < len(lines):
            line += " | " + lines[number + 1]
        said.append(line.strip())
names = []
for number, line in enumerate(said):
    limit = 90 if line[0].isdigit() else 700 if line.startswith(('SAY', 'MEASURED')) else 330
    for piece in range((min(len(line), limit) + 84) // 85):
        names.append(f"{part}-{number:02}.{piece} {line[piece * 85:piece * 85 + 85]}")
key = "p" + part.replace("-", "_")
with open(os.environ["GITHUB_OUTPUT"], "a") as out:
    out.write(key + "=" + ",".join(json.dumps(name) for name in names[:12 if part.startswith('win') else 100 if part.startswith('fetch') else 45] or [part + " said nothing"]) + "\n")
