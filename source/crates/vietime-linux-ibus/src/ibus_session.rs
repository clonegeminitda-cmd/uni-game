#![allow(dead_code)]
use crate::xkeysym::{
    xkeysym_to_keycode, IBUS_CONTROL_MASK, IBUS_LOCK_MASK, IBUS_MOD1_MASK, IBUS_RELEASE_MASK,
    IBUS_SHIFT_MASK, IBUS_SUPER_MASK,
};
use vietime_core::{
    Config, ContextSnapshot, ImeController, ImeStatus, KeyAction, KeyCode, KeyEvent, Modifiers,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IbusAction {
    UpdatePreedit(String),
    HidePreedit,
    CommitText(String),
    StatusLabel(ImeStatus),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IbusKeyReply {
    /// True if IBus consumed the key event; false to forward it untouched to the client app
    pub handled: bool,
    pub actions: Vec<IbusAction>,
}

/// Pure-Rust IBus Engine session using underlined preedit + clean commit (zero Backspace flicker)
pub struct IbusSession {
    controller: ImeController,
    focused: bool,
    preedit_active: bool,
}

impl IbusSession {
    pub fn new(config: Config) -> Self {
        Self {
            controller: ImeController::new(config),
            focused: false,
            preedit_active: false,
        }
    }

    pub fn controller(&self) -> &ImeController {
        &self.controller
    }

    pub fn on_focus_in(&mut self) -> Vec<IbusAction> {
        self.focused = true;
        self.controller.on_focus_change();
        vec![IbusAction::StatusLabel(self.controller.status())]
    }

    pub fn on_focus_out(&mut self) -> Vec<IbusAction> {
        self.focused = false;
        self.flush_preedit()
    }

    pub fn on_reset(&mut self) -> Vec<IbusAction> {
        self.flush_preedit()
    }

    fn flush_preedit(&mut self) -> Vec<IbusAction> {
        let mut actions = Vec::new();
        let word = self.controller.current_preedit();
        if !word.is_empty() {
            actions.push(IbusAction::CommitText(word));
        }
        if self.preedit_active {
            actions.push(IbusAction::HidePreedit);
            self.preedit_active = false;
        }
        self.controller.reset_word();
        actions
    }

    pub fn on_timer_tick(&mut self, now_ms: u64) -> Vec<IbusAction> {
        let ctx = ContextSnapshot {
            text_input_focused: self.focused,
            caret_blinking: self.focused,
            ..Default::default()
        };
        if let Some(st) = self.controller.on_timer_tick(now_ms, &ctx) {
            let mut actions = self.flush_preedit();
            actions.push(IbusAction::StatusLabel(st));
            actions
        } else {
            Vec::new()
        }
    }

    pub fn process_key_event(
        &mut self,
        keysym: u32,
        _keycode: u32,
        state: u32,
        timestamp_ms: u64,
    ) -> IbusKeyReply {
        let pressed = (state & IBUS_RELEASE_MASK) == 0;
        let code = xkeysym_to_keycode(keysym);
        let mods = Modifiers {
            shift: (state & IBUS_SHIFT_MASK) != 0 || (0x0041..=0x005a).contains(&keysym),
            caps_lock: (state & IBUS_LOCK_MASK) != 0,
            ctrl: (state & IBUS_CONTROL_MASK) != 0,
            alt: (state & IBUS_MOD1_MASK) != 0,
            meta: (state & IBUS_SUPER_MASK) != 0,
        };

        let ev = KeyEvent {
            code,
            pressed,
            repeat: false,
            timestamp_ms,
            modifiers: mods,
        };

        // On Linux IBus, focus_in is only delivered by genuine text inputs; however,
        // if a browser/SDL app passes keys while gaming, GameDetector still protects WASD holds!
        let ctx = ContextSnapshot {
            text_input_focused: self.focused,
            caret_blinking: false,
            ..Default::default()
        };

        // If committing word boundary while preedit is open: commit preedit first, then forward boundary key!
        if pressed && self.preedit_active && (code.is_word_boundary() || mods.has_shortcut_mod()) {
            let mut actions = self.flush_preedit();
            let out = self.controller.handle_key(&ev, &ctx);
            if let Some(st) = out.status_changed {
                actions.push(IbusAction::StatusLabel(st));
            }
            return IbusKeyReply {
                handled: false,
                actions,
            };
        }

        // Backspace while preedit is active shrinks the preedit directly (no client Backspace needed)
        if pressed && self.preedit_active && code == KeyCode::Backspace {
            let out = self.controller.handle_key(&ev, &ctx);
            let mut actions = Vec::new();
            if let Some(st) = out.status_changed {
                actions.push(IbusAction::StatusLabel(st));
            }
            let cur = self.controller.current_preedit();
            if cur.is_empty() {
                actions.push(IbusAction::HidePreedit);
                self.preedit_active = false;
            } else {
                actions.push(IbusAction::UpdatePreedit(cur));
            }
            return IbusKeyReply {
                handled: true,
                actions,
            };
        }

        let prev_preedit = self.controller.current_preedit();
        let out = self.controller.handle_key(&ev, &ctx);
        let mut actions = Vec::new();

        if let Some(st) = out.status_changed {
            actions.push(IbusAction::StatusLabel(st));
        }

        match out.action {
            KeyAction::Swallow => IbusKeyReply {
                handled: true,
                actions,
            },
            KeyAction::ReplayTap(_) => IbusKeyReply {
                // Forwarding KeyUp/Tap lets X11/Wayland process original NumLock tap
                handled: false,
                actions,
            },
            KeyAction::Replace { .. } => {
                let cur = self.controller.current_preedit();
                if !cur.is_empty() {
                    self.preedit_active = true;
                    actions.push(IbusAction::UpdatePreedit(cur));
                }
                IbusKeyReply {
                    handled: true,
                    actions,
                }
            }
            KeyAction::PassThrough => {
                if !pressed {
                    return IbusKeyReply {
                        handled: false,
                        actions,
                    };
                }
                let cur = self.controller.current_preedit();
                if !cur.is_empty() && cur != prev_preedit {
                    // Track active syllable inside preedit for seamless zero-flicker editing
                    self.preedit_active = true;
                    actions.push(IbusAction::UpdatePreedit(cur));
                    return IbusKeyReply {
                        handled: true,
                        actions,
                    };
                }
                if self.preedit_active && cur.is_empty() {
                    if !prev_preedit.is_empty() {
                        actions.push(IbusAction::CommitText(prev_preedit));
                    }
                    actions.push(IbusAction::HidePreedit);
                    self.preedit_active = false;
                }
                IbusKeyReply {
                    handled: false,
                    actions,
                }
            }
        }
    }
}
