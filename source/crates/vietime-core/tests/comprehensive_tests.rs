use vietime_core::{
    Config, ContextSnapshot, ImeController, ImeStatus, InputMethod, KeyAction, KeyCode, KeyEvent,
    Modifiers, TelexVniEngine, ToneStyle,
};

fn eval_seq(input: &str, method: InputMethod, style: ToneStyle) -> String {
    let mut cfg = Config::default();
    cfg.input_method = method;
    cfg.tone_style = style;
    let mut eng = TelexVniEngine::new();
    let mut out: Vec<char> = Vec::new();
    for ch in input.chars() {
        if ch == ' ' {
            eng.reset();
            out.push(' ');
            continue;
        }
        if ch == '\x08' {
            eng.on_backspace();
            out.pop();
            continue;
        }
        let d = eng.process_char(ch, &cfg);
        for _ in 0..d.backspaces {
            out.pop();
        }
        out.extend(d.text.chars());
    }
    out.into_iter().collect()
}

fn ev(code: KeyCode, pressed: bool, repeat: bool, ts: u64) -> KeyEvent {
    KeyEvent {
        code,
        pressed,
        repeat,
        timestamp_ms: ts,
        modifiers: Modifiers::default(),
    }
}

#[test]
fn telex_qu_gi_triphthongs_and_backspaces() {
    assert_eq!(eval_seq("quas queefn quys quaanf", InputMethod::Telex, ToneStyle::Modern), "quá quền quý quần");
    assert_eq!(eval_seq("gias gieets gieengs giuwx gif", InputMethod::Telex, ToneStyle::Modern), "giá giết giếng giữ gì");
    assert_eq!(eval_seq("khuya tuyeenr cuoois nguowif hieeur ruowuj", InputMethod::Telex, ToneStyle::Modern), "khuya tuyển cuối người hiểu rượu");
    assert_eq!(eval_seq("khoer hoaj thuyr", InputMethod::Telex, ToneStyle::Modern), "khoẻ hoạ thuỷ");
    assert_eq!(eval_seq("khoer hoaj thuyr", InputMethod::Telex, ToneStyle::Traditional), "khỏe họa thủy");
    // Mid-word backspace correction: type "tieens" -> "tiến", backspace -> "tiế", backspace -> "ti", then "eengs" -> "tiếng"
    assert_eq!(eval_seq("tieengs\x08\x08ng", InputMethod::Telex, ToneStyle::Modern), "tiếng");
    // Bracket shortcuts `[` -> ư, `]` -> ơ
    assert_eq!(eval_seq("t[f c]m", InputMethod::Telex, ToneStyle::Modern), "từ cơm");
}

#[test]
fn unikey_diacritic_placement_uu_uo_and_slang() {
    // `uu` + `w` / `7` MUST horn FIRST `u` (lưu, cứu, lựu, hưu, mưu, sưu) — NEVER `luư`!
    assert_eq!(eval_seq("luuw luwu cuuws luuwj huuw muuw suuw", InputMethod::Telex, ToneStyle::Modern), "lưu lưu cứu lựu hưu mưu sưu");
    assert_eq!(eval_seq("luu7 cuu71 luu75", InputMethod::Vni, ToneStyle::Modern), "lưu cứu lựu");

    // UniKey `uơ` (open) vs `ươ` (closed/3-vowel)
    assert_eq!(eval_seq("huow thuowr quow", InputMethod::Telex, ToneStyle::Modern), "huơ thuở quơ");
    assert_eq!(eval_seq("thuowng thuongw nguowif nguoiwf dduowcj ruowuj muowif", InputMethod::Telex, ToneStyle::Modern), "thương thương người người được rượu mười");
    assert_eq!(eval_seq("huo7 thuo73 duoc795 nguoi72", InputMethod::Vni, ToneStyle::Modern), "huơ thuở được người");

    // Vietnamese slang & expressive trailing elongation (`zị`, `zịiii`, `dzị`, `trờiiii`, `điiii`, `quáaaa`)
    assert_eq!(eval_seq("zij zijiii zaayj zui zuwx zoo", InputMethod::Telex, ToneStyle::Modern), "zị zịiii zậy zui zữ zô");
    assert_eq!(eval_seq("dzij dzaayj jif", InputMethod::Telex, ToneStyle::Modern), "dzị dzậy jì");
    assert_eq!(eval_seq("trowifiii ddiiii vaixiii quasaaaa", InputMethod::Telex, ToneStyle::Modern), "trờiiii điiii vãiiii quáaaa");
    assert_eq!(eval_seq("zi5 zi5iii", InputMethod::Vni, ToneStyle::Modern), "zị zịiii");

    // Common English words stay protected when spell_check = true
    assert_eq!(eval_seq("for good book window wasd class", InputMethod::Telex, ToneStyle::Modern), "for good book window wasd class");

    // With spell_check = false, even freer slang like `fải`, `fở` works!
    let mut cfg = Config::default();
    cfg.spell_check = false;
    let mut eng = TelexVniEngine::new();
    let mut out = Vec::new();
    for ch in "fair fowr".chars() {
        if ch == ' ' {
            eng.reset();
            out.push(' ');
            continue;
        }
        let d = eng.process_char(ch, &cfg);
        for _ in 0..d.backspaces { out.pop(); }
        out.extend(d.text.chars());
    }
    let slang_free: String = out.into_iter().collect();
    assert_eq!(slang_free, "fải fở");
}

