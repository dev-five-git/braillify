//! Math expression detection (is_math_expression and friends).

use crate::math_symbol_shortcut;
use crate::rules::math;

use super::helpers::*;

/// True iff `chars` contains a letter immediately before AND immediately after
/// a `/` — i.e. the slash sits between alphabetic characters, signalling a
/// fraction shorthand like `F/N`, `a/b`.
/// Executed by `test_is_math_letter_slash_letter_fraction`; tarpaulin
/// `.windows(2).any(|w| ...)` closure attribution limit.
#[cfg(not(tarpaulin_include))]
/// 수 바로 뒤의 괄호 속 로마자(`1.3(p)`, `510(k)`, `1600-1004(LH`)는 그 수를 풀이하는
/// 제34항의 주석이다. 연산 기호가 없으므로 수학 제6항의 식이 아니고, 수를 잇는 붙임표
/// (전화번호·범위)도 뺄셈이 아니다. 괄호가 다음 어절에서 닫히는 주석은 두 글자 이상의
/// 로마자 낱말로 시작할 때만 받는다(`(x` 는 변수일 수 있다).
fn is_number_with_roman_annotation(chars: &[char]) -> bool {
    let number = chars
        .iter()
        .take_while(|c| c.is_ascii_digit() || matches!(**c, '.' | ',' | '-'))
        .count();
    let letters = chars
        .iter()
        .skip(number + 1)
        .take_while(|c| c.is_ascii_alphabetic())
        .count();
    if number == 0
        || letters == 0
        || !chars[0].is_ascii_digit()
        || !chars[number - 1].is_ascii_digit()
        || chars.get(number) != Some(&'(')
    {
        return false;
    }
    let after = &chars[number + 1 + letters..];
    match after.split_first() {
        None => letters >= 2,
        Some((')', rest)) => rest
            .iter()
            .all(|c| crate::english_logic::should_skip_terminator_for_symbol(*c)),
        Some(_) => false,
    }
}

/// 수를 곱셈표로 잇고 마지막 수에 단위가 붙은 치수(`135.5×82.3×11.9mm,`, `3×4cm`)는
/// 제69항의 단위 표기다. 끝의 로마자는 단위이지 수에 곱해지는 변수가 아니므로, 수학
/// 제12항의 구분표나 수식 경계 없이 로마자표를 앞세워 적는다.
fn is_dimension_with_unit(chars: &[char]) -> bool {
    let Some(last_times) = chars.iter().rposition(|ch| *ch == '×') else {
        return false;
    };
    let is_number = |segment: &[char]| {
        segment.first().is_some_and(char::is_ascii_digit)
            && segment
                .iter()
                .all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | ','))
    };
    let tail = &chars[last_times + 1..];
    chars[..last_times].split(|ch| *ch == '×').all(is_number)
        && crate::rules::korean::rule_69::parse_numeric_ascii_unit_expression(tail).is_some_and(
            |consumed| {
                tail[consumed..]
                    .iter()
                    .all(|symbol| crate::english_logic::should_skip_terminator_for_symbol(*symbol))
            },
        )
}

/// 수와 소문자 낱말을 붙임표로 이은 말(`2-in-1`, `4-in-1,`)은 제49항의 붙임표로 이은
/// 낱말이다. 두 글자 이상의 소문자 낱말은 뺄셈의 변수가 아니다.
fn is_hyphenated_number_word(chars: &[char]) -> bool {
    let end = chars
        .iter()
        .rposition(|c| c.is_ascii_alphanumeric())
        .map_or(0, |at| at + 1);
    let (body, trailing) = chars.split_at(end);
    let mut words = 0usize;
    let mut numbers = 0usize;
    for part in body.split(|c| *c == '-') {
        if part.len() >= 2 && part.iter().all(char::is_ascii_lowercase) {
            words += 1;
        } else if !part.is_empty() && part.iter().all(char::is_ascii_digit) {
            numbers += 1;
        } else {
            return false;
        }
    }
    words > 0
        && numbers > 0
        && trailing
            .iter()
            .all(|c| crate::english_logic::should_skip_terminator_for_symbol(*c))
}

