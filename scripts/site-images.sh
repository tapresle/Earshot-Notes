#!/bin/bash
set -euo pipefail

cd "$(dirname "$0")/.."
icon=src-tauri/icons/source/icon.png
out=site/images
mkdir -p "$out"

sips -z 256 256 "$icon" --out "$out/icon-256.png" >/dev/null
sips -z 32 32 "$icon" --out "$out/favicon-32.png" >/dev/null
sips -z 180 180 "$icon" --out "$out/apple-touch-icon.png" >/dev/null

sips -z 440 440 "$icon" --out "$out/og.png" >/dev/null
sips -p 630 1200 --padColor 6F00FF "$out/og.png" --out "$out/og.png" >/dev/null 2>&1

for name in meeting summary; do
  for mode in light dark; do
    cp "docs/screenshots/$name-$mode.png" "$out/$name-$mode.png"
  done
done

echo "Wrote $out"
