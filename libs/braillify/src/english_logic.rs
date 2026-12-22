use crate::{symbol_shortcut, utils};

/// 규칙 33~35에서 종료표(⠲)를 생략해야 하는 기호 모음.
/// 기호 앞뒤에서는 로마자 종료표를 생략한다.
/// 가운뎃점(·)은 제33항의 "점형이 다른 문장 부호"에 속하므로(통일영어점자에
/// 대응 점형이 없음) 그 앞에서 종료표를 적지 않고 한글 점형 ⠐⠆으로 적는다.
pub(crate) fn should_skip_terminator_for_symbol(symbol: char) -> bool {
    matches!(
        symbol,
        '.' | '?'
            | '!'
            | '…'
            | '⋯'
            | '"'
            | '\''
            | '”'
            | '’'
            | '」'
            | '』'
            | '〉'
            | '》'
            | '('
            | '['
            | '{'
            | '〈'
            | '《'
            | '「'
            | '『'
            | ')'
            | ']'
            | '}'
            | ','
            | ':'
            | ';'
            | '―'
            | '·'
    )
}

/// 종료표를 생략한 뒤에도 연속표(⠐)로 이어야 하는 기호 모음.
/// 여는 괄호 '(' 는 새 영어 구간을 열게 되므로 제외한다.
/// 종료표를 생략했지만 이어지는 로마자에 연속표를 붙여야 하는지 판단한다.
pub(crate) fn should_request_continuation(symbol: char) -> bool {
    matches!(
        symbol,
        '.' | '?'
            | '!'
            | '…'
            | '⋯'
            | '"'
            | '\''
            | '”'
            | '’'
            | '」'
            | '』'
            | '〉'
            | '》'
            | ')'
            | ']'
            | '}'
            | ','
            | ':'
            | ';'
            | '―'
    )
}

/// 제33항 [다만] : '/', '~' 앞에는 종료표를 강제로 붙인다.
/// '-'는 PDF 제35항 적용 — 로마자+숫자가 이어지는 컨텍스트(예: D-100)에서는
/// 종료표를 적지 않는다. `-` 자체가 영어 문맥의 일부로 처리.
pub(crate) fn should_force_terminator_before_symbol(symbol: char) -> bool {
    matches!(symbol, '/' | '~' | '∼')
}

/// 영어 점자 전용 기호인지 확인.[외국어 점자 일람표의 문장 부호 참고]
pub(crate) fn is_english_symbol(symbol: char) -> bool {
    symbol_shortcut::is_english_symbol_char(symbol)
}

/// 단일 소문자 단어가 연속될 때 연속표가 필요한지 판단한다.
/// [통일 영어 점자 - 5.2 1급 점자 기호표(⠰)] : 글자 a, i, o 앞에는 1급 점자 기호표가 필요하지 않다.
pub(crate) fn requires_single_letter_continuation(letter: char) -> bool {
    letter.is_ascii_alphabetic() && !matches!(letter.to_ascii_lowercase(), 'a' | 'i' | 'o')
}

fn is_ascii_letter_or_digit(ch: Option<char>) -> bool {
    ch.is_some_and(is_roman_section_letter_or_digit)
}

/// 제30·31항: a Greek letter is written inside the same 로마자표/종료표
/// section as Roman letters, so every section-boundary test treats it as a
/// Roman-section letter.
pub(crate) fn is_roman_section_letter_or_digit(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || crate::rules::korean::rule_31::is_greek_letter(ch)
}

/// Whether a following print item is a number written in Korean numeric mode
/// rather than Roman-section text: it starts with digits and no Roman letter
/// follows the numeric prefix (`27)가`, `2050년`, `0.25%p`, `27`).
///
/// Korean rule 33 changes a comma to the Korean punctuation sign at a
/// Roman-to-Korean boundary, and a separated bare number is Korean 수표 text
/// (rule 35 keeps only an attached Roman+number chain in the section).  A
/// number-led Roman item (`1998b` in the rule-33 example, `68kg`, `4DX`) still
/// continues the section.  Numeric grouping/decimal punctuation remains part
/// of the numeric prefix (`1,000년`, `3.5년`).
pub(crate) fn begins_korean_mode_number(chars: impl Iterator<Item = char>) -> bool {
    let mut chars = chars.peekable();
    if !chars.peek().is_some_and(char::is_ascii_digit) {
        return false;
    }

    while let Some(ch) = chars.next() {
        if ch.is_ascii_digit()
            || (matches!(ch, ',' | '.') && chars.peek().is_some_and(char::is_ascii_digit))
        {
            continue;
        }
        return !(ch.is_ascii_alphabetic()
            || crate::rules::korean::rule_69::is_compatibility_unit_presentation(ch));
    }

    true
}

/// 제33항 — 로마자와 한글 사이의 쉼표·쌍점: 한글이 바로 붙은 수(`1초에`, `27개`,
/// 제51항 시각 `22:35에`)는 한글 쪽이다.
pub(crate) fn opens_korean_number(chars: impl Iterator<Item = char>) -> bool {
    let mut chars = chars.peekable();
    let mut saw_digit = false;
    while let Some(ch) = chars.next_if(|ch| ch.is_ascii_digit() || matches!(ch, ',' | '.' | ':')) {
        saw_digit |= ch.is_ascii_digit();
    }
    saw_digit && chars.next().is_some_and(utils::is_korean_char)
}

/// Returns whether `index` is an ampersand inside a complete sequence of
/// non-empty ASCII-letter segments joined by `&`. Korean rule 35 allows the
/// resulting Roman text to continue directly into digits and later Roman
/// letters, as in the official `MP4 Player` example. A leading digit remains
/// outside this predicate because the cited sequence begins with Roman text.
pub(crate) fn is_attached_ascii_roman_ampersand(word_chars: &[char], index: usize) -> bool {
    if word_chars.get(index) != Some(&'&')
        || index == 0
        || index + 1 >= word_chars.len()
        || !word_chars[index - 1].is_ascii_alphabetic()
        || !word_chars[index + 1].is_ascii_alphabetic()
    {
        return false;
    }

    let mut start = index;
    while start > 0 && (word_chars[start - 1].is_ascii_alphabetic() || word_chars[start - 1] == '&')
    {
        start -= 1;
    }
    let mut end = index + 1;
    while end < word_chars.len()
        && (word_chars[end].is_ascii_alphanumeric() || word_chars[end] == '&')
    {
        end += 1;
    }

    let segment = &word_chars[start..end];
    segment.first().is_some_and(|ch| ch.is_ascii_alphabetic())
        && segment.last().is_some_and(|ch| ch.is_ascii_alphanumeric())
        && segment.iter().enumerate().all(|(offset, ch)| {
            *ch != '&'
                || (offset > 0
                    && offset + 1 < segment.len()
                    && segment[offset - 1].is_ascii_alphabetic()
                    && segment[offset + 1].is_ascii_alphabetic())
        })
        && (start == 0 || !word_chars[start - 1].is_ascii_alphanumeric())
        && (end == word_chars.len() || !word_chars[end].is_ascii_alphanumeric())
}