#[test]
fn shift_auto_repeat_and_midword_backspace_never_drop_tones() {
    // Regression 1: Holding Shift (which emits OS WM_KEYDOWN repeats mid-word) while typing "VIỆT"
    let mut ctrl = ImeController::new(Config::default());
    let ctx = ContextSnapshot::default();
    let shift_mods = Modifiers { shift: true, ..Default::default() };

    let mut screen: Vec<char> = Vec::new();
    let mut send = |code: KeyCode, pressed: bool, mods: Modifiers, ts: u64| {
        let out = ctrl.handle_key(
            &KeyEvent { code, pressed, repeat: false, timestamp_ms: ts, modifiers: mods },
            &ctx,
        );
        match out.action {
            KeyAction::PassThrough if pressed => {
                if let Some(c) = code.to_ascii_char(mods.effective_uppercase()) {
                    screen.push(c);
                }
            }
            KeyAction::Replace { backspaces, text } => {
                for _ in 0..backspaces { screen.pop(); }
                screen.extend(text.chars());
            }
            _ => {}
        }
    };

    // Simulate holding LeftShift with multiple OS key-repeat events interspersed!
    send(KeyCode::LeftShift, true, shift_mods, 100);
    send(KeyCode::V, true, shift_mods, 120);
    send(KeyCode::LeftShift, true, shift_mods, 150); // OS Shift repeat!
    send(KeyCode::I, true, shift_mods, 180);
    send(KeyCode::E, true, shift_mods, 220);
    send(KeyCode::LeftShift, true, shift_mods, 250); // OS Shift repeat!
    send(KeyCode::E, true, shift_mods, 280);
    send(KeyCode::T, true, shift_mods, 320);
    send(KeyCode::LeftShift, true, shift_mods, 350); // OS Shift repeat!
    send(KeyCode::J, true, shift_mods, 380);
    send(KeyCode::LeftShift, false, Modifiers::default(), 420);

    let result: String = screen.into_iter().collect();
    assert_eq!(result, "VIỆT");

    // Regression 2: Backspace after a typo (`trog` -> BS -> `ngj`, `khog` -> BS -> `ngo`, `duok` -> BS -> `cwjd`)
    assert_eq!(eval_seq("trog\x08ngj", InputMethod::Telex, ToneStyle::Modern), "trọng");
    assert_eq!(eval_seq("khog\x08ngo", InputMethod::Telex, ToneStyle::Modern), "không");
    assert_eq!(eval_seq("duok\x08cwjd", InputMethod::Telex, ToneStyle::Modern), "được");
}

#[test]
fn wide_vietnamese_vocabulary_stress_test() {
    let cases = [
        ("nghieeng", "nghiêng"),
        ("nghiax", "nghĩa"),
        ("chuyeenj", "chuyện"),
        ("khuyeen", "khuyên"),
        ("khuaya", "khuây"),
        ("khuayas", "khuấy"),
        ("ngowj", "ngợ"),
        ("ngoeoj", "ngoẹo"),
        ("khuyr", "khuỷ"),
        ("khuyur", "khuỷu"),
        ("hoacwj", "hoặc"),
        ("xoanws", "xoắn"),
        ("tuanaf", "tuần"),
        ("quaanf", "quần"),
        ("quyeenf", "quyền"),
        ("quys", "quý"),
        ("gieengs", "giếng"),
        ("giuowngf", "giường"),
        ("giuwax", "giữa"),
        ("giaf", "già"),
        ("gias", "giá"),
        ("luuw", "lưu"),
        ("cuuws", "cứu"),
        ("luuwj", "lựu"),
        ("thuowr", "thuở"),
        ("huow", "huơ"),
        ("nguowif", "người"),
        ("ruowuj", "rượu"),
        ("muoois", "muối"),
        ("cuoois", "cuối"),
        ("buooir", "buổi"),
        ("nuowcs", "nước"),
        ("luowts", "lướt"),
        ("thuyeenf", "thuyền"),
        ("nguyeexn", "nguyễn"),
        ("phuowng", "phương"),
        ("troiws", "trới"),
        ("trowif", "trời"),
        // `ua` + `w` MUST horn `u` -> `ư` (sửa, chữa, mưa, ngựa, cửa, bữa, giữa), while `quăn`/`hoặc`/`xoắn` still get `ă`
        ("suawr", "sửa"),
        ("suwar", "sửa"),
        ("suarw", "sửa"),
        ("chuawx", "chữa"),
        ("chuwax", "chữa"),
        ("chuaxw", "chữa"),
        ("muaw", "mưa"),
        ("nguawj", "ngựa"),
        ("cuawr", "cửa"),
        ("buawx", "bữa"),
        ("giuawx", "giữa"),
        ("quawn", "quăn"),
        ("quanw", "quăn"),
    ];
    for (input, expected) in cases {
        assert_eq!(
            eval_seq(input, InputMethod::Telex, ToneStyle::Modern),
            expected,
            "Failed Telex input: {}",
            input
        );
    }
}

