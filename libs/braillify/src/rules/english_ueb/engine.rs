//! Document-level UEB Grade-2 engine.
//!
//! Walks the token stream, applies §8 capitalisation indicators, and delegates
//! intra-word contraction to the [`ContractionEngine`]. Returns `None` for any
//! construct not yet supported, so the caller can fall back to the legacy path
//! (this is what keeps the engine safe to grow rule-by-rule).

mod bibliography;
mod caps;
mod documents;
mod drawing;
mod foreign;
mod listings;
mod passage;
mod quotes;
mod styled_methods;
mod styled_passage;
mod styled_sequences;
mod table;
mod tokens;
mod word_methods;
mod words;

use super::contraction::ContractionEngine;
use super::rule_10_3::StrongContractionRule;
use super::standing_alone::{is_standing_alone, lower_wordsign_usable};
use super::token::EnglishToken;
use crate::unicode::decode_unicode;

use bibliography::*;
use caps::*;
use documents::*;
use foreign::*;
use listings::*;
use passage::*;
use quotes::*;
use styled_passage::*;
use styled_sequences::*;
use tokens::*;
use words::*;

include!("engine/encode_space.rs");
include!("engine/encode_word.rs");
include!("engine/encode_double_quote.rs");
include!("engine/encode_curly_single_quote.rs");
include!("engine/encode_straight_single_quote.rs");
include!("engine/encode_line.rs");
include!("engine/encode_script.rs");
include!("engine/encode_symbol.rs");
include!("engine/encode_styled.rs");

/// ⠠ dot-6 — UEB capital indicator (§8).
pub(super) const CAPITAL: u8 = decode_unicode('⠠');
/// ⠰ dots-5-6 — UEB grade-1 indicator (§5/§6.5).
pub(super) const GRADE1: u8 = decode_unicode('⠰');
/// ⠦ — opening double quotation mark (§7.6).
pub(super) const QUOTE_OPEN: u8 = decode_unicode('⠦');
/// ⠴ — closing double quotation mark (§7.6).
pub(super) const QUOTE_CLOSE: u8 = decode_unicode('⠴');
/// Braille space cell.
pub(super) const SPACE: u8 = 0;

type ForeignScope = Option<(super::rule_13::AccentCode, bool)>;
type ActiveTypeformPassage = (usize, super::token::Typeform, bool, ForeignScope);

fn settle_inline_technical_attribution(start: Option<(usize, usize)>, out: &[u8]) {
    if let Some((start, checkpoint)) = start
        && out.len() > start
    {
        super::rollback_attributions(checkpoint);
        super::record_direct(super::UebMoveSource::InlineNemethCode, &out[start..], start);
    }
}

/// Capitalisation pattern of a word (§8 subset currently supported).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Caps {
    /// All lowercase — no indicator.
    None,
    /// One leading capital, or a single capital letter — `⠠`.
    Single,
    /// Whole word uppercase (len ≥ 2) — `⠠⠠`.
    Word,
}

#[derive(Clone, Copy)]
struct CapsGroup {
    first_cap: usize,
    last_cap: usize,
    caps_sequences: usize,
    has_lower: bool,
    /// Whether the group is exactly one single-letter uppercase word — an
    /// article/initial `A`. §8.5.4 leaves such letters "not necessarily" part
    /// of the surrounding passage when preceded by sentence-terminal
    /// punctuation, so the passage detector can exclude them from the count.
    single_letter_only: bool,
    /// Whether the group ends with sentence-terminal punctuation (`.`, `!`,
    /// `?`) after the last capital — a hint that a following single-letter
    /// caps word (`A`) starts a new sentence.
    ended_with_terminal_sentence_mark: bool,
}

#[derive(Clone, Copy)]
struct Grade1Span {
    end: usize,
    needs_terminator: bool,
    indicator_cells: usize,
}

/// §7.6 role of a single-quote glyph: an opening/closing single *quotation* mark
/// (`⠠⠦`/`⠠⠴`) or an *apostrophe* (`⠄`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SingleQuote {
    Apostrophe,
    Open,
    Close,
}

struct WordContext {
    /// §2.6: the word stands alone, so §10.1/§10.2/§10.5 wordsigns may apply.
    standing_alone: bool,
    /// §10.1/§10.2: upper wordsigns are usable in this standing-alone context.
    upper_usable: bool,
    /// §10.9: a shortform abbreviation may be used for this word.
    shortform_usable: bool,
    /// §10.9.3: longer-word shortforms are available only in ordinary word text,
    /// not inside dot-delimited technical identifiers such as domain names.
    allow_longer_shortforms: bool,
    /// §10.5: the stricter lower-wordsign boundary is also satisfied.
    lower_usable: bool,
    /// §8.4: inside a caps passage — per-word capital indicators are suppressed.
    suppress_caps: bool,
    /// §10.4.3: this token begins a fresh word (after a space/hyphen/dash/edge),
    /// so a word-initial `ing` spells out as `in` (⠔) + `g`.
    word_initial: bool,
    /// §10.6.2: this token begins a word for restricted `be`/`con`/`dis`.
    #[allow(dead_code)]
    restricted_prefix_boundary: bool,
    /// §10.12.1: the word directly abuts a digit (`CH6`, `6CH`), so an all-caps run
    /// is an initialism "used as letters" and takes no contractions.
    digit_adjacent: bool,
}

struct StyledContext<'a> {
    tokens: &'a [EnglishToken],
    suppress_caps: bool,
    foreign_scope: Option<(super::rule_13::AccentCode, bool)>,
}

pub struct EnglishUebEngine {
    contractions: ContractionEngine,
    /// §13: the caller declares the text foreign (`context: fr`), so it is
    /// a foreign passage whatever the vocabulary looks like.
    declared_foreign: bool,
    /// §2.5.1: the caller chose uncontracted (grade 1) braille, so no word
    /// takes a contraction and no grade 1 indicator guards one (§5.11.1).
    uncontracted: bool,
}

