#!/usr/bin/env bash
# Laptop card census, offline truth gate, and 2-minute stranger rehearsal.
# Run on Maciej's laptop in WSL Ubuntu. Do not treat a cloud VM as the gate.
#
# Usage:
#   bash v2/tools/stranger-smoke.sh
#   bash v2/tools/stranger-smoke.sh --skip-build
#
# Exit codes:
#   0  all steps passed
#   1  card census failed
#   2  truth gate failed
#   3  stranger rehearsal failed
set -euo pipefail

SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
V2_DIR=$(cd "$SCRIPT_DIR/.." && pwd)
REPO_ROOT=$(cd "$V2_DIR/.." && pwd)
CARDS_DIR="$V2_DIR/data/cards"
SHARDS_DIR="$V2_DIR/shards"
SKIP_BUILD=0

ensure_writable_tmpdir() {
  local d="${TMPDIR:-/tmp}"
  if [[ -d "$d" && -w "$d" ]]; then
    return 0
  fi
  local fallback="$REPO_ROOT/dist/.tmp"
  mkdir -p "$fallback"
  export TMPDIR="$fallback"
  export TMP="$fallback"
  export TEMP="$fallback"
}

ensure_writable_cargo_home() {
  local home="${CARGO_HOME:-$HOME/.cargo}"
  local registry="$home/registry"
  if [[ -d "$home" && -w "$home" ]]; then
    if [[ ! -e "$registry" || ( -d "$registry" && -w "$registry" ) ]]; then
      return 0
    fi
  fi
  export CARGO_HOME="$REPO_ROOT/dist/.cargo-home"
  mkdir -p "$CARGO_HOME"
  echo "stranger-smoke: CARGO_HOME was not writable; using $CARGO_HOME"
}

ensure_writable_tmpdir

for arg in "$@"; do
  case "$arg" in
    --skip-build) SKIP_BUILD=1 ;;
    -h|--help)
      echo "Usage: bash v2/tools/stranger-smoke.sh [--skip-build]"
      echo "Exit 0 = all passed. 1 = census. 2 = truth gate. 3 = stranger rehearsal."
      exit 0
      ;;
    *)
      echo "stranger-smoke: unknown argument: $arg" >&2
      exit 3
      ;;
  esac
done

PASS_CENSUS=FAIL
PASS_GATE=FAIL
PASS_STRANGER=FAIL
GATE_EXIT="not run"
CENSUS_EXIT="not run"
STRANGER_EXIT="not run"

echo "=== Step A: card census ==="
set +e
python3 - "$CARDS_DIR" "$SHARDS_DIR" <<'PY'
import json
import os
import sys

cards_root = sys.argv[1]
shards_root = sys.argv[2]
if not os.path.isdir(cards_root):
    print(f"census: missing cards directory: {cards_root}", file=sys.stderr)
    sys.exit(1)

def inspect(path, rel):
    try:
        with open(path, encoding="utf-8") as fh:
            card = json.load(fh)
    except (OSError, json.JSONDecodeError) as exc:
        print(f"census: invalid JSON {rel}: {exc}", file=sys.stderr)
        return None
    if not isinstance(card, dict):
        print(f"census: {rel} is not a JSON object", file=sys.stderr)
        return None
    return card

def tally(card, stats):
    sources = card.get("sources")
    status = str(card.get("status") or "")
    has_url = False
    if isinstance(sources, list):
        if len(sources) == 0:
            stats["empty_sources"] += 1
        for source in sources:
            if isinstance(source, dict) and str(source.get("url") or "").strip():
                has_url = True
                break
    else:
        stats["empty_sources"] += 1
    if has_url:
        stats["sourced"] += 1
    if "unsourced - needs review" in status.lower() or status.lower().startswith("unsourced"):
        stats["unsourced_status"] += 1

stats = {"sourced": 0, "unsourced_status": 0, "empty_sources": 0}
by_folder = {}
base_total = 0
shard_total = 0
invalid = 0

for dirpath, dirnames, filenames in os.walk(cards_root):
    dirnames.sort()
    for name in sorted(filenames):
        if not name.endswith(".json"):
            continue
        path = os.path.join(dirpath, name)
        rel = os.path.relpath(path, cards_root)
        top = rel.split(os.sep, 1)[0] if os.sep in rel else "."
        by_folder[top] = by_folder.get(top, 0) + 1
        base_total += 1
        card = inspect(path, os.path.join("data/cards", rel))
        if card is None:
            invalid += 1
            continue
        tally(card, stats)

if os.path.isdir(shards_root):
    for shard_id in sorted(os.listdir(shards_root)):
        cards_dir = os.path.join(shards_root, shard_id, "cards")
        if not os.path.isdir(cards_dir):
            continue
        for name in sorted(os.listdir(cards_dir)):
            if not name.endswith(".json"):
                continue
            path = os.path.join(cards_dir, name)
            if not os.path.isfile(path):
                continue
            shard_total += 1
            card = inspect(path, os.path.join("shards", shard_id, "cards", name))
            if card is None:
                invalid += 1
                continue
            tally(card, stats)

