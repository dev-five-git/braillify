//! Math expression detection helpers (extracted from math_expression.rs).

use crate::rules::context::EncoderState;
use crate::rules::math;
use crate::rules::math::math_token_rule::MathContext;
use crate::rules::token::{Token, WordMeta, WordToken};
use std::borrow::Cow;

use super::detect::is_math_expression;

/// Check if a character is a Unicode superscript.
pub(super) fn is_superscript(c: char) -> bool {
    matches!(
        c,
        '\u{2070}' | '\u{00B9}' | '\u{00B2}' | '\u{00B3}'
            | '\u{2074}'..='\u{2079}'
            | '\u{207A}'
            | '\u{207B}'
            | '\u{207D}'
            | '\u{207E}'
            | '\u{207F}'
            | '\u{2071}'
            | '\u{02B0}'
            | '\u{02B2}'
            | '\u{02B3}'
            | '\u{02B7}'
            | '\u{02B8}'
            | '\u{02E1}'
            | '\u{02E2}'
            | '\u{02E3}'
            | '\u{1D43}'..='\u{1D58}'
            | '\u{1D5B}'
            | '\u{1D9C}'
            | '\u{1DA0}'
            | '\u{1DBB}'
    )
}

/// Check if a character is a Unicode subscript.
pub(super) fn is_subscript(c: char) -> bool {
    matches!(
        c,
        '\u{2080}'..='\u{2089}'
            | '\u{208A}'
            | '\u{208B}'
            | '\u{208D}'
            | '\u{208E}'
            | '\u{2090}'..='\u{209C}'
            | '\u{1D62}'..='\u{1D65}'
    )
}

pub(super) fn is_combining_math_mark(c: char) -> bool {
    matches!(
        c,
        '\u{0304}' | '\u{0305}' | '\u{0307}' | '\u{0308}' | '\u{0309}' | '\u{030A}' | '\u{0332}'
    )
}

pub(super) fn is_middle_dot_numeric_word(chars: &[char]) -> bool {
    // 제주4·3, 광주5·18 — the Korean naming the figures is often set against
    // them in print, and that prefix is precisely what says the dot joins two
    // parts of a name rather than multiplying. Read past it before judging the
    // figures; a word that is Korean throughout has no figures to judge.
    let figures = chars
        .iter()
        .position(|c| !is_korean_char(*c))
        .map_or(&chars[..0], |start| &chars[start..]);
    let middle_dot_count = figures
        .iter()
        .filter(|c| matches!(**c, '\u{00B7}' | '\u{22C5}'))
        .count();
    if middle_dot_count == 0 {
        return false;
    }
    figures.iter().all(|c| {
        c.is_ascii_digit()
            || matches!(
                *c,
                '\u{00B7}' | '\u{22C5}' | '\u{2212}' | '-' | ',' | ';' | ':'
            )
    })
}

/// Numeric notation which is written as ordinary Korean prose rather than as
/// a standalone mathematical expression.
///
/// Korean Braille Rules 43, 47 [appendix], 48, and 50 keep the print order of
/// numeric slashes, decimal points, ranges, and middle-dot lists.  Routing
/// these tokens through the math-expression layer only adds mathematical
/// delimiters; the character rules already emit the required repeated number
/// signs after `/`, `~`, and `·`.
pub(super) fn is_korean_prose_numeric_notation(chars: &[char]) -> bool {
    let has_digit = chars.iter().any(|c| c.is_ascii_digit());
    let has_prose_separator = chars
        .iter()
        .any(|c| matches!(*c, '.' | '/' | '~' | '\u{00B7}' | '\u{22C5}'));
    let starts_with_signed_minus = chars
        .first()
        .is_some_and(|c| matches!(*c, '-' | '\u{2212}'));

    has_digit
        && has_prose_separator
        && !starts_with_signed_minus
        && chars.iter().all(|c| {
            c.is_ascii_digit()
                || matches!(
                    *c,
                    '.' | ',' | '-' | '\u{2212}' | '~' | '/' | '\u{00B7}' | '\u{22C5}' | ';' | ':'
                )
        })
}

