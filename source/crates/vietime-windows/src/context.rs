//! Background OS Context Monitor (Win7 SP1+):
//! Evaluates strictly the OS signals needed for the 2-of-3 quorum:
//!   1. Mouse cursor lock (`GetClipCursor`) or game-hidden cursor (`GetCursorInfo`, filtering out
//!      Windows' "Hide pointer while typing" so typing in Notepad/Chrome/Discord NEVER flickers!).
//!   2. Blinking document caret (`GetGUIThreadInfo` `GUI_CARETBLINKING` + `ImmGetDefaultIMEWnd`
//!      + `IDC_IBEAM` + native Edit/RichEdit/Scintilla/Omnibox controls).
//! Publishes debounced flags via a single lock-free `AtomicU32` bitmask.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use vietime_core::{Config, ContextSnapshot};

pub const BIT_CURSOR_LOCKED: u32 = 1 << 0;
pub const BIT_CURSOR_HIDDEN: u32 = 1 << 1;
pub const BIT_FULLSCREEN_D3D: u32 = 1 << 2;
pub const BIT_BLACKLISTED_APP: u32 = 1 << 3;
pub const BIT_WHITELISTED_APP: u32 = 1 << 4;
pub const BIT_CARET_BLINKING: u32 = 1 << 5;
pub const BIT_TEXT_FOCUSED: u32 = 1 << 6;
pub const BIT_CHROMIUM_BROWSER: u32 = 1 << 7;

static CONTEXT_BITS: AtomicU32 = AtomicU32::new(0);
static LAST_FG_HWND: AtomicUsize = AtomicUsize::new(0);
static MONITOR_STOP: AtomicBool = AtomicBool::new(false);

pub fn current_snapshot() -> ContextSnapshot {
    let bits = CONTEXT_BITS.load(Ordering::Relaxed);
    ContextSnapshot {
        cursor_locked: (bits & BIT_CURSOR_LOCKED) != 0,
        cursor_hidden: (bits & BIT_CURSOR_HIDDEN) != 0,
        fullscreen_d3d: (bits & BIT_FULLSCREEN_D3D) != 0,
        blacklisted_app: (bits & BIT_BLACKLISTED_APP) != 0,
        whitelisted_app: (bits & BIT_WHITELISTED_APP) != 0,
        caret_blinking: (bits & BIT_CARET_BLINKING) != 0,
        text_input_focused: (bits & BIT_TEXT_FOCUSED) != 0,
    }
}

pub fn is_chromium_foreground() -> bool {
    (CONTEXT_BITS.load(Ordering::Relaxed) & BIT_CHROMIUM_BROWSER) != 0
}

pub fn stop_monitor() {
    MONITOR_STOP.store(true, Ordering::Relaxed);
}

