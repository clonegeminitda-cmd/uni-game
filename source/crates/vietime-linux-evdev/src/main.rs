mod evdev_processor;
mod keymap_linux;

#[cfg(target_os = "linux")]
mod linux_io {
    use crate::evdev_processor::{EvdevOp, EvdevProcessor};
    use crate::keymap_linux::{
        hex_digit_to_evdev, KEY_BACKSPACE, KEY_ENTER, KEY_LEFTCTRL, KEY_LEFTSHIFT, KEY_U,
    };
    use std::ffi::CString;
    use std::fs;
    use std::os::raw::{c_char, c_int, c_ulong, c_void};
    use std::time::{Duration, Instant};
    use vietime_core::Config;

    const EV_SYN: u16 = 0x00;
    const EV_KEY: u16 = 0x01;
    const SYN_REPORT: u16 = 0x00;
    const O_RDONLY: c_int = 0;
    const O_WRONLY: c_int = 1;
    const O_NONBLOCK: c_int = 0x800;

    // ioctl request numbers for x86_64 Linux
    const EVIOCGRAB: c_ulong = 0x4004_4590;
    const UI_SET_EVBIT: c_ulong = 0x4004_5564;
    const UI_SET_KEYBIT: c_ulong = 0x4004_5565;
    const UI_DEV_CREATE: c_ulong = 0x5501;
    const UI_DEV_DESTROY: c_ulong = 0x5502;
    const UI_DEV_SETUP: c_ulong = 0x405c_5503;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct InputEvent {
        tv_sec: isize,
        tv_usec: isize,
        ev_type: u16,
        code: u16,
        value: i32,
    }

    #[repr(C)]
    struct InputId {
        bustype: u16,
        vendor: u16,
        product: u16,
        version: u16,
    }

    #[repr(C)]
    struct UinputSetup {
        id: InputId,
        name: [u8; 80],
        ff_effects_max: u32,
    }

    extern "C" {
        fn open(path: *const c_char, flags: c_int) -> c_int;
        fn close(fd: c_int) -> c_int;
        fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
        fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
        fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    }

    fn emit_event(uinput_fd: c_int, ev_type: u16, code: u16, value: i32) {
        let ev = InputEvent {
            tv_sec: 0,
            tv_usec: 0,
            ev_type,
            code,
            value,
        };
        unsafe {
            write(
                uinput_fd,
                &ev as *const InputEvent as *const c_void,
                std::mem::size_of::<InputEvent>(),
            );
        }
    }

    fn emit_key_sync(uinput_fd: c_int, code: u16, value: i32) {
        emit_event(uinput_fd, EV_KEY, code, value);
        emit_event(uinput_fd, EV_SYN, SYN_REPORT, 0);
    }

    fn emit_tap(uinput_fd: c_int, code: u16) {
        emit_key_sync(uinput_fd, code, 1);
        emit_key_sync(uinput_fd, code, 0);
    }

    fn emit_unicode_replace(uinput_fd: c_int, backspaces: usize, text: &str) {
        for _ in 0..backspaces {
            emit_tap(uinput_fd, KEY_BACKSPACE);
        }
        // Emit Unicode characters via standard Linux Ctrl+Shift+U <hex> Enter (GTK/Qt/Wayland/X11)
        for ch in text.chars() {
            let codepoint = ch as u32;
            emit_key_sync(uinput_fd, KEY_LEFTCTRL, 1);
            emit_key_sync(uinput_fd, KEY_LEFTSHIFT, 1);
            emit_tap(uinput_fd, KEY_U);
            emit_key_sync(uinput_fd, KEY_LEFTSHIFT, 0);
            emit_key_sync(uinput_fd, KEY_LEFTCTRL, 0);

            let hex = format!("{:x}", codepoint);
            for h in hex.chars() {
                if let Some(kc) = hex_digit_to_evdev(h) {
                    emit_tap(uinput_fd, kc);
                }
            }
            emit_tap(uinput_fd, KEY_ENTER);
        }
    }

    fn create_virtual_keyboard() -> Result<c_int, String> {
        let path = CString::new("/dev/uinput").unwrap();
        let fd = unsafe { open(path.as_ptr(), O_WRONLY | O_NONBLOCK) };
        if fd < 0 {
            return Err("Failed to open /dev/uinput (check udev permissions or root)".into());
        }
        unsafe {
            ioctl(fd, UI_SET_EVBIT, EV_KEY as c_int);
            ioctl(fd, UI_SET_EVBIT, EV_SYN as c_int);
            for key in 1..249 {
                ioctl(fd, UI_SET_KEYBIT, key as c_int);
            }
            let mut setup = UinputSetup {
                id: InputId {
                    bustype: 0x03, // BUS_USB
                    vendor: 0x1209,
                    product: 0x5649,
                    version: 1,
                },
                name: [0u8; 80],
                ff_effects_max: 0,
            };
            let label = b"VietIME Virtual Keyboard";
            setup.name[..label.len()].copy_from_slice(label);
            if ioctl(fd, UI_DEV_SETUP, &setup as *const UinputSetup) < 0 {
                close(fd);
                return Err("UI_DEV_SETUP failed".into());
            }
            if ioctl(fd, UI_DEV_CREATE) < 0 {
                close(fd);
                return Err("UI_DEV_CREATE failed".into());
            }
        }
        Ok(fd)
    }