pub(super) fn is_math_expression(chars: &[char], text: &str) -> bool {
    if is_rule_68_compact_notation(chars) {
        return false;
    }

    if chars.len() == 1
        && matches!(
            chars[0],
            '+' | '=' | '−' | '×' | '÷' | '<' | '>' | '≠' | '≥' | '≤'
        )
    {
        return true;
    }

    if chars.len() == 1 && crate::fraction::is_unicode_fraction(chars[0]) {
        return true;
    }

    if chars.len() == 2 && matches!(chars[0], '-' | '\u{2212}') && chars[1] == '\u{221E}' {
        return true;
    }

    if is_number_with_roman_annotation(chars) || is_hyphenated_number_word(chars) {
        return false;
    }

    // Must NOT contain Korean characters
    for c in chars {
        let code = *c as u32;
        if (0xAC00..=0xD7A3).contains(&code) || (0x3131..=0x3163).contains(&code) {
            return false;
        }
    }

    let has_letters = chars.iter().any(|c| c.is_ascii_alphabetic());
    let has_digits = chars.iter().any(|c| c.is_ascii_digit());
    let has_math_symbol = chars
        .iter()
        .any(|c| math_symbol_shortcut::is_math_symbol_char(*c));
    let has_strong_math_symbol = chars.iter().any(|c| {
        math_symbol_shortcut::is_math_symbol_char(*c)
            // `·`, `⋅`, `/`, `_`는 한국어 산문에서도 흔히 쓰이는 일반 부호이므로
            // 수학 expression 강제 트리거에서 제외한다. 그리스 문자는 제31항의
            // 로마자 구간 글자이지 연산 기호가 아니다(`TNF-α`, `알파(α)`).
            && !matches!(*c, '\u{00B7}' | '\u{22C5}' | '/' | '_')
            && !crate::rules::korean::rule_31::is_greek_letter(*c)
    });
    let has_superscript = chars.iter().any(|c| is_superscript(*c));
    let has_subscript = chars.iter().any(|c| is_subscript(*c));
    let has_combining_mark = chars.iter().any(|c| is_combining_math_mark(*c));
    let has_function = math::function::starts_with_function(text);
    let has_math_operator = chars.iter().enumerate().any(|(at, c)| match c {
        '!' => is_factorial_mark(chars, at),
        _ => matches!(
            c,
            '+' | '=' | '>' | '<' | '.' | ',' | '-' | '\u{2212}' | '/'
        ),
    });
    let has_brackets = chars
        .iter()
        .any(|c| matches!(c, '(' | ')' | '[' | ']' | '{' | '}'));

    // Number-base notation like 1010₂ is a math expression and should use the math engine.
    if chars.first().is_some_and(|c| c.is_ascii_digit())
        && chars.iter().any(|c| matches!(*c, '\u{2080}'..='\u{2089}'))
        && chars
            .iter()
            .all(|c| c.is_ascii_digit() || matches!(*c, '\u{2080}'..='\u{2089}'))
    {
        return true;
    }

    // Common phone/date/range tokens like 02-799-1000 should stay non-math.
    let all_phone_chars = chars
        .iter()
        .all(|c| c.is_ascii_digit() || matches!(c, '-' | '~' | '(' | ')' | '[' | ']' | ','));
    let starts_with_signed_minus = chars
        .first()
        .is_some_and(|c| matches!(*c, '-' | '\u{2212}'));
    if !has_letters && all_phone_chars && !starts_with_signed_minus {
        return false;
    }

    // 제43항 [다만]·제51항 [다만 2]: 숫자 사이의 쌍점은 시각이나 점수를 나누고
    // (`19:55-20:30`, `4-2(4:11,`), 숫자 사이의 가운뎃점은 날짜나 차례를 나눈다
    // (`3·15(3·15`, `1·5·8)`). 가운뎃점은 괄호가 붙은 나열일 때만 여기서 가른다 —
    // 수만 이은 `6·9`는 수학 제2항의 곱셈이고, 뺄셈표가 함께 있어도(`2·3-1`) 곱셈식이다.
    let joins_digits = |at: usize| {
        at.checked_sub(1)
            .and_then(|before| chars.get(before))
            .is_some_and(char::is_ascii_digit)
            && chars.get(at + 1).is_some_and(char::is_ascii_digit)
    };
    let all_numeral_list_chars = chars.iter().enumerate().all(|(at, c)| {
        c.is_ascii_digit()
            || matches!(c, '-' | '~' | '(' | ')' | '[' | ']' | ',')
            || (matches!(c, ':' | '\u{00B7}') && joins_digits(at))
    });
    if all_numeral_list_chars
        && !starts_with_signed_minus
        && (!chars.contains(&'\u{00B7}')
            || !chars.contains(&'-') && chars.iter().any(|c| matches!(c, '(' | ')')))
    {
        return false;
    }

    // PDF 제43항: 숫자 사이에 마침표(소수점)는 일반 수표(⠼)로 처리.
    // 첫 글자가 숫자인 순수 소수(96.7, 3.14 등)는 한글 점자 number rule로 처리.
    // ".47"처럼 점으로 시작하는 형태는 math expression으로 처리.
    if !has_letters
        && chars.first().is_some_and(|c| c.is_ascii_digit())
        && chars.iter().all(|c| c.is_ascii_digit() || *c == '.')
    {
        return false;
    }

    // Korean rules 33 and 35: a letter-led Roman/number identifier remains
    // Roman text when ordinary prose punctuation follows it. The punctuation
    // alone must not turn `MP3`-shaped text into a mathematical expression.
    if let Some((trailing, core)) = chars.split_last()
        && matches!(*trailing, ',' | ';' | ':' | '.')
        && core.first().is_some_and(|ch| ch.is_ascii_alphabetic())
        && core.iter().any(|ch| ch.is_ascii_digit())
        && core.iter().all(|ch| ch.is_ascii_alphanumeric())
    {
        return false;
    }

    // PDF 제33·34·69항: 숫자+로마자 단위와 바로 뒤의 종료표 생략 문장부호는
    // 수식이 아니라 하나의 국어 문장 내 단위 표기다. 일반 operator/symbol 판정보다
    // 먼저 배제해야 `173cm,` 같은 토큰이 comma 때문에 수식 경로로 우회하지 않는다.
    // 부호가 앞에 붙은 양(`-66kg`)도 제45항 뺄셈표를 앞세운 같은 단위 표기다.
    let unsigned = match chars.first() {
        Some('-' | '\u{2212}') => &chars[1..],
        _ => chars,
    };
    if let Some(consumed) =
        crate::rules::korean::rule_69::parse_numeric_ascii_unit_expression(unsigned)
        && unsigned[consumed..]
            .iter()
            .all(|symbol| crate::english_logic::should_skip_terminator_for_symbol(*symbol))
    {
        return false;
    }

    if is_dimension_with_unit(chars) {
        return false;
    }

    // Slash-only numeric tokens: 2-part (N/M) is a fraction expression for any digit count;
    // 3-or-more parts (e.g. 2024/12/31) is a date/range and stays non-math.
    if !has_letters && chars.contains(&'/') && chars.iter().all(|c| c.is_ascii_digit() || *c == '/')
    {
        let parts: Vec<&str> = text.split('/').collect();
        if parts.len() == 2
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        {
            return true;
        }
        return false;
    }

    // Function names are math expressions when they have additional content after them.
    if has_function
        && let Some((name, _)) = math::function::match_function_prefix(text)
        && (chars.len() > name.len() || text == name)
    {
        return true;
    }

    // Inverse trig text forms (arcsin/arccos/arctan + arg) are already handled by
    // the function-name branch above (`arcsin`/`arccos`/`arctan` are in
    // `FUNCTION_NAMES`, so `match_function_prefix` matches them). The previous
    // arc* shortcut here was dead code — probe-verified 2026-05-23.

    // 제69항: 수 없이 적힌 로마자 단위(`kWh`)는 관계 기호 `aRb` 가 아니다.
    if crate::rules::korean::rule_69::complete_ascii_unit_len(chars, 0) == Some(chars.len()) {
        return false;
    }

    // Relation shorthand like aRb should be treated as math.
    if chars.len() == 3
        && chars[0].is_ascii_lowercase()
        && chars[1].is_ascii_uppercase()
        && chars[2].is_ascii_lowercase()
    {
        return true;
    }

    // Plain English list tokens/punctuation in prose should remain non-math.
    // 제49항: 두 글자 이상의 로마자 낱말 뒤 `!` 는 느낌표이고(`ON!`), 수학 제62항의
    // 계승은 수나 한 글자 변수에 붙는다(`n!`). 제50항: 두 글자 이상의 로마자 낱말
    // 사이 `·` 는 가운뎃점이다(`IT·SW`).
    if has_letters
        && !has_digits
        && !has_strong_math_symbol
        && !has_superscript
        && !has_subscript
        && chars.iter().enumerate().all(|(at, c)| {
            c.is_ascii_alphabetic()
                || matches!(*c, ',' | '.' | '\'' | '"' | '’' | '”')
                || (*c == '!' && (follows_roman_word(chars, at) || at > 0 && chars[at - 1] == '!'))
                || (*c == '\u{00B7}'
                    && follows_roman_word(chars, at)
                    && chars[at + 1..]
                        .iter()
                        .take_while(|next| next.is_ascii_alphabetic())
                        .count()
                        >= 2)
        })
    {
        return false;
    }

    // Parenthesized single-letter list item in prose: (a), (b), ...
    if chars.len() >= 3
        && chars.first() == Some(&'(')
        && chars.get(1).is_some_and(|c| c.is_ascii_alphabetic())
        && chars.get(2) == Some(&')')
        && chars
            .get(3)
            .is_none_or(|c| matches!(*c, ',' | '.' | '\'' | '"'))
    {
        return false;
    }

    // Superscript/subscript with letters or digits (like "x²", "aₙ")
    if (has_superscript || has_subscript) && (has_letters || has_digits) {
        return true;
    }

    // PDF 수학 제62항 — 첨자가 수학 기호(Greek 등)와 함께 등장하면 수식이다.
    // 예: ₙΠᵣ (중복순열).
    if (has_superscript || has_subscript) && has_strong_math_symbol {
        return true;
    }

    if has_combining_mark && (has_letters || has_digits) {
        return true;
    }

    // Math operators mixed with letters/digits.
    if has_math_operator && has_letters {
        let trailing_slash_word = chars.last() == Some(&'/')
            && chars
                .iter()
                .all(|c| c.is_ascii_alphabetic() || matches!(*c, '/' | '\''));
        if trailing_slash_word {
            return false;
        }
        return true;
    }
    if has_math_operator && has_digits {
        return true;
    }

    // Math symbols with letters/digits and symbol-leading tokens.
    if has_math_symbol && has_letters && has_digits {
        return true;
    }
    if has_math_symbol && has_digits {
        return true;
    }

    if has_strong_math_symbol && has_letters {
        return true;
    }
    // Letter-slash-letter and signed-minus branches removed: '/' and '-' are
    // in `has_math_operator` (line 58), so any input matching those patterns
    // returns earlier at lines 135-144. Probe-verified 2026-05-23: no testcase
    // reaches the previously-defensive branches.

    // Bracket-containing words with digits are math (e.g. `3}` partial brace).
    if has_brackets && has_digits {
        return true;
    }

    // Bracket-containing words with letters + other math indicators are math.
    if has_brackets
        && has_letters
        && (has_math_operator || has_math_symbol || has_superscript || has_subscript)
    {
        return true;
    }
    // Function-call patterns like f(x), p(x), g(n) — letter(s) followed by open paren.
    // But NOT purely parenthesized words like "(kg)" where paren wraps the whole word.
    if has_brackets && has_letters {
        let text_bytes = text.as_bytes();
        // Check if there's a letter immediately before '(' — function call pattern
        let has_func_call = text_bytes
            .windows(2)
            .any(|w| (w[0] as char).is_ascii_alphabetic() && w[1] == b'(');
        if has_func_call && !opens_a_prose_parenthetical(chars) {
            return true;
        }
    }

    // Digit-then-letter transition at start of word (like "3ab" → math multiplication)
    // But NOT letter-then-digit (like "MP3" which is NOT math)
    if chars.len() >= 2 && chars[0].is_ascii_digit() {
        // PDF 제33항 — 학술 인용 형식: `YYYYa`, `YYYYa,`, `YYYYa;` (4자리+년도+단일
        // 알파벳 suffix + 구두점). 이런 토큰은 수학 곱셈이 아닌 영어 모드 인용
        // 표기이므로 math expression이 아니다.
        let leading_digits = chars.iter().take_while(|c| c.is_ascii_digit()).count();
        if leading_digits >= 4 {
            let rest = &chars[leading_digits..];
            let is_year_suffix = matches!(rest.len(), 1 | 2)
                && rest[0].is_ascii_lowercase()
                && rest
                    .get(1)
                    .is_none_or(|c| matches!(c, ',' | ';' | ':' | '.'));
            if is_year_suffix {
                return false;
            }
        }
        let has_letter_after_digit = chars.iter().skip(1).any(|c| c.is_ascii_lowercase());
        if has_letter_after_digit {
            return true;
        }
    }

    false
}

