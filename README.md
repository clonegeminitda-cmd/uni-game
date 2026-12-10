# VietIME — Bộ gõ Tiếng Việt Game-Safe (Rust, Windows 7+ & Linux)

Bộ gõ tiếng Việt mã nguồn mở viết thuần bằng **Rust** (nhẹ, không phụ thuộc runtime ngoài), tối ưu cho người chơi game và lập trình viên. Hỗ trợ **Windows 7 SP1–11 (x64)** và **đa môi trường Linux** (`IBus`, `evdev/uinput`, `Fcitx5`).

---

## Tải bản cài sẵn (Releases)

Tải trực tiếp các bản dựng sẵn tại mục **[Releases](https://github.com/clonegeminitda-cmd/uni-game/releases/latest)**:

| Nền tảng | Tệp tải về | Ghi chú |
| --- | --- | --- |
| **Windows 7 SP1–11 (x64)** | `vietime-windows.exe` hoặc `vietime-windows-x64.zip` | Chạy trực tiếp (portable), có kèm `install_admin_autostart.ps1` để chạy quyền Admin không hiện UAC (vượt UIPI khi gõ trong game). |
| **Linux — IBus** | `vietime-linux-ibus-x64.zip` | Khuyên dùng cho Ubuntu, Fedora, Debian, Linux Mint, GNOME, Cinnamon, XFCE (X11 & Wayland). |
| **Linux — Universal evdev** | `vietime-linux-evdev-x64.zip` | Chạy mọi nơi không cần IBus/Fcitx5 (Hyprland, Sway, i3, AwesomeWM, BSPWM, X11, Wayland, TTY). |
| **Linux — Fcitx5 Addon** | `vietime-linux-fcitx5-x64.zip` | Dành cho KDE Plasma, Arch Linux, Manjaro, CachyOS, openSUSE (`libvietime_ffi.a` + cầu nối C++). |

### Hướng dẫn chạy nhanh

- **Windows**:
  1. Tải `vietime-windows.exe` (hoặc giải nén `vietime-windows-x64.zip`) rồi nhấn đúp để mở bảng điều khiển.
  2. Biểu tượng khay hệ thống: **V (đỏ)** = Tiếng Việt, **E (xanh)** = Tiếng Anh, **G (cam)** = Game Mode.
  3. Nhấn nhanh `NumLock` để bật/tắt đèn NumPad bình thường; **nhấn giữ `NumLock` (`>= 400ms`)** để chuyển `VI ↔ EN` mà không đảo đèn.
  4. Để gõ được cả trong game/ứng dụng chạy quyền Administrator, mở PowerShell (Run as Administrator) và chạy `.\install_admin_autostart.ps1`.
- **Linux**: giải nén gói tương ứng rồi chạy `./install.sh` (xem chi tiết trong `README_LINUX.txt` đi kèm gói). Cấu hình lưu tại `~/.config/vietime/config.json`.

---

## Tính năng nổi bật

1. **Telex & VNI chuẩn xác**:
   - Hỗ trợ đặt dấu kiểu mới (`hòa, thủy`) & kiểu cũ (`hoà, thuỷ`), quy tắc `ươ` (`thuongw`/`thuowng`/`duoc7`), hoàn tác khi gõ lặp (`ass -> as`, `ddd -> dd`, `a66 -> a6`).
   - **Bộ lọc chính tả âm tiết**: tự trả nguyên bản khi gõ từ tiếng Anh hoặc tổ hợp phím game (`wasd`, `window`, `struct`, `ctrl`).
   - Tự phục hồi trạng thái gõ dấu ngay khi bấm `Backspace` sửa lỗi chính tả giữa từ; giữ phím modifier (`Shift`/`Ctrl`/`Alt`/`CapsLock`) không làm đứt bộ đệm từ đang gõ.
2. **Tự động bảo vệ khi chơi Game (quy tắc 2/3 dấu hiệu — không dựa vào WASD để tránh nhảy mode nhầm)**:
   - Chỉ chuyển giữa **Mode bình thường ↔ Game Mode** khi đạt **ít nhất 2/3 dấu hiệu**:
     1. **Trỏ chuột**: bị khóa (`GetClipCursor`), chạy D3D Exclusive Fullscreen, hoặc bị ẩn kiểu game (`GetCursorInfo` đã lọc triệt để chế độ Windows tự ẩn con trỏ khi đang gõ văn bản).
     2. **Dấu nháy tài liệu (`|` / `_`)**: trạng thái caret nhập liệu (`GetGUIThreadInfo` `GUI_CARETBLINKING` + `ImmGetDefaultIMEWnd` + con trỏ `IDC_IBEAM`).
     3. **Phím `Enter`**: mở khung chat trong game và nhấn `Enter`/`Esc` để quay lại Game Mode.
3. **Chuyển nhanh Anh ↔ Việt bằng GIỮ phím (mặc định `NumLock`)**:
   - Tuỳ chỉnh phím giữ (`NumLock`, `CapsLock`, `ScrollLock`, `Right Ctrl`, `Right Alt`, `F8..F12`) và thời gian giữ ngay trên giao diện.
4. **Ổn định hook dài lâu trên Windows**:
   - Keyboard hook lock-free `< 0.2ms` (giám sát ngữ cảnh chạy ở thread nền).
   - **Watchdog tự hồi phục hook** qua `GetLastInputInfo()`, tự tái cài đặt hook sau Sleep/Hibernate (`WM_POWERBROADCAST`) hoặc khóa màn hình / UAC (`WM_WTSSESSION_CHANGE`).
   - Bơm phím nguyên tử bằng `SendInput` + tuỳ chọn fix thanh địa chỉ Chromium/Edge (`chromium_omnibox_fix`).

---

## Chỉnh sửa & Build từ mã nguồn

Dự án sử dụng **Cargo Workspace** tại thư mục `source/` nên mọi người có thể clone, sửa mã nguồn, chạy test và tự build lại dễ dàng.

### Yêu cầu
- **Rust toolchain** (edition 2021, khuyến nghị Rust 1.75+ nếu cần tương thích Windows 7 SP1; Rust mới hơn cho Windows 10/11 & Linux).
- **Python 3** (tùy chọn — chỉ cần khi chạy script đóng gói đầy đủ `build_all.ps1` để nhúng manifest và kiểm tra PE/ELF).
- Cross-compile Linux trên Windows (tùy chọn): target `x86_64-unknown-linux-musl` + linker tương ứng (xem `source/.cargo/config.toml`).

### Lệnh test & build nhanh

```bash
# 1. Clone mã nguồn
git clone https://github.com/clonegeminitda-cmd/uni-game.git
cd uni-game/source

# 2. Chạy toàn bộ unit test & integration test (5 crates)
cargo test --workspace

# 3. Build bản Windows release
cargo build -p vietime-windows --release
# File đầu ra: source/target/release/vietime-windows.exe

# 4. Build bản Linux (chạy trực tiếp trên máy Linux)
cargo build --release -p vietime-linux-ibus -p vietime-linux-evdev -p vietime-ffi
```

### Build & kiểm thử toàn bộ Windows + Linux trên Windows (PowerShell)

```powershell
cd source
.\scripts\build_all.ps1
```

Script sẽ tự động chạy `cargo test --workspace`, build `vietime-windows.exe`, nhúng manifest Windows 7+, chạy `--self-test`, cross-compile 3 bản Linux tĩnh (`x86_64-unknown-linux-musl`) và đóng gói vào `source/dist/`.

---

## Cấu trúc mã nguồn

```text
uni-game/
├── README.md
├── LICENSE
├── .gitignore
└── source/
    ├── Cargo.toml                         # Cargo workspace (5 crates)
    ├── crates/
    │   ├── vietime-core/                  # Lõi Telex/VNI, bộ lọc âm tiết, Game Mode 2/3, hold-toggle, tests
    │   ├── vietime-windows/               # Win32 WH_KEYBOARD_LL hook, context monitor, tray & settings UI
    │   ├── vietime-linux-ibus/            # Engine IBus thuần Rust D-Bus
    │   ├── vietime-linux-evdev/           # Daemon evdev/uinput phổ quát cho X11/Wayland/TTY
    │   └── vietime-ffi/                   # Thư viện C-ABI (libvietime_ffi.a + vietime_ffi.h) cho Fcitx5
    ├── packaging/                         # Script cài đặt & file cấu hình đóng gói (Windows, IBus, evdev, Fcitx5)
    └── scripts/                           # build_all.ps1, embed_manifest.py, verify_win7_pe.py, verify_linux_elf.py
```

---

## Đóng góp (Contributing)

Hoan nghênh mọi đóng góp, sửa lỗi hoặc mở rộng tính năng:
1. **Fork** repository này và tạo nhánh mới (`git checkout -b feat/ten-tinh-nang`).
2. Chỉnh sửa mã nguồn trong `source/crates/` và bổ sung test trong `source/crates/vietime-core/tests/`.
3. Đảm bảo `cargo test --workspace` pass 100% trước khi mở **Pull Request**.

## License

Phát hành theo giấy phép **MIT** — xem chi tiết tại [LICENSE](LICENSE).