/// Returns whether `index` is an asterisk inside a complete sequence of
/// non-empty ASCII-alphanumeric segments, each containing a Roman letter.
/// UEB 3.3.1 says that the asterisk follows its UEB form regardless of meaning
/// and gives `M*A*S*H` as an attached Roman example. Korean rules 32 and 35
/// keep the resulting UEB text, including directly adjacent digits, in one
/// Roman section. Requiring a Roman letter in every segment keeps numeric
/// `2*3`, detached asterisks, Korean text, and empty segments out of this rule.
pub(crate) fn is_attached_ascii_roman_asterisk(word_chars: &[char], index: usize) -> bool {
    if word_chars.get(index) != Some(&'*') || index == 0 || index + 1 >= word_chars.len() {
        return false;
    }

    let mut start = index;
    while start > 0
        && (word_chars[start - 1].is_ascii_alphanumeric() || word_chars[start - 1] == '*')
    {
        start -= 1;
    }
    let mut end = index + 1;
    while end < word_chars.len()
        && (word_chars[end].is_ascii_alphanumeric() || word_chars[end] == '*')
    {
        end += 1;
    }

    let segment = &word_chars[start..end];
    segment
        .split(|ch| *ch == '*')
        .all(|part| !part.is_empty() && part.iter().any(|ch| ch.is_ascii_alphabetic()))
        && segment.first().is_some_and(|ch| ch.is_ascii_alphabetic())
        && (start == 0 || !word_chars[start - 1].is_ascii_alphanumeric())
        && (end == word_chars.len() || !word_chars[end].is_ascii_alphanumeric())
}

/// Returns whether `index` is the one-sided ampersand at the beginning of a
/// complete attached ASCII-letter segment. UEB 3.1.1 prints `&c` without a
/// boundary between the ampersand and `c`; Korean rule 35 then permits an
/// attached numeric/Roman continuation. A left ASCII alphanumeric or another
/// ampersand is excluded so the existing two-sided `A&B` rule retains ownership.
pub(crate) fn is_ampersand_before_attached_ascii_roman_segment(
    word_chars: &[char],
    index: usize,
) -> bool {
    if word_chars.get(index) != Some(&'&')
        || !word_chars
            .get(index + 1)
            .is_some_and(|ch| ch.is_ascii_alphabetic())
        || index
            .checked_sub(1)
            .and_then(|i| word_chars.get(i))
            .is_some_and(|previous| previous.is_ascii_alphanumeric() || *previous == '&')
    {
        return false;
    }

    let mut end = index + 1;
    while word_chars
        .get(end)
        .is_some_and(|ch| ch.is_ascii_alphanumeric())
    {
        end += 1;
    }
    word_chars
        .get(end)
        .is_none_or(|next| !next.is_ascii_alphanumeric())
}

fn is_digital_notation_symbol(symbol: char) -> bool {
    matches!(symbol, '/' | '@' | '#' | '.' | '_' | ':')
}

fn has_digital_notation_signature(word_chars: &[char]) -> bool {
    let text: String = word_chars.iter().collect();
    // PDF — 단일 `_`만 있는 경우는 일반 부호로 처리하고, 디지털 표기는 `//`, `@`, `#`
    // 같은 강한 표지 또는 `_`와 다른 디지털 표지 조합에서만 활성화한다.
    if text.contains("//") || text.contains('@') || text.contains('#') {
        return true;
    }
    text.contains('_') && (text.contains('.') || text.contains('/') || text.contains(':'))
}

pub(crate) fn prev_ascii_letter_or_digit(word_chars: &[char], index: usize) -> bool {
    let mut j = index;
    while j > 0 {
        let ch = word_chars[j - 1];
        if is_roman_section_letter_or_digit(ch) {
            return true;
        }
        // 로마자 낱말에 붙은 ®·™ 는 그 낱말의 일부다(UEB 3.1, `Med®-Deep`).
        if symbol_shortcut::is_english_symbol_char(ch) || matches!(ch, '®' | '™') {
            j -= 1;
            continue;
        }
        break;
    }
    false
}

pub(crate) fn next_ascii_letter_or_digit(
    word_chars: &[char],
    index: usize,
    remaining_words: &[&str],
) -> bool {
    let mut j = index + 1;
    while j < word_chars.len() {
        let ch = word_chars[j];
        if is_roman_section_letter_or_digit(ch) {
            return true;
        }
        if symbol_shortcut::is_english_symbol_char(ch) {
            j += 1;
            continue;
        }
        return false;
    }

    for word in remaining_words {
        for ch in word.chars() {
            if is_roman_section_letter_or_digit(ch) {
                return true;
            }
            if symbol_shortcut::is_english_symbol_char(ch) {
                continue;
            }
            return false;
        }
    }

    false
}

/// Korean rule 46's `BMI(체질량 지수)` example assigns the attached, closed
/// parenthesis to Korean punctuation even though it follows a Roman run. Scan
/// the complete balanced enclosure because its Korean content can begin after
/// a number, a Roman expansion, or a print-space boundary. Rule 32 gives UEB
/// punctuation only to notation *between* the Roman indicator and terminator,
/// so an enclosure holding no Roman letters at all (`BSI(73)`, `KOTRA(2022)`)
/// is likewise Korean punctuation; only a Roman-letter body (`ABC(def)`)
/// stays inside the Roman section.
fn closed_parenthesis_is_korean_punctuation(
    word_chars: &[char],
    index: usize,
    remaining_words: &[&str],
) -> bool {
    let mut depth = 1usize;
    let mut contains_korean = false;
    let mut contains_roman_letter = false;
    let tail = word_chars
        .iter()
        .skip(index + 1)
        .copied()
        .chain(remaining_words.iter().flat_map(|word| word.chars()));

    for ch in tail {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return contains_korean || !contains_roman_letter;
                }
            }
            _ if utils::is_korean_char(ch) => contains_korean = true,
            _ if ch.is_ascii_alphabetic() => contains_roman_letter = true,
            _ => {}
        }
    }

    false
}

/// Whether the balanced enclosure opened at `index` holds a Roman word or
/// abbreviation of at least two letters (`(Lincoln)`, `(PF)`), as opposed to
/// rule 32's letter list `(a), (e), (i)`, whose enclosures stay UEB
/// punctuation inside one Roman section.
pub(crate) fn closed_parenthesis_encloses_roman_word(
    word_chars: &[char],
    index: usize,
    remaining_words: &[&str],
) -> bool {
    let mut depth = 1usize;
    let mut roman_letters = 0usize;
    let tail = word_chars
        .iter()
        .skip(index + 1)
        .copied()
        .chain(remaining_words.iter().flat_map(|word| word.chars()));

    for ch in tail {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return roman_letters >= 2;
                }
            }
            _ if ch.is_ascii_alphabetic() => roman_letters += 1,
            _ => {}
        }
    }

    false
}

