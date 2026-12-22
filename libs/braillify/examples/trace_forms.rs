//! xlsx pipeline: read `{"inputs":[...]}` and write, per input, the braille and
//! the articles that produced its cells.
//!
//! cargo run --release -p braillify --example trace_forms -- <forms.json> <rules.json>
use std::collections::BTreeMap;

use braillify::{RuleKind, TracePath};

fn engine(kind: Option<RuleKind>) -> &'static str {
    match kind {
        Some(RuleKind::Korean) => "국어",
        Some(RuleKind::Token) => "토큰",
        Some(RuleKind::Math) => "수학",
        Some(RuleKind::Jamo) => "자모",
        Some(RuleKind::EnglishUeb) => "영어",
        Some(RuleKind::Emitter) => "구조",
        None => "미상",
    }
}

fn path(path: TracePath) -> &'static str {
    match path {
        TracePath::KoreanRules => "국어",
        TracePath::EnglishUeb => "영어",
        TracePath::MathExpression => "수학",
    }
}

fn article_label(kind: Option<RuleKind>, section: &str) -> String {
    if kind == Some(RuleKind::EnglishUeb) {
        return format!("§{section}");
    }
    section
        .split(", ")
        .map(|part| format!("제{part}항"))
        .collect::<Vec<_>>()
        .join("·")
}

fn main() {
    let mut args = std::env::args().skip(1);
    let input = args.next().expect("forms.json path");
    let output = args.next().expect("rules.json path");
    let forms: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(input).expect("read forms")).expect("json");
    let mut rows = Vec::new();
    for text in forms["inputs"].as_array().expect("inputs array") {
        let text = text.as_str().unwrap_or_default();
        let row = match braillify::encode_with_trace(text) {
            Ok((cells, trace)) => {
                let braille: String = cells
                    .iter()
                    .map(|c| char::from_u32(0x2800 + u32::from(*c)).unwrap_or('\n'))
                    .collect();
                let mut order: Vec<String> = Vec::new();
                let mut counts: BTreeMap<String, usize> = BTreeMap::new();
                for event in trace.events() {
                    if event.output.is_empty() {
                        continue;
                    }
                    let kind = event.rule.kind();
                    let label = match event.rule.meta() {
                        Some(meta) => format!(
                            "{} {}({})",
                            article_label(kind, meta.section),
                            meta.name,
                            engine(kind)
                        ),
                        None => format!("미상({})", engine(kind)),
                    };
                    if !counts.contains_key(&label) {
                        order.push(label.clone());
                    }
                    *counts.entry(label).or_default() += 1;
                }
                let rules: Vec<String> = order
                    .iter()
                    .map(|label| format!("{label} ×{}", counts[label]))
                    .collect();
                serde_json::json!({
                    "braille": braille,
                    "cells": trace.output_len(),
                    "attributed": trace.attributed_cells(),
                    "path": path(trace.path()),
                    "rules": rules,
                })
            }
            Err(error) => serde_json::json!({ "error": error }),
        };
        rows.push(row);
    }
    std::fs::write(output, serde_json::json!({ "rows": rows }).to_string()).expect("write rules");
}
