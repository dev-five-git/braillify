//! 부록 1 「외국어 점자」 제1장 — 국어 문장 안의 다른 나라 글.
//!
//! 제1항은 외국어 점자를 그 나라의 점자 규정에 따라 적도록 하고, 제2항은 그 글의
//! 앞뒤에 적는 외국어표를 정한다. 그 나라 점자는 이 엔진이 알지 못하므로
//! [`crate::plugin`] 에 등록된 언어 플러그인에 맡기고, 여기서는 글자의 문자 체계로
//! 어느 언어인지 가려 외국어표로 감싼다.
//!
//! 플러그인이 등록되지 않은 언어의 글자는 건드리지 않는다. 그 글자는 전과 같이
//! 점역할 수 없는 글자로 남는다.

use std::borrow::Cow;

use crate::plugin;
use crate::rules::context::EncoderState;
use crate::rules::token::{Token, WordMeta, WordToken};
use crate::rules::token_rule::{TokenAction, TokenPhase, TokenRule};
use crate::unicode::decode_unicode;

pub struct ForeignLanguageRule;

static META: crate::rules::RuleMeta = crate::rules::RuleMeta {
    section: "1, 2, 4",
    subsection: None,
    name: "foreign_language_passage",
    standard_ref: "2024 Korean Braille Standard, 부록 1 외국어 점자 제1장 제1절 제1항·제2항·제4항",
    description: "국어 문장 안의 외국어는 그 나라 점자로 적고 외국어표로 감싼다",
};

/// 문자 체계로 알아볼 수 있는 언어 하나와 그 외국어표(제2항).
struct Script {
    /// [`crate::plugin`] 에 등록되는 언어 태그.
    language: &'static str,
    open: &'static [char],
    close: &'static [char],
    /// 이 언어의 글임을 알려 주는 글자.
    letter: fn(char) -> bool,
    /// 이 언어의 글 안에 함께 쓰이지만 혼자서는 이 언어라고 할 수 없는 글자.
    companion: fn(char) -> bool,
}

/// 일본어표 ⠸⠦ … ⠸⠴ 와 기타 외국어표 ⠰⠦ … ⠴ (제2항). 로마자로 적는 언어는
/// 문자만으로 가릴 수 없고, 한자만으로 된 글은 국어의 한자로 읽으므로 여기에 없다.
static SCRIPTS: [Script; 3] = [
    Script {
        language: "ja",
        open: &['⠸', '⠦'],
        close: &['⠸', '⠴'],
        letter: is_kana,
        companion: is_japanese_companion,
    },
    Script {
        language: "ru",
        open: &['⠰', '⠦'],
        close: &['⠴'],
        letter: is_cyrillic,
        companion: never,
    },
    Script {
        language: "ar",
        open: &['⠰', '⠦'],
        close: &['⠴'],
        letter: is_arabic,
        companion: never,
    },
];

fn is_kana(c: char) -> bool {
    matches!(c, 'ぁ'..='ゖ' | 'ゝ' | 'ゞ' | 'ァ'..='ヺ' | 'ー'..='ヾ')
}

/// 가나와 섞여 쓰이는 한자와 일본어 문장 부호.
fn is_japanese_companion(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '々' | '。' | '、' | '「' | '」')
}

fn is_cyrillic(c: char) -> bool {
    matches!(c, '\u{0400}'..='\u{04FF}')
}

fn is_arabic(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}')
}

fn never(_: char) -> bool {
    false
}

impl Script {
    fn holds(&self, c: char) -> bool {
        (self.letter)(c) || (self.companion)(c)
    }

    /// 낱말 안에서 이 언어의 글이 차지하는 자리. 이 언어의 글자가 하나는 있어야 한다.
    fn span(&self, chars: &[char]) -> Option<(usize, usize)> {
        let at = chars.iter().position(|c| (self.letter)(*c))?;
        let start = chars[..at]
            .iter()
            .rposition(|c| !self.holds(*c))
            .map_or(0, |before| before + 1);
        let end = chars[at..]
            .iter()
            .position(|c| !self.holds(*c))
            .map_or(chars.len(), |after| at + after);
        Some((start, end))
    }
}

