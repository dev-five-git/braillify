mod utils;

use wasm_bindgen::prelude::*;

/// Options from the binding's optional arguments.
///
/// `context` names how to read text whose print shape alone does not decide
/// the rule — `science`, `math`, `korean`, … (see `braillify::encode_in_context`).
/// `english_contractions: false` writes English in uncontracted (grade 1)
/// braille (UEB §2.5.1); it is `true` when left out.
/// `korean_contractions: false` writes Korean without 약자·약어, a transcription
/// option outside the Korean braille regulation (see
/// `braillify::EncodeOptions::korean_contractions`); it is `true` when left out.
fn options(
    context: Option<String>,
    english_contractions: Option<bool>,
    korean_contractions: Option<bool>,
) -> Result<braillify::EncodeOptions, String> {
    let options = braillify::EncodeOptions {
        english_contractions: english_contractions.unwrap_or(true),
        korean_contractions: korean_contractions.unwrap_or(true),
        ..Default::default()
    };
    match context {
        Some(context) => options.in_context(&context),
        None => Ok(options),
    }
}

#[wasm_bindgen(js_name = "encode")]
pub fn encode(
    text: &str,
    context: Option<String>,
    english_contractions: Option<bool>,
    korean_contractions: Option<bool>,
) -> Result<Vec<u8>, String> {
    braillify::encode_with_options(
        text,
        &options(context, english_contractions, korean_contractions)?,
    )
}

#[wasm_bindgen(js_name = "encodeToUnicode")]
pub fn encode_to_unicode(
    text: &str,
    context: Option<String>,
    english_contractions: Option<bool>,
    korean_contractions: Option<bool>,
) -> Result<String, String> {
    braillify::encode_to_unicode_with_options(
        text,
        &options(context, english_contractions, korean_contractions)?,
    )
}

/// Former name of `encodeToUnicode`.
#[wasm_bindgen(js_name = "translateToUnicode")]
pub fn translate_to_unicode(
    text: &str,
    context: Option<String>,
    english_contractions: Option<bool>,
    korean_contractions: Option<bool>,
) -> Result<String, String> {
    encode_to_unicode(text, context, english_contractions, korean_contractions)
}

#[wasm_bindgen(js_name = "encodeToBrailleFont")]
pub fn encode_to_braille_font(
    text: &str,
    context: Option<String>,
    english_contractions: Option<bool>,
    korean_contractions: Option<bool>,
) -> Result<String, String> {
    braillify::encode_to_braille_font_with_options(
        text,
        &options(context, english_contractions, korean_contractions)?,
    )
}

/// Former name of `encodeToBrailleFont`.
#[wasm_bindgen(js_name = "translateToBrailleFont")]
pub fn translate_to_braille_font(
    text: &str,
    context: Option<String>,
    english_contractions: Option<bool>,
    korean_contractions: Option<bool>,
) -> Result<String, String> {
    encode_to_braille_font(text, context, english_contractions, korean_contractions)
}

/// One rule that produced part of the braille output.
///
/// A plain serialisable struct rather than an exported class. Handing a
/// `Vec` of exported structs across the boundary makes wasm-bindgen import a
/// JS constructor into the module, and that import cannot be linked under
/// Bun, which is what runs this package's tests.
#[derive(Clone, serde::Serialize)]
pub struct RuleSpan {
    /// Article number within the standard, or `"-"` for structural output the
    /// standard prescribes without giving it an article, such as the blank
    /// between words.
    pub section: String,
    /// Sub-division of the article, such as a 붙임, when the rule implements one.
    pub subsection: String,
    /// The article in full, naming its series. A rule may run in one engine and
    /// implement an article from another — circled numbers are 한글 제64항 even
    /// though the math engine encodes them — so the number alone is ambiguous.
    pub standard_ref: String,
    pub name: String,
    pub description: String,
    /// Which engine produced it: `korean`, `jamo`, `token`, `math`,
    /// `english-ueb` or `emitter`.
    pub kind: String,
    pub start: u32,
    pub end: u32,
    pub braille: String,
}

