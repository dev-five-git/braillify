use std::borrow::Cow;

use super::context::EncoderState;

/// Preserve query separators through digital prefix encoding and 제39항 Hangul
/// wrapping, both of which can detach a parameter from its URL before 제46항.
pub(crate) const QUERY_EQUALS: char = '\u{E008}';

fn mark_query_equals(text: Cow<'_, str>) -> Cow<'_, str> {
    if !text.contains('?') || !text.contains('=') {
        return text;
    }
    let mut query = false;
    let mut start = 0;
    let mut marked = String::with_capacity(text.len());
    for (i, ch) in text.char_indices() {
        if ch.is_whitespace()
            || matches!(
                ch,
                '(' | ')' | '[' | ']' | '<' | '>' | '"' | '“' | '”' | '‘' | '’' | '\'' | '#'
            )
        {
            start = i + ch.len_utf8();
            query = false;
        } else if ch == '?' && !query {
            let address = &text[start..i];
            let host = address.split('/').next().unwrap_or_default();
            query = address.contains("://")
                || host.rsplit_once('.').is_some_and(|(name, suffix)| {
                    !name.is_empty()
                        && suffix.len() >= 2
                        && suffix.bytes().all(|b| b.is_ascii_alphabetic())
                });
        }
        marked.push(if query && ch == '=' { QUERY_EQUALS } else { ch });
    }
    if marked == text {
        text
    } else {
        Cow::Owned(marked)
    }
}

pub struct DocumentIR<'a> {
    pub tokens: Vec<Token<'a>>,
    pub state: EncoderState,
}

