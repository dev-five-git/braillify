//! CMUdict-backed pronunciation provider.
//!
//! Embeds the CMU Pronouncing Dictionary (Simplified BSD, © 1993-2014 Carnegie
//! Mellon University) and exposes ARPABET pronunciations to the §10.6/§10.7
//! classifiers. UEB Grade-2 is base behaviour, so the ~3.5 MB table is compiled
//! into every build.

use std::sync::LazyLock;

use super::{Phoneme, PronunciationProvider, parse_phoneme};

/// CMUdict as `word phones` lines sorted by word, one line per pronunciation, with
/// the variants of a word adjacent in the source order. `build.rs` writes it from
/// `resources/cmudict.dict` (dropping comments and `(2)` variant markers).
static CMUDICT: &str = include_str!(concat!(env!("OUT_DIR"), "/cmudict.sorted"));

/// Where each line of [`CMUDICT`] starts. Finding the line breaks is the only
/// setup the lookup needs, far less than parsing every entry into a map.
static LINE_STARTS: LazyLock<Vec<u32>> = LazyLock::new(|| {
    std::iter::once(0)
        .chain(
            CMUDICT
                .bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(at, _)| at as u32 + 1),
        )
        .filter(|start| (*start as usize) < CMUDICT.len())
        .collect()
});

/// The word and the phones of the line starting at byte `start`.
fn line_at(start: u32) -> (&'static str, &'static str) {
    let rest = &CMUDICT[start as usize..];
    let line = rest.split_once('\n').map_or(rest, |(line, _)| line);
    line.split_once(' ').unwrap_or((line, ""))
}

/// Whether the word of the line starting at byte `start` sorts before `word`,
/// read straight from the text: the line's word ends at its first space.
fn word_before(start: u32, word: &[u8]) -> bool {
    let text = &CMUDICT.as_bytes()[start as usize..];
    for (at, wanted) in word.iter().enumerate() {
        match text.get(at) {
            // The line's word ended first, so it is a prefix of `word`.
            None | Some(b' ') => return true,
            Some(found) if found != wanted => return found < wanted,
            Some(_) => {}
        }
    }
    false
}

/// The recorded pronunciations of `word`, in dictionary order — found by binary
/// search over the sorted lines.
fn variants(word: &str) -> impl Iterator<Item = &'static str> {
    let starts = &*LINE_STARTS;
    let first = starts.partition_point(|start| word_before(*start, word.as_bytes()));
    starts[first..]
        .iter()
        .map(|start| line_at(*start))
        .take_while(move |(found, _)| *found == word)
        .map(|(_, phones)| phones)
}

/// True iff `word` (lowercase) is recorded in CMUdict — a cheap membership test
/// (no phoneme parsing). Used as a free-word oracle for morphological boundary
/// detection: a `micro·film`-style combining-form compound is recognised only when
/// the component after the combining form is itself a recorded word (§10.11).
pub fn is_recorded_word(word: &str) -> bool {
    variants(word).next().is_some()
}

/// How many recorded words end in `ending` with at least `min_head` letters
/// before it — how productive an ending is in the dictionary.
pub fn words_ending_with(ending: &str, min_head: usize) -> usize {
    let mut previous = "";
    LINE_STARTS
        .iter()
        .map(|start| line_at(*start).0)
        .filter(|word| {
            let new = *word != previous;
            previous = word;
            new && word.len() >= ending.len() + min_head && word.ends_with(ending)
        })
        .count()
}

/// Whether CMUdict records `lower` (a lowercase letter sequence) with at least
/// one pronunciation that is *not* the concatenated letter names — i.e. the
/// dictionary knows it as a word (`gist`, `zero`), not merely as an initialism
/// (`cc`). A variant longer than two phonemes per letter is an expansion
/// (`tv` → *television*), not a reading of the letters, and does not count.
/// Used by §10.12.1 to accept a short all-capitals token as a word-read acronym.
pub fn has_word_pronunciation(lower: &[char]) -> bool {
    if lower.is_empty() || !lower.iter().all(|ch| ch.is_ascii_lowercase()) {
        return false;
    }
    let expected: Vec<&str> = lower
        .iter()
        .flat_map(|letter| LETTER_PHONES[*letter as usize - 'a' as usize])
        .copied()
        .collect();
    let key: String = lower.iter().collect();
    variants(&key).any(|variant| {
        let phones: Vec<&str> = variant
            .split_whitespace()
            .map(|phone| phone.trim_end_matches(['0', '1', '2']))
            .collect();
        phones.len() <= lower.len() * 2 && phones != expected
    })
}