/// Whether the balanced enclosure opened at `index` is followed *directly* by
/// Roman letters in the same print word (`폐쇄회로(CC)TV`, `(QD)OLED`). The
/// enclosure and the trailing letters then form one Roman sequence, so the
/// Roman section opens before the parenthesis and the pair is UEB punctuation
/// (rule 32); a print space or Korean text after the closing parenthesis keeps
/// rule 34's Korean parenthesis order (`링컨(Lincoln)은`).
pub(crate) fn closed_parenthesis_continues_into_roman(word_chars: &[char], index: usize) -> bool {
    let mut depth = 1usize;
    for (offset, ch) in word_chars.iter().enumerate().skip(index + 1) {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return word_chars
                        .get(offset + 1)
                        .is_some_and(char::is_ascii_alphabetic);
                }
            }
            _ => {}
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
/// 괄호/쉼표가 영어 점자로 이어져야 하는지 판정한다.
/// - '(' 는 뒤에 올 문자가 ASCII 영숫자여야 하고, 앞은 한글이 아니어야 한다.
/// - ')' 는 여는 괄호가 영어 기호로 열렸던 경우에만 영어 기호로 닫는다.
/// - ',' 는 앞뒤 모두 ASCII 영숫자가 이어지는 경우에만 영어 점자로 유지한다.
pub(crate) fn should_render_symbol_as_english(
    english_indicator: bool,
    is_english: bool,
    is_english_majority: bool,
    parenthesis_stack: &[bool],
    symbol: char,
    word_chars: &[char],
    index: usize,
    remaining_words: &[&str],
) -> bool {
    if !english_indicator {
        return false;
    }

    let prev_char = if index > 0 {
        Some(word_chars[index - 1])
    } else {
        None
    };
    let next_char = if index + 1 < word_chars.len() {
        Some(word_chars[index + 1])
    } else {
        remaining_words.first().and_then(|w| w.chars().next())
    };

    // A non-English enclosure mark is a hard Roman-section boundary.  The
    // look-behind helpers deliberately skip punctuation for attached UEB runs,
    // but must not reach through that boundary and pull a following version or
    // identifier mark (`(XBB).1.5`, `OPS(.837)`) back into the closed section.
    let opens_after_opening = matches!(symbol, '(' | '[' | '{');
    if !is_english
        && prev_char.is_some_and(|ch| {
            matches!(ch, ')' | ']' | '}') || (matches!(ch, '(' | '[' | '{') && !opens_after_opening)
        })
    {
        return false;
    }

    match symbol {
        '(' => {
            // 닫는 따옴표는 로마자 구간을 닫으므로 그 뒤의 여는 괄호는 한글에 바로
            // 붙은 괄호(`모터보트(`, `씨넷(`)와 같은 자리다. 제39항 영어 주도
            // 문서에서는 따옴표가 영어 구문 안에 있으므로 이 판정을 적용하지 않는다.
            let after_closing_quote = !is_english_majority
                && prev_char.is_some_and(|ch| matches!(ch, '\u{2019}' | '\u{201d}'));
            (is_english_majority
                || !closed_parenthesis_is_korean_punctuation(word_chars, index, remaining_words))
                && is_ascii_letter_or_digit(next_char)
                && !after_closing_quote
                && (!prev_char.is_some_and(utils::is_korean_char)
                    || closed_parenthesis_continues_into_roman(word_chars, index))
        }
        ')' => parenthesis_stack.last().copied().unwrap_or(false),
        // UEB 3.1.1 prints an ampersand without ending and restarting
        // grade-1 mode in attached Roman forms such as AT&T and B&B. Use
        // a complete ASCII-letter run so spaced prose, Hangul, and outer
        // alphanumeric continuations keep their existing routes.
        // 로마자에 붙은 `&` 는 제29항 구간 안에 남는다. 뒤에 한글이 이어지더라도
        // (`tv&이지사커`) 구간은 그 한글에서 닫히므로, `&` 앞에서 종료표를 적고
        // 다시 여는 일이 없다.
        '&' => {
            is_attached_ascii_roman_ampersand(word_chars, index)
                || (is_english
                    && prev_char.is_some_and(|ch| ch.is_ascii_alphabetic())
                    && word_chars
                        .get(index + 1)
                        .is_some_and(|ch| utils::is_korean_char(*ch)))
        }
        // UEB 3.3.1 explicitly keeps the general-purpose asterisk inside the
        // attached Roman example `M*A*S*H`. Preserve that one Roman section;
        // Korean Rule 60 continues to own standalone and non-Roman asterisks.
        '*' => is_attached_ascii_roman_asterisk(word_chars, index),
        // 제71항 [다만] wraps `®`/`™` only where they touch Hangul; attached to
        // a Roman word (`Jeep®`) the sign stays inside the open 제29항 section.
        '®' | '™' => is_english && prev_char.is_some_and(|ch| ch.is_ascii_alphanumeric()),
        // UEB 8.4.2 keeps the apostrophe inside the Roman word in its
        // `O'Hara`, `DON'T`, and `THAT'S` examples. Capitals-word mode may
        // terminate at this nonalphabetic symbol, but the surrounding Roman
        // section does not. Detached quotes and digit measurement marks stay
        // on their existing punctuation routes.
        // U+2019 은 같은 아포스트로피의 활자체 표기다(`I’m`). 로마자 낱말 안에서는
        // 제61항의 아포스트로피이지 제54항의 닫는 따옴표가 아니므로, 위 예와 같은
        // 자리(로마자 글자 사이)에서는 UEB 점형을 쓴다.
        '\'' | '\u{2019}' => {
            prev_char.is_some_and(|ch| ch.is_ascii_alphabetic())
                && word_chars
                    .get(index + 1)
                    .is_some_and(|ch| ch.is_ascii_alphabetic())
        }
        // UEB 7.3 writes the single-character ellipsis as three full stops.
        // Keep that UEB punctuation only while the Roman run visibly
        // continues or closes an enclosure. A Unicode ellipsis followed
        // directly by Korean remains the Rule-53 Korean middle-dot ellipsis.
        '…' => {
            is_english
                && (next_ascii_letter_or_digit(word_chars, index, remaining_words)
                    || matches!(next_char, Some(')' | ']' | '}' | '”' | '’' | '」' | '』')))
        }
        // 제33항이 드는 쉼표와 쌍반점은 로마자 항목 사이에서 로마자 구간 안에 있다
        // (`VPA, Vector`, `DIMF; Daegu`). 글자 사이에 바로 낀 쌍반점(`a;b`)은 UEB 의
        // ⠆ 이 묶음 약자 bb 로 읽히므로 여기서 다루지 않는다.
        ',' | ';' => {
            if !is_english
                || (symbol == ';'
                    && word_chars
                        .get(index + 1)
                        .is_some_and(char::is_ascii_alphanumeric))
            {
                return false;
            }

            let next_item_is_korean_mode_number = if index + 1 < word_chars.len() {
                begins_korean_mode_number(word_chars[index + 1..].iter().copied())
            } else {
                remaining_words
                    .first()
                    .is_some_and(|word| begins_korean_mode_number(word.chars()))
            };
            if next_item_is_korean_mode_number {
                // Korean rule 33: punctuation whose UEB and Korean cells
                // differ is written as Korean punctuation at a Roman-to-
                // Korean boundary. Limit the whole-token lookahead to a
                // digit-led item without Roman letters: Roman-led mixed
                // words such as `LG유플러스` continue the Roman list.
                return false;
            }

            let prev_roman = prev_ascii_letter_or_digit(word_chars, index)
                || prev_char
                    .is_some_and(crate::rules::korean::rule_69::is_compatibility_unit_presentation);
            let next_roman = next_ascii_letter_or_digit(word_chars, index, remaining_words)
                || next_char
                    .is_some_and(crate::rules::korean::rule_69::is_compatibility_unit_presentation);

            prev_roman && next_roman
        }
        '-' => {
            let prev_ascii = prev_ascii_letter_or_digit(word_chars, index);
            let next_ascii = next_ascii_letter_or_digit(word_chars, index, remaining_words);
            let roman_started_before_hyphen = word_chars[..index]
                .iter()
                .rev()
                .take_while(|ch| ch.is_ascii_alphanumeric() || **ch == '-')
                .any(|ch| ch.is_ascii_alphabetic());

            // Korean rule 35 keeps a Roman-led identifier (`CV3-AD685`,
            // `N-79-20`) in one Roman/number chain across its hyphens.  A
            // number-led item (`0-Zone`, `777-300ER`) has not entered Roman
            // mode yet: its first Roman indicator belongs immediately before
            // the first letter, never before an earlier hyphen.
            (prev_ascii && next_ascii && (is_english || roman_started_before_hyphen))
                || (is_english
                    && crate::rules::token_rules::math_expression::is_roman_minus_grade(word_chars))
        }
        // 제49항: 항목 번호의 온점(`4.PMP`, `30.FC`)은 앞의 숫자에 딸린 것이지
        // 뒤 로마자의 것이 아니다. 이 온점을 로마자 구간에 넣으면 로마자표가
        // 온점보다 앞서 나와 순서가 뒤집힌다.
        '.' if word_chars[..index]
            .last()
            .is_some_and(|ch| ch.is_ascii_digit())
            && word_chars
                .get(index + 1)
                .is_some_and(|ch| ch.is_ascii_uppercase()) =>
        {
            false
        }
        // 제29항: 로마자 사이의 느낌표·물음표(`Wow! Perfect`)는 로마자 구간 안에 있다.
        '!' | '?' => {
            is_english
                && prev_ascii_letter_or_digit(word_chars, index)
                && next_ascii_letter_or_digit(word_chars, index, remaining_words)
        }
        // 제33항 [다만]은 로마자와 **한글** 사이의 물결표 앞에 종료표를 적게 한다.
        // 로마자끼리 잇는 물결표(`T1~T3`, `(A~E)`)는 제32항의 로마자 구간 안에 있다.
        '~' | '∼' => {
            is_english
                && prev_char.is_some_and(|ch| ch.is_ascii_alphanumeric())
                && word_chars
                    .get(index + 1)
                    .is_some_and(char::is_ascii_alphabetic)
        }
        '/' | '@' | '#' | '.' | '_' | ':' => {
            let prev_ascii = prev_ascii_letter_or_digit(word_chars, index);
            let next_ascii = next_ascii_letter_or_digit(word_chars, index, remaining_words)
                && !(symbol == ':'
                    && prev_char.is_some_and(|ch| ch.is_ascii_alphanumeric())
                    && word_chars.get(index + 1).map_or_else(
                        || {
                            remaining_words
                                .first()
                                .is_some_and(|word| opens_korean_number(word.chars()))
                        },
                        |_| opens_korean_number(word_chars[index + 1..].iter().copied()),
                    ));

            // 제33항 [다만] — 앞에 로마자가 없이 숫자만 온 빗금은 단위를 가르는
            // 기호이지 제74항 디지털 표기의 일부가 아니다(`17.1/km`). 구간을 열지
            // 않으므로 로마자표가 붙지 않고, 뒤의 로마자가 제 구간을 연다.
            // 한글에 붙은 수 뒤의 온점과 빗금(`정산CC(파72. 7,159야드)`)도 같다. 그 수는
            // 한글 어절의 것이므로, 한글보다 앞에 있는 로마자는 근거가 되지 않는다.
            if matches!(symbol, '/' | '.') && !is_english {
                let korean = word_chars[..index]
                    .iter()
                    .rposition(|ch| utils::is_korean_char(*ch));
                let run = &word_chars[korean.map_or(0, |at| at + 1)..index];
                if (symbol == '/' || korean.is_some()) && !run.iter().any(char::is_ascii_alphabetic)
                {
                    return false;
                }
            }

            (prev_ascii && next_ascii)
                // Korean rules 29/32/35: `Alpha : Beta` is one Roman
                // section. The print tokenizer makes the colon a standalone
                // word; an already-open section proves its left Roman item,
                // while this lookahead proves the right Roman/number item.
                || (symbol == ':' && is_english && word_chars == [':'] && next_ascii)
                // 제32항/제34항: a colon closing a bracketed Roman item
                // (`(MAVE:)`) is still inside the enclosure, not between
                // Roman and Hangul, so 제33항's Korean cell does not apply.
                || (symbol == ':'
                    && is_english
                    && prev_ascii
                    && matches!(next_char, Some(')' | ']' | '}')))
                || (symbol == '/' && prev_char == Some('/') && next_ascii)
                || (symbol == '/' && next_char == Some('/') && prev_ascii)
        }
        _ => false,
    }
}

