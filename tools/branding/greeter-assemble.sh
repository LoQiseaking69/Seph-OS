#!/usr/bin/env bash
# Assemble the SephOS web-greeter themes into DEST (default: build/greeter-themes).
# Usage: greeter-assemble.sh [DEST] [--mock]   (--mock adds a fake lightdm for browser previews)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DEST="${1:-$ROOT/build/greeter-themes}"; MOCK="${2:-}"
BR="$ROOT/os/branding"
declare -A BG=([sephos]=loginB.jpg [sephos-orbit]=loginA.jpg)
for t in sephos sephos-orbit; do
  d="$DEST/$t"; rm -rf "$d"; mkdir -p "$d/fonts"
  cp "$BR/greeter/common/"{index.html,greeter.css,greeter.js} "$BR/greeter/$t/layout.css" "$d/"
  cp "$BR/generated/greeter/${BG[$t]}" "$d/bg.jpg"
  cp "$BR/fonts/"*.ttf "$BR/fonts/"OFL-*.txt "$d/fonts/"
  printf 'window.SEPHOS_GREETER = { defaultUser: "%s" };\n' "${SEPHOS_GREETER_USER:-}" > "$d/config.js"
  printf 'primary_html: "index.html"\nsecondary_html: "index.html"\n' > "$d/index.yml"
  if [ "$MOCK" = "--mock" ]; then
    cp "$ROOT/tools/branding/greeter-mock.js" "$d/"
    sed -i 's#<script src="config.js">#<script src="greeter-mock.js"></script><script src="config.js">#' "$d/index.html"
  fi
done
echo "themes in $DEST"