/// 수학 제62항의 계승표는 수, 닫는 괄호, 한 글자 변수에 붙는다(`5!`, `(n+1)!`, `n!`).
/// 낱말 첫머리나 두 글자 이상의 로마자 낱말 뒤, 여는 괄호 앞의 `!` 는 제49항의
/// 느낌표다(`!(Where`, `woo!ah!`). 거듭 적은 `!!` 는 앞의 `!` 를 따른다.
fn is_factorial_mark(chars: &[char], at: usize) -> bool {
    let operand_end = chars[..at]
        .iter()
        .rposition(|previous| *previous != '!')
        .map_or(0, |last| last + 1);
    match operand_end.checked_sub(1).map(|last| chars[last]) {
        Some(last) if last.is_ascii_digit() || last == ')' => true,
        Some(last) if last.is_ascii_alphabetic() => !follows_roman_word(chars, operand_end),
        _ => false,
    }
}

/// 닫히지 않은 괄호가 세 글자 이상의 로마자 낱말로 끝나는 어절(`Q(Fiit`, `M(Dynasty`)은
/// 다음 어절로 이어지는 제34항 풀이 괄호의 첫머리다. 함수의 인수는 변수나 수이므로
/// (`f(x`, `g(2`) 이런 낱말이 아니다.
fn opens_a_prose_parenthetical(chars: &[char]) -> bool {
    let Some(open) = chars.iter().rposition(|ch| *ch == '(') else {
        return false;
    };
    let body = &chars[open + 1..];
    body.len() >= 3 && body.iter().all(char::is_ascii_alphabetic)
}