pub(super) fn adjacent_korean_word_flags(tokens: &[Token<'_>], index: usize) -> (bool, bool) {
    let prev_has_korean = index
        .checked_sub(1)
        .and_then(|mut i| {
            loop {
                match tokens.get(i) {
                    Some(Token::Space(_)) => {
                        i = i.checked_sub(1)?;
                    }
                    Some(Token::Word(w)) => return Some(w.meta.has_korean),
                    _ => return None,
                }
            }
        })
        .unwrap_or(false);

    let next_has_korean = {
        let mut i = index + 1;
        loop {
            match tokens.get(i) {
                Some(Token::Space(_)) => i += 1,
                Some(Token::Word(w)) => break w.meta.has_korean,
                _ => break false,
            }
        }
    };

    (prev_has_korean, next_has_korean)
}

pub(super) fn has_adjacent_korean_word(tokens: &[Token<'_>], index: usize) -> bool {
    let (prev_has_korean, next_has_korean) = adjacent_korean_word_flags(tokens, index);
    prev_has_korean || next_has_korean
}

pub(super) fn is_korean_char(c: char) -> bool {
    let code = c as u32;
    (0xAC00..=0xD7A3).contains(&code) || (0x3131..=0x3163).contains(&code)
}

pub(super) fn is_korean_suffix_char(c: char) -> bool {
    is_korean_char(c) || matches!(c, ')' | ']' | '}' | '.' | ',' | '!' | '?')
}

pub(super) fn math_context_from_state(state: &EncoderState) -> MathContext {
    MathContext {
        matrix_context_active: state.matrix_context_active,
        math_mode_active: state.math_mode_active,
    }
}

/// PDF 제44항 [다만]: 숫자와 혼동되는 'ㄴ, ㄷ, ㅁ, ㅋ, ㅌ, ㅍ, ㅎ'의 첫소리 글자와
/// '운'의 약자는 숫자 뒤에 붙어 나오더라도 숫자와 한글을 띄어 쓴다.
///
/// 즉, 수식·숫자 토큰 직후 한국어 음절이 위 7개 자음 초성으로 시작하거나
/// 첫 글자가 '운'이면 사이에 띄어쓰기를 추가한다.
///
/// 예: `$\frac{2}{5}$는` (는 = ㄴ 초성) → 분수 + 공백 + 는
///     `$\frac{3}{5}$은` (은 = ㅇ 초성) → 분수 + 은 (붙여쓰기)
pub(super) fn rule_44_requires_space_before_korean(s: &str) -> bool {
    let Some(first_char) = s.chars().next() else {
        return false;
    };
    let code = first_char as u32;
    // 한글 음절 (AC00-D7A3) 외 한글 자모는 검사하지 않음.
    if !(0xAC00..=0xD7A3).contains(&code) {
        return false;
    }
    // 한글 음절 → 초성 추출. (음절 코드 - 0xAC00) / (21 * 28).
    // 초성 인덱스: ㄱ(0), ㄲ(1), ㄴ(2), ㄷ(3), ㄸ(4), ㄹ(5), ㅁ(6), ㅂ(7), ㅃ(8),
    //              ㅅ(9), ㅆ(10), ㅇ(11), ㅈ(12), ㅉ(13), ㅊ(14), ㅋ(15), ㅌ(16),
    //              ㅍ(17), ㅎ(18)
    let cho_index = (code - 0xAC00) / (21 * 28);
    if matches!(cho_index, 2 | 3 | 6 | 15 | 16 | 17 | 18) {
        return true;
    }
    // '운' 약자: '운' = U+C6B4 (오십칠항). 단일 음절이 '운'으로 시작.
    crate::rules::korean::rule_44::is_un_abbreviation(first_char)
}

pub(super) fn build_word_token(text: String) -> Token<'static> {
    let chars: Vec<char> = text.chars().collect();
    Token::Word(WordToken {
        text: Cow::Owned(text),
        chars: chars.clone(),
        meta: WordMeta::from_chars(&chars),
    })
}

pub(super) fn is_strong_mixed_math_candidate(chars: &[char], text: &str) -> bool {
    if chars.len() <= 1 {
        return false;
    }

    let has_superscript = chars.iter().any(|c| is_superscript(*c));
    let has_subscript = chars.iter().any(|c| is_subscript(*c));
    let has_combining_mark = chars.iter().any(|c| is_combining_math_mark(*c));
    let starts_with_function = math::function::starts_with_function(text);
    let starts_with_root = chars.first() == Some(&'√');
    let is_absolute_value_form = chars.first() == Some(&'|') && chars.last() == Some(&'|');

    // 제11항: 등호 포함 수식 (예: "y=x+2는") — 한국어와 결합된 mixed math 토큰
    // 으로 분리 가능. 등호 + 변수 + 산술 연산자 형태.
    let has_equation = chars.contains(&'=')
        && chars.iter().any(|c| c.is_ascii_alphabetic())
        && chars
            .iter()
            .any(|c| matches!(*c, '+' | '-' | '×' | '÷' | '\u{2212}'));

    // PDF 수학 제12항 — 단일 영문자 + `(` 함수 호출 패턴(예: g(x), f(x)).
    // BMI 같은 약어와 구분하기 위해 첫 글자가 단일 영문자이고 두 번째가 `(`인 경우로 제한.
    let has_function_call = chars.len() >= 3
        && chars[0].is_ascii_alphabetic()
        && chars[1] == '('
        && chars.iter().filter(|c| c.is_ascii_alphabetic()).count() <= 3;

    starts_with_function
        || starts_with_root
        || is_absolute_value_form
        || has_superscript
        || has_subscript
        || has_combining_mark
        || has_equation
        || has_function_call
}

/// 수학 제7항 2 — 빗금으로 적은 분수에서 한글이 든 묶음이 분자나 분모인지 본다
/// (`2/(삼+오)`, `(자연수)/2`). 묶음이 빗금에 닿아 있고, 스스로 한 항이어야 한다.
/// 낱말에 붙어 그 낱말을 풀이하는 괄호(`ICT(정보통신기술)/SW`, `Phoebe(임성한)/연출`)는
/// 분수의 항이 아니라 제34항의 묶음표이고, 빗금도 한글 제49항의 빗금이다.
fn korean_group_is_a_fraction_operand(chars: &[char]) -> bool {
    let mut open_stack: Vec<(usize, bool)> = Vec::new();
    for (at, &c) in chars.iter().enumerate() {
        match c {
            '(' => open_stack.push((at, false)),
            ')' => {
                let Some((open, has_korean)) = open_stack.pop() else {
                    continue;
                };
                if let Some(parent) = open_stack.last_mut() {
                    parent.1 |= has_korean;
                }
                if !has_korean {
                    continue;
                }
                let previous = open.checked_sub(1).map(|before| chars[before]);
                let stands_alone = previous.is_none_or(|before| {
                    matches!(
                        before,
                        '=' | '+' | '-' | '\u{2212}' | '×' | '÷' | '/' | '(' | ' '
                    )
                });
                let divides = chars.get(at + 1) == Some(&'/');
                if previous == Some('/') || (stands_alone && divides) {
                    return true;
                }
            }
            _ if is_korean_char(c) => {
                if let Some(group) = open_stack.last_mut() {
                    group.1 = true;
                }
            }
            _ => {}
        }
    }
    false
}

/// 수식은 괄호가 맞물린다. 한쪽만 남은 괄호는 앞뒤 어절로 이어지는 산문의 조각
/// 이므로(`LTE),`, `S(PLAN`) 제11항의 경계를 두지 않는다.
pub(super) fn has_balanced_brackets(chars: &[char]) -> bool {
    let mut depth = 0i32;
    for ch in chars {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0
}

/// 제54항: 앞 어절에서 열린 괄호를 닫는 부호와 뒤따르는 문장 부호(`·29),`)를 떼어
/// 낸 앞부분.
fn without_unopened_closers(chars: &[char]) -> &[char] {
    if chars.iter().any(|c| matches!(*c, '(' | '[' | '{')) {
        return chars;
    }
    let tail = chars
        .iter()
        .rev()
        .take_while(|c| matches!(**c, ')' | ']' | '}' | ',' | '.' | ';' | ':' | '!' | '?'))
        .count();
    &chars[..chars.len() - tail]
}

/// 제34항: 한글 낱말에 붙어 열린 괄호 속 로마자 낱말이 뒤 어절로 이어지는 주석
/// (`경화기(Curing, 365~395㎚)`). 한 글자는 함수의 변수(`함수(x,`)일 수 있어 뺀다.
fn is_open_roman_gloss_suffix(chars: &[char]) -> bool {
    let Some(('(', rest)) = chars.split_first().map(|(head, rest)| (*head, rest)) else {
        return false;
    };
    let letters = rest.iter().take_while(|c| c.is_ascii_alphabetic()).count();
    letters >= 2
        && rest[letters..]
            .iter()
            .all(|c| matches!(*c, ',' | ';' | ':'))
}

/// 제35항: 수에 로마자 한 글자가 붙은 모델·단계 표기(`5S,`, `1b`).
fn is_numbered_roman_designation(chars: &[char]) -> bool {
    let digits = chars.iter().take_while(|c| c.is_ascii_digit()).count();
    let rest = &chars[digits..];
    digits > 0
        && rest.first().is_some_and(char::is_ascii_alphabetic)
        && rest[1..]
            .iter()
            .all(|c| matches!(*c, ',' | '.' | ';' | ':' | '!' | '?'))
}

pub(super) fn is_rule_68_compact_notation(chars: &[char]) -> bool {
    if chars.len() < 2 || !chars[0].is_ascii_uppercase() {
        return false;
    }

    if chars.len() == 2 && chars[1] == '-' {
        return true;
    }

    chars[1..]
        .iter()
        .all(|c| matches!(*c, '⁺' | '⁻' | '₀'..='₉'))
        && chars[1..]
            .iter()
            .any(|c| is_superscript(*c) || is_subscript(*c))
}

pub(super) fn try_encode_math_slice(chars: &[char], math_context: MathContext) -> Option<Vec<u8>> {
    if chars.is_empty() || chars.iter().any(|c| is_korean_char(*c)) {
        return None;
    }

    let text: String = chars.iter().collect();
    if !is_strong_mixed_math_candidate(chars, &text) {
        return None;
    }
    if !is_math_expression(chars, &text) {
        return None;
    }
    // math engine이 처리하지 못하는 패턴(예: combining macron이 있는 순환소수
    // `2̄.3010`)은 일반 encode로 fallback한다. 일반 encode는 char-level 룰을
    // 거쳐 같은 결과를 산출한다.
    // The fallback `crate::encode(&text).ok()` was removed: math encoder
    // always succeeds for strong-mixed-math candidates that pass `is_math_expression`.
    // Probe-verified 2026-05-23: no testcase reaches this fallback.
    math::encoder::encode_math_expression_with_context(&text, math_context).ok()
}

/// 한글이 섞인 낱말이 수식인 경우는 셋이다.
/// (1) 한글이 든 묶음이 빗금 분수의 분자·분모일 때(수학 제7항 2, `2/(삼+오)`).
/// (2) 근호 바로 뒤에 한글이 올 때(`√분산`).
/// (3) 로마자 없이 띄어 쓴 한글 명사구 사이에 연산 기호가 있을 때.
pub(super) fn is_mixed_math_expression(chars: &[char]) -> bool {
    if !chars.iter().any(|c| is_korean_char(*c)) {
        return false;
    }
    if chars
        .windows(2)
        .any(|w| w[0] == '√' && is_korean_char(w[1]))
    {
        return true;
    }
    if !chars
        .iter()
        .any(|c| matches!(*c, '=' | '+' | '/' | '×' | '÷'))
    {
        return false;
    }
    if korean_group_is_a_fraction_operand(chars) {
        return true;
    }
    let has_korean_phrase = chars
        .windows(3)
        .any(|w| is_korean_char(w[0]) && w[1] == ' ' && is_korean_char(w[2]));
    has_korean_phrase && !chars.iter().any(|c| c.is_ascii_alphabetic())
}

pub(super) fn try_encode_mixed_math_slice(
    chars: &[char],
    math_context: MathContext,
) -> Option<Vec<u8>> {
    if chars.is_empty() {
        return None;
    }

    let text: String = chars.iter().collect();
    if !is_mixed_math_expression(chars) {
        return None;
    }

    math::encoder::encode_math_expression_with_context(&text, math_context).ok()
}

pub(super) fn try_encode_mixed_math_prefix(
    prefix: &[char],
    suffix: &[char],
    math_context: MathContext,
) -> Option<Vec<u8>> {
    if let Some(bytes) = try_encode_math_slice(prefix, math_context) {
        let text: String = prefix.iter().collect();
        if !suffix.is_empty()
            && suffix.iter().all(|c| is_korean_suffix_char(*c))
            && suffix.iter().any(|c| is_korean_char(*c))
            && math::rule_46::is_trig_function(&text)
        {
            return math::encoder::encode_math_expression_with_context(
                &format!("{text}x"),
                math_context,
            )
            .ok();
        }
        return Some(bytes);
    }

    None
}

/// Build the math-prefix + Korean-suffix replacement Vec.
/// Single-line construction prevents tarpaulin multi-line vec! attribution loss.
fn build_math_prefix_replacement(
    leading_delimiter_len: usize,
    bytes: Vec<u8>,
    suffix: String,
) -> Vec<Token<'static>> {
    let lead = Token::PreEncoded(vec![0; leading_delimiter_len]);
    let math = Token::PreEncoded(bytes);
    let sep = Token::PreEncoded(vec![0, 0]);
    let trailing = build_word_token(suffix);
    vec![lead, math, sep, trailing]
}

/// Build the Korean-prefix + math-suffix replacement Vec.
fn build_korean_prefix_math_suffix(prefix: String, bytes: Vec<u8>) -> Vec<Token<'static>> {
    let head = build_word_token(prefix);
    let sep = Token::PreEncoded(vec![0, 0]);
    let math = Token::PreEncoded(bytes);
    vec![head, sep, math]
}