combined = base_total + shard_total
print(f"base cards (v2/data/cards): {base_total}")
for folder in sorted(by_folder):
    print(f"  {folder}: {by_folder[folder]}")
print(f"shard cards (v2/shards/*/cards): {shard_total}")
print(f"combined total: {combined}")
print(f"sourced (at least one source url): {stats['sourced']}")
print(f"status unsourced - needs review: {stats['unsourced_status']}")
print(f"empty sources: {stats['empty_sources']}")
print(f"invalid json: {invalid}")
if combined == 0 or invalid:
    sys.exit(1)
PY
CENSUS_EXIT=$?
set -e
if [[ "$CENSUS_EXIT" -eq 0 ]]; then
  PASS_CENSUS=PASS
  echo "Step A: PASS (exit $CENSUS_EXIT)"
else
  echo "Step A: FAIL (exit $CENSUS_EXIT)"
  echo
  echo "=== summary ==="
  echo "census: FAIL (exit $CENSUS_EXIT)"
  echo "truth-gate: not run"
  echo "stranger: not run"
  exit 1
fi

echo
echo "=== Step B: truth gate (offline) ==="
GATE_BIN=""
if [[ -x "$V2_DIR/tools/truth-gate/target/release/truth-gate" ]]; then
  GATE_BIN="$V2_DIR/tools/truth-gate/target/release/truth-gate"
elif [[ -x "$V2_DIR/tools/truth-gate/target/debug/truth-gate" ]]; then
  GATE_BIN="$V2_DIR/tools/truth-gate/target/debug/truth-gate"
fi

set +e
if [[ -n "$GATE_BIN" ]]; then
  "$GATE_BIN" \
    --cards "$V2_DIR/data/cards" \
    --shards "$V2_DIR/shards" \
    --schema "$V2_DIR/data/schema.json" \
    --catalog "$V2_DIR/data/catalog.json" \
    --config "$V2_DIR/tools/truth-gate/truth-gate.toml"
  GATE_EXIT=$?
elif command -v cargo >/dev/null 2>&1; then
  ensure_writable_cargo_home
  cargo run --manifest-path "$V2_DIR/tools/truth-gate/Cargo.toml" --quiet -- \
    --cards "$V2_DIR/data/cards" \
    --shards "$V2_DIR/shards" \
    --schema "$V2_DIR/data/schema.json" \
    --catalog "$V2_DIR/data/catalog.json" \
    --config "$V2_DIR/tools/truth-gate/truth-gate.toml"
  GATE_EXIT=$?
else
  echo "truth-gate: no compiled binary and cargo is not on PATH" >&2
  GATE_EXIT=2
fi
set -e

if [[ "$GATE_EXIT" -eq 0 ]]; then
  PASS_GATE=PASS
  echo "Step B: PASS (exit $GATE_EXIT, no hard failure)"
else
  echo "Step B: FAIL (exit $GATE_EXIT)"
  echo
  echo "=== summary ==="
  echo "census: $PASS_CENSUS (exit $CENSUS_EXIT)"
  echo "truth-gate: FAIL (exit $GATE_EXIT)"
  echo "stranger: not run"
  exit 2
fi

echo
echo "=== Step C: clean stranger rehearsal ==="

fail_stranger() {
  echo "Step C: FAIL ($1)"
  STRANGER_EXIT=3
  echo
  echo "=== summary ==="
  echo "census: $PASS_CENSUS (exit $CENSUS_EXIT)"
  echo "truth-gate: $PASS_GATE (exit $GATE_EXIT)"
  echo "stranger: FAIL (exit 3)"
  exit 3
}

if [[ "$SKIP_BUILD" -eq 0 ]]; then
  if [[ ! -d "$V2_DIR/node_modules" ]]; then
    if ! (cd "$V2_DIR" && npm ci); then
      echo "stranger-smoke: npm ci failed; falling back to npm install --no-save"
      (cd "$V2_DIR" && npm install --no-save) || fail_stranger "npm ci and npm install --no-save failed"
    fi
  fi
  (cd "$V2_DIR" && npm run build) || fail_stranger "npm run build failed"
else
  echo "skipping build (--skip-build)"
fi

if [[ ! -d "$V2_DIR/_site" ]]; then
  fail_stranger "v2/_site is missing"
fi

bash "$V2_DIR/tools/package-release.sh" || fail_stranger "package-release.sh failed"

VERSION=$(python3 - "$V2_DIR/package.json" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as fh:
    version = str(json.load(fh).get("version") or "").strip()
print(version if version.startswith("v") else f"v{version}")
PY
)
ARCHIVE="$REPO_ROOT/dist/galion-knowledge-${VERSION}.tar.gz"
if [[ ! -f "$ARCHIVE" ]]; then
  fail_stranger "missing archive $ARCHIVE"