#[derive(Debug, Clone)]
pub enum Token<'a> {
    Word(WordToken<'a>),
    Space(SpaceKind),
    Fraction(FractionToken),
    Mode(ModeEvent),
    PreEncoded(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct WordToken<'a> {
    pub text: Cow<'a, str>,
    pub chars: Vec<char>,
    pub meta: WordMeta,
}

#[derive(Debug, Clone, Copy)]
pub struct WordMeta {
    pub has_korean: bool,
    pub is_all_uppercase: bool,
    pub starts_with_ascii: bool,
    pub has_ascii_alphabetic: bool,
}

impl WordMeta {
    pub fn from_chars(chars: &[char]) -> WordMeta {
        let has_korean = chars
            .iter()
            .any(|ch| (0xAC00..=0xD7A3).contains(&(*ch as u32)));
        let ascii_letter_count = chars.iter().filter(|ch| ch.is_ascii_alphabetic()).count();
        let has_ascii_alphabetic = ascii_letter_count > 0;

        let starts_with_ascii = chars.first().is_some_and(char::is_ascii_alphabetic);
        // UEB 8.4.1-8.4.2 applies the capitals-word indicator to the initial
        // uppercase letters-sequence and terminates it at the first nonletter.
        // Korean rule 35's `MP3` therefore still pre-emits capitals-word mode
        // for `MP`, while UEB's `B&B` does not do so for its one-letter prefix.
        // Mixed-case forms stay on the span path, which can emit the required
        // capitals terminator before a lowercase continuation (`TVOntario`).
        let initial_uppercase_count = chars
            .iter()
            .take_while(|ch| ch.is_ascii_uppercase())
            .count();
        let all_ascii_letters_uppercase = chars
            .iter()
            .filter(|ch| ch.is_ascii_alphabetic())
            .all(|ch| ch.is_ascii_uppercase());
        let is_all_uppercase = initial_uppercase_count >= 2 && all_ascii_letters_uppercase;

        WordMeta {
            has_korean,
            is_all_uppercase,
            starts_with_ascii,
            has_ascii_alphabetic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceKind {
    Regular,
}

#[derive(Debug, Clone)]
pub struct FractionToken {
    pub whole: Option<String>,
    pub numerator: String,
    pub denominator: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeEvent {
    EnterEnglish,
    EnterEnglishContinue,
    CapsWord,
    CapsPassageStart,
    CapsPassageEnd,
    /// Grade-1 indicator (⠰, byte 48). Required before CapsWord/CapsPassage when the
    /// uppercase ASCII letters spell a multi-letter shortform/contraction (UEB 5.7.2 + 10.9).
    /// Example: "CD" → ⠰⠠⠠⠉⠙ because ⠉⠙ alone = "could" shortform.
    Grade1Indicator,
}

impl<'a> DocumentIR<'a> {
    pub fn parse(text: &'a str, english_indicator: bool) -> Self {
        let raw_words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
        // Every math span holds an `=`; text without one has nothing to merge.
        let has_equals = text.contains('=');
        let mut tokens = Vec::new();
        let mut i = 0usize;

        while i < raw_words.len() {
            let mut owned_merged: Option<String> = None;
            let mut consumed = 1usize;

            // Merge $...$ expressions that may contain spaces into a single token.
            let first = raw_words[i];
            let mut dollar_count = first.chars().filter(|c| *c == '$').count();
            if dollar_count % 2 == 1 {
                let mut merged = first.to_string();
                let mut j = i + 1;
                while j < raw_words.len() {
                    merged.push(' ');
                    merged.push_str(raw_words[j]);
                    dollar_count += raw_words[j].chars().filter(|c| *c == '$').count();
                    j += 1;
                    if dollar_count % 2 == 0 {
                        break;
                    }
                }
                consumed = j.saturating_sub(i);
                owned_merged = Some(merged);
            } else if has_equals
                && let Some((merged, merged_count)) = merge_math_span(&raw_words, i)
            {
                consumed = merged_count;
                owned_merged = Some(merged);
            }

            let text_cow = match owned_merged {
                Some(merged) => Cow::Owned(merged),
                None => Cow::Borrowed(raw_words[i]),
            };

            let text_cow = mark_query_equals(text_cow);
            let chars: Vec<char> = text_cow.chars().collect();
            let meta = WordMeta::from_chars(&chars);
            tokens.push(Token::Word(WordToken {
                text: text_cow,
                chars,
                meta,
            }));

            i += consumed;
            if i < raw_words.len() {
                tokens.push(Token::Space(SpaceKind::Regular));
            }
        }

        DocumentIR {
            tokens,
            state: EncoderState::new(english_indicator),
        }
    }
}

fn is_korean_char(c: char) -> bool {
    let code = c as u32;
    (0xAC00..=0xD7A3).contains(&code) || (0x3131..=0x3163).contains(&code)
}

fn is_math_span_char(c: char) -> bool {
    is_korean_char(c)
        || c.is_ascii_alphanumeric()
        || matches!(
            c,
            '=' | '+'
                | '-'
                | '\u{2212}'
                | '×'
                | '÷'
                | '/'
                | '√'
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | ','
                | '.'
                | '!'
                | '<'
                | '>'
                | ':'
                | ';'
                | '\''
                | '"'
        )
}

/// Merge the words from `start` into one math span (`x = {1, 2}`, `넓이 = 가로 × 세로`).
///
/// Both kinds of span need an `=`, so a run of span words without one is skipped
/// before any merging. The character flags are accumulated word by word, which
/// keeps the scan linear in the run instead of re-reading the merged text.
fn merge_math_span(raw_words: &[&str], start: usize) -> Option<(String, usize)> {
    // Closure (not bare fn) is intentional: forces tarpaulin to attribute
    // the call to `is_math_span_char` body instead of fn declaration line.
    #[allow(clippy::redundant_closure)]
    let run = raw_words[start..]
        .iter()
        .take_while(|word| word.chars().all(|c| is_math_span_char(c)))
        .count();
    let run_words = &raw_words[start..start + run];
    if !run_words.iter().any(|word| word.contains('=')) {
        return None;
    }

    let mut paren_balance = 0i32;
    let mut square_balance = 0i32;
    let mut curly_balance = 0i32;
    let mut saw_korean = false;
    let mut saw_trigger = false;
    let mut saw_ellipsis = false;
    let mut saw_equals = false;
    let mut saw_open_curly = false;
    let mut saw_close_curly = false;
    let mut saw_times_or_root = false;
    let mut saw_ascii_letter = false;
    let mut saw_spaced_operator = false;
    let mut best_len: Option<usize> = None;

    for (offset, word) in run_words.iter().enumerate() {
        // Words are joined by single spaces, so `...` never spans two words.
        saw_ellipsis |= word.contains("...");
        saw_spaced_operator |= matches!(*word, "=" | "×" | "÷" | "+" | "-" | "\u{2212}");
        for ch in word.chars() {
            saw_korean |= is_korean_char(ch);
            saw_ascii_letter |= ch.is_ascii_alphabetic();
            saw_trigger |= matches!(
                ch,
                '=' | '×' | '÷' | '/' | '√' | '{' | '}' | '[' | ']' | '(' | ')'
            );
            match ch {
                '(' => paren_balance += 1,
                ')' => paren_balance -= 1,
                '[' => square_balance += 1,
                ']' => square_balance -= 1,
                '{' => {
                    curly_balance += 1;
                    saw_open_curly = true;
                }
                '}' => {
                    curly_balance -= 1;
                    saw_close_curly = true;
                }
                '=' => saw_equals = true,
                '×' | '√' => saw_times_or_root = true,
                _ => {}
            }
        }

        let balanced = paren_balance == 0 && square_balance == 0 && curly_balance == 0;
        let multi_word = offset > 0;
        let looks_like_span = saw_trigger || saw_ellipsis;
        let is_brace_math = saw_equals && saw_open_curly && saw_close_curly;
        // BMI 같은 영문자 + 한글 mixed (`BMI(체질량 지수) = ...`)는 일반 한국어 path가
        // 더 잘 처리. mixed_korean_math 분기는 순수 한글 명사구 + 수식 입력만 대상으로.
        // 띄어 쓴 연산 기호가 있어야 낱말들이 한 식의 항이다(`넓이 = 가로 × 세로`). 수식
        // 낱말 하나가 한글 낱말 옆에 있을 뿐인 문장(`값은 4×4=16`)은 묶지 않는다.
        let is_mixed_korean_math = saw_korean
            && saw_equals
            && saw_times_or_root
            && saw_spaced_operator
            && !saw_ascii_letter;

        if multi_word && balanced && looks_like_span && (is_brace_math || is_mixed_korean_math) {
            best_len = Some(offset + 1);
        }
    }

    best_len.map(|len| (run_words[..len].join(" "), len))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 띄어 쓴 연산 기호가 있어야 한글 낱말들이 한 식으로 묶인다. 수식 낱말 하나가 한글
    /// 낱말 옆에 있을 뿐이면 따로 둔다.
    #[rstest::rstest]
    #[case::spaced_korean_terms(&["넓이", "=", "가로", "×", "세로"], Some(5))]
    #[case::formula_word_beside_korean(&["값은", "4×4=16"], None)]
    #[case::formula_word_with_particle(&["각각", "4×4=16을", "쌓은"], None)]
    #[case::set_braces(&["x", "=", "{1,", "2}"], Some(4))]
    fn merges_a_korean_span_only_around_spaced_operators(
        #[case] words: &[&str],
        #[case] merged_words: Option<usize>,
    ) {
        assert_eq!(
            merge_math_span(words, 0).map(|(_, count)| count),
            merged_words
        );
    }

    /// 문장이 수식 낱말로 끝나도 제11항의 두 칸만 띈다.
    #[rstest::rstest]
    #[case::sentence_final_formula("값은 4×4=16", "⠫⠃⠄⠵⠀⠀⠼⠙⠡⠼⠙⠒⠒⠼⠁⠋")]
    #[case::fragment_with_particle("각각 4×4=16을 쌓은", "⠫⠁⠫⠁⠀⠼⠙⠡⠼⠙⠒⠒⠼⠁⠋⠮⠀⠠⠇⠴⠵")]
    fn a_formula_word_is_not_merged_with_its_neighbours(
        #[case] input: &str,
        #[case] expected: &str,
    ) {
        assert_eq!(crate::encode_to_unicode(input).as_deref(), Ok(expected));
    }

    #[test]
    fn word_meta_korean_only() {
        let chars: Vec<char> = "안녕".chars().collect();
        let meta = WordMeta::from_chars(&chars);
        assert!(meta.has_korean);
        assert!(!meta.has_ascii_alphabetic);
        assert!(!meta.starts_with_ascii);
        assert!(!meta.is_all_uppercase);
    }

    #[test]
    fn word_meta_english_uppercase() {
        let chars: Vec<char> = "ATM".chars().collect();
        let meta = WordMeta::from_chars(&chars);
        assert!(!meta.has_korean);
        assert!(meta.has_ascii_alphabetic);
        assert!(meta.starts_with_ascii);
        assert!(meta.is_all_uppercase);
    }

    /// UEB 8.4.2 terminates capitals word mode at a nonalphabetic symbol.
    /// The official UEB 3.1.1/8.4 and Korean rule-35 examples distinguish a
    /// multi-letter initial sequence from a one-letter initial sequence.
    #[rstest::rstest]
    #[case::official_at_and_t("AT&T", true)]
    #[case::official_b_and_b("B&B", false)]
    #[case::official_mixed_case("TVOntario", false)]
    #[case::rule35_mp3("MP3", true)]
    fn word_meta_scopes_capitals_word_to_initial_letters_sequence(
        #[case] input: &str,
        #[case] expected: bool,
    ) {
        let chars = input.chars().collect::<Vec<_>>();
        assert_eq!(WordMeta::from_chars(&chars).is_all_uppercase, expected);
    }

    #[test]
    fn word_meta_mixed() {
        let chars: Vec<char> = "A한b".chars().collect();
        let meta = WordMeta::from_chars(&chars);
        assert!(meta.has_korean);
        assert!(meta.has_ascii_alphabetic);
        assert!(meta.starts_with_ascii);
        assert!(!meta.is_all_uppercase);
    }

    #[test]
    fn token_debug_clone_works() {
        let token = Token::Word(WordToken {
            text: Cow::Borrowed("hello"),
            chars: vec!['h', 'e', 'l', 'l', 'o'],
            meta: WordMeta::from_chars(&['h', 'e', 'l', 'l', 'o']),
        });
        let cloned = token.clone();
        assert!(format!("{cloned:?}").contains("Word"));
    }

    #[test]
    fn parse_simple_words() {
        let ir = DocumentIR::parse("hello world", false);
        assert_eq!(ir.tokens.len(), 3);

        match &ir.tokens[0] {
            Token::Word(w) => assert_eq!(w.text, "hello"),
            _ => panic!("expected first token to be word"),
        }
        assert!(matches!(ir.tokens[1], Token::Space(SpaceKind::Regular)));
        match &ir.tokens[2] {
            Token::Word(w) => assert_eq!(w.text, "world"),
            _ => panic!("expected third token to be word"),
        }
    }

    #[test]
    fn parse_empty() {
        let ir = DocumentIR::parse("", false);
        assert!(ir.tokens.is_empty());
    }

    #[test]
    fn parse_sets_meta() {
        let ir = DocumentIR::parse("ATM 한A", true);
        match &ir.tokens[0] {
            Token::Word(w) => {
                assert!(w.meta.is_all_uppercase);
                assert!(w.meta.starts_with_ascii);
            }
            _ => panic!("expected word"),
        }
        match &ir.tokens[2] {
            Token::Word(w) => {
                assert!(w.meta.has_korean);
                assert!(w.meta.has_ascii_alphabetic);
                assert!(!w.meta.is_all_uppercase);
            }
            _ => panic!("expected word"),
        }
    }
}
