use crate::config::Config;
use crate::syllable::{choose_tone_target, parse_syllable};
use crate::types::InputMethod;
use crate::viet_table::{
    compose_vowel, decompose_vowel, is_d_bar, make_d_bar, to_plain_lower_ascii, Tone, VowelBase,
    VowelMod,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineDelta {
    pub backspaces: usize,
    pub text: String,
    pub transformed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LastRule {
    Tone { key_lower: char, tone: Tone },
    Circumflex { key_lower: char, idx: usize },
    Breve { key_lower: char, idx: usize },
    Horn { key_lower: char },
    DBar { key_lower: char },
    StandaloneW { key_lower: char },
}

pub struct TelexVniEngine {
    /// Exact ASCII characters typed in the current word (lossless restore)
    raw_chars: Vec<char>,
    /// Current rendered Unicode word on screen
    out_chars: Vec<char>,
    /// Set true if word was restored (invalid Vietnamese or user undid transform)
    suppressed: bool,
    last_rule: Option<LastRule>,
}

impl Default for TelexVniEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TelexVniEngine {
    pub fn new() -> Self {
        Self {
            raw_chars: Vec::with_capacity(16),
            out_chars: Vec::with_capacity(16),
            suppressed: false,
            last_rule: None,
        }
    }

    pub fn reset(&mut self) {
        self.raw_chars.clear();
        self.out_chars.clear();
        self.suppressed = false;
        self.last_rule = None;
    }

    pub fn current_word(&self) -> String {
        self.out_chars.iter().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.out_chars.is_empty()
    }

    pub fn on_backspace(&mut self) {
        if !self.out_chars.is_empty() {
            self.out_chars.pop();
        }
        self.last_rule = None;
        if self.out_chars.is_empty() {
            self.reset();
            return;
        }
        // Keep raw_chars in sync after Backspace so spell-check & future restores stay consistent.
        if self.raw_chars.len() > self.out_chars.len() {
            self.raw_chars.truncate(self.out_chars.len());
        } else if !self.raw_chars.is_empty() {
            self.raw_chars.pop();
        }
        // If user backspaced a typo (e.g. `trog` -> `tro` or `khog` -> `kho`) and the remaining
        // prefix is valid Vietnamese again, re-enable tone/diacritic composition immediately!
        if self.suppressed && parse_syllable(&self.out_chars).valid {
            self.suppressed = false;
            self.raw_chars = self.out_chars.clone();
        }
    }

    /// Process a single ASCII key character and return the minimal diff `(backspaces, text)`.
    pub fn process_char(&mut self, ch: char, cfg: &Config) -> EngineDelta {
        let old_out = self.out_chars.clone();
        self.raw_chars.push(ch);

        if self.suppressed {
            self.out_chars.push(ch);
            return EngineDelta {
                backspaces: 0,
                text: ch.to_string(),
                transformed: false,
            };
        }

        let lower = ch.to_ascii_lowercase();
        let upper = ch.is_ascii_uppercase();

        let applied = match cfg.input_method {
            InputMethod::Telex => self.try_apply_telex(ch, lower, upper, cfg),
            InputMethod::Vni => self.try_apply_vni(ch, lower, upper, cfg),
        };

        if !applied {
            // Expressive Vietnamese slang elongation (e.g. `zịiii`, `điiii`, `trờiiii`, `vãiiii`, `ừmmmm`):
            // If the word already has Vietnamese diacritics/tones and the user repeats the exact last
            // character's base letter (not a Telex transform), preserve the composed word and append!
            let had_viet_before = self.out_chars != self.raw_chars[..self.raw_chars.len().saturating_sub(1)];
            let repeats_trailing_letter = self
                .out_chars
                .last()
                .map(|&last| to_plain_lower_ascii(last) == lower && lower.is_ascii_alphabetic())
                .unwrap_or(false);

            self.last_rule = None;
            self.out_chars.push(ch);

            if had_viet_before && repeats_trailing_letter && !parse_syllable(&self.out_chars).valid {
                self.suppressed = true;
                return Self::compute_delta(&old_out, &self.out_chars, false);
            }

            // Auto-upgrade `ưo` + coda or `uơ` + coda -> `ươ` (e.g. `thuwong` -> `thương`, `thuowng` -> `thương`)
            self.normalize_uo_compound();
            // Reposition existing tone mark if adding letters shifted the ideal tone slot
            self.reposition_tone(cfg);
        }

        // Spell check: if the syllable became invalid Vietnamese and we previously transformed it,
        // restore the exact raw ASCII word and suppress further transforms for this word!
        if cfg.spell_check && !self.suppressed && !self.out_chars.is_empty() {
            let parsed = parse_syllable(&self.out_chars);
            if !parsed.valid {
                let had_viet_chars = self.out_chars != self.raw_chars;
                if had_viet_chars {
                    self.out_chars = self.raw_chars.clone();
                    self.suppressed = true;
                    self.last_rule = None;
                    return Self::compute_delta(&old_out, &self.out_chars, true);
                } else {
                    // Pure ASCII already invalid (e.g. "str", "wasd") — mark suppressed once it's clearly non-Viet
                    // Wait: allow `q` prefix or `dd` prefix when len <= 2
                    let ascii_len = self.out_chars.len();
                    if ascii_len >= 2 && !(ascii_len == 2 && self.out_chars[0].eq_ignore_ascii_case(&'q')) {
                        // Don't prematurely suppress `uw` / `aw` / `ow` (those would have already transformed)
                        // Suppress invalid clusters like `st`, `bl`, `pr`, `ws`, `wd`, `sd`
                        self.suppressed = true;
                    }
                }
            }
        }

        Self::compute_delta(&old_out, &self.out_chars, applied)
    }

    fn compute_delta(old: &[char], new: &[char], transformed: bool) -> EngineDelta {
        let mut common = 0;
        let min_len = old.len().min(new.len());
        while common < min_len && old[common] == new[common] {
            common += 1;
        }
        let backspaces = old.len() - common;
        let text: String = new[common..].iter().collect();
        let actually_changed = backspaces > 0 || text.len() != 1 || transformed;
        EngineDelta {
            backspaces,
            text,
            transformed: actually_changed,
        }
    }

    fn try_apply_telex(&mut self, ch: char, lower: char, upper: bool, cfg: &Config) -> bool {
        // 1. Check double-key UNDO first (e.g., `aaa` -> `aa`, `ddd` -> `dd`, `ass` -> `as`, `ww` -> `w`)
        if let Some(rule) = self.last_rule {
            match rule {
                LastRule::Tone { key_lower, .. } if key_lower == lower => {
                    self.clear_all_tones();
                    self.out_chars.push(ch);
                    self.suppressed = true;
                    self.last_rule = None;
                    return true;
                }
                LastRule::Circumflex { key_lower, idx } if key_lower == lower => {
                    if let Some(&c) = self.out_chars.get(idx) {
                        if let Some(info) = decompose_vowel(c) {
                            if let Some(reverted) = compose_vowel(info.base, VowelMod::None, info.tone, info.upper) {
                                self.out_chars[idx] = reverted;
                                self.out_chars.push(ch);
                                self.suppressed = true;
                                self.last_rule = None;
                                return true;
                            }
                        }
                    }
                }
                LastRule::Breve { key_lower, idx } if key_lower == lower => {
                    if let Some(&c) = self.out_chars.get(idx) {
                        if let Some(info) = decompose_vowel(c) {
                            if let Some(reverted) = compose_vowel(info.base, VowelMod::None, info.tone, info.upper) {
                                self.out_chars[idx] = reverted;
                                self.out_chars.push(ch);
                                self.suppressed = true;
                                self.last_rule = None;
                                return true;
                            }
                        }
                    }
                }
                LastRule::Horn { key_lower } if key_lower == lower => {
                    for c in &mut self.out_chars {
                        if let Some(info) = decompose_vowel(*c) {
                            if info.vmod == VowelMod::Horn {
                                if let Some(reverted) = compose_vowel(info.base, VowelMod::None, info.tone, info.upper) {
                                    *c = reverted;
                                }
                            }
                        }
                    }
                    self.out_chars.push(ch);
                    self.suppressed = true;
                    self.last_rule = None;
                    return true;
                }
                LastRule::DBar { key_lower } if key_lower == lower => {
                    if let Some(first) = self.out_chars.first_mut() {
                        if is_d_bar(*first) {
                            *first = if *first == 'Đ' { 'D' } else { 'd' };
                            self.out_chars.push(ch);
                            self.suppressed = true;
                            self.last_rule = None;
                            return true;
                        }
                    }
                }
                LastRule::StandaloneW { key_lower } if key_lower == lower => {
                    if let Some(last) = self.out_chars.last_mut() {
                        *last = ch;
                        self.suppressed = true;
                        self.last_rule = None;
                        return true;
                    }
                }
                _ => {}
            }
        }

        // 2. Bracket shortcuts `[` -> ư, `]` -> ơ
        if ch == '[' || ch == '{' {
            if let Some(c) = compose_vowel(VowelBase::U, VowelMod::Horn, Tone::None, ch == '{') {
                self.out_chars.push(c);
                self.last_rule = Some(LastRule::StandaloneW { key_lower: ch });
                return true;
            }
        }
        if ch == ']' || ch == '}' {
            if let Some(c) = compose_vowel(VowelBase::O, VowelMod::Horn, Tone::None, ch == '}') {
                self.out_chars.push(c);
                self.last_rule = Some(LastRule::StandaloneW { key_lower: ch });
                return true;
            }
        }

        // 3. `dd` -> `đ` (only when word starts with `d`/`D` and isn't already `đ`)
        if lower == 'd' && !self.out_chars.is_empty() {
            if let Some(&first) = self.out_chars.first() {
                if (first == 'd' || first == 'D') && (self.out_chars.len() == 1 || cfg.free_tone_marking) {
                    if self.out_chars.len() == 1 || !cfg.spell_check || parse_syllable(&self.out_chars).valid {
                        self.out_chars[0] = make_d_bar(first == 'D');
                        self.last_rule = Some(LastRule::DBar { key_lower: 'd' });
                        return true;
                    }
                }
            }
        }

        // 4. Circumflex: `aa` -> `â`, `ee` -> `ê`, `oo` -> `ô`
        if matches!(lower, 'a' | 'e' | 'o') {
            let target_base = match lower {
                'a' => VowelBase::A,
                'e' => VowelBase::E,
                _ => VowelBase::O,
            };
            if let Some(idx) = self.find_vowel_for_circumflex(target_base, cfg) {
                let info = decompose_vowel(self.out_chars[idx]).unwrap();
                if info.vmod == VowelMod::None {
                    if let Some(c) = compose_vowel(info.base, VowelMod::Circumflex, info.tone, info.upper) {
                        self.out_chars[idx] = c;
                        self.reposition_tone(cfg);
                        self.last_rule = Some(LastRule::Circumflex { key_lower: lower, idx });
                        return true;
                    }
                }
            }
        }

        // 5. `w` -> `ă`, `ơ`, `ư`, `ươ`, or standalone `ư`
        if lower == 'w' {
            if self.apply_horn_or_breve('w', upper, true, cfg) {
                return true;
            }
        }

        // 6. Tone marks: s, f, r, x, j, z
        let tone_opt = match lower {
            's' => Some(Tone::Acute),
            'f' => Some(Tone::Grave),
            'r' => Some(Tone::Hook),
            'x' => Some(Tone::Tilde),
            'j' => Some(Tone::Dot),
            'z' => Some(Tone::None),
            _ => None,
        };
        if let Some(tone) = tone_opt {
            if self.apply_tone(ch, lower, tone, cfg) {
                return true;
            }
        }

        false
    }

    fn try_apply_vni(&mut self, ch: char, lower: char, upper: bool, cfg: &Config) -> bool {
        if let Some(rule) = self.last_rule {
            match rule {
                LastRule::Tone { key_lower, .. } if key_lower == lower => {
                    self.clear_all_tones();
                    self.out_chars.push(ch);
                    self.suppressed = true;
                    self.last_rule = None;
                    return true;
                }
                LastRule::Circumflex { key_lower, idx } if key_lower == lower => {
                    if let Some(&c) = self.out_chars.get(idx) {
                        if let Some(info) = decompose_vowel(c) {
                            if let Some(reverted) = compose_vowel(info.base, VowelMod::None, info.tone, info.upper) {
                                self.out_chars[idx] = reverted;
                                self.out_chars.push(ch);
                                self.suppressed = true;
                                self.last_rule = None;
                                return true;
                            }
                        }
                    }
                }
                LastRule::Breve { key_lower, idx } if key_lower == lower => {
                    if let Some(&c) = self.out_chars.get(idx) {
                        if let Some(info) = decompose_vowel(c) {
                            if let Some(reverted) = compose_vowel(info.base, VowelMod::None, info.tone, info.upper) {
                                self.out_chars[idx] = reverted;
                                self.out_chars.push(ch);
                                self.suppressed = true;
                                self.last_rule = None;
                                return true;
                            }
                        }
                    }
                }
                LastRule::Horn { key_lower } if key_lower == lower => {
                    for c in &mut self.out_chars {
                        if let Some(info) = decompose_vowel(*c) {
                            if info.vmod == VowelMod::Horn {
                                if let Some(reverted) = compose_vowel(info.base, VowelMod::None, info.tone, info.upper) {
                                    *c = reverted;
                                }
                            }
                        }
                    }
                    self.out_chars.push(ch);
                    self.suppressed = true;
                    self.last_rule = None;
                    return true;
                }
                LastRule::DBar { key_lower } if key_lower == lower => {
                    if let Some(first) = self.out_chars.first_mut() {
                        if is_d_bar(*first) {
                            *first = if *first == 'Đ' { 'D' } else { 'd' };
                            self.out_chars.push(ch);
                            self.suppressed = true;
                            self.last_rule = None;
                            return true;
                        }
                    }
                }
                _ => {}
            }
        }

        match ch {
            '9' => {
                if let Some(&first) = self.out_chars.first() {
                    if first == 'd' || first == 'D' {
                        self.out_chars[0] = make_d_bar(first == 'D');
                        self.last_rule = Some(LastRule::DBar { key_lower: '9' });
                        return true;
                    }
                }
                false
            }
            '6' => {
                // Circumflex on a, e, o
                let parsed = parse_syllable(&self.out_chars);
                if cfg.spell_check && !parsed.valid {
                    return false;
                }
                for &idx in parsed.vowel_indices.iter().rev() {
                    if let Some(info) = decompose_vowel(self.out_chars[idx]) {
                        if matches!(info.base, VowelBase::A | VowelBase::E | VowelBase::O)
                            && info.vmod == VowelMod::None
                        {
                            if let Some(c) = compose_vowel(info.base, VowelMod::Circumflex, info.tone, info.upper) {
                                self.out_chars[idx] = c;
                                self.reposition_tone(cfg);
                                self.last_rule = Some(LastRule::Circumflex { key_lower: '6', idx });
                                return true;
                            }
                        }
                    }
                }
                false
            }
            '8' => {
                // Breve on a -> ă
                let parsed = parse_syllable(&self.out_chars);
                if cfg.spell_check && !parsed.valid {
                    return false;
                }
                for &idx in parsed.vowel_indices.iter().rev() {
                    if let Some(info) = decompose_vowel(self.out_chars[idx]) {
                        if info.base == VowelBase::A && info.vmod == VowelMod::None {
                            if let Some(c) = compose_vowel(VowelBase::A, VowelMod::Breve, info.tone, info.upper) {
                                self.out_chars[idx] = c;
                                self.reposition_tone(cfg);
                                self.last_rule = Some(LastRule::Breve { key_lower: '8', idx });
                                return true;
                            }
                        }
                    }
                }
                false
            }
            '7' => self.apply_horn_or_breve('7', upper, false, cfg),
            '1' => self.apply_tone(ch, '1', Tone::Acute, cfg),
            '2' => self.apply_tone(ch, '2', Tone::Grave, cfg),
            '3' => self.apply_tone(ch, '3', Tone::Hook, cfg),
            '4' => self.apply_tone(ch, '4', Tone::Tilde, cfg),
            '5' => self.apply_tone(ch, '5', Tone::Dot, cfg),
            '0' => self.apply_tone(ch, '0', Tone::None, cfg),
            _ => false,
        }
    }

    fn find_vowel_for_circumflex(&self, target: VowelBase, cfg: &Config) -> Option<usize> {
        if self.out_chars.is_empty() {
            return None;
        }
        let parsed = parse_syllable(&self.out_chars);
        if cfg.spell_check && !parsed.valid {
            return None;
        }
        // Check vowel cluster compatibility so e.g. `ngoe` + `o` forms `ngoeo` (`ngoẹo`, `khoèo`)
        // instead of impossible `ngôe`!
        let v_ascii: String = parsed
            .vowel_indices
            .iter()
            .map(|&i| to_plain_lower_ascii(self.out_chars[i]))
            .collect();
        let cluster_allows = match target {
            VowelBase::O => !matches!(v_ascii.as_str(), "oe" | "oa" | "oai" | "oay" | "oeo" | "ao" | "eo"),
            VowelBase::E => !matches!(v_ascii.as_str(), "eo" | "oe" | "oeo"),
            VowelBase::A => !matches!(v_ascii.as_str(), "ai" | "ao" | "oa" | "oai" | "oay" | "ia" | "uya"),
            _ => false,
        };
        if cfg.spell_check && !cluster_allows {
            return None;
        }
        for &idx in parsed.vowel_indices.iter().rev() {
            if let Some(info) = decompose_vowel(self.out_chars[idx]) {
                if info.base == target && info.vmod == VowelMod::None {
                    if cfg.free_tone_marking || idx + 1 == self.out_chars.len() {
                        return Some(idx);
                    }
                }
            }
        }
        None
    }

    fn apply_horn_or_breve(&mut self, key_lower: char, upper: bool, allow_breve_and_standalone: bool, cfg: &Config) -> bool {
        let parsed = parse_syllable(&self.out_chars);
        let allowed = !cfg.spell_check || parsed.valid;

        // Rule A (UniKey exact): `uo` -> `ươ` when coda or 3rd vowel exists (e.g. `thuongw` -> `thương`,
        // `nguoiw` -> `ngươi`, `duoc7` -> `đươc`), or `uơ` when open 2-vowel `uo` (`huow` -> `huơ`,
        // `thuowr` -> `thuở`, `quow` -> `quơ`, auto-upgraded to `ươ` by `normalize_uo_compound` if coda follows!).
        if allowed && parsed.vowel_indices.len() >= 2 {
            let has_coda_or_third =
                parsed.coda_start < self.out_chars.len() || parsed.vowel_indices.len() >= 3;

            for win in parsed.vowel_indices.windows(2) {
                let i0 = win[0];
                let i1 = win[1];
                if let (Some(v0), Some(v1)) = (decompose_vowel(self.out_chars[i0]), decompose_vowel(self.out_chars[i1])) {
                    if v0.base == VowelBase::U && v1.base == VowelBase::O {
                        let need_u = v0.vmod == VowelMod::None;
                        let need_o = v1.vmod == VowelMod::None;
                        if need_u || need_o {
                            if has_coda_or_third || v0.vmod == VowelMod::Horn {
                                if let Some(c0) = compose_vowel(VowelBase::U, VowelMod::Horn, v0.tone, v0.upper) {
                                    self.out_chars[i0] = c0;
                                }
                                if let Some(c1) = compose_vowel(VowelBase::O, VowelMod::Horn, v1.tone, v1.upper) {
                                    self.out_chars[i1] = c1;
                                }
                            } else if need_o {
                                // Open 2-vowel `uo` -> `uơ` (huơ, thuở, quơ)
                                if let Some(c1) = compose_vowel(VowelBase::O, VowelMod::Horn, v1.tone, v1.upper) {
                                    self.out_chars[i1] = c1;
                                }
                            }
                            self.reposition_tone(cfg);
                            self.last_rule = Some(LastRule::Horn { key_lower });
                            return true;
                        }
                    }
                    // Rule B (UniKey exact): `uu` + `w`/`7` -> ALWAYS horn the FIRST `u` (`lưu`, `cứu`, `lựu`, `hưu`)!
                    if v0.base == VowelBase::U && v1.base == VowelBase::U && v0.vmod == VowelMod::None {
                        if let Some(c0) = compose_vowel(VowelBase::U, VowelMod::Horn, v0.tone, v0.upper) {
                            self.out_chars[i0] = c0;
                            self.reposition_tone(cfg);
                            self.last_rule = Some(LastRule::Horn { key_lower });
                            return true;
                        }
                    }
                    // Rule C (UniKey exact): `ua` + `w`/`7` -> ALWAYS horn `u` -> `ư` (`sửa`, `chữa`, `mưa`, `ngựa`, `giữa`)!
                    // (Note: `qu` + `a` has `u` in onset so `quăn`/`quắt` only has `a` in vowel_indices and still gets `ă`.)
                    if v0.base == VowelBase::U && v1.base == VowelBase::A && v0.vmod == VowelMod::None {
                        if let Some(c0) = compose_vowel(VowelBase::U, VowelMod::Horn, v0.tone, v0.upper) {
                            self.out_chars[i0] = c0;
                            self.reposition_tone(cfg);
                            self.last_rule = Some(LastRule::Horn { key_lower });
                            return true;
                        }
                    }
                }
            }
        }

        // Single `o` -> `ơ`, `u` -> `ư`, or `a` -> `ă` (if Telex `w`)
        if allowed {
            for &idx in parsed.vowel_indices.iter().rev() {
                if let Some(info) = decompose_vowel(self.out_chars[idx]) {
                    if info.vmod == VowelMod::None {
                        match info.base {
                            VowelBase::O => {
                                if let Some(c) = compose_vowel(VowelBase::O, VowelMod::Horn, info.tone, info.upper) {
                                    self.out_chars[idx] = c;
                                    self.reposition_tone(cfg);
                                    self.last_rule = Some(LastRule::Horn { key_lower });
                                    return true;
                                }
                            }
                            VowelBase::U => {
                                // Don't horn the `u` in `qu` onset (parsed.vowel_indices already excludes it!)
                                if let Some(c) = compose_vowel(VowelBase::U, VowelMod::Horn, info.tone, info.upper) {
                                    self.out_chars[idx] = c;
                                    self.reposition_tone(cfg);
                                    self.last_rule = Some(LastRule::Horn { key_lower });
                                    return true;
                                }
                            }
                            VowelBase::A if allow_breve_and_standalone => {
                                if let Some(c) = compose_vowel(VowelBase::A, VowelMod::Breve, info.tone, info.upper) {
                                    self.out_chars[idx] = c;
                                    self.reposition_tone(cfg);
                                    self.last_rule = Some(LastRule::Breve { key_lower, idx });
                                    return true;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        // Telex standalone `w` -> `ư` (only at start of word or right after valid onset, e.g., `tw` -> `tư`, `w` -> `ư`)
        if allow_breve_and_standalone && allowed && parsed.vowel_indices.is_empty() {
            let ends_with_q = self.out_chars.last().map(|&c| to_plain_lower_ascii(c) == 'q').unwrap_or(false);
            if !ends_with_q {
                if let Some(c) = compose_vowel(VowelBase::U, VowelMod::Horn, Tone::None, upper) {
                    self.out_chars.push(c);
                    self.last_rule = Some(LastRule::StandaloneW { key_lower });
                    return true;
                }
            }
        }

        false
    }

    fn apply_tone(&mut self, orig_ch: char, key_lower: char, tone: Tone, cfg: &Config) -> bool {
        if self.out_chars.is_empty() {
            return false;
        }
        let parsed = parse_syllable(&self.out_chars);
        if (cfg.spell_check && !parsed.valid) || parsed.vowel_indices.is_empty() {
            return false;
        }

        if tone == Tone::None {
            let had_tone = self.current_tone() != Tone::None;
            if had_tone {
                self.clear_all_tones();
                self.last_rule = None;
                return true;
            }
            return false;
        }

        let target_idx = match choose_tone_target(&self.out_chars, &parsed, cfg.tone_style) {
            Some(i) => i,
            None => return false,
        };

        // If same tone already applied on this syllable, treat as undo (e.g., `toiss` -> `tois`)
        if self.current_tone() == tone {
            self.clear_all_tones();
            self.out_chars.push(orig_ch);
            self.suppressed = true;
            self.last_rule = None;
            return true;
        }

        self.clear_all_tones();
        if let Some(info) = decompose_vowel(self.out_chars[target_idx]) {
            if let Some(c) = compose_vowel(info.base, info.vmod, tone, info.upper) {
                self.out_chars[target_idx] = c;
                self.last_rule = Some(LastRule::Tone { key_lower, tone });
                return true;
            }
        }
        false
    }

    fn current_tone(&self) -> Tone {
        for &ch in &self.out_chars {
            if let Some(info) = decompose_vowel(ch) {
                if info.tone != Tone::None {
                    return info.tone;
                }
            }
        }
        Tone::None
    }

    fn clear_all_tones(&mut self) {
        for ch in &mut self.out_chars {
            if let Some(info) = decompose_vowel(*ch) {
                if info.tone != Tone::None {
                    if let Some(c) = compose_vowel(info.base, info.vmod, Tone::None, info.upper) {
                        *ch = c;
                    }
                }
            }
        }
    }

    fn normalize_uo_compound(&mut self) {
        let parsed = parse_syllable(&self.out_chars);
        if parsed.vowel_indices.len() < 2 {
            return;
        }
        let has_coda = parsed.coda_start < self.out_chars.len();
        if !has_coda && parsed.vowel_indices.len() == 2 {
            // Keep `uơ` (e.g., `huơ`, `thuở`, `quơ`) intact when open 2-vowel syllable
            return;
        }
        for win in parsed.vowel_indices.windows(2) {
            let i0 = win[0];
            let i1 = win[1];
            if let (Some(v0), Some(v1)) = (decompose_vowel(self.out_chars[i0]), decompose_vowel(self.out_chars[i1])) {
                if v0.base == VowelBase::U && v1.base == VowelBase::O {
                    if (v0.vmod == VowelMod::Horn && v1.vmod == VowelMod::None)
                        || (v0.vmod == VowelMod::None && v1.vmod == VowelMod::Horn)
                    {
                        if let Some(c0) = compose_vowel(VowelBase::U, VowelMod::Horn, v0.tone, v0.upper) {
                            self.out_chars[i0] = c0;
                        }
                        if let Some(c1) = compose_vowel(VowelBase::O, VowelMod::Horn, v1.tone, v1.upper) {
                            self.out_chars[i1] = c1;
                        }
                    }
                }
            }
        }
    }

    fn reposition_tone(&mut self, cfg: &Config) {
        let tone = self.current_tone();
        if tone == Tone::None {
            return;
        }
        let parsed = parse_syllable(&self.out_chars);
        if cfg.spell_check && !parsed.valid {
            return;
        }
        if let Some(target_idx) = choose_tone_target(&self.out_chars, &parsed, cfg.tone_style) {
            self.clear_all_tones();
            if let Some(info) = decompose_vowel(self.out_chars[target_idx]) {
                if let Some(c) = compose_vowel(info.base, info.vmod, tone, info.upper) {
                    self.out_chars[target_idx] = c;
                }
            }
        }
    }
}
