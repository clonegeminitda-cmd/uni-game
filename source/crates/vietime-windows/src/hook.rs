//! Lock-free Low-Level Keyboard & Mouse Hooks + Atomic SendInput Injector + Watchdog Recovery.

#[cfg(target_os = "windows")]
pub mod imp {
    use crate::context;
    use crate::keymap::{
        keycode_to_vk, vk_to_keycode, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_LCONTROL, VK_LMENU,
        VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
    };
    use crate::tray;
    use crate::win32_ffi::*;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
    use vietime_core::{Config, ImeController, ImeStatus, KeyAction, KeyCode, KeyEvent, Modifiers};

    /// Unique magic stamp on every synthetic SendInput event so our hook NEVER recurses on itself.
    const VIETIME_EXTRA_INFO: ULONG_PTR = 0x5649_4554_494D_4501usize;

    static KBD_HOOK: AtomicUsize = AtomicUsize::new(0);
    static MOUSE_HOOK: AtomicUsize = AtomicUsize::new(0);
    static LAST_HOOK_TICK: AtomicU32 = AtomicU32::new(0);
    static LAST_USER_KEY_TICK: AtomicU32 = AtomicU32::new(0);
    static MAIN_HWND: AtomicUsize = AtomicUsize::new(0);
    static REHOOK_COUNT: AtomicU32 = AtomicU32::new(0);

    pub fn last_user_key_tick() -> u32 {
        LAST_USER_KEY_TICK.load(Ordering::Relaxed)
    }

    pub const WM_VIETIME_STATUS: UINT = WM_APP + 10;

    thread_local! {
        static CONTROLLER: RefCell<Option<ImeController>> = const { RefCell::new(None) };
    }

    pub fn init_controller(cfg: Config, hwnd: HWND) {
        MAIN_HWND.store(hwnd as usize, Ordering::Relaxed);
        LAST_HOOK_TICK.store(unsafe { GetTickCount() }, Ordering::Relaxed);
        CONTROLLER.with(|cell| {
            *cell.borrow_mut() = Some(ImeController::new(cfg));
        });
    }

    pub fn with_controller<R>(f: impl FnOnce(&mut ImeController) -> R) -> Option<R> {
        CONTROLLER.with(|cell| cell.borrow_mut().as_mut().map(f))
    }

    pub fn get_config_clone() -> Config {
        with_controller(|c| c.config().clone()).unwrap_or_default()
    }

