//! UniKey-style Main Control Panel (Win7 SP1+ native Win32, compact + expandable view).

#[cfg(target_os = "windows")]
pub mod imp {
    use crate::donate_ui;
    use crate::hook;
    use crate::tray;
    use crate::win32_ffi::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use vietime_core::{Config, ImeStatus, InputMethod, KeyCode, ToneStyle};

    const PANEL_W: i32 = 508;
    const PANEL_H_COMPACT: i32 = 232;
    const PANEL_H_EXPANDED: i32 = 386;

    static PANEL_HWND: AtomicUsize = AtomicUsize::new(0);
    static MAIN_HWND_REF: AtomicUsize = AtomicUsize::new(0);
    static UI_FONT: AtomicUsize = AtomicUsize::new(0);
    static PANEL_DPI: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(96);
    static EXPANDED: AtomicBool = AtomicBool::new(false);
    static SYNCING_UI: AtomicBool = AtomicBool::new(false);

    fn scale_px(px: i32) -> i32 {
        let dpi = PANEL_DPI.load(Ordering::Relaxed).max(96);
        (px * dpi + 48) / 96
    }

    static CTRL_CHARSET: AtomicUsize = AtomicUsize::new(0);
    static CTRL_METHOD: AtomicUsize = AtomicUsize::new(0);
    static CTRL_HOLD_KEY: AtomicUsize = AtomicUsize::new(0);
    static CTRL_HOLD_MS: AtomicUsize = AtomicUsize::new(0);
    static CTRL_BTN_EXPAND: AtomicUsize = AtomicUsize::new(0);
    static DONATE_BTN_FONT: AtomicUsize = AtomicUsize::new(0);

    // Expandable panel controls
    static CTRL_GRP_TYPING: AtomicUsize = AtomicUsize::new(0);
    static CTRL_GRP_SYSTEM: AtomicUsize = AtomicUsize::new(0);
    static CTRL_TONE_MODERN: AtomicUsize = AtomicUsize::new(0);
    static CTRL_SPELL: AtomicUsize = AtomicUsize::new(0);
    static CTRL_FREE_TONE: AtomicUsize = AtomicUsize::new(0);
    static CTRL_OMNIBOX: AtomicUsize = AtomicUsize::new(0);
    static CTRL_GAME: AtomicUsize = AtomicUsize::new(0);
    static CTRL_STARTUP: AtomicUsize = AtomicUsize::new(0);
    static CTRL_SHOW_ON_START: AtomicUsize = AtomicUsize::new(0);

    const ID_CB_METHOD: usize = 2001;
    const ID_CB_HOLD_KEY: usize = 2002;
    const ID_ED_HOLD_MS: usize = 2003;
    const ID_BTN_DOTS: usize = 2004;
    const ID_BTN_CLOSE: usize = 2010;
    const ID_BTN_EXIT: usize = 2011;
    const ID_BTN_EXPAND: usize = 2012;
    const ID_BTN_HELP: usize = 2013;
    const ID_BTN_ABOUT: usize = 2014;
    const ID_BTN_DEFAULT: usize = 2015;
    const ID_BTN_XIN_AN: usize = 2016;
    const ID_CHK_TONE_MODERN: usize = 2020;
    const ID_CHK_SPELL: usize = 2021;
    const ID_CHK_FREE_TONE: usize = 2022;
    const ID_CHK_OMNIBOX: usize = 2023;
    const ID_CHK_GAME: usize = 2024;
    const ID_CHK_STARTUP: usize = 2026;
    const ID_CHK_SHOW_ON_START: usize = 2027;

    const HOLD_KEY_CHOICES: &[(KeyCode, &str)] = &[
        (KeyCode::NumLock, "NumLock (Giữ)"),
        (KeyCode::CapsLock, "CapsLock (Giữ)"),
        (KeyCode::ScrollLock, "ScrollLock (Giữ)"),
        (KeyCode::RightCtrl, "Right Ctrl (Giữ)"),
        (KeyCode::LeftCtrl, "Left Ctrl (Giữ)"),
        (KeyCode::RightAlt, "Right Alt (Giữ)"),
        (KeyCode::F8, "F8 (Giữ)"),
        (KeyCode::F9, "F9 (Giữ)"),
        (KeyCode::F10, "F10 (Giữ)"),
        (KeyCode::F11, "F11 (Giữ)"),
        (KeyCode::F12, "F12 (Giữ)"),
    ];