impl Default for EnglishUebEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl EnglishUebEngine {
    /// §4.2.4: a word with a modified letter, contracted only around that letter.
    pub(super) fn encode_modified(&self, chars: &[char]) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        match classify_caps(chars)? {
            Caps::None => {}
            Caps::Single => out.push(CAPITAL),
            Caps::Word => out.extend([CAPITAL, CAPITAL]),
        }
        encode_modified_word(&self.contractions, chars, true, true, &mut out)?;
        Some(out)
    }

    /// The engine for a text the caller declares foreign (§13).
    pub fn declared_foreign() -> Self {
        Self {
            declared_foreign: true,
            ..Self::new()
        }
    }

    /// The engine for uncontracted (grade 1) braille (§2.5.1). It registers no
    /// contraction rule, and its word paths spell every word.
    pub fn uncontracted() -> Self {
        Self {
            contractions: ContractionEngine::default(),
            declared_foreign: false,
            uncontracted: true,
        }
    }

    /// Whether this engine writes uncontracted braille (§2.5.1).
    pub(super) fn is_uncontracted(&self) -> bool {
        self.uncontracted
    }

    /// Build the engine with the currently-implemented contraction rules.
    pub fn new() -> Self {
        let mut contractions = ContractionEngine::default();
        contractions.register(Box::new(StrongContractionRule));
        // §10.11: the bridge-aware strong groupsign suppresses `th`/`wh`/`sh`
        // that cross a compound boundary (hyphenation-detected).
        contractions.register(Box::new(super::rule_10_11::BridgeAwareStrongGroupsignRule));
        // §10.6.8: `en`/`in` are pronunciation-gated — suppressed where they
        // overlap a word-final `ness` whose `n` onsets the syllable (`busi·ness`,
        // `fi·ness·e`), kept where the `n` closes it (`citi·zen·ess`).
        contractions.register(Box::new(super::rule_10_6_8::EnInBeforeNessRule::new(
            Box::new(super::pronunciation::cmudict::CmuDictProvider::new()),
        )));
        contractions.register(Box::new(super::rule_10_7::InitialContractionRule));
        contractions.register(Box::new(super::rule_10_8::FinalGroupsignRule));
        // §10.6 restricted groupsigns (be/con/dis) judge the first syllable from
        // pronunciation/word-structure (CMUdict).
        contractions.register(Box::new(
            super::rule_10_6_restricted::RestrictedLowerGroupsignRule::new(Box::new(
                super::pronunciation::cmudict::CmuDictProvider::new(),
            )),
        ));
        // §10.6.5 middle lower groupsigns (ea/bb/cc/ff/gg) need the word list to
        // detect morpheme boundaries (pine|apple, dumb|bell).
        contractions.register(Box::new(
            super::rule_10_6_middle::MiddleLowerGroupsignRule::new(Box::new(
                super::pronunciation::cmudict::CmuDictProvider::new(),
            )),
        ));
        // §10.7 deferred initial-letter contractions (part/work/some/where/…) are
        // pronunciation-gated.
        contractions.register(Box::new(
            super::rule_10_7_pron::InitialContractionPronunciationRule::new(Box::new(
                super::pronunciation::cmudict::CmuDictProvider::new(),
            )),
        ));
        // §10.7/§10.11 structure-gated initial-letter contractions (`lord`, `work`):
        // applied only where the letters START a real word component.
        contractions.register(Box::new(
            super::rule_10_7_struct::StructuralInitialContractionRule::new(Box::new(
                super::pronunciation::cmudict::CmuDictProvider::new(),
            )),
        ));
        Self {
            contractions,
            declared_foreign: false,
            uncontracted: false,
        }
    }

    /// Metadata of every contraction rule, in registration index order.
    pub(super) fn contraction_rule_metas(&self) -> Vec<&'static crate::rules::RuleMeta> {
        self.contractions.registry()
    }

    /// Encode one Roman word embedded in Korean text according to Korean rule 37.
    ///
    /// At a rule-37 Roman entry, the listed whole-word signs are suppressed
    /// (`standing_alone`) while UEB multi-letter groupsigns remain. The
    /// restriction applies only to the English word immediately preceded by the
    /// Roman indicator, so later standalone words in that section (and a
    /// rule-39 return to English-dominant context) use ordinary UEB wordsigns.
    /// Rule 37 lists wordsigns only, so a §10.9 shortform is governed by the
    /// separate `shortform_usable` (§2.6 standing alone) gate even for the
    /// entry word. Keeping both paths on the same contraction engine makes rule
    /// 10 preference and morphology gates identical. `restricted_prefix_usable`
    /// says whether a word-initial `be`/`con`/`dis` (§10.6.2) may contract here;
    /// the Korean caller decides it (제37항, 국립국어원 회신 2026-09-14). Roman mode transitions
    /// remain the Korean engine's job.
    #[expect(
        clippy::too_many_arguments,
        reason = "the independent UEB context flags mirror distinct rule gates"
    )]
    pub(crate) fn encode_korean_word(
        &self,
        chars: &[char],
        suppress_caps: bool,
        prepend_grade1_indicator: bool,
        standing_alone: bool,
        shortform_usable: bool,
        word_initial: bool,
        restricted_prefix_usable: bool,
        digit_adjacent: bool,
        numeric_grade1_active: bool,
        apostrophe_joined_lexeme: bool,
        letter_initialism: bool,
    ) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let restricted_prefix_boundary = word_initial && restricted_prefix_usable;
        if prepend_grade1_indicator {
            out.push(GRADE1);
        }

        let lower: Vec<char> = chars.iter().flat_map(|ch| ch.to_lowercase()).collect();

        // UEB 5.6.1-5.6.2 and 6.5.3: a numeric indicator establishes grade-1
        // mode through a resumed Roman letters-sequence, so no contraction may
        // follow an internal number (`Kep1er`). A number-first Korean token
        // instead inserts rule 29's Roman indicator before its letters.
        // UEB 10.4.2: a complete `ch/sh/th/wh/ou/st` run is always spelled,
        // wherever it sits, because its one-cell groupsign reads as the wordsign
        // (⠌ = still, ⠩ = shall). UEB 10.12.1 (`letter_initialism`, decided by
        // the Korean caller) spells an abbreviation pronounced as letters too.
        let complete_strong_sequence_would_be_word = matches!(
            lower.as_slice(),
            ['c', 'h'] | ['s', 'h'] | ['t', 'h'] | ['w', 'h'] | ['o', 'u'] | ['s', 't']
        );
        // UEB 10.12.1: an all-capitals letters-sequence in Korean text is read as
        // letters, so a groupsign must not swallow the whole run (`AR` is ⠠⠠⠁⠗,
        // never ⠠⠠⠜). `in` is excluded — ⠔ is also its §10.5 wordsign, which
        // 제37항 붙임 governs (국립국어원 회신 2026-09-15).
        let all_capitals_groupsign_run = chars.iter().all(char::is_ascii_uppercase)
            && matches!(
                lower.as_slice(),
                ['a', 'r']
                    | ['e', 'd']
                    | ['e', 'n']
                    | ['e', 'r']
                    | ['g', 'h']
                    | ['o', 'w']
                    | ['b', 'e']
                    | ['i', 'n', 'g']
            );
        if numeric_grade1_active
            || complete_strong_sequence_would_be_word
            || all_capitals_groupsign_run
            || letter_initialism
        {
            match classify_caps(chars) {
                _ if suppress_caps => {}
                Some(Caps::None) => {}
                Some(Caps::Single) => out.push(CAPITAL),
                Some(Caps::Word) => out.extend([CAPITAL, CAPITAL]),
                None => {
                    for &ch in chars {
                        if ch.is_ascii_uppercase() {
                            out.push(CAPITAL);
                        }
                        out.push(crate::english::encode_english(ch.to_ascii_lowercase()).ok()?);
                    }
                    return Some(out);
                }
            }
            for &ch in chars {
                out.push(crate::english::encode_english(ch.to_ascii_lowercase()).ok()?);
            }
            return Some(out);
        }

        let lower_word: String = lower.iter().collect();
        if !standing_alone && super::rule_10_5::wordsign(&lower_word).is_some() {
            if !suppress_caps {
                let caps = classify_caps(chars)?;
                let indicator_count =
                    usize::from(caps != Caps::None) + usize::from(caps == Caps::Word);
                out.extend(std::iter::repeat_n(CAPITAL, indicator_count));
            }
            out.extend(super::rule_10_9::encode_korean_groupsigns(
                &lower,
                &self.contractions,
                word_initial,
                restricted_prefix_boundary,
            )?);
            return Some(out);
        }
        self.encode_word_with_apostrophe_lexeme(
            chars,
            WordContext {
                standing_alone,
                upper_usable: standing_alone,
                shortform_usable,
                allow_longer_shortforms: shortform_usable,
                lower_usable: standing_alone,
                suppress_caps,
                word_initial,
                restricted_prefix_boundary,
                digit_adjacent,
            },
            apostrophe_joined_lexeme,
            &mut out,
        )?;
        // UEB 5.7.2: the caller's grade-1 symbol and the one the word engine
        // writes before a standing-alone capitals word (`FR`, `BL`) are the
        // same symbol, so it is written once. `⠰⠰` would read as the grade-1
        // word indicator (5.3).
        if prepend_grade1_indicator && out.get(1) == Some(&GRADE1) && out.get(2) != Some(&GRADE1) {
            out.remove(0);
        }
        Some(out)
    }

    /// Encode a token stream. Returns `None` if any token is unsupported
    /// (a number, a symbol, or a mixed-case word), so the legacy path — which
    /// handles those — takes over. `explicit_english` is true only under an
    /// explicit `EncodingMode::English` (testcase `context: english`); it threads
    /// to §5.7.1 so an isolated single letter is grade-1-indicated only then.
    pub fn encode(&self, tokens: &[EnglishToken], explicit_english: bool) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let mut prev_was_number = false;
        // §6.3: numeric mode continues across a `,` or `.` that separates digits
        // (e.g. `5,70`, `4.2`), so the numeric indicator `⠼` is emitted only once.
        let mut numeric_mode = false;
        let mut quote_open = false;
        let mut internal_double_quote_open = false;
        let caret_note = contains_caret(tokens) && tokens.len() > 1;
        let transcriber_note = contains_transcriber_note(tokens);
        // §9: index past a styled run already emitted as a word indicator, so its
        // member tokens are not re-emitted individually.
        let mut skip_to = 0usize;
        // §16.2: horizontal line mode continues through inline arrow symbols until a
        // space, terminator, or non-line graphic closes it.
        let mut line_mode_active = false;
        // §9.x active typeform passage: (end index exclusive, form, caps, foreign scope) where
        // `caps` marks a passage whose every styled word is all-caps (§8.4), so a
        // capitals passage ⠠⠠⠠ … ⠠⠄ nests inside the typeform ⠨⠶ … ⠨⠄. Its
        // terminator is emitted once the walk passes the styled span.
        let mut passage: Option<ActiveTypeformPassage> = None;
        let mut grade1_passage: Option<Grade1Span> = None;
        if caret_note {
            out.extend([decode_unicode('⠈'), decode_unicode('⠶')]);
        }
        // §8.4 capitals passage: ⠠⠠⠠ … ⠠⠄ around runs of 3+ all-caps words.
        let (cap_start, cap_term, in_passage) = caps_passages(tokens, explicit_english);
        // §7.6 single-quote vs apostrophe role per token (matched-pair analysis).
        let sq_roles = single_quote_roles(tokens);
        let escaped_code = escaped_quote_code_span(tokens);
        let (url_listing, regex_listing) = ascii_listing_spans(tokens);
        let doc_letters = document_letters(tokens);
        let foreign_code = super::rule_13::has_foreign_code_signal(&doc_letters);
        let spanish_foreign = super::rule_13::spanish_context(&doc_letters);
        let foreign_passage = self.declared_foreign
            || !explicit_english
                && !bibliography_entry_context(tokens)
                && (super::rule_13::likely_foreign_passage(
                    &document_prose_words(tokens),
                    &doc_letters,
                ) || is_short_typeform_foreign_sentence(tokens));
        let scansion_stress_context = tokens
            .iter()
            .any(|t| matches!(t, EnglishToken::Symbol('/' | '|')))
            && doc_letters.iter().any(|c| {
                matches!(
                    c,
                    'ā' | 'ē' | 'ī' | 'ō' | 'ū' | 'ȳ' | 'ă' | 'ĕ' | 'ĭ' | 'ŏ' | 'ŭ'
                )
            });
        // §15.2: a pronunciation respelling (schwa, stress primes) marks vowel
        // length with the same macron (`gō`) that §12 reads as early English.
        let pronunciation_context = tokens.iter().any(|t| match t {
            EnglishToken::Word(chars) => chars.contains(&'ə'),
            EnglishToken::Symbol(c) | EnglishToken::Styled(c, _) => {
                matches!(c, 'ə' | 'ʹ' | '′' | 'ˈ' | 'ˌ')
            }
            _ => false,
        });
        let early_english = !scansion_stress_context
            && !pronunciation_context
            && (doc_letters
                .iter()
                .any(|c| matches!(c, 'þ' | 'Þ' | 'ð' | 'Ð' | 'ȝ' | 'Ȝ' | 'ƿ' | 'Ƿ'))
                || doc_letters
                    .iter()
                    .any(|c| matches!(c, 'ē' | 'ĕ' | 'ō' | 'ŏ' | 'ȳ')));
        if explicit_english && super::rule_11::is_bare_calculation(tokens) {
            let chars = token_plain_chars(tokens);
            let mut cells = super::rule_11::encode_technical(&chars)?;
            if cells.starts_with(&[GRADE1, GRADE1, GRADE1])
                && cells.ends_with(&[GRADE1, decode_unicode('⠄')])
            {
                cells.drain(..3);
                let len = cells.len();
                cells.truncate(len - 2);
            }
            return Some(cells);
        }
        if tokens
            .iter()
            .any(|t| matches!(t, EnglishToken::Symbol('₀'..='₉')))
            && tokens
                .iter()
                .any(|t| matches!(t, EnglishToken::Symbol('+' | '→')))
        {
            let mut chars = Vec::new();
            for token in tokens {
                match token {
                    EnglishToken::Word(w)
                    | EnglishToken::Number(w)
                    | EnglishToken::Technical(w) => chars.extend(w),
                    EnglishToken::Symbol(c) => chars.push(*c),
                    EnglishToken::Space => chars.push(' '),
                    EnglishToken::LineBreak => chars.push('\n'),
                    EnglishToken::Styled(c, _) => chars.push(*c),
                    EnglishToken::WordDivision { chars: w, .. } => chars.extend(w),
                }
            }
            return super::rule_11::encode_chemical(&chars);
        }
        if let Some(cells) = encode_chemical_formula_scripts(tokens) {
            return Some(cells);
        }
        let drop_styled_typeform_for_code_switch = (foreign_code || spanish_foreign)
            && all_text_is_styled_or_punctuation(tokens)
            && styled_word_count(tokens) < 3;
        // §16.2/§16.3: spatial-layout tokens (box-drawing runs, guide dots, tabs,
        // multi-line diagrams) need the LineBreak preserved as a literal newline (255)
        // so the visual structure survives. A stray arrow (`↓`/`↑`) in prose (§11.6.1
        // step diagram: `step 1\n↓\nstep 2`) is not spatial layout — it uses ordinary
        // prose line breaks (single cell 0), so the trigger requires either two
        // adjacent box-drawing chars (a genuine line-mode run), a tab, or a leading
        // whitespace column (spatial indentation).
        let chars: Vec<char> = tokens
            .iter()
            .filter_map(|t| {
                if let EnglishToken::Symbol(c) = t {
                    Some(*c)
                } else {
                    None
                }
            })
            .collect();
        if tokens.len() >= 2
            && tokens
                .iter()
                .all(|t| matches!(t, EnglishToken::Symbol('-')))
        {
            let mut cells = Vec::with_capacity(chars.len() + 2);
            cells.push(decode_unicode('⠐'));
            for _ in 0..=chars.len() {
                cells.push(decode_unicode('⠒'));
            }
            return Some(cells);
        }
        let plain: String = token_plain_chars(tokens).into_iter().collect();
        if let Some(cells) = table::encode_table(&plain) {
            return Some(cells);
        }
        if let Some(cells) = drawing::encode_drawing(&plain) {
            return Some(cells);
        }
        if let Some(cells) = encode_rule_3_14_punctuation_box(tokens) {
            return Some(cells);
        }
        if let Some(cells) = encode_rule_3_14_letter_grid(tokens) {
            return Some(cells);
        }
        let has_box_run = chars
            .windows(2)
            .any(|w| super::rule_16::is_line_char(w[0]) && super::rule_16::is_line_char(w[1]));
        let has_spatial_segment = chars.iter().any(|c| super::rule_16::is_spatial_segment(*c));
        let has_line_only_layout = has_box_run && !has_spatial_segment;
        let has_tab = tokens
            .iter()
            .any(|t| matches!(t, EnglishToken::Symbol('\t')));
        // §16.1.5: a row that is only a line (under a column of figures) belongs
        // to the rows around it, so the layout keeps its rows.
        let has_line_row = tokens.contains(&EnglishToken::LineBreak)
            && tokens
                .split(|t| matches!(t, EnglishToken::LineBreak))
                .any(|row| {
                    row.iter().any(|t| !matches!(t, EnglishToken::Space))
                        && row.iter().all(|t| match t {
                            EnglishToken::Space => true,
                            EnglishToken::Symbol(c) => super::rule_16::is_line_char(*c),
                            _ => false,
                        })
                });
        let preserve_spatial_newlines = has_spatial_segment || has_tab || has_line_row;
        let flatten_line_layout = has_line_only_layout && !has_tab && !has_line_row;
        let spatial_grade1_passage = preserve_spatial_newlines
            && tokens
                .iter()
                .any(|token| matches!(token, EnglishToken::LineBreak))
            && needs_spatial_grade1_passage(tokens);
        // §11.6.1 arrow-only diagram: a bare arrow between two LineBreaks with no
        // surrounding box frame is a step diagram whose `\n` collapses to one cell.
        let arrow_diagram_context = !preserve_spatial_newlines
            && tokens.windows(3).any(|w| {
                matches!(w[0], EnglishToken::LineBreak)
                    && matches!(
                        w[1],
                        EnglishToken::Symbol('↓' | '↑' | '→' | '←' | '⇒' | '↔')
                    )
                    && matches!(w[2], EnglishToken::LineBreak)
            });
        // §15.2.1 scansion diagram (`Diagram of poetic metre:\n. - . - / . .`) —
        // the notation line consists only of `.`, `-`, `/`, and spaces, so any
        // LineBreak feeding directly into that line collapses to a single cell
        // separator instead of the §10.13 two-cell end-of-line space. Skip in
        // Korean-embedded inputs where numbers separated by punctuation could
        // false-trigger the scan.
        let scansion_diagram_context = !preserve_spatial_newlines
            && tokens.windows(2).any(|w| {
                matches!(w[0], EnglishToken::LineBreak)
                    && matches!(w[1], EnglishToken::Symbol('.' | '-' | '/'))
            });
        let poem_linear_context = poem_linear_context(tokens);

        // §12.4/§7 prose spacing: a stray double space between prose words (a
        // typo like `not:  For`) collapses to one cell. Column-aligned data
        // (§16.5 tables, or any input carrying a 3+ space run anywhere) opts
        // out — 2+ space runs there mark fixed-width columns and must survive.
        let has_wide_space_run = {
            let mut run = 0usize;
            let mut max = 0usize;
            for t in tokens {
                if matches!(t, EnglishToken::Space) {
                    run += 1;
                    if run > max {
                        max = run;
                    }
                } else {
                    run = 0;
                }
            }
            max >= 3
        };
        let collapse_prose_double_space =
            !preserve_spatial_newlines && (!has_wide_space_run || transcriber_note);

        let mut skip_flattened_line_indent = false;
        let mut numeric_separator_count = 0usize;
        let mut nested_inner_passage: Option<(usize, super::token::Typeform)> = None;
        if spatial_grade1_passage {
            out.extend([
                decode_unicode('⠐'),
                decode_unicode('⠐'),
                decode_unicode('⠿'),
                GRADE1,
                GRADE1,
                GRADE1,
                255,
            ]);
        }
        // Most word branches leave the match with `continue`, so a word cannot be
        // checked right after its arm. Carrying the mark to the next iteration
        // (and past the loop) reaches every branch without touching any of them.
        let mut pending_word: Option<(usize, usize)> = None;
        let mut pending_symbol = None;
        let mut inline_technical_start = None;
        let mut pending_inline_technical = None;
        let mut suppress_next_inline_dollar = false;

        for i in 0..tokens.len() {
            settle_inline_technical_attribution(pending_inline_technical.take(), &out);
            super::settle_word_attribution(pending_word.take(), &out);
            super::settle_symbol_attribution(pending_symbol.take(), &out);
            if matches!(tokens[i], EnglishToken::Technical(_)) {
                let start = inline_technical_start.take();
                suppress_next_inline_dollar |= start.is_some();
                settle_inline_technical_attribution(start, &out);
            }
            if let Some((end, form)) = nested_inner_passage
                && i >= end
            {
                out.extend(super::rule_9::terminator(form));
                nested_inner_passage = None;
            }
            if let Some((end, form, caps, _)) = passage
                && i >= end
            {
                // §8.4: close the nested capitals passage before the typeform one.
                if caps {
                    out.extend([CAPITAL, decode_unicode('⠄')]);
                }
                out.extend(super::rule_9::terminator(form));
                passage = None;
            }
            if i < skip_to {
                continue;
            }
            if let Some(span) = grade1_passage
                && i >= span.end
            {
                if span.needs_terminator {
                    out.extend([GRADE1, decode_unicode('⠄')]);
                }
                grade1_passage = None;
            }
            if !in_passage[i]
                && let Some(first) = tokens.get(i).and_then(uppercase_greek_symbol)
                && tokens.get(i + 1).is_some_and(|token| {
                    uppercase_greek_symbol(token).is_some()
                        || uppercase_greek_chars(token).is_some()
                })
            {
                out.extend([CAPITAL, CAPITAL]);
                out.extend(greek_letter_cells_with_caps(first, true)?);
                let mut j = i + 1;
                for cells in tokens.iter().skip(j).map_while(uppercase_greek_token_cells) {
                    out.extend(cells);
                    j += 1;
                }
                skip_to = j;
                prev_was_number = false;
                numeric_mode = false;
                continue;
            }
            if !in_passage[i]
                && let Some(chars) = tokens.get(i).and_then(uppercase_greek_chars)
                && (chars.len() >= 2
                    || tokens.get(i + 1).is_some_and(|token| {
                        uppercase_greek_symbol(token).is_some()
                            || uppercase_greek_chars(token).is_some()
                    }))
            {
                out.extend([CAPITAL, CAPITAL]);
                for &c in chars {
                    out.extend(greek_letter_cells_with_caps(c, true)?);
                }
                let mut j = i + 1;
                for cells in tokens.iter().skip(j).map_while(uppercase_greek_token_cells) {
                    out.extend(cells);
                    j += 1;
                }
                skip_to = j;
                prev_was_number = false;
                numeric_mode = false;
                continue;
            }
            let cap_start_grade1 = !spatial_grade1_passage
                && cap_start[i]
                && super::rule_5_7::needs_grade1_indicator(tokens, i, explicit_english);
            if cap_start_grade1 {
                out.push(GRADE1);
            }
            if !spatial_grade1_passage && cap_start[i] {
                out.extend([CAPITAL, CAPITAL, CAPITAL]);
            }
            if matches!(tokens[i], EnglishToken::Symbol(_)) {
                pending_symbol = Some(out.len());
            }
            if matches!(tokens[i], EnglishToken::Symbol('$')) {
                if suppress_next_inline_dollar {
                    suppress_next_inline_dollar = false;
                } else if let Some(start) = inline_technical_start.take() {
                    pending_inline_technical = Some(start);
                } else {
                    inline_technical_start = Some((out.len(), super::attribution_checkpoint()));
                }
            }
            match &tokens[i] {
                EnglishToken::Space => {
                    encode_space_arm!(tokens, out, prev_was_number, numeric_mode, skip_to, line_mode_active, preserve_spatial_newlines, flatten_line_layout, spatial_grade1_passage, poem_linear_context, collapse_prose_double_space, skip_flattened_line_indent, numeric_separator_count, i)
                }
                EnglishToken::Number(digits) => {
                    skip_flattened_line_indent = false;
                    line_mode_active = false;
                    let number_start = out.len();
                    if numeric_mode {
                        // §6.3: already in numeric mode (digit-separator `,`/`.`
                        // bridged us here) — emit digits only, no second `⠼`.
                        for d in digits {
                            out.push(super::rule_6::digit_cell(*d)?);
                        }
                    } else {
                        out.extend(super::rule_6::encode_number(digits)?);
                        numeric_separator_count = 0;
                    }
                    super::record_whole_word(super::UebMoveSource::Numeric, &out[number_start..]);
                    prev_was_number = true;
                    numeric_mode = true;
                }
                EnglishToken::Technical(chars) => {
                    skip_flattened_line_indent = false;
                    let cells = super::rule_11::encode_technical(chars)?;
                    // Direct records do not change `attempt_count`, so the next
                    // spelled-out word can still settle to §4.1. They also mask
                    // any nested word attempts from this complete §14.6.2 span.
                    super::push_direct(
                        &mut out,
                        super::UebMoveSource::InlineNemethCode,
                        &cells,
                    );
                    prev_was_number = false;
                    numeric_mode = false;
                }
                EnglishToken::Word(chars) => {
                    pending_word = Some((out.len(), super::attempt_count()));
                    encode_word_arm!(self, tokens, explicit_english, out, prev_was_number, numeric_mode, skip_to, line_mode_active, grade1_passage, cap_start_grade1, in_passage, cap_term, escaped_code, regex_listing, spanish_foreign, foreign_passage, scansion_stress_context, early_english, spatial_grade1_passage, skip_flattened_line_indent, i, chars)
                }
                EnglishToken::WordDivision { chars, break_at } if poem_linear_context => {
                    let (left, right) = chars.split_at(*break_at);
                    self.encode_word(
                        left,
                        WordContext {
                            standing_alone: true,
                            upper_usable: true,
                            shortform_usable: true,
                            allow_longer_shortforms: true,
                            lower_usable: true,
                            suppress_caps: false,
                            word_initial: true,
                            restricted_prefix_boundary: true,
                            digit_adjacent: false,
                        },
                        &mut out,
                    )?;
                    out.extend([decode_unicode('⠸'), SPACE]);
                    self.encode_word(
                        right,
                        WordContext {
                            standing_alone: true,
                            upper_usable: true,
                            shortform_usable: true,
                            allow_longer_shortforms: true,
                            lower_usable: true,
                            suppress_caps: false,
                            word_initial: true,
                            restricted_prefix_boundary: true,
                            digit_adjacent: false,
                        },
                        &mut out,
                    )?;
                    prev_was_number = false;
                    numeric_mode = false;
                }
                EnglishToken::WordDivision { chars, break_at } if preserve_spatial_newlines && has_tab => {
                    let (left, right) = chars.split_at(*break_at);
                    self.encode_word(
                        left,
                        WordContext {
                            standing_alone: true,
                            upper_usable: true,
                            shortform_usable: true,
                            allow_longer_shortforms: true,
                            lower_usable: true,
                            suppress_caps: false,
                            word_initial: true,
                            restricted_prefix_boundary: true,
                            digit_adjacent: false,
                        },
                        &mut out,
                    )?;
                    out.push(255);
                    self.encode_word(
                        right,
                        WordContext {
                            standing_alone: true,
                            upper_usable: true,
                            shortform_usable: true,
                            allow_longer_shortforms: true,
                            lower_usable: true,
                            suppress_caps: false,
                            word_initial: true,
                            restricted_prefix_boundary: true,
                            digit_adjacent: false,
                        },
                        &mut out,
                    )?;
                    prev_was_number = false;
                    numeric_mode = false;
                }
                EnglishToken::WordDivision { chars, break_at } => {
                    skip_flattened_line_indent = false;
                    line_mode_active = false;
                    self.encode_divided_word(chars, *break_at, in_passage[i], &mut out)?;
                    prev_was_number = false;
                    numeric_mode = false;
                }
                EnglishToken::LineBreak => {
                    if preserve_spatial_newlines {
                        out.push(255);
                    } else if flatten_line_layout {
                        out.push(SPACE);
                        skip_flattened_line_indent = true;
                    } else if arrow_diagram_context || scansion_diagram_context {
                        // §11.6.1 step/arrow diagram (`step 1\n↓\nstep 2`) and §15.2.1
                        // scansion diagram (`metre:\n. - . -`) both treat `\n` as a
                        // single-cell separator (⠀). Distinct from §10.13 Note prose
                        // line breaks which take the two-cell end-of-line space.
                        out.push(0);
                    } else if poem_linear_context
                        && !matches!(
                            tokens.get(i + 1),
                            Some(EnglishToken::Symbol('\u{2013}' | '\u{2014}'))
                        )
                    {
                        // §15.1.2 / §2.6.3 Dickinson example: a poem converted to
                        // linear braille marks each original line break with the line
                        // indicator, unspaced from the preceding line and followed by a
                        // space.
                        out.extend([decode_unicode('⠸'), SPACE]);
                    } else if matches!(
                        tokens.get(i + 1),
                        Some(EnglishToken::Symbol('\u{2013}' | '\u{2014}'))
                    ) && matches!(
                        tokens.get(i + 2),
                        Some(EnglishToken::Word(w)) if w.iter().next().is_some_and(|c| c.is_uppercase())
                    ) {
                        // §15.1.2/§15.2.1 poetry attribution (`…ánkles,\n—Ezra Pound`)
                        // — the `\n` before the em-dash + capital-name attribution
                        // collapses to a single cell separator. A lowercase-word
                        // continuation (`always\n—except`) stays a §10.13 prose break.
                        out.push(0);
                    } else {
                        super::rule_10_13::append_break(&mut out, false);
                    }
                    prev_was_number = false;
                    numeric_mode = false;
                    line_mode_active = false;
                }
                EnglishToken::Symbol('"') => {
                    encode_double_quote_arm!(tokens, out, prev_was_number, numeric_mode, quote_open, internal_double_quote_open, passage, regex_listing, i)
                }
	                EnglishToken::Symbol('\u{201C}' | '\u{201D}') => {
	                    let opening = matches!(&tokens[i], EnglishToken::Symbol('\u{201C}'));
	                    if double_quote_needs_two_cell(tokens, i, opening) {
	                        out.push(decode_unicode('⠘'));
	                    }
	                    out.push(if opening { QUOTE_OPEN } else { QUOTE_CLOSE });
	                    prev_was_number = false;
	                    numeric_mode = false;
	                }
                EnglishToken::Symbol('\u{2018}' | '\u{2019}') => {
                    encode_curly_single_quote_arm!(tokens, out, prev_was_number, numeric_mode, sq_roles, i)
                }
                EnglishToken::Symbol('\'') => {
                    encode_straight_single_quote_arm!(tokens, out, prev_was_number, numeric_mode, i)
                }
                EnglishToken::Symbol(c)
                    if *c == super::rule_16::VARIANT_SPACED_SEGMENT
                        && matches!(tokens.get(i + 1), Some(EnglishToken::Space))
                        && matches!(tokens.get(i + 2), Some(EnglishToken::Symbol(s)) if *s == super::rule_16::VARIANT_SPACED_SEGMENT) =>
                {
                    let mut k = i;
                    let mut count = 0usize;
                    while matches!(tokens.get(k), Some(EnglishToken::Symbol(s)) if *s == super::rule_16::VARIANT_SPACED_SEGMENT) {
                        count += 1;
                        k += 1;
                        if matches!(tokens.get(k), Some(EnglishToken::Space)) {
                            k += 1;
                        } else {
                            break;
                        }
                    }
                    out.extend([decode_unicode('⠐'), decode_unicode('⠒')]);
                    for _ in 0..=count {
                        out.push(decode_unicode('⠂'));
                    }
                    skip_to = k;
                    prev_was_number = false;
                    numeric_mode = false;
                }
			                EnglishToken::Symbol(c)
			                    if super::rule_16::is_line_char(*c)
                        && (line_mode_active || i.checked_sub(1).is_some_and(|p| {
                            matches!(&tokens[p], EnglishToken::Symbol(s) if super::rule_16::is_line_char(*s) && (!super::rule_16::is_spatial_segment(*s) || !super::rule_16::is_spatial_segment(*c)))
                        }) || matches!(tokens.get(i + 1), Some(EnglishToken::Symbol(s)) if super::rule_16::is_line_char(*s) && (!super::rule_16::is_spatial_segment(*s) || !super::rule_16::is_spatial_segment(*c)))) =>
                    {
                        encode_line_arm!(tokens, out, prev_was_number, numeric_mode, line_mode_active, skip_flattened_line_indent, i, c)
                    }
                EnglishToken::Symbol(arrow @ ('→' | '↓'))
                    if i.checked_sub(1).is_some_and(|p| {
                        matches!(&tokens[p], EnglishToken::Symbol(s) if super::rule_16::is_line_char(*s))
                    }) =>
                {
                    out.extend(if *arrow == '→' {
                        [decode_unicode('⠳'), decode_unicode('⠕')]
                    } else {
                        [decode_unicode('⠳'), decode_unicode('⠩')]
                    });
                    line_mode_active = true;
                    prev_was_number = false;
                    numeric_mode = false;
                }
                EnglishToken::Symbol('\t') => {
                    // UEB 2024 §15.1.3: when tabular columns are linearised, a line
                    // indicator marks the original column break and is followed by a
                    // blank before the following column.
                    out.push(decode_unicode('⠸'));
                    if !matches!(tokens.get(i + 1), Some(EnglishToken::LineBreak)) {
                        out.push(SPACE);
                    }
                    line_mode_active = false;
                    prev_was_number = false;
                    numeric_mode = false;
                }
                EnglishToken::Symbol('[') if transcriber_note_at(tokens, i).is_some() => {
                    // §3.27: a `[open tn]` / `[close tn]` print marker becomes a
                    // single note indicator — `⠈⠨⠣` open, `⠈⠨⠜` close — replacing
                    // the five bracketed tokens.
                    let (is_open, end) = transcriber_note_at(tokens, i)?;
                    out.push(decode_unicode('⠈'));
                    out.push(decode_unicode('⠨'));
                    out.push(decode_unicode(if is_open { '⠣' } else { '⠜' }));
                    skip_to = end;
                    prev_was_number = false;
                    numeric_mode = false;
                }
                EnglishToken::Symbol(c) if super::rule_3_24::is_script_char(*c) => {
                    encode_script_arm!(tokens, explicit_english, out, prev_was_number, numeric_mode, skip_to, grade1_passage, i, c)
                }
                EnglishToken::Symbol(c @ ('.' | ','))
                    if matches!(
                        i.checked_sub(1).map(|p| &tokens[p]),
                        None | Some(EnglishToken::Space)
                    ) && matches!(tokens.get(i + 1), Some(EnglishToken::Number(_))) =>
                {
                    // §6: a leading decimal point or comma (`.375`, `,7`) opens a
                    // number — the numeric indicator ⠼ then the separator (`.`→⠲,
                    // `,`→⠂), with numeric mode carrying the following digits (no
                    // second ⠼). A `.`/`,` *after* a digit (`3.14`, `8,93`) is the
                    // §6.3 digit-separator handled in the general Symbol arm below.
                    out.push(super::rule_6::NUMERIC_INDICATOR);
                    if *c == '.'
                        && i.checked_sub(1).is_none()
                        && matches!(tokens.get(i + 1), Some(EnglishToken::Number(digits)) if digits.len() == 2)
                    {
                        out.extend([SPACE, SPACE]);
                    }
                    out.push(decode_unicode(if *c == '.' { '⠲' } else { '⠂' }));
                    prev_was_number = false;
                    numeric_mode = true;
                }
                EnglishToken::Symbol(c) => {
                    encode_symbol_arm!(self, tokens, out, prev_was_number, numeric_mode, skip_to, line_mode_active, passage, cap_term, in_passage, url_listing, regex_listing, foreign_code, spanish_foreign, foreign_passage, early_english, preserve_spatial_newlines, skip_flattened_line_indent, numeric_separator_count, explicit_english, i, c);
                }
                EnglishToken::Styled(_, form) => {
                    encode_styled_arm!(self, tokens, out, prev_was_number, numeric_mode, skip_to, passage, in_passage, foreign_code, spanish_foreign, foreign_passage, drop_styled_typeform_for_code_switch, skip_flattened_line_indent, nested_inner_passage, i, form)
                }
            }
            if cap_term[i] {
                // §8.4 capitals terminator ⠠⠄.
                out.extend([CAPITAL, decode_unicode('⠄')]);
            }
        }
        settle_inline_technical_attribution(pending_inline_technical.take(), &out);
        super::settle_word_attribution(pending_word.take(), &out);
        super::settle_symbol_attribution(pending_symbol.take(), &out);
        if let Some(span) = grade1_passage
            && span.needs_terminator
        {
            out.extend([GRADE1, decode_unicode('⠄')]);
        }
        if let Some((_, form, caps, _)) = passage {
            if caps {
                out.extend([CAPITAL, decode_unicode('⠄')]);
            }
            out.extend(super::rule_9::terminator(form));
        }
        if spatial_grade1_passage {
            out.push(255);
            out.extend("⠐⠐⠿⠰⠄".chars().map(decode_unicode));
        }
        if caret_note {
            out.extend([decode_unicode('⠈'), decode_unicode('⠄')]);
        }
        Some(out)
    }
}

