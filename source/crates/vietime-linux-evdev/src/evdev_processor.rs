use crate::keymap_linux::{
    evdev_to_keycode, keycode_to_evdev, KEY_CAPSLOCK, KEY_LEFTALT, KEY_LEFTCTRL, KEY_LEFTMETA,
    KEY_LEFTSHIFT, KEY_RIGHTALT, KEY_RIGHTCTRL, KEY_RIGHTMETA, KEY_RIGHTSHIFT,
};
use vietime_core::{
    Config, ContextSnapshot, ImeController, ImeStatus, KeyAction, KeyEvent, Modifiers,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvdevOp {
    ForwardRaw { code: u16, value: i32 },
    ReplayTap { code: u16 },
    ReplaceUnicode { backspaces: usize, text: String },
    StatusChanged(ImeStatus),
}

pub struct EvdevProcessor {
    controller: ImeController,
    lshift: bool,
    rshift: bool,
    lctrl: bool,
    rctrl: bool,
    lalt: bool,
    ralt: bool,
    lmeta: bool,
    rmeta: bool,
    caps_lock: bool,
}

impl EvdevProcessor {
    pub fn new(config: Config) -> Self {
        Self {
            controller: ImeController::new(config),
            lshift: false,
            rshift: false,
            lctrl: false,
            rctrl: false,
            lalt: false,
            ralt: false,
            lmeta: false,
            rmeta: false,
            caps_lock: false,
        }
    }

    pub fn on_timer_tick(&mut self, now_ms: u64) -> Option<ImeStatus> {
        self.controller.on_timer_tick(now_ms, &ContextSnapshot::default())
    }

    /// Process a Linux `EV_KEY` event (`value`: 0 = release, 1 = press, 2 = repeat)
    pub fn process_ev_key(&mut self, code: u16, value: i32, now_ms: u64) -> Vec<EvdevOp> {
        let pressed = value != 0;
        let repeat = value == 2;

        // Track modifier key state
        match code {
            KEY_LEFTSHIFT => self.lshift = pressed,
            KEY_RIGHTSHIFT => self.rshift = pressed,
            KEY_LEFTCTRL => self.lctrl = pressed,
            KEY_RIGHTCTRL => self.rctrl = pressed,
            KEY_LEFTALT => self.lalt = pressed,
            KEY_RIGHTALT => self.ralt = pressed,
            KEY_LEFTMETA => self.lmeta = pressed,
            KEY_RIGHTMETA => self.rmeta = pressed,
            KEY_CAPSLOCK if value == 1 => self.caps_lock = !self.caps_lock,
            _ => {}
        }

        let kc = evdev_to_keycode(code);
        let ev = KeyEvent {
            code: kc,
            pressed,
            repeat,
            timestamp_ms: now_ms,
            modifiers: Modifiers {
                shift: self.lshift || self.rshift,
                ctrl: self.lctrl || self.rctrl,
                alt: self.lalt || self.ralt,
                meta: self.lmeta || self.rmeta,
                caps_lock: self.caps_lock,
            },
        };

        let out = self.controller.handle_key(&ev, &ContextSnapshot::default());
        let mut ops = Vec::new();
        if let Some(st) = out.status_changed {
            ops.push(EvdevOp::StatusChanged(st));
        }

        match out.action {
            KeyAction::PassThrough => ops.push(EvdevOp::ForwardRaw { code, value }),
            KeyAction::Swallow => {}
            KeyAction::ReplayTap(k) => {
                if let Some(ev_code) = keycode_to_evdev(k) {
                    ops.push(EvdevOp::ReplayTap { code: ev_code });
                }
            }
            KeyAction::Replace { backspaces, text } => {
                ops.push(EvdevOp::ReplaceUnicode { backspaces, text });
            }
        }
        ops
    }
}
