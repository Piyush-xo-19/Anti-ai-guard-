# The official packages of the pinned versions: only sizes, fingerprints and what is in them.
here=$(mktemp -d); cd "$here"
get() { curl -sSfL --retry 2 -o "$2" "$1" || echo "SAY no $1"; }
say() { [ -f "$2" ] && echo "SAY $1 $(stat -c %s "$2") $(sha256sum "$2" | cut -d' ' -f1)"; }
codex=https://github.com/openai/codex/releases/download/rust-v0.166.0/codex-x86_64-unknown-linux-musl.tar.gz
get $codex codex.tar.gz; say codex.tar.gz codex.tar.gz
mkdir codex; tar -xzf codex.tar.gz -C codex; (cd codex; find . -type f | head -5 | while read -r f; do say "codex/$f" "$f"; done)
curl -sSfL https://api.github.com/repos/openai/codex/releases/tags/rust-v0.166.0 > codex.json
python3 - <<'PY'
import json
for asset in json.load(open("codex.json"))["assets"]:
    if asset["name"].startswith("codex-x86_64-unknown-linux") : print("SAY api", asset["name"], asset["size"], asset.get("digest"))
PY
claude=https://downloads.claude.ai/claude-code-releases/2.1.316
get $claude/linux-x64/claude claude; say claude claude
get $claude/manifest.json manifest.json
python3 - <<'PY'
import json
manifest = json.load(open("manifest.json"))
for name, entry in manifest["platforms"].items():
    if name.startswith("linux-x64"): print("SAY manifest", name, json.dumps(entry))
PY
one=https://github.com/anomalyco/opencode/releases/download/v1.19.5/opencode-linux-x64.tar.gz
get $one one.tar.gz; say one.tar.gz one.tar.gz
mkdir one; tar -xzf one.tar.gz -C one; (cd one; find . -type f | head -5 | while read -r f; do say "one/$f" "$f"; done)
curl -sSfL https://api.github.com/repos/anomalyco/opencode/releases/tags/v1.19.5 > one.json
python3 - <<'PY'
import json
for asset in json.load(open("one.json"))["assets"]:
    if asset["name"].startswith("opencode-linux-x64") : print("SAY api", asset["name"], asset["size"], asset.get("digest"))
PY
for name in opencode-linux-x64.tar.gz opencode-linux-x64.zip opencode-linux-x64; do
  echo "SAY two $name $(curl -sSIL -o /dev/null -w '%{http_code} %{content_type}' https://opencode.ai/files/bin/2.2.5/$name)"
done
two=https://opencode.ai/files/bin/2.2.5/opencode-linux-x64.tar.gz
if get $two two.tar.gz && [ -f two.tar.gz ]; then
  say two.tar.gz two.tar.gz
  mkdir two; tar -xzf two.tar.gz -C two; (cd two; find . -type f | head -5 | while read -r f; do say "two/$f" "$f"; done)
fi
# What npm installs, which is how many people get them.
mkdir npm; cd npm; npm init -y > /dev/null
for package in @openai/codex@0.166.0 @anthropic-ai/claude-code@2.1.316 opencode-ai@1.19.5 @opencode/cli@2.2.5; do
  npm install --no-audit --no-fund "$package" > /dev/null 2>&1 || echo "SAY npm has no $package"
done
find . -type f -size +20M | head -12 | while read -r f; do say "npm $f" "$f"; done
