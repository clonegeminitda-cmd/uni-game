#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

mod context;
mod donate_ui;
mod hook;
mod keymap;
mod settings_ui;
mod tray;
mod win32_ffi;

#[cfg(target_os = "windows")]
fn main() {
    use crate::hook::imp as hk;
    use crate::win32_ffi::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use vietime_core::{Config, ImeStatus, InputMethod, ToneStyle};

    const TIMER_HOLD_TICK: usize = 1;
    const TIMER_WATCHDOG: usize = 2;

    static CFG_PATH_STORE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    static SELF_TEST_MODE: AtomicBool = AtomicBool::new(false);

    // Log panics to file so crashes are never silent
    std::panic::set_hook(Box::new(|info| {
        if let Some(p) = CFG_PATH_STORE.get() {
            let log_path = p.with_file_name("vietime_crash.log");
            let _ = std::fs::write(log_path, format!("VietIME panic: {}\n", info));
        }
    }));

    let args: Vec<String> = std::env::args().collect();
    let start_minimized = args.iter().any(|a| a == "--minimized");
    if args.iter().any(|a| a == "--self-test") {
        SELF_TEST_MODE.store(true, Ordering::Relaxed);
    }

    let cfg_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("vietime_config.json")))
        .unwrap_or_else(|| PathBuf::from("vietime_config.json"));
    let _ = CFG_PATH_STORE.set(cfg_path.clone());

    unsafe {
        // Single-instance mutex: if already running, bring up the UniKey-style control panel!
        let mutex_name = to_wide("Local\\VietIME_SingleInstance_Mutex_v1");
        let _mutex = CreateMutexW(std::ptr::null_mut(), 1, mutex_name.as_ptr());
        if !SELF_TEST_MODE.load(Ordering::Relaxed) && GetLastError() == ERROR_ALREADY_EXISTS {
            let existing = FindWindowW(to_wide("VietIME_Hidden_MsgWindow").as_ptr(), std::ptr::null());
            if !existing.is_null() {
                PostMessageW(existing, WM_APP + 30, 0, 0);
            }
            return;
        }

        let cfg = Config::load_or_default(&cfg_path);
        let _ = cfg.save(&cfg_path);

        let hinst = GetModuleHandleW(std::ptr::null());
        let cls = to_wide("VietIME_Hidden_MsgWindow");
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(main_wnd_proc),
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

        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            to_wide("VietIME").as_ptr(),
            0,
            0, 0, 0, 0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        let initial_status = if cfg.enabled_vietnamese {
            ImeStatus::Vietnamese
        } else {
            ImeStatus::English
        };

        hk::init_controller(cfg.clone(), hwnd);
        tray::init_tray(hwnd, initial_status);
        let hooked = hk::install_hooks();

        // Register for Lock/Unlock session notifications to auto-reinstall hooks (fixes UniKey death after Win+L/UAC)
        dyn_wts_register_session(hwnd, NOTIFY_FOR_THIS_SESSION);

        // Start off-thread OS Context Monitor (Cursor Lock + Hidden Cursor + Blinking Caret + Fullscreen + Process)
        let hwnd_raw = hwnd as usize;
        context::start_monitor_thread(
            move || Config::load_or_default(CFG_PATH_STORE.get().unwrap()),
            move || {
                PostMessageW(hwnd_raw as HWND, WM_APP + 20, 0, 0);
            },
        );

        // 35ms timer for Hold-to-Toggle (NumLock without repeat) & 1000ms Watchdog for hook health
        SetTimer(hwnd, TIMER_HOLD_TICK, 35, std::ptr::null());
        SetTimer(hwnd, TIMER_WATCHDOG, 1000, std::ptr::null());

        if SELF_TEST_MODE.load(Ordering::Relaxed) {
            // Verify live hook installation + context polling + clean teardown in 300ms
            SetTimer(hwnd, 99, 300, std::ptr::null());
            if !hooked {
                std::process::exit(2);
            }
        } else if cfg.show_panel_on_startup && !start_minimized {
            // Open UniKey-style Control Panel immediately on launch
            settings_ui::imp::open_settings_window(hwnd, &cfg, cfg_path.clone());
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        context::stop_monitor();
        dyn_wts_unregister_session(hwnd);
        hk::uninstall_hooks();
        tray::destroy_tray();
    }

    unsafe extern "system" fn main_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_TIMER => {
                if wp == TIMER_HOLD_TICK {
                    hk::on_timer_tick();
                } else if wp == TIMER_WATCHDOG {
                    hk::watchdog_check_and_heal();
                } else if wp == 99 {
                    PostQuitMessage(0);
                }
                0
            }
            // Foreground window changed notification from context thread
            m if m == WM_APP + 20 => {
                hk::with_controller(|c| c.on_focus_change());
                0
            }
            // Show UniKey-style control panel (triggered when launching a 2nd instance)
            m if m == WM_APP + 30 => {
                if let Some(p) = CFG_PATH_STORE.get() {
                    settings_ui::imp::open_settings_window(hwnd, &hk::get_config_clone(), p.clone());
                }
                0
            }
            // Status changed notification from hook or hold timer
            m if m == hk::WM_VIETIME_STATUS => {
                let st = match wp {
                    0 => ImeStatus::Vietnamese,
                    1 => ImeStatus::English,
                    2 => ImeStatus::GamePaused,
                    _ => ImeStatus::InGameChat,
                };
                tray::update_tray_status(st);
                settings_ui::imp::update_status_label(st);
                0
            }
            // Sleep / Hibernate resume recovery (fixes UniKey dying after Sleep)
            WM_POWERBROADCAST if wp == PBT_APMRESUMEAUTOMATIC || wp == PBT_APMRESUMESUSPEND => {
                hk::with_controller(|c| c.reset_word());
                hk::install_hooks();
                0
            }
            // Lock screen / UAC Secure Desktop unlock recovery
            WM_WTSSESSION_CHANGE if wp == WTS_SESSION_UNLOCK => {
                hk::with_controller(|c| c.reset_word());
                hk::install_hooks();
                0
            }
            // System Tray icon mouse interactions
            m if m == tray::WM_TRAY_CALLBACK => {
                let mouse_msg = (lp & 0xFFFF) as UINT;
                if mouse_msg == WM_LBUTTONDBLCLK {
                    if let Some(p) = CFG_PATH_STORE.get() {
                        settings_ui::imp::open_settings_window(hwnd, &hk::get_config_clone(), p.clone());
                    }
                } else if mouse_msg == WM_LBUTTONUP {
                    if let Some(st) = hk::with_controller(|c| c.toggle_vietnamese()) {
                        tray::update_tray_status(st);
                        settings_ui::imp::update_status_label(st);
                        let cfg = hk::get_config_clone();
                        if let Some(p) = CFG_PATH_STORE.get() {
                            let _ = cfg.save(p);
                        }
                    }
                } else if mouse_msg == WM_RBUTTONUP {
                    let cfg = hk::get_config_clone();
                    tray::show_context_menu(hwnd, &cfg, hk::rehook_count());
                }
                0
            }
            WM_COMMAND => {
                let id = wp & 0xFFFF;
                match id {
                    tray::IDM_TOGGLE_VI => {
                        if let Some(st) = hk::with_controller(|c| c.toggle_vietnamese()) {
                            tray::update_tray_status(st);
                            settings_ui::imp::update_status_label(st);
                            let cfg = hk::get_config_clone();
                            if let Some(p) = CFG_PATH_STORE.get() {
                                let _ = cfg.save(p);
                            }
                        }
                    }
                    tray::IDM_METHOD_TELEX | tray::IDM_METHOD_VNI => {
                        hk::with_controller(|c| {
                            c.config_mut().input_method = if id == tray::IDM_METHOD_VNI {
                                InputMethod::Vni
                            } else {
                                InputMethod::Telex
                            };
                            c.reset_word();
                        });
                        if let Some(p) = CFG_PATH_STORE.get() {
                            let _ = hk::get_config_clone().save(p);
                        }
                    }
                    tray::IDM_TONE_MODERN | tray::IDM_TONE_TRAD => {
                        hk::with_controller(|c| {
                            c.config_mut().tone_style = if id == tray::IDM_TONE_TRAD {
                                ToneStyle::Traditional
                            } else {
                                ToneStyle::Modern
                            };
                        });
                        if let Some(p) = CFG_PATH_STORE.get() {
                            let _ = hk::get_config_clone().save(p);
                        }
                    }
                    tray::IDM_TOGGLE_GAME => {
                        hk::with_controller(|c| {
                            c.config_mut().game_detection_enabled = !c.config().game_detection_enabled;
                        });
                        if let Some(p) = CFG_PATH_STORE.get() {
                            let _ = hk::get_config_clone().save(p);
                        }
                    }
                    tray::IDM_SETTINGS => {
                        if let Some(p) = CFG_PATH_STORE.get() {
                            settings_ui::imp::open_settings_window(hwnd, &hk::get_config_clone(), p.clone());
                        }
                    }
                    tray::IDM_REHOOK => {
                        hk::with_controller(|c| c.reset_word());
                        hk::install_hooks();
                    }
                    tray::IDM_STARTUP => {
                        tray::toggle_startup();
                    }
                    tray::IDM_OPEN_CONFIG => {
                        if let Some(p) = CFG_PATH_STORE.get() {
                            let _ = hk::get_config_clone().save(p);
                            ShellExecuteW(
                                std::ptr::null_mut(),
                                to_wide("open").as_ptr(),
                                to_wide(&p.to_string_lossy()).as_ptr(),
                                std::ptr::null(),
                                std::ptr::null(),
                                SW_SHOW,
                            );
                        }
                    }
                    tray::IDM_EXIT => {
                        PostQuitMessage(0);
                    }
                    _ => {}
                }
                0
            }
            WM_CLOSE | WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn main() {
    println!("vietime-windows is for Windows 7 SP1+ targets.");
}

#[cfg(test)]
mod tests {
    use super::keymap::{keycode_to_vk, vk_to_keycode, VK_NUMLOCK, VK_RETURN};
    use vietime_core::KeyCode;

    #[test]
    fn windows_keymap_roundtrip() {
        assert_eq!(vk_to_keycode(VK_NUMLOCK), KeyCode::NumLock);
        assert_eq!(keycode_to_vk(KeyCode::NumLock), Some(VK_NUMLOCK as u16));
        assert_eq!(vk_to_keycode(VK_RETURN), KeyCode::Enter);
        assert_eq!(vk_to_keycode(0x57), KeyCode::W);
    }
}
