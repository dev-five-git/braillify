//! 입력 글자체 표기 — Markdown 글 안 강조의 부분집합.
//!
//! 묵자의 글자체(굵은 글자·기울인 글자·밑줄·필기체·점역자 정의 글자체)는 점자에서
//! 표지로 적는다(통일영어점자 §9, 한국 점자 제56항). 유니코드에는 굵은 문장 부호나
//! 기울인 숫자 같은 글자가 없으므로, 입력은 Markdown 의 글 안 문법으로 글자체를
//! 나타낸다.
//!
//! - `*기울임*`, `_기울임_`, `**굵게**`, `__굵게__` — CommonMark 강조 규칙(좌우 flanking,
//!   셋의 규칙). 짝이 맞지 않는 `*`·`_` 는 글자 그대로 남는다.
//! - `\*` — 백슬래시 뒤의 ASCII 문장 부호는 글자 그대로 읽는다. 그 밖의 `\` 는 글자다.
//! - `[글]{.underline}` — Pandoc span. 클래스는 `underline`, `script`, `bold`, `italic`,
//!   `tn1`…`tn5`(점역자 정의 글자체). 모르는 속성은 무시한다.
//!
//! 블록 문법(목록·제목)과 `~~`·`^`·`` ` ``·링크는 받지 않는다. `$…$`(LaTeX 수식)과
//! 여러 줄 그림(환핵·표·도형)은 Markdown 으로 읽지 않는다.
//!
//! 해석한 글자체는 엔진이 이미 받는 표기로 바꾼다. 한글이 든 글은 제56항 구간
//! 표지(sentinel U+E000~E007)로 감싸고, 그 밖의 글은 글자마다 뒤에 글자체 표지
//! ([`typeform_of_mark`])를 붙여 통일영어점자 파서가 §9 의 글자체 글자로 읽게 한다.

use std::borrow::Cow;
use std::cell::Cell;

use crate::rules::english_ueb::token::Typeform;

const ITALIC: u16 = 1;
const BOLD: u16 = 1 << 1;
const UNDERLINE: u16 = 1 << 2;
const SCRIPT: u16 = 1 << 3;
const TRANSCRIBER: [u16; 5] = [1 << 4, 1 << 5, 1 << 6, 1 << 7, 1 << 8];

/// 글자 뒤에 붙는 글자체 표지(사용자 영역 U+E010~). 입력에 직접 쓰는 글자가 아니라
/// [`lower`] 가 만든다.
const MARKS: [(char, Typeform); 13] = [
    ('\u{E010}', Typeform::Italic),
    ('\u{E011}', Typeform::Bold),
    ('\u{E012}', Typeform::BoldItalic),
    ('\u{E013}', Typeform::Underline),
    ('\u{E014}', Typeform::ItalicUnderline),
    ('\u{E015}', Typeform::BoldUnderline),
    ('\u{E016}', Typeform::BoldItalicUnderline),
    ('\u{E017}', Typeform::Script),
    ('\u{E018}', Typeform::Transcriber1),
    ('\u{E019}', Typeform::Transcriber2),
    ('\u{E01A}', Typeform::Transcriber3),
    ('\u{E01B}', Typeform::Transcriber4),
    ('\u{E01C}', Typeform::Transcriber5),
];

/// 글자 뒤에 붙은 글자체 표지의 글자체.
pub(crate) fn typeform_of_mark(mark: char) -> Option<Typeform> {
    MARKS
        .iter()
        .find(|(candidate, _)| *candidate == mark)
        .map(|(_, form)| *form)
}

fn mark_of(form: Typeform) -> char {
    MARKS
        .iter()
        .find(|(_, candidate)| *candidate == form)
        .map(|(mark, _)| *mark)
        .unwrap_or('\u{E010}')
}

