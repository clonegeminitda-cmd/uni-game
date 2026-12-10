#!/usr/bin/env bash
set -euo pipefail
sudo rm -f /usr/local/bin/vietime-linux-ibus /usr/share/ibus/component/vietime.xml
ibus restart || true
echo "Uninstalled VietIME IBus engine."