    pub fn install_hooks() -> bool {
        uninstall_hooks();
        unsafe {
            let hmod = GetModuleHandleW(std::ptr::null());
            let kh = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kbd_hook_proc), hmod, 0);
            let mh = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), hmod, 0);
            KBD_HOOK.store(kh as usize, Ordering::Relaxed);
            MOUSE_HOOK.store(mh as usize, Ordering::Relaxed);
            LAST_HOOK_TICK.store(GetTickCount(), Ordering::Relaxed);
            !kh.is_null()
        }
    }

    pub fn uninstall_hooks() {
        unsafe {
            let kh = KBD_HOOK.swap(0, Ordering::Relaxed) as HHOOK;
            if !kh.is_null() {
                UnhookWindowsHookEx(kh);
            }
            let mh = MOUSE_HOOK.swap(0, Ordering::Relaxed) as HHOOK;
            if !mh.is_null() {
                UnhookWindowsHookEx(mh);
            }
        }
    }

    /// Watchdog (Fixes UniKey silent death):
    /// Compares OS `GetLastInputInfo()` with our `LAST_HOOK_TICK`. If input occurred while
    /// our hook saw nothing for > 1500ms, Windows silently unhooked us -> reinstall immediately!
    pub fn watchdog_check_and_heal() {
        unsafe {
            let kh = KBD_HOOK.load(Ordering::Relaxed);
            if kh == 0 {
                REHOOK_COUNT.fetch_add(1, Ordering::Relaxed);
                install_hooks();
                return;
            }
            let mut lii = LASTINPUTINFO {
                cbSize: std::mem::size_of::<LASTINPUTINFO>() as UINT,
                dwTime: 0,
            };
            if GetLastInputInfo(&mut lii) != 0 {
                let last_hook = LAST_HOOK_TICK.load(Ordering::Relaxed);
                let diff = lii.dwTime.wrapping_sub(last_hook);
                // If user generated input > 2500ms after our hook's last callback (and < 10 min wrap guard)
                if diff > 2500 && diff < 600_000 {
                    REHOOK_COUNT.fetch_add(1, Ordering::Relaxed);
                    with_controller(|c| c.reset_word());
                    install_hooks();
                }
            }
        }
    }

    pub fn rehook_count() -> u32 {
        REHOOK_COUNT.load(Ordering::Relaxed)
    }

    pub fn on_timer_tick() {
        let now_ms = unsafe { GetTickCount64() };
        let ctx = context::current_snapshot();
        if let Some(Some(new_status)) = with_controller(|c| c.on_timer_tick(now_ms, &ctx)) {
            notify_status_change(new_status);
        }
    }

    pub fn notify_status_change(st: ImeStatus) {
        let hwnd = MAIN_HWND.load(Ordering::Relaxed) as HWND;
        if !hwnd.is_null() {
            let code = match st {
                ImeStatus::Vietnamese => 0,
                ImeStatus::English => 1,
                ImeStatus::GamePaused => 2,
                ImeStatus::InGameChat => 3,
            };
            unsafe {
                PostMessageW(hwnd, WM_VIETIME_STATUS, code, 0);
            }
        } else {
            tray::update_tray_status(st);
        }
    }

    unsafe extern "system" fn mouse_hook_proc(n_code: INT, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
        if n_code == HC_ACTION {
            LAST_HOOK_TICK.store(GetTickCount(), Ordering::Relaxed);
            if matches!(w_param as UINT, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
                with_controller(|c| c.on_mouse_click());
            }
        }
        CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param)
    }

    unsafe extern "system" fn kbd_hook_proc(n_code: INT, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
        if n_code != HC_ACTION || l_param == 0 {
            return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
        }

        LAST_HOOK_TICK.store(GetTickCount(), Ordering::Relaxed);

        let kb = &*(l_param as *const KBDLLHOOKSTRUCT);
        // Never intercept our own synthetic SendInput events!
        if (kb.flags & LLKHF_INJECTED) != 0 && kb.dwExtraInfo == VIETIME_EXTRA_INFO {
            return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
        }

        let pressed = matches!(w_param as UINT, WM_KEYDOWN | WM_SYSKEYDOWN);
        let released = matches!(w_param as UINT, WM_KEYUP | WM_SYSKEYUP);
        if !pressed && !released {
            return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
        }
        if pressed {
            LAST_USER_KEY_TICK.store(GetTickCount(), Ordering::Relaxed);
        }

        let mods = Modifiers {
            shift: ((GetAsyncKeyState(VK_SHIFT as INT) as u16 & 0x8000) != 0)
                || ((GetAsyncKeyState(VK_LSHIFT as INT) as u16 & 0x8000) != 0)
                || ((GetAsyncKeyState(VK_RSHIFT as INT) as u16 & 0x8000) != 0),
            ctrl: ((GetAsyncKeyState(VK_CONTROL as INT) as u16 & 0x8000) != 0)
                || ((GetAsyncKeyState(VK_LCONTROL as INT) as u16 & 0x8000) != 0)
                || ((GetAsyncKeyState(VK_RCONTROL as INT) as u16 & 0x8000) != 0),
            alt: ((GetAsyncKeyState(VK_MENU as INT) as u16 & 0x8000) != 0)
                || ((GetAsyncKeyState(VK_LMENU as INT) as u16 & 0x8000) != 0)
                || ((GetAsyncKeyState(VK_RMENU as INT) as u16 & 0x8000) != 0),
            meta: ((GetAsyncKeyState(VK_LWIN as INT) as u16 & 0x8000) != 0)
                || ((GetAsyncKeyState(VK_RWIN as INT) as u16 & 0x8000) != 0),
            caps_lock: (GetKeyState(VK_CAPITAL as INT) & 1) != 0,
        };

        let ev = KeyEvent {
            code: vk_to_keycode(kb.vkCode),
            pressed,
            repeat: false,
            timestamp_ms: GetTickCount64(),
            modifiers: mods,
        };
        let ctx = context::current_snapshot();

        let Some((output, omnibox_fix)) = with_controller(|c| {
            let out = c.handle_key(&ev, &ctx);
            (out, c.config().chromium_omnibox_fix)
        }) else {
            return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
        };

        if let Some(st) = output.status_changed {
            notify_status_change(st);
        }

        match output.action {
            KeyAction::PassThrough => CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param),
            KeyAction::Swallow => 1,
            KeyAction::ReplayTap(code) => {
                replay_vk_tap(code);
                1
            }
            KeyAction::Replace { backspaces, text } => {
                inject_atomic_replace(backspaces, &text, omnibox_fix && context::is_chromium_foreground());
                1
            }
        }
    }

    unsafe fn make_vk_input(vk: WORD, key_up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            u: INPUT_UNION {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if key_up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: VIETIME_EXTRA_INFO,
                },
            },
        }
    }

    unsafe fn make_unicode_input(utf16_unit: WORD, key_up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            u: INPUT_UNION {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: utf16_unit,
                    dwFlags: KEYEVENTF_UNICODE | if key_up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: VIETIME_EXTRA_INFO,
                },
            },
        }
    }

    unsafe fn replay_vk_tap(code: KeyCode) {
        if let Some(vk) = keycode_to_vk(code) {
            let inputs = [make_vk_input(vk, false), make_vk_input(vk, true)];
            SendInput(inputs.len() as UINT, inputs.as_ptr(), std::mem::size_of::<INPUT>() as INT);
        }
    }

    /// Atomic single-syscall SendInput replacement (prevents partial drops & race conditions).
    unsafe fn inject_atomic_replace(backspaces: usize, text: &str, use_chromium_fix: bool) {
        let mut inputs: Vec<INPUT> = Vec::with_capacity(backspaces * 2 + text.len() * 2 + 4);

        // Chromium Omnibox fix: sending a zero-width space + extra backspace clears autocomplete
        // inline selection without deleting the user's real previous character.
        if use_chromium_fix && backspaces > 0 {
            inputs.push(make_unicode_input(0x200B, false));
            inputs.push(make_unicode_input(0x200B, true));
            inputs.push(make_vk_input(VK_BACK as WORD, false));
            inputs.push(make_vk_input(VK_BACK as WORD, true));
        }

        for _ in 0..backspaces {
            inputs.push(make_vk_input(VK_BACK as WORD, false));
            inputs.push(make_vk_input(VK_BACK as WORD, true));
        }

        let mut utf16 = [0u16; 2];
        for ch in text.chars() {
            for &unit in &*ch.encode_utf16(&mut utf16) {
                inputs.push(make_unicode_input(unit, false));
                inputs.push(make_unicode_input(unit, true));
            }
        }

        if !inputs.is_empty() {
            SendInput(inputs.len() as UINT, inputs.as_ptr(), std::mem::size_of::<INPUT>() as INT);
        }
    }
}