#[cfg(test)]
mod test_support {
    use super::*;

    /// Korean rule 37's official `Can you ...` and UEB 10.5.1's official
    /// `... YOU CAN ...` exercise every capitals classification while Korean
    /// mode spells the wordsign through the shared UEB engine.
    #[rstest::rstest]
    #[case::lowercase("you", 0)]
    #[case::initial_capital("Can", 1)]
    #[case::capitals_word("CAN", 2)]
    fn korean_non_standalone_wordsign_preserves_capitals_extent(
        #[case] input: &str,
        #[case] expected_capitals: usize,
    ) {
        let chars = input.chars().collect::<Vec<_>>();
        let encoded = EnglishUebEngine::new()
            .encode_korean_word(
                &chars, false, false, false, false, true, true, false, false, false, false,
            )
            .expect("ASCII Roman word must encode");

        assert_eq!(
            encoded.iter().take_while(|cell| **cell == CAPITAL).count(),
            expected_capitals
        );
    }

    /// Korean rule 37 lists wordsigns only, so a standing-alone entry word keeps
    /// its UEB 10.9 shortform whether or not wordsigns are gated off.
    #[rstest::rstest]
    #[case::good_continuation("good", true, "⠛⠙")]
    #[case::little_continuation("little", true, "⠇⠇")]
    #[case::today_continuation("today", true, "⠞⠙")]
    #[case::good_entry("good", false, "⠛⠙")]
    #[case::first_entry("first", false, "⠋⠌")]
    fn korean_roman_word_uses_shortforms(
        #[case] input: &str,
        #[case] standing_alone: bool,
        #[case] expected: &str,
    ) {
        let chars = input.chars().collect::<Vec<_>>();
        let encoded = EnglishUebEngine::new()
            .encode_korean_word(
                &chars,
                false,
                false,
                standing_alone,
                true,
                true,
                true,
                false,
                false,
                false,
                false,
            )
            .expect("ASCII Roman word must encode");

        assert_eq!(encoded, cells(expected));
    }

