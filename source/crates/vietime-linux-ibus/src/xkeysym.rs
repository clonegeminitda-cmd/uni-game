use vietime_core::KeyCode;

/// IBus modifier flags (from ibustypes.h)
pub const IBUS_SHIFT_MASK: u32 = 1 << 0;
pub const IBUS_LOCK_MASK: u32 = 1 << 1;
pub const IBUS_CONTROL_MASK: u32 = 1 << 2;
pub const IBUS_MOD1_MASK: u32 = 1 << 3; // Alt
pub const IBUS_SUPER_MASK: u32 = 1 << 26;
pub const IBUS_RELEASE_MASK: u32 = 1 << 30;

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
