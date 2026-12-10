use crate::types::{InputMethod, KeyCode, ToneStyle};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub enabled_vietnamese: bool,
    pub input_method: InputMethod,
    pub tone_style: ToneStyle,
    pub free_tone_marking: bool,
    pub spell_check: bool,

    /// Hold this key for `toggle_hold_ms` to toggle VI <-> EN without triggering its normal function
    pub toggle_hold_key: KeyCode,
    pub toggle_hold_ms: u64,

    /// Smart Game-Safe detection settings
    pub game_detection_enabled: bool,
    pub cursor_lock_triggers_game_mode: bool,
    pub caret_overrides_game_mode: bool,
    pub enter_opens_game_chat: bool,
    pub game_hold_threshold_ms: u64,
    pub game_wasd_window_ms: u64,
    pub game_cooldown_ms: u64,

    /// Windows reliability & browser quirks
    pub chromium_omnibox_fix: bool,
    pub show_osd: bool,
    pub show_panel_on_startup: bool,

    pub game_process_blacklist: Vec<String>,
    pub app_process_whitelist: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled_vietnamese: true,
            input_method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            free_tone_marking: true,
            spell_check: true,
            toggle_hold_key: KeyCode::NumLock,
            toggle_hold_ms: 400,
            game_detection_enabled: true,
            cursor_lock_triggers_game_mode: true,
            caret_overrides_game_mode: true,
            enter_opens_game_chat: true,
            game_hold_threshold_ms: 260,
            game_wasd_window_ms: 2000,
            game_cooldown_ms: 4000,
            chromium_omnibox_fix: false,
            show_osd: false,
            show_panel_on_startup: true,
            game_process_blacklist: vec![
                "cs2.exe".into(),
                "valorant-win64-shipping.exe".into(),
                "league of legends.exe".into(),
                "dota2.exe".into(),
                "javaw.exe".into(),
                "robloxplayerbeta.exe".into(),
                "genshinimpact.exe".into(),
                "pubg.exe".into(),
                "tslgame.exe".into(),
                "gta5.exe".into(),
                "r5apex.exe".into(),
                "overwatch.exe".into(),
            ],
            app_process_whitelist: vec![
                "notepad.exe".into(),
                "winword.exe".into(),
                "excel.exe".into(),
                "code.exe".into(),
                "telegram.exe".into(),
                "zalo.exe".into(),
            ],
        }
    }
}

