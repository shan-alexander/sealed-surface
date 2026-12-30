//! Canonical composition for painting. Borrowed text is traversed without
//! allocating; the original text remains in the viewed grid and copied output.

use std::str::Chars;

const N: usize = 59;

/// Unicode canonical decompositions of the supported glyphs:
/// (ASCII base, combining mark minus U+0300, composed character).
const SOURCE: [(char, u16, u16); N] = [
    ('=', 0x38, 0x2260),
    ('A', 0x00, 0x00C0),
    ('A', 0x01, 0x00C1),
    ('A', 0x02, 0x00C2),
    ('A', 0x03, 0x00C3),
    ('A', 0x08, 0x00C4), // ≠ÀÁÂÃÄ
    ('A', 0x0A, 0x00C5),
    ('C', 0x27, 0x00C7),
    ('E', 0x00, 0x00C8),
    ('E', 0x01, 0x00C9),
    ('E', 0x02, 0x00CA),
    ('E', 0x08, 0x00CB), // ÅÇÈÉÊË
    ('I', 0x00, 0x00CC),
    ('I', 0x01, 0x00CD),
    ('I', 0x02, 0x00CE),
    ('I', 0x08, 0x00CF),
    ('N', 0x03, 0x00D1),
    ('O', 0x00, 0x00D2), // ÌÍÎÏÑÒ
    ('O', 0x01, 0x00D3),
    ('O', 0x02, 0x00D4),
    ('O', 0x03, 0x00D5),
    ('O', 0x08, 0x00D6),
    ('S', 0x0C, 0x0160),
    ('U', 0x00, 0x00D9), // ÓÔÕÖŠÙ
    ('U', 0x01, 0x00DA),
    ('U', 0x02, 0x00DB),
    ('U', 0x08, 0x00DC),
    ('Y', 0x01, 0x00DD),
    ('Y', 0x08, 0x0178),
    ('Z', 0x0C, 0x017D), // ÚÛÜÝŸŽ
    ('a', 0x00, 0x00E0),
    ('a', 0x01, 0x00E1),
    ('a', 0x02, 0x00E2),
    ('a', 0x03, 0x00E3),
    ('a', 0x08, 0x00E4),
    ('a', 0x0A, 0x00E5), // àáâãäå
    ('c', 0x27, 0x00E7),
    ('e', 0x00, 0x00E8),
    ('e', 0x01, 0x00E9),
    ('e', 0x02, 0x00EA),
    ('e', 0x08, 0x00EB),
    ('i', 0x00, 0x00EC), // çèéêëì
    ('i', 0x01, 0x00ED),
    ('i', 0x02, 0x00EE),
    ('i', 0x08, 0x00EF),
    ('n', 0x03, 0x00F1),
    ('o', 0x00, 0x00F2),
    ('o', 0x01, 0x00F3), // íîïñòó
    ('o', 0x02, 0x00F4),
    ('o', 0x03, 0x00F5),
    ('o', 0x08, 0x00F6),
    ('s', 0x0C, 0x0161),
    ('u', 0x00, 0x00F9),
    ('u', 0x01, 0x00FA), // ôõöšùú
    ('u', 0x02, 0x00FB),
    ('u', 0x08, 0x00FC),
    ('y', 0x01, 0x00FD),
    ('y', 0x08, 0x00FF),
    ('z', 0x0C, 0x017E), // ûüýÿž
];

const COLS: usize = 9;

struct Tables {
    /// Column for each combining mark U+0300..=U+033F; COLS if unsupported.
    mark_cols: [u8; 64],
    /// One row per ASCII base, indexed by its low six bits. Zero means no glyph.
    composed: [[u16; COLS]; 64],
}