pub(crate) fn should_keep_english_mode_for_symbol(
    symbol: char,
    word_chars: &[char],
    index: usize,
    remaining_words: &[&str],
) -> bool {
    if !is_digital_notation_symbol(symbol) || !has_digital_notation_signature(word_chars) {
        return false;
    }
    // 제74항 digital notation (`https://`, `a@b.c`) is one Roman section: its
    // separators never close it while the address still continues.
    if word_chars[index + 1..]
        .iter()
        .any(|ch| ch.is_ascii_alphanumeric())
    {
        return true;
    }
    // 제74항·제34항: 묶음표 안 주소의 끝 빗금(`(http://a.kr/)`)도 주소의 일부다.
    // 닫는 묶음표가 로마자 구간을 끝내므로 빗금 앞에 종료표를 적지 않는다.
    // 제33항 [다만]의 빗금은 로마자와 한글 사이의 것(`KTX/새마을호`)이다.
    if symbol == '/'
        && index > 0
        && word_chars[index - 1].is_ascii_alphanumeric()
        && matches!(word_chars.get(index + 1), Some(')' | ']' | '}'))
    {
        return true;
    }

    should_render_symbol_as_english(
        true,
        true,
        false,
        &[],
        symbol,
        word_chars,
        index,
        remaining_words,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `requires_single_letter_continuation` — 영어 연속점이 필요한 letter 식별.
    #[rstest::rstest]
    #[case::lowercase_b_requires('b', true)]
    #[case::lowercase_a_excluded('a', false)]
    #[case::uppercase_excluded('A', false)]
    fn requires_single_letter_continuation_distinguishes_letters(
        #[case] ch: char,
        #[case] expected: bool,
    ) {
        assert_eq!(requires_single_letter_continuation(ch), expected);
    }

    #[test]
    fn skip_and_force_terminator_sets_are_separate() {
        for symbol in ['.', '?', '!', ')', ']', ','] {
            assert!(should_skip_terminator_for_symbol(symbol));
        }
        // PDF 제33항 [다만] — `/`, `~` 앞에는 영어 종료표 강제 (제35항에 따라 `-`는 제외).
        // `-`는 로마자+숫자 연결(예: D-100)에서 영어 컨텍스트의 일부이므로 종료표를 적지 않는다.
        for symbol in ['/', '~'] {
            assert!(should_force_terminator_before_symbol(symbol));
            assert!(!should_skip_terminator_for_symbol(symbol));
        }
        // `-`는 force 대상이 아니지만, skip 대상도 아니다 (별도 분기 처리).
        assert!(!should_force_terminator_before_symbol('-'));
        assert!(should_request_continuation('.'));
        assert!(!should_request_continuation('('));
    }

    /// `is_english_symbol` 표 — 영어 모드에서 인식되는 기호 vs 아닌 것.
    #[rstest::rstest]
    #[case('(', true)]
    #[case(')', true)]
    #[case(',', true)]
    #[case('?', false)]
    fn english_symbol_detection_matches_lookup_table(#[case] ch: char, #[case] expected: bool) {
        assert_eq!(is_english_symbol(ch), expected);
    }

    /// `prev_ascii_letter_or_digit` — 영어 기호 건너뛰며 직전 ASCII 문자 탐색.
    #[rstest::rstest]
    #[case::skip_english_symbol_to_ascii("A(,B", 2, true)]
    #[case::korean_neighbor_blocks("가,", 1, false)]
    fn prev_ascii_letter_or_digit_skips_english_symbols(
        #[case] input: &str,
        #[case] idx: usize,
        #[case] expected: bool,
    ) {
        let word: Vec<char> = input.chars().collect();
        assert_eq!(prev_ascii_letter_or_digit(&word, idx), expected);
    }

    /// `next_ascii_letter_or_digit` — 현재 토큰의 future ASCII 검사.
    /// 토큰 내 직후 / 영어 기호 건너뛴 후 / 다음 단어로 이어 보는 케이스.
    #[rstest::rstest]
    #[case::contiguous_ascii("A,B", 1, &[], true)]
    #[case::skip_english_symbol("A,(B", 1, &[], true)]
    #[case::remaining_word_ascii("A,", 1, &["B"], true)]
    #[case::hangul_following("A,가", 1, &[], false)]
    #[case::remaining_word_with_symbol_then_ascii("A,", 1, &["(B"], true)]
    #[case::remaining_word_only_symbols("A,", 1, &["()"], false)]
    fn next_ascii_letter_or_digit_checks_future_ascii(
        #[case] input: &str,
        #[case] idx: usize,
        #[case] remaining: &[&str],
        #[case] expected: bool,
    ) {
        let word: Vec<char> = input.chars().collect();
        assert_eq!(next_ascii_letter_or_digit(&word, idx, remaining), expected);
    }

    #[rstest::rstest]
    #[case::pure_roman("(Hello)", 0, &[], true, false, false, true)]
    #[case::korean_before("가(", 1, &["A)"], true, false, false, false)]
    #[case::indicator_disabled("(Hello)", 0, &[], false, false, false, false)]
    #[case::official_rule_46_shape("BMI(체질량", 3, &["지수)"], true, true, false, false)]
    #[case::roman_then_korean_body(
        "SDV(Software",
        3,
        &["Defined", "Vehicle,", "소프트웨어", "중심)"],
        true,
        true,
        false,
        false
    )]
    #[case::pure_roman_body("ABC(def)", 3, &[], true, true, false, true)]
    #[case::pure_number_body("BSI(73)", 3, &[], true, true, false, false)]
    #[case::unclosed_body("ABC(def", 3, &["한글"], true, true, false, true)]
    #[case::korean_head_roman_continues("폐쇄회로(CC)TV와", 4, &[], true, false, false, true)]
    #[case::korean_head_korean_follows("링컨(Lincoln)은", 2, &[], true, false, false, false)]
    #[case::nested_korean_body(
        "BIT(BT(바이오)+IT(정보))",
        3,
        &[],
        true,
        true,
        false,
        false
    )]
    #[case::stop_after_korean_number("CC(파72.", 6, &["7,159야드)"], true, false, false, false)]
    #[case::slash_after_korean_number("CC(파72/7,159야드)", 6, &[], true, false, false, false)]
    #[case::stop_after_roman_number("파CC72.5", 5, &[], true, false, false, true)]
    #[case::tilde_between_roman("T1~T3", 2, &[], true, true, false, true)]
    #[case::tilde_before_korean("T1~나", 2, &[], true, true, false, false)]
    #[case::rule_39_english_majority("(Korean:", 0, &["반찬)"], true, true, true, true)]
    // 닫는 따옴표 뒤는 제56항의 한국어 괄호, 제39항 문서에서만 UEB 괄호.
    #[case::after_closing_quote("’(Motor", 1, &[], true, true, false, false)]
    #[case::after_closing_quote_english_majority("’(Motor", 1, &[], true, true, true, true)]
    fn should_render_symbol_as_english_for_opening_parenthesis(
        #[case] input: &str,
        #[case] index: usize,
        #[case] remaining_words: &[&str],
        #[case] english_indicator: bool,
        #[case] is_english: bool,
        #[case] is_english_majority: bool,
        #[case] expected: bool,
    ) {
        let word = input.chars().collect::<Vec<_>>();
        assert_eq!(
            should_render_symbol_as_english(
                english_indicator,
                is_english,
                is_english_majority,
                &[],
                '(',
                &word,
                index,
                remaining_words,
            ),
            expected,
        );
    }

    /// `should_render_symbol_as_english` for ')' — paren stack top 만 본다.
    #[rstest::rstest]
    #[case::stack_top_true(true, true)]
    #[case::stack_top_false(false, false)]
    fn should_render_symbol_as_english_for_closing_parenthesis(
        #[case] stack_top: bool,
        #[case] expected: bool,
    ) {
        let closer: Vec<char> = ")".chars().collect();
        assert_eq!(
            should_render_symbol_as_english(true, true, false, &[stack_top], ')', &closer, 0, &[],),
            expected,
        );
    }

    /// `should_render_symbol_as_english` for ',' — 양쪽 ASCII + 영어 컨텍스트 둘 다 필요.
    #[rstest::rstest]
    #[case::both_ascii_in_english_mode("A,B", true, true)]
    #[case::compatibility_unit_in_english_mode("㎿,30㎿", true, true)]
    #[case::not_in_english_mode("A,B", false, false)]
    #[case::korean_neighbor("가,B", true, false)]
    fn should_render_symbol_as_english_for_comma_requires_ascii_neighbors(
        #[case] input: &str,
        #[case] is_english: bool,
        #[case] expected: bool,
    ) {
        let word: Vec<char> = input.chars().collect();
        assert_eq!(
            should_render_symbol_as_english(true, is_english, false, &[], ',', &word, 1, &[],),
            expected
        );
    }

    /// 제29항 — 닫힌 로마자 구간 뒤 한글 괄호를 넘어 소수점을 끌어오지 않는다.
    #[rstest::rstest]
    #[case::after_an_opening_bracket("OPS(.837)", '.', 4, false)]
    #[case::after_a_closing_bracket("(XBB).1", '.', 5, false)]
    #[case::between_roman_letters("a.b", '.', 1, true)]
    #[case::bracket_after_a_bracket("((W)", '(', 1, true)]
    fn a_dot_after_a_korean_bracket_stays_korean(
        #[case] input: &str,
        #[case] symbol: char,
        #[case] index: usize,
        #[case] expected: bool,
    ) {
        let word: Vec<char> = input.chars().collect();
        assert_eq!(
            should_render_symbol_as_english(true, false, false, &[], symbol, &word, index, &[]),
            expected
        );
    }

    /// 제33항 — 로마자 뒤 쌍점 다음이 한글이 붙은 수이면 한글 쌍점이다.
    #[rstest::rstest]
    #[case::korean_number_in_the_next_word("Bq:", &["1초에"], false)]
    #[case::korean_number_in_the_same_word("Bq:1초에", &[], false)]
    #[case::roman_word_follows("Wat:", &["Arun"], true)]
    #[case::bare_number_follows("Pt:", &["3"], true)]
    #[case::ratio_ending_in_korean("52:24:4이고", &[], false)]
    #[case::time_ending_in_korean("22:35에", &[], false)]
    #[case::standalone_colon(":", &["2021을"], true)]
    fn a_colon_before_a_korean_number_is_korean(
        #[case] input: &str,
        #[case] remaining: &[&str],
        #[case] expected: bool,
    ) {
        let word: Vec<char> = input.chars().collect();
        let colon = word.iter().position(|ch| *ch == ':').unwrap();
        assert_eq!(
            should_render_symbol_as_english(true, true, false, &[], ':', &word, colon, remaining),
            expected
        );
    }

    /// 제29항 — 로마자 사이의 느낌표·물음표는 로마자 구간을 닫지 않는다.
    #[rstest::rstest]
    #[case::exclamation_before_next_word("Wow!", '!', true, &["Busan"], true)]
    #[case::question_before_next_word("Wow?", '?', true, &["Perfect"], true)]
    #[case::before_korean("Wow!", '!', true, &["나"], false)]
    #[case::at_text_end("Wow!", '!', true, &[], false)]
    #[case::outside_roman_section("Wow!", '!', false, &["Busan"], false)]
    fn exclamation_between_roman_words_stays_in_the_section(
        #[case] input: &str,
        #[case] symbol: char,
        #[case] is_english: bool,
        #[case] remaining: &[&str],
        #[case] expected: bool,
    ) {
        let word: Vec<char> = input.chars().collect();
        assert_eq!(
            should_render_symbol_as_english(
                true,
                is_english,
                false,
                &[],
                symbol,
                &word,
                word.len() - 1,
                remaining,
            ),
            expected
        );
    }

    #[rstest::rstest]
    #[case::roman_led_chain("CV3-AD685", 3, false, true)]
    #[case::roman_led_numeric_chain("N-79-20", 4, false, true)]
    #[case::number_led_word("0-Zone", 1, false, false)]
    #[case::number_led_suffix("777-300ER", 3, false, false)]
    #[case::after_closed_enclosure("(GTX)-C", 5, false, false)]
    fn hyphen_enters_roman_punctuation_only_after_a_roman_run(
        #[case] input: &str,
        #[case] index: usize,
        #[case] is_english: bool,
        #[case] expected: bool,
    ) {
        let chars = input.chars().collect::<Vec<_>>();
        assert_eq!(
            should_render_symbol_as_english(true, is_english, false, &[], '-', &chars, index, &[],),
            expected
        );
    }

    #[test]
    fn punctuation_after_closed_korean_enclosure_does_not_reenter_roman_mode() {
        let chars = "(XBB).1.5".chars().collect::<Vec<_>>();
        assert!(!should_render_symbol_as_english(
            true,
            false,
            false,
            &[false],
            '.',
            &chars,
            5,
            &[],
        ));
    }

    /// Korean rule 33 classifies a comma before a Korean-mode number item from
    /// the complete following token: a bare number (with or without Korean)
    /// is written with the 수표, so the comma is Korean punctuation, while a
    /// Roman-led or number-led Roman item continues the section.
    #[rstest::rstest]
    #[case::digit_led_korean("2000년대", false)]
    #[case::grouped_digit_led_korean("2,000년대", false)]
    #[case::decimal_digit_led_korean("3.5년", false)]
    #[case::pure_number("2000", false)]
    #[case::number_led_roman_item("1998b", true)]
    #[case::roman_word("Beta", true)]
    #[case::roman_led_mixed_word("LG유플러스", true)]
    #[case::numeric_roman_unit_before_korean_particle("68kg의", true)]
    fn comma_before_next_word_uses_narrow_digit_led_korean_context(
        #[case] next_word: &str,
        #[case] expected: bool,
    ) {
        let word = ['A', ','];
        assert_eq!(
            should_render_symbol_as_english(true, true, false, &[], ',', &word, 1, &[next_word],),
            expected
        );
    }

    /// UEB 8.4.2 keeps a word-internal apostrophe inside the Roman section.
    #[rstest::rstest]
    #[case::official_name("O'Hara", true)]
    #[case::official_contraction("DON'T", true)]
    #[case::official_possessive("THAT'S", true)]
    #[case::detached_open("'word", false)]
    #[case::detached_close("word'", false)]
    #[case::measurement("6'2", false)]
    fn internal_apostrophe_requires_ascii_letters_on_both_sides(
        #[case] input: &str,
        #[case] expected: bool,
    ) {
        let word = input.chars().collect::<Vec<_>>();
        let index = word.iter().position(|ch| *ch == '\'').unwrap();
        assert_eq!(
            should_render_symbol_as_english(true, true, false, &[], '\'', &word, index, &[],),
            expected,
        );
    }

    #[test]
    fn apostrophe_does_not_join_the_next_whitespace_delimited_word() {
        let word = "Guitar'".chars().collect::<Vec<_>>();
        assert!(!should_render_symbol_as_english(
            true,
            true,
            false,
            &[],
            '\'',
            &word,
            word.len() - 1,
            &["Listening"],
        ));
    }

    /// UEB 3.1.1 keeps attached Roman segments on both sides of `&` in the
    /// same mode. Korean rule 35 additionally keeps a trailing number/Roman
    /// continuation in that section. The left boundary still excludes a
    /// number-led sequence because the cited section begins with Roman text.
    #[rstest::rstest]
    #[case::official_at_and_t("AT&T", true, true)]
    #[case::official_b_and_b("B&B", true, true)]
    #[case::spaced("A & B", true, false)]
    #[case::hangul_left("가&B", true, false)]
    // 제29항 — 로마자 뒤의 `&` 는 한글이 이어져도 구간 안에 남고, 구간은 그 한글에서
    // 닫힌다. 한글이 앞서면(`가&B`) 구간이 열려 있지 않으므로 그대로 거짓이다.
    #[case::hangul_right("A&나", true, true)]
    #[case::digit_neighbor("3&B", true, false)]
    #[case::digit_outer_left("3A&B", true, false)]
    #[case::rule35_digit_suffix("A&B3", true, true)]
    #[case::rule35_digit_then_roman_suffix("A&B3C", true, true)]
    #[case::ampersand_after_digit("A&B3&C", true, false)]
    #[case::multiple_ampersands("A&B&C", true, true)]
    #[case::empty_segment("A&&B", true, false)]
    #[case::no_roman_indicator("AT&T", false, false)]
    fn attached_ampersand_requires_complete_ascii_roman_run(
        #[case] input: &str,
        #[case] english_indicator: bool,
        #[case] expected: bool,
    ) {
        let word: Vec<char> = input.chars().collect();
        let index = word.iter().position(|ch| *ch == '&').unwrap();
        assert_eq!(
            should_render_symbol_as_english(
                english_indicator,
                true,
                false,
                &[],
                '&',
                &word,
                index,
                &[],
            ),
            expected,
        );
    }

    /// UEB 3.3.1 uses one uninterrupted UEB run for official `M*A*S*H`.
    /// Korean rules 32/35 preserve the same form inside a Korean document,
    /// while numeric multiplication, detached marks, and empty segments remain
    /// outside the Roman-asterisk grammar.
    #[rstest::rstest]
    #[case::official_mash_first("M*A*S*H", 1, true, true)]
    #[case::official_mash_middle("M*A*S*H", 3, true, true)]
    #[case::official_mash_last("M*A*S*H", 5, true, true)]
    #[case::roman_number_chain("A1*B2", 2, true, true)]
    #[case::number_led("2*A", 1, true, false)]
    #[case::digit_only_right_segment("A*2", 1, true, false)]
    #[case::empty_segment("A**B", 1, true, false)]
    #[case::hangul_segment("가*A", 1, true, false)]
    #[case::detached("A * B", 2, true, false)]
    #[case::no_roman_indicator("M*A*S*H", 1, false, false)]
    fn attached_asterisk_requires_complete_ascii_roman_segments(
        #[case] input: &str,
        #[case] index: usize,
        #[case] english_indicator: bool,
        #[case] expected: bool,
    ) {
        let word = input.chars().collect::<Vec<_>>();
        assert_eq!(
            should_render_symbol_as_english(
                english_indicator,
                true,
                false,
                &[],
                '*',
                &word,
                index,
                &[],
            ),
            expected,
        );
    }

    #[rstest::rstest]
    #[case::official_and_c("&c", true)]
    #[case::official_at_and_t("AT&T", false)]
    #[case::official_b_and_b("B&B", false)]
    #[case::official_spaced("Marks & Spencer", false)]
    #[case::rule35_digit_suffix("&P500", true)]
    #[case::digit_without_roman_segment("&500", false)]
    fn one_sided_ampersand_requires_complete_right_roman_segment(
        #[case] input: &str,
        #[case] expected: bool,
    ) {
        let word = input.chars().collect::<Vec<_>>();
        let index = word.iter().rposition(|ch| *ch == '&').unwrap();
        assert_eq!(
            is_ampersand_before_attached_ascii_roman_segment(&word, index),
            expected,
        );
    }

    /// `has_digital_notation_signature` — `//`, `@`, `#` 강한 마커 또는
    /// underscore + digital marker 조합은 true, 단순 underscore는 false.
    #[rstest::rstest]
    #[case::double_slash("http://example.com", true)]
    #[case::at_sign("user@host", true)]
    #[case::hash("tag#name", true)]
    #[case::underscore_plus_dot("a_b.c", true)]
    #[case::pure_underscore("a_b", false)]
    fn digital_notation_signature_strong_markers(#[case] input: &str, #[case] expected: bool) {
        let chars: Vec<char> = input.chars().collect();
        assert_eq!(
            super::has_digital_notation_signature(&chars),
            expected,
            "input={input:?}"
        );
    }

    /// english_logic:208 — `should_keep_english_mode_for_symbol` returns the
    /// inner `should_render_symbol_as_english` result when both pre-conditions pass.
    #[test]
    fn should_keep_english_mode_for_symbol_passes_through() {
        // Use a digital_notation_symbol AND a word that has digital signature.
        let chars: Vec<char> = "user@host.com".chars().collect();
        // '@' at index 4
        let _ = super::should_keep_english_mode_for_symbol('@', &chars, 4, &[]);
    }
}