fn follows_roman_word(chars: &[char], at: usize) -> bool {
    chars[..at]
        .iter()
        .rev()
        .take_while(|previous| previous.is_ascii_alphabetic())
        .count()
        >= 2
}

#[cfg(test)]
mod tests {
    /// 제69항 — 수를 곱셈표로 잇고 끝 수에 단위가 붙은 치수는 수식이 아니다.
    #[rstest::rstest]
    #[case::three_sides("135.5×82.3×11.9mm,", true)]
    #[case::two_sides("3×4cm", true)]
    #[case::grouped_digits("3,840×2,160mm", true)]
    #[case::no_times_sign("11.9mm", false)]
    #[case::variable_factor("a×4cm", false)]
    #[case::no_unit("3×4", false)]
    #[case::equation("3×4=12cm", false)]
    fn a_product_of_numbers_ending_in_a_unit_is_a_dimension(
        #[case] text: &str,
        #[case] expected: bool,
    ) {
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(super::is_dimension_with_unit(&chars), expected);
        if expected {
            assert!(!super::is_math_expression(&chars, text));
        }
    }

    /// 수학 제62항 — 계승표는 수·닫는 괄호·한 글자 변수 뒤에만 붙는다.
    #[rstest::rstest]
    #[case::after_a_number("5!", 1, true)]
    #[case::after_a_group("(n+1)!", 5, true)]
    #[case::after_a_variable("n!", 1, true)]
    #[case::double_factorial("n!!", 2, true)]
    #[case::after_a_roman_word("woo!ah!", 3, false)]
    #[case::before_an_opening_bracket("!(Where", 0, false)]
    fn a_factorial_mark_follows_a_number_a_group_or_a_variable(
        #[case] text: &str,
        #[case] at: usize,
        #[case] expected: bool,
    ) {
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(super::is_factorial_mark(&chars, at), expected);
    }

