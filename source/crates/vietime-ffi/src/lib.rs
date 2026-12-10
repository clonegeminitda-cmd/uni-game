use std::ffi::CStr;
use std::os::raw::c_char;
use std::path::Path;
use vietime_core::{
    Config, ContextSnapshot, ImeController, ImeStatus, KeyAction, KeyCode, KeyEvent, Modifiers,
};

pub const VIETIME_ACTION_PASSTHROUGH: i32 = 0;
pub const VIETIME_ACTION_SWALLOW: i32 = 1;
pub const VIETIME_ACTION_REPLAY_TAP: i32 = 2;
pub const VIETIME_ACTION_REPLACE: i32 = 3;

pub const VIETIME_STATUS_VIETNAMESE: i32 = 0;
pub const VIETIME_STATUS_ENGLISH: i32 = 1;
pub const VIETIME_STATUS_GAME_PAUSED: i32 = 2;
pub const VIETIME_STATUS_INGAME_CHAT: i32 = 3;

#[repr(C)]
pub struct VietImeResult {
    pub action: i32,
    pub backspaces: u32,
    pub status: i32,
    pub status_changed: i32,
    pub text_len: usize,
    pub preedit_len: usize,
}

pub struct VietImeHandle {
    controller: ImeController,
}

fn status_to_i32(st: ImeStatus) -> i32 {
    match st {
        ImeStatus::Vietnamese => VIETIME_STATUS_VIETNAMESE,
        ImeStatus::English => VIETIME_STATUS_ENGLISH,
        ImeStatus::GamePaused => VIETIME_STATUS_GAME_PAUSED,
        ImeStatus::InGameChat => VIETIME_STATUS_INGAME_CHAT,
    }
}

pub fn xkeysym_to_keycode(keysym: u32) -> KeyCode {
    match keysym {
        0x0061 | 0x0041 => KeyCode::A,
        0x0062 | 0x0042 => KeyCode::B,
        0x0063 | 0x0043 => KeyCode::C,
        0x0064 | 0x0044 => KeyCode::D,
        0x0065 | 0x0045 => KeyCode::E,
        0x0066 | 0x0046 => KeyCode::F,
        0x0067 | 0x0047 => KeyCode::G,
        0x0068 | 0x0048 => KeyCode::H,
        0x0069 | 0x0049 => KeyCode::I,
        0x006a | 0x004a => KeyCode::J,
        0x006b | 0x004b => KeyCode::K,
        0x006c | 0x004c => KeyCode::L,
        0x006d | 0x004d => KeyCode::M,
        0x006e | 0x004e => KeyCode::N,
        0x006f | 0x004f => KeyCode::O,
        0x0070 | 0x0050 => KeyCode::P,
        0x0071 | 0x0051 => KeyCode::Q,
        0x0072 | 0x0052 => KeyCode::R,
        0x0073 | 0x0053 => KeyCode::S,
        0x0074 | 0x0054 => KeyCode::T,
        0x0075 | 0x0055 => KeyCode::U,
        0x0076 | 0x0056 => KeyCode::V,
        0x0077 | 0x0057 => KeyCode::W,
        0x0078 | 0x0058 => KeyCode::X,
        0x0079 | 0x0059 => KeyCode::Y,
        0x007a | 0x005a => KeyCode::Z,
        0x0030 => KeyCode::Digit0,
        0x0031 => KeyCode::Digit1,
        0x0032 => KeyCode::Digit2,
        0x0033 => KeyCode::Digit3,
        0x0034 => KeyCode::Digit4,
        0x0035 => KeyCode::Digit5,
        0x0036 => KeyCode::Digit6,
        0x0037 => KeyCode::Digit7,
        0x0038 => KeyCode::Digit8,
        0x0039 => KeyCode::Digit9,
        0x005b | 0x007b => KeyCode::LeftBracket,
        0x005d | 0x007d => KeyCode::RightBracket,
        0x0020 => KeyCode::Space,
        0xff0d | 0xff8d => KeyCode::Enter,
        0xff1b => KeyCode::Escape,
        0xff08 => KeyCode::Backspace,
        0xff09 => KeyCode::Tab,
        0xff7f => KeyCode::NumLock,
        0xffe5 => KeyCode::CapsLock,
        0xff14 => KeyCode::ScrollLock,
        0xffe1 => KeyCode::LeftShift,
        0xffe2 => KeyCode::RightShift,
        0xffe3 => KeyCode::LeftCtrl,
        0xffe4 => KeyCode::RightCtrl,
        0xffe9 => KeyCode::LeftAlt,
        0xffea => KeyCode::RightAlt,
        0xffbe => KeyCode::F1,
        0xffbf => KeyCode::F2,
        0xffc0 => KeyCode::F3,
        0xffc1 => KeyCode::F4,
        0xffc2 => KeyCode::F5,
        0xffc3 => KeyCode::F6,
        0xffc4 => KeyCode::F7,
        0xffc5 => KeyCode::F8,
        0xffc6 => KeyCode::F9,
        0xffc7 => KeyCode::F10,
        0xffc8 => KeyCode::F11,
        0xffc9 => KeyCode::F12,
        0xff50..=0xff57 => KeyCode::Navigation,
        0x0021..=0x002f | 0x003a..=0x0040 | 0x005c | 0x005e..=0x0060 | 0x007c | 0x007e => {
            KeyCode::Punctuation(char::from_u32(keysym).unwrap_or(' '))
        }
        other => KeyCode::Other(other),
    }
}