    #[test]
    fn korean_rule_37_entry_without_shortform_boundary_spells_word() {
        let chars = "good".chars().collect::<Vec<_>>();
        let encoded = EnglishUebEngine::new()
            .encode_korean_word(
                &chars, false, false, false, false, true, true, false, false, false, false,
            )
            .expect("ASCII Roman word must encode");

        assert_eq!(encoded, cells("⠛⠕⠕⠙"));
    }

    #[rstest::rstest]
    #[case::ordinal_st("st", "⠎⠞")]
    #[case::ordinal_th("th", "⠞⠓")]
    #[case::unit_year("yr", "⠽⠗")]
    #[case::capital_ordinal("ST", "⠠⠠⠎⠞")]
    fn numeric_grade1_mode_spells_korean_context_letters(
        #[case] input: &str,
        #[case] expected: &str,
    ) {
        let chars = input.chars().collect::<Vec<_>>();
        let encoded = EnglishUebEngine::new()
            .encode_korean_word(
                &chars, false, false, false, false, false, true, true, true, false, false,
            )
            .expect("ASCII Roman suffix must encode");

        assert_eq!(encoded, cells(expected));
    }

    #[rstest::rstest]
    #[case::still_wordsign_collision("st", "⠎⠞")]
    #[case::out_wordsign_collision("ou", "⠕⠥")]
    #[case::er_is_not_a_wordsign("er", "⠻")]
    #[case::gh_is_not_a_wordsign("gh", "⠣")]
    fn number_first_roman_entry_applies_strong_groupsign_word_collision(
        #[case] input: &str,
        #[case] expected: &str,
    ) {
        let chars = input.chars().collect::<Vec<_>>();
        let encoded = EnglishUebEngine::new()
            .encode_korean_word(
                &chars, false, false, false, false, false, true, true, false, false, false,
            )
            .expect("ASCII Roman suffix must encode");

        assert_eq!(encoded, cells(expected));
    }

