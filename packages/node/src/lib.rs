mod utils;

use wasm_bindgen::prelude::*;

#[wasm_bindgen(js_name = "encode")]
pub fn encode(text: &str) -> Result<Vec<u8>, String> {
    braillify::encode(text)
}

#[wasm_bindgen(js_name = "translateToUnicode")]
pub fn translate_to_unicode(text: &str) -> Result<String, String> {
    braillify::encode_to_unicode(text)
}

#[wasm_bindgen(js_name = "translateToBrailleFont")]
pub fn translate_to_braille_font(text: &str) -> Result<String, String> {
    braillify::encode_to_braille_font(text)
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

#[wasm_bindgen(js_name = "translateToUnicodeWithWordSpans")]
pub fn translate_to_unicode_with_word_spans(text: &str) -> Result<WordSpans, String> {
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

#[cfg(test)]
mod tests {
    //! Native-host tests for the wasm-bindgen shim. `wasm_bindgen` macros
    //! collapse to plain Rust functions on non-wasm targets, so the
    //! delegations to `braillify::*` are reachable by `cargo test`.
    use super::*;

    #[test]
    fn encode_delegates_to_core() {
        let result = encode("안녕").expect("encode must succeed");
        assert!(!result.is_empty());
    }

    #[test]
    fn encode_propagates_error() {
        // Emoji is rejected by core encoder → wasm shim propagates `Err`.
        assert!(encode("😀").is_err());
    }

    #[test]
    fn translate_to_unicode_delegates_to_core() {
        let result = translate_to_unicode("hi").expect("must succeed");
        for ch in result.chars() {
            let cp = ch as u32;
            assert!((0x2800..=0x28FF).contains(&cp), "non-braille char {ch:?}");
        }
    }

    #[test]
    fn translate_to_unicode_propagates_error() {
        assert!(translate_to_unicode("😀").is_err());
    }

    #[test]
    fn translate_to_braille_font_delegates_to_core() {
        let result = translate_to_braille_font("hi").expect("must succeed");
        assert!(!result.is_empty());
    }

    #[test]
    fn translate_to_braille_font_propagates_error() {
        assert!(translate_to_braille_font("😀").is_err());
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
}