#[cfg(target_os = "windows")]
pub fn start_monitor_thread(
    config_provider: impl Fn() -> Config + Send + 'static,
    on_fg_change: impl Fn() + Send + 'static,
) {
    use crate::hook::imp as hk;
    use crate::keymap::VK_LBUTTON;
    use crate::win32_ffi::*;
    use std::time::Duration;

    MONITOR_STOP.store(false, Ordering::Relaxed);
    std::thread::spawn(move || {
        let h_ibeam = unsafe { LoadCursorW(std::ptr::null_mut(), IDC_IBEAM) };
        let mut cached_cfg = config_provider();
        let mut tick_count: u32 = 0;

        // Track genuine game cursor hiding vs Windows "Hide pointer while typing" (SPI_GETMOUSEVANISH)
        let mut prev_cursor_showing = true;
        let mut prev_cursor_pos = POINT::default();
        let mut hidden_while_moving_streak: u8 = 0;

        // 2-tick stability filter (~180ms) on cursor-game signal so single-frame spikes never flicker
        let mut cursor_game_streak: u8 = 0;
        let mut stable_cursor_locked = false;
        let mut stable_cursor_hidden = false;

        while !MONITOR_STOP.load(Ordering::Relaxed) {
            tick_count = tick_count.wrapping_add(1);
            if tick_count % 25 == 0 {
                cached_cfg = config_provider();
            }

            let mut bits: u32 = 0;

            unsafe {
                let fg = GetForegroundWindow();
                let fg_usize = fg as usize;
                if fg_usize != LAST_FG_HWND.swap(fg_usize, Ordering::Relaxed) {
                    hidden_while_moving_streak = 0;
                    cursor_game_streak = 0;
                    stable_cursor_locked = false;
                    stable_cursor_hidden = false;
                    on_fg_change();
                }

                let now_tick = GetTickCount();
                let since_key_ms = now_tick.wrapping_sub(hk::last_user_key_tick());
                let lbutton_down = (GetAsyncKeyState(VK_LBUTTON as INT) as u16 & 0x8000) != 0;

                // Query foreground GUI thread info early so we know if user is dragging/resizing a window!
                let mut gui = GUITHREADINFO {
                    cbSize: std::mem::size_of::<GUITHREADINFO>() as DWORD,
                    flags: 0,
                    hwndActive: std::ptr::null_mut(),
                    hwndFocus: std::ptr::null_mut(),
                    hwndCapture: std::ptr::null_mut(),
                    hwndMenuOwner: std::ptr::null_mut(),
                    hwndMoveSize: std::ptr::null_mut(),
                    hwndCaret: std::ptr::null_mut(),
                    rcCaret: RECT::default(),
                };
                let mut pid: DWORD = 0;
                let mut has_gui_info = false;
                let mut fg_class_lower = String::new();
                if !fg.is_null() {
                    let tid = GetWindowThreadProcessId(fg, &mut pid);
                    if tid != 0 && GetGUIThreadInfo(tid, &mut gui) != 0 {
                        has_gui_info = true;
                    }
                    fg_class_lower = get_window_class(fg).to_ascii_lowercase();
                }

                let is_window_move_or_resize = has_gui_info && !gui.hwndMoveSize.is_null();
                let is_ui_capture = has_gui_info && !gui.hwndCapture.is_null();
                let is_windows_shell = matches!(
                    fg_class_lower.as_str(),
                    "progman" | "workerw" | "shell_traywnd" | "shell_secondarytraywnd" | "cabinetwclass"
                );

                // 1. Cursor Lock check (`GetClipCursor` vs virtual desktop)
                let mut raw_cursor_locked = false;
                let mut clip = RECT::default();
                if !is_window_move_or_resize && !is_windows_shell && GetClipCursor(&mut clip) != 0 {
                    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
                    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
                    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
                    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);

                    let cw = clip.width();
                    let ch = clip.height();

                    let tight_fps_lock = cw > 0 && ch > 0 && cw <= 64 && ch <= 64;
                    let strictly_inside_desktop =
                        (clip.left > vx + 2
                            || clip.top > vy + 2
                            || clip.right < vx + vw - 2
                            || clip.bottom < vy + vh - 2)
                            && cw > 0
                            && ch > 0
                            && (cw as i64 * ch as i64) < (vw as i64 * vh as i64 * 96 / 100);

                    if tight_fps_lock || strictly_inside_desktop {
                        raw_cursor_locked = true;
                    }
                }

                // 2. Hidden Cursor & I-Beam Text Cursor check (`GetCursorInfo`)
                // Check D3D fullscreen (Win Vista/7+) to corroborate hidden-cursor games cleanly.
                let mut quns: i32 = 0;
                let is_d3d_fullscreen =
                    SHQueryUserNotificationState(&mut quns) == 0 && quns == QUNS_RUNNING_D3D_FULL_SCREEN;
                if is_d3d_fullscreen {
                    bits |= BIT_FULLSCREEN_D3D;
                }

                let mut ci = CURSORINFO {
                    cbSize: std::mem::size_of::<CURSORINFO>() as DWORD,
                    flags: 0,
                    hCursor: std::ptr::null_mut(),
                    ptScreenPos: POINT::default(),
                };
                let mut ibeam_active = false;
                let mut raw_cursor_hidden_game = false;
                let mut cursor_showing_now = true;

                if GetCursorInfo(&mut ci) != 0 {
                    let showing = (ci.flags & CURSOR_SHOWING) != 0;
                    cursor_showing_now = showing;
                    let mouse_moved = ci.ptScreenPos.x != prev_cursor_pos.x
                        || ci.ptScreenPos.y != prev_cursor_pos.y;

                    if showing {
                        hidden_while_moving_streak = 0;
                        if !h_ibeam.is_null() && ci.hCursor == h_ibeam {
                            ibeam_active = true;
                        }
                    } else if !is_window_move_or_resize && !is_windows_shell {
                        // CRITICAL: Windows "Hide pointer while typing" sets CURSOR_SHOWING = 0
                        // while typing in Chrome/Discord/Notepad, and restores CURSOR_SHOWING = 1
                        // the instant the mouse moves. Therefore, a hidden cursor is ONLY a game if:
                        //   a) Cursor is ALSO clipped (`raw_cursor_locked`), OR
                        //   b) App is in D3D Exclusive Fullscreen (`is_d3d_fullscreen`), OR
                        //   c) Cursor stayed hidden while mouse moved across >= 2 ticks (impossible for OS typing-hide!)
                        if !prev_cursor_showing && mouse_moved {
                            hidden_while_moving_streak = hidden_while_moving_streak.saturating_add(1);
                        }
                        let actively_typing_in_desktop =
                            !raw_cursor_locked && !is_d3d_fullscreen && since_key_ms < 2500;
                        if raw_cursor_locked
                            || is_d3d_fullscreen
                            || (!actively_typing_in_desktop && hidden_while_moving_streak >= 2)
                        {
                            raw_cursor_hidden_game = true;
                        }
                    }

                    prev_cursor_showing = showing;
                    prev_cursor_pos = ci.ptScreenPos;
                }

                // Ignore temporary ClipCursor caused by holding Left Mouse Button to drag/resize
                // windows, splitters, or scrollbars while cursor is visible (not already in a game).
                if raw_cursor_locked
                    && cursor_showing_now
                    && !stable_cursor_locked
                    && (lbutton_down || is_ui_capture)
                {
                    raw_cursor_locked = false;
                }

                // Debounce cursor game signal (must persist >= 2 polls ~180ms to assert)
                if raw_cursor_locked || raw_cursor_hidden_game {
                    cursor_game_streak = cursor_game_streak.saturating_add(1);
                    if cursor_game_streak >= 2 {
                        stable_cursor_locked = raw_cursor_locked;
                        stable_cursor_hidden = raw_cursor_hidden_game;
                    }
                } else {
                    cursor_game_streak = 0;
                    stable_cursor_locked = false;
                    stable_cursor_hidden = false;
                }

                if stable_cursor_locked {
                    bits |= BIT_CURSOR_LOCKED;
                }
                if stable_cursor_hidden {
                    bits |= BIT_CURSOR_HIDDEN;
                }

                // 3. Foreground Blinking Document Caret, IME Focus, Browser & Whitelist
                if !fg.is_null() {
                    // 3a. Native Win32 Caret (`GUI_CARETBLINKING` + valid rcCaret for `|` or `_`)
                    let mut has_caret = false;
                    let mut focus_hwnd = fg;
                    if has_gui_info {
                        if !gui.hwndFocus.is_null() {
                            focus_hwnd = gui.hwndFocus;
                        }
                        let caret_rect_valid = gui.rcCaret.width() > 0 || gui.rcCaret.height() > 0;
                        if !gui.hwndCaret.is_null()
                            && ((gui.flags & GUI_CARETBLINKING) != 0 || caret_rect_valid)
                        {
                            has_caret = true;
                            bits |= BIT_TEXT_FOCUSED;
                        }
                    }

                    // 3b. Native text editor / browser Omnibox class
                    let class_name = get_window_class(focus_hwnd);
                    let cls_lower = class_name.to_ascii_lowercase();

                    if cls_lower.contains("edit")
                        || cls_lower.contains("scintilla")
                        || cls_lower.contains("omnibox")
                    {
                        has_caret = true;
                        bits |= BIT_TEXT_FOCUSED;
                    }

                    if fg_class_lower.contains("chrome_widgetwin")
                        || fg_class_lower.contains("mozillawindowclass")
                    {
                        bits |= BIT_CHROMIUM_BROWSER;
                    }

                    // 3c. IMM32 IME context open status (Unity/Unreal/SDL/Roblox chat box!)
                    let ime_wnd = dyn_imm_get_default_ime_wnd(focus_hwnd);
                    if !ime_wnd.is_null() {
                        let mut res: ULONG_PTR = 0;
                        let ok = SendMessageTimeoutW(
                            ime_wnd,
                            WM_IME_CONTROL,
                            IMC_GETOPENSTATUS,
                            0,
                            SMTO_ABORTIFHUNG,
                            25,
                            &mut res,
                        );
                        if ok != 0 && res != 0 {
                            has_caret = true;
                            bits |= BIT_TEXT_FOCUSED;
                        }
                    }

                    // 3d. Whitelist override (Notepad, Word, VS Code, Zalo, Telegram...)
                    if pid != 0 {
                        if let Some(exe_name) = get_process_basename(pid) {
                            let lower = exe_name.to_ascii_lowercase();
                            if cached_cfg.is_process_whitelisted(&lower) {
                                bits |= BIT_WHITELISTED_APP;
                            }
                        }
                    }

                    if has_caret || ibeam_active {
                        bits |= BIT_CARET_BLINKING;
                    }
                }
            }

            CONTEXT_BITS.store(bits, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(90));
        }
    });
}

#[cfg(target_os = "windows")]
unsafe fn get_window_class(hwnd: crate::win32_ffi::HWND) -> String {
    let mut buf = [0u16; 128];
    let n = crate::win32_ffi::GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if n > 0 {
        String::from_utf16_lossy(&buf[..n as usize])
    } else {
        String::new()
    }
}

#[cfg(target_os = "windows")]
unsafe fn get_process_basename(pid: u32) -> Option<String> {
    use crate::win32_ffi::*;
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() {
        return None;
    }
    let mut buf = [0u16; 260];
    let mut len = buf.len() as DWORD;
    let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(h);
    if ok == 0 || len == 0 {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    full.rsplit(['\\', '/']).next().map(|s| s.to_string())
}
