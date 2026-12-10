use vietime_core::KeyCode;

/// Linux input-event-codes.h constants
pub const KEY_ESC: u16 = 1;
pub const KEY_1: u16 = 2;
pub const KEY_2: u16 = 3;
pub const KEY_3: u16 = 4;
pub const KEY_4: u16 = 5;
pub const KEY_5: u16 = 6;
pub const KEY_6: u16 = 7;
pub const KEY_7: u16 = 8;
pub const KEY_8: u16 = 9;
pub const KEY_9: u16 = 10;
pub const KEY_0: u16 = 11;
pub const KEY_BACKSPACE: u16 = 14;
pub const KEY_TAB: u16 = 15;
pub const KEY_Q: u16 = 16;
pub const KEY_W: u16 = 17;
pub const KEY_E: u16 = 18;
pub const KEY_R: u16 = 19;
pub const KEY_T: u16 = 20;
pub const KEY_Y: u16 = 21;
pub const KEY_U: u16 = 22;
pub const KEY_I: u16 = 23;
pub const KEY_O: u16 = 24;
pub const KEY_P: u16 = 25;
pub const KEY_LEFTBRACE: u16 = 26;
pub const KEY_RIGHTBRACE: u16 = 27;
pub const KEY_ENTER: u16 = 28;
pub const KEY_LEFTCTRL: u16 = 29;
pub const KEY_A: u16 = 30;
pub const KEY_S: u16 = 31;
pub const KEY_D: u16 = 32;
pub const KEY_F: u16 = 33;
pub const KEY_G: u16 = 34;
pub const KEY_H: u16 = 35;
pub const KEY_J: u16 = 36;
pub const KEY_K: u16 = 37;
pub const KEY_L: u16 = 38;
pub const KEY_LEFTSHIFT: u16 = 42;
pub const KEY_Z: u16 = 44;
pub const KEY_X: u16 = 45;
pub const KEY_C: u16 = 46;
pub const KEY_V: u16 = 47;
pub const KEY_B: u16 = 48;
pub const KEY_N: u16 = 49;
pub const KEY_M: u16 = 50;
pub const KEY_RIGHTSHIFT: u16 = 54;
pub const KEY_LEFTALT: u16 = 56;
pub const KEY_SPACE: u16 = 57;
pub const KEY_CAPSLOCK: u16 = 58;
pub const KEY_F1: u16 = 59;
pub const KEY_F2: u16 = 60;
pub const KEY_F3: u16 = 61;
pub const KEY_F4: u16 = 62;
pub const KEY_F5: u16 = 63;
pub const KEY_F6: u16 = 64;
pub const KEY_F7: u16 = 65;
pub const KEY_F8: u16 = 66;
pub const KEY_F9: u16 = 67;
pub const KEY_F10: u16 = 68;
pub const KEY_NUMLOCK: u16 = 69;
pub const KEY_SCROLLLOCK: u16 = 70;
pub const KEY_F11: u16 = 87;
pub const KEY_F12: u16 = 88;
pub const KEY_RIGHTCTRL: u16 = 97;
pub const KEY_RIGHTALT: u16 = 100;
pub const KEY_LEFTMETA: u16 = 125;
pub const KEY_RIGHTMETA: u16 = 126;

