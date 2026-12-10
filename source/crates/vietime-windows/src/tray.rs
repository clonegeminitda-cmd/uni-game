//! System Tray Icon (dynamic GDI icons V/E/G/C), Context Menu, Startup Registry, and Non-Focus-Stealing OSD Toast.

#[cfg(target_os = "windows")]
use crate::win32_ffi::*;
use vietime_core::ImeStatus;

pub const WM_TRAY_CALLBACK: u32 = 0x8001; // WM_APP + 1
pub const IDM_TOGGLE_VI: usize = 1001;
pub const IDM_METHOD_TELEX: usize = 1002;
pub const IDM_METHOD_VNI: usize = 1003;
pub const IDM_TONE_MODERN: usize = 1004;
pub const IDM_TONE_TRAD: usize = 1005;
pub const IDM_TOGGLE_GAME: usize = 1006;
pub const IDM_SETTINGS: usize = 1007;
pub const IDM_REHOOK: usize = 1008;
pub const IDM_STARTUP: usize = 1009;
pub const IDM_OPEN_CONFIG: usize = 1010;
pub const IDM_EXIT: usize = 1011;

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use vietime_core::{Config, InputMethod, ToneStyle};

    static TRAY_HWND: AtomicUsize = AtomicUsize::new(0);
    static OSD_HWND: AtomicUsize = AtomicUsize::new(0);
    static ICON_V: AtomicUsize = AtomicUsize::new(0);
    static ICON_E: AtomicUsize = AtomicUsize::new(0);
    static ICON_G: AtomicUsize = AtomicUsize::new(0);
    static ICON_C: AtomicUsize = AtomicUsize::new(0);
    static OSD_STATUS: AtomicUsize = AtomicUsize::new(0);

    pub const TIMER_OSD_HIDE: usize = 3;

    fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    unsafe fn create_letter_icon(letter: &str, bg: COLORREF) -> HICON {
        let screen_dc = GetDC(std::ptr::null_mut());
        let mem_dc = CreateCompatibleDC(screen_dc);
        let color_bmp = CreateCompatibleBitmap(screen_dc, 16, 16);
        let old_bmp = SelectObject(mem_dc, color_bmp);

        let brush = CreateSolidBrush(bg);
        let mut rc = RECT { left: 0, top: 0, right: 16, bottom: 16 };
        FillRect(mem_dc, &rc, brush);
        DeleteObject(brush);

        let font_name = to_wide("Segoe UI");
        let font = CreateFontW(
            -13, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr(),
        );
        let old_font = SelectObject(mem_dc, font);
        SetBkMode(mem_dc, TRANSPARENT);
        SetTextColor(mem_dc, rgb(255, 255, 255));
        let txt = to_wide(letter);
        DrawTextW(mem_dc, txt.as_ptr(), (txt.len() - 1) as INT, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        SelectObject(mem_dc, old_font);
        DeleteObject(font);
        SelectObject(mem_dc, old_bmp);

        let mask_bits = [0u8; 32]; // all opaque
        let mask_bmp = CreateBitmap(16, 16, 1, 1, mask_bits.as_ptr() as *const _);

        let info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&info);

        DeleteObject(mask_bmp);
        DeleteObject(color_bmp);
        DeleteDC(mem_dc);
        ReleaseDC(std::ptr::null_mut(), screen_dc);
        icon
    }

    fn icon_for_status(st: ImeStatus) -> HICON {
        let raw = match st {
            ImeStatus::Vietnamese => ICON_V.load(Ordering::Relaxed),
            ImeStatus::English => ICON_E.load(Ordering::Relaxed),
            ImeStatus::GamePaused => ICON_G.load(Ordering::Relaxed),
            ImeStatus::InGameChat => ICON_C.load(Ordering::Relaxed),
        };
        raw as HICON
    }

    fn tip_for_status(st: ImeStatus) -> &'static str {
        match st {
            ImeStatus::Vietnamese => "VietIME — Tiếng Việt (VI)",
            ImeStatus::English => "VietIME — English (EN)",
            ImeStatus::GamePaused => "VietIME — Game Mode (Tạm ngưng gõ Việt)",
            ImeStatus::InGameChat => "VietIME — Chat trong Game (VI)",
        }
    }

    pub fn get_v_icon() -> HICON {
        ICON_V.load(Ordering::Relaxed) as HICON
    }

    pub unsafe fn init_tray(hwnd: HWND, initial: ImeStatus) {
        TRAY_HWND.store(hwnd as usize, Ordering::Relaxed);
        ICON_V.store(create_letter_icon("V", rgb(210, 38, 48)) as usize, Ordering::Relaxed);
        ICON_E.store(create_letter_icon("E", rgb(36, 107, 210)) as usize, Ordering::Relaxed);
        ICON_G.store(create_letter_icon("G", rgb(217, 130, 24)) as usize, Ordering::Relaxed);
        ICON_C.store(create_letter_icon("C", rgb(34, 154, 82)) as usize, Ordering::Relaxed);

        let mut nid = make_nid(hwnd, initial);
        Shell_NotifyIconW(NIM_ADD, &mut nid);
    }

    unsafe fn make_nid(hwnd: HWND, st: ImeStatus) -> NOTIFYICONDATAW {
        let mut tip = [0u16; 128];
        let wide = to_wide(tip_for_status(st));
        let n = wide.len().min(127);
        tip[..n].copy_from_slice(&wide[..n]);
        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as DWORD,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: icon_for_status(st),
            szTip: tip,
        }
    }

    pub fn update_tray_status(st: ImeStatus) {
        let hwnd = TRAY_HWND.load(Ordering::Relaxed) as HWND;
        if hwnd.is_null() {
            return;
        }
        unsafe {
            let mut nid = make_nid(hwnd, st);
            Shell_NotifyIconW(NIM_MODIFY, &mut nid);
        }
    }

    pub unsafe fn destroy_tray() {
        let hwnd = TRAY_HWND.swap(0, Ordering::Relaxed) as HWND;
        if !hwnd.is_null() {
            let mut nid = make_nid(hwnd, ImeStatus::Vietnamese);
            Shell_NotifyIconW(NIM_DELETE, &mut nid);
        }
        for slot in [&ICON_V, &ICON_E, &ICON_G, &ICON_C] {
            let h = slot.swap(0, Ordering::Relaxed) as HICON;
            if !h.is_null() {
                DestroyIcon(h);
            }
        }
        let osd = OSD_HWND.swap(0, Ordering::Relaxed) as HWND;
        if !osd.is_null() {
            DestroyWindow(osd);
        }
    }

    #[allow(dead_code)]
    unsafe fn init_osd_window() {
        let hinst = GetModuleHandleW(std::ptr::null());
        let cls = to_wide("VietIME_OSD_Class");
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(osd_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: cls.as_ptr(),
        };
        RegisterClassW(&wc);

        let w = 128;
        let h = 42;
        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
            cls.as_ptr(),
            to_wide("").as_ptr(),
            WS_POPUP,
            sx - w - 24,
            sy - h - 68,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null_mut(),
        );
        if !hwnd.is_null() {
            SetLayeredWindowAttributes(hwnd, 0, 225, LWA_ALPHA);
            OSD_HWND.store(hwnd as usize, Ordering::Relaxed);
        }
    }

    #[allow(dead_code)]
    pub fn show_osd(st: ImeStatus) {
        let osd = OSD_HWND.load(Ordering::Relaxed) as HWND;
        if osd.is_null() {
            return;
        }
        let code = match st {
            ImeStatus::Vietnamese => 0,
            ImeStatus::English => 1,
            ImeStatus::GamePaused => 2,
            ImeStatus::InGameChat => 3,
        };
        OSD_STATUS.store(code, Ordering::Relaxed);
        unsafe {
            ShowWindow(osd, SW_SHOWNOACTIVATE);
            InvalidateRect(osd, std::ptr::null(), 1);
            SetTimer(osd, TIMER_OSD_HIDE, 900, std::ptr::null());
        }
    }

    unsafe extern "system" fn osd_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_TIMER if wp == TIMER_OSD_HIDE => {
                KillTimer(hwnd, TIMER_OSD_HIDE);
                ShowWindow(hwnd, SW_HIDE);
                0
            }
            WM_PAINT => {
                let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
                let hdc = BeginPaint(hwnd, &mut ps);
                let (bg, label) = match OSD_STATUS.load(Ordering::Relaxed) {
                    0 => (rgb(200, 38, 48), "VIET (VI)"),
                    1 => (rgb(36, 107, 210), "ENG (EN)"),
                    2 => (rgb(205, 120, 20), "GAME MODE"),
                    _ => (rgb(34, 154, 82), "GAME CHAT"),
                };
                let mut rc = RECT { left: 0, top: 0, right: 128, bottom: 42 };
                let brush = CreateSolidBrush(bg);
                FillRect(hdc, &rc, brush);
                DeleteObject(brush);

                let fname = to_wide("Segoe UI");
                let font = CreateFontW(-16, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, fname.as_ptr());
                let old = SelectObject(hdc, font);
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, rgb(255, 255, 255));
                let wtxt = to_wide(label);
                DrawTextW(hdc, wtxt.as_ptr(), (wtxt.len() - 1) as INT, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                SelectObject(hdc, old);
                DeleteObject(font);
                EndPaint(hwnd, &ps);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    pub unsafe fn show_context_menu(hwnd: HWND, cfg: &Config, rehook_count: u32) {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let add = |flags: UINT, id: usize, label: &str| {
            let w = to_wide(label);
            AppendMenuW(menu, flags, id, w.as_ptr());
        };

        add(MF_STRING, IDM_SETTINGS, "Bảng điều khiển VietIME...");
        add(MF_SEPARATOR, 0, "");
        let vi_label = if cfg.enabled_vietnamese {
            "Chuyển sang Tiếng Anh (EN)"
        } else {
            "Chuyển sang Tiếng Việt (VI)"
        };
        add(MF_STRING, IDM_TOGGLE_VI, vi_label);
        add(MF_SEPARATOR, 0, "");
        add(
            MF_STRING | if cfg.input_method == InputMethod::Telex { MF_CHECKED } else { MF_UNCHECKED },
            IDM_METHOD_TELEX,
            "Kiểu gõ: Telex",
        );
        add(
            MF_STRING | if cfg.input_method == InputMethod::Vni { MF_CHECKED } else { MF_UNCHECKED },
            IDM_METHOD_VNI,
            "Kiểu gõ: VNI",
        );
        add(MF_SEPARATOR, 0, "");
        add(
            MF_STRING | if cfg.tone_style == ToneStyle::Modern { MF_CHECKED } else { MF_UNCHECKED },
            IDM_TONE_MODERN,
            "Đặt dấu kiểu mới (hoà, thuỷ)",
        );
        add(
            MF_STRING | if cfg.tone_style == ToneStyle::Traditional { MF_CHECKED } else { MF_UNCHECKED },
            IDM_TONE_TRAD,
            "Đặt dấu kiểu cũ (hòa, thủy)",
        );
        add(MF_SEPARATOR, 0, "");
        add(
            MF_STRING | if cfg.game_detection_enabled { MF_CHECKED } else { MF_UNCHECKED },
            IDM_TOGGLE_GAME,
            "Tự bật Game Mode (Trỏ chuột + Dấu nháy)",
        );
        add(
            MF_STRING,
            IDM_REHOOK,
            &format!("Cài lại Hook ngay (tự hồi phục: {} lần)", rehook_count),
        );
        add(
            MF_STRING | if is_startup_enabled() { MF_CHECKED } else { MF_UNCHECKED },
            IDM_STARTUP,
            "Khởi động cùng Windows",
        );
        add(MF_STRING, IDM_OPEN_CONFIG, "Mở tệp cấu hình JSON");
        add(MF_SEPARATOR, 0, "");
        add(MF_STRING, IDM_EXIT, "Kết thúc (Thoát VietIME)");

        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, std::ptr::null());
        DestroyMenu(menu);
    }

    pub unsafe fn is_startup_enabled() -> bool {
        let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let name = to_wide("VietIME");
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) != 0 {
            return false;
        }
        let mut ty: DWORD = 0;
        let mut len: DWORD = 0;
        let res = RegQueryValueExW(hkey, name.as_ptr(), std::ptr::null_mut(), &mut ty, std::ptr::null_mut(), &mut len);
        RegCloseKey(hkey);
        res == 0 && len > 0
    }

    pub unsafe fn set_startup(enable: bool) {
        let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let name = to_wide("VietIME");
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE | KEY_QUERY_VALUE, &mut hkey) != 0 {
            return;
        }
        if !enable {
            RegDeleteValueW(hkey, name.as_ptr());
        } else if let Ok(exe) = std::env::current_exe() {
            let val = format!("\"{}\" --minimized", exe.display());
            let wval = to_wide(&val);
            RegSetValueExW(
                hkey,
                name.as_ptr(),
                0,
                REG_SZ,
                wval.as_ptr() as *const BYTE,
                (wval.len() * 2) as DWORD,
            );
        }
        RegCloseKey(hkey);
    }

    pub unsafe fn toggle_startup() {
        set_startup(!is_startup_enabled());
    }
}

#[cfg(target_os = "windows")]
pub use imp::*;

#[cfg(not(target_os = "windows"))]
pub fn update_tray_status(_st: ImeStatus) {}