/// 겹친 글자체를 통일영어점자 §9 의 글자체 하나로. 점자에 없는 조합이면 `None`.
fn typeform(styles: u16) -> Option<Typeform> {
    let form = match styles {
        ITALIC => Typeform::Italic,
        BOLD => Typeform::Bold,
        s if s == BOLD | ITALIC => Typeform::BoldItalic,
        UNDERLINE => Typeform::Underline,
        s if s == ITALIC | UNDERLINE => Typeform::ItalicUnderline,
        s if s == BOLD | UNDERLINE => Typeform::BoldUnderline,
        s if s == BOLD | ITALIC | UNDERLINE => Typeform::BoldItalicUnderline,
        SCRIPT => Typeform::Script,
        s => {
            let at = TRANSCRIBER.iter().position(|flag| *flag == s)?;
            [
                Typeform::Transcriber1,
                Typeform::Transcriber2,
                Typeform::Transcriber3,
                Typeform::Transcriber4,
                Typeform::Transcriber5,
            ][at]
        }
    };
    Some(form)
}

/// 한국 점자 제56항 — 글자체마다의 구간 표지(시작·끝 sentinel). 드러냄표와 밑줄은
/// 같은 표지(⠠⠤ … ⠤⠄)다.
fn korean_wraps(styles: u16) -> Vec<(char, char)> {
    let mut wraps = Vec::new();
    if styles & UNDERLINE != 0 {
        wraps.push(('\u{E000}', '\u{E001}'));
    }
    if styles & BOLD != 0 {
        wraps.push(('\u{E002}', '\u{E003}'));
    }
    if styles & TRANSCRIBER[0] != 0 {
        wraps.push(('\u{E004}', '\u{E005}'));
    }
    if styles & TRANSCRIBER[1] != 0 {
        wraps.push(('\u{E006}', '\u{E007}'));
    }
    wraps
}

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// 엔진은 글 일부를 다시 공개 함수로 점역하므로, 입력 표기는 가장 바깥 호출에서 한
/// 번만 푼다. 이미 푼 `\*` 의 `*` 를 다시 강조로 읽지 않기 위해서다.
pub(crate) struct Scope {
    outermost: bool,
}

impl Scope {
    pub(crate) fn enter() -> Self {
        let outermost = DEPTH.with(|depth| {
            let current = depth.get();
            depth.set(current + 1);
            current == 0
        });
        Self { outermost }
    }

    pub(crate) fn lower<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if self.outermost {
            lower(text)
        } else {
            Cow::Borrowed(text)
        }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

#[derive(Clone)]
struct Atom {
    ch: char,
    /// 백슬래시로 이스케이프했거나 `$…$` 안이라 표기로 읽지 않는 글자.
    literal: bool,
    removed: bool,
    styles: u16,
    /// 이 글자가 든 가장 안쪽 span. 강조는 같은 span 안에서만 짝을 짓는다.
    container: usize,
}

fn is_drawing_line(line: &str) -> bool {
    line.chars().any(|ch| ch != ' ')
        && line.chars().all(|ch| {
            matches!(ch, ' ' | '/' | '\\' | '|' | '─' | '│' | '-' | '=' | '‖')
                || ('\u{2500}'..='\u{257F}').contains(&ch)
        })
}

/// 줄마다 모양대로 그린 그림 — 선만으로 된 줄이 있는 여러 줄 글.
fn is_drawing(text: &str) -> bool {
    text.contains('\n') && text.split('\n').any(is_drawing_line)
}

/// 입력의 Markdown 글자체 표기를 엔진이 받는 표기로 바꾼다.
pub(crate) fn lower(text: &str) -> Cow<'_, str> {
    if !text.contains(['*', '_', '\\', '[']) || is_drawing(text) {
        return Cow::Borrowed(text);
    }
    let korean = text.chars().any(crate::utils::is_korean_char);
    let atoms = parse(text, korean);
    let kept: Vec<&Atom> = atoms.iter().filter(|atom| !atom.removed).collect();
    let lowered = if korean {
        korean_form(&kept)
    } else {
        english_form(&kept)
    };
    if lowered == text {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(lowered)
    }
}