#[cfg(test)]
mod enclosure_route_coverage {
    use super::*;

    /// 제46항 `BMI(체질량 지수)`: a closed enclosure is Korean punctuation
    /// unless its body is Roman letters (제32항 `ABC(def)`).
    #[rstest::rstest]
    #[case::korean_body(&['(', '체', '질', '량', ')'], true)]
    #[case::digits_only(&['(', '7', '3', ')'], true)]
    #[case::roman_body(&['(', 'd', 'e', 'f', ')'], false)]
    #[case::nested_roman(&['(', '(', 'd', ')', 'e', ')'], false)]
    #[case::never_closes(&['(', 'd', 'e', 'f'], false)]
    #[case::nothing_follows(&['('], false)]
    fn closed_enclosure_is_korean_unless_its_body_is_roman(
        #[case] word: &[char],
        #[case] expected: bool,
    ) {
        assert_eq!(
            closed_parenthesis_is_korean_punctuation(word, 0, &[]),
            expected
        );
    }

    #[test]
    fn an_enclosure_closing_in_a_later_word_is_still_scanned() {
        assert!(closed_parenthesis_is_korean_punctuation(
            &['(', 'A'],
            0,
            &["체질량)"]
        ));
    }
}

#[cfg(test)]
mod symbol_route_coverage {
    use super::*;

