use crate::types::ToneStyle;
use crate::viet_table::{
    decompose_vowel, is_d_bar, is_vowel, to_plain_lower_ascii, VowelBase, VowelMod,
};

#[derive(Debug, Clone)]
pub struct ParsedSyllable {
    pub onset_end: usize,
    pub vowel_indices: Vec<usize>,
    pub coda_start: usize,
    pub valid: bool,
}

const VALID_ONSETS: &[&str] = &[
    "", "b", "c", "ch", "d", "dz", "g", "gh", "gi", "h", "j", "k", "kh", "l", "m", "n",
    "ng", "ngh", "nh", "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x", "z",
];

const VALID_CODAS: &[&str] = &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];

/// Valid Vietnamese vowel clusters (plain ASCII base letters)
const VALID_VOWEL_CLUSTERS: &[&str] = &[
    "a", "ai", "ao", "au", "ay",
    "e", "eo", "eu",
    "i", "ia", "ie", "ieu", "iu",
    "o", "oa", "oai", "oay", "oe", "oeo", "oi",
    "u", "ua", "uay", "ue", "ui", "uo", "uoi", "uou", "uu", "uy", "uya", "uye", "uyu",
    "y", "ye", "yeu",
];

/// Parse a word into onset + vowel nucleus + coda, handling special `qu` and `gi` rules.
pub fn parse_syllable(chars: &[char]) -> ParsedSyllable {
    if chars.is_empty() {
        return ParsedSyllable {
            onset_end: 0,
            vowel_indices: Vec::new(),
            coda_start: 0,
            valid: true,
        };
    }

    let ascii: Vec<char> = chars.iter().map(|&c| to_plain_lower_ascii(c)).collect();

    // Find first vowel position
    let mut first_vowel = 0;
    while first_vowel < chars.len() && !is_vowel(chars[first_vowel]) {
        first_vowel += 1;
    }

    // Handle `qu` + vowel: `u` belongs to onset if followed by another vowel
    if chars.len() > 2
        && first_vowel == 1
        && ascii[0] == 'q'
        && ascii[1] == 'u'
        && is_vowel(chars[2])
    {
        first_vowel = 2;
    }
    // Handle `gi` + vowel: `i` belongs to onset if followed by another vowel
    else if chars.len() > 2
        && first_vowel == 1
        && ascii[0] == 'g'
        && ascii[1] == 'i'
        && is_vowel(chars[2])
    {
        first_vowel = 2;
    }

    let onset_end = first_vowel;

    // Collect contiguous vowel nucleus
    let mut coda_start = onset_end;
    let mut vowel_indices = Vec::new();
    while coda_start < chars.len() && is_vowel(chars[coda_start]) {
        vowel_indices.push(coda_start);
        coda_start += 1;
    }

    // Check if any vowel appears after coda -> invalid Vietnamese syllable (e.g., "wasda", "hello")
    for &c in &chars[coda_start..] {
        if is_vowel(c) || is_d_bar(c) {
            return ParsedSyllable {
                onset_end,
                vowel_indices,
                coda_start,
                valid: false,
            };
        }
    }

    let onset_str: String = ascii[..onset_end].iter().collect();
    let vowel_str: String = vowel_indices.iter().map(|&i| ascii[i]).collect();
    let coda_str: String = ascii[coda_start..].iter().collect();

    // Special case: bare `q` without `u` is only valid as a prefix when nothing else follows
    let onset_valid = if onset_str == "q" && vowel_indices.is_empty() && coda_str.is_empty() {
        true
    } else if onset_str == "q" && vowel_str.starts_with('u') {
        true
    } else {
        VALID_ONSETS.contains(&onset_str.as_str())
    };

    // Only allow `đ` when onset is specifically `d` (len 1)
    let dbar_valid = !chars[..onset_end].iter().any(|&c| is_d_bar(c))
        || (onset_end == 1 && is_d_bar(chars[0]));

    let vowel_valid = vowel_indices.is_empty() || VALID_VOWEL_CLUSTERS.contains(&vowel_str.as_str());
    let coda_valid = VALID_CODAS.contains(&coda_str.as_str());

    // Allow slang onsets (z, dz, j) in onset, while vowels/coda remain strictly Vietnamese letters
    let onset_letters_ok = ascii[..onset_end]
        .iter()
        .all(|&c| c.is_ascii_alphabetic() && !matches!(c, 'f' | 'w'));
    let body_letters_ok = ascii[onset_end..]
        .iter()
        .all(|&c| c.is_ascii_alphabetic() && !matches!(c, 'f' | 'j' | 'w' | 'z'));

    let valid = onset_valid && dbar_valid && vowel_valid && coda_valid && onset_letters_ok && body_letters_ok;

    ParsedSyllable {
        onset_end,
        vowel_indices,
        coda_start,
        valid,
    }
}