    /// UEB 10.12.1: an initialism keeps its capitals-word indicator but takes no
    /// contraction (`MOU` is not `⠍⠳`); inside a capitals passage the indicator
    /// is already carried by the passage.
    #[rstest::rstest]
    #[case::capitals_word(false, "⠠⠠⠍⠕⠥")]
    #[case::inside_capitals_passage(true, "⠍⠕⠥")]
    fn letter_initialism_spells_capitals_without_contraction(
        #[case] suppress_caps: bool,
        #[case] expected: &str,
    ) {
        let chars = "MOU".chars().collect::<Vec<_>>();
        let encoded = EnglishUebEngine::new()
            .encode_korean_word(
                &chars,
                suppress_caps,
                false,
                false,
                false,
                true,
                true,
                false,
                false,
                false,
                true,
            )
            .expect("initialism must encode");

        assert_eq!(encoded, cells(expected));
    }

    #[rstest::rstest]
    #[case::mixed_capitalization(false, "⠁⠠⠃")]
    #[case::caps_suppressed(true, "⠁⠃")]
    fn numeric_grade1_mode_spells_mixed_case_letters(
        #[case] suppress_caps: bool,
        #[case] expected: &str,
    ) {
        let chars = "aB".chars().collect::<Vec<_>>();
        let encoded = EnglishUebEngine::new()
            .encode_korean_word(
                &chars,
                suppress_caps,
                false,
                false,
                false,
                false,
                true,
                true,
                true,
                false,
                false,
            )
            .expect("mixed-case numeric continuation must encode");

        assert_eq!(encoded, cells(expected));
    }