fi

WORKDIR=$(mktemp -d)
SERVER_PID=""
cleanup() {
  if [[ -n "${SERVER_PID}" ]] && kill -0 "$SERVER_PID" 2>/dev/null; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -rf "$WORKDIR"
}
trap cleanup EXIT

tar -xzf "$ARCHIVE" -C "$WORKDIR"
UNPACK=$(find "$WORKDIR" -mindepth 1 -maxdepth 1 -type d | head -n 1)
if [[ -z "$UNPACK" || ! -f "$UNPACK/serve.py" || ! -d "$UNPACK/_site" ]]; then
  fail_stranger "unpacked archive is missing serve.py or _site"
fi

PORT=$(python3 - <<'PY'
import socket
sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.bind(("127.0.0.1", 0))
print(sock.getsockname()[1])
sock.close()
PY
)

python3 "$UNPACK/serve.py" --port "$PORT" --dir "$UNPACK/_site" >"$WORKDIR/serve.log" 2>&1 &
SERVER_PID=$!

READY=0
for _ in $(seq 1 50); do
  if python3 - "$PORT" <<'PY'
import sys, urllib.request
port = sys.argv[1]
try:
    urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=0.4)
except Exception:
    sys.exit(1)
PY
  then
    READY=1
    break
  fi
  sleep 0.1
done
if [[ "$READY" -ne 1 ]]; then
  fail_stranger "server did not become ready on 127.0.0.1:$PORT"
fi

HOME_CHECK=$(python3 - "$PORT" <<'PY'
import sys, urllib.request
port = sys.argv[1]
try:
    with urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=5) as resp:
        body = resp.read()
        code = resp.getcode()
except Exception as exc:
    print(f"home request failed: {exc}")
    sys.exit(1)
if code != 200:
    print(f"GET / returned HTTP {code}")
    sys.exit(1)
if not body.strip():
    print("GET / returned empty body")
    sys.exit(1)
text = body.decode("utf-8", "replace").lower()
if "<html" not in text:
    print("GET / did not return HTML")
    sys.exit(1)
print("GET / HTTP 200 with non-empty HTML")
PY
) || fail_stranger "GET / failed"
echo "$HOME_CHECK"

CARD_REL=$(python3 - "$UNPACK/_site" <<'PY'
import os, sys
site = sys.argv[1]
article = os.path.join(site, "article")
if not os.path.isdir(article):
    sys.exit(1)
for name in sorted(os.listdir(article)):
    index = os.path.join(article, name, "index.html")
    if os.path.isfile(index):
        print(f"/article/{name}/")
        sys.exit(0)
sys.exit(1)
PY
) || fail_stranger "no card page found under unpacked _site/article"

CARD_CHECK=$(python3 - "$PORT" "$CARD_REL" <<'PY'
import sys, urllib.request
port, path = sys.argv[1], sys.argv[2]
try:
    with urllib.request.urlopen(f"http://127.0.0.1:{port}{path}", timeout=5) as resp:
        body = resp.read().decode("utf-8", "replace")
        code = resp.getcode()
except Exception as exc:
    print(f"card request failed: {exc}")
    sys.exit(1)
if code != 200:
    print(f"GET {path} returned HTTP {code}")
    sys.exit(1)
needles = ["<h1", "Sources", "pill-claim"]
missing = [n for n in needles if n not in body]
if missing:
    print(f"GET {path} missing card structure: {', '.join(missing)}")
    sys.exit(1)
print(f"GET {path} HTTP 200 with title/source/claim structure")
PY
) || fail_stranger "card page check failed"
echo "$CARD_CHECK"

MISSING_CHECK=$(python3 - "$PORT" <<'PY'
import sys, urllib.error, urllib.request
port = sys.argv[1]
path = "/cards/this-card-does-not-exist-galion-smoke/"
try:
    urllib.request.urlopen(f"http://127.0.0.1:{port}{path}", timeout=5)
except urllib.error.HTTPError as exc:
    if exc.code == 404:
        print(f"GET {path} HTTP 404 (unknown stays unknown)")
        sys.exit(0)
    print(f"GET {path} returned HTTP {exc.code}, expected 404")
    sys.exit(1)
except Exception as exc:
    print(f"missing-path request failed: {exc}")
    sys.exit(1)
print(f"GET {path} did not return 404")
sys.exit(1)
PY
) || fail_stranger "missing card path did not return 404"
echo "$MISSING_CHECK"

PASS_STRANGER=PASS
STRANGER_EXIT=0
echo "Step C: PASS (exit 0)"
echo
echo "=== summary ==="
echo "census: $PASS_CENSUS (exit $CENSUS_EXIT)"
echo "truth-gate: $PASS_GATE (exit $GATE_EXIT)"
echo "stranger: $PASS_STRANGER (exit $STRANGER_EXIT)"
echo "all steps: PASS"
exit 0
