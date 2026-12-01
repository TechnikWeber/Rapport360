#!/usr/bin/env bash
# README images: the front end with the mock backend in headless Chromium, German UI.
# Usage: pnpm screenshots   (starts `vite` on port 5174 if needed)
set -euo pipefail
cd "$(dirname "$0")/.."
out=../docs/images
mkdir -p "$out"

browser=""
for b in /usr/lib64/chromium-browser/headless_shell chromium chromium-browser google-chrome google-chrome-stable; do
  if command -v "$b" >/dev/null 2>&1 || [ -x "$b" ]; then browser=$b; break; fi
done
if [ -z "$browser" ]; then echo "no Chromium found (Fedora: dnf install chromium-headless)"; exit 1; fi

port=5174
pnpm exec vite --port "$port" --strictPort >/dev/null 2>&1 &
vite=$!
trap 'kill $vite 2>/dev/null' EXIT
for _ in $(seq 1 40); do curl -fs "http://127.0.0.1:$port/" >/dev/null && break; sleep 0.5; done

shot() { # name width height query
  "$browser" --headless --no-sandbox --hide-scrollbars --virtual-time-budget=5000 \
    --window-size="$2,$3" --screenshot="$out/$1.png" "http://127.0.0.1:$port/$4" >/dev/null 2>&1
  echo "$out/$1.png"
}

shot log 1280 900 "?call=DL1ABC&lang=de#log"
shot suggestions 1280 640 "?suggest=DL1AB&lang=de#log"
shot setup 1280 820 "?setup&lang=de"
shot uploads 1280 1140 "?section=uploads-section&lang=de#settings"
shot edit 1280 800 "?edit&lang=de#book"
shot map 1280 900 "?lang=de#map"
shot phone 400 860 "?call=DL1ABC&lang=de#log"
shot dark 1280 900 "?call=DL1ABC&lang=de&theme=dark#log"