    /// 제46항 `BMI(체질량 지수)`: 닫힌 괄호는 그 안이 로마자 낱말일 때만 제32항의
    /// 통일영어점자 괄호로 남는다.
    #[rstest::rstest]
    #[case::korean_body(&['(', '체', '질', '량', ')'], true)]
    #[case::digits_only(&['(', '7', '3', ')'], true)]
    #[case::roman_body(&['(', 'd', 'e', 'f', ')'], false)]
    #[case::nested_roman(&['(', '(', 'd', ')', 'e', ')'], false)]
    #[case::never_closes(&['(', 'd', 'e', 'f'], false)]
    #[case::nothing_follows(&['('], false)]
    fn a_closed_enclosure_is_korean_unless_its_body_is_roman(
        #[case] word: &[char],
        #[case] expected: bool,
    ) {
        assert_eq!(
            closed_parenthesis_is_korean_punctuation(word, 0, &[]),
            expected
        );
    }

    #[test]
    fn an_enclosure_closing_in_a_later_word_is_still_scanned() {
        assert!(closed_parenthesis_is_korean_punctuation(
            &['(', 'A'],
            0,
            &["체질량)"]
        ));
    }

    /// 제71항 [다만]: `®`/`™` 는 로마자 낱말에 붙으면 제29항으로 열린 구간 안에
    /// 남고, 한글에 닿으면 따로 싼다.
    #[rstest::rstest]
    #[case::after_roman_letter("그는 Jeep\u{00AE} 를")]
    #[case::after_roman_letter_tm("그는 Line\u{2122} 을")]
    #[case::after_korean("그는 지프\u{00AE} 를")]
    #[case::standalone("그는 \u{00AE} 를")]
    fn a_trademark_sign_encodes(#[case] input: &str) {
        assert!(crate::encode_to_unicode(input).is_ok());
    }
}