/// Braille output plus the rules that produced it.
///
/// Serialised rather than exported as a class, for the reason [`RuleSpan`]
/// gives: an exported struct makes wasm-bindgen import per-field getters into
/// the module, and Bun cannot link those.
#[derive(serde::Serialize)]
pub struct TraceResult {
    pub braille: String,
    pub rules: Vec<RuleSpan>,
    /// Output cells at least one rule accounts for.
    pub attributed: u32,
    /// Total output cells. Greater than `attributed` when part of the output
    /// came from an engine that is not instrumented yet — English (UEB) in
    /// particular records nothing.
    pub total: u32,
    /// Which engine owned the input: `korean`, `english-ueb` or `math`.
    pub path: String,
}

#[wasm_bindgen(js_name = "encodeToUnicodeWithTrace")]
pub fn encode_to_unicode_with_trace(text: &str) -> Result<String, String> {
    let result = trace_result(text)?;
    serde_json::to_string(&result).map_err(|error| error.to_string())
}

/// Former name of `encodeToUnicodeWithTrace`.
#[wasm_bindgen(js_name = "translateToUnicodeWithTrace")]
pub fn translate_to_unicode_with_trace(text: &str) -> Result<String, String> {
    encode_to_unicode_with_trace(text)
}

fn trace_result(text: &str) -> Result<TraceResult, String> {
    let (cells, trace) = braillify::encode_with_trace(text)?;
    let braille = to_braille(&cells);

    Ok(TraceResult {
        braille,
        rules: rule_spans(&cells, &trace),
        attributed: trace.attributed_cells(),
        total: trace.output_len(),
        path: path_label(trace.path()).to_string(),
    })
}

/// Every traced event that names a rule, in output order.
fn rule_spans(cells: &[u8], trace: &braillify::Trace) -> Vec<RuleSpan> {
    trace
        .events()
        .iter()
        .filter_map(|event| rule_span(event.rule, event.output.clone(), cells))
        .collect()
}

/// One event as a span, or `None` for an id the registry does not resolve.
fn rule_span(
    rule: braillify::RuleId,
    output: core::ops::Range<u32>,
    cells: &[u8],
) -> Option<RuleSpan> {
    let meta = rule.meta()?;
    let kind = rule.kind()?;
    let range = output.start as usize..output.end as usize;
    Some(RuleSpan {
        section: meta.section.to_string(),
        subsection: meta.subsection.unwrap_or_default().to_string(),
        standard_ref: meta.standard_ref.to_string(),
        name: meta.name.to_string(),
        description: meta.description.to_string(),
        kind: kind_label(kind).to_string(),
        start: output.start,
        end: output.end,
        braille: to_braille(cells.get(range).unwrap_or_default()),
    })
}

fn path_label(path: braillify::TracePath) -> &'static str {
    match path {
        braillify::TracePath::KoreanRules => "korean",
        braillify::TracePath::EnglishUeb => "english-ueb",
        braillify::TracePath::MathExpression => "math",
    }
}

fn kind_label(kind: braillify::RuleKind) -> &'static str {
    match kind {
        braillify::RuleKind::Korean => "korean",
        braillify::RuleKind::Token => "token",
        braillify::RuleKind::Math => "math",
        braillify::RuleKind::Jamo => "jamo",
        braillify::RuleKind::EnglishUeb => "english-ueb",
        braillify::RuleKind::Emitter => "emitter",
    }
}

fn to_braille(cells: &[u8]) -> String {
    cells
        .iter()
        .filter_map(|cell| char::from_u32(0x2800 + u32::from(*cell)))
        .collect()
}

/// Braille of a text, with where each space-separated word of it ends up.
#[wasm_bindgen]
pub struct WordSpans {
    braille: String,
    spans: Option<Vec<u32>>,
}

#[wasm_bindgen]
impl WordSpans {
    /// The Unicode braille, one cell per UTF-16 unit.
    #[wasm_bindgen(getter)]
    pub fn braille(&self) -> String {
        self.braille.clone()
    }

    /// `[sourceStart, sourceEnd, cellStart, cellEnd]` per word, as UTF-16 indexes of
    /// the text and of `braille`; `undefined` when the text has no word alignment.
    #[wasm_bindgen(getter)]
    pub fn spans(&self) -> Option<Vec<u32>> {
        self.spans.clone()
    }
}