#[test]
fn config_json_roundtrip_preserves_all_fields() {
    let mut cfg = Config::default();
    cfg.input_method = InputMethod::Vni;
    cfg.tone_style = ToneStyle::Traditional;
    cfg.toggle_hold_key = KeyCode::RightCtrl;
    cfg.toggle_hold_ms = 650;
    cfg.cursor_lock_triggers_game_mode = true;
    cfg.caret_overrides_game_mode = true;
    cfg.enter_opens_game_chat = true;
    cfg.game_hold_threshold_ms = 300;
    cfg.game_process_blacklist.push("mygame.exe".into());

    let json = cfg.to_json_pretty();
    let parsed = Config::from_json_str(&json);
    assert_eq!(parsed, cfg);
}

#[test]
fn wasd_typing_never_false_triggers_game_mode_without_cursor_lock() {
    let mut ctrl = ImeController::new(Config::default());
    let ctx = ContextSnapshot::default();
    let seq = [
        KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D,
        KeyCode::W, KeyCode::D, KeyCode::A, KeyCode::S,
    ];
    for (i, &k) in seq.iter().enumerate() {
        let ts = 100 + (i as u64) * 110;
        ctrl.handle_key(&ev(k, true, false, ts), &ctx);
        ctrl.handle_key(&ev(k, false, false, ts + 50), &ctx);
    }
    // Without >= 2/3 signals (cursor lock + no caret), normal typing stays Vietnamese!
    assert_eq!(ctrl.status(), ImeStatus::Vietnamese);
}

#[test]
fn custom_hold_toggle_key_capslock_and_f9() {
    let mut cfg = Config::default();
    cfg.toggle_hold_key = KeyCode::CapsLock;
    cfg.toggle_hold_ms = 300;
    let mut ctrl = ImeController::new(cfg);
    let ctx = ContextSnapshot::default();

    // Short tap CapsLock (100ms) -> replays tap, stays Vietnamese
    assert_eq!(ctrl.handle_key(&ev(KeyCode::CapsLock, true, false, 100), &ctx).action, KeyAction::Swallow);
    assert_eq!(ctrl.handle_key(&ev(KeyCode::CapsLock, false, false, 200), &ctx).action, KeyAction::ReplayTap(KeyCode::CapsLock));
    assert_eq!(ctrl.status(), ImeStatus::Vietnamese);

    // Hold CapsLock (350ms) -> toggles English, swallows release
    assert_eq!(ctrl.handle_key(&ev(KeyCode::CapsLock, true, false, 500), &ctx).action, KeyAction::Swallow);
    assert_eq!(ctrl.on_timer_tick(850, &ctx), Some(ImeStatus::English));
    assert_eq!(ctrl.handle_key(&ev(KeyCode::CapsLock, false, false, 900), &ctx).action, KeyAction::Swallow);
    assert_eq!(ctrl.status(), ImeStatus::English);
}

#[test]
fn whitelist_overrides_cursor_lock_and_caret_overrides_blacklist() {
    let mut ctrl = ImeController::new(Config::default());

    let whitelisted = ContextSnapshot {
        cursor_locked: true,
        whitelisted_app: true,
        ..Default::default()
    };
    let out = ctrl.handle_key(&ev(KeyCode::A, true, false, 100), &whitelisted);
    assert_eq!(ctrl.status(), ImeStatus::Vietnamese);
    assert_eq!(out.action, KeyAction::PassThrough);

    let blacklisted_with_caret = ContextSnapshot {
        blacklisted_app: true,
        caret_blinking: true,
        ..Default::default()
    };
    ctrl.handle_key(&ev(KeyCode::A, true, false, 200), &blacklisted_with_caret);
    assert_eq!(ctrl.status(), ImeStatus::Vietnamese);
}