pub fn evdev_to_keycode(code: u16) -> KeyCode {
    match code {
        KEY_A => KeyCode::A,
        KEY_B => KeyCode::B,
        KEY_C => KeyCode::C,
        KEY_D => KeyCode::D,
        KEY_E => KeyCode::E,
        KEY_F => KeyCode::F,
        KEY_G => KeyCode::G,
        KEY_H => KeyCode::H,
        KEY_I => KeyCode::I,
        KEY_J => KeyCode::J,
        KEY_K => KeyCode::K,
        KEY_L => KeyCode::L,
        KEY_M => KeyCode::M,
        KEY_N => KeyCode::N,
        KEY_O => KeyCode::O,
        KEY_P => KeyCode::P,
        KEY_Q => KeyCode::Q,
        KEY_R => KeyCode::R,
        KEY_S => KeyCode::S,
        KEY_T => KeyCode::T,
        KEY_U => KeyCode::U,
        KEY_V => KeyCode::V,
        KEY_W => KeyCode::W,
        KEY_X => KeyCode::X,
        KEY_Y => KeyCode::Y,
        KEY_Z => KeyCode::Z,
        KEY_0 => KeyCode::Digit0,
        KEY_1 => KeyCode::Digit1,
        KEY_2 => KeyCode::Digit2,
        KEY_3 => KeyCode::Digit3,
        KEY_4 => KeyCode::Digit4,
        KEY_5 => KeyCode::Digit5,
        KEY_6 => KeyCode::Digit6,
        KEY_7 => KeyCode::Digit7,
        KEY_8 => KeyCode::Digit8,
        KEY_9 => KeyCode::Digit9,
        KEY_LEFTBRACE => KeyCode::LeftBracket,
        KEY_RIGHTBRACE => KeyCode::RightBracket,
        KEY_SPACE => KeyCode::Space,
        KEY_ENTER | 96 => KeyCode::Enter,
        KEY_ESC => KeyCode::Escape,
        KEY_BACKSPACE => KeyCode::Backspace,
        KEY_TAB => KeyCode::Tab,
        KEY_NUMLOCK => KeyCode::NumLock,
        KEY_CAPSLOCK => KeyCode::CapsLock,
        KEY_SCROLLLOCK => KeyCode::ScrollLock,
        KEY_LEFTSHIFT => KeyCode::LeftShift,
        KEY_RIGHTSHIFT => KeyCode::RightShift,
        KEY_LEFTCTRL => KeyCode::LeftCtrl,
        KEY_RIGHTCTRL => KeyCode::RightCtrl,
        KEY_LEFTALT => KeyCode::LeftAlt,
        KEY_RIGHTALT => KeyCode::RightAlt,
        KEY_F1 => KeyCode::F1,
        KEY_F2 => KeyCode::F2,
        KEY_F3 => KeyCode::F3,
        KEY_F4 => KeyCode::F4,
        KEY_F5 => KeyCode::F5,
        KEY_F6 => KeyCode::F6,
        KEY_F7 => KeyCode::F7,
        KEY_F8 => KeyCode::F8,
        KEY_F9 => KeyCode::F9,
        KEY_F10 => KeyCode::F10,
        KEY_F11 => KeyCode::F11,
        KEY_F12 => KeyCode::F12,
        102..=111 => KeyCode::Navigation,
        12 | 13 | 39 | 40 | 41 | 43 | 51 | 52 | 53 => KeyCode::Punctuation('.'),
        other => KeyCode::Other(other as u32),
    }
}

pub fn keycode_to_evdev(code: KeyCode) -> Option<u16> {
    Some(match code {
        KeyCode::NumLock => KEY_NUMLOCK,
        KeyCode::CapsLock => KEY_CAPSLOCK,
        KeyCode::ScrollLock => KEY_SCROLLLOCK,
        KeyCode::LeftCtrl => KEY_LEFTCTRL,
        KeyCode::RightCtrl => KEY_RIGHTCTRL,
        KeyCode::LeftAlt => KEY_LEFTALT,
        KeyCode::RightAlt => KEY_RIGHTALT,
        KeyCode::F8 => KEY_F8,
        KeyCode::F9 => KEY_F9,
        KeyCode::F10 => KEY_F10,
        KeyCode::F11 => KEY_F11,
        KeyCode::F12 => KEY_F12,
        _ => return None,
    })
}

#[allow(dead_code)]
pub fn hex_digit_to_evdev(ch: char) -> Option<u16> {
    Some(match ch.to_ascii_lowercase() {
        '0' => KEY_0, '1' => KEY_1, '2' => KEY_2, '3' => KEY_3, '4' => KEY_4,
        '5' => KEY_5, '6' => KEY_6, '7' => KEY_7, '8' => KEY_8, '9' => KEY_9,
        'a' => KEY_A, 'b' => KEY_B, 'c' => KEY_C, 'd' => KEY_D, 'e' => KEY_E, 'f' => KEY_F,
        _ => return None,
    })
}