/// ARPABET names of the letters `A`–`Z`, indexed by letter offset.
const LETTER_PHONES: &[&[&str]; 26] = &[
    &["EY"],
    &["B", "IY"],
    &["S", "IY"],
    &["D", "IY"],
    &["IY"],
    &["EH", "F"],
    &["JH", "IY"],
    &["EY", "CH"],
    &["AY"],
    &["JH", "EY"],
    &["K", "EY"],
    &["EH", "L"],
    &["EH", "M"],
    &["EH", "N"],
    &["OW"],
    &["P", "IY"],
    &["K", "Y", "UW"],
    &["AA", "R"],
    &["EH", "S"],
    &["T", "IY"],
    &["Y", "UW"],
    &["V", "IY"],
    &["D", "AH", "B", "AH", "L", "Y", "UW"],
    &["EH", "K", "S"],
    &["W", "AY"],
    &["Z", "IY"],
];

/// Whether CMUdict supplies sufficiently specific evidence that an uppercase
/// abbreviation is pronounced as letter names.
///
/// UEB §10.12.1 suppresses contractions when an abbreviation is pronounced as
/// letters.  Case-folded dictionary headwords alone cannot establish that
/// (`LED` otherwise collides with lexical *led*), so compare a pronunciation
/// variant against the concatenated ARPABET names of the printed capitals. An
/// For three or more letters, every recorded pronunciation must be the exact
/// letter-name sequence; this keeps word-pronounced acronyms such as `ASEAN`
/// on UEB's contract-when-uncertain fallback when the dictionary records both
/// readings.  For a two-capital abbreviation, an exact two-letter reading is
/// already specific evidence for the printed abbreviation even when the same
/// case-folded headword also has a one-word homograph (`AI` versus *ai*).
/// Unknown abbreviations and longer mixed-pronunciation entries return false.
pub fn has_unambiguous_letter_name_pronunciation(chars: &[char]) -> bool {
    if chars.len() < 2 || !chars.iter().all(|ch| ch.is_ascii_uppercase()) {
        return false;
    }

    let expected: Vec<&str> = chars
        .iter()
        // The guard above proves every character is in `A..=Z`.
        .flat_map(|letter| LETTER_PHONES[*letter as usize - 'A' as usize])
        .copied()
        .collect();
    let key: String = chars.iter().map(|ch| ch.to_ascii_lowercase()).collect();
    let variants: Vec<&str> = variants(&key).collect();
    let is_letter_name_variant = |variant: &&str| {
        variant
            .split_whitespace()
            .map(|phone| phone.trim_end_matches(['0', '1', '2']))
            .eq(expected.iter().copied())
    };
    !variants.is_empty()
        && (variants.iter().all(is_letter_name_variant)
            || (chars.len() == 2 && variants.iter().any(is_letter_name_variant)))
}

/// Looks up ARPABET pronunciations from the embedded CMUdict.
pub struct CmuDictProvider;

impl CmuDictProvider {
    /// Construct the provider (the dictionary needs no setup).
    pub fn new() -> Self {
        Self
    }
}