/// Former name of `encodeToUnicodeWithWordSpans`.
#[wasm_bindgen(js_name = "translateToUnicodeWithWordSpans")]
pub fn translate_to_unicode_with_word_spans(text: &str) -> Result<WordSpans, String> {
    encode_to_unicode_with_word_spans(text)
}

#[wasm_bindgen(js_name = "encodeToUnicodeWithWordSpans")]
pub fn encode_to_unicode_with_word_spans(text: &str) -> Result<WordSpans, String> {
    let (braille, spans) = braillify::encode_to_unicode_with_word_spans(text)?;
    let spans = spans.map(|spans| {
        // Byte offsets become UTF-16 indexes, which is how JavaScript indexes strings.
        let mut flat = Vec::with_capacity(spans.len() * 4);
        let (mut byte, mut unit) = (0, 0);
        let mut utf16 = |target: usize| {
            unit += text[byte..target].encode_utf16().count();
            byte = target;
            unit as u32
        };
        for span in spans {
            flat.push(utf16(span.source.start));
            flat.push(utf16(span.source.end));
            flat.push(span.cells.start as u32);
            flat.push(span.cells.end as u32);
        }
        flat
    });
    Ok(WordSpans { braille, spans })
}

/// A plugin as this binding receives it: a function from text to Unicode braille.
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
type Callback = Box<dyn Fn(&str) -> Result<String, String>>;

/// A plugin callback kept in the process-wide registry.
///
/// The registry asks for `Send + Sync`, which a JavaScript function is not.
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
struct OneThread<F>(F);

// SAFETY: this crate runs as a wasm module on the one thread that owns its
// JavaScript values, so the callback is never reached from another thread.
unsafe impl<F> Send for OneThread<F> {}
// SAFETY: as above.
unsafe impl<F> Sync for OneThread<F> {}

#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
// Not generic: a generic body is compiled once per caller, and a line one
// caller never reaches then reads as uncovered.
fn register_callback(language: &str, encode: Callback) -> Result<(), String> {
    let encode = OneThread(encode);
    braillify::plugin::register_fn(language, move |text| {
        let OneThread(encode) = &encode;
        encode(text)
    })?;
    Ok(())
}

/// Registers `encode`, a function from text to Unicode braille, as the
/// braille of `language` (a BCP 47 tag such as `"ja"`). It replaces a plugin
/// already registered for that language; `"ko"` is built in and is refused.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = "registerPlugin")]
pub fn register_plugin(language: &str, encode: js_sys::Function) -> Result<(), String> {
    register_callback(
        language,
        Box::new(move |text| {
            let braille = encode
                .call1(&JsValue::NULL, &JsValue::from_str(text))
                // What was thrown, as JavaScript prints it: `Error: …`.
                .map_err(|error| String::from(js_sys::Object::from(error).to_string()))?;
            braille
                .as_string()
                .ok_or_else(|| "the plugin must return a string".to_owned())
        }),
    )
}

/// Removes the plugin of `language`; whether there was one.
#[wasm_bindgen(js_name = "unregisterPlugin")]
pub fn unregister_plugin(language: &str) -> bool {
    braillify::plugin::unregister(language).is_some()
}

/// The languages `encodeLanguage` accepts: `"ko"` and every plugin's.
#[wasm_bindgen(js_name = "languages")]
pub fn languages() -> Vec<String> {
    braillify::plugin::languages()
}

/// `encode` for the braille of `language`. Fails for a text with an
/// eight-dot cell; read that with `encodeLanguageToUnicode`.
#[wasm_bindgen(js_name = "encodeLanguage")]
pub fn encode_language(language: &str, text: &str) -> Result<Vec<u8>, String> {
    braillify::plugin::encode(language, text)
}

/// `encodeToUnicode` for the braille of `language`.
#[wasm_bindgen(js_name = "encodeLanguageToUnicode")]
pub fn encode_language_to_unicode(language: &str, text: &str) -> Result<String, String> {
    braillify::plugin::encode_to_unicode(language, text)
}

#[cfg(test)]
mod tests {
    //! Native-host tests for the wasm-bindgen shim. `wasm_bindgen` macros
    //! collapse to plain Rust functions on non-wasm targets, so the
    //! delegations to `braillify::*` are reachable by `cargo test`.
    use super::*;