unsafe fn write_utf8_buf(src: &str, dst: *mut c_char, cap: usize) -> usize {
    if dst.is_null() || cap == 0 {
        return 0;
    }
    let bytes = src.as_bytes();
    let n = bytes.len().min(cap - 1);
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst as *mut u8, n);
    *dst.add(n) = 0;
    n
}

#[no_mangle]
pub unsafe extern "C" fn vietime_create(config_path_utf8: *const c_char) -> *mut VietImeHandle {
    let cfg = if config_path_utf8.is_null() {
        Config::default()
    } else {
        match CStr::from_ptr(config_path_utf8).to_str() {
            Ok(s) if !s.is_empty() => Config::load_or_default(Path::new(s)),
            _ => Config::default(),
        }
    };
    Box::into_raw(Box::new(VietImeHandle {
        controller: ImeController::new(cfg),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn vietime_destroy(handle: *mut VietImeHandle) {
    if !handle.is_null() {
        drop(Box::from_raw(handle));
    }
}

#[no_mangle]
pub unsafe extern "C" fn vietime_reset_word(handle: *mut VietImeHandle) {
    if let Some(h) = handle.as_mut() {
        h.controller.reset_word();
    }
}

#[no_mangle]
pub unsafe extern "C" fn vietime_on_focus_change(handle: *mut VietImeHandle) {
    if let Some(h) = handle.as_mut() {
        h.controller.on_focus_change();
    }
}

#[no_mangle]
pub unsafe extern "C" fn vietime_toggle_vietnamese(handle: *mut VietImeHandle) -> i32 {
    if let Some(h) = handle.as_mut() {
        status_to_i32(h.controller.toggle_vietnamese())
    } else {
        VIETIME_STATUS_ENGLISH
    }
}

#[no_mangle]
pub unsafe extern "C" fn vietime_get_status(handle: *const VietImeHandle) -> i32 {
    if let Some(h) = handle.as_ref() {
        status_to_i32(h.controller.status())
    } else {
        VIETIME_STATUS_ENGLISH
    }
}

#[no_mangle]
pub unsafe extern "C" fn vietime_process_xkeysym(
    handle: *mut VietImeHandle,
    keysym: u32,
    pressed: i32,
    repeat: i32,
    mod_mask: u32,
    timestamp_ms: u64,
    text_focused: i32,
    out_text: *mut c_char,
    out_text_cap: usize,
    out_preedit: *mut c_char,
    out_preedit_cap: usize,
) -> VietImeResult {
    let Some(h) = handle.as_mut() else {
        return VietImeResult {
            action: VIETIME_ACTION_PASSTHROUGH,
            backspaces: 0,
            status: VIETIME_STATUS_ENGLISH,
            status_changed: 0,
            text_len: 0,
            preedit_len: 0,
        };
    };

    let code = xkeysym_to_keycode(keysym);
    let mods = Modifiers {
        shift: (mod_mask & 0x01) != 0 || (0x0041..=0x005a).contains(&keysym),
        caps_lock: (mod_mask & 0x02) != 0,
        ctrl: (mod_mask & 0x04) != 0,
        alt: (mod_mask & 0x08) != 0,
        meta: (mod_mask & 0x40) != 0,
    };

    let ev = KeyEvent {
        code,
        pressed: pressed != 0,
        repeat: repeat != 0,
        timestamp_ms,
        modifiers: mods,
    };
    let ctx = ContextSnapshot {
        text_input_focused: text_focused != 0,
        caret_blinking: text_focused != 0,
        ..Default::default()
    };

    let out = h.controller.handle_key(&ev, &ctx);
    let preedit_len = match &out.preedit {
        Some(p) => write_utf8_buf(p, out_preedit, out_preedit_cap),
        None => write_utf8_buf(&h.controller.current_preedit(), out_preedit, out_preedit_cap),
    };

    let (action, backspaces, text_len) = match out.action {
        KeyAction::PassThrough => (VIETIME_ACTION_PASSTHROUGH, 0, 0),
        KeyAction::Swallow => (VIETIME_ACTION_SWALLOW, 0, 0),
        KeyAction::ReplayTap(_) => (VIETIME_ACTION_REPLAY_TAP, 0, 0),
        KeyAction::Replace { backspaces, text } => {
            let n = write_utf8_buf(&text, out_text, out_text_cap);
            (VIETIME_ACTION_REPLACE, backspaces as u32, n)
        }
    };

    VietImeResult {
        action,
        backspaces,
        status: status_to_i32(h.controller.status()),
        status_changed: if out.status_changed.is_some() { 1 } else { 0 },
        text_len,
        preedit_len,
    }
}

#[no_mangle]
pub unsafe extern "C" fn vietime_timer_tick(
    handle: *mut VietImeHandle,
    now_ms: u64,
    text_focused: i32,
) -> i32 {
    let Some(h) = handle.as_mut() else {
        return -1;
    };
    let ctx = ContextSnapshot {
        text_input_focused: text_focused != 0,
        caret_blinking: text_focused != 0,
        ..Default::default()
    };
    match h.controller.on_timer_tick(now_ms, &ctx) {
        Some(st) => status_to_i32(st),
        None => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_telex_and_hold_numlock_roundtrip() {
        unsafe {
            let h = vietime_create(std::ptr::null());
            assert!(!h.is_null());
            let mut text = [0 as c_char; 64];
            let mut preedit = [0 as c_char; 64];

            // Type "vieetj"
            for (i, &ks) in [0x76u32, 0x69, 0x65, 0x65, 0x74, 0x6a].iter().enumerate() {
                let ts = 100 + (i as u64) * 70;
                vietime_process_xkeysym(
                    h, ks, 1, 0, 0, ts, 1,
                    text.as_mut_ptr(), text.len(),
                    preedit.as_mut_ptr(), preedit.len(),
                );
                vietime_process_xkeysym(
                    h, ks, 0, 0, 0, ts + 40, 1,
                    text.as_mut_ptr(), text.len(),
                    preedit.as_mut_ptr(), preedit.len(),
                );
            }
            let composed = CStr::from_ptr(preedit.as_ptr()).to_str().unwrap();
            assert_eq!(composed, "việt");

            // Hold NumLock (0xff7f) for 450ms -> switches to English
            let r1 = vietime_process_xkeysym(
                h, 0xff7f, 1, 0, 0, 1000, 1,
                text.as_mut_ptr(), text.len(),
                preedit.as_mut_ptr(), preedit.len(),
            );
            assert_eq!(r1.action, VIETIME_ACTION_SWALLOW);
            let tick_status = vietime_timer_tick(h, 1450, 1);
            assert_eq!(tick_status, VIETIME_STATUS_ENGLISH);
            assert_eq!(vietime_get_status(h), VIETIME_STATUS_ENGLISH);

            vietime_destroy(h);
        }
    }
}
