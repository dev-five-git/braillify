use crate::char_struct::CharType;
use crate::rules::RuleMeta;
use crate::rules::context::RuleContext;
use crate::rules::traits::{BrailleRule, Phase, RuleResult};

pub static META: RuleMeta = RuleMeta {
    section: "70",
    subsection: None,
    name: "arrows",
    standard_ref: "2024 Korean Braille Standard, Ch.6 Art.70",
    description: "Directional arrow symbols",
};

const MAPPINGS: &[(char, &str)] = &[
    ('→', "⠒⠕"),
    ('←', "⠪⠒"),
    ('↔', "⠪⠒⠕"),
    ('↓', "⠘⠒⠕"),
    ('↑', "⠰⠒⠕"),
];

fn encode_unicode_cells(unicode: &str) -> Vec<u8> {
    unicode
        .chars()
        .map(crate::unicode::decode_unicode)
        .collect()
}

pub fn is_arrow_symbol(c: char) -> bool {
    MAPPINGS.iter().any(|(candidate, _)| *candidate == c)
}

/// 제54항 — 닫는 괄호와 닫는 따옴표는 앞말에 붙여 쓴다. 국립국어원 점자 상담
/// 192번 회신(2025-04-10 수정)은 이 묶음표 규칙이 제70항의 띄어쓰기보다 먼저
/// 적용된다고 밝혔다: `(거래량 ↓)` 의 닫는 괄호는 화살표 뒤에 붙인다.
///
/// 곧은 따옴표(`"`, `'`)는 여닫는 꼴이 같으므로, 그 뒤에 글자가 더 없을 때만
/// 닫는 따옴표로 본다.
fn closes_enclosure_after_arrow(rest: &[char]) -> bool {
    match rest.first() {
        Some(
            ')' | ']' | '}' | '〉' | '》' | '」' | '』' | '】' | '〕' | '〗' | '〙' | '〛' | '’'
            | '”',
        ) => true,
        Some('"' | '\'') => !rest[1..].iter().any(|c| c.is_alphanumeric()),
        _ => false,
    }
}

pub struct Rule70;

impl BrailleRule for Rule70 {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn phase(&self) -> Phase {
        Phase::CoreEncoding
    }

    fn priority(&self) -> u16 {
        170
    }

    fn matches(&self, ctx: &RuleContext) -> bool {
        matches!(ctx.char_type, CharType::Symbol(c) if is_arrow_symbol(*c))
    }

