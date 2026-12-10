//! "Xin Ăn" Donate Popup + Dodging "éo cho" Button + Embedded MP4 Celebration Window (Win7 SP1+ native).

#[cfg(target_os = "windows")]
pub mod imp {
    use crate::tray;
    use crate::win32_ffi::*;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};

    const QR_BMP: &[u8] = include_bytes!("../assets/qr.bmp");
    const MEME_LEFT_BMP: &[u8] = include_bytes!("../assets/meme_left.bmp");
    const MEME_RIGHT_BMP: &[u8] = include_bytes!("../assets/meme_right.bmp");
    const THANKYOU_MP4: &[u8] = include_bytes!("../assets/thankyou.mp4");

    const DONATE_W: i32 = 556;
    const DONATE_H: i32 = 456;
    const VIDEO_WIN_W: i32 = 436;
    const VIDEO_WIN_H: i32 = 758;

    const ID_BTN_EO_CHO: usize = 3001;
    const ID_BTN_DA_BO_THI: usize = 3002;
    const ID_BTN_SKIP_VIDEO: usize = 3003;

    static DONATE_HWND: AtomicUsize = AtomicUsize::new(0);
    static BTN_EO_CHO_HWND: AtomicUsize = AtomicUsize::new(0);
    static BTN_DA_BO_THI_HWND: AtomicUsize = AtomicUsize::new(0);
    static DONATE_FONT: AtomicUsize = AtomicUsize::new(0);
    static DONATE_BOLD_FONT: AtomicUsize = AtomicUsize::new(0);
    static DONATE_DPI: AtomicI32 = AtomicI32::new(96);
    static DODGE_COUNT: AtomicU32 = AtomicU32::new(0);
    static LAST_SPOT: AtomicU32 = AtomicU32::new(0);

    static VIDEO_HWND: AtomicUsize = AtomicUsize::new(0);
    static VIDEO_CHILD_HWND: AtomicUsize = AtomicUsize::new(0);
    static VIDEO_FONT_TITLE: AtomicUsize = AtomicUsize::new(0);
    static VIDEO_FONT_BTN: AtomicUsize = AtomicUsize::new(0);
    static VIDEO_PLAYER_PTR: AtomicUsize = AtomicUsize::new(0);
    static VIDEO_DPI: AtomicI32 = AtomicI32::new(96);

    fn scale_with(px: i32, dpi: i32) -> i32 {
        (px * dpi.max(96) + 48) / 96
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    /// Paint a standout rounded owner-drawn button with bold text.
    pub unsafe fn draw_colored_button(
        dis: &DRAWITEMSTRUCT,
        bg: COLORREF,
        bg_pressed: COLORREF,
        border: COLORREF,
        text_color: COLORREF,
        label: &str,
        font: HGDIOBJ,
    ) {
        let pressed = (dis.itemState & ODS_SELECTED) != 0;
        let fill = if pressed { bg_pressed } else { bg };
        let rc = dis.rcItem;

        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID, 2, border);
        let old_brush = SelectObject(dis.hDC, brush as HGDIOBJ);
        let old_pen = SelectObject(dis.hDC, pen);

        RoundRect(dis.hDC, rc.left, rc.top, rc.right, rc.bottom, 10, 10);

        SelectObject(dis.hDC, old_brush);
        SelectObject(dis.hDC, old_pen);
        DeleteObject(brush as HGDIOBJ);
        DeleteObject(pen);

        let old_font = if !font.is_null() {
            SelectObject(dis.hDC, font)
        } else {
            std::ptr::null_mut()
        };
        SetBkMode(dis.hDC, TRANSPARENT);
        SetTextColor(dis.hDC, text_color);
        let mut trc = rc;
        if pressed {
            trc.left += 1;
            trc.top += 1;
        }
        let w = to_wide(label);
        DrawTextW(
            dis.hDC,
            w.as_ptr(),
            (w.len() - 1) as INT,
            &mut trc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if !old_font.is_null() {
            SelectObject(dis.hDC, old_font);
        }
    }

    unsafe fn paint_bmp(hdc: HDC, bmp: &[u8], x: i32, y: i32, dst_w: i32, dst_h: i32) {
        if bmp.len() < 54 || &bmp[0..2] != b"BM" {
            return;
        }
        let data_off = u32::from_le_bytes([bmp[10], bmp[11], bmp[12], bmp[13]]) as usize;
        if data_off >= bmp.len() {
            return;
        }
        let bmi_ptr = bmp.as_ptr().add(14) as *const BITMAPINFOHEADER;
        let src_w = (*bmi_ptr).biWidth;
        let src_h = (*bmi_ptr).biHeight.abs();
        let bits_ptr = bmp.as_ptr().add(data_off) as *const c_void;

        SetStretchBltMode(hdc, HALFTONE);
        SetBrushOrgEx(hdc, 0, 0, std::ptr::null_mut());
        StretchDIBits(
            hdc,
            x,
            y,
            dst_w,
            dst_h,
            0,
            0,
            src_w,
            src_h,
            bits_ptr,
            bmi_ptr,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }

    unsafe fn current_dpi() -> i32 {
        let dc = GetDC(std::ptr::null_mut());
        if dc.is_null() {
            return 96;
        }
        let d = GetDeviceCaps(dc, LOGPIXELSX);
        ReleaseDC(std::ptr::null_mut(), dc);
        d.max(96)
    }

    pub unsafe fn open_donate_window(owner: HWND) {
        let existing = DONATE_HWND.load(Ordering::Relaxed) as HWND;
        if !existing.is_null() {
            ShowWindow(existing, SW_SHOW);
            SetForegroundWindow(existing);
            return;
        }

        DODGE_COUNT.store(0, Ordering::Relaxed);
        LAST_SPOT.store(0, Ordering::Relaxed);

        let hinst = GetModuleHandleW(std::ptr::null());
        let cls = to_wide("VietIME_DonateWindow_Class");
        let app_ico = LoadImageW(hinst, 1 as *const u16, IMAGE_ICON, 32, 32, LR_SHARED) as HICON;
        let use_ico = if !app_ico.is_null() { app_ico } else { tray::get_v_icon() };
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(donate_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: use_ico,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: cls.as_ptr(),
        };
        RegisterClassW(&wc);

        let dpi = current_dpi();
        DONATE_DPI.store(dpi, Ordering::Relaxed);
        let sc = |px: i32| scale_with(px, dpi);

        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let win_w = sc(DONATE_W);
        let win_h = sc(DONATE_H);

        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            to_wide("Xin Ăn — Ủng hộ VietIME").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE | WS_CLIPCHILDREN,
            (sx - win_w) / 2,
            (sy - win_h) / 2,
            win_w,
            win_h,
            owner,
            std::ptr::null_mut(),
            hinst,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        DONATE_HWND.store(hwnd as usize, Ordering::Relaxed);

        let font_name = to_wide("Segoe UI");
        let f_reg = CreateFontW(-sc(14), 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
        let f_bold = CreateFontW(-sc(16), 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
        DONATE_FONT.store(f_reg as usize, Ordering::Relaxed);
        DONATE_BOLD_FONT.store(f_bold as usize, Ordering::Relaxed);

        let btn_no = CreateWindowExW(
            0,
            to_wide("BUTTON").as_ptr(),
            to_wide("éo cho").as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW | WS_TABSTOP,
            sc(74),
            sc(352),
            sc(118),
            sc(38),
            hwnd,
            ID_BTN_EO_CHO as HMENU,
            hinst,
            std::ptr::null_mut(),
        );
        BTN_EO_CHO_HWND.store(btn_no as usize, Ordering::Relaxed);

        let btn_yes = CreateWindowExW(
            0,
            to_wide("BUTTON").as_ptr(),
            to_wide("ĐÃ BỐ THÍ").as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW | WS_TABSTOP,
            sc(312),
            sc(352),
            sc(162),
            sc(38),
            hwnd,
            ID_BTN_DA_BO_THI as HMENU,
            hinst,
            std::ptr::null_mut(),
        );
        BTN_DA_BO_THI_HWND.store(btn_yes as usize, Ordering::Relaxed);

        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
    }

    unsafe fn dodge_eo_cho_button(hwnd: HWND) {
        let btn = BTN_EO_CHO_HWND.load(Ordering::Relaxed) as HWND;
        if btn.is_null() {
            return;
        }
        let dpi = DONATE_DPI.load(Ordering::Relaxed);
        let sc = |px: i32| scale_with(px, dpi);
        // 5 distinct spots inside the bottom arena (guaranteed never overlapping "ĐÃ BỐ THÍ" at x=312..474, y=352..390)
        const SPOTS: &[(i32, i32)] = &[
            (24, 304),
            (184, 304),
            (384, 304),
            (24, 360),
            (172, 360),
        ];
        let prev = LAST_SPOT.load(Ordering::Relaxed) as usize;
        let tick = (GetTickCount() as usize).wrapping_add(DODGE_COUNT.load(Ordering::Relaxed) as usize * 3 + 1);
        let mut next = tick % SPOTS.len();
        if next == prev {
            next = (prev + 2) % SPOTS.len();
        }
        LAST_SPOT.store(next as u32, Ordering::Relaxed);
        let (nx, ny) = SPOTS[next];
        SetWindowPos(
            btn,
            std::ptr::null_mut(),
            sc(nx),
            sc(ny),
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER,
        );
        InvalidateRect(hwnd, std::ptr::null(), 1);
    }

    unsafe extern "system" fn donate_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);

                let bg = CreateSolidBrush(rgb(255, 250, 240));
                FillRect(hdc, &rc, bg);
                DeleteObject(bg as HGDIOBJ);

                let dpi = DONATE_DPI.load(Ordering::Relaxed);
                let sc = |px: i32| scale_with(px, dpi);

                // Title text
                let f_bold = DONATE_BOLD_FONT.load(Ordering::Relaxed) as HGDIOBJ;
                let old_f = if !f_bold.is_null() {
                    SelectObject(hdc, f_bold)
                } else {
                    std::ptr::null_mut()
                };
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, rgb(216, 67, 21));
                let mut title_rc = RECT {
                    left: sc(12),
                    top: sc(10),
                    right: rc.right - sc(12),
                    bottom: sc(38),
                };
                let title = to_wide("XIN ĂN — QUÉT QR ỦNG HỘ TÁC GIẢ");
                DrawTextW(
                    hdc,
                    title.as_ptr(),
                    (title.len() - 1) as INT,
                    &mut title_rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                if !old_f.is_null() {
                    SelectObject(hdc, old_f);
                }

                // Draw QR in center + 2 ragged dog memes on left & right
                let qr_w = sc(240);
                let qr_h = sc(242);
                let qr_x = (rc.right - qr_w) / 2;
                let qr_y = sc(44);
                paint_bmp(hdc, QR_BMP, qr_x, qr_y, qr_w, qr_h);

                let meme_w = sc(116);
                let meme_h = sc(100);
                let meme_y = qr_y + (qr_h - meme_h) / 2;
                paint_bmp(hdc, MEME_LEFT_BMP, qr_x - meme_w - sc(14), meme_y, meme_w, meme_h);
                paint_bmp(hdc, MEME_RIGHT_BMP, qr_x + qr_w + sc(14), meme_y, meme_w, meme_h);

                EndPaint(hwnd, &ps);
                0
            }
            WM_DRAWITEM => {
                let dis = &*(lp as *const DRAWITEMSTRUCT);
                let f = DONATE_FONT.load(Ordering::Relaxed) as HGDIOBJ;
                match dis.CtlID as usize {
                    ID_BTN_EO_CHO => {
                        draw_colored_button(
                            dis,
                            rgb(100, 116, 139),
                            rgb(71, 85, 105),
                            rgb(51, 65, 85),
                            rgb(255, 255, 255),
                            "éo cho",
                            f,
                        );
                        1
                    }
                    ID_BTN_DA_BO_THI => {
                        draw_colored_button(
                            dis,
                            rgb(16, 185, 129),
                            rgb(5, 150, 105),
                            rgb(4, 120, 87),
                            rgb(255, 255, 255),
                            "ĐÃ BỐ THÍ",
                            f,
                        );
                        1
                    }
                    _ => 0,
                }
            }
            WM_COMMAND => {
                let id = wp & 0xFFFF;
                match id {
                    ID_BTN_EO_CHO => {
                        let c = DODGE_COUNT.fetch_add(1, Ordering::Relaxed);
                        if c < 3 {
                            dodge_eo_cho_button(hwnd);
                        } else {
                            DestroyWindow(hwnd);
                        }
                        0
                    }
                    ID_BTN_DA_BO_THI => {
                        DestroyWindow(hwnd);
                        open_thankyou_video_window();
                        0
                    }
                    _ => DefWindowProcW(hwnd, msg, wp, lp),
                }
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                DONATE_HWND.store(0, Ordering::Relaxed);
                BTN_EO_CHO_HWND.store(0, Ordering::Relaxed);
                BTN_DA_BO_THI_HWND.store(0, Ordering::Relaxed);
                let f1 = DONATE_FONT.swap(0, Ordering::Relaxed) as HGDIOBJ;
                if !f1.is_null() {
                    DeleteObject(f1);
                }
                let f2 = DONATE_BOLD_FONT.swap(0, Ordering::Relaxed) as HGDIOBJ;
                if !f2.is_null() {
                    DeleteObject(f2);
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    // ---- Thank-you Video Window ("CAM ON VI DA DEN" + "Bỏ qua" + native MFPlay MP4) ----

    unsafe fn stop_video_player() {
        let ptr = VIDEO_PLAYER_PTR.swap(0, Ordering::Relaxed) as *mut c_void;
        if !ptr.is_null() {
            let vtbl = *(ptr as *const *const *const c_void);
            let shutdown: unsafe extern "system" fn(*mut c_void) -> i32 =
                std::mem::transmute(*vtbl.add(38));
            let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*vtbl.add(2));
            let _ = shutdown(ptr);
            let _ = release(ptr);
        }
    }

    unsafe fn update_video_player() {
        let ptr = VIDEO_PLAYER_PTR.load(Ordering::Relaxed) as *mut c_void;
        if !ptr.is_null() {
            let vtbl = *(ptr as *const *const *const c_void);
            let update_video: unsafe extern "system" fn(*mut c_void) -> i32 =
                std::mem::transmute(*vtbl.add(32));
            let _ = update_video(ptr);
        }
    }

    unsafe fn start_mfplay(video_hwnd: HWND, mp4_path: &std::path::Path) -> bool {
        let ole32 = LoadLibraryW(to_wide("ole32.dll").as_ptr());
        if !ole32.is_null() {
            let p_co = GetProcAddress(ole32, b"CoInitializeEx\0".as_ptr());
            if !p_co.is_null() {
                let co_init: unsafe extern "system" fn(*mut c_void, DWORD) -> i32 =
                    std::mem::transmute(p_co);
                let _ = co_init(std::ptr::null_mut(), 2); // COINIT_APARTMENTTHREADED
            }
        }
        let mfplay = LoadLibraryW(to_wide("mfplay.dll").as_ptr());
        if mfplay.is_null() {
            return false;
        }
        let p_create = GetProcAddress(mfplay, b"MFPCreateMediaPlayer\0".as_ptr());
        if p_create.is_null() {
            return false;
        }
        type FnMfpCreate = unsafe extern "system" fn(
            *const u16,
            BOOL,
            DWORD,
            *mut c_void,
            HWND,
            *mut *mut c_void,
        ) -> i32;
        let create_player: FnMfpCreate = std::mem::transmute(p_create);
        let mut player: *mut c_void = std::ptr::null_mut();
        let wpath = to_wide(&mp4_path.to_string_lossy());
        let hr = create_player(wpath.as_ptr(), 1, 0, std::ptr::null_mut(), video_hwnd, &mut player);
        if hr >= 0 && !player.is_null() {
            VIDEO_PLAYER_PTR.store(player as usize, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    unsafe fn ensure_temp_mp4() -> Option<std::path::PathBuf> {
        let p = std::env::temp_dir().join("vietime_cam_on_vi_da_den.mp4");
        let needs_write = match std::fs::metadata(&p) {
            Ok(m) => m.len() != THANKYOU_MP4.len() as u64,
            Err(_) => true,
        };
        if needs_write {
            std::fs::write(&p, THANKYOU_MP4).ok()?;
        }
        Some(p)
    }

    pub unsafe fn open_thankyou_video_window() {
        let existing = VIDEO_HWND.load(Ordering::Relaxed) as HWND;
        if !existing.is_null() {
            DestroyWindow(existing);
        }

        let hinst = GetModuleHandleW(std::ptr::null());
        let cls = to_wide("VietIME_ThankYouVideo_Class");
        let app_ico = LoadImageW(hinst, 1 as *const u16, IMAGE_ICON, 32, 32, LR_SHARED) as HICON;
        let use_ico = if !app_ico.is_null() { app_ico } else { tray::get_v_icon() };
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(video_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: use_ico,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: cls.as_ptr(),
        };
        RegisterClassW(&wc);

        let dpi = current_dpi();
        VIDEO_DPI.store(dpi, Ordering::Relaxed);
        let sc = |px: i32| scale_with(px, dpi);

        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        // Clamp to fit cleanly on smaller 768p laptops
        let max_h = (sy - 60).max(500);
        let win_h = sc(VIDEO_WIN_H).min(max_h);
        let win_w = sc(VIDEO_WIN_W);

        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            to_wide("CAM ON VI DA DEN").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE | WS_CLIPCHILDREN,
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
        VIDEO_HWND.store(hwnd as usize, Ordering::Relaxed);

        let font_name = to_wide("Segoe UI");
        let f_title = CreateFontW(-sc(20), 0, 0, 0, 800, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
        let f_btn = CreateFontW(-sc(13), 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
        VIDEO_FONT_TITLE.store(f_title as usize, Ordering::Relaxed);
        VIDEO_FONT_BTN.store(f_btn as usize, Ordering::Relaxed);

        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc);

        let btn_w = sc(86);
        let btn_h = sc(32);
        let header_h = sc(54);

        CreateWindowExW(
            0,
            to_wide("BUTTON").as_ptr(),
            to_wide("Bỏ qua").as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW | WS_TABSTOP,
            rc.right - btn_w - sc(12),
            (header_h - btn_h) / 2,
            btn_w,
            btn_h,
            hwnd,
            ID_BTN_SKIP_VIDEO as HMENU,
            hinst,
            std::ptr::null_mut(),
        );

        let vid_pad = sc(10);
        let vid_hwnd = CreateWindowExW(
            0,
            to_wide("STATIC").as_ptr(),
            to_wide("").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            vid_pad,
            header_h,
            (rc.right - vid_pad * 2).max(120),
            (rc.bottom - header_h - vid_pad).max(160),
            hwnd,
            std::ptr::null_mut(),
            hinst,
            std::ptr::null_mut(),
        );
        VIDEO_CHILD_HWND.store(vid_hwnd as usize, Ordering::Relaxed);

        if let Some(mp4) = ensure_temp_mp4() {
            if !start_mfplay(vid_hwnd, &mp4) {
                // Fallback: open with default OS video player if MFPlay unavailable
                ShellExecuteW(
                    hwnd,
                    to_wide("open").as_ptr(),
                    to_wide(&mp4.to_string_lossy()).as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    SW_SHOW,
                );
            }
        }

        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
    }

    unsafe extern "system" fn video_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);

                let bg = CreateSolidBrush(rgb(12, 16, 28));
                FillRect(hdc, &rc, bg);
                DeleteObject(bg as HGDIOBJ);

                let dpi = VIDEO_DPI.load(Ordering::Relaxed);
                let sc = |px: i32| scale_with(px, dpi);
                let f_title = VIDEO_FONT_TITLE.load(Ordering::Relaxed) as HGDIOBJ;
                let old_f = if !f_title.is_null() {
                    SelectObject(hdc, f_title)
                } else {
                    std::ptr::null_mut()
                };
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, rgb(255, 213, 79));
                let mut trc = RECT {
                    left: sc(14),
                    top: sc(6),
                    right: rc.right - sc(108),
                    bottom: sc(48),
                };
                let text = to_wide("CAM ON VI DA DEN");
                DrawTextW(
                    hdc,
                    text.as_ptr(),
                    (text.len() - 1) as INT,
                    &mut trc,
                    DT_VCENTER | DT_SINGLELINE,
                );
                if !old_f.is_null() {
                    SelectObject(hdc, old_f);
                }

                EndPaint(hwnd, &ps);
                update_video_player();
                0
            }
            WM_DRAWITEM => {
                let dis = &*(lp as *const DRAWITEMSTRUCT);
                if dis.CtlID as usize == ID_BTN_SKIP_VIDEO {
                    let f = VIDEO_FONT_BTN.load(Ordering::Relaxed) as HGDIOBJ;
                    draw_colored_button(
                        dis,
                        rgb(239, 68, 68),
                        rgb(220, 38, 38),
                        rgb(252, 165, 165),
                        rgb(255, 255, 255),
                        "Bỏ qua",
                        f,
                    );
                    1
                } else {
                    0
                }
            }
            WM_COMMAND => {
                if (wp & 0xFFFF) == ID_BTN_SKIP_VIDEO {
                    DestroyWindow(hwnd);
                    0
                } else {
                    DefWindowProcW(hwnd, msg, wp, lp)
                }
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                stop_video_player();
                VIDEO_HWND.store(0, Ordering::Relaxed);
                VIDEO_CHILD_HWND.store(0, Ordering::Relaxed);
                let f1 = VIDEO_FONT_TITLE.swap(0, Ordering::Relaxed) as HGDIOBJ;
                if !f1.is_null() {
                    DeleteObject(f1);
                }
                let f2 = VIDEO_FONT_BTN.swap(0, Ordering::Relaxed) as HGDIOBJ;
                if !f2.is_null() {
                    DeleteObject(f2);
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
