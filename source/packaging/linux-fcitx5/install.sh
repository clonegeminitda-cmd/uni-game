#!/usr/bin/env bash
set -euo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
cmake -S "$DIR" -B "$DIR/build" -DCMAKE_BUILD_TYPE=Release
cmake --build "$DIR/build"
sudo cmake --install "$DIR/build"
echo "Installed VietIME Fcitx5 addon. Restart fcitx5 (fcitx5 -r) and add VietIME in Fcitx5 Configuration."