impl Config {
    pub fn load_or_default(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => Self::from_json_str(&raw),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.to_json_pretty())
    }

    pub fn to_json_pretty(&self) -> String {
        let method = match self.input_method {
            InputMethod::Telex => "Telex",
            InputMethod::Vni => "Vni",
        };
        let style = match self.tone_style {
            ToneStyle::Modern => "Modern",
            ToneStyle::Traditional => "Traditional",
        };
        format!(
            "{{\n  \"enabled_vietnamese\": {},\n  \"input_method\": \"{}\",\n  \"tone_style\": \"{}\",\n  \"free_tone_marking\": {},\n  \"spell_check\": {},\n  \"toggle_hold_key\": \"{}\",\n  \"toggle_hold_ms\": {},\n  \"game_detection_enabled\": {},\n  \"cursor_lock_triggers_game_mode\": {},\n  \"caret_overrides_game_mode\": {},\n  \"enter_opens_game_chat\": {},\n  \"game_hold_threshold_ms\": {},\n  \"game_wasd_window_ms\": {},\n  \"game_cooldown_ms\": {},\n  \"chromium_omnibox_fix\": {},\n  \"show_osd\": {},\n  \"show_panel_on_startup\": {},\n  \"game_process_blacklist\": {},\n  \"app_process_whitelist\": {}\n}}\n",
            self.enabled_vietnamese,
            method,
            style,
            self.free_tone_marking,
            self.spell_check,
            self.toggle_hold_key.config_name(),
            self.toggle_hold_ms,
            self.game_detection_enabled,
            self.cursor_lock_triggers_game_mode,
            self.caret_overrides_game_mode,
            self.enter_opens_game_chat,
            self.game_hold_threshold_ms,
            self.game_wasd_window_ms,
            self.game_cooldown_ms,
            self.chromium_omnibox_fix,
            self.show_osd,
            self.show_panel_on_startup,
            format_str_array(&self.game_process_blacklist),
            format_str_array(&self.app_process_whitelist),
        )
    }

    pub fn from_json_str(raw: &str) -> Self {
        let mut cfg = Self::default();
        if let Some(v) = extract_bool(raw, "enabled_vietnamese") { cfg.enabled_vietnamese = v; }
        if let Some(v) = extract_string(raw, "input_method") {
            cfg.input_method = if v.eq_ignore_ascii_case("vni") {
                InputMethod::Vni
            } else {
                InputMethod::Telex
            };
        }
        if let Some(v) = extract_string(raw, "tone_style") {
            cfg.tone_style = if v.eq_ignore_ascii_case("traditional") {
                ToneStyle::Traditional
            } else {
                ToneStyle::Modern
            };
        }
        if let Some(v) = extract_bool(raw, "free_tone_marking") { cfg.free_tone_marking = v; }
        if let Some(v) = extract_bool(raw, "spell_check") { cfg.spell_check = v; }
        if let Some(v) = extract_string(raw, "toggle_hold_key") {
            if let Some(k) = KeyCode::from_config_name(&v) {
                cfg.toggle_hold_key = k;
            }
        }
        if let Some(v) = extract_u64(raw, "toggle_hold_ms") {
            cfg.toggle_hold_ms = v.clamp(150, 2000);
        }
        if let Some(v) = extract_bool(raw, "game_detection_enabled") { cfg.game_detection_enabled = v; }
        if let Some(v) = extract_bool(raw, "cursor_lock_triggers_game_mode") { cfg.cursor_lock_triggers_game_mode = v; }
        if let Some(v) = extract_bool(raw, "caret_overrides_game_mode") { cfg.caret_overrides_game_mode = v; }
        if let Some(v) = extract_bool(raw, "enter_opens_game_chat") { cfg.enter_opens_game_chat = v; }
        if let Some(v) = extract_u64(raw, "game_hold_threshold_ms") {
            cfg.game_hold_threshold_ms = v.clamp(120, 1000);
        }
        if let Some(v) = extract_u64(raw, "game_wasd_window_ms") {
            cfg.game_wasd_window_ms = v.clamp(500, 10000);
        }
        if let Some(v) = extract_u64(raw, "game_cooldown_ms") {
            cfg.game_cooldown_ms = v.clamp(1000, 30000);
        }
        if let Some(v) = extract_bool(raw, "chromium_omnibox_fix") { cfg.chromium_omnibox_fix = v; }
        if let Some(v) = extract_bool(raw, "show_osd") { cfg.show_osd = v; }
        if let Some(v) = extract_bool(raw, "show_panel_on_startup") { cfg.show_panel_on_startup = v; }
        if let Some(arr) = extract_str_array(raw, "game_process_blacklist") {
            cfg.game_process_blacklist = arr;
        }
        if let Some(arr) = extract_str_array(raw, "app_process_whitelist") {
            cfg.app_process_whitelist = arr;
        }
        cfg
    }

    pub fn is_process_blacklisted(&self, proc_name_lower: &str) -> bool {
        self.game_process_blacklist
            .iter()
            .any(|p| p.eq_ignore_ascii_case(proc_name_lower))
    }

    pub fn is_process_whitelisted(&self, proc_name_lower: &str) -> bool {
        self.app_process_whitelist
            .iter()
            .any(|p| p.eq_ignore_ascii_case(proc_name_lower))
    }
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn format_str_array(items: &[String]) -> String {
    let mut out = String::from("[");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&escape_json_str(item));
    }
    out.push(']');
    out
}

fn find_value_slice<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{}\"", key);
    let idx = raw.find(&needle)?;
    let rest = &raw[idx + needle.len()..];
    let colon = rest.find(':')?;
    Some(rest[colon + 1..].trim_start())
}

fn extract_bool(raw: &str, key: &str) -> Option<bool> {
    let val = find_value_slice(raw, key)?;
    if val.starts_with("true") {
        Some(true)
    } else if val.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn extract_u64(raw: &str, key: &str) -> Option<u64> {
    let val = find_value_slice(raw, key)?;
    let digits: String = val.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn extract_string(raw: &str, key: &str) -> Option<String> {
    let val = find_value_slice(raw, key)?;
    if !val.starts_with('"') {
        return None;
    }
    parse_quoted_string(&val[1..]).map(|(s, _)| s)
}

fn extract_str_array(raw: &str, key: &str) -> Option<Vec<String>> {
    let val = find_value_slice(raw, key)?;
    if !val.starts_with('[') {
        return None;
    }
    let mut rest = &val[1..];
    let mut result = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.starts_with(']') {
            return Some(result);
        }
        if rest.starts_with(',') {
            rest = &rest[1..];
            continue;
        }
        if rest.starts_with('"') {
            let (s, consumed) = parse_quoted_string(&rest[1..])?;
            result.push(s);
            rest = &rest[1 + consumed..];
        } else {
            return None;
        }
    }
}

fn parse_quoted_string(s: &str) -> Option<(String, usize)> {
    let mut out = String::new();
    let mut chars = s.char_indices();
    while let Some((idx, c)) = chars.next() {
        match c {
            '"' => return Some((out, idx + 1)),
            '\\' => {
                let (_, esc) = chars.next()?;
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(other),
                }
            }
            other => out.push(other),
        }
    }
    None
}