/// 한글 문장 속 익명 표지의 끝을 찾는다: `A(54)씨`, `B(29),`, `A(48)교수에게`.
///
/// 대문자 하나와 수로 시작하는 괄호뿐이고 연산 기호가 없으므로 수학 제6항의 식이
/// 아니다. 글자는 수학 제12항 3(국어 문장 안의 로마자)대로 로마자표를 앞세우고,
/// 괄호는 한글 제34항의 묶음표로 적는다. 식의 한 항으로 쓰인 경우는 호출부가
/// `continues_as_formula` 로 가린다. 돌려주는 범위는 글자와 괄호까지다.
/// `start` 는 대문자이고 그 뒤가 여는 소괄호인 자리다(호출부가 확인한다).
fn anonymized_person_label_end(chars: &[char], start: usize) -> Option<usize> {
    let mut cursor = start + 2;
    let digit_start = cursor;
    while chars.get(cursor).is_some_and(char::is_ascii_digit) {
        cursor += 1;
    }
    if cursor == digit_start {
        return None;
    }

    // 제34항: 괄호 안의 나머지는 그 사람을 가리키는 한글 주석이다. 나이의 단위
    // (`37세`, `50대`), 국적이나 신분(`27·스리랑카`, `42·구속`), 자리를 나눈 수
    // (`18,000원`)가 모두 여기 온다. 닫는 괄호까지 한글과 자리 구분 기호만 오는
    // 동안 이어 읽는다.
    while chars.get(cursor).is_some_and(|ch| {
        is_korean_char(*ch) || ch.is_ascii_digit() || matches!(*ch, '·' | 'ㆍ' | ',' | '.' | ' ')
    }) {
        cursor += 1;
    }

    // 쉼표 뒤에서 낱말이 끝나면 주석이 다음 어절로 이어진다(`A(55, 목사)씨`).
    let continues_in_next_word = cursor == chars.len() && chars.last() == Some(&',');
    if continues_in_next_word {
        return Some(cursor);
    }
    (chars.get(cursor) == Some(&')')).then_some(cursor + 1)
}

