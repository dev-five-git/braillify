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
//!     fn encode(&self, request: &Request<'_>) -> Result<Vec<u8>, String> {
//!         Ok(request.text.chars().map(|_| 0b111111).collect())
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

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// The tag of the language this crate implements itself. [`encode`] sends it
/// to [`crate::encode`], and no plugin can be registered under it.
pub const BUILT_IN_LANGUAGE: &str = "ko";

/// The cell value that stands for a line break in an encoded text (see
/// [`crate::encode`]); every other cell is a six-dot pattern, `0..=63`.
const LINE_BREAK: u8 = 255;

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

    /// Writes the text of `request` in braille.
    ///
    /// Each cell is a six-dot pattern with dot 1 in the lowest bit (`0..=63`),
    /// or 255 for a line break — the cells [`crate::encode`] returns.
    fn encode(&self, request: &Request<'_>) -> Result<Vec<u8>, String>;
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

/// Writes `text` in the braille of `language`.
///
/// [`BUILT_IN_LANGUAGE`] is [`crate::encode`]; any other language needs a
/// registered plugin.
pub fn encode(language: &str, text: &str) -> Result<Vec<u8>, String> {
    let tag = normalize_tag(language)?;
    if tag == BUILT_IN_LANGUAGE {
        return crate::encode(text);
    }
    let plugin = read_registry(|plugins| plugins.get(&tag).cloned())
        .ok_or_else(|| format!("no braille plugin is registered for language {tag:?}"))?;
    let cells = plugin.encode(&Request { text })?;
    match cells
        .iter()
        .find(|cell| **cell > 63 && **cell != LINE_BREAK)
    {
        Some(cell) => Err(format!(
            "the {tag:?} plugin returned {cell}, which is not a six-dot cell"
        )),
        None => Ok(cells),
    }
}

/// [`encode`], as Unicode braille patterns (U+2800–U+283F) and line breaks.
pub fn encode_to_unicode(language: &str, text: &str) -> Result<String, String> {
    Ok(encode(language, text)?
        .into_iter()
        .map(crate::unicode::encode_unicode)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes every character as the cell given at construction. Each test
    /// registers its own language, because the registry is shared by the
    /// whole test process.
    struct Fixed {
        language: &'static str,
        cell: u8,
    }

    impl LanguagePlugin for Fixed {
        fn language(&self) -> &str {
            self.language
        }

        fn encode(&self, request: &Request<'_>) -> Result<Vec<u8>, String> {
            if request.text.is_empty() {
                return Err("nothing to encode".to_owned());
            }
            Ok(request.text.chars().map(|_| self.cell).collect())
        }
    }

    fn fixed(language: &'static str, cell: u8) -> Arc<dyn LanguagePlugin> {
        Arc::new(Fixed { language, cell })
    }

    #[test]
    fn a_registered_plugin_encodes_its_language() {
        assert!(register(fixed("x-one", 1)).unwrap().is_none());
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
    fn tags_compare_without_regard_to_case() {
        register(fixed("X-Case", 2)).unwrap();
        assert!(supports(" x-case "));
        assert_eq!(encode("X-CASE", "a").unwrap(), vec![2]);
        assert!(unregister("x-CASE").is_some());
    }

    #[test]
    fn registering_a_language_again_replaces_its_plugin() {
        register(fixed("x-again", 3)).unwrap();
        let replaced = register(fixed("x-again", 4)).unwrap().unwrap();
        assert_eq!(replaced.encode(&Request { text: "a" }).unwrap(), vec![3]);
        assert_eq!(encode("x-again", "a").unwrap(), vec![4]);
        unregister("x-again");
    }

    #[test]
    fn the_built_in_language_is_the_crate_itself() {
        assert!(supports("ko"));
        assert!(languages().contains(&"ko".to_owned()));
        assert_eq!(encode("KO", "가").unwrap(), crate::encode("가").unwrap());
        assert!(register(fixed("ko", 5)).is_err_and(|error| error.contains("built in")));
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
        assert!(register(fixed(tag, 1)).is_err());
        assert!(encode(tag, "a").is_err());
        assert!(!supports(tag));
        assert!(unregister(tag).is_none());
    }

    #[test]
    fn a_plugin_error_reaches_the_caller() {
        register(fixed("x-error", 1)).unwrap();
        assert_eq!(encode("x-error", "").unwrap_err(), "nothing to encode");
        assert!(encode_to_unicode("x-error", "").is_err());
        unregister("x-error");
    }

    #[test]
    fn a_line_break_is_a_cell_but_other_large_values_are_not() {
        register(fixed("x-break", LINE_BREAK)).unwrap();
        assert_eq!(encode_to_unicode("x-break", "a").unwrap(), "\n");
        unregister("x-break");

        register(fixed("x-eight", 64)).unwrap();
        assert!(
            encode("x-eight", "a")
                .unwrap_err()
                .contains("not a six-dot cell")
        );
        unregister("x-eight");
    }

    #[test]
    fn a_plugin_may_call_back_into_the_registry() {
        struct Relay;

        impl LanguagePlugin for Relay {
            fn language(&self) -> &str {
                "x-relay"
            }

            fn encode(&self, request: &Request<'_>) -> Result<Vec<u8>, String> {
                register(fixed("x-relay-target", 6))?;
                let cells = encode("x-relay-target", request.text);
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

            fn encode(&self, _: &Request<'_>) -> Result<Vec<u8>, String> {
                panic!("plugin bug")
            }
        }

        register(Arc::new(Panics)).unwrap();
        assert!(std::panic::catch_unwind(|| encode("x-panic", "a")).is_err());
        assert!(supports("x-panic"));
        assert!(unregister("x-panic").is_some());
    }
}