/// Choose which character index inside `chars` should carry the tone mark.
pub fn choose_tone_target(chars: &[char], parsed: &ParsedSyllable, style: ToneStyle) -> Option<usize> {
    let v = &parsed.vowel_indices;
    if v.is_empty() {
        return None;
    }
    if v.len() == 1 {
        return Some(v[0]);
    }

    let has_coda = parsed.coda_start < chars.len();

    // Rule 1: Prioritize vowel that already has a diacritic (ă, â, ê, ô, ơ, ư).
    // For compound `ươ`, the tone always goes on `ơ` (the second modified vowel).
    let modified: Vec<usize> = v
        .iter()
        .copied()
        .filter(|&idx| {
            decompose_vowel(chars[idx])
                .map(|info| info.vmod != VowelMod::None)
                .unwrap_or(false)
        })
        .collect();

    if modified.len() >= 2 {
        // e.g. ươ -> put tone on ơ
        return Some(modified[1]);
    }
    if modified.len() == 1 {
        // Exception: `ư` in `ưa` without coda -> `ưa` puts tone on `ư` (mưa -> mứa/ngựa),
        // `ư` in `ưu`/`ưi` -> tone on `ư` (cứu, gửi).
        // What about `uơ` where only `ơ` is modified? `ơ` gets tone (thuở).
        // What about `iê`, `yê`, `uô` -> modified vowel gets tone (tiếng, yêu, muốn).
        // What about `oă`, `uâ`, `uyê` -> modified vowel gets tone (hoặc, quần, tuyển).
        return Some(modified[0]);
    }

    if v.len() == 2 {
        let b0 = decompose_vowel(chars[v[0]])?.base;
        let b1 = decompose_vowel(chars[v[1]])?.base;

        // Closed syllable with coda: tone goes on the second vowel (hoàn, toán, quấn, huỳnh)
        if has_coda {
            return Some(v[1]);
        }

        // Open syllable:
        // Ambiguous glides oa, oe, uy depend on Modern vs Traditional style
        let is_ambiguous_glide = matches!(
            (b0, b1),
            (VowelBase::O, VowelBase::A)
                | (VowelBase::O, VowelBase::E)
                | (VowelBase::U, VowelBase::Y)
        );
        if is_ambiguous_glide {
            return match style {
                ToneStyle::Modern => Some(v[1]),
                ToneStyle::Traditional => Some(v[0]),
            };
        }

        // For ia, ua, ưa, ai, ao, au, ay, eo, iu, oi, ui, uu -> always first vowel
        // Special: `uo` without horn yet (while typing `thuong` -> `thương` or `muốn`)
        if matches!((b0, b1), (VowelBase::U, VowelBase::O)) {
            return Some(v[1]);
        }

        return Some(v[0]);
    }

    // 3 vowels (oai, oay, oeo, uay, uya, uyê, uôi, ươi, iêu, yêu, ươu) -> middle vowel
    Some(v[1])
}