/// Direct lookup built at compile time. '=' and the letters have distinct
/// low six bits; other base characters are rejected before the lookup.
static TABLES: Tables = {
    let mut t = Tables {
        mark_cols: [COLS as u8; 64],
        composed: [[0; COLS]; 64],
    };
    t.mark_cols[0x00] = 0;
    t.mark_cols[0x01] = 1;
    t.mark_cols[0x02] = 2;
    t.mark_cols[0x03] = 3;
    t.mark_cols[0x08] = 4;
    t.mark_cols[0x0A] = 5;
    t.mark_cols[0x0C] = 6;
    t.mark_cols[0x27] = 7;
    t.mark_cols[0x38] = 8;
    let mut i = 0;
    while i < N {
        let (base, mark, composed) = SOURCE[i];
        t.composed[base as usize & 63][t.mark_cols[mark as usize] as usize] = composed;
        i += 1;
    }
    t
};

#[inline]
fn compose(base: char, mark: char) -> Option<char> {
    if !(base.is_ascii_alphabetic() || base == '=') {
        return None;
    }
    let m = (mark as u32).wrapping_sub(0x300) as usize;
    let &col = TABLES.mark_cols.get(m)?;
    let &value = TABLES.composed[base as usize & 63].get(usize::from(col))?;
    if value == 0 {
        None
    } else {
        char::from_u32(u32::from(value))
    }
}

/// Characters to paint, one per glyph cell.
#[derive(Clone)]
pub(crate) struct Glyphs<'a> {
    chars: Chars<'a>,
}

impl Iterator for Glyphs<'_> {
    type Item = char;

    #[inline]
    fn next(&mut self) -> Option<char> {
        let base = self.chars.next()?;
        // Every supported combining mark (U+0300..=U+033F) starts with 0xCC.
        if self.chars.as_str().as_bytes().first() == Some(&0xCC) {
            let mut rest = self.chars.clone();
            if let Some(mark) = rest.next() {
                if let Some(composed) = compose(base, mark) {
                    self.chars = rest;
                    return Some(composed);
                }
            }
        }
        Some(base)
    }
}

#[inline]
pub(crate) fn glyphs(s: &str) -> Glyphs<'_> {
    Glyphs { chars: s.chars() }
}

/// Whether `s` may contain a supported combining mark. Every supported mark
/// (U+0300..=U+033F) is encoded with the lead byte 0xCC, which never occurs as
/// a UTF-8 continuation byte.
#[inline]
pub(crate) fn may_have_marks(s: &str) -> bool {
    s.as_bytes().contains(&0xCC)
}

/// Number of glyph cells painted for `s`.
#[inline]
pub(crate) fn painted_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    let len = bytes.len();

    #[inline(always)]
    fn word(bytes: &[u8], at: usize) -> u64 {
        match bytes.get(at..at + 8) {
            Some(b) => {
                let mut a = [0u8; 8];
                a.copy_from_slice(b);
                u64::from_le_bytes(a)
            }
            None => 0,
        }
    }

    #[inline(always)]
    fn half(bytes: &[u8], at: usize) -> u64 {
        match bytes.get(at..at + 4) {
            Some(&[a, b, c, d]) => u64::from(u32::from_le_bytes([a, b, c, d])),
            _ => 0,
        }
    }

    /// Fill unused high bytes with UTF-8 continuation bytes, which count as
    /// neither characters nor combining marks. `valid` is 1..=7.
    #[inline(always)]
    fn pad(w: u64, valid: usize) -> u64 {
        w | ((!0u64).wrapping_shl((valid * 8) as u32) & 0x8080_8080_8080_8080)
    }

    let mut count = 0usize;
    let mut found = 0u64;
    macro_rules! scan {
        ($w:expr) => {{
            let w: u64 = $w;
            let x = w ^ 0xCCCC_CCCC_CCCC_CCCC;
            found |= x.wrapping_sub(0x0101_0101_0101_0101) & !x & 0x8080_8080_8080_8080;
            count += 8 - (w & !(w << 1) & 0x8080_8080_8080_8080).count_ones() as usize;
        }};
    }

    if len < 4 {
        for &b in bytes {
            count += usize::from((b & 0xC0) != 0x80);
            found |= u64::from(b == 0xCC);
        }
    } else if len < 8 {
        let lo = half(bytes, 0);
        let hi = half(bytes, len - 4);
        let w = lo | ((hi >> ((8 - len) * 8)) << 32);
        scan!(pad(w, len));
    } else if len <= 16 {
        let first = word(bytes, 0);
        let (second, total) = if len == 8 {
            (0u64, 8usize)
        } else if len == 16 {
            (word(bytes, 8), 16usize)
        } else {
            let k = len - 8;
            (pad(word(bytes, len - 8) >> ((8 - k) * 8), k), 16usize)
        };
        let x = first ^ 0xCCCC_CCCC_CCCC_CCCC;
        let y = second ^ 0xCCCC_CCCC_CCCC_CCCC;
        let h = 0x8080_8080_8080_8080;
        found |= x.wrapping_sub(0x0101_0101_0101_0101) & !x & h;
        found |= y.wrapping_sub(0x0101_0101_0101_0101) & !y & h;
        // Pack both words' continuation bits so one population count covers both.
        let c1 = (first & !(first << 1) & h) >> 7;
        let c2 = (second & !(second << 1) & h) >> 7;
        count = total - (c1 | (c2 << 1)).count_ones() as usize;
    } else {
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            scan!(word(chunk, 0));
        }
        if !chunks.remainder().is_empty() {
            let k = chunks.remainder().len();
            let w = word(bytes, len - 8) >> ((8 - k) * 8);
            scan!(pad(w, k));
        }
    }

    if found != 0 {
        count - merged(bytes)
    } else {
        count
    }
}

