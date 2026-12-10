#!/usr/bin/env bash
set -euo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
sudo install -m 755 "$DIR/vietime-linux-evdev" /usr/local/bin/vietime-linux-evdev
sudo install -m 644 "$DIR/99-vietime.rules" /etc/udev/rules.d/99-vietime.rules
sudo usermod -aG input "$USER"
sudo udevadm control --reload-rules && sudo udevadm trigger

mkdir -p "$HOME/.config/systemd/user"
install -m 644 "$DIR/vietime-evdev.service" "$HOME/.config/systemd/user/vietime-evdev.service"
systemctl --user daemon-reload
systemctl --user enable --now vietime-evdev.service || true

echo "Installed VietIME Universal evdev daemon. Log out and back in once if 'input' group was just added."