    static mut CFG_PATH_PTR: Option<PathBuf> = None;

    pub unsafe fn open_settings_window(main_hwnd: HWND, cfg: &Config, cfg_path: PathBuf) {
        MAIN_HWND_REF.store(main_hwnd as usize, Ordering::Relaxed);
        CFG_PATH_PTR = Some(cfg_path);

        let existing = PANEL_HWND.load(Ordering::Relaxed) as HWND;
        if !existing.is_null() {
            sync_controls_from_config(cfg);
            ShowWindow(existing, SW_SHOW);
            SetForegroundWindow(existing);
            return;
        }

        let hinst = GetModuleHandleW(std::ptr::null());
        let cls = to_wide("VietIME_MainPanel_Class");
        let app_icon_big = LoadImageW(hinst, 1 as *const u16, IMAGE_ICON, 32, 32, LR_SHARED) as HICON;
        let app_icon_small = LoadImageW(hinst, 1 as *const u16, IMAGE_ICON, 16, 16, LR_SHARED) as HICON;
        let cls_icon = if !app_icon_big.is_null() { app_icon_big } else { tray::get_v_icon() };
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(panel_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: cls_icon,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as HBRUSH,
            lpszMenuName: std::ptr::null(),
            lpszClassName: cls.as_ptr(),
        };
        RegisterClassW(&wc);

        let screen_dc = GetDC(std::ptr::null_mut());
        let dpi = if !screen_dc.is_null() {
            let d = GetDeviceCaps(screen_dc, LOGPIXELSX);
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            if d >= 96 { d } else { 96 }
        } else {
            96
        };
        PANEL_DPI.store(dpi, Ordering::Relaxed);

        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        EXPANDED.store(false, Ordering::Relaxed);

        let win_w = scale_px(PANEL_W);
        let win_h = scale_px(PANEL_H_COMPACT);

        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            to_wide("VietIME 1.0 — Game-Safe").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE,
            (sx - win_w) / 2,
            (sy - win_h) / 2,
            win_w,
            win_h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        PANEL_HWND.store(hwnd as usize, Ordering::Relaxed);

        let ico_s = if !app_icon_small.is_null() { app_icon_small } else { cls_icon };
        if !ico_s.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, ico_s as LPARAM);
        }
        if !cls_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, cls_icon as LPARAM);
        }

        let font_name = to_wide("Segoe UI");
        let font = CreateFontW(-scale_px(13), 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
        let font_use = if font.is_null() {
            GetStockObject(DEFAULT_GUI_FONT)
        } else {
            UI_FONT.store(font as usize, Ordering::Relaxed);
            font as HGDIOBJ
        };

        let add_ctrl = |class: &str, text: &str, style: DWORD, ex: DWORD, x: i32, y: i32, cw: i32, ch: i32, id: usize| -> HWND {
            let c = CreateWindowExW(
                ex,
                to_wide(class).as_ptr(),
                to_wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                scale_px(x), scale_px(y), scale_px(cw), scale_px(ch),
                hwnd,
                id as HMENU,
                hinst,
                std::ptr::null_mut(),
            );
            SendMessageW(c, WM_SETFONT, font_use as WPARAM, 1);
            c
        };

        let lbl_style = SS_LEFTNOWORDWRAP | SS_NOPREFIX;

        // --- Left GroupBox: Điều khiển (UniKey layout) ---
        add_ctrl("BUTTON", "Điều khiển", BS_GROUPBOX, 0, 12, 8, 352, 128, 0);

        add_ctrl("STATIC", "Bảng mã:", lbl_style, 0, 22, 34, 134, 20, 0);
        let cb_charset = add_ctrl("COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 0, 160, 30, 192, 90, 0);
        SendMessageW(cb_charset, CB_ADDSTRING, 0, to_wide("Unicode (dựng sẵn)").as_ptr() as LPARAM);
        SendMessageW(cb_charset, CB_SETCURSEL, 0, 0);
        CTRL_CHARSET.store(cb_charset as usize, Ordering::Relaxed);

        add_ctrl("STATIC", "Kiểu gõ:", lbl_style, 0, 22, 66, 134, 20, 0);
        let cb_method = add_ctrl("COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 0, 160, 62, 158, 100, ID_CB_METHOD);
        SendMessageW(cb_method, CB_ADDSTRING, 0, to_wide("Telex").as_ptr() as LPARAM);
        SendMessageW(cb_method, CB_ADDSTRING, 0, to_wide("VNI").as_ptr() as LPARAM);
        CTRL_METHOD.store(cb_method as usize, Ordering::Relaxed);
        add_ctrl("BUTTON", "...", BS_PUSHBUTTON | WS_TABSTOP, 0, 324, 62, 28, 24, ID_BTN_DOTS);

        add_ctrl("STATIC", "Chuyển Anh<=>Việt:", lbl_style, 0, 22, 98, 136, 20, 0);
        let cb_key = add_ctrl("COMBOBOX", "", CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP, 0, 160, 94, 120, 190, ID_CB_HOLD_KEY);
        for (_, label) in HOLD_KEY_CHOICES {
            SendMessageW(cb_key, CB_ADDSTRING, 0, to_wide(label).as_ptr() as LPARAM);
        }
        CTRL_HOLD_KEY.store(cb_key as usize, Ordering::Relaxed);

        let ed_ms = add_ctrl("EDIT", "", WS_BORDER | WS_TABSTOP | ES_NUMBER, WS_EX_CLIENTEDGE, 285, 94, 42, 24, ID_ED_HOLD_MS);
        CTRL_HOLD_MS.store(ed_ms as usize, Ordering::Relaxed);
        add_ctrl("STATIC", "ms", lbl_style, 0, 331, 98, 22, 20, 0);

        // --- Right Action Buttons (UniKey layout: Đóng / Kết thúc / Mở rộng) ---
        add_ctrl("BUTTON", "✓  Đóng", BS_DEFPUSHBUTTON | WS_TABSTOP, 0, 374, 15, 106, 30, ID_BTN_CLOSE);
        add_ctrl("BUTTON", "✕  Kết thúc", BS_PUSHBUTTON | WS_TABSTOP, 0, 374, 53, 106, 30, ID_BTN_EXIT);
        let btn_exp = add_ctrl("BUTTON", "▼  Mở rộng", BS_PUSHBUTTON | WS_TABSTOP, 0, 374, 91, 106, 30, ID_BTN_EXPAND);
        CTRL_BTN_EXPAND.store(btn_exp as usize, Ordering::Relaxed);

        // --- Bottom Row (Hướng dẫn / Thông tin / Mặc định / Xin Ăn) ---
        add_ctrl("BUTTON", "Hướng dẫn", BS_PUSHBUTTON | WS_TABSTOP, 0, 12, 148, 98, 28, ID_BTN_HELP);
        add_ctrl("BUTTON", "Thông tin", BS_PUSHBUTTON | WS_TABSTOP, 0, 118, 148, 98, 28, ID_BTN_ABOUT);
        add_ctrl("BUTTON", "Mặc định", BS_PUSHBUTTON | WS_TABSTOP, 0, 224, 148, 98, 28, ID_BTN_DEFAULT);
        let bold_font = CreateFontW(-scale_px(13), 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
        DONATE_BTN_FONT.store(bold_font as usize, Ordering::Relaxed);
        add_ctrl("BUTTON", "Xin Ăn", BS_OWNERDRAW | WS_TABSTOP, 0, 332, 148, 148, 28, ID_BTN_XIN_AN);

        // --- Expanded Section (hidden initially until user clicks "Mở rộng") ---
        let add_exp = |class: &str, text: &str, style: DWORD, x: i32, y: i32, cw: i32, ch: i32, id: usize, slot: &AtomicUsize| {
            let c = CreateWindowExW(
                0,
                to_wide(class).as_ptr(),
                to_wide(text).as_ptr(),
                WS_CHILD | style,
                scale_px(x), scale_px(y), scale_px(cw), scale_px(ch),
                hwnd,
                id as HMENU,
                hinst,
                std::ptr::null_mut(),
            );
            SendMessageW(c, WM_SETFONT, font_use as WPARAM, 1);
            slot.store(c as usize, Ordering::Relaxed);
        };

        add_exp("BUTTON", "Tùy chọn gõ", BS_GROUPBOX, 12, 188, 228, 142, 0, &CTRL_GRP_TYPING);
        add_exp("BUTTON", "Đặt dấu kiểu mới (hoà, thuỷ)", BS_AUTOCHECKBOX | WS_TABSTOP, 24, 210, 208, 22, ID_CHK_TONE_MODERN, &CTRL_TONE_MODERN);
        add_exp("BUTTON", "Kiểm tra chính tả tiếng Việt", BS_AUTOCHECKBOX | WS_TABSTOP, 24, 236, 208, 22, ID_CHK_SPELL, &CTRL_SPELL);
        add_exp("BUTTON", "Bỏ dấu tự do (tieengs → tiếng)", BS_AUTOCHECKBOX | WS_TABSTOP, 24, 262, 208, 22, ID_CHK_FREE_TONE, &CTRL_FREE_TONE);
        add_exp("BUTTON", "Fix nuốt chữ Chrome / Edge", BS_AUTOCHECKBOX | WS_TABSTOP, 24, 288, 208, 22, ID_CHK_OMNIBOX, &CTRL_OMNIBOX);

        add_exp("BUTTON", "Hệ thống & Game Mode", BS_GROUPBOX, 250, 188, 230, 142, 0, &CTRL_GRP_SYSTEM);
        add_exp("BUTTON", "Game Mode (Chuột + Dấu nháy)", BS_AUTOCHECKBOX | WS_TABSTOP, 262, 210, 210, 22, ID_CHK_GAME, &CTRL_GAME);
        add_exp("BUTTON", "Khởi động cùng Windows", BS_AUTOCHECKBOX | WS_TABSTOP, 262, 238, 210, 22, ID_CHK_STARTUP, &CTRL_STARTUP);
        add_exp("BUTTON", "Mở hộp thoại này khi bật app", BS_AUTOCHECKBOX | WS_TABSTOP, 262, 266, 210, 22, ID_CHK_SHOW_ON_START, &CTRL_SHOW_ON_START);

        sync_controls_from_config(cfg);
        UpdateWindow(hwnd);
    }

    pub unsafe fn update_status_label(_st: ImeStatus) {
        // Replaced by standout "Xin Ăn" button; status remains visible on the System Tray icon.
    }

    unsafe fn sync_controls_from_config(cfg: &Config) {
        SYNCING_UI.store(true, Ordering::Relaxed);

        SendMessageW(
            CTRL_METHOD.load(Ordering::Relaxed) as HWND,
            CB_SETCURSEL,
            if cfg.input_method == InputMethod::Vni { 1 } else { 0 },
            0,
        );
        let mut sel_key = 0usize;
        for (i, (k, _)) in HOLD_KEY_CHOICES.iter().enumerate() {
            if *k == cfg.toggle_hold_key {
                sel_key = i;
                break;
            }
        }
        SendMessageW(CTRL_HOLD_KEY.load(Ordering::Relaxed) as HWND, CB_SETCURSEL, sel_key, 0);
        SetWindowTextW(
            CTRL_HOLD_MS.load(Ordering::Relaxed) as HWND,
            to_wide(&cfg.toggle_hold_ms.to_string()).as_ptr(),
        );

        let set_chk = |slot: &AtomicUsize, val: bool| {
            SendMessageW(
                slot.load(Ordering::Relaxed) as HWND,
                BM_SETCHECK,
                if val { BST_CHECKED } else { BST_UNCHECKED },
                0,
            );
        };
        set_chk(&CTRL_TONE_MODERN, cfg.tone_style == ToneStyle::Modern);
        set_chk(&CTRL_SPELL, cfg.spell_check);
        set_chk(&CTRL_FREE_TONE, cfg.free_tone_marking);
        set_chk(&CTRL_OMNIBOX, cfg.chromium_omnibox_fix);
        set_chk(&CTRL_GAME, cfg.game_detection_enabled);
        set_chk(&CTRL_STARTUP, tray::is_startup_enabled());
        set_chk(&CTRL_SHOW_ON_START, cfg.show_panel_on_startup);

        let st = hook::imp::with_controller(|c| c.status()).unwrap_or(if cfg.enabled_vietnamese {
            ImeStatus::Vietnamese
        } else {
            ImeStatus::English
        });
        update_status_label(st);

        SYNCING_UI.store(false, Ordering::Relaxed);
    }

    unsafe fn toggle_expand(hwnd: HWND) {
        let now_exp = !EXPANDED.load(Ordering::Relaxed);
        EXPANDED.store(now_exp, Ordering::Relaxed);

        let new_h = scale_px(if now_exp { PANEL_H_EXPANDED } else { PANEL_H_COMPACT });
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, scale_px(PANEL_W), new_h, SWP_NOMOVE | SWP_NOZORDER);

        let btn = CTRL_BTN_EXPAND.load(Ordering::Relaxed) as HWND;
        SetWindowTextW(btn, to_wide(if now_exp { "▲  Thu gọn" } else { "▼  Mở rộng" }).as_ptr());

        let show_cmd = if now_exp { SW_SHOW } else { SW_HIDE };
        for slot in [
            &CTRL_GRP_TYPING, &CTRL_GRP_SYSTEM,
            &CTRL_TONE_MODERN, &CTRL_SPELL, &CTRL_FREE_TONE, &CTRL_OMNIBOX,
            &CTRL_GAME, &CTRL_STARTUP, &CTRL_SHOW_ON_START,
        ] {
            let h = slot.load(Ordering::Relaxed) as HWND;
            if !h.is_null() {
                ShowWindow(h, show_cmd);
            }
        }
    }

    unsafe fn is_checked(slot: &AtomicUsize) -> bool {
        let h = slot.load(Ordering::Relaxed) as HWND;
        !h.is_null() && SendMessageW(h, BM_GETCHECK, 0, 0) as usize == BST_CHECKED
    }

    unsafe fn apply_and_save() {
        if SYNCING_UI.load(Ordering::Relaxed) {
            return;
        }
        let mut cfg = hook::imp::get_config_clone();

        let m_idx = SendMessageW(CTRL_METHOD.load(Ordering::Relaxed) as HWND, CB_GETCURSEL, 0, 0);
        cfg.input_method = if m_idx == 1 { InputMethod::Vni } else { InputMethod::Telex };

        let k_idx = SendMessageW(CTRL_HOLD_KEY.load(Ordering::Relaxed) as HWND, CB_GETCURSEL, 0, 0) as usize;
        if let Some((kc, _)) = HOLD_KEY_CHOICES.get(k_idx) {
            cfg.toggle_hold_key = *kc;
        }

        let mut buf = [0u16; 32];
        let n = GetWindowTextW(CTRL_HOLD_MS.load(Ordering::Relaxed) as HWND, buf.as_mut_ptr(), buf.len() as i32);
        if n > 0 {
            if let Ok(ms) = String::from_utf16_lossy(&buf[..n as usize]).trim().parse::<u64>() {
                cfg.toggle_hold_ms = ms.clamp(150, 2000);
            }
        }

        cfg.tone_style = if is_checked(&CTRL_TONE_MODERN) {
            ToneStyle::Modern
        } else {
            ToneStyle::Traditional
        };
        cfg.spell_check = is_checked(&CTRL_SPELL);
        cfg.free_tone_marking = is_checked(&CTRL_FREE_TONE);
        cfg.chromium_omnibox_fix = is_checked(&CTRL_OMNIBOX);
        cfg.game_detection_enabled = is_checked(&CTRL_GAME);
        cfg.show_osd = false;
        cfg.show_panel_on_startup = is_checked(&CTRL_SHOW_ON_START);

        hook::imp::with_controller(|c| c.set_config(cfg.clone()));
        if let Some(ref p) = CFG_PATH_PTR {
            let _ = cfg.save(p);
        }
    }

    unsafe extern "system" fn panel_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_COMMAND => {
                let id = wp & 0xFFFF;
                let notify = (wp >> 16) & 0xFFFF;

                match id {
                    ID_BTN_CLOSE => {
                        apply_and_save();
                        ShowWindow(hwnd, SW_HIDE);
                        return 0;
                    }
                    ID_BTN_EXIT => {
                        apply_and_save();
                        let main = MAIN_HWND_REF.load(Ordering::Relaxed) as HWND;
                        if !main.is_null() {
                            PostMessageW(main, WM_CLOSE, 0, 0);
                        } else {
                            PostQuitMessage(0);
                        }
                        return 0;
                    }
                    ID_BTN_EXPAND | ID_BTN_DOTS => {
                        toggle_expand(hwnd);
                        return 0;
                    }
                    ID_BTN_HELP => {
                        let help = concat!(
                            "Hướng dẫn nhanh VietIME (Game-Safe):\n\n",
                            "• Chuyển nhanh Tiếng Việt ↔ Tiếng Anh:\n",
                            "  Giữ phím đã chọn (mặc định NumLock ~400ms).\n",
                            "  Nhấn nhanh vẫn dùng NumLock bình thường.\n\n",
                            "• Game Mode tự động (không cần thao tác):\n",
                            "  Tự tạm ngưng gõ Việt khi TRỎ CHUỘT bị khóa/ẩn kiểu game\n",
                            "  và KHÔNG có dấu nháy nhập liệu. Tự mở lại ngay khi mở chuột\n",
                            "  hoặc có dấu nháy gõ chữ.\n\n",
                            "• Bấm 'Đóng' để thu gọn xuống khay hệ thống (System Tray).\n",
                            "  Bấm 'Kết thúc' để thoát hoàn toàn VietIME."
                        );
                        MessageBoxW(hwnd, to_wide(help).as_ptr(), to_wide("Hướng dẫn VietIME").as_ptr(), 0x40);
                        return 0;
                    }
                    ID_BTN_ABOUT => {
                        let rehooks = hook::imp::rehook_count();
                        let about = format!(
                            "VietIME 1.0 (Rust Native — Windows 7 SP1+ / Linux)\n\n\
                             • Kiểu gõ: Telex & VNI, kiểm tra chính tả âm tiết\n\
                             • Bảo vệ Game Mode: Trỏ chuột khóa/ẩn + Dấu nháy tài liệu\n\
                             • Chống tự tắt UniKey: Hook lock-free + Watchdog tự hồi phục\n\
                             • Số lần Watchdog tự hồi phục hook phiên này: {}",
                            rehooks
                        );
                        MessageBoxW(hwnd, to_wide(&about).as_ptr(), to_wide("Thông tin VietIME").as_ptr(), 0x40);
                        return 0;
                    }
                    ID_BTN_DEFAULT => {
                        let def = Config::default();
                        hook::imp::with_controller(|c| c.set_config(def.clone()));
                        if let Some(ref p) = CFG_PATH_PTR {
                            let _ = def.save(p);
                        }
                        sync_controls_from_config(&def);
                        return 0;
                    }
                    ID_BTN_XIN_AN => {
                        donate_ui::imp::open_donate_window(hwnd);
                        return 0;
                    }
                    ID_CHK_STARTUP => {
                        if !SYNCING_UI.load(Ordering::Relaxed) {
                            tray::set_startup(is_checked(&CTRL_STARTUP));
                        }
                        return 0;
                    }
                    ID_CB_METHOD | ID_CB_HOLD_KEY if notify == CBN_SELCHANGE => {
                        apply_and_save();
                        return 0;
                    }
                    ID_ED_HOLD_MS if notify == EN_CHANGE => {
                        apply_and_save();
                        return 0;
                    }
                    ID_CHK_TONE_MODERN
                    | ID_CHK_SPELL
                    | ID_CHK_FREE_TONE
                    | ID_CHK_OMNIBOX
                    | ID_CHK_GAME
                    | ID_CHK_SHOW_ON_START => {
                        apply_and_save();
                        return 0;
                    }
                    _ => {}
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_DRAWITEM => {
                let dis = &*(lp as *const DRAWITEMSTRUCT);
                if dis.CtlID as usize == ID_BTN_XIN_AN {
                    let f = DONATE_BTN_FONT.load(Ordering::Relaxed) as HGDIOBJ;
                    donate_ui::imp::draw_colored_button(
                        dis,
                        donate_ui::imp::rgb(255, 87, 34),
                        donate_ui::imp::rgb(216, 67, 21),
                        donate_ui::imp::rgb(255, 213, 79),
                        donate_ui::imp::rgb(255, 255, 255),
                        "Xin Ăn",
                        f,
                    );
                    1
                } else {
                    0
                }
            }
            // Clicking window 'X' hides to System Tray just like UniKey (does NOT exit app!)
            WM_CLOSE => {
                apply_and_save();
                ShowWindow(hwnd, SW_HIDE);
                0
            }
            WM_DESTROY => {
                PANEL_HWND.store(0, Ordering::Relaxed);
                let f = UI_FONT.swap(0, Ordering::Relaxed) as HGDIOBJ;
                if !f.is_null() {
                    DeleteObject(f);
                }
                let fb = DONATE_BTN_FONT.swap(0, Ordering::Relaxed) as HGDIOBJ;
                if !fb.is_null() {
                    DeleteObject(fb);
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