/// [`crate::FormattingKind`] 의 글자체. Markdown 표기와 같은 짝을 쓴다 — 밑줄(`.underline`)과
/// 드러냄표(`Emphasis`)는 한글 글에서 같은 제56항 표지이고, `tn1`·`tn2` 는 `Custom1`·`Custom2`
/// 의 표지다([`korean_wraps`]).
fn kind_styles(kind: crate::FormattingKind) -> u16 {
    use crate::FormattingKind;
    match kind {
        FormattingKind::Italic => ITALIC,
        FormattingKind::Bold => BOLD,
        FormattingKind::Emphasis | FormattingKind::Underline => UNDERLINE,
        FormattingKind::Script => SCRIPT,
        FormattingKind::Custom1 => TRANSCRIBER[0],
        FormattingKind::Custom2 => TRANSCRIBER[1],
    }
}

/// 한글 없는 글의 글자체 구간(바이트 범위)을 통일영어점자 §9 글자체 표지로 바꾼다.
/// 글자는 그대로 읽고(Markdown 으로 풀지 않는다), 표지는 Markdown 입력 표기와 같게 붙인다.
/// 구간은 미리 검사한 것이어야 한다.
pub(crate) fn english_typeforms(text: &str, spans: &[crate::FormattingSpan]) -> String {
    let atoms: Vec<Atom> = text
        .char_indices()
        .map(|(offset, ch)| Atom {
            styles: spans
                .iter()
                .filter(|span| span.range.contains(&offset))
                .fold(0, |styles, span| styles | kind_styles(span.kind)),
            ..literal_atom(ch, true)
        })
        .collect();
    english_form(&atoms.iter().collect::<Vec<_>>())
}

/// 통일영어점자 §9 의 글자체 표지는 낱말·구간 단위로 적는다. 글자가 든 강조 구간 안의
/// 문장 부호는 구간에 딸려 따로 표지를 받지 않으므로 표지를 붙이지 않는다(`*despair,
/// and fell.*` 의 쉼표·마침표). 글자 없이 기호만 강조한 구간(`*9/11*`, `[!]{.bold}`)은
/// 그 기호가 강조의 몸이므로 표지를 붙인다.
fn english_form(atoms: &[&Atom]) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < atoms.len() {
        let styles = atoms[at].styles;
        let mut end = at;
        while end < atoms.len() && atoms[end].styles == styles {
            end += 1;
        }
        let run = &atoms[at..end];
        let has_letter = run.iter().any(|atom| atom.ch.is_alphabetic());
        for atom in run {
            out.push(atom.ch);
            let punctuation = !atom.ch.is_alphanumeric() && !atom.ch.is_whitespace();
            if atom.ch != ' '
                && atom.ch != '\n'
                && !(has_letter && punctuation)
                && let Some(form) = typeform(atom.styles)
            {
                out.push(mark_of(form));
            }
        }
        at = end;
    }
    out
}

fn korean_form(atoms: &[&Atom]) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < atoms.len() {
        let styles = atoms[at].styles;
        let mut end = at;
        while end < atoms.len() && atoms[end].styles == styles {
            end += 1;
        }
        let wraps = if styles == 0 {
            Vec::new()
        } else {
            korean_wraps(styles)
        };
        // 앞뒤 빈칸은 구간 밖에 둔다.
        let mut first = at;
        let mut last = end;
        while first < last && atoms[first].ch == ' ' {
            first += 1;
        }
        while last > first && atoms[last - 1].ch == ' ' {
            last -= 1;
        }
        out.extend(atoms[at..first].iter().map(|atom| atom.ch));
        if first < last {
            out.extend(wraps.iter().map(|(open, _)| *open));
            out.extend(atoms[first..last].iter().map(|atom| atom.ch));
            out.extend(wraps.iter().rev().map(|(_, close)| *close));
        }
        out.extend(atoms[last..end].iter().map(|atom| atom.ch));
        at = end;
    }
    out
}

/// `korean`: 한국 점자에는 기울임 표지가 없으므로 한 겹 구분자(`*글*`)는 짝을 짓지
/// 않고 묵자 그대로 둔다. 짝을 지으면 별표가 점자에서 사라진다.
fn parse(text: &str, korean: bool) -> Vec<Atom> {
    let source: Vec<char> = text.chars().collect();
    let mut atoms = Vec::with_capacity(source.len());
    let mut at = 0;
    let mut in_math = false;
    while at < source.len() {
        let ch = source[at];
        if ch == '$' && (in_math || source[at + 1..].contains(&'$')) {
            in_math = !in_math;
            atoms.push(literal_atom(ch, true));
            at += 1;
            continue;
        }
        if !in_math
            && ch == '\\'
            && let Some(next) = source.get(at + 1).filter(|c| c.is_ascii_punctuation())
        {
            atoms.push(literal_atom(*next, true));
            at += 2;
            continue;
        }
        atoms.push(literal_atom(ch, in_math));
        at += 1;
    }
    let containers = spans(&mut atoms);
    for container in 0..containers {
        emphasis(&mut atoms, container, korean);
    }
    atoms
}