/// 글자마다, 플러그인이 등록된 언어의 글 안에 있는지. 가나에 이어진 한자는 일본어
/// 글의 일부이므로 국어 한자음으로 바꾸어 읽지 않는다. 그런 글이 없으면 `None`.
pub(crate) fn passages(chars: &[char]) -> Option<Vec<bool>> {
    let script = SCRIPTS.iter().find(|script| {
        chars.iter().any(|c| (script.letter)(*c)) && plugin::supports(script.language)
    })?;
    let mut inside = vec![false; chars.len()];
    let mut start = 0;
    while start < chars.len() {
        let run = chars[start..]
            .iter()
            .position(|c| !script.holds(*c))
            .unwrap_or(chars.len() - start);
        let foreign = chars[start..start + run]
            .iter()
            .any(|c| (script.letter)(*c));
        inside[start..start + run].fill(foreign);
        start += run + 1;
    }
    Some(inside)
}

fn word<'a>(chars: &[char]) -> Token<'a> {
    Token::Word(WordToken {
        meta: WordMeta::from_chars(chars),
        chars: chars.to_vec(),
        text: Cow::Owned(chars.iter().collect()),
    })
}

/// 외국어 글 하나: 플러그인에 넘길 글, 그것이 차지한 토큰 수, 마지막 낱말에 남은 꼬리.
struct Passage {
    text: String,
    tokens: usize,
    tail: Vec<char>,
}

