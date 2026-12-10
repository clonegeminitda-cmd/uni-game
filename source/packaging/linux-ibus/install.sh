#!/usr/bin/env bash
set -euo pipefail

BIN_SRC="$(dirname "$0")/vietime-linux-ibus"
BIN_DST="/usr/local/bin/vietime-linux-ibus"
XML_DST="/usr/share/ibus/component/vietime.xml"

if [[ ! -f "$BIN_SRC" ]]; then
  echo "Binary $BIN_SRC not found. Build with: cargo build --release -p vietime-linux-ibus"
  exit 1
fi

sudo install -m 755 "$BIN_SRC" "$BIN_DST"
sudo mkdir -p "$(dirname "$XML_DST")"
"$BIN_DST" --xml | sudo tee "$XML_DST" > /dev/null

echo "Installed VietIME IBus engine to $BIN_DST and $XML_DST."
echo "Restarting IBus..."
ibus restart || true
echo "Now add 'Vietnamese - VietIME (Telex / VNI Game-Safe)' in System Settings -> Keyboard -> Input Sources."