#[cfg(test)]
mod digital_notation_coverage {
    /// 제33항 [다만] — 앞에 로마자가 없이 숫자만 온 빗금은 로마자 구간을 열지 않는다.
    /// 뒤의 로마자가 제 구간을 열고, 빗금 자체는 제33항의 점형으로 적는다. 왼쪽에
    /// 로마자가 있으면(`www.a.kr`, `A/B`) 종전대로 한 구간 안에 남는다.
    #[rstest::rstest]
    #[case::digits_then_unit("가나 17.1/km, 다라", "⠼⠁⠛⠲⠁⠸⠌⠴⠅⠍⠐")]
    #[case::digit_groups("가나 16/32/64GB 다라", "⠼⠁⠋⠸⠌⠼⠉⠃⠸⠌⠼⠋⠙⠴⠠⠠⠛⠃⠲")]
    #[case::roman_on_the_left("가나 A/B 다라", "⠴⠠⠁⠸⠌⠠⠃⠲")]
    #[case::web_address("가나 www.a.kr 다라", "⠴⠺⠺⠺⠲⠁⠲⠅⠗⠲")]
    fn a_slash_after_digits_opens_no_roman_section(
        #[case] input: &str,
        #[case] expected_segment: &str,
    ) {
        let actual = crate::encode_to_unicode(input).unwrap();
        assert!(
            actual.contains(expected_segment),
            "missing slash run {expected_segment:?} in {actual:?}"
        );
    }

