//! UEB §2.5.1 — uncontracted (grade 1) braille as a transcription option.
//!
//! "Uncontracted (grade 1) braille is a transcription option which may be
//! selected … in texts for readers who have not learned contracted braille",
//! and it "may be employed without the use of grade 1 indicators"
//! (Rules of Unified English Braille 2024, §2.5, printed p. 14). §5.11.1 then
//! says that in such a work grade 1 indicators are used only where required for
//! another reason, such as a lowercase letter a–j right after a digit.
//!
//! The caller picks the option ([`crate::EncodeOptions::english_contractions`]);
//! nothing in the print decides it. Because the engine re-enters the public
//! encoders for parts of a text (table cells, drawing labels, paragraphs), the
//! choice is held for the whole outermost call by [`Scope`], and every UEB
//! engine built inside it is uncontracted.

use std::cell::Cell;

thread_local! {
    static UNCONTRACTED: Cell<bool> = const { Cell::new(false) };
}

/// Holds the grade-1 choice for one encode call and the calls nested in it.
///
/// A nested call cannot turn contractions back on: an inner
/// [`crate::encode`] over part of an uncontracted text is still uncontracted.
pub(crate) struct Scope {
    previous: bool,
}

impl Scope {
    pub(crate) fn enter(uncontracted: bool) -> Self {
        let previous = UNCONTRACTED.with(|flag| {
            let previous = flag.get();
            flag.set(previous || uncontracted);
            previous
        });
        Self { previous }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        UNCONTRACTED.with(|flag| flag.set(self.previous));
    }
}

/// Whether the text being encoded was asked for in uncontracted braille.
pub fn is_uncontracted() -> bool {
    UNCONTRACTED.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_holds_for_nested_calls_and_ends_with_the_scope() {
        assert!(!is_uncontracted());
        {
            let _outer = Scope::enter(true);
            assert!(is_uncontracted());
            {
                // A nested default call keeps the outer choice.
                let _inner = Scope::enter(false);
                assert!(is_uncontracted());
            }
            assert!(is_uncontracted());
        }
        assert!(!is_uncontracted());
    }
}
