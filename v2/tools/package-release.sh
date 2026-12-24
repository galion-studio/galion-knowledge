#!/usr/bin/env bash
# Pack a stranger-installable Galion Knowledge archive from a built v2/_site.
# Usage: bash v2/tools/package-release.sh [version]
# Version defaults from v2/package.json (prefixed with v when missing).
set -euo pipefail

SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
V2_DIR=$(cd "$SCRIPT_DIR/.." && pwd)
REPO_ROOT=$(cd "$V2_DIR/.." && pwd)
SITE_DIR="$V2_DIR/_site"
DIST_DIR="$REPO_ROOT/dist"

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

ensure_writable_tmpdir

version_from_package() {
  python3 - "$V2_DIR/package.json" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as fh:
    version = str(json.load(fh).get("version") or "").strip()
if not version:
    raise SystemExit("v2/package.json has no version")
print(version)
PY
}

VERSION="${1:-}"
if [[ -z "$VERSION" ]]; then
  VERSION=$(version_from_package)
fi
if [[ "$VERSION" != v* ]]; then
  VERSION="v$VERSION"
fi
if [[ ! "$VERSION" =~ ^v[A-Za-z0-9._-]+$ ]]; then
  echo "package-release: invalid version: $VERSION" >&2
  exit 1
fi

if [[ ! -d "$SITE_DIR" ]]; then
  echo "package-release: $SITE_DIR is missing. From the repository root: cd v2 && npm install && npm run build" >&2
  exit 1
fi
if [[ ! -f "$SITE_DIR/index.html" ]]; then
  echo "package-release: $SITE_DIR/index.html is missing. Rebuild the site." >&2
  exit 1
fi
if [[ ! -f "$REPO_ROOT/LICENSE" || ! -f "$REPO_ROOT/CREDITS.md" || ! -f "$V2_DIR/serve.py" ]]; then
  echo "package-release: LICENSE, CREDITS.md, or v2/serve.py is missing." >&2
  exit 1
fi

STAGE_NAME="galion-knowledge-$VERSION"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
STAGE="$WORK/$STAGE_NAME"
mkdir -p "$STAGE" "$DIST_DIR"

cp -a "$SITE_DIR" "$STAGE/_site"
cp "$V2_DIR/serve.py" "$STAGE/serve.py"
cp "$REPO_ROOT/LICENSE" "$STAGE/LICENSE"
cp "$REPO_ROOT/CREDITS.md" "$STAGE/CREDITS.md"

python3 - "$STAGE/start-windows.bat" <<'PY'
from pathlib import Path
import sys

Path(sys.argv[1]).write_bytes(
    b"@echo off\r\n"
    b"setlocal\r\n"
    b'cd /d "%~dp0"\r\n'
    b'start "" "http://127.0.0.1:3015"\r\n'
    b"where py >nul 2>&1\r\n"
    b"if %ERRORLEVEL%==0 (\r\n"
    b"  py -3 serve.py\r\n"
    b"  goto :eof\r\n"
    b")\r\n"
    b"python serve.py\r\n"
)
PY

cat > "$STAGE/QUICKSTART.txt" <<EOF
Galion Knowledge $VERSION

1. Verify the archive against SHA256SUMS from the same GitHub Release:
     sha256sum -c SHA256SUMS
2. Unpack this folder if you have not already.
3. Start the local server:
     Linux / macOS / WSL:  python3 serve.py
     Windows:              start-windows.bat
                           (or: py -3 serve.py)
4. Open http://127.0.0.1:3015
5. Open a card. Check the source, the date, and the speaker.
   A missing card returns 404. Unknown stays unknown.

serve.py uses the Python standard library only. It binds 127.0.0.1 only.
Stop it with Ctrl+C.

Optional: python3 serve.py --port 3015 --dir _site
EOF

TAR_PATH="$DIST_DIR/${STAGE_NAME}.tar.gz"
ZIP_PATH="$DIST_DIR/${STAGE_NAME}.zip"
SUMS_PATH="$DIST_DIR/SHA256SUMS"

rm -f "$TAR_PATH" "$ZIP_PATH"
tar -C "$WORK" -czf "$TAR_PATH" "$STAGE_NAME"

if command -v zip >/dev/null 2>&1; then
  (cd "$WORK" && zip -qr "$ZIP_PATH" "$STAGE_NAME")
else
  python3 - "$WORK" "$STAGE_NAME" "$ZIP_PATH" <<'PY'
import os
import sys
import zipfile

work, stage_name, zip_path = sys.argv[1:4]
stage = os.path.join(work, stage_name)
with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
    for dirpath, dirnames, filenames in os.walk(stage):
        dirnames.sort()
        for name in sorted(filenames):
            full = os.path.join(dirpath, name)
            arcname = os.path.relpath(full, work)
            zf.write(full, arcname=arcname)
PY
fi

if [[ ! -f "$ZIP_PATH" ]]; then
  echo "package-release: failed to write $ZIP_PATH" >&2
  exit 1
fi

(
  cd "$DIST_DIR"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$(basename "$TAR_PATH")" "$(basename "$ZIP_PATH")" > SHA256SUMS
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$(basename "$TAR_PATH")" "$(basename "$ZIP_PATH")" > SHA256SUMS
  else
    echo "package-release: neither sha256sum nor shasum is available" >&2
    exit 1
  fi
)

echo "package-release: wrote"
echo "  $TAR_PATH"
echo "  $ZIP_PATH"
echo "  $SUMS_PATH"