/// `index` 의 낱말 안 `start..end` 에서 시작한 글을, 빈칸을 두고 이어지는 같은
/// 언어의 낱말까지 넓힌다.
fn passage(
    script: &Script,
    tokens: &[Token<'_>],
    index: usize,
    first: &[char],
    end: usize,
    start: usize,
) -> Passage {
    let mut text: String = first[start..end].iter().collect();
    let mut tail = first[end..].to_vec();
    let mut count = 1;
    while tail.is_empty() {
        let (Some(Token::Space(_)), Some(Token::Word(next))) =
            (tokens.get(index + count), tokens.get(index + count + 1))
        else {
            break;
        };
        let Some((0, next_end)) = script.span(&next.chars) else {
            break;
        };
        text.push(' ');
        text.extend(&next.chars[..next_end]);
        tail = next.chars[next_end..].to_vec();
        count += 2;
    }
    Passage {
        text,
        tokens: count,
        tail,
    }
}

impl TokenRule for ForeignLanguageRule {
    fn meta(&self) -> &'static crate::rules::RuleMeta {
        &META
    }

    fn phase(&self) -> TokenPhase {
        TokenPhase::Normalization
    }

    fn priority(&self) -> u16 {
        0
    }

    fn apply<'a>(
        &self,
        tokens: &[Token<'a>],
        index: usize,
        _state: &mut EncoderState,
    ) -> Result<TokenAction<'a>, String> {
        let Some(Token::Word(first)) = tokens.get(index) else {
            return Ok(TokenAction::Noop);
        };
        let found = SCRIPTS.iter().find_map(|script| {
            let (start, end) = script.span(&first.chars)?;
            plugin::supports(script.language).then_some((script, start, end))
        });
        let Some((script, start, end)) = found else {
            return Ok(TokenAction::Noop);
        };
        let passage = passage(script, tokens, index, &first.chars, end, start);
        let cells = plugin::encode(script.language, &passage.text)?;
        // 제4항 — 글 전체가 외국어이면 외국어표를 적지 않는다.
        let whole = start == 0 && passage.tail.is_empty() && passage.tokens == tokens.len();
        let marks = |marks: &[char]| -> Vec<u8> {
            if whole {
                Vec::new()
            } else {
                marks.iter().copied().map(decode_unicode).collect()
            }
        };
        let mut encoded = marks(script.open);
        encoded.extend(cells);
        encoded.extend(marks(script.close));

        let mut replacement = Vec::new();
        if start > 0 {
            replacement.push(word(&first.chars[..start]));
        }
        replacement.push(Token::PreEncoded(encoded));
        if !passage.tail.is_empty() {
            replacement.push(word(&passage.tail));
        }
        Ok(TokenAction::ReplaceRange(passage.tokens, replacement))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 글자마다 ⠁ 하나, 빈칸은 빈칸으로 적는 플러그인. 엔진이 넘긴 글의 범위가
    /// 칸 수로 드러난다.
    fn counting(text: &str) -> Result<String, String> {
        Ok(text
            .chars()
            .map(|c| if c == ' ' { '⠀' } else { '⠁' })
            .collect())
    }

    /// The registry is shared by every test of the crate, so the tests that
    /// change these languages take turns.
    fn turn() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn with_plugins<R>(body: impl FnOnce() -> R) -> R {
        let _turn = turn();
        for script in &SCRIPTS {
            plugin::register_fn(script.language, counting).unwrap();
        }
        let result = body();
        for script in &SCRIPTS {
            plugin::unregister(script.language);
        }
        result
    }

    fn braille(text: &str) -> Result<String, String> {
        crate::encode_to_unicode(text)
    }

    #[rstest::rstest]
    #[case::japanese_word_with_a_particle("すし를", "⠸⠦⠁⠁⠸⠴⠐⠮")]
    #[case::kanji_beside_kana_belongs_to_the_passage("東京へ를", "⠸⠦⠁⠁⠁⠸⠴⠐⠮")]
    #[case::words_of_one_passage_share_the_marks("すし です를", "⠸⠦⠁⠁⠀⠁⠁⠸⠴⠐⠮")]
    #[case::korean_before_the_passage("말すし", "⠑⠂⠸⠦⠁⠁⠸⠴")]
    #[case::a_korean_word_ends_the_passage("すし 말", "⠸⠦⠁⠁⠸⠴⠀⠑⠂")]
    #[case::russian_takes_the_general_mark("да를", "⠰⠦⠁⠁⠴⠐⠮")]
    #[case::arabic_takes_the_general_mark("سلام를", "⠰⠦⠁⠁⠁⠁⠴⠐⠮")]
    fn a_foreign_passage_is_wrapped_in_its_marks(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(with_plugins(|| braille(text)).unwrap(), expected);
    }

    #[rstest::rstest]
    #[case::one_word("すし", "⠁⠁")]
    #[case::several_words("すし です", "⠁⠁⠀⠁⠁")]
    fn a_text_wholly_foreign_takes_no_marks(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(with_plugins(|| braille(text)).unwrap(), expected);
    }

    #[test]
    fn without_a_plugin_the_letters_stay_unreadable() {
        let _turn = turn();
        assert!(braille("すし를").is_err());
    }

    #[test]
    fn a_failing_plugin_fails_the_text() {
        let result = with_plugins(|| {
            plugin::register_fn("ja", |_: &str| Err("no reading".to_owned())).unwrap();
            braille("すし를")
        });
        assert!(result.is_err_and(|error| error.contains("no reading")));
    }

    #[test]
    fn kanji_is_part_of_a_passage_only_beside_kana() {
        let chars: Vec<char> = "東京へ 大阪".chars().collect();
        let inside = with_plugins(|| passages(&chars)).unwrap();
        assert_eq!(inside, [true, true, true, false, false, false]);
        assert!(with_plugins(|| passages(&['東', '京'])).is_none());
    }

    #[test]
    fn nothing_is_a_passage_without_a_plugin() {
        let _turn = turn();
        assert!(passages(&['す', 'し']).is_none());
    }

    #[rstest::rstest]
    #[case::kana_in_the_middle(&['東', 'へ', '京', '를'], Some((0, 3)))]
    #[case::kanji_alone_is_not_japanese(&['東', '京'], None)]
    #[case::after_korean(&['말', 'す'], Some((1, 2)))]
    fn the_span_of_japanese_in_a_word(
        #[case] chars: &[char],
        #[case] expected: Option<(usize, usize)>,
    ) {
        assert_eq!(SCRIPTS[0].span(chars), expected);
    }
}