    /// §4.2.4 with §8.3: a word with a modified letter keeps its capitals
    /// indicator, one cap for a capital letter and two for a capitals word.
    #[rstest::rstest]
    #[case::lowercase("háček", "⠓⠘⠌⠁⠘⠬⠉⠑⠅")]
    #[case::initial_capital("Háček", "⠠⠓⠘⠌⠁⠘⠬⠉⠑⠅")]
    #[case::capitals_word("HÁČEK", "⠠⠠⠓⠘⠌⠁⠘⠬⠉⠑⠅")]
    fn modified_word_keeps_its_capitals(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(enc(text), Some(cells(expected)));
    }

    /// Print line breaks that braille does not keep: a §11.6.1 step diagram and a
    /// §15.1.2/§15.2.1 poem written linearly, with its attribution and the line
    /// indicator ⠸ where a line ended.
    #[rstest::rstest]
    #[case::step_diagram("step 1\n↓\nstep 2", "⠌⠑⠏⠀⠼⠁⠀⠰⠳⠩⠀⠌⠑⠏⠀⠼⠃")]
    #[case::attribution(
        "hót bréath on my ánkles,\n—Ezra Pound",
        "⠓⠘⠌⠕⠞⠀⠃⠗⠘⠌⠑⠁⠹⠀⠕⠝⠀⠍⠽⠀⠘⠌⠁⠝⠅⠇⠑⠎⠂⠀⠠⠤⠠⠑⠵⠗⠁⠀⠠⠏⠨⠙"
    )]
    #[case::poem_lines(
        "The sun kept setting, setting still;\nNo hue of afternoon\nUpon the village I perceived\nFrom house to house 'twas noon",
        "⠠⠮⠀⠎⠥⠝⠀⠅⠑⠏⠞⠀⠎⠑⠞⠞⠬⠂⠀⠎⠑⠞⠞⠬⠀⠌⠆⠸⠀⠠⠝⠕⠀⠓⠥⠑⠀⠷⠀⠁⠋⠝⠸⠀⠠⠘⠥⠀⠮⠀⠧⠊⠇⠇⠁⠛⠑⠀⠠⠊⠀⠏⠻⠉⠧⠙⠸⠀⠠⠋⠀⠓⠳⠎⠑⠀⠞⠕⠀⠓⠳⠎⠑⠀⠄⠞⠺⠁⠎⠀⠝⠕⠕⠝"
    )]
    fn writes_print_lines_linearly(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(enc(text), Some(cells(expected)));
    }

    /// §9.1.3: the small capitals that open a paragraph are a print convention,
    /// read as ordinary capitals.
    #[test]
    fn opening_small_capitals_are_plain_capitals() {
        let encoded = enc("CHAPTER 6\nOɴ Tᴜᴇꜱᴅᴀʏ, a meeting of portfolio managers was held ....");
        let layouts = [
            "⠠⠠⠡⠁⠏⠞⠻⠀⠼⠋\n⠠⠕⠝⠀⠠⠞⠥⠑⠎⠐⠙⠂⠀⠁⠀⠍⠑⠑⠞⠬⠀⠷\n⠏⠕⠗⠞⠋⠕⠇⠊⠕⠀⠍⠁⠝⠁⠛⠻⠎⠀⠴⠀⠓⠑⠇⠙⠀⠲⠲⠲⠲",
            "⠠⠠⠡⠁⠏⠞⠻⠀⠼⠋\n⠠⠕⠝⠀⠠⠞⠥⠑⠎⠐⠙⠂⠀⠁⠀⠍⠑⠑⠞⠬⠀⠷⠀⠏⠕⠗⠞⠋⠕⠇⠊⠕⠀⠍⠁⠝⠁⠛⠻⠎⠀⠴⠀⠓⠑⠇⠙⠀⠲⠲⠲⠲",
            "⠠⠠⠡⠁⠏⠞⠻⠀⠼⠋⠀⠠⠕⠝⠀⠠⠞⠥⠑⠎⠐⠙⠂⠀⠁⠀⠍⠑⠑⠞⠬⠀⠷⠀⠏⠕⠗⠞⠋⠕⠇⠊⠕⠀⠍⠁⠝⠁⠛⠻⠎⠀⠴⠀⠓⠑⠇⠙⠀⠲⠲⠲⠲",
        ];
        assert!(
            layouts.iter().any(|layout| encoded == Some(cells(layout))),
            "{encoded:?}"
        );
    }

    /// Layouts the engine hands to Braille Formats §11 and UEB §16: a table with
    /// column headings, a §16.3.2 diagonal string in a tabbed layout (a grade 1
    /// passage), and a line inside text rows, read in line mode on one line.
    #[rstest::rstest]
    #[case::column_table("x    y\n───  ───\n1    22", "⠰⠭⠀⠀⠰⠽\n⠐⠒⠀⠀⠐⠒⠒\n⠼⠁⠀⠀⠼⠃⠃")]
    #[case::diagonal_string_in_columns("x\t╲╲\ny\t╱╱", "⠐⠐⠿⠰⠰⠰\n⠭⠸⠀⠣⠣\n⠽⠸⠀⠜⠜\n⠐⠐⠿⠰⠄")]
    #[case::line_inside_text_rows("Total ── 12\nNet 5", "⠠⠞⠕⠞⠁⠇⠀⠐⠒⠒⠀⠼⠁⠃⠀⠠⠝⠑⠞⠀⠼⠑")]
    fn lays_out_spatial_text(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(enc(text), Some(cells(expected)));
    }

    pub(super) fn enc(text: &str) -> Option<Vec<u8>> {
        super::super::try_encode(text)
    }

    /// Build the expected cell vector from a unicode-braille string (`⠀` = space,
    /// `\n` = the §10.13 line-break cell 255).
    pub(super) fn cells(s: &str) -> Vec<u8> {
        s.chars()
            .map(|c| match c {
                '⠀' => SPACE,
                '\n' => 255,
                _ => decode_unicode(c),
            })
            .collect()
    }
}
