=== VietIME cho Linux (3 phiên bản phủ kín mọi Distro & Môi trường) ===

1. Bản IBus (`dist/linux-ibus/`) — Khuyên dùng cho Ubuntu, Fedora, Debian, Linux Mint, GNOME, Cinnamon, XFCE (X11 & Wayland):
   cd dist/linux-ibus && chmod +x install.sh vietime-linux-ibus && ./install.sh
   (Sau đó thêm "Vietnamese - VietIME" trong Settings -> Keyboard -> Input Sources)

2. Bản Universal evdev (`dist/linux-evdev/`) — Chạy mọi nơi không cần IBus/Fcitx5 (Hyprland, Sway, i3, AwesomeWM, BSPWM, X11, Wayland):
   cd dist/linux-evdev && chmod +x install.sh vietime-linux-evdev && ./install.sh

3. Bản Fcitx5 Addon (`dist/linux-fcitx5/`) — Dành cho KDE Plasma, Arch Linux, Manjaro, CachyOS, openSUSE:
   Cài gói phát triển fcitx5 (vd: `sudo pacman -S fcitx5 cmake` hoặc `sudo apt install libfcitx5core-dev cmake g++`), sau đó:
   cd dist/linux-fcitx5 && chmod +x install.sh && ./install.sh

Cấu hình chung cho Linux lưu tại: ~/.config/vietime/config.json
(Có thể chỉnh bằng CLI: `vietime-linux-ibus --set-method vni` hoặc `--set-hold-key CapsLock`)