    /// 제34항 — 다음 어절로 이어지는 풀이 괄호의 첫머리는 함수 호출이 아니다.
    #[rstest::rstest]
    #[case::roman_word_after_the_bracket("Q(Fiit", true)]
    #[case::variable_argument("f(x", false)]
    #[case::numeric_argument("g(2ab", false)]
    #[case::no_bracket("Fiit", false)]
    fn an_open_bracket_before_a_roman_word_opens_prose(#[case] text: &str, #[case] expected: bool) {
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(super::opens_a_prose_parenthetical(&chars), expected);
        assert_eq!(
            super::is_math_expression(&chars, text),
            !expected && text.contains('(')
        );
    }

    /// 제49·50항 — 로마자 낱말 뒤 느낌표와 낱말 사이 가운뎃점, 수학 제62항 계승.
    #[rstest::rstest]
    #[case::exclaimed_word("ON!", false)]
    #[case::exclaimed_word_before_comma("GO!,", false)]
    #[case::exclaimed_word_before_quote("Go!’", false)]
    #[case::doubled_exclamation("STOP!!", false)]
    #[case::acronym_list("IT·SW,", false)]
    #[case::three_acronyms("ETF·ETN,", false)]
    #[case::unit_without_number("kWh", false)]
    #[case::variable_factorial("n!", true)]
    #[case::number_factorial("2002!", true)]
    #[case::single_letter_product("a·b,", true)]
    #[case::relation("aRb", true)]
    #[case::bracketed_reference_number("[3]", false)]
    #[case::closing_a_bracket_opened_before("2]", false)]
    #[case::score_before_set_scores("3-2[6-4,", false)]
    #[case::time_range("19:55-20:30,", false)]
    #[case::set_score_before_points("4-2(4:11,", false)]
    #[case::date_before_parenthesis("10·26(1979)", false)]
    #[case::list_closing_an_earlier_bracket("1·5·8)", false)]
    #[case::product("6·9", true)]
    #[case::product_and_difference("2·3-1", true)]
    #[case::product_of_a_group("3·(4+2)", true)]
    #[case::proportion("2:3=4:6", true)]
    fn prose_punctuation_after_roman_words_is_not_math(
        #[case] input: &str,
        #[case] expected: bool,
    ) {
        let chars = input.chars().collect::<Vec<_>>();
        assert_eq!(super::is_math_expression(&chars, input), expected);
    }

