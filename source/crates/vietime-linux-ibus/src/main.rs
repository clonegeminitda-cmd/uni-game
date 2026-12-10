mod dbus_transport;
mod ibus_session;
mod xkeysym;

use std::path::PathBuf;
use vietime_core::{Config, InputMethod, KeyCode};

fn default_config_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("vietime/config.json");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config/vietime/config.json");
    }
    PathBuf::from("vietime_config.json")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cfg_path = default_config_path();
    let mut cfg = Config::load_or_default(&cfg_path);

    if args.iter().any(|a| a == "--xml") {
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.to_str().map(|s| s.to_string()))
            .unwrap_or_else(|| "/usr/local/bin/vietime-linux-ibus".to_string());
        print!("{}", dbus_transport::component_xml(&exe));
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--set-method") {
        if let Some(val) = args.get(pos + 1) {
            cfg.input_method = if val.eq_ignore_ascii_case("vni") {
                InputMethod::Vni
            } else {
                InputMethod::Telex
            };
            let _ = cfg.save(&cfg_path);
            println!("Saved input_method = {:?} to {}", cfg.input_method, cfg_path.display());
            return;
        }
    }

    if let Some(pos) = args.iter().position(|a| a == "--set-hold-key") {
        if let Some(val) = args.get(pos + 1) {
            if let Some(k) = KeyCode::from_config_name(val) {
                cfg.toggle_hold_key = k;
                let _ = cfg.save(&cfg_path);
                println!("Saved toggle_hold_key = {} to {}", k.display_name(), cfg_path.display());
                return;
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Err(e) = dbus_transport::linux_bus::run_ibus_daemon(cfg) {
            eprintln!("VietIME IBus engine error: {}", e);
            std::process::exit(1);
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        println!(
            "vietime-linux-ibus built cleanly (config: {}). Run on Linux with --ibus or --xml.",
            cfg_path.display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::dbus_transport::{build_dbus_message, component_xml, parse_ibus_unix_path, DBUS_TYPE_METHOD_CALL};
    use super::ibus_session::{IbusAction, IbusSession};
    use super::xkeysym::IBUS_RELEASE_MASK;
    use vietime_core::{Config, ImeStatus};

    #[test]
    fn ibus_preedit_and_commit_flow() {
        let mut s = IbusSession::new(Config::default());
        s.on_focus_in();

        // Type "tieengs" + Space
        let mut last_preedit = String::new();
        for (i, &ks) in [0x74u32, 0x69, 0x65, 0x65, 0x6e, 0x67, 0x73].iter().enumerate() {
            let ts = 100 + (i as u64) * 65;
            let rep = s.process_key_event(ks, 0, 0, ts);
            assert!(rep.handled);
            for act in rep.actions {
                if let IbusAction::UpdatePreedit(p) = act {
                    last_preedit = p;
                }
            }
            s.process_key_event(ks, 0, IBUS_RELEASE_MASK, ts + 30);
        }
        assert_eq!(last_preedit, "tiếng");

        // Space commits "tiếng" and forwards the Space key itself
        let rep = s.process_key_event(0x0020, 0, 0, 700);
        assert!(!rep.handled);
        assert!(rep.actions.contains(&IbusAction::CommitText("tiếng".into())));
        assert!(rep.actions.contains(&IbusAction::HidePreedit));
    }

    #[test]
    fn ibus_hold_numlock_switches_language() {
        let mut s = IbusSession::new(Config::default());
        s.on_focus_in();

        let r1 = s.process_key_event(0xff7f, 0, 0, 1000);
        assert!(r1.handled);
        let acts = s.on_timer_tick(1450);
        assert!(acts.contains(&IbusAction::StatusLabel(ImeStatus::English)));
        let r2 = s.process_key_event(0xff7f, 0, IBUS_RELEASE_MASK, 1500);
        assert!(r2.handled);
    }

    #[test]
    fn dbus_framing_and_xml_valid() {
        let msg = build_dbus_message(
            DBUS_TYPE_METHOD_CALL,
            1,
            Some("/org/freedesktop/DBus"),
            Some("org.freedesktop.DBus"),
            Some("Hello"),
            Some("org.freedesktop.DBus"),
            None,
            None,
            &[],
        );
        assert_eq!(msg[0], b'l');
        assert_eq!(msg.len() % 8, 0);
        assert_eq!(
            parse_ibus_unix_path("unix:path=/tmp/ibus-1000.sock,guid=abc"),
            Some("/tmp/ibus-1000.sock".to_string())
        );
        assert!(component_xml("/usr/local/bin/vietime-linux-ibus").contains("org.freedesktop.IBus.VietIME"));
    }
}
