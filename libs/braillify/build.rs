#[cfg(windows)]
use embed_manifest::{embed_manifest, new_manifest};

fn main() {
    // Declare `tarpaulin_include` and `tarpaulin` as known cfg names so
    // `#[cfg(not(tarpaulin_include))]` (used to exclude interactive-only code from
    // coverage) and `#[cfg_attr(tarpaulin, inline(never))]` (used to prevent the
    // inliner from collapsing coverage attribution) do not trip `unexpected_cfgs`.
    println!("cargo::rustc-check-cfg=cfg(tarpaulin_include)");
    println!("cargo::rustc-check-cfg=cfg(tarpaulin)");
    println!("cargo::rerun-if-changed=build.rs");

    write_sorted_cmudict();

    // wasm 타겟으로 빌드할 때는 build.rs를 건너뜀
    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.contains("wasm32") {
        #[cfg(windows)]
        {
            embed_manifest(new_manifest("Braillify.Braillify"))
                .expect("unable to embed manifest file");
        }
    }
}

/// Write CMUdict as `word phones` lines sorted by word, so the library can look a
/// word up by binary search over the embedded text instead of building an index
/// of 135,000 entries at its first English word.
///
/// A `# comment` is dropped, a `(2)` variant marker is removed so that every
/// variant of a word sits under the same word, and the sort is stable so the
/// variants keep the order of the source file.
fn write_sorted_cmudict() {
    const SOURCE: &str = "resources/cmudict.dict";
    println!("cargo::rerun-if-changed={SOURCE}");
    let raw = std::fs::read_to_string(SOURCE).expect("read CMUdict");
    let mut entries: Vec<(&str, &str)> = raw
        .lines()
        .filter_map(|line| {
            let line = line.split('#').next().unwrap_or(line).trim();
            let (head, phones) = line.split_once(' ')?;
            let word = head.split_once('(').map_or(head, |(word, _)| word);
            let phones = phones.trim();
            (!word.is_empty() && !phones.is_empty()).then_some((word, phones))
        })
        .collect();
    entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut sorted = String::with_capacity(raw.len());
    for (word, phones) in entries {
        sorted.push_str(word);
        sorted.push(' ');
        sorted.push_str(phones);
        sorted.push('\n');
    }
    let out =
        std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("cmudict.sorted");
    std::fs::write(out, sorted).expect("write sorted CMUdict");
}
