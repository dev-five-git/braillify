//! Language plugins: braille for languages this crate does not implement.
//!
//! The crate itself writes Korean braille (with the English, mathematics and
//! science the Korean regulation covers). Another language — Japanese,
//! Vietnamese, … — is added from outside by registering a [`LanguagePlugin`]
//! under its language tag, at run time:
//!
//! ```
//! use std::sync::Arc;
//! use braillify::plugin::{self, LanguagePlugin, Request};
//!
//! struct Dots;
//!
//! impl LanguagePlugin for Dots {
//!     fn language(&self) -> &str {
//!         "x-dots"
//!     }
//!     fn encode(&self, request: &Request<'_>) -> Result<String, String> {
//!         Ok(request.text.chars().map(|_| '⠿').collect())
//!     }
//! }
//!
//! plugin::register(Arc::new(Dots)).unwrap();
//! assert_eq!(plugin::encode_to_unicode("x-dots", "ab").unwrap(), "⠿⠿");
//! assert!(plugin::unregister("x-dots").is_some());
//! ```
//!
//! A plugin is an ordinary value, so it can live in a separate crate (also a
//! private one) that depends on this crate, or behind a callback handed in
//! through one of the language bindings. Nothing here names a particular
//! plugin, and the registry starts empty.
//!
//! The registry is process-wide. A plugin may call back into this crate
//! (including [`encode`] for another language) while it encodes: the registry
//! lock is not held during a plugin call.

pub mod ffi;

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// The tag of the language this crate implements itself. [`encode`] sends it
/// to [`crate::encode`], and no plugin can be registered under it.
pub const BUILT_IN_LANGUAGE: &str = "ko";

/// The cell value that stands for a line break in an encoded text (see
/// [`crate::encode`]); every other cell is a six-dot pattern, `0..=63`.
const LINE_BREAK: u8 = 255;

/// The Unicode block of braille patterns: six-dot cells first (U+2800–U+283F),
/// then the cells that also use dot 7 or 8 (up to U+28FF).
const SIX_DOT: std::ops::RangeInclusive<char> = '\u{2800}'..='\u{283F}';
const EIGHT_DOT: std::ops::RangeInclusive<char> = '\u{2840}'..='\u{28FF}';

/// What a plugin is asked to encode.
///
/// More fields may be added; a plugin reads the ones it knows.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct Request<'a> {
    /// The text to write in braille, as the caller passed it.
    pub text: &'a str,
}

/// Braille for one language.
pub trait LanguagePlugin: Send + Sync {
    /// The language this plugin writes, as a BCP 47 tag in any letter case:
    /// `ja`, `vi`, `zh-Hant`. It must not change while the plugin is registered.
    fn language(&self) -> &str;

