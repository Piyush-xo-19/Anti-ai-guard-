# Which tests failed in how many of the runs, and with what message.
import collections, pathlib, re, sys
found, other = collections.Counter(), collections.Counter()
runs = sorted(pathlib.Path(".").glob("run-*.txt"))
failed = 0
for run in runs:
    text = run.read_text(encoding="utf-8", errors="replace").replace("\r", "")
    names = set(re.findall(r"^test (\S+)(?: - should panic)? \.\.\. FAILED$", text, re.M))
    errors = [line for line in text.splitlines() if line.startswith("error")]
    failed += bool(names or errors)
    for name in names:
        block = re.search(r"^---- " + re.escape(name) + r" stdout ----\n(.*?)(?=^---- |^failures:)", text, re.M | re.S)
        lines = [line.strip() for line in (block.group(1) if block else "").splitlines() if line.strip()]
        start = next((n for n, line in enumerate(lines) if "panicked at" in line), 0)
        place = re.sub(r".*panicked at ", "", lines[start]) if lines else ""
        message = re.sub(r"\d{3,}", "#", " ".join(lines[start + 1:start + 4]))
        found[name, place, message[:330]] += 1
    if not names:
        other.update(errors[:2])
print(f"SAY {failed} of {len(runs)} runs failed")
for (name, place, message), count in found.most_common(6):
    print(f"SAY {count}x {name} at {place} {message}")
for line, count in other.most_common(3):
    print(f"SAY {count}x without a test: {line[:200]}")
