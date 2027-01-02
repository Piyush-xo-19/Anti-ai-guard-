# The real tools in the pinned versions, without any login. Each is started for a moment.
guard=$PWD/target/debug/anti-ai-guard
cargo build --locked --offline 2>&1 | tail -1
here=$(mktemp -d); cd "$here"; export HOME=$here/home; mkdir "$HOME"
say() { python3 -c '
import json, sys
text = sys.stdin.read()
try: report = json.loads(text)
except ValueError: print("SAY", sys.argv[1], "no report:", text[:200].replace("\n", " ")); sys.exit()
report = report.get("latest_snapshot") or report
found = [(f["tool_id"], f.get("artifact_rule_id") or f["indicator_rule_id"], f["evidence_class"], f["action"]) for f in report["findings"]]
print("SAY", sys.argv[1], json.dumps(found), [(c["state"], c["gaps"]) for c in report["collectors"]])
' "$1"; }
npm install --global --prefix "$here/npm" --no-audit --no-fund @openai/codex@0.166.0 @anthropic-ai/claude-code@2.1.316 opencode-ai@1.19.5 > npm.txt 2>&1 || echo "SAY npm: $(tail -3 npm.txt | tr '\n' ' ')"
npm install --global --prefix "$here/two" --no-audit --no-fund @opencode/cli@2.2.5 > npm.txt 2>&1 || echo "SAY npm two: $(tail -3 npm.txt | tr '\n' ' ')"
$guard inventory --consent --json --npm-prefix "$here/npm" > out.json; say "inventory npm" < out.json
$guard inventory --consent --json --bin-root "$here/npm/bin" > out.json; say "inventory bin" < out.json
$guard inventory --consent --json --npm-prefix "$here/two" > out.json; say "inventory two" < out.json
look() {
  name=$1; shift
  "$@" > "$name.txt" 2>&1 &
  started=$!
  sleep 4
  before=$(date +%s%N)
  sudo "$guard" processes --consent --json > out.json
  after=$(date +%s%N)
  say "$name ($(( (after - before) / 1000000 )) ms)" < out.json
  kill $started 2>/dev/null; sudo pkill -x codex; sudo pkill -x claude; sudo pkill -x opencode; sudo pkill -f opencode.exe; sleep 1
}
look codex sh -c "sleep 30 | '$here/npm/bin/codex' app-server"
look claude script -qfc "'$here/npm/bin/claude'" /dev/null
look one "$here/npm/bin/opencode" serve --port 0
look two "$here/two/bin/opencode" serve --port 0
# Heard of at the start, and then recognized by the full look that follows.
(sleep 3; sleep 20 | "$here/npm/bin/codex" app-server > /dev/null 2>&1) &
sudo "$guard" monitor --processes --consent --json --duration-secs 12 > out.json
python3 - <<'PY'
import json
report = json.load(open("out.json"))
print("SAY monitor", {k: v for k, v in report.items() if k in ("generations", "received_events", "loss", "source_error", "complete", "too_short_to_read")})
PY
say "monitor snapshot" < out.json
sudo pkill -x codex
# The official file of Claude Code on its own, under another name, and changed by one byte.
file=$(readlink -f npm/bin/claude)
cp "$file" claude; look "claude renamed after its start" script -qfc ./claude /dev/null
# These bytes of the header mean nothing, so the program runs as before.
cp "$file" claude; printf 'x' | dd of=claude bs=1 seek=12 conv=notrunc status=none
echo "SAY other bytes: $(cmp -l "$file" claude | wc -l), runs: $(./claude --version 2>&1 | head -1)"
look "claude one byte changed" script -qfc ./claude /dev/null