    #[test]
    fn a_callback_is_a_language_plugin() {
        register_callback(
            "x-node",
            Box::new(|text| Ok(text.chars().map(|_| '⠿').collect())),
        )
        .unwrap();
        assert!(languages().contains(&"x-node".to_owned()));
        assert_eq!(encode_language_to_unicode("x-node", "ab").unwrap(), "⠿⠿");
        assert_eq!(encode_language("x-node", "ab").unwrap(), vec![63, 63]);
        assert!(unregister_plugin("x-node"));
        assert!(!unregister_plugin("x-node"));
        assert!(encode_language("x-node", "ab").is_err());
        assert!(register_callback("ko", Box::new(|_| Ok(String::new()))).is_err());
    }

    #[test]
    fn encode_delegates_to_core() {
        let result = encode("안녕", None, None, None).expect("encode must succeed");
        assert!(!result.is_empty());
    }

    #[test]
    fn encode_propagates_error() {
        // Emoji is rejected by core encoder → wasm shim propagates `Err`.
        assert!(encode("😀", None, None, None).is_err());
    }

    #[test]
    fn translate_to_unicode_delegates_to_core() {
        let result = translate_to_unicode("hi", None, None, None).expect("must succeed");
        for ch in result.chars() {
            let cp = ch as u32;
            assert!((0x2800..=0x28FF).contains(&cp), "non-braille char {ch:?}");
        }
    }

    #[test]
    fn translate_to_unicode_propagates_error() {
        assert!(translate_to_unicode("😀", None, None, None).is_err());
    }

    #[test]
    fn translate_to_braille_font_delegates_to_core() {
        let result = translate_to_braille_font("hi", None, None, None).expect("must succeed");
        assert!(!result.is_empty());
    }

    #[test]
    fn translate_to_braille_font_propagates_error() {
        assert!(translate_to_braille_font("😀", None, None, None).is_err());
    }

    #[test]
    fn every_function_reads_the_named_context() {
        let science = Some("science".to_string());
        assert_eq!(
            translate_to_unicode("pOH", science.clone(), None, None).as_deref(),
            Ok("⠴⠏⠠⠕⠠⠓")
        );
        assert_eq!(
            translate_to_braille_font("pOH", science.clone(), None, None).as_deref(),
            Ok("⠴⠏⠠⠕⠠⠓")
        );
        assert_eq!(
            encode("pOH", science, None, None).map(|cells| cells.len()),
            Ok(6)
        );
    }

    // UEB 2024 §2.5.1: uncontracted braille is an option the caller selects.
    #[test]
    fn every_function_reads_the_english_contractions_option() {
        assert_eq!(
            translate_to_unicode("the chat", None, None, None).as_deref(),
            Ok("⠮⠀⠡⠁⠞")
        );
        assert_eq!(
            translate_to_unicode("the chat", None, Some(false), None).as_deref(),
            Ok("⠞⠓⠑⠀⠉⠓⠁⠞")
        );
        assert_eq!(
            translate_to_braille_font("the chat", None, Some(false), None).as_deref(),
            Ok("⠞⠓⠑⠀⠉⠓⠁⠞")
        );
        assert_eq!(
            encode("the chat", None, Some(false), None).map(|cells| cells.len()),
            Ok(8)
        );
        assert_eq!(
            translate_to_unicode("the chat", Some("english".to_string()), Some(false), None)
                .as_deref(),
            Ok("⠞⠓⠑⠀⠉⠓⠁⠞")
        );
    }

    // 약자·약어 없는 한글 점자는 규정 밖의, 호출하는 쪽이 고르는 표기다.
    #[test]
    fn every_function_reads_the_korean_contractions_option() {
        assert_eq!(
            translate_to_unicode("그래서 사람", None, None, None).as_deref(),
            Ok("⠁⠎⠀⠇⠐⠣⠢")
        );
        assert_eq!(
            translate_to_unicode("그래서 사람", None, None, Some(false)).as_deref(),
            Ok("⠈⠪⠐⠗⠠⠎⠀⠠⠣⠐⠣⠢")
        );
        assert_eq!(
            translate_to_braille_font("그래서 사람", None, None, Some(false)).as_deref(),
            Ok("⠈⠪⠐⠗⠠⠎⠀⠠⠣⠐⠣⠢")
        );
        assert_eq!(
            encode("그래서 사람", None, None, Some(false)).map(|cells| cells.len()),
            Ok(12)
        );
        assert_eq!(
            translate_to_unicode("사람", Some("korean".to_string()), None, Some(false)).as_deref(),
            Ok("⠠⠣⠐⠣⠢")
        );
    }

