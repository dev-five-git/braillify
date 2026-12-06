//! §15 Scansion, Stress and Tone.

use crate::unicode::decode_unicode;

fn cells(s: &str) -> Vec<u8> {
    s.chars().map(decode_unicode).collect()
}

/// §15.1 scansion marks, §15.2 stress marks/schwa and §15.3 tone marks.
///
/// PDF cell mappings (RUEB 2024 §15, lines 8227-8413):
/// - §15.1.1 `|` → `⠸⠳`, `‖` → `⠸⠳⠸⠳`, `/` → `⠸⠌`
/// - §15.2 primary stress `ˈ`/`″` → `⠘⠨⠃`, secondary `ˌ`/`′` → `⠘⠨⠆`, schwa `ə` → `⠸⠢`
/// - §15.3 tone letters: `↑` up step → `⠘⠨⠫`, `↓` down step → `⠘⠨⠮`, `➘` fall → `⠘⠨⠴`,
///   `ˊ` high rising → `⠘⠨⠊`, `ˎ` low falling → `⠘⠨⠢`, `↺` fall-rise → `⠘⠨⠌`
pub fn encode_symbol(c: char) -> Option<Vec<u8>> {
    Some(match c {
        '|' => cells("⠸⠳"),
        '‖' => cells("⠸⠳⠸⠳"),
        '/' => cells("⠸⠌"),
        'ˈ' => cells("⠘⠨⠃"),
        // The modifier-letter prime `ʹ` prints the same light stress mark as `′`.
        '′' | 'ʹ' => cells("⠘⠨⠆"),
        'ˌ' => cells("⠘⠨⠆"),
        '″' => cells("⠘⠨⠃"),
        'ə' => cells("⠸⠢"),
        // §15.3 level tones: the high, mid and low tone letters.
        '˦' => cells("⠘⠨⠉"),
        '˧' => cells("⠘⠨⠒"),
        '˨' => cells("⠘⠨⠤"),
        '➘' => cells("⠘⠨⠴"),
        // §15.3.2 example uses `↗` for low rising in prose (⠘⠨⠔). `ˊ` (modifier
        // acute) is the high-rising tone letter (⠘⠨⠊) — the two arrows share the
        // print glyph shape but differ in tone height per the PDF's own examples.
        '↗' => cells("⠘⠨⠔"),
        'ˊ' => cells("⠘⠨⠊"),
        '↺' => cells("⠘⠨⠌"),
        '↑' => cells("⠘⠨⠫"),
        '↓' => cells("⠘⠨⠮"),
        'ˎ' => cells("⠘⠨⠢"),
        _ => return None,
    })
}

/// §15.2 — print distinguishes the two stresses by weight: a light prime is
/// secondary stress, the same prime in bold is primary stress (`käkʹ` with a bold
/// `ʹ` in the §15.2 pronunciation example). The bold is the mark's own shape, not
/// a §9 typeform, so it takes no typeform indicator.
pub fn bold_stress_mark(c: char) -> Option<Vec<u8>> {
    matches!(c, '′' | 'ʹ' | 'ˈ').then(|| cells("⠘⠨⠃"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[rstest::rstest]
    #[case::prime('′', Some("⠘⠨⠃"))]
    #[case::modifier_prime('ʹ', Some("⠘⠨⠃"))]
    #[case::not_a_stress_mark('?', None)]
    fn reads_a_bold_prime_as_primary_stress(#[case] c: char, #[case] expected: Option<&str>) {
        assert_eq!(bold_stress_mark(c), expected.map(cells));
    }

    /// §15.2: a macron in a pronunciation respelling is vowel length, so the
    /// respelling is not read as §12 early English (which cannot spell `ä`).
    #[test]
    fn encodes_a_pronunciation_respelling() {
        let cells =
            crate::rules::english_ueb::encode_forced("gō käkʹ əs").expect("respelling encodes");
        let shown: String = cells
            .into_iter()
            .map(crate::unicode::encode_unicode)
            .collect();
        assert_eq!(shown, "⠛⠈⠤⠕⠀⠅⠘⠒⠁⠅⠘⠨⠆⠀⠸⠢⠎");
    }

    #[rstest::rstest]
    #[case::primary('ˈ', "⠘⠨⠃")]
    #[case::primary_double_prime('″', "⠘⠨⠃")]
    #[case::secondary('ˌ', "⠘⠨⠆")]
    #[case::secondary_prime('′', "⠘⠨⠆")]
    #[case::schwa('ə', "⠸⠢")]
    #[case::line('|', "⠸⠳")]
    #[case::double_line('‖', "⠸⠳⠸⠳")]
    #[case::scansion_solidus('/', "⠸⠌")]
    #[case::tone_high('˦', "⠘⠨⠉")]
    #[case::tone_mid('˧', "⠘⠨⠒")]
    #[case::tone_low('˨', "⠘⠨⠤")]
    #[case::tone_down('↓', "⠘⠨⠮")]
    #[case::tone_fall('➘', "⠘⠨⠴")]
    #[case::tone_low_rising('↗', "⠘⠨⠔")]
    #[case::tone_high_rising('ˊ', "⠘⠨⠊")]
    #[case::tone_fall_rise('↺', "⠘⠨⠌")]
    #[case::tone_up('↑', "⠘⠨⠫")]
    #[case::tone_low_falling('ˎ', "⠘⠨⠢")]
    fn maps_scansion_stress_tone(#[case] c: char, #[case] expected: &str) {
        assert_eq!(encode_symbol(c), Some(cells(expected)));
    }

    #[test]
    fn unknown_symbol_returns_none() {
        assert_eq!(encode_symbol('x'), None);
    }
}
