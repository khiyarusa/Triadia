#!/usr/bin/env bash
# Pinned Godot 4.8-stable fetcher. Never fetches "latest".
# Verifies SHA-256 before unpacking; resumable; disk-space precheck for templates.
set -euo pipefail

GODOT_VERSION="4.8-stable"
GODOT_ZIP_URL="https://github.com/godotengine/godot/releases/download/${GODOT_VERSION}/Godot_v${GODOT_VERSION}_linux.x86_64.zip"
GODOT_ZIP_SHA256="df6cc1aa1dab73ae61bfe9607a4cbcd8e9d8312f1c2792bc7234c2c3bb3b8893"
TEMPLATES_URL="https://github.com/godotengine/godot/releases/download/${GODOT_VERSION}/Godot_v${GODOT_VERSION}_export_templates.tpz"
TEMPLATES_SHA256="b8469c093e25fab3b78c8e3e12474cd962550116ba363eac7bb83adc9c730c78"
TEMPLATES_BYTES=1351038273

CACHE_DIR="${TRIADIA_TOOL_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/triadia/tools}/godot-${GODOT_VERSION}"
WITH_TEMPLATES=1
FORCE_VERIFY_ONLY=0
TEMPLATE_DEST="${XDG_DATA_HOME:-$HOME/.local/share}/godot/export_templates/4.8.stable"

while [ $# -gt 0 ]; do
  case "$1" in
    --binary-only) WITH_TEMPLATES=0 ;;
    --templates) WITH_TEMPLATES=1 ;;
    --verify-only) FORCE_VERIFY_ONLY=1 ;;
    --cache) CACHE_DIR="$2"; shift ;;
    --template-dest) TEMPLATE_DEST="$2"; shift ;;
    -h|--help)
      cat <<'USAGE'
Usage: scripts/fetch-godot.sh [--binary-only] [--verify-only] [--cache DIR] [--template-dest DIR]
Downloads and verifies the pinned Godot 4.8-stable binary and matching export
templates. Refuses to unpack on any SHA-256 mismatch.
USAGE
      exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | awk '{print $1}';
  else shasum -a 256 "$1" | awk '{print $1}'; fi
}

verify_or_die() {
  local file="$1" expected="$2"
  [ -f "$file" ] || { echo "missing file: $file" >&2; exit 1; }
  local actual
  actual="$(sha256_of "$file")"
  if [ "$actual" != "$expected" ]; then
    echo "SHA-256 mismatch for $file" >&2
    echo "  expected: $expected" >&2
    echo "  actual:   $actual" >&2
    rm -f "$file"
    exit 1
  fi
  echo "verified sha256 $actual  $file"
}

download_resumable() {
  local url="$1" dest="$2"
  if [ -f "$dest" ] && verify_or_die "$dest" "$3" 2>/dev/null; then
    return 0
  fi
  mkdir -p "$(dirname "$dest")"
  echo "downloading $url"
  curl -fL --retry 3 --retry-delay 2 -C - -o "$dest" "$url"
  verify_or_die "$dest" "$3"
}

free_kb() {
  df -Pk "$(dirname "$1")" 2>/dev/null | awk 'NR==2 {print $4}'
}

mkdir -p "$CACHE_DIR"
GODOT_ZIP="$CACHE_DIR/godot-${GODOT_VERSION}_linux.x86_64.zip"
GODOT_BIN="$CACHE_DIR/Godot_v${GODOT_VERSION}_linux.x86_64"
TEMPLATES_TPZ="$CACHE_DIR/Godot_v${GODOT_VERSION}_export_templates.tpz"

if [ "$FORCE_VERIFY_ONLY" = 1 ]; then
  verify_or_die "$GODOT_ZIP" "$GODOT_ZIP_SHA256"
  if [ "$WITH_TEMPLATES" = 1 ] && [ -f "$TEMPLATES_TPZ" ]; then
    verify_or_die "$TEMPLATES_TPZ" "$TEMPLATES_SHA256"
  fi
  echo "pinned cache verified: $CACHE_DIR"
  exit 0
fi

download_resumable "$GODOT_ZIP_URL" "$GODOT_ZIP" "$GODOT_ZIP_SHA256"
if [ ! -x "$GODOT_BIN" ] || [ "$GODOT_ZIP" -nt "$GODOT_BIN" ]; then
  unzip -q -o "$GODOT_ZIP" -d "$CACHE_DIR"
  chmod +x "$GODOT_BIN"
fi
"$GODOT_BIN" --version

if [ "$WITH_TEMPLATES" = 1 ]; then
  # Need the compressed download plus room to unpack ~1.3 GB of templates.
  avail="$(free_kb "$CACHE_DIR")"
  need_kb=$(( (TEMPLATES_BYTES / 1024) * 3 / 2 + 524288 ))
  if [ "${avail:-0}" -lt "$need_kb" ]; then
    echo "Not enough disk space for export templates: need about $((need_kb/1024)) MB free, have $((avail/1024)) MB." >&2
    exit 1
  fi
  download_resumable "$TEMPLATES_URL" "$TEMPLATES_TPZ" "$TEMPLATES_SHA256"
  mkdir -p "$TEMPLATE_DEST"
  if [ ! -f "$TEMPLATE_DEST/linux_release.x86_64" ] && [ ! -f "$TEMPLATE_DEST/windows_release_x86_64.exe" ]; then
    unzip -q -o "$TEMPLATES_TPZ" -d "$CACHE_DIR/templates-unpacked"
    cp -R "$CACHE_DIR/templates-unpacked/templates/." "$TEMPLATE_DEST/"
    rm -rf "$CACHE_DIR/templates-unpacked"
  fi
  echo "export templates ready: $TEMPLATE_DEST"
fi

echo "godot binary: $GODOT_BIN"