/// For each combining mark, the ASCII bases (bit index) that compose with it.
static MERGE_MASKS: [u64; 64] = {
    let mut masks = [0u64; 64];
    let mut i = 0;
    while i < N {
        let (base, mark, _) = SOURCE[i];
        masks[mark as usize] |= 1u64 << (base as usize & 63);
        i += 1;
    }
    masks
};

/// Count the marks that merge into the preceding ASCII character.
#[cold]
fn merged(bytes: &[u8]) -> usize {
    let mut n = 0;
    let mut i = 1;
    while i + 1 < bytes.len() {
        if bytes[i] == 0xCC {
            let base = bytes[i - 1];
            if base.is_ascii_alphabetic() || base == b'=' {
                let mark = usize::from(bytes[i + 1] & 0x3F);
                n += ((MERGE_MASKS[mark] >> (base & 63)) & 1) as usize;
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_composition_is_one_glyph() {
        for (base, mark, composed) in SOURCE {
            let mark = char::from_u32(0x300 + u32::from(mark)).unwrap();
            let composed = char::from_u32(u32::from(composed)).unwrap();
            let text: String = [base, mark].into_iter().collect();
            assert_eq!(glyphs(&text).collect::<Vec<_>>(), vec![composed]);
            assert_ne!(super::super::glyph(composed), super::super::MISSING);
            assert_eq!(painted_len(&text), 1);
        }
    }
    #[test]
    fn painted_len_matches_glyphs_at_every_word_boundary() {
        for prefix in 0..40 {
            for suffix in [
                "",
                "a",
                "\u{e9}",
                "\u{4e2d}",
                "\u{1f600}",
                "e\u{301}",
                "\u{301}",
                "q\u{301}",
                "e\u{301}\u{301}",
                "=\u{338}",
                "e\u{36f}",
            ] {
                let mut text = "a".repeat(prefix);
                text.push_str(suffix);
                assert_eq!(painted_len(&text), glyphs(&text).count(), "{text:?}");
                text.push_str("\u{e9}e\u{300}z");
                assert_eq!(painted_len(&text), glyphs(&text).count(), "{text:?}");
                assert!(may_have_marks("e\u{301}"));
            }
        }
        for text in ["", "ascii", "\u{e9}\u{e0}\u{4e2d}", "\u{1f600}"] {
            assert!(!may_have_marks(text), "{text:?}");
        }
    }
}