    /// Writes the text of `request` in braille, as Unicode braille patterns
    /// (U+2800–U+28FF) with `\n` for a line break.
    ///
    /// A blank cell is U+2800, not a space. Eight-dot cells (U+2840–U+28FF) are
    /// allowed, for codes such as Japanese kantenji; a text that uses them can
    /// be read with [`encode_to_unicode`] but not as six-dot cells ([`encode`]).
    fn encode(&self, request: &Request<'_>) -> Result<String, String>;
}

static REGISTRY: RwLock<BTreeMap<String, Arc<dyn LanguagePlugin>>> = RwLock::new(BTreeMap::new());

/// Language tags compare without regard to case (BCP 47 §2.1.1), so the
/// registry keys them in lower case.
fn normalize_tag(language: &str) -> Result<String, String> {
    let tag = language.trim();
    let well_formed = !tag.is_empty()
        && tag
            .split('-')
            .all(|subtag| !subtag.is_empty() && subtag.chars().all(|c| c.is_ascii_alphanumeric()));
    if !well_formed {
        return Err(format!("not a language tag: {language:?}"));
    }
    Ok(tag.to_ascii_lowercase())
}

/// A panic inside a plugin never happens while the lock is held, and the map
/// is consistent after every statement that touches it, so a poisoned lock is
/// still safe to use.
fn read_registry<T>(read: impl FnOnce(&BTreeMap<String, Arc<dyn LanguagePlugin>>) -> T) -> T {
    read(
        &REGISTRY
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

fn write_registry<T>(write: impl FnOnce(&mut BTreeMap<String, Arc<dyn LanguagePlugin>>) -> T) -> T {
    write(
        &mut REGISTRY
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

/// Registers `plugin` for its language and returns the plugin it replaces, if
/// that language already had one.
///
/// Fails when the plugin's language is not a language tag, or is
/// [`BUILT_IN_LANGUAGE`].
pub fn register(
    plugin: Arc<dyn LanguagePlugin>,
) -> Result<Option<Arc<dyn LanguagePlugin>>, String> {
    let tag = normalize_tag(plugin.language())?;
    if tag == BUILT_IN_LANGUAGE {
        return Err(format!(
            "{BUILT_IN_LANGUAGE:?} is built in and cannot be replaced by a plugin"
        ));
    }
    Ok(write_registry(|plugins| plugins.insert(tag, plugin)))
}

/// A plugin made of a language tag and a function.
struct FnPlugin<F> {
    language: String,
    encode: F,
}

impl<F> LanguagePlugin for FnPlugin<F>
where
    F: Fn(&str) -> Result<String, String> + Send + Sync,
{
    fn language(&self) -> &str {
        &self.language
    }

    fn encode(&self, request: &Request<'_>) -> Result<String, String> {
        (self.encode)(request.text)
    }
}

/// [`register`] for a plugin that is one function from text to Unicode
/// braille — a closure, or a callback a language binding was handed.
pub fn register_fn<F>(language: &str, encode: F) -> Result<Option<Arc<dyn LanguagePlugin>>, String>
where
    F: Fn(&str) -> Result<String, String> + Send + Sync + 'static,
{
    register(Arc::new(FnPlugin {
        language: language.to_owned(),
        encode,
    }))
}

/// Removes the plugin for `language` and returns it; `None` when there is none.
pub fn unregister(language: &str) -> Option<Arc<dyn LanguagePlugin>> {
    let tag = normalize_tag(language).ok()?;
    write_registry(|plugins| plugins.remove(&tag))
}

/// Whether [`encode`] accepts `language`: it is built in or has a plugin.
pub fn supports(language: &str) -> bool {
    normalize_tag(language).is_ok_and(|tag| {
        tag == BUILT_IN_LANGUAGE || read_registry(|plugins| plugins.contains_key(&tag))
    })
}

/// The languages [`encode`] accepts, in alphabetical order: the built-in one
/// and every registered plugin's.
pub fn languages() -> Vec<String> {
    let mut tags = read_registry(|plugins| plugins.keys().cloned().collect::<Vec<_>>());
    tags.push(BUILT_IN_LANGUAGE.to_owned());
    tags.sort();
    tags
}

/// Writes `text` in the braille of `language`, as Unicode braille patterns
/// (U+2800–U+28FF) and line breaks.
///
/// [`BUILT_IN_LANGUAGE`] is [`crate::encode_to_unicode`]; any other language
/// needs a registered plugin.
pub fn encode_to_unicode(language: &str, text: &str) -> Result<String, String> {
    let tag = normalize_tag(language)?;
    if tag == BUILT_IN_LANGUAGE {
        return crate::encode_to_unicode(text);
    }
    let plugin = read_registry(|plugins| plugins.get(&tag).cloned())
        .ok_or_else(|| format!("no braille plugin is registered for language {tag:?}"))?;
    let braille = plugin.encode(&Request { text })?;
    match braille
        .chars()
        .find(|c| *c != '\n' && !SIX_DOT.contains(c) && !EIGHT_DOT.contains(c))
    {
        Some(c) => Err(format!(
            "the {tag:?} plugin returned {c:?}, which is not a braille pattern"
        )),
        None => Ok(braille),
    }
}

/// [`encode_to_unicode`], as six-dot cells: dot 1 in the lowest bit
/// (`0..=63`), and 255 for a line break — the cells [`crate::encode`] returns.
///
/// Fails for a text with an eight-dot cell, which this form cannot hold.
pub fn encode(language: &str, text: &str) -> Result<Vec<u8>, String> {
    encode_to_unicode(language, text)?
        .chars()
        .map(|c| match c {
            '\n' => Ok(LINE_BREAK),
            c if SIX_DOT.contains(&c) => Ok(crate::unicode::decode_unicode(c)),
            c => Err(format!(
                "{c:?} is an eight-dot cell; read this text with encode_to_unicode"
            )),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes every character as the cell given at construction. Each test
    /// registers its own language, because the registry is shared by the
    /// whole test process.
    struct Fixed {
        language: &'static str,
        cell: char,
    }

    impl LanguagePlugin for Fixed {
        fn language(&self) -> &str {
            self.language
        }

        fn encode(&self, request: &Request<'_>) -> Result<String, String> {
            if request.text.is_empty() {
                return Err("nothing to encode".to_owned());
            }
            Ok(request.text.chars().map(|_| self.cell).collect())
        }
    }

    fn fixed(language: &'static str, cell: char) -> Arc<dyn LanguagePlugin> {
        Arc::new(Fixed { language, cell })
    }

    #[test]
    fn a_registered_plugin_encodes_its_language() {
        assert!(register(fixed("x-one", '⠁')).unwrap().is_none());
        assert!(supports("x-one"));
        assert!(languages().contains(&"x-one".to_owned()));
        assert_eq!(encode("x-one", "ab").unwrap(), vec![1, 1]);
        assert_eq!(encode_to_unicode("x-one", "ab").unwrap(), "⠁⠁");

        assert_eq!(unregister("x-one").unwrap().language(), "x-one");
        assert!(!supports("x-one"));
        assert!(unregister("x-one").is_none());
        assert!(
            encode("x-one", "ab")
                .unwrap_err()
                .contains("no braille plugin is registered")
        );
    }

    #[test]
    fn a_function_is_a_plugin() {
        register_fn("x-fn", |text| Ok(text.chars().map(|_| '⠿').collect())).unwrap();
        assert_eq!(encode_to_unicode("x-fn", "ab").unwrap(), "⠿⠿");
        assert_eq!(unregister("x-fn").unwrap().language(), "x-fn");
        assert!(register_fn("", |_| Ok(String::new())).is_err());
    }

    #[test]
    fn tags_compare_without_regard_to_case() {
        register(fixed("X-Case", '⠂')).unwrap();
        assert!(supports(" x-case "));
        assert_eq!(encode("X-CASE", "a").unwrap(), vec![2]);
        assert!(unregister("x-CASE").is_some());
    }

    #[test]
    fn registering_a_language_again_replaces_its_plugin() {
        register(fixed("x-again", '⠃')).unwrap();
        let replaced = register(fixed("x-again", '⠄')).unwrap().unwrap();
        assert_eq!(replaced.encode(&Request { text: "a" }).unwrap(), "⠃");
        assert_eq!(encode("x-again", "a").unwrap(), vec![4]);
        unregister("x-again");
    }

    #[test]
    fn the_built_in_language_is_the_crate_itself() {
        assert!(supports("ko"));
        assert!(languages().contains(&"ko".to_owned()));
        assert_eq!(encode("KO", "가").unwrap(), crate::encode("가").unwrap());
        assert!(register(fixed("ko", '⠅')).is_err_and(|error| error.contains("built in")));
    }

    #[rstest::rstest]
    #[case::empty("")]
    #[case::blank("  ")]
    #[case::empty_subtag("ja-")]
    #[case::leading_hyphen("-ja")]
    #[case::space_inside("zh Hant")]
    #[case::underscore("zh_Hant")]
    #[case::non_ascii("日本語")]
    fn a_malformed_tag_is_refused(#[case] tag: &'static str) {
        assert!(register(fixed(tag, '⠁')).is_err());
        assert!(encode(tag, "a").is_err());
        assert!(!supports(tag));
        assert!(unregister(tag).is_none());
    }

    #[test]
    fn a_plugin_error_reaches_the_caller() {
        register(fixed("x-error", '⠁')).unwrap();
        assert_eq!(encode("x-error", "").unwrap_err(), "nothing to encode");
        assert!(encode_to_unicode("x-error", "").is_err());
        unregister("x-error");
    }

    #[test]
    fn a_line_break_is_a_cell() {
        register(fixed("x-break", '\n')).unwrap();
        assert_eq!(encode_to_unicode("x-break", "a").unwrap(), "\n");
        assert_eq!(encode("x-break", "a").unwrap(), vec![LINE_BREAK]);
        unregister("x-break");
    }

    #[test]
    fn an_eight_dot_cell_is_unicode_only() {
        register(fixed("x-eight", '⣿')).unwrap();
        assert_eq!(encode_to_unicode("x-eight", "ab").unwrap(), "⣿⣿");
        assert!(encode("x-eight", "a").is_err_and(|error| error.contains("eight-dot")));
        unregister("x-eight");
    }

    #[rstest::rstest]
    #[case::print_letter("x-print", 'a')]
    #[case::ascii_space("x-space", ' ')]
    #[case::before_the_block("x-before", '\u{27FF}')]
    #[case::after_the_block("x-after", '\u{2900}')]
    fn output_outside_the_braille_block_is_refused(
        #[case] language: &'static str,
        #[case] cell: char,
    ) {
        register(fixed(language, cell)).unwrap();
        assert!(
            encode_to_unicode(language, "a")
                .is_err_and(|error| error.contains("not a braille pattern"))
        );
        assert!(encode(language, "a").is_err());
        unregister(language);
    }

    #[test]
    fn a_plugin_may_call_back_into_the_registry() {
        struct Relay;

        impl LanguagePlugin for Relay {
            fn language(&self) -> &str {
                "x-relay"
            }

            fn encode(&self, request: &Request<'_>) -> Result<String, String> {
                register(fixed("x-relay-target", '⠆'))?;
                let cells = encode_to_unicode("x-relay-target", request.text);
                unregister("x-relay-target");
                cells
            }
        }

        register(Arc::new(Relay)).unwrap();
        assert_eq!(encode("x-relay", "abc").unwrap(), vec![6, 6, 6]);
        unregister("x-relay");
    }

    #[test]
    fn the_registry_survives_a_panicking_plugin() {
        struct Panics;

        impl LanguagePlugin for Panics {
            fn language(&self) -> &str {
                "x-panic"
            }

            fn encode(&self, _: &Request<'_>) -> Result<String, String> {
                panic!("plugin bug")
            }
        }

        register(Arc::new(Panics)).unwrap();
        assert!(std::panic::catch_unwind(|| encode("x-panic", "a")).is_err());
        assert!(supports("x-panic"));
        assert!(unregister("x-panic").is_some());
    }
}