fn literal_atom(ch: char, literal: bool) -> Atom {
    Atom {
        ch,
        literal,
        removed: false,
        styles: 0,
        container: 0,
    }
}

/// Pandoc span 속성 `{.underline lang=fr}` 의 글자체. 속성 문법이 아니면 `None`.
fn span_styles(attributes: &str) -> Option<u16> {
    let mut styles = 0;
    for part in attributes.split_whitespace() {
        if let Some(class) = part.strip_prefix('.') {
            styles |= match class {
                "underline" | "ul" => UNDERLINE,
                "script" => SCRIPT,
                "bold" => BOLD,
                "italic" => ITALIC,
                _ => class
                    .strip_prefix("tn")
                    .and_then(|n| n.parse::<usize>().ok())
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|n| TRANSCRIBER.get(n).copied())
                    .unwrap_or(0),
            };
        } else if !(part.starts_with('#') || part.contains('=')) {
            return None;
        }
    }
    Some(styles)
}

/// `[글]{속성}` 을 찾아 괄호와 속성을 지우고 안의 글자에 글자체를 준다. 만든 span
/// 수 + 1(바깥)을 돌려준다.
fn spans(atoms: &mut [Atom]) -> usize {
    let mut open: Vec<usize> = Vec::new();
    let mut found: Vec<(usize, usize, usize, u16)> = Vec::new();
    let mut at = 0;
    while at < atoms.len() {
        let atom = &atoms[at];
        if atom.literal {
            at += 1;
            continue;
        }
        match atom.ch {
            '[' => open.push(at),
            ']' => {
                let attributes = atoms
                    .get(at + 1)
                    .filter(|next| next.ch == '{' && !next.literal)
                    .and_then(|_| {
                        let close = atoms[at + 2..]
                            .iter()
                            .position(|a| a.ch == '}' && !a.literal)?
                            + at
                            + 2;
                        let text: String = atoms[at + 2..close].iter().map(|a| a.ch).collect();
                        span_styles(&text).map(|styles| (close, styles))
                    });
                if let (Some((close, styles)), Some(start)) = (attributes, open.pop()) {
                    found.push((start, at, close, styles));
                    at = close;
                }
            }
            _ => {}
        }
        at += 1;
    }
    // 바깥 span 부터 적용해 안쪽 span 의 글자가 안쪽 span 에 속하게 한다.
    found.sort_by_key(|(start, end, ..)| (*start, std::cmp::Reverse(*end)));
    for (id, &(start, end, close, styles)) in found.iter().enumerate() {
        atoms[start].removed = true;
        for atom in &mut atoms[end..=close] {
            atom.removed = true;
        }
        for atom in &mut atoms[start + 1..end] {
            atom.styles |= styles;
            atom.container = id + 1;
        }
    }
    found.len() + 1
}

fn is_punctuation(ch: char) -> bool {
    ch.is_ascii_punctuation()
        || !(ch.is_alphanumeric() || ch.is_whitespace() || crate::utils::is_korean_char(ch))
}

struct Run {
    ch: char,
    /// 아직 짝을 짓지 않은 구분자 글자의 자리.
    start: usize,
    end: usize,
    original: usize,
    can_open: bool,
    can_close: bool,
    active: bool,
}