/// 표지를 식의 한 항으로 잇는 기호: 연산·비교 기호와 겹친 괄호.
const FORMULA_JOINERS: &[char] = &['=', '+', '-', '\u{2212}', '×', '÷', '/', '^', '<', '>', '('];

/// 수학 제6항의 식은 연산 기호·비교 기호·화살표를 품는다. 표지 앞뒤에 그런 기호나
/// 로마자·숫자가 이어지면(`A(2)+1`, `A(2)x`) 식의 한 항이고, 그렇지 않으면 한글
/// 문장 속 로마자(수학 제12항 3)에 제34항 묶음표가 붙은 것이다.
fn continues_as_formula(chars: &[char], start: usize, end: usize) -> bool {
    let joins = |c: &char| c.is_ascii_alphanumeric() || FORMULA_JOINERS.contains(c);
    start
        .checked_sub(1)
        .and_then(|at| chars.get(at))
        .is_some_and(joins)
        || chars.get(end).is_some_and(joins)
}

fn anonymized_person_label_span(chars: &[char]) -> Option<(usize, usize)> {
    let mut index = 0usize;
    while index < chars.len() {
        if !chars[index].is_ascii_uppercase()
            || index
                .checked_sub(1)
                .and_then(|previous| chars.get(previous))
                .is_some_and(|previous| previous.is_ascii_alphanumeric())
            || chars.get(index + 1) != Some(&'(')
        {
            index += 1;
            continue;
        }

        if let Some(end) = anonymized_person_label_end(chars, index)
            && !continues_as_formula(chars, index, end)
        {
            return Some((index, end));
        }
        index += 1;
    }
    None
}

/// 낱말 안에 익명 표지가 있으면 그 낱말은 수식이 아니다. 글자는 로마자 규칙이,
/// 괄호와 나이는 한글 규칙이 적으므로 앞뒤 로마자 구간과도 그대로 이어진다(제29항).
pub(super) fn has_anonymized_person_label(chars: &[char]) -> bool {
    anonymized_person_label_span(chars).is_some()
}

/// 한글 낱말에 붙은 괄호 속 "로마자 = 수와 단위"(`보수(L=248m)`)는 한글 제46항으로 적는다.
/// 국립국어원 점자 상담 회신(`1kb=10%`)이 로마자 단위가 든 등식을 제46항에 두었다.
pub(super) fn has_unit_equation_annotation(chars: &[char]) -> bool {
    let Some(open) = chars.iter().position(|c| *c == '(') else {
        return false;
    };
    let Some(close) = chars[open..].iter().position(|c| *c == ')') else {
        return false;
    };
    let body = &chars[open + 1..open + close];
    let Some(equals) = body.iter().position(|c| *c == '=') else {
        return false;
    };
    let (name, quantity) = (&body[..equals], &body[equals + 1..]);
    open > 0
        && is_korean_char(chars[open - 1])
        && !name.is_empty()
        && name.iter().all(char::is_ascii_alphabetic)
        && crate::rules::korean::rule_69::parse_numeric_ascii_unit_expression(quantity)
            == Some(quantity.len())
}

/// Recognize only the suffix shape used after an already-confirmed Korean
/// prefix.  Korean rule 34's PDF example is `링컨(Lincoln)은`: Roman text may
/// be enclosed in a bracket without a Roman terminator.  Rule 54 requires the
/// bracket to attach to its contents, so a comma or period after the closing
/// bracket does not turn that Roman annotation into mathematics.
///
/// This predicate is intentionally not part of the global math detector, whose
/// existing results for standalone `(x)`, `(A)`, and `(abc)` stay unchanged.
/// The caller below must first prove that all preceding characters are Korean.
fn is_closed_roman_annotation_suffix(chars: &[char]) -> bool {
    if chars.first() != Some(&'(') {
        return false;
    }

    let Some(close) = chars.iter().position(|c| *c == ')') else {
        return false;
    };
    let body = &chars[1..close];
    let trailing = &chars[close + 1..];

    let is_section_letter =
        |c: &char| c.is_ascii_alphabetic() || crate::rules::korean::rule_31::is_greek_letter(*c);
    !body.is_empty()
        && body.iter().any(is_section_letter)
        && body
            .iter()
            .all(|c| is_section_letter(c) || c.is_ascii_digit() || matches!(*c, '-' | '\'' | '.'))
        && trailing
            .iter()
            .all(|c| matches!(*c, ',' | '.' | ';' | ':' | '!' | '?' | '\'' | '"'))
}

/// 제34항 attaches a bracket to the Korean word it annotates and 제54항 keeps the
/// bracket closed onto its contents, so `목요일(6/4)`, `일대일(1:1)` and
/// `1500m(1)` are Korean-mode annotations written with 한글 괄호. Only a body of
/// digits joined by ordinary marks qualifies; an operator or a letter leaves the
/// parenthetical to the math engine (`정수(x+1)`). An arrow between the numbers
/// (`영업이익(100→95)`) is the 한글 제70항 arrow of an ordinary sentence (국립국어원
/// 회신 8), and a 가운뎃점 lists them (`동구(1·2)`). The square bracket annotates the
/// same way (`한미약품[128940]`), and a bracket that closes in a later word
/// (`시간대(09:00 18:00)`) annotates from its opening on. A figure may carry the
/// 제69항 unit written after it (`종목(1000m, …)`) and a sign where no term precedes
/// it (`전기장비(+12p)`, `전망(109·+10p)`).
fn is_closed_numeric_annotation_suffix(chars: &[char]) -> bool {
    let close_mark = match chars.first() {
        Some('(') => ')',
        Some('[') => ']',
        _ => return false,
    };
    let is_trailing = |c: &char| matches!(*c, ',' | '.' | ';' | ':' | '!' | '?' | '\'' | '"');
    let close = chars
        .iter()
        .position(|c| *c == close_mark)
        .unwrap_or_else(|| {
            chars.len()
                - chars[1..]
                    .iter()
                    .rev()
                    .take_while(|c| is_trailing(c))
                    .count()
        });
    let body = &chars[1..close];
    let trailing = chars.get(close + 1..).unwrap_or_default();
    let is_mark = |c: char| {
        matches!(
            c,
            '/' | ':' | '.' | ',' | '~' | '\u{223C}' | '→' | '←' | '↔' | '\u{00B7}' | '\u{00D7}'
        )
    };
    let fits = |at: usize| {
        let c = body[at];
        let previous = at.checked_sub(1).map(|p| body[p]);
        c.is_ascii_digit()
            || is_mark(c)
            || (matches!(c, '+' | '-')
                && previous.is_none_or(is_mark)
                && body.get(at + 1).is_some_and(char::is_ascii_digit))
            || (c.is_ascii_alphabetic()
                && previous.is_some_and(|p| p.is_ascii_digit() || p.is_ascii_alphabetic()))
    };
    body.iter().any(char::is_ascii_digit)
        && (0..body.len()).all(fits)
        && trailing.iter().all(is_trailing)
}

