use crate::types::{KeyCode, KeyEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldDecision {
    /// Not the configured hold-toggle key
    NotTriggerKey,
    /// Swallow event while measuring hold duration or after firing toggle
    Swallow,
    /// Hold threshold reached — toggle VI <-> EN now (and keep swallowing original key)
    TriggerToggle,
    /// Short tap released before threshold — replay original key tap cleanly
    ReplayTap(KeyCode),
}

pub struct HoldToggle {
    holding: bool,
    triggered: bool,
    press_start_ms: u64,
    active_key: KeyCode,
}

impl Default for HoldToggle {
    fn default() -> Self {
        Self::new()
    }
}

impl HoldToggle {
    pub fn new() -> Self {
        Self {
            holding: false,
            triggered: false,
            press_start_ms: 0,
            active_key: KeyCode::NumLock,
        }
    }

    pub fn is_holding(&self) -> bool {
        self.holding
    }

    pub fn reset(&mut self) {
        self.holding = false;
        self.triggered = false;
    }

    pub fn on_key_event(&mut self, ev: &KeyEvent, trigger_key: KeyCode, hold_ms: u64) -> HoldDecision {
        if ev.code != trigger_key {
            return HoldDecision::NotTriggerKey;
        }

        if ev.pressed {
            if !self.holding {
                self.holding = true;
                self.triggered = false;
                self.press_start_ms = ev.timestamp_ms;
                self.active_key = trigger_key;
                HoldDecision::Swallow
            } else if !self.triggered && ev.timestamp_ms.saturating_sub(self.press_start_ms) >= hold_ms {
                self.triggered = true;
                HoldDecision::TriggerToggle
            } else {
                HoldDecision::Swallow
            }
        } else {
            if !self.holding {
                return HoldDecision::NotTriggerKey;
            }
            let was_triggered = self.triggered;
            let held_ms = ev.timestamp_ms.saturating_sub(self.press_start_ms);
            self.holding = false;
            self.triggered = false;

            if was_triggered {
                // Already fired toggle while held -> swallow KeyUp so NumLock LED never flips
                HoldDecision::Swallow
            } else if held_ms >= hold_ms {
                // Edge case: key released right after threshold without auto-repeat/timer firing yet
                HoldDecision::TriggerToggle
            } else {
                // Short tap -> replay original key tap!
                HoldDecision::ReplayTap(trigger_key)
            }
        }
    }

    /// Periodic poll (e.g. every 30-50ms while holding) so keys that don't emit OS repeat
    /// (like NumLock on many Windows keyboards) still fire right at `hold_ms`!
    pub fn poll_timer(&mut self, now_ms: u64, hold_ms: u64) -> bool {
        if self.holding && !self.triggered && now_ms.saturating_sub(self.press_start_ms) >= hold_ms {
            self.triggered = true;
            return true;
        }
        false
    }
}
