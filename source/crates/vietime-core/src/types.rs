#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Digit0, Digit1, Digit2, Digit3, Digit4,
    Digit5, Digit6, Digit7, Digit8, Digit9,
    LeftBracket,
    RightBracket,
    Space,
    Enter,
    Escape,
    Backspace,
    Tab,
    NumLock,
    CapsLock,
    ScrollLock,
    LeftShift,
    RightShift,
    LeftCtrl,
    RightCtrl,
    LeftAlt,
    RightAlt,
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    Navigation,
    Punctuation(char),
    Other(u32),
}

impl KeyCode {
    pub fn to_ascii_char(self, uppercase: bool) -> Option<char> {
        let lower = match self {
            KeyCode::A => 'a', KeyCode::B => 'b', KeyCode::C => 'c', KeyCode::D => 'd',
            KeyCode::E => 'e', KeyCode::F => 'f', KeyCode::G => 'g', KeyCode::H => 'h',
            KeyCode::I => 'i', KeyCode::J => 'j', KeyCode::K => 'k', KeyCode::L => 'l',
            KeyCode::M => 'm', KeyCode::N => 'n', KeyCode::O => 'o', KeyCode::P => 'p',
            KeyCode::Q => 'q', KeyCode::R => 'r', KeyCode::S => 's', KeyCode::T => 't',
            KeyCode::U => 'u', KeyCode::V => 'v', KeyCode::W => 'w', KeyCode::X => 'x',
            KeyCode::Y => 'y', KeyCode::Z => 'z',
            KeyCode::Digit0 => return Some('0'),
            KeyCode::Digit1 => return Some('1'),
            KeyCode::Digit2 => return Some('2'),
            KeyCode::Digit3 => return Some('3'),
            KeyCode::Digit4 => return Some('4'),
            KeyCode::Digit5 => return Some('5'),
            KeyCode::Digit6 => return Some('6'),
            KeyCode::Digit7 => return Some('7'),
            KeyCode::Digit8 => return Some('8'),
            KeyCode::Digit9 => return Some('9'),
            KeyCode::LeftBracket => return Some(if uppercase { '{' } else { '[' }),
            KeyCode::RightBracket => return Some(if uppercase { '}' } else { ']' }),
            _ => return None,
        };
        Some(if uppercase { lower.to_ascii_uppercase() } else { lower })
    }

    pub fn is_alpha(self) -> bool {
        matches!(
            self,
            KeyCode::A | KeyCode::B | KeyCode::C | KeyCode::D | KeyCode::E | KeyCode::F
            | KeyCode::G | KeyCode::H | KeyCode::I | KeyCode::J | KeyCode::K | KeyCode::L
            | KeyCode::M | KeyCode::N | KeyCode::O | KeyCode::P | KeyCode::Q | KeyCode::R
            | KeyCode::S | KeyCode::T | KeyCode::U | KeyCode::V | KeyCode::W | KeyCode::X
            | KeyCode::Y | KeyCode::Z
        )
    }

    pub fn is_wasd(self) -> bool {
        matches!(self, KeyCode::W | KeyCode::A | KeyCode::S | KeyCode::D)
    }

    pub fn is_digit(self) -> bool {
        matches!(
            self,
            KeyCode::Digit0 | KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3
            | KeyCode::Digit4 | KeyCode::Digit5 | KeyCode::Digit6 | KeyCode::Digit7
            | KeyCode::Digit8 | KeyCode::Digit9
        )
    }

    pub fn is_word_boundary(self) -> bool {
        matches!(
            self,
            KeyCode::Space
            | KeyCode::Enter
            | KeyCode::Escape
            | KeyCode::Tab
            | KeyCode::Navigation
            | KeyCode::Punctuation(_)
        )
    }

