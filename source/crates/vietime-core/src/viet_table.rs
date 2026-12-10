#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VowelBase {
    A,
    E,
    I,
    O,
    U,
    Y,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VowelMod {
    None,
    /// ă
    Breve,
    /// â, ê, ô
    Circumflex,
    /// ơ, ư
    Horn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    None = 0,
    /// Sắc (´)
    Acute = 1,
    /// Huyền (`)
    Grave = 2,
    /// Hỏi (̉)
    Hook = 3,
    /// Ngã (~)
    Tilde = 4,
    /// Nặng (.)
    Dot = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VowelInfo {
    pub base: VowelBase,
    pub vmod: VowelMod,
    pub tone: Tone,
    pub upper: bool,
}

/// 12 vowel rows x 6 tones (None, Acute, Grave, Hook, Tilde, Dot) in lowercase NFC
const VOWEL_TABLE: [[char; 6]; 12] = [
    ['a', 'á', 'à', 'ả', 'ã', 'ạ'], // 0: A + None
    ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'], // 1: A + Breve
    ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'], // 2: A + Circumflex
    ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'], // 3: E + None
    ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'], // 4: E + Circumflex
    ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'], // 5: I + None
    ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'], // 6: O + None
    ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'], // 7: O + Circumflex
    ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'], // 8: O + Horn
    ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'], // 9: U + None
    ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'], // 10: U + Horn
    ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'], // 11: Y + None
];

const VOWEL_TABLE_UPPER: [[char; 6]; 12] = [
    ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
    ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
    ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
    ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
    ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
    ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
    ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
    ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
    ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
    ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
    ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
    ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
];

fn row_index(base: VowelBase, vmod: VowelMod) -> Option<usize> {
    match (base, vmod) {
        (VowelBase::A, VowelMod::None) => Some(0),
        (VowelBase::A, VowelMod::Breve) => Some(1),
        (VowelBase::A, VowelMod::Circumflex) => Some(2),
        (VowelBase::E, VowelMod::None) => Some(3),
        (VowelBase::E, VowelMod::Circumflex) => Some(4),
        (VowelBase::I, VowelMod::None) => Some(5),
        (VowelBase::O, VowelMod::None) => Some(6),
        (VowelBase::O, VowelMod::Circumflex) => Some(7),
        (VowelBase::O, VowelMod::Horn) => Some(8),
        (VowelBase::U, VowelMod::None) => Some(9),
        (VowelBase::U, VowelMod::Horn) => Some(10),
        (VowelBase::Y, VowelMod::None) => Some(11),
        _ => None,
    }
}

fn row_to_parts(row: usize) -> (VowelBase, VowelMod) {
    match row {
        0 => (VowelBase::A, VowelMod::None),
        1 => (VowelBase::A, VowelMod::Breve),
        2 => (VowelBase::A, VowelMod::Circumflex),
        3 => (VowelBase::E, VowelMod::None),
        4 => (VowelBase::E, VowelMod::Circumflex),
        5 => (VowelBase::I, VowelMod::None),
        6 => (VowelBase::O, VowelMod::None),
        7 => (VowelBase::O, VowelMod::Circumflex),
        8 => (VowelBase::O, VowelMod::Horn),
        9 => (VowelBase::U, VowelMod::None),
        10 => (VowelBase::U, VowelMod::Horn),
        11 => (VowelBase::Y, VowelMod::None),
        _ => unreachable!(),
    }
}

fn col_to_tone(col: usize) -> Tone {
    match col {
        0 => Tone::None,
        1 => Tone::Acute,
        2 => Tone::Grave,
        3 => Tone::Hook,
        4 => Tone::Tilde,
        5 => Tone::Dot,
        _ => unreachable!(),
    }
}

pub fn compose_vowel(base: VowelBase, vmod: VowelMod, tone: Tone, upper: bool) -> Option<char> {
    let r = row_index(base, vmod)?;
    let c = tone as usize;
    Some(if upper {
        VOWEL_TABLE_UPPER[r][c]
    } else {
        VOWEL_TABLE[r][c]
    })
}

pub fn decompose_vowel(ch: char) -> Option<VowelInfo> {
    for r in 0..12 {
        for c in 0..6 {
            if VOWEL_TABLE[r][c] == ch {
                let (base, vmod) = row_to_parts(r);
                return Some(VowelInfo {
                    base,
                    vmod,
                    tone: col_to_tone(c),
                    upper: false,
                });
            }
            if VOWEL_TABLE_UPPER[r][c] == ch {
                let (base, vmod) = row_to_parts(r);
                return Some(VowelInfo {
                    base,
                    vmod,
                    tone: col_to_tone(c),
                    upper: true,
                });
            }
        }
    }
    None
}

pub fn is_vowel(ch: char) -> bool {
    decompose_vowel(ch).is_some()
}

pub fn make_d_bar(upper: bool) -> char {
    if upper { 'Đ' } else { 'đ' }
}

pub fn is_d_bar(ch: char) -> bool {
    ch == 'đ' || ch == 'Đ'
}

pub fn to_plain_lower_ascii(ch: char) -> char {
    if ch == 'đ' || ch == 'Đ' {
        return 'd';
    }
    if let Some(info) = decompose_vowel(ch) {
        return match info.base {
            VowelBase::A => 'a',
            VowelBase::E => 'e',
            VowelBase::I => 'i',
            VowelBase::O => 'o',
            VowelBase::U => 'u',
            VowelBase::Y => 'y',
        };
    }
    ch.to_ascii_lowercase()
}