/// CommonMark 6.2(강조와 굵은 강조) — 한 span 안의 `*`·`_` 구분자에 짝을 짓는다.
fn emphasis(atoms: &mut [Atom], container: usize, korean: bool) {
    let positions: Vec<usize> = (0..atoms.len())
        .filter(|&at| atoms[at].container == container && !atoms[at].removed)
        .collect();
    let neighbour = |at: Option<usize>| at.and_then(|at| atoms.get(at)).map(|atom| atom.ch);
    let mut runs: Vec<Run> = Vec::new();
    let mut index = 0;
    while index < positions.len() {
        let at = positions[index];
        let ch = atoms[at].ch;
        if atoms[at].literal || !matches!(ch, '*' | '_') {
            index += 1;
            continue;
        }
        let mut last = index;
        while last + 1 < positions.len()
            && positions[last + 1] == positions[last] + 1
            && atoms[positions[last + 1]].ch == ch
            && !atoms[positions[last + 1]].literal
        {
            last += 1;
        }
        let (start, end) = (at, positions[last] + 1);
        let before = neighbour(start.checked_sub(1));
        let after = neighbour(Some(end));
        let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
        let punct = |c: Option<char>| c.is_some_and(is_punctuation);
        let left = !space(after) && (!punct(after) || space(before) || punct(before));
        let right = !space(before) && (!punct(before) || space(after) || punct(after));
        let (can_open, can_close) = if ch == '*' {
            (left, right)
        } else {
            (
                left && (!right || punct(before)),
                right && (!left || punct(after)),
            )
        };
        runs.push(Run {
            ch,
            start,
            end,
            original: end - start,
            can_open,
            can_close,
            active: true,
        });
        index = last + 1;
    }

    let mut closer = 0;
    while closer < runs.len() {
        if !runs[closer].active || !runs[closer].can_close {
            closer += 1;
            continue;
        }
        let opener = (0..closer).rev().find(|&o| {
            let (a, b) = (&runs[o], &runs[closer]);
            a.active
                && a.can_open
                && a.ch == b.ch
                && a.end > a.start
                && !((a.can_close || b.can_open)
                    && (a.original + b.original) % 3 == 0
                    && !(a.original % 3 == 0 && b.original % 3 == 0))
        });
        let Some(opener) = opener else {
            if !runs[closer].can_open {
                runs[closer].active = false;
            }
            closer += 1;
            continue;
        };
        let used = if runs[opener].end - runs[opener].start >= 2
            && runs[closer].end - runs[closer].start >= 2
        {
            2
        } else {
            1
        };
        if korean && used == 1 {
            // 기울임은 한국 점자로 적을 수 없다 — 구분자를 남기고 다음 닫는 쪽으로.
            if !runs[closer].can_open {
                runs[closer].active = false;
            }
            closer += 1;
            continue;
        }
        let style = if used == 2 { BOLD } else { ITALIC };
        let inner = runs[opener].end..runs[closer].start;
        // 두 구분자 사이의 글자는 안쪽 span 의 글자까지 모두 강조를 받는다.
        for atom in &mut atoms[inner] {
            atom.styles |= style;
        }
        runs[opener].end -= used;
        for atom in &mut atoms[runs[opener].end..runs[opener].end + used] {
            atom.removed = true;
        }
        for atom in &mut atoms[runs[closer].start..runs[closer].start + used] {
            atom.removed = true;
        }
        runs[closer].start += used;
        for run in &mut runs[opener + 1..closer] {
            run.active = false;
        }
        if runs[opener].end == runs[opener].start {
            runs[opener].active = false;
        }
        if runs[closer].end == runs[closer].start {
            runs[closer].active = false;
            closer += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        lower(text)
            .chars()
            .map(|ch| match typeform_of_mark(ch) {
                Some(Typeform::Italic) => "<i>".to_string(),
                Some(Typeform::Bold) => "<b>".to_string(),
                Some(Typeform::BoldItalic) => "<bi>".to_string(),
                Some(Typeform::Underline) => "<u>".to_string(),
                Some(Typeform::Script) => "<s>".to_string(),
                Some(form) => format!("<{form:?}>"),
                None => match ch {
                    '\u{E002}' => "{B".to_string(),
                    '\u{E003}' => "B}".to_string(),
                    '\u{E000}' => "{U".to_string(),
                    '\u{E001}' => "U}".to_string(),
                    _ => ch.to_string(),
                },
            })
            .collect()
    }

    #[rstest::rstest]
    #[case::bold_symbol("the **?** icon", "the ?<b> icon")]
    // CommonMark: 낱말에 붙은 문장 부호는 `**` 로 감쌀 수 없으므로 span 으로 적는다.
    #[case::bold_symbol_span("Stop[!]{.bold} now", "Stop!<b> now")]
    #[case::italic_digits("*9/11* ON", "9<i>/<i>1<i>1<i> ON")]
    // §9: 낱말 구간 안의 문장 부호는 구간에 딸리므로 표지를 받지 않는다.
    #[case::passage_punctuation("*a, b.*", "a<i>, b<i>.")]
    #[case::bold_italic("***a***", "a<bi>")]
    #[case::underscore_italic("_ab_", "a<i>b<i>")]
    #[case::words_keep_spaces_plain("**a b**", "a<b> b<b>")]
    #[case::script_span("[55 19]{.script}", "5<s>5<s> 1<s>9<s>")]
    #[case::nested_span("[**x**]{.underline}", "x<BoldUnderline>")]
    #[case::korean_bold("**굵은** 글", "{B굵은B} 글")]
    #[case::korean_keeps_single_stars("“*한혜진 근황* 전수”", "“*한혜진 근황* 전수”")]
    #[case::korean_keeps_underscores("_가나_ 다", "_가나_ 다")]
    #[case::korean_bold_inside_stars("***굵은*** 글", "*{B굵은B}* 글")]
    #[case::korean_span("[밑줄 글]{.underline}을", "{U밑줄 글U}을")]
    #[case::underline_span("[ab]{.underline}", "a<u>b<u>")]
    #[case::italic_span("[x]{.italic}", "x<i>")]
    #[case::transcriber_span("[x]{.tn1}", "x<Transcriber1>")]
    #[case::unknown_class_is_plain("[x]{.boxed}", "x")]
    // CommonMark: 짝이 없는 안쪽 구분자는 바깥 강조 안의 글자다.
    #[case::unmatched_inner_delimiter("*a _b*", "a<i> _b<i>")]
    // 한국 점자 제56항 — 점역자 글자체 1·2 의 구간 표지, 구간 끝 빈칸은 구간 밖.
    #[case::korean_transcriber_spans(
        "[가]{.tn1}[나]{.tn2}",
        "\u{E004}가\u{E005}\u{E006}나\u{E007}"
    )]
    #[case::korean_trailing_space("[가 ]{.bold}나", "{B가B} 나")]
    // 언어는 글자체가 아니다 — 픽스처의 `context` 로 밝힌다.
    #[case::language_is_not_a_style("a [Il y a]{lang=fr} b", "a Il y a b")]
    fn lowers_markup(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(shown(text), expected);
    }

    #[rstest::rstest]
    // CommonMark: 짝이 없는 구분자는 글자 그대로다.
    #[case::trailing_stars("Irene V***")]
    #[case::punctuation_after_a_word("Stop**!** now")]
    #[case::lone_leading_star("*from")]
    #[case::intraword_underscore("braille_it_better@learn.org")]
    #[case::spaced_star("a * b")]
    #[case::not_a_span("[1]과 [2]")]
    #[case::not_an_attribute_list("[x]{y}")]
    #[case::windows_path("c:\\brailledocuments\\letters.txt")]
    #[case::latex("$a_n$와 $b_n$")]
    #[case::drawing("  /\\\n /  \\\n|    |")]
    fn leaves_plain_text_alone(#[case] text: &str) {
        assert_eq!(lower(text), text);
    }

    #[rstest::rstest]
    #[case::escaped_stars("\\*#\\*$!\\*", "*#*$!*")]
    #[case::escaped_bracket("\\[x]{.underline}", "[x]{.underline}")]
    fn reads_escapes_literally(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(lower(text), expected);
    }

    #[test]
    fn lowers_only_in_the_outermost_call() {
        let outer = Scope::enter();
        assert_eq!(outer.lower("**a**"), "a\u{E011}");
        let inner = Scope::enter();
        assert_eq!(inner.lower("**a**"), "**a**");
        drop(inner);
        drop(outer);
        assert_eq!(Scope::enter().lower("**a**"), "a\u{E011}");
    }
}