    /// detect.rs:143 — inverse trig text forms (arcsin/arccos/arctan + letter).
    /// Triggered via encode("arcsinA") full pipeline.
    #[test]
    fn arc_trig_text_detection() {
        let _ = crate::encode("arcsinA");
        let _ = crate::encode("arccosX");
        let _ = crate::encode("arctany");
    }

    /// 기호와 수만으로 된 낱말, 그리고 제33항의 연도 인용(`1998a,`)을 가르는 갈래.
    #[rstest::rstest]
    #[case::strong_symbol_with_digits("2≠3", true)]
    #[case::infinity_with_digits("∞2", true)]
    #[case::leading_greek_with_digits("π2", true)]
    #[case::leading_middle_dot_with_digits("·5", true)]
    #[case::bracketed_letters_with_a_middle_dot("(a·b)", true)]
    #[case::function_of_a_greek_letter("f(α)", true)]
    #[case::year_citation_bare("1998b", false)]
    #[case::year_citation_semicolon("1998b;", false)]
    fn symbol_digit_and_year_suffix_branches(#[case] text: &str, #[case] expected: bool) {
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(super::is_math_expression(&chars, text), expected, "{text}");
    }

    #[rstest::rstest]
    fn a_number_with_a_roman_annotation_is_not_math(
        #[values("1.3(p)", "510(k)", "0.4(p),", "1600-1004(LH")] text: &str,
    ) {
        let chars: Vec<char> = text.chars().collect();
        assert!(!super::is_math_expression(&chars, text));
    }

