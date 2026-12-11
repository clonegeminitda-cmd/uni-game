pub mod config;
pub mod controller;
pub mod engine;
pub mod game_detector;
pub mod hold_toggle;
pub mod syllable;
pub mod types;
pub mod viet_table;

pub use config::Config;
pub use controller::ImeController;
pub use engine::{EngineDelta, TelexVniEngine};
pub use game_detector::{GameDetector, GameGuardState};
pub use hold_toggle::{HoldDecision, HoldToggle};
pub use types::{
    ContextSnapshot, ControllerOutput, ImeStatus, InputMethod, KeyAction, KeyCode, KeyEvent,
    Modifiers, ToneStyle,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn type_word(input: &str, method: InputMethod, style: ToneStyle) -> String {
        let mut cfg = Config::default();
        cfg.input_method = method;
        cfg.tone_style = style;
        let mut eng = TelexVniEngine::new();
        let mut screen: Vec<char> = Vec::new();
        for ch in input.chars() {
            if ch == ' ' {
                eng.reset();
                screen.push(' ');
                continue;
            }
            let delta = eng.process_char(ch, &cfg);
            for _ in 0..delta.backspaces {
                screen.pop();
            }
            screen.extend(delta.text.chars());
        }
        screen.into_iter().collect()
    }

    fn key_ev(code: KeyCode, pressed: bool, repeat: bool, ts: u64) -> KeyEvent {
        KeyEvent {
            code,
            pressed,
            repeat,
            timestamp_ms: ts,
            modifiers: Modifiers::default(),
        }
    }

    fn type_via_controller(
        ctrl: &mut ImeController,
        keys: &[(KeyCode, u64, u64)], // (code, down_ms, hold_ms)
        ctx: &ContextSnapshot,
    ) -> String {
        let mut screen: Vec<char> = Vec::new();
        for &(code, down_ms, hold_ms) in keys {
            let ev_down = key_ev(code, true, false, down_ms);
            let out = ctrl.handle_key(&ev_down, ctx);
            match out.action {
                KeyAction::PassThrough => {
                    if let Some(c) = code.to_ascii_char(false) {
                        screen.push(c);
                    } else if code == KeyCode::Space {
                        screen.push(' ');
                    }
                }
                KeyAction::Replace { backspaces, text } => {
                    for _ in 0..backspaces {
                        screen.pop();
                    }
                    screen.extend(text.chars());
                }
                KeyAction::Swallow | KeyAction::ReplayTap(_) => {}
            }
            let ev_up = key_ev(code, false, false, down_ms + hold_ms);
            ctrl.handle_key(&ev_up, ctx);
        }
        screen.into_iter().collect()
    }

    #[test]
    fn telex_basic_and_sentences() {
        assert_eq!(type_word("tieengs vieetj", InputMethod::Telex, ToneStyle::Modern), "tiếng việt");
        assert_eq!(type_word("xin chaof thees giowis", InputMethod::Telex, ToneStyle::Modern), "xin chào thế giới");
        assert_eq!(type_word("dduowcj", InputMethod::Telex, ToneStyle::Modern), "được");
        assert_eq!(type_word("thuowng", InputMethod::Telex, ToneStyle::Modern), "thương");
        assert_eq!(type_word("thuongw", InputMethod::Telex, ToneStyle::Modern), "thương");
        assert_eq!(type_word("nguoiwf", InputMethod::Telex, ToneStyle::Modern), "người");
        assert_eq!(type_word("nguwowif", InputMethod::Telex, ToneStyle::Modern), "người");
        assert_eq!(type_word("Vieetj Nam", InputMethod::Telex, ToneStyle::Modern), "Việt Nam");
        assert_eq!(type_word("VIEETJ NAM", InputMethod::Telex, ToneStyle::Modern), "VIỆT NAM");
        assert_eq!(type_word("quaanf", InputMethod::Telex, ToneStyle::Modern), "quần");
        assert_eq!(type_word("giuwx", InputMethod::Telex, ToneStyle::Modern), "giữ");
        assert_eq!(type_word("gif", InputMethod::Telex, ToneStyle::Modern), "gì");
        assert_eq!(type_word("muwa", InputMethod::Telex, ToneStyle::Modern), "mưa");
        assert_eq!(type_word("nawngs", InputMethod::Telex, ToneStyle::Modern), "nắng");
        assert_eq!(type_word("tuwf", InputMethod::Telex, ToneStyle::Modern), "từ");
        // Standalone `w` stays literal `w` (never turns into `ư`), while `uw`/`ow`/`aw` still work
        assert_eq!(type_word("w", InputMethod::Telex, ToneStyle::Modern), "w");
        assert_eq!(type_word("W", InputMethod::Telex, ToneStyle::Modern), "W");
        assert_eq!(type_word("tw", InputMethod::Telex, ToneStyle::Modern), "tw");
        assert_eq!(type_word("uw", InputMethod::Telex, ToneStyle::Modern), "ư");
    }

    #[test]
    fn telex_tone_styles_and_undo() {
        // Modern (kiểu mới): hoà, thuỷ; Traditional (kiểu cũ): hòa, thủy
        assert_eq!(type_word("hoaf", InputMethod::Telex, ToneStyle::Modern), "hoà");
        assert_eq!(type_word("hoaf", InputMethod::Telex, ToneStyle::Traditional), "hòa");
        assert_eq!(type_word("thuyr", InputMethod::Telex, ToneStyle::Modern), "thuỷ");
        assert_eq!(type_word("thuyr", InputMethod::Telex, ToneStyle::Traditional), "thủy");
        // Double-key undo
        assert_eq!(type_word("ass", InputMethod::Telex, ToneStyle::Modern), "as");
        assert_eq!(type_word("aaa", InputMethod::Telex, ToneStyle::Modern), "aa");
        assert_eq!(type_word("ddd", InputMethod::Telex, ToneStyle::Modern), "dd");
        assert_eq!(type_word("uww", InputMethod::Telex, ToneStyle::Modern), "uw");
        assert_eq!(type_word("ww", InputMethod::Telex, ToneStyle::Modern), "ww");
        // Clear tone with z
        assert_eq!(type_word("tieengsz", InputMethod::Telex, ToneStyle::Modern), "tiêng");
    }

    #[test]
    fn vni_complete_tests() {
        assert_eq!(type_word("tie6ng1 vie6t5", InputMethod::Vni, ToneStyle::Modern), "tiếng việt");
        assert_eq!(type_word("d9u7o7c5", InputMethod::Vni, ToneStyle::Modern), "được");
        assert_eq!(type_word("duoc795", InputMethod::Vni, ToneStyle::Modern), "được");
        assert_eq!(type_word("nguoi72", InputMethod::Vni, ToneStyle::Modern), "người");
        assert_eq!(type_word("na8ng1", InputMethod::Vni, ToneStyle::Modern), "nắng");
        assert_eq!(type_word("hoa2", InputMethod::Vni, ToneStyle::Modern), "hoà");
        assert_eq!(type_word("hoa2", InputMethod::Vni, ToneStyle::Traditional), "hòa");
        // VNI undo
        assert_eq!(type_word("a66", InputMethod::Vni, ToneStyle::Modern), "a6");
        assert_eq!(type_word("d99", InputMethod::Vni, ToneStyle::Modern), "d9");
        assert_eq!(type_word("a11", InputMethod::Vni, ToneStyle::Modern), "a1");
        assert_eq!(type_word("tie6ng10", InputMethod::Vni, ToneStyle::Modern), "tiêng");
    }

    #[test]
    fn english_and_gaming_words_restored() {
        assert_eq!(type_word("wasd", InputMethod::Telex, ToneStyle::Modern), "wasd");
        assert_eq!(type_word("window", InputMethod::Telex, ToneStyle::Modern), "window");
        assert_eq!(type_word("class", InputMethod::Telex, ToneStyle::Modern), "class");
        assert_eq!(type_word("struct", InputMethod::Telex, ToneStyle::Modern), "struct");
        assert_eq!(type_word("ctrl", InputMethod::Telex, ToneStyle::Modern), "ctrl");
    }

    #[test]
    fn pure_two_signal_game_mode_without_enter_or_wasd() {
        let mut ctrl = ImeController::new(Config::default());

        // Only no caret (cursor free, e.g. Chrome/Discord) -> stays Vietnamese!
        let browser_ctx = ContextSnapshot {
            cursor_locked: false,
            cursor_hidden: false,
            caret_blinking: false,
            ..Default::default()
        };
        let typed_browser = type_via_controller(
            &mut ctrl,
            &[
                (KeyCode::C, 100, 50),
                (KeyCode::H, 170, 50),
                (KeyCode::A, 240, 50),
                (KeyCode::O, 310, 50),
                (KeyCode::F, 380, 50),
            ],
            &browser_ctx,
        );
        assert_eq!(typed_browser, "chào");
        assert_eq!(ctrl.status(), ImeStatus::Vietnamese);

        // Both signals: cursor locked + no caret -> GamePaused!
        let game_ctx = ContextSnapshot {
            cursor_locked: true,
            caret_blinking: false,
            ..Default::default()
        };
        let typed_game = type_via_controller(
            &mut ctrl,
            &[
                (KeyCode::A, 500, 60),
                (KeyCode::S, 600, 60),
                (KeyCode::W, 700, 60),
                (KeyCode::D, 800, 60),
            ],
            &game_ctx,
        );
        assert_eq!(typed_game, "aswd");
        assert_eq!(ctrl.status(), ImeStatus::GamePaused);

        // Pressing Enter does NOT change Game Mode at all (Enter removed)
        ctrl.handle_key(&key_ev(KeyCode::Enter, true, false, 900), &game_ctx);
        assert_eq!(ctrl.status(), ImeStatus::GamePaused);

        // Cursor becomes free -> returns immediately to Vietnamese!
        assert_eq!(ctrl.on_timer_tick(1000, &browser_ctx), Some(ImeStatus::Vietnamese));
        assert_eq!(ctrl.status(), ImeStatus::Vietnamese);
    }

    #[test]
    fn blinking_caret_keeps_normal_mode_even_when_cursor_locked() {
        let mut ctrl = ImeController::new(Config::default());
        let chat_with_caret_ctx = ContextSnapshot {
            cursor_locked: true,
            caret_blinking: true,
            ..Default::default()
        };
        let typed = type_via_controller(
            &mut ctrl,
            &[
                (KeyCode::C, 100, 50),
                (KeyCode::H, 170, 50),
                (KeyCode::A, 240, 50),
                (KeyCode::O, 310, 50),
                (KeyCode::F, 380, 50),
            ],
            &chat_with_caret_ctx,
        );
        assert_eq!(typed, "chào");
        assert_eq!(ctrl.status(), ImeStatus::Vietnamese);
    }

    #[test]
    fn holding_wasd_or_chords_never_triggers_game_mode() {
        let mut ctrl = ImeController::new(Config::default());
        let normal_ctx = ContextSnapshot::default();
        ctrl.handle_key(&key_ev(KeyCode::W, true, false, 1000), &normal_ctx);
        ctrl.handle_key(&key_ev(KeyCode::D, true, false, 1050), &normal_ctx);
        ctrl.handle_key(&key_ev(KeyCode::W, false, false, 1500), &normal_ctx);
        ctrl.handle_key(&key_ev(KeyCode::D, false, false, 1550), &normal_ctx);
        assert_eq!(ctrl.status(), ImeStatus::Vietnamese);
    }

    #[test]
    fn fast_vietnamese_typing_does_not_false_trigger_game_mode() {
        let mut ctrl = ImeController::new(Config::default());
        let normal_ctx = ContextSnapshot::default();
        // ~100 WPM typing (80ms apart, 55ms key hold): "xin chào việt nam"
        let keys = [
            KeyCode::X, KeyCode::I, KeyCode::N, KeyCode::Space,
            KeyCode::C, KeyCode::H, KeyCode::A, KeyCode::O, KeyCode::F, KeyCode::Space,
            KeyCode::V, KeyCode::I, KeyCode::E, KeyCode::E, KeyCode::T, KeyCode::J,
        ];
        let timed: Vec<(KeyCode, u64, u64)> = keys
            .iter()
            .enumerate()
            .map(|(i, &k)| (k, 1000 + (i as u64) * 80, 55))
            .collect();
        let typed = type_via_controller(&mut ctrl, &timed, &normal_ctx);
        assert_eq!(typed, "xin chào việt");
        assert_eq!(ctrl.status(), ImeStatus::Vietnamese);
    }

    #[test]
    fn hold_numlock_toggles_without_flipping_led_and_tap_replays() {
        let mut ctrl = ImeController::new(Config::default());
        let ctx = ContextSnapshot::default();
        assert_eq!(ctrl.status(), ImeStatus::Vietnamese);

        // Short tap (90ms < 400ms): swallows KeyDown, replays tap on KeyUp, stays Vietnamese
        let d = ctrl.handle_key(&key_ev(KeyCode::NumLock, true, false, 100), &ctx);
        assert_eq!(d.action, KeyAction::Swallow);
        let u = ctrl.handle_key(&key_ev(KeyCode::NumLock, false, false, 190), &ctx);
        assert_eq!(u.action, KeyAction::ReplayTap(KeyCode::NumLock));
        assert_eq!(ctrl.status(), ImeStatus::Vietnamese);

        // Long hold (450ms via timer tick, simulating Windows NumLock without auto-repeat):
        let d2 = ctrl.handle_key(&key_ev(KeyCode::NumLock, true, false, 500), &ctx);
        assert_eq!(d2.action, KeyAction::Swallow);
        assert_eq!(ctrl.on_timer_tick(800, &ctx), None); // 300ms < 400ms
        assert_eq!(ctrl.on_timer_tick(910, &ctx), Some(ImeStatus::English)); // 410ms >= 400ms!
        // Release swallows KeyUp so NumLock LED stays unchanged
        let u2 = ctrl.handle_key(&key_ev(KeyCode::NumLock, false, false, 1000), &ctx);
        assert_eq!(u2.action, KeyAction::Swallow);
        assert_eq!(ctrl.status(), ImeStatus::English);
    }
}