    pub fn from_config_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "numlock" | "num_lock" => Some(KeyCode::NumLock),
            "capslock" | "caps_lock" => Some(KeyCode::CapsLock),
            "scrolllock" | "scroll_lock" => Some(KeyCode::ScrollLock),
            "rightctrl" | "right_ctrl" | "rctrl" => Some(KeyCode::RightCtrl),
            "leftctrl" | "left_ctrl" | "lctrl" => Some(KeyCode::LeftCtrl),
            "rightalt" | "right_alt" | "ralt" => Some(KeyCode::RightAlt),
            "leftalt" | "left_alt" | "lalt" => Some(KeyCode::LeftAlt),
            "f8" => Some(KeyCode::F8),
            "f9" => Some(KeyCode::F9),
            "f10" => Some(KeyCode::F10),
            "f11" => Some(KeyCode::F11),
            "f12" => Some(KeyCode::F12),
            _ => None,
        }
    }

    pub fn config_name(self) -> &'static str {
        match self {
            KeyCode::NumLock => "NumLock",
            KeyCode::CapsLock => "CapsLock",
            KeyCode::ScrollLock => "ScrollLock",
            KeyCode::RightCtrl => "RightCtrl",
            KeyCode::LeftCtrl => "LeftCtrl",
            KeyCode::RightAlt => "RightAlt",
            KeyCode::LeftAlt => "LeftAlt",
            KeyCode::F8 => "F8",
            KeyCode::F9 => "F9",
            KeyCode::F10 => "F10",
            KeyCode::F11 => "F11",
            KeyCode::F12 => "F12",
            _ => "NumLock",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            KeyCode::NumLock => "NumLock",
            KeyCode::CapsLock => "CapsLock",
            KeyCode::ScrollLock => "ScrollLock",
            KeyCode::RightCtrl => "Right Ctrl",
            KeyCode::LeftCtrl => "Left Ctrl",
            KeyCode::RightAlt => "Right Alt",
            KeyCode::LeftAlt => "Left Alt",
            KeyCode::F8 => "F8",
            KeyCode::F9 => "F9",
            KeyCode::F10 => "F10",
            KeyCode::F11 => "F11",
            KeyCode::F12 => "F12",
            _ => "Custom Key",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
    pub caps_lock: bool,
}

impl Modifiers {
    pub fn effective_uppercase(self) -> bool {
        self.shift ^ self.caps_lock
    }

    pub fn has_shortcut_mod(self) -> bool {
        self.ctrl || self.alt || self.meta
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub pressed: bool,
    pub repeat: bool,
    pub timestamp_ms: u64,
    pub modifiers: Modifiers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMethod {
    Telex,
    Vni,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneStyle {
    /// Modern placement: hòa, thủy, khỏe
    Modern,
    /// Traditional placement: hoà, thuỷ, khoẻ
    Traditional,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContextSnapshot {
    /// GetClipCursor detects cursor confined to small rect or window client area
    pub cursor_locked: bool,
    /// GetCursorInfo reports cursor is hidden (!CURSOR_SHOWING)
    pub cursor_hidden: bool,
    /// SHQueryUserNotificationState reports D3D fullscreen
    pub fullscreen_d3d: bool,
    /// Foreground app matches known game process or window class
    pub blacklisted_app: bool,
    /// User explicitly whitelisted this process for Vietnamese typing
    pub whitelisted_app: bool,
    /// Blinking text caret (GUI_CARETBLINKING / UIA caret / IMM32 IME / I-Beam)
    pub caret_blinking: bool,
    /// OS reports text input widget focused (UIA Edit/Document or Linux IBus/Fcitx5 focus_in)
    pub text_input_focused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImeStatus {
    Vietnamese,
    English,
    GamePaused,
    InGameChat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAction {
    /// Let the OS / target application receive the original key untouched
    PassThrough,
    /// Consume the key event without sending anything
    Swallow,
    /// Short tap of hold-toggle key: replay a synthetic tap of the original key
    ReplayTap(KeyCode),
    /// Replace previous `backspaces` chars with `text` (atomic injection or preedit commit)
    Replace { backspaces: usize, text: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerOutput {
    pub action: KeyAction,
    pub status_changed: Option<ImeStatus>,
    /// Current full composition string (used by Linux IBus/Fcitx5 preedit)
    pub preedit: Option<String>,
}

impl ControllerOutput {
    pub fn pass_through() -> Self {
        Self {
            action: KeyAction::PassThrough,
            status_changed: None,
            preedit: None,
        }
    }

    pub fn swallow() -> Self {
        Self {
            action: KeyAction::Swallow,
            status_changed: None,
            preedit: None,
        }
    }
}