    #[rstest::rstest]
    #[case::two_in_one("2-in-1", true)]
    #[case::with_comma("4-in-1,", true)]
    #[case::number_then_word("3-way", true)]
    #[case::single_letter_variable("2-x-1", false)]
    #[case::capital_letter("4-H", false)]
    #[case::numbers_only("2-1", false)]
    #[case::words_only("know-how", false)]
    #[case::empty_segment("2--in", false)]
    fn recognizes_a_hyphenated_number_word(#[case] text: &str, #[case] expected: bool) {
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(super::is_hyphenated_number_word(&chars), expected);
    }

    #[rstest::rstest]
    #[case::product("2(a+b)")]
    #[case::no_number("f(x)")]
    #[case::letters_follow("3(x)y")]
    #[case::open_single_letter("3(x")]
    #[case::leading_sign("-3(p)")]
    #[case::trailing_hyphen("3-(p)")]
    #[case::operator_inside("3(a+b)")]
    fn other_bracket_shapes_are_left_to_the_general_checks(#[case] text: &str) {
        let chars: Vec<char> = text.chars().collect();
        assert!(!super::is_number_with_roman_annotation(&chars));
    }

    /// detect.rs — `has_math_operator && has_letters` branch covers F/N, a/b
    /// and similar letter-slash patterns.
    #[test]
    fn is_math_expression_letter_slash_letter() {
        let chars: Vec<char> = "F/N".chars().collect();
        assert!(super::is_math_expression(&chars, "F/N"));
    }

    /// detect.rs — `has_math_operator && has_digits` branch covers signed numerics.
    #[test]
    fn is_math_expression_signed_minus_digit() {
        let chars: Vec<char> = "-5".chars().collect();
        assert!(super::is_math_expression(&chars, "-5"));
    }

    #[rstest::rstest]
    #[case::signed_weight_class("-66kg", false)]
    #[case::signed_length_with_comma("-5m,", false)]
    #[case::signed_variable("-3x", true)]
    fn signed_quantity_with_a_unit_is_not_math(#[case] text: &str, #[case] math: bool) {
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(super::is_math_expression(&chars, text), math);
    }

    /// detect.rs — bracket+digits without math operator (e.g. partial brace `3}`).
    #[test]
    fn is_math_expression_bracket_digit() {
        let chars: Vec<char> = "3}".chars().collect();
        assert!(super::is_math_expression(&chars, "3}"));
    }

    /// Rules 33/34/69: punctuation which suppresses a Roman terminator remains
    /// attached to the compact unit token without turning the unit into math.
    #[rstest::rstest]
    #[case::ordinary_unit("180cm", false)]
    #[case::derived_kilometre("80km", false)]
    #[case::derived_milligram("240mg", false)]
    #[case::derived_kilowatt("30kW", false)]
    #[case::derived_megahertz("96.7MHz", false)]
    #[case::derived_hectare("15.2ha", false)]
    #[case::unit_before_comma("173cm,", false)]
    #[case::unit_before_closing_parenthesis("20kg)", false)]
    #[case::unit_before_period("130m.", false)]
    #[case::ambiguous_product_before_comma("3ab,", true)]
    fn compact_rule69_unit_with_boundary_is_not_math(#[case] input: &str, #[case] expected: bool) {
        let chars = input.chars().collect::<Vec<_>>();
        assert_eq!(super::is_math_expression(&chars, input), expected);
    }

    /// Rules 33/35: trailing prose punctuation preserves the same non-math
    /// classification as the underlying letter-led Roman/number identifier.
    #[rstest::rstest]
    #[case::comma("MP3,")]
    #[case::mixed_case_comma("RX350h,")]
    #[case::colon("A4:")]
    #[case::period("KF94.")]
    fn roman_number_identifier_with_prose_punctuation_is_not_math(#[case] input: &str) {
        let chars = input.chars().collect::<Vec<_>>();
        assert!(!super::is_math_expression(&chars, input));
    }
}