impl Default for CmuDictProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl PronunciationProvider for CmuDictProvider {
    fn pronunciations(&self, word: &str) -> Vec<Vec<Phoneme>> {
        variants(word)
            .map(|s| s.split_whitespace().map(parse_phoneme).collect())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The embedded dictionary returns the known ARPABET for common words, with
    /// stress markers intact (the classifier depends on first-vowel stress).
    #[test]
    fn looks_up_known_word_with_stress() {
        let prons = CmuDictProvider::new().pronunciations("become");
        assert!(!prons.is_empty(), "become should be in cmudict");
        let first = &prons[0];
        assert_eq!(first[0], parse_phoneme("B"));
        // become = B IH0 K AH1 M — first vowel is unstressed IH0.
        let first_vowel = first.iter().find(|p| p.is_vowel()).unwrap();
        assert_eq!(first_vowel.stress, Some(0));
    }

    #[rstest::rstest]
    #[case::productive_ending("genic", 2)]
    #[case::no_such_ending("zzzq", 0)]
    fn counts_words_by_ending(#[case] ending: &str, #[case] at_least: usize) {
        let count = words_ending_with(ending, 3);
        assert!(
            count >= at_least && (at_least > 0 || count == 0),
            "{ending}: {count}"
        );
    }

    #[test]
    fn unknown_word_yields_empty() {
        assert!(CmuDictProvider::new().pronunciations("zzqxwv").is_empty());
    }

    /// Variant headwords (`word(2)`) collapse onto the base key.
    #[test]
    fn variants_share_one_key() {
        // "aalborg" has a `(2)` variant in cmudict → at least two pronunciations.
        let prons = CmuDictProvider::new().pronunciations("aalborg");
        assert!(prons.len() >= 2, "expected variant pronunciations");
    }

    #[test]
    fn default_provider_matches_new_provider() {
        // Exercise the `Default` impl (delegates to `new`) via the trait method so
        // clippy's unit-struct lint stays happy.
        let default_provider: CmuDictProvider = Default::default();

        assert_eq!(
            default_provider.pronunciations("become"),
            CmuDictProvider::new().pronunciations("become")
        );
    }

    /// The sorted text keeps every variant of a word together and in source
    /// order, including words the source file lists out of order.
    #[rstest::rstest]
    #[case::variants_in_source_order("aalborg", &["AO1 L B AO0 R G", "AA1 L B AO0 R G"])]
    #[case::source_out_of_order_first("sepulveda", &["S EY0 P UW0 L V EY1 D AH0"])]
    #[case::source_out_of_order_second("stilted", &["S T IH1 L T IH0 D"])]
    #[case::first_entry("'bout", &["B AW1 T"])]
    #[case::unknown("zzqxwv", &[])]
    #[case::empty("", &[])]
    fn finds_every_variant(#[case] word: &str, #[case] expected: &[&str]) {
        assert_eq!(variants(word).collect::<Vec<_>>(), expected);
    }

    #[test]
    fn the_embedded_text_is_sorted() {
        let words: Vec<&str> = CMUDICT
            .lines()
            .map(|line| line.split(' ').next().unwrap())
            .collect();
        assert!(
            words
                .windows(2)
                .all(|pair| pair[0].as_bytes() <= pair[1].as_bytes())
        );
        assert!(!CMUDICT.contains('#') && !CMUDICT.contains('\r'));
    }

    #[rstest::rstest]
    #[case::ged_is_ambiguous("GED", false)]
    #[case::ai_two_letter_abbreviation("AI", true)]
    #[case::cc_two_letter_abbreviation("CC", true)]
    #[case::asean_mixed_pronunciation("ASEAN", false)]
    #[case::ofc_initialism("OFC", true)]
    #[case::lexical_led_only("LED", false)]
    #[case::unknown_mou("MOU", false)]
    #[case::lowercase_is_not_capitals("ged", false)]
    fn detects_unambiguous_letter_name_pronunciations(#[case] text: &str, #[case] expected: bool) {
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(has_unambiguous_letter_name_pronunciation(&chars), expected);
    }

    #[rstest::rstest]
    #[case::dictionary_word("gist", true)]
    #[case::letter_names_only("cc", false)]
    #[case::expansion_variant_tv("tv", false)]
    #[case::unknown("mou", false)]
    #[case::uppercase_is_not_a_key("GIST", false)]
    fn detects_word_pronunciations(#[case] text: &str, #[case] expected: bool) {
        let chars: Vec<char> = text.chars().collect();
        assert_eq!(has_word_pronunciation(&chars), expected);
    }
}
