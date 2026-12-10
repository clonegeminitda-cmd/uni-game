use crate::config::Config;
use crate::engine::TelexVniEngine;
use crate::game_detector::{GameDetector, GameGuardState};
use crate::hold_toggle::{HoldDecision, HoldToggle};
use crate::types::{
    ContextSnapshot, ControllerOutput, ImeStatus, InputMethod, KeyAction, KeyCode, KeyEvent,
};

pub struct ImeController {
    config: Config,
    engine: TelexVniEngine,
    game_detector: GameDetector,
    hold_toggle: HoldToggle,
    last_status: ImeStatus,
}

impl ImeController {
    pub fn new(config: Config) -> Self {
        let initial = if config.enabled_vietnamese {
            ImeStatus::Vietnamese
        } else {
            ImeStatus::English
        };
        Self {
            config,
            engine: TelexVniEngine::new(),
            game_detector: GameDetector::new(),
            hold_toggle: HoldToggle::new(),
            last_status: initial,
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut Config {
        &mut self.config
    }

    pub fn set_config(&mut self, cfg: Config) {
        self.config = cfg;
        self.engine.reset();
        self.hold_toggle.reset();
    }

    pub fn toggle_vietnamese(&mut self) -> ImeStatus {
        self.config.enabled_vietnamese = !self.config.enabled_vietnamese;
        self.engine.reset();
        let status = if self.config.enabled_vietnamese {
            ImeStatus::Vietnamese
        } else {
            ImeStatus::English
        };
        self.last_status = status;
        status
    }

    pub fn set_vietnamese(&mut self, enabled: bool) -> ImeStatus {
        self.config.enabled_vietnamese = enabled;
        self.engine.reset();
        let status = if enabled {
            ImeStatus::Vietnamese
        } else {
            ImeStatus::English
        };
        self.last_status = status;
        status
    }

    pub fn status(&self) -> ImeStatus {
        self.last_status
    }

    pub fn current_preedit(&self) -> String {
        self.engine.current_word()
    }

    pub fn is_holding_toggle_key(&self) -> bool {
        self.hold_toggle.is_holding()
    }

    pub fn reset_word(&mut self) {
        self.engine.reset();
    }

    pub fn on_mouse_click(&mut self) {
        self.engine.reset();
    }

    pub fn on_focus_change(&mut self) {
        self.engine.reset();
        self.game_detector.on_focus_change();
    }

    /// Periodic tick (every ~35ms):
    /// 1) Polls Hold-to-Toggle (NumLock without repeat).
    /// 2) Evaluates the 2-of-3 quorum against latest OS cursor/caret context.
    pub fn on_timer_tick(&mut self, now_ms: u64, ctx: &ContextSnapshot) -> Option<ImeStatus> {
        if self.hold_toggle.poll_timer(now_ms, self.config.toggle_hold_ms) {
            return Some(self.toggle_vietnamese());
        }
        let guard_state = self.game_detector.evaluate_context(now_ms, ctx, &self.config);
        let effective = if !self.config.enabled_vietnamese {
            ImeStatus::English
        } else {
            match guard_state {
                GameGuardState::Normal => ImeStatus::Vietnamese,
                GameGuardState::GamePaused => ImeStatus::GamePaused,
                GameGuardState::InGameChat => ImeStatus::InGameChat,
            }
        };
        if effective != self.last_status {
            if effective == ImeStatus::GamePaused {
                self.engine.reset();
            }
            self.last_status = effective;
            return Some(effective);
        }
        None
    }

    pub fn handle_key(&mut self, ev: &KeyEvent, ctx: &ContextSnapshot) -> ControllerOutput {
        // 1. Hold-to-Toggle key (default NumLock) has highest priority
        match self
            .hold_toggle
            .on_key_event(ev, self.config.toggle_hold_key, self.config.toggle_hold_ms)
        {
            HoldDecision::Swallow => return ControllerOutput::swallow(),
            HoldDecision::TriggerToggle => {
                let st = self.toggle_vietnamese();
                return ControllerOutput {
                    action: KeyAction::Swallow,
                    status_changed: Some(st),
                    preedit: Some(String::new()),
                };
            }
            HoldDecision::ReplayTap(code) => {
                return ControllerOutput {
                    action: KeyAction::ReplayTap(code),
                    status_changed: None,
                    preedit: None,
                };
            }
            HoldDecision::NotTriggerKey => {}
        }

        // 2. Update Game / Cursor-Lock / Caret / Chat Mode guard
        let guard_state = self.game_detector.observe(ev, ctx, &self.config);
        let new_status = if !self.config.enabled_vietnamese {
            ImeStatus::English
        } else {
            match guard_state {
                GameGuardState::Normal => ImeStatus::Vietnamese,
                GameGuardState::GamePaused => ImeStatus::GamePaused,
                GameGuardState::InGameChat => ImeStatus::InGameChat,
            }
        };
        let status_changed = if new_status != self.last_status {
            self.last_status = new_status;
            Some(new_status)
        } else {
            None
        };

        // Ignore KeyUp events for typing
        if !ev.pressed {
            return ControllerOutput {
                action: KeyAction::PassThrough,
                status_changed,
                preedit: None,
            };
        }

        // If English or GamePaused -> flush buffer & pass key untouched
        if !self.config.enabled_vietnamese || guard_state == GameGuardState::GamePaused {
            self.engine.reset();
            return ControllerOutput {
                action: KeyAction::PassThrough,
                status_changed,
                preedit: None,
            };
        }

        // Modifier keys alone (Shift, CapsLock, etc. — including Shift key auto-repeat while held!)
        // MUST NEVER reset the current word buffer!
        if matches!(
            ev.code,
            KeyCode::LeftShift
                | KeyCode::RightShift
                | KeyCode::CapsLock
                | KeyCode::LeftCtrl
                | KeyCode::RightCtrl
                | KeyCode::LeftAlt
                | KeyCode::RightAlt
        ) {
            return ControllerOutput {
                action: KeyAction::PassThrough,
                status_changed,
                preedit: None,
            };
        }

        // Shortcuts (Ctrl+C, Alt+Tab, Win+...) reset word and pass through
        if ev.modifiers.has_shortcut_mod() {
            self.engine.reset();
            return ControllerOutput {
                action: KeyAction::PassThrough,
                status_changed,
                preedit: None,
            };
        }

        // Backspace updates internal buffer and passes through to OS
        if ev.code == KeyCode::Backspace {
            self.engine.on_backspace();
            return ControllerOutput {
                action: KeyAction::PassThrough,
                status_changed,
                preedit: Some(self.engine.current_word()),
            };
        }

        // Word boundaries reset buffer and pass through
        if ev.code.is_word_boundary() {
            self.engine.reset();
            return ControllerOutput {
                action: KeyAction::PassThrough,
                status_changed,
                preedit: Some(String::new()),
            };
        }

        // Determine if key participates in Telex or VNI typing
        let relevant = ev.code.is_alpha()
            || (self.config.input_method == InputMethod::Vni && ev.code.is_digit() && !ev.modifiers.shift)
            || (self.config.input_method == InputMethod::Telex
                && matches!(ev.code, KeyCode::LeftBracket | KeyCode::RightBracket));

        if !relevant {
            self.engine.reset();
            return ControllerOutput {
                action: KeyAction::PassThrough,
                status_changed,
                preedit: Some(String::new()),
            };
        }

        let upper = ev.modifiers.effective_uppercase();
        let ch = match ev.code.to_ascii_char(upper) {
            Some(c) => c,
            None => {
                self.engine.reset();
                return ControllerOutput {
                    action: KeyAction::PassThrough,
                    status_changed,
                    preedit: None,
                };
            }
        };

        let delta = self.engine.process_char(ch, &self.config);
        let preedit = Some(self.engine.current_word());

        // If no backspaces and output is literally the original ASCII char, pass through natively!
        if delta.backspaces == 0 && delta.text.len() == 1 && delta.text.chars().next() == Some(ch) {
            return ControllerOutput {
                action: KeyAction::PassThrough,
                status_changed,
                preedit,
            };
        }

        ControllerOutput {
            action: KeyAction::Replace {
                backspaces: delta.backspaces,
                text: delta.text,
            },
            status_changed,
            preedit,
        }
    }
}