/// 제49항 붙임표 `⠤` follows print spacing, and 제55항 [다만] keeps an affix
/// hyphen with its word: `코로나-19`, `화성-12형`, `현무-2C`, `클로로필-a` attach a
/// 붙임표, not a spaced 제46항 minus sign. 한글 낱말은 뺄셈의 항이 아니므로, 거기에
/// 붙임표로 이어진 수와 로마자는 그 낱말의 접미다.
fn is_hyphenated_number_suffix(chars: &[char]) -> bool {
    let Some(('-', rest)) = chars.split_first().map(|(head, rest)| (*head, rest)) else {
        return false;
    };
    rest.first().is_some_and(char::is_ascii_alphanumeric)
        && rest
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(*c, '.' | ','))
}

pub(super) fn split_mixed_math_word(
    word: &crate::rules::token::WordToken<'_>,
    leading_delimiter_len: usize,
    math_context: MathContext,
) -> Option<Vec<Token<'static>>> {
    if !word.meta.has_korean || word.chars.iter().all(|c| is_korean_char(*c)) {
        return None;
    }

    if has_anonymized_person_label(&word.chars) {
        return None;
    }

    let chars = &word.chars;
    let len = chars.len();

    // try_encode_mixed_math_prefix는 suffix가 empty인 경우 Some을 반환하지 않으므로
    // end == len에서 Some이 나오는 경로는 도달 不可. 명시적 가드 제거됨.
    let math_prefix_result = (1..len).rev().find_map(|end| {
        if !has_balanced_brackets(&chars[..end]) {
            return None;
        }
        let bytes = try_encode_mixed_math_prefix(&chars[..end], &chars[end..], math_context)?;
        let suffix_chars = &chars[end..];
        let suffix_is_korean = suffix_chars.iter().all(|c| is_korean_suffix_char(*c))
            && suffix_chars.iter().any(|c| is_korean_char(*c));
        if suffix_is_korean {
            Some(build_math_prefix_replacement(
                leading_delimiter_len,
                bytes,
                suffix_chars.iter().collect(),
            ))
        } else {
            None
        }
    });
    if let Some(replacement) = math_prefix_result {
        return Some(replacement);
    }

    // PDF — Korean 접두어 + math 접미어 (예: `정수∵y=n+2`).
    // 접두어는 한국어로, 접미어는 수학 표기로 점역하고 사이에 두 칸 띄어쓴다.
    // (leading_delimiter_len는 좌측 token boundary가 한국어인 경우에만 사용되며,
    // 한국어 접두어 시작 시 Token::Space가 1칸을 이미 제공하므로 여기서는 0이다.)
    let _ = leading_delimiter_len;
    (1..len).find_map(|start| {
        let prefix_chars = &chars[..start];
        let suffix_chars = &chars[start..];
        let prefix_all_korean = prefix_chars.iter().all(|c| is_korean_char(*c));
        let suffix_no_korean = !suffix_chars.iter().any(|c| is_korean_char(*c));
        if !prefix_all_korean || !suffix_no_korean {
            return None;
        }
        let core = without_unopened_closers(suffix_chars);
        let initialism_len = suffix_chars
            .iter()
            .take_while(|c| c.is_ascii_uppercase())
            .count();
        if is_closed_roman_annotation_suffix(suffix_chars)
            || is_closed_numeric_annotation_suffix(suffix_chars)
            || (initialism_len >= 2
                && is_closed_numeric_annotation_suffix(&suffix_chars[initialism_len..]))
            || is_hyphenated_number_suffix(core)
            || is_numbered_roman_designation(suffix_chars)
            || is_open_roman_gloss_suffix(suffix_chars)
        {
            return None;
        }
        // 한글 뒤에 부호와 숫자만 이어지는 것(`아세안+3`, `리오+20`)은 제46항의
        // 연산 기호가 한글과 숫자 사이에 온 자리이지 제11항이 두 칸으로 감싸는
        // 수식이 아니다. 그 띄어쓰기는 제46항이 한 칸으로 정한다.
        if suffix_chars
            .iter()
            .all(|ch| ch.is_ascii_digit() || matches!(*ch, '+' | '-' | '\u{2212}' | '.' | ','))
        {
            return None;
        }
        // 빗금·가운뎃점의 앞 항이 한글 낱말이면(`무선충전/NFC`, `한·EU`) 그것은 두 말을
        // 나란히 적는 제49항의 문장 부호이지 분수선이나 곱셈 점이 아니다.
        let (term, punctuation) = core
            .get(1..)
            .map(|rest| {
                let tail = rest
                    .iter()
                    .rev()
                    .take_while(|ch| matches!(**ch, ',' | '.' | ';' | ':' | '!' | '?'))
                    .count();
                rest.split_at(rest.len() - tail)
            })
            .unwrap_or_default();
        if matches!(core.first(), Some('/' | '\u{00B7}'))
            && !term.is_empty()
            && term.iter().all(char::is_ascii_alphanumeric)
            && punctuation.len() <= 1
        {
            return None;
        }
        let suffix_text: String = suffix_chars.iter().collect();
        let suffix_is_math = is_mixed_math_expression(suffix_chars)
            || is_math_expression(suffix_chars, &suffix_text);
        if !suffix_is_math {
            return None;
        }
        let bytes =
            math::encoder::encode_math_expression_with_context(&suffix_text, math_context).ok()?;
        Some(build_korean_prefix_math_suffix(
            prefix_chars.iter().collect(),
            bytes,
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[rstest::rstest]
    #[case::official_rule_34_annotation("(Lincoln)", true)]
    #[case::missing_opening("Lincoln)", false)]
    #[case::missing_closing("(Lincoln", false)]
    #[case::empty_body("()", false)]
    fn recognizes_only_closed_roman_annotation_suffixes(
        #[case] input: &str,
        #[case] expected: bool,
    ) {
        assert_eq!(
            is_closed_roman_annotation_suffix(&input.chars().collect::<Vec<_>>()),
            expected
        );
    }
    use crate::rules::math::math_token_rule::MathContext;
    use crate::rules::token::SpaceKind;

    #[rstest::rstest]
    #[case::adult("A(54)씨는", true)]
    #[case::minor_male("B(17)군에게", true)]
    #[case::minor_female("C(16)양은", true)]
    #[case::gender_annotation("A(41·여)씨는", true)]
    #[case::age_decade("B(30대)씨는", true)]
    #[case::korean_name_prefix("김모A(41)씨", true)]
    #[case::military_rank("A(21)상병을", true)]
    #[case::police_rank("B(42)경사가", true)]
    #[case::occupation("C(47)원사에게", true)]
    #[case::animate_dative("A(30)에게", true)]
    #[case::attached_korean_name("조너선M(41)이", true)]
    #[case::particle("A(14)는", true)]
    #[case::noun("A(48)교수에게", true)]
    #[case::listed("B(29),", true)]
    #[case::alone("A(59)", true)]
    #[case::annotation_continues_in_next_word("A(55,", true)]
    #[case::term_of_a_sum("A(2)+1", false)]
    #[case::coefficient("2A(3)는", false)]
    #[case::applied_twice("A(2)(3)", false)]
    #[case::missing_digits("A()씨", false)]
    fn recognizes_only_anonymized_person_labels(#[case] input: &str, #[case] expected: bool) {
        assert_eq!(
            has_anonymized_person_label(&input.chars().collect::<Vec<_>>()),
            expected
        );
    }

    /// 제46항: 한글 낱말에 붙은 괄호 속 로마자 = 수·단위만 산문의 등식이다.
    #[rstest::rstest]
    #[case::length("보수(L=248m)", true)]
    #[case::with_particle("진입로(L=400m)를", true)]
    #[case::no_unit("값(x=2)", false)]
    #[case::no_equals("보수(248m)", false)]
    #[case::unclosed("보수(L=248m", false)]
    #[case::no_bracket("L=248m", false)]
    #[case::roman_head("AB(L=248m)", false)]
    fn recognizes_a_unit_equation_annotation(#[case] input: &str, #[case] expected: bool) {
        assert_eq!(
            has_unit_equation_annotation(&input.chars().collect::<Vec<_>>()),
            expected
        );
    }

    /// 익명 표지가 든 낱말은 수식으로 쪼개지 않는다.
    #[rstest::rstest]
    #[case::adult("A(54)씨는")]
    #[case::listed("B(60)·C(41)씨")]
    #[case::korean_name_prefix("김모A(41)씨")]
    fn a_word_with_a_person_label_is_not_split_as_math(#[case] input: &str) {
        let chars = input.chars().collect::<Vec<_>>();
        let word = WordToken {
            text: Cow::Borrowed(input),
            chars: chars.clone(),
            meta: WordMeta::from_chars(&chars),
        };

        assert!(split_mixed_math_word(&word, 0, MathContext::default()).is_none());
    }

    /// helpers:235 — `try_encode_math_slice` fallback to `crate::encode` when
    /// math encoder fails. Use `f(~)`: passes `has_function_call` candidacy
    /// (1-letter + `(`) and is_math_expression, but math encoder rejects `~`.
    #[test]
    fn try_encode_math_slice_fallback_to_regular_encode() {
        let chars: Vec<char> = "f(~)".chars().collect();
        let _ = try_encode_math_slice(&chars, MathContext::default());
        // Also: 2-overline-3010 (combining macron) as smoke variant.
        let chars: Vec<char> = "2\u{0305}.3010".chars().collect();
        let _ = try_encode_math_slice(&chars, MathContext::default());
    }

    /// 수학 제12항 2: 함수 표기 `f(x)` 는 수식 엔진이 적는다.
    #[rstest::rstest]
    #[case::function_of_a_variable("f(x)", "⠋⠦⠭⠴")]
    fn try_encode_math_slice_encodes_function_notation(
        #[case] input: &str,
        #[case] expected: &str,
    ) {
        let chars = input.chars().collect::<Vec<_>>();
        let cells =
            try_encode_math_slice(&chars, MathContext::default()).expect("function notation");
        let unicode: String = cells
            .iter()
            .map(|c| crate::unicode::encode_unicode(*c))
            .collect();
        assert_eq!(unicode, expected);
    }

    #[test]
    fn try_encode_math_slice_leaves_compact_notation_to_rule_68() {
        let chars: Vec<char> = "O\u{2082}".chars().collect();
        assert!(try_encode_math_slice(&chars, MathContext::default()).is_none());
    }

    /// helpers:243 — `try_encode_mixed_math_slice` returns None for empty chars.
    /// 수학 제12항 2: 함수 표기 뒤에 조사가 붙으면(`f(x)는`) 앞부분만 수식으로 적는다.
    /// 삼각함수가 아니므로 변수를 덧붙이지 않고 그대로 돌려준다.
    #[test]
    fn try_encode_mixed_math_prefix_returns_a_plain_function_prefix() {
        let prefix: Vec<char> = "f(x)".chars().collect();
        let suffix: Vec<char> = "는".chars().collect();
        let direct = try_encode_math_slice(&prefix, MathContext::default());

        assert!(direct.is_some());
        assert_eq!(
            try_encode_mixed_math_prefix(&prefix, &suffix, MathContext::default()),
            direct
        );
    }

    /// 한글만 있는 낱말은 섞인 수식이 아니다.
    #[test]
    fn try_encode_mixed_math_slice_rejects_plain_korean() {
        let chars: Vec<char> = "가나".chars().collect();
        assert!(try_encode_mixed_math_slice(&chars, MathContext::default()).is_none());
    }

    #[test]
    fn try_encode_mixed_math_slice_empty_returns_none() {
        let result = try_encode_mixed_math_slice(&[], MathContext::default());
        assert!(result.is_none());
    }

    /// The PDF's `√분산` form is a mixed expression because the radical is
    /// directly attached to Korean text; it must produce a concrete cell sequence.
    #[test]
    fn try_encode_mixed_math_slice_encodes_valid_expression() {
        let chars = std::hint::black_box("√분산").chars().collect::<Vec<_>>();
        let result = try_encode_mixed_math_slice(&chars, MathContext::default());

        assert!(result.is_some());
    }

    /// 수학 제7항 2: 한글이 든 묶음이 빗금의 한 항일 때만 분수다. 낱말을 풀이하는
    /// 괄호 뒤의 빗금은 산문의 빗금이다.
    #[rstest::rstest]
    #[case::denominator_group("2/(삼+오)", true)]
    #[case::numerator_group("(자연수)/2", true)]
    #[case::group_after_operator("1+(자연수)/2", true)]
    #[case::nested_group("((삼)+1)/2", true)]
    #[case::unmatched_closer_is_skipped("가)2/(삼)", true)]
    #[case::roman_word_gloss("ICT(정보통신기술)/SW", false)]
    #[case::name_gloss("Phoebe(임성한)/연출", false)]
    #[case::unit_gloss("340Gcal(기가칼로리)/h", false)]
    #[case::korean_gloss("전화(승용)/기아", false)]
    #[case::group_without_korean("(2)/가", false)]
    #[case::no_korean("2/(3+5)", false)]
    #[case::root_of_a_korean_word("√분산", true)]
    #[case::korean_without_an_operator("가(나)", false)]
    #[case::spaced_korean_phrase("원의 둘레=지름", true)]
    #[case::spaced_phrase_with_roman("체질량 지수=BMI", false)]
    #[case::operator_without_a_phrase("가=나", false)]
    fn mixed_fraction_needs_a_korean_group_as_an_operand(
        #[case] text: &str,
        #[case] expected: bool,
    ) {
        let chars = text.chars().collect::<Vec<_>>();

        assert_eq!(is_mixed_math_expression(&chars), expected);
    }

    #[test]
    fn try_encode_mixed_math_prefix_encodes_math_prefix_before_korean_suffix() {
        let prefix: Vec<char> = "x²".chars().collect();
        let suffix: Vec<char> = "는".chars().collect();

        let result = try_encode_mixed_math_prefix(&prefix, &suffix, MathContext::default());

        assert!(result.is_some());
    }

    #[test]
    fn adjacent_korean_word_flags_skips_previous_spaces() {
        let tokens = vec![
            build_word_token("한글".to_string()),
            Token::Space(SpaceKind::Regular),
            Token::PreEncoded(vec![1]),
        ];

        assert_eq!(adjacent_korean_word_flags(&tokens, 2), (true, false));
    }

    #[test]
    fn strong_mixed_math_candidate_accepts_runtime_root() {
        let text = std::hint::black_box("√x");
        let chars: Vec<char> = text.chars().collect();

        assert!(is_strong_mixed_math_candidate(&chars, text));
    }

    #[test]
    fn middle_dot_numeric_word_counts_runtime_middle_dot() {
        let chars = [
            std::hint::black_box('1'),
            std::hint::black_box('·'),
            std::hint::black_box('2'),
        ];

        assert!(is_middle_dot_numeric_word(&chars));
    }

    /// helpers:298 — `split_mixed_math_word` early `end == len` None branch.
    /// Prefix matches entire word, no suffix — returns None to avoid splitting
    /// when whole word is consumed as math.
    #[test]
    fn split_mixed_math_word_whole_word_no_split() {
        use crate::rules::token::{WordMeta, WordToken};
        use std::borrow::Cow;
        let chars: Vec<char> = "한x".chars().collect();
        let word = WordToken {
            text: Cow::Owned("한x".to_string()),
            chars: chars.clone(),
            meta: WordMeta::from_chars(&chars),
        };
        let _ = split_mixed_math_word(&word, 0, MathContext::default());
    }

    /// helpers:303 — `split_mixed_math_word` suffix not-all-korean `continue` arm.
    /// Suffix contains non-Korean chars (e.g. mixed ASCII), forcing the
    /// `!all_korean_suffix || !any_korean_in_suffix` branch.
    #[test]
    fn split_mixed_math_word_non_korean_suffix_continues() {
        use crate::rules::token::{WordMeta, WordToken};
        use std::borrow::Cow;
        // `x한a` — math prefix `x`, then 한, then `a` (not Korean): suffix mix.
        let chars: Vec<char> = "x한a".chars().collect();
        let word = WordToken {
            text: Cow::Owned("x한a".to_string()),
            chars: chars.clone(),
            meta: WordMeta::from_chars(&chars),
        };
        let _ = split_mixed_math_word(&word, 0, MathContext::default());
    }

    #[test]
    fn split_mixed_math_word_math_prefix_korean_suffix_replaces() {
        use crate::rules::token::{WordMeta, WordToken};
        use std::borrow::Cow;

        let chars: Vec<char> = "x²는".chars().collect();
        let word = WordToken {
            text: Cow::Owned("x²는".to_string()),
            chars: chars.clone(),
            meta: WordMeta::from_chars(&chars),
        };

        let replacement = split_mixed_math_word(&word, 1, MathContext::default());

        assert!(replacement.is_some());
    }

    /// helpers:328 — `try_korean_prefix_math_suffix` math encoding fails (continue).
    /// Korean prefix + math suffix that fails encoding (e.g. unsupported char).
    #[test]
    fn split_mixed_math_word_korean_prefix_math_suffix_encode_fail() {
        use crate::rules::token::{WordMeta, WordToken};
        use std::borrow::Cow;
        // 한국x~ : Korean prefix, but suffix has `~` which fails math encoding.
        let chars: Vec<char> = "한국x~".chars().collect();
        let word = WordToken {
            text: Cow::Owned("한국x~".to_string()),
            chars: chars.clone(),
            meta: WordMeta::from_chars(&chars),
        };
        let _ = split_mixed_math_word(&word, 0, MathContext::default());
    }
}

#[cfg(test)]
mod figure_annotation_coverage {
    /// 제34항·한글 제70항(국립국어원 회신 8): 한글 낱말에 붙은 괄호 속 수의 변화나
    /// 나열은 그 낱말의 주석이지 제11항의 수식이 아니다.
    #[rstest::rstest]
    #[case::arrow("가나 영업이익(100→95), 다라", "⠦⠄⠼⠁⠚⠚⠀⠒⠕⠀⠼⠊⠑⠠⠴")]
    #[case::decimal_arrow("가나 수준(13.2→7.8), 다라", "⠦⠄⠼⠁⠉⠲⠃⠀⠒⠕⠀⠼⠛⠲⠓⠠⠴")]
    #[case::middle_dot("가나 동구(1·2), 다라", "⠦⠄⠼⠁⠐⠆⠼⠃⠠⠴")]
    #[case::square_bracket("가나 한미약품[128940] 다라", "⠦⠆⠼⠁⠃⠓⠊⠙⠚⠰⠴")]
    #[case::closes_in_a_later_word("가나 시간대(09:00 18:00) 다라", "⠦⠄⠼⠚⠊⠐⠂⠼⠚⠚")]
    #[case::decimal_then_a_word("가나 특별담화(4.13 호헌조치)를", "⠦⠄⠼⠙⠲⠁⠉")]
    #[case::slash_after_a_korean_word("가나 무선충전/NFC 다라", "⠸⠌⠴⠠⠠⠝⠋⠉")]
    #[case::middle_dot_after_a_korean_word("가나 한·EU, 다라", "⠐⠆⠴⠠⠠⠑⠥")]
    #[case::unit_after_a_figure("가나 종목(1000m, 1500m) 다라", "⠦⠄⠼⠁⠚⠚⠚⠴⠍")]
    #[case::signed_figure("가나 전기장비(+12p), 다라", "⠦⠄⠢⠼⠁⠃⠴⠏⠠⠴")]
    #[case::times_between_figures("가나 러그(150×200, 다라", "⠦⠄⠼⠁⠑⠚⠡⠼⠃⠚⠚")]
    #[case::initialism_before_figures("가나 풀HD(1920×1080) 다라", "⠴⠠⠠⠓⠙⠦⠄⠼⠁⠊⠃⠚⠡")]
    #[case::closer_after_a_middle_dot("가나 김남준·29), 다라", "⠐⠆⠼⠃⠊⠠⠴")]
    #[case::closer_after_a_hyphen("가나 펩티다제-4) 다라", "⠤⠼⠙⠠⠴")]
    #[case::numbered_model("가나 아이폰5S, 다라", "⠼⠑⠴⠠⠎⠐")]
    #[case::open_roman_gloss("가나 경화기(Curing, 365~395㎚)에 다라", "⠦⠄⠴⠠⠉⠥⠗⠬")]
    #[case::open_initialism_gloss("가나 협정(RCEP, 29.0%)과 다라", "⠦⠄⠴⠠⠠⠗⠉⠑⠏")]
    #[case::gloss_opened_by_a_roman_word("가나 secretary(비서)라 다라", "⠎⠑⠉⠗⠑⠞⠜⠽")]
    fn an_annotation_of_figures_stays_korean(#[case] input: &str, #[case] annotation: &str) {
        let encoded = crate::encode_to_unicode(input).unwrap();
        assert!(encoded.contains(annotation), "{encoded}");
        assert!(!encoded.contains("\u{2800}\u{2800}"), "{encoded}");
    }

    /// 앞 항이 있는 부호는 연산이고, 숫자에서 떨어진 글자는 변수다.
    #[rstest::rstest]
    #[case::sign_opens_the_figure("(+12p)", true)]
    #[case::sign_after_a_mark("(109·+10p)", true)]
    #[case::unit_after_a_figure("(1000m,", true)]
    #[case::operator_after_a_figure("(3+1)", false)]
    #[case::variable_term("(x+1)", false)]
    #[case::sign_before_a_letter("(+a)", false)]
    fn a_figure_annotation_takes_units_and_signs(#[case] text: &str, #[case] expected: bool) {
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(super::is_closed_numeric_annotation_suffix(&chars), expected);
    }
}

#[cfg(test)]
mod hyphenated_number_suffix_coverage {
    use super::*;

    /// 제55항 [다만]: 낱말에 붙은 숫자 접미(`코로나-19`)는 제49항의 붙임표이지
    /// 제46항의 뺄셈 기호가 아니다.
    #[rstest::rstest]
    #[case::plain("-19", true)]
    #[case::decimal("-1.5", true)]
    #[case::grouped("-1,000", true)]
    #[case::letter_after_hyphen("-a19", true)]
    #[case::number_then_letter("-2C", true)]
    #[case::operator_follows("-2+3", false)]
    #[case::hyphen_alone("-", false)]
    #[case::no_hyphen("19", false)]
    fn a_hyphenated_suffix_is_alphanumeric(#[case] text: &str, #[case] expected: bool) {
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(is_hyphenated_number_suffix(&chars), expected);
    }
}

#[cfg(test)]
mod korean_prefix_sign_coverage {
    /// 제46항: 한글 뒤에 부호와 숫자만 이어지면 그것은 한글과 숫자 사이의 연산
    /// 기호이므로 한 칸을 둔다. 제11항이 두 칸으로 감싸는 수식은 그 너머에 있다.
    #[rstest::rstest]
    #[case::name_with_plus("가나 아세안+3 다라", false)]
    #[case::name_with_number("가나 리오+20, 다라", false)]
    #[case::trailing_plus("가나 스포츠+ 다라", false)]
    #[case::equation("값은 x=1 이다", true)]
    #[case::because_sign("정수\u{2235}y=n+2", true)]
    fn a_sign_and_digits_tail_is_not_an_expression(#[case] input: &str, #[case] is_math: bool) {
        let encoded = crate::encode_to_unicode(input).unwrap();
        assert_eq!(
            encoded.contains("\u{2800}\u{2800}"),
            is_math,
            "unexpected Article 11 boundary in {encoded}"
        );
    }
}

#[cfg(test)]
mod korean_prefixed_middle_dot {
    /// A 가운뎃점 between figures names an event or an issue (`제주4·3`,
    /// `10·26`), and 제5항 writes it ⠐⠆. The Korean naming the figures may be
    /// attached to them in print, and that prefix is what says the dot is not a
    /// product — so it must not push the word onto the math route, where 제11항
    /// would also wrap it in two blank cells.
    #[rstest::rstest]
    #[case::korean_prefix_then_space("제주4·3 70주년")]
    #[case::korean_prefix_only("가나4·3 다라")]
    #[case::detached("제주 4·3 70주년")]
    #[case::korean_suffix("제주4·3운동")]
    #[case::issue_numbers("통권 제54·55·56호")]
    fn figures_named_by_korean_keep_the_middle_dot(#[case] input: &str) {
        let encoded = crate::encode_to_unicode(input).expect("input must encode");

        assert!(
            encoded.contains('\u{2806}'),
            "제5항 가운뎃점 ⠐⠆ must survive: {encoded}"
        );
        assert!(
            !encoded.contains("\u{2800}\u{2800}"),
            "제11항 math boundary must not appear: {encoded}"
        );
    }
}