    fn apply(&self, ctx: &mut RuleContext) -> Result<RuleResult, String> {
        let Some((_, unicode)) = MAPPINGS
            .iter()
            .find(|(candidate, _)| *candidate == ctx.current_char())
        else {
            return Ok(RuleResult::Skip);
        };
        // 제70항은 화살표의 앞뒤를 한 칸씩 띄도록 명시한다. 묵자에
        // 공백이 이미 있으면 별도 Space token이 담당하므로, 같은 token
        // 안에 인접 문자가 있을 때만 누락된 한 칸을 보충한다.
        if ctx.index > 0 && ctx.result.last() != Some(&0) {
            ctx.emit(0);
        }
        let encoded = encode_unicode_cells(unicode);
        ctx.emit_slice(&encoded);
        let rest = &ctx.word_chars[ctx.index + 1..];
        if !rest.is_empty() && !closes_enclosure_after_arrow(rest) {
            ctx.emit(0);
        }
        Ok(RuleResult::Consumed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[rstest::rstest]
    #[case::right_arrow('→', "⠒⠕")]
    #[case::left_arrow('←', "⠪⠒")]
    #[case::left_right_arrow('↔', "⠪⠒⠕")]
    #[case::down_arrow('↓', "⠘⠒⠕")]
    #[case::up_arrow('↑', "⠰⠒⠕")]
    fn encode_arrow_symbol_table(#[case] input: char, #[case] expected: &str) {
        assert_eq!(encode_unicode_cells(expected), encode_enclosed_arrow(input));
    }

    /// 제70항 — 화살표 앞뒤 한 칸은 묵자 공백 유무와 무관하게 보장하며,
    /// 이미 띄어 쓴 공식 예제에는 공백을 중복하지 않는다.
    #[rstest::rstest]
    #[case::tight_both_sides("부산→서울", "⠘⠍⠇⠒⠀⠒⠕⠀⠠⠎⠯")]
    #[case::tight_right_side("←행주대교", "⠪⠒⠀⠚⠗⠶⠨⠍⠊⠗⠈⠬")]
    #[case::tight_left_side("거래량↓", "⠈⠎⠐⠗⠐⠜⠶⠀⠘⠒⠕")]
    #[case::already_spaced("부산 → 서울", "⠘⠍⠇⠒⠀⠒⠕⠀⠠⠎⠯")]
    fn enforces_one_blank_around_arrow(#[case] input: &str, #[case] expected: &str) {
        assert_eq!(crate::encode_to_unicode(input).as_deref(), Ok(expected));
    }

    /// 제54항이 제70항보다 먼저다(국립국어원 점자 상담 192번 회신): 화살표 바로
    /// 뒤의 닫는 괄호·닫는 따옴표는 붙이고, 여는 부호와 그 밖의 부호 앞은 띄운다.
    #[rstest::rstest]
    #[case::round_bracket("(거래량↓)", "⠦⠄⠈⠎⠐⠗⠐⠜⠶⠀⠘⠒⠕⠠⠴")]
    #[case::spaced_arrow_in_bracket("(거래량 ↓)", "⠦⠄⠈⠎⠐⠗⠐⠜⠶⠀⠘⠒⠕⠠⠴")]
    #[case::angle_bracket("〈거래량↓〉", "⠐⠶⠈⠎⠐⠗⠐⠜⠶⠀⠘⠒⠕⠶⠂")]
    #[case::double_quote("“부산→”", "⠦⠘⠍⠇⠒⠀⠒⠕⠴")]
    #[case::straight_double_quote("\"부산→\"", "⠦⠘⠍⠇⠒⠀⠒⠕⠴")]
    #[case::single_quote_then_particle("‘상승↑’이다", "⠠⠦⠇⠶⠠⠪⠶⠀⠰⠒⠕⠴⠄⠕⠊")]
    #[case::comma_stays_spaced("지수↑, 금리", "⠨⠕⠠⠍⠀⠰⠒⠕⠀⠐⠀⠈⠪⠢⠐⠕")]
    fn closing_enclosure_joins_the_arrow(#[case] input: &str, #[case] expected: &str) {
        assert_eq!(crate::encode_to_unicode(input).as_deref(), Ok(expected));
    }

    #[rstest::rstest]
    #[case::closing_round(&[')'], true)]
    #[case::closing_corner(&['」', '이'], true)]
    #[case::straight_quote_at_end(&['"', '.'], true)]
    #[case::straight_quote_opening(&['"', '서', '울', '"'], false)]
    #[case::opening_round(&['(', '가', ')'], false)]
    #[case::letter(&['서'], false)]
    #[case::end_of_word(&[], false)]
    fn recognises_a_closing_enclosure(#[case] rest: &[char], #[case] expected: bool) {
        assert_eq!(closes_enclosure_after_arrow(rest), expected);
    }

    #[test]
    fn apply_skips_non_korean() {
        let mut owned = crate::test_helpers::CtxOwned::for_text("A", false);
        let mut ctx = owned.ctx_at(0);
        let outcome = Rule70.apply(&mut ctx).unwrap();
        assert!(matches!(outcome, RuleResult::Skip));
    }

    fn encode_enclosed_arrow(input: char) -> Vec<u8> {
        let mut owned = crate::test_helpers::CtxOwned::for_text(&input.to_string(), false);
        let mut ctx = owned.ctx_at(0);
        let outcome = Rule70.apply(&mut ctx).unwrap();
        assert!(matches!(outcome, RuleResult::Consumed));
        ctx.result.clone()
    }
}