    fn detect_keyboard_device() -> Option<String> {
        let raw = fs::read_to_string("/proc/bus/input/devices").ok()?;
        let mut current_name = String::new();
        let mut current_handlers = String::new();
        let mut is_kbd = false;

        for line in raw.lines() {
            if line.is_empty() {
                if is_kbd && !current_name.contains("VietIME") {
                    for tok in current_handlers.split_whitespace() {
                        if tok.starts_with("event") {
                            return Some(format!("/dev/input/{}", tok));
                        }
                    }
                }
                current_name.clear();
                current_handlers.clear();
                is_kbd = false;
            } else if let Some(n) = line.strip_prefix("N: Name=") {
                current_name = n.to_string();
            } else if let Some(h) = line.strip_prefix("H: Handlers=") {
                current_handlers = h.to_string();
                if h.contains("kbd") {
                    is_kbd = true;
                }
            }
        }
        None
    }

    pub fn run_evdev_daemon(device_override: Option<String>, cfg: Config) -> Result<(), String> {
        let dev_path = device_override
            .or_else(detect_keyboard_device)
            .ok_or_else(|| "No keyboard /dev/input/event* found. Pass --device /dev/input/eventX".to_string())?;

        let uinput_fd = create_virtual_keyboard()?;
        // Small settle delay so udev/compositor registers virtual keyboard
        std::thread::sleep(Duration::from_millis(200));

        let c_dev = CString::new(dev_path.as_str()).map_err(|e| e.to_string())?;
        let in_fd = unsafe { open(c_dev.as_ptr(), O_RDONLY | O_NONBLOCK) };
        if in_fd < 0 {
            unsafe {
                ioctl(uinput_fd, UI_DEV_DESTROY);
                close(uinput_fd);
            }
            return Err(format!("Failed to open {} (add user to 'input' group)", dev_path));
        }

        unsafe {
            ioctl(in_fd, EVIOCGRAB, 1 as c_int);
        }

        eprintln!("VietIME evdev active on {} (hold {} {}ms to toggle VI/EN)",
            dev_path, cfg.toggle_hold_key.display_name(), cfg.toggle_hold_ms);

        let mut proc = EvdevProcessor::new(cfg);
        let start = Instant::now();
        let mut ev = InputEvent::default();

        loop {
            let now_ms = start.elapsed().as_millis() as u64;
            if let Some(st) = proc.on_timer_tick(now_ms) {
                eprintln!("[VietIME] Status -> {:?}", st);
            }

            let n = unsafe {
                read(
                    in_fd,
                    &mut ev as *mut InputEvent as *mut c_void,
                    std::mem::size_of::<InputEvent>(),
                )
            };
            if n == std::mem::size_of::<InputEvent>() as isize {
                if ev.ev_type == EV_KEY {
                    let ops = proc.process_ev_key(ev.code, ev.value, now_ms);
                    for op in ops {
                        match op {
                            EvdevOp::ForwardRaw { code, value } => emit_key_sync(uinput_fd, code, value),
                            EvdevOp::ReplayTap { code } => emit_tap(uinput_fd, code),
                            EvdevOp::ReplaceUnicode { backspaces, text } => {
                                emit_unicode_replace(uinput_fd, backspaces, &text);
                            }
                            EvdevOp::StatusChanged(st) => {
                                eprintln!("[VietIME] Status -> {:?}", st);
                            }
                        }
                    }
                } else if ev.ev_type != EV_SYN {
                    emit_event(uinput_fd, ev.ev_type, ev.code, ev.value);
                }
            } else {
                std::thread::sleep(Duration::from_millis(8));
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let device = args
        .iter()
        .position(|a| a == "--device")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let cfg_path = std::env::var("HOME")
        .map(|h| std::path::PathBuf::from(h).join(".config/vietime/config.json"))
        .unwrap_or_else(|_| std::path::PathBuf::from("vietime_config.json"));
    let cfg = vietime_core::Config::load_or_default(&cfg_path);

    #[cfg(target_os = "linux")]
    {
        if let Err(e) = linux_io::run_evdev_daemon(device, cfg) {
            eprintln!("VietIME evdev error: {}", e);
            std::process::exit(1);
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = (device, cfg);
        println!("vietime-linux-evdev built cleanly. Run on Linux with --device /dev/input/eventX.");
    }
}

#[cfg(test)]
mod tests {
    use super::evdev_processor::{EvdevOp, EvdevProcessor};
    use super::keymap_linux::*;
    use vietime_core::{Config, ImeStatus};

    #[test]
    fn evdev_telex_and_hold_numlock_toggle() {
        let mut p = EvdevProcessor::new(Config::default());
        // Type "dduowcj" -> "được"
        let mut replace_seen = false;
        let seq = [KEY_D, KEY_D, KEY_U, KEY_O, KEY_W, KEY_C, KEY_J];
        for (i, &k) in seq.iter().enumerate() {
            let ts = 100 + (i as u64) * 70;
            let ops = p.process_ev_key(k, 1, ts);
            if ops.iter().any(|o| matches!(o, EvdevOp::ReplaceUnicode { .. })) {
                replace_seen = true;
            }
            p.process_ev_key(k, 0, ts + 40);
        }
        assert!(replace_seen);

        // Hold W for 350ms -> does NOT false-trigger Game Mode anymore
        p.process_ev_key(KEY_SPACE, 1, 800);
        p.process_ev_key(KEY_SPACE, 0, 840);
        p.process_ev_key(KEY_W, 1, 1000);
        let ops = p.process_ev_key(KEY_W, 0, 1360);
        assert!(!ops.contains(&EvdevOp::StatusChanged(ImeStatus::GamePaused)));

        // Hold NumLock 450ms -> switches to English
        let ops_dn = p.process_ev_key(KEY_NUMLOCK, 1, 6000);
        assert!(ops_dn.is_empty()); // swallowed
        assert_eq!(p.on_timer_tick(6450), Some(ImeStatus::English));
    }
}
