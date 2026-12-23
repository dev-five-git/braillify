use crate::korean_char::JamoSpans;
use crate::rules;
use crate::rules::context::EncodingMode;
use crate::rules::token::Token;
use crate::rules::trace::{TokenOrigins, TracePath, TraceSink};

pub struct Encoder {
    pub(crate) is_english: bool,
    triple_big_english: bool,
    english_indicator: bool,
    has_processed_word: bool,
    pub(crate) needs_english_continuation: bool,
    parenthesis_stack: Vec<bool>,
    default_mode: Option<EncodingMode>,
    matrix_context_active: bool,
    math_mode_active: bool,
    rule_engine: rules::engine::RuleEngine,
    token_engine: rules::token_engine::TokenRuleEngine,
    /// Blank cells of the word-separating spaces in the last token-pipeline encode;
    /// `None` when the last encode took a whole-input route instead.
    space_cells: Option<Vec<usize>>,
}

fn document_has_ascii_and_korean(tokens: &[Token<'_>]) -> bool {
    let mut has_ascii_alphabetic = false;
    let mut has_korean = false;

    for token in tokens {
        if let Token::Word(word) = token {
            has_ascii_alphabetic |= word.meta.has_ascii_alphabetic;
            has_korean |= word.meta.has_korean;
            if has_ascii_alphabetic && has_korean {
                return true;
            }
        }
    }

    false
}

impl Encoder {
    pub fn new(english_indicator: bool) -> Self {
        let mut rule_engine = rules::engine::RuleEngine::new();

        // ── Preprocessing ────────────────────────────────
        rule_engine.register(Box::new(rules::korean::rule_53::Rule53));

        // ── WordShortcut ─────────────────────────────────
        rule_engine.register(Box::new(rules::korean::rule_18::Rule18));

        // ── CoreEncoding ─────────────────────────────────
        rule_engine.register(Box::new(rules::korean::rule_44::Rule44));
        rule_engine.register(Box::new(rules::korean::rule_66::Rule66));
        rule_engine.register(Box::new(rules::korean::rule_67::Rule67));
        rule_engine.register(Box::new(rules::korean::old_hangul_jamo::RuleOldHangulJamo));
        rule_engine.register(Box::new(rules::korean::rule_27::Rule27));
        rule_engine.register(Box::new(rules::korean::rule_19::Rule19));
        rule_engine.register(Box::new(rules::korean::rule_20::Rule20));
        rule_engine.register(Box::new(rules::korean::rule_21::Rule21));
        rule_engine.register(Box::new(rules::korean::rule_22::Rule22));
        rule_engine.register(Box::new(rules::korean::rule_23::Rule23));
        rule_engine.register(Box::new(rules::korean::rule_24::Rule24));
        rule_engine.register(Box::new(rules::korean::rule_25::Rule25));
        rule_engine.register(Box::new(rules::korean::rule_26::Rule26));
        rule_engine.register(Box::new(rules::korean::rule_16::Rule16));
        rule_engine.register(Box::new(rules::korean::rule_14::Rule14));
        rule_engine.register(Box::new(rules::korean::rule_13::Rule13));
        rule_engine.register(Box::new(rules::korean::rule_korean::RuleKorean));
        rule_engine.register(Box::new(rules::korean::rule_28::Rule28));
        rule_engine.register(Box::new(rules::korean::rule_40::Rule40));
        rule_engine.register(Box::new(rules::korean::rule_31::Rule31));
        rule_engine.register(Box::new(rules::korean::rule_8::Rule8));
        rule_engine.register(Box::new(rules::korean::rule_2::Rule2));
        rule_engine.register(Box::new(rules::korean::rule_1::Rule1));
        rule_engine.register(Box::new(rules::korean::rule_3::Rule3));
        rule_engine.register(Box::new(
            rules::korean::rule_english_symbol::RuleEnglishSymbol,
        ));
        rule_engine.register(Box::new(rules::korean::rule_68::Rule68));
        rule_engine.register(Box::new(rules::korean::rule_69::Rule69));
        rule_engine.register(Box::new(rules::korean::rule_70::Rule70));
        rule_engine.register(Box::new(rules::korean::rule_71::Rule71));
        rule_engine.register(Box::new(rules::korean::rule_72::Rule72));
        rule_engine.register(Box::new(rules::korean::rule_73::Rule73));
        rule_engine.register(Box::new(rules::korean::rule_74::Rule74));
        rule_engine.register(Box::new(rules::korean::rule_61::Rule61));
        rule_engine.register(Box::new(rules::korean::rule_41::Rule41));
        rule_engine.register(Box::new(rules::korean::rule_56::Rule56));
        rule_engine.register(Box::new(rules::korean::rule_57::Rule57));
        rule_engine.register(Box::new(rules::korean::rule_58::Rule58));
        rule_engine.register(Box::new(rules::korean::rule_60::Rule60));
        rule_engine.register(Box::new(rules::korean::rule_64::Rule64));
        rule_engine.register(Box::new(rules::korean::rule_64::Rule64Square));
        rule_engine.register(Box::new(rules::korean::rule_65::Rule65));
        rule_engine.register(Box::new(rules::korean::rule_49::Rule49));
        rule_engine.register(Box::new(rules::korean::rule_space::RuleSpace));
        rule_engine.register(Box::new(rules::korean::rule_math::RuleMath));
        rule_engine.register(Box::new(rules::korean::rule_fraction::RuleFraction));

        // ── InterCharacter ───────────────────────────────
        rule_engine.register(Box::new(rules::korean::rule_11::Rule11));
        rule_engine.register(Box::new(rules::korean::rule_12::Rule12));

        let mut token_engine = rules::token_engine::TokenRuleEngine::new();
        // PDF 한국어 제73항 [붙임 1] — U+F000 빈칸 + 슬래시-대안 조사 prefix 삽입.
        // 매우 일찍 등록(다른 규칙이 토큰을 분리하기 전).
        token_engine.register(Box::new(
            rules::token_rules::rule_73_appendix_placeholder::Rule73AppendixPlaceholderRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::middle_korean_detector::MiddleKoreanDetectorRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::historical_gloss_spacing::HistoricalGlossSpacingRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::normalize::NormalizeAsciiAngleBrackets,
        ));
        token_engine.register(Box::new(rules::token_rules::normalize::NormalizeEllipsis));
        token_engine.register(Box::new(
            rules::korean::rule_72::Rule72AttachedMarkerTokenRule,
        ));
        // PDF 한국어 제33항 — 학술 인용 형식 year-suffix token (1998a,, 1998b;).
        token_engine.register(Box::new(
            rules::token_rules::rule_33_citation::Rule33CitationYearSuffixRule,
        ));
        // 부록 1 외국어 점자 — 플러그인이 등록된 언어의 글을 외국어표로 감싼다.
        token_engine.register(Box::new(
            rules::token_rules::foreign_language::ForeignLanguageRule,
        ));
        token_engine.register(Box::new(rules::token_rules::latex_math::LatexMergeRule));
        token_engine.register(Box::new(
            rules::token_rules::emphasis_ring::EmphasisRingRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::math_expression::MathExpressionTokenRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::word_shortcut::WordShortcutRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::digital_notation::DigitalNotationRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::structural_formula::StructuralFormulaRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::cell_notation::CellNotationRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::chemical_formula::ChemicalFormulaRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::dental_formula::DentalFormulaRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::uppercase_passage::UppercasePassageRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::middle_dot_spacing::MiddleDotSpacingRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::middle_dot_spacing::KoreanSemicolonTrailingSpaceRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::middle_dot_spacing::TildeSpacingRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::middle_dot_spacing::KoreanHyphenSpacingRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::middle_dot_spacing::LeadingDashSpacingRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::middle_dot_spacing::HuggingPunctuationSpacingRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::spacing::LeadingAsteriskSpacingRule,
        ));
        token_engine.register(Box::new(
            rules::token_rules::english_dominant_korean_wrap::EnglishDominantKoreanWrapRule,
        ));

        Self {
            english_indicator,
            is_english: false,
            triple_big_english: false,
            has_processed_word: false,
            needs_english_continuation: false,
            parenthesis_stack: Vec::new(),
            default_mode: None,
            matrix_context_active: false,
            math_mode_active: false,
            rule_engine,
            token_engine,
            space_cells: None,
        }
    }

    pub fn english_indicator(&self) -> bool {
        self.english_indicator
    }

    /// Takes the blank cells recorded by the last encode, if it used the token pipeline.
    pub(crate) fn take_space_cells(&mut self) -> Option<Vec<usize>> {
        self.space_cells.take()
    }

    pub fn reset_state(&mut self) {
        self.space_cells = None;
        self.is_english = false;
        self.triple_big_english = false;
        self.has_processed_word = false;
        self.needs_english_continuation = false;
        self.parenthesis_stack.clear();
        self.default_mode = None;
        self.matrix_context_active = false;
        self.math_mode_active = false;
    }

    pub fn set_default_mode(&mut self, mode: EncodingMode) {
        if mode == EncodingMode::Math {
            self.math_mode_active = true;
        }
        self.default_mode = Some(mode);
    }

    pub fn set_matrix_context_active(&mut self, active: bool) {
        self.matrix_context_active = active;
    }

    pub fn set_math_mode_active(&mut self, active: bool) {
        self.math_mode_active = active;
    }

    pub(crate) fn char_rule_registry(&mut self) -> Vec<&'static rules::RuleMeta> {
        self.rule_engine.registry()
    }

    pub(crate) fn token_rule_registry(&mut self) -> Vec<&'static rules::RuleMeta> {
        self.token_engine.registry()
    }

    fn encode_via_ir(
        &mut self,
        text: &str,
        result: &mut Vec<u8>,
        trace: Option<TraceSink<'_>>,
    ) -> Result<(), String> {
        let mut ir = rules::token::DocumentIR::parse(text, self.english_indicator);
        ir.state.matrix_context_active = self.matrix_context_active;
        ir.state.math_mode_active = self.math_mode_active;
        ir.state.korean_context_active = self.default_mode == Some(EncodingMode::Korean);
        ir.state.science_context_active =
            self.default_mode.is_some_and(EncodingMode::reads_science);
        ir.state.jamo_spans = trace.is_some().then(Box::<JamoSpans>::default);

        // 과학 글도 국어 점자 문장이므로 모드 스택은 국어로 둔다.
        if let Some(mode) = self.default_mode
            && !mode.reads_science()
            && mode != ir.state.current_mode()
        {
            while ir.state.pop_mode().is_some() {}
            ir.state.push_mode(mode);
        }

        // Pre-compute document-level predicates used by EnglishDominantKoreanWrapRule.
        // This keeps PostWord rule dispatch O(1) per token instead of re-scanning
        // the full document for each token.
        if document_has_ascii_and_korean(&ir.tokens) {
            ir.state.doc_summary =
                rules::token_rules::english_dominant_korean_wrap::compute_document_summary(
                    &ir.tokens,
                );
        }

        let state_before_token_rules = ir.state.clone();
        if trace.is_some() {
            rules::math::begin_collection();
        }
        let mut origins = trace
            .is_some()
            .then(|| TokenOrigins::seeded(ir.tokens.len()));
        self.token_engine
            .apply_all_tracked(&mut ir.tokens, &mut ir.state, origins.as_mut())?;
        let mode_stack_after_token_rules = ir.state.mode_stack.clone();
        // 제39항 영-한 wrap 활성화 신호는 token 단계의 결정이며 emit 단계에서도
        // 유효해야 한다. mode_stack과 함께 보존한다.
        let wrap_active_after_token_rules = ir.state.english_dominant_wrap_active;
        let no_indicator_after_token_rules = ir.state.english_dominant_no_indicator;
        ir.state = state_before_token_rules;
        ir.state.mode_stack = mode_stack_after_token_rules;
        ir.state.english_dominant_wrap_active = wrap_active_after_token_rules;
        ir.state.english_dominant_no_indicator = no_indicator_after_token_rules;

        let output = rules::emit::emit(&mut ir, &mut self.rule_engine, trace, origins.as_ref());
        rules::math::end_collection();
        let output = output?;
        let offset = result.len();
        self.space_cells = Some(
            std::mem::take(&mut ir.state.space_cells)
                .into_iter()
                .map(|cell| cell + offset)
                .collect(),
        );
        result.extend(output);

        self.is_english = ir.state.is_english;
        self.triple_big_english = ir.state.triple_big_english;
        self.has_processed_word = ir.state.has_processed_word;
        self.needs_english_continuation = ir.state.needs_english_continuation;
        self.parenthesis_stack = ir.state.parenthesis_stack;
        Ok(())
    }

    pub fn encode(&mut self, text: &str, result: &mut Vec<u8>) -> Result<(), String> {
        self.encode_traced(text, result, None)
    }

    pub(crate) fn encode_traced(
        &mut self,
        text: &str,
        result: &mut Vec<u8>,
        mut trace: Option<TraceSink<'_>>,
    ) -> Result<(), String> {
        self.space_cells = None;
        // UEB Grade-2 path: pure-English input (no Korean, UEB-eligible, no
        // explicit mode) is encoded by the unified English engine. It returns
        // `Some` only when it fully handles the input; otherwise we fall through
        // to the legacy path so math and mixed Korean contexts keep their routing.
        // Eligibility is an ASCII letter or a §9 typeform signal, so a letterless
        // but emphasised input (`27.̲9`, `83%̲`) is still UEB's (`is_ueb_eligible`).
        if self.default_mode.is_none()
            && !text.is_empty()
            && !text.chars().any(crate::utils::is_korean_char)
            && crate::rules::english_ueb::is_ueb_eligible(text)
            // Preflight (Phase 7): do NOT intercept inputs the legacy math
            // pipeline owns by an *unambiguous* math signal — a function name
            // (`sin`, `log2`) or a letter/digit run with no spaces or English
            // punctuation (`3ab`, `sin3x`, `f(x-1)`). English prose that merely
            // contains `-`, `(`, `,`, `.` is NOT blocked (that over-broad reading
            // of the math detector would swallow `child-ish-ly`, `with(er)`, …).
            && !crate::rules::english_ueb::is_math_owned(text)
        {
            let encoded = if trace.is_some() {
                crate::rules::english_ueb::try_encode_traced(text)
            } else {
                crate::rules::english_ueb::try_encode(text).map(|cells| (cells, Vec::new()))
            };
            if let Some((bytes, spans)) = encoded {
                let output_base = result.len();
                result.extend(bytes);
                if let Some(sink) = trace.as_mut() {
                    let token_index = sink.token_index() as usize;
                    for (rule, output) in spans {
                        sink.record_span(
                            rule,
                            token_index,
                            output_base + output.start as usize..output_base + output.end as usize,
                        );
                    }
                    sink.trace.set_path(TracePath::EnglishUeb);
                }
                return Ok(());
            }
        }
        self.encode_via_ir(text, result, trace)
    }

    /// Encode `text` with explicit 제56항 typeface spans.
    ///
    /// The spans are written into the text as the typeface sentinels
    /// (U+E000–U+E007, see [`crate::insert_formatting_sentinels`]) and the
    /// result is encoded like any other text, so the marks pass through the
    /// same word-level rules (abbreviations, brackets) as the plain encoding.
    pub fn encode_with_formatting(
        &mut self,
        text: &str,
        spans: &[crate::FormattingSpan],
        result: &mut Vec<u8>,
    ) -> Result<(), String> {
        let marked = crate::insert_formatting_sentinels(text, spans)?;
        self.encode(&marked, result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `encode_with_formatting` with empty spans short-circuits to plain `encode`.
    #[test]
    fn encode_with_formatting_empty_spans_short_circuits() {
        let mut encoder = Encoder::new(false);
        let mut result = Vec::new();
        encoder
            .encode_with_formatting("안녕", &[], &mut result)
            .expect("ok");
        assert!(!result.is_empty());
    }
}
