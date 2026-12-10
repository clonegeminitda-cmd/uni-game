use crate::config::Config;
use crate::types::{ContextSnapshot, KeyEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameGuardState {
    /// Normal Vietnamese typing allowed
    Normal,
    /// Suppressed because both Game signals are active (cursor locked/hidden AND no document caret)
    GamePaused,
    /// Retained for compatibility with status enums
    #[allow(dead_code)]
    InGameChat,
}

/// Pure 2-Signal Game Mode Detector (zero WASD, zero key-hold, zero Enter heuristics).
///
/// Signals evaluated:
///   1. Mouse cursor locked or game-hidden (`cursor_locked || cursor_hidden`, OS hide-while-typing & window drag filtered out)
///   2. Document / text caret (`caret_blinking || text_input_focused`)
///
/// Rule:
///   - Enters `GamePaused` ONLY when BOTH signals agree: `cursor_game && !has_caret` (2/2)
///   - Returns to `Normal` immediately when cursor becomes free (`!cursor_game`) OR a document caret appears (`has_caret`).
pub struct GameDetector {
    state: GameGuardState,
}

impl Default for GameDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl GameDetector {
    pub fn new() -> Self {
        Self {
            state: GameGuardState::Normal,
        }
    }

    pub fn reset(&mut self) {
        self.state = GameGuardState::Normal;
    }

    pub fn on_focus_change(&mut self) {
        self.state = GameGuardState::Normal;
    }

    pub fn evaluate_context(&mut self, _now_ms: u64, ctx: &ContextSnapshot, cfg: &Config) -> GameGuardState {
        if !cfg.game_detection_enabled || ctx.whitelisted_app {
            self.state = GameGuardState::Normal;
            return self.state;
        }

        let cursor_game = cfg.cursor_lock_triggers_game_mode && (ctx.cursor_locked || ctx.cursor_hidden);
        let has_caret = cfg.caret_overrides_game_mode && (ctx.caret_blinking || ctx.text_input_focused);

        self.state = if cursor_game && !has_caret {
            GameGuardState::GamePaused
        } else {
            GameGuardState::Normal
        };
        self.state
    }

    pub fn observe(&mut self, ev: &KeyEvent, ctx: &ContextSnapshot, cfg: &Config) -> GameGuardState {
        self.evaluate_context(ev.timestamp_ms, ctx, cfg)
    }
}