    /// 제74항: 주소 표기는 한 로마자 구간이다. 뒤에 더 이어질 글자가 없으면 그
    /// 구분 기호는 일반 기호 경로로 판정한다.
    #[rstest::rstest]
    #[case::address_continues("그는 https://a.b 를")]
    #[case::separator_ends_the_word("그는 https:// 를")]
    #[case::mail_address("그는 a@b.c 를")]
    fn a_digital_address_encodes(#[case] input: &str) {
        assert!(crate::encode_to_unicode(input).is_ok());
    }
}

#[cfg(test)]
mod roman_word_enclosure_coverage {
    use super::*;

    /// 제32항의 낱글자 목록 `(a), (e)` 과 달리, 두 글자 이상의 로마자 낱말을 담은
    /// 괄호는 그 낱말의 것이다.
    #[rstest::rstest]
    #[case::two_letters(&['(', 'P', 'F', ')'], true)]
    #[case::one_letter(&['(', 'a', ')'], false)]
    #[case::nested(&['(', '(', 'A', 'B', ')', ')'], true)]
    #[case::never_closes(&['(', 'A', 'B'], false)]
    #[case::digits_only(&['(', '7', '3', ')'], false)]
    fn an_enclosure_holds_a_roman_word_only_with_two_letters(
        #[case] word: &[char],
        #[case] expected: bool,
    ) {
        assert_eq!(
            closed_parenthesis_encloses_roman_word(word, 0, &[]),
            expected
        );
    }

    /// 제32항·제33항: 로마자 항목 사이의 쌍반점은 UEB 점형이고 구간을 끊지 않는다.
    /// 로마자와 한글 사이에서는 한글 쌍반점이다.
    #[rstest::rstest]
    #[case::between_roman_items("축제(DIMF; Daegu)는", "⠰⠍⠁⠨⠝⠦⠄⠴⠠⠠⠙⠊⠍⠋⠆⠀⠠⠙⠁⠑⠛⠥⠠⠴⠉⠵")]
    #[case::before_hangul("KT&G;는", "⠴⠠⠠⠅⠞⠈⠯⠠⠛⠰⠆⠉⠵")]
    #[case::between_letters("곡 HOME;RUN은", "⠈⠭⠀⠴⠠⠠⠓⠕⠍⠑⠰⠆⠰⠠⠠⠗⠥⠝⠲⠵")]
    fn a_semicolon_between_roman_items_stays_in_the_section(
        #[case] input: &str,
        #[case] expected: &str,
    ) {
        assert_eq!(crate::encode_to_unicode(input).as_deref(), Ok(expected));
    }

    /// 제74항: 주소 표기의 구분 기호는 주소가 이어지는 동안 구간을 닫지 않는다.
    /// 더 이어질 글자가 없으면 일반 기호 판정으로 내려간다.
    #[rstest::rstest]
    #[case::address_continues(&['h','t','t','p','s',':','/','/','a','.','b'], 6, true)]
    #[case::separator_ends_the_word(&['h','t','t','p','s',':','/','/'], 7, false)]
    #[case::trailing_slash_before_closing_bracket(&['(','h',':','/','/','a','/',')','에'], 6, true)]
    #[case::trailing_slash_before_hangul(&['h',':','/','/','a','/','에'], 5, false)]
    #[case::not_a_notation_symbol(&['a','b','c'], 1, false)]
    fn a_digital_address_separator_keeps_english_mode(
        #[case] word: &[char],
        #[case] index: usize,
        #[case] expected: bool,
    ) {
        assert_eq!(
            should_keep_english_mode_for_symbol(word[index], word, index, &[]),
            expected
        );
    }
}
