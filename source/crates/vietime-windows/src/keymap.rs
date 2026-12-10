#![allow(dead_code)]
use vietime_core::KeyCode;

pub const VK_LBUTTON: u32 = 0x01;
pub const VK_BACK: u32 = 0x08;
pub const VK_TAB: u32 = 0x09;
pub const VK_RETURN: u32 = 0x0D;
pub const VK_SHIFT: u32 = 0x10;
pub const VK_CONTROL: u32 = 0x11;
pub const VK_MENU: u32 = 0x12;
pub const VK_CAPITAL: u32 = 0x14;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_SPACE: u32 = 0x20;
pub const VK_PRIOR: u32 = 0x21;
pub const VK_DOWN: u32 = 0x28;
pub const VK_DELETE: u32 = 0x2E;
pub const VK_LWIN: u32 = 0x5B;
pub const VK_RWIN: u32 = 0x5C;
pub const VK_F1: u32 = 0x70;
pub const VK_F8: u32 = 0x77;
pub const VK_F9: u32 = 0x78;
pub const VK_F10: u32 = 0x79;
pub const VK_F11: u32 = 0x7A;
pub const VK_F12: u32 = 0x7B;
pub const VK_NUMLOCK: u32 = 0x90;
pub const VK_SCROLL: u32 = 0x91;
pub const VK_LSHIFT: u32 = 0xA0;
pub const VK_RSHIFT: u32 = 0xA1;
pub const VK_LCONTROL: u32 = 0xA2;
pub const VK_RCONTROL: u32 = 0xA3;
pub const VK_LMENU: u32 = 0xA4;
pub const VK_RMENU: u32 = 0xA5;
pub const VK_OEM_4: u32 = 0xDB; // '['
pub const VK_OEM_6: u32 = 0xDD; // ']'

pub fn vk_to_keycode(vk: u32) -> KeyCode {
    match vk {
        0x41 => KeyCode::A,
        0x42 => KeyCode::B,
        0x43 => KeyCode::C,
        0x44 => KeyCode::D,
        0x45 => KeyCode::E,
        0x46 => KeyCode::F,
        0x47 => KeyCode::G,
        0x48 => KeyCode::H,
        0x49 => KeyCode::I,
        0x4A => KeyCode::J,
        0x4B => KeyCode::K,
        0x4C => KeyCode::L,
        0x4D => KeyCode::M,
        0x4E => KeyCode::N,
        0x4F => KeyCode::O,
        0x50 => KeyCode::P,
        0x51 => KeyCode::Q,
        0x52 => KeyCode::R,
        0x53 => KeyCode::S,
        0x54 => KeyCode::T,
        0x55 => KeyCode::U,
        0x56 => KeyCode::V,
        0x57 => KeyCode::W,
        0x58 => KeyCode::X,
        0x59 => KeyCode::Y,
        0x5A => KeyCode::Z,
        0x30 => KeyCode::Digit0,
        0x31 => KeyCode::Digit1,
        0x32 => KeyCode::Digit2,
        0x33 => KeyCode::Digit3,
        0x34 => KeyCode::Digit4,
        0x35 => KeyCode::Digit5,
        0x36 => KeyCode::Digit6,
        0x37 => KeyCode::Digit7,
        0x38 => KeyCode::Digit8,
        0x39 => KeyCode::Digit9,
        VK_OEM_4 => KeyCode::LeftBracket,
        VK_OEM_6 => KeyCode::RightBracket,
        VK_SPACE => KeyCode::Space,
        VK_RETURN => KeyCode::Enter,
        VK_ESCAPE => KeyCode::Escape,
        VK_BACK => KeyCode::Backspace,
        VK_TAB => KeyCode::Tab,
        VK_NUMLOCK => KeyCode::NumLock,
        VK_CAPITAL => KeyCode::CapsLock,
        VK_SCROLL => KeyCode::ScrollLock,
        VK_LSHIFT => KeyCode::LeftShift,
        VK_RSHIFT => KeyCode::RightShift,
        VK_LCONTROL => KeyCode::LeftCtrl,
        VK_RCONTROL => KeyCode::RightCtrl,
        VK_LMENU => KeyCode::LeftAlt,
        VK_RMENU => KeyCode::RightAlt,
        0x70 => KeyCode::F1,
        0x71 => KeyCode::F2,
        0x72 => KeyCode::F3,
        0x73 => KeyCode::F4,
        0x74 => KeyCode::F5,
        0x75 => KeyCode::F6,
        0x76 => KeyCode::F7,
        0x77 => KeyCode::F8,
        0x78 => KeyCode::F9,
        0x79 => KeyCode::F10,
        0x7A => KeyCode::F11,
        0x7B => KeyCode::F12,
        VK_PRIOR..=VK_DOWN | VK_DELETE => KeyCode::Navigation,
        0xBA..=0xC0 | 0xDC | 0xDE => KeyCode::Punctuation('.'),
        other => KeyCode::Other(other),
    }
}

pub fn keycode_to_vk(code: KeyCode) -> Option<u16> {
    Some(match code {
        KeyCode::NumLock => VK_NUMLOCK as u16,
        KeyCode::CapsLock => VK_CAPITAL as u16,
        KeyCode::ScrollLock => VK_SCROLL as u16,
        KeyCode::LeftCtrl => VK_LCONTROL as u16,
        KeyCode::RightCtrl => VK_RCONTROL as u16,
        KeyCode::LeftAlt => VK_LMENU as u16,
        KeyCode::RightAlt => VK_RMENU as u16,
        KeyCode::F8 => VK_F8 as u16,
        KeyCode::F9 => VK_F9 as u16,
        KeyCode::F10 => VK_F10 as u16,
        KeyCode::F11 => VK_F11 as u16,
        KeyCode::F12 => VK_F12 as u16,
        _ => return None,
    })
}