    #[test]
    fn an_unknown_context_is_an_error() {
        assert!(translate_to_unicode("pOH", Some("chemistry".to_string()), None, None).is_err());
    }

    #[test]
    fn word_spans_use_utf16_indexes() {
        // Hangul syllables are three UTF-8 bytes but one UTF-16 unit each.
        let result = translate_to_unicode_with_word_spans("가나  다 라").expect("must succeed");
        let braille: Vec<u16> = result.braille().encode_utf16().collect();
        let spans = result.spans().expect("a plain sentence keeps its words");
        assert_eq!(spans.len(), 12);
        assert_eq!(&spans[..2], &[0, 2]);
        assert_eq!(&spans[4..6], &[4, 5]);
        assert_eq!(&spans[8..10], &[6, 7]);
        assert_eq!(spans[2], 0);
        assert_eq!(spans[11] as usize, braille.len());
        assert_eq!(braille[spans[3] as usize], 0x2800);
    }

    #[test]
    fn set_panic_hook_is_callable() {
        // Exercises the no-op path on default (no `console_error_panic_hook` feature).
        utils::set_panic_hook();
    }

    #[test]
    fn trace_reports_the_rules_behind_the_braille() {
        let json = translate_to_unicode_with_trace("안녕").expect("must succeed");
        let result = trace_result("안녕").expect("must succeed");

        assert!(json.starts_with('{'), "the binding hands back JSON");
        assert_eq!(result.path, "korean");
        assert_eq!(result.attributed, result.total);
        assert!(!result.rules.is_empty());
        for span in &result.rules {
            assert!(span.end > span.start, "a span must cover a cell");
            assert_eq!(span.braille.chars().count() as u32, span.end - span.start);
        }
    }

    #[test]
    fn trace_propagates_error() {
        assert!(translate_to_unicode_with_trace("😀").is_err());
    }

    /// An id outside the registry names no rule, so it yields no span.
    #[test]
    fn an_unresolvable_id_yields_no_span() {
        assert!(rule_span(braillify::RuleId::UNATTRIBUTED, 0..1, &[0]).is_none());
    }

    /// A span reaching past the output keeps its cells empty rather than
    /// panicking, so a stale range can never take the binding down.
    #[test]
    fn a_span_past_the_output_carries_no_cells() {
        let (_, trace) = braillify::encode_with_trace("안녕").expect("must encode");
        let rule = trace.events().first().expect("안녕 records events").rule;
        let span = rule_span(rule, 0..99, &[0]).expect("the emitter id resolves");

        assert!(span.braille.is_empty());
    }

    #[rstest::rstest]
    #[case::korean(braillify::RuleKind::Korean, "korean")]
    #[case::token(braillify::RuleKind::Token, "token")]
    #[case::math(braillify::RuleKind::Math, "math")]
    #[case::jamo(braillify::RuleKind::Jamo, "jamo")]
    #[case::english_ueb(braillify::RuleKind::EnglishUeb, "english-ueb")]
    #[case::emitter(braillify::RuleKind::Emitter, "emitter")]
    fn every_engine_has_a_label(#[case] kind: braillify::RuleKind, #[case] expected: &str) {
        assert_eq!(kind_label(kind), expected);
    }

    #[rstest::rstest]
    #[case::korean(braillify::TracePath::KoreanRules, "korean")]
    #[case::english_ueb(braillify::TracePath::EnglishUeb, "english-ueb")]
    #[case::math(braillify::TracePath::MathExpression, "math")]
    fn every_path_has_a_label(#[case] path: braillify::TracePath, #[case] expected: &str) {
        assert_eq!(path_label(path), expected);
    }
}
