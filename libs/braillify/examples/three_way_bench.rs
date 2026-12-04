//! braillify · 점자세상 · 점사랑 3종 비교 벤치마크.
//!
//! 규정 fixture(`test_cases/{korean,math,english,science}`)와 NIKL 병렬 말뭉치
//! (`test_cases/*_corpus`, 467,121문장) 의 **모든** entry 를 같은 기준으로 잰다.
//!
//! - 정답: entry 의 `unicode` (복수 정답이면 `alternatives` 중 하나).
//! - braillify: 지금 빌드한 인코더로 그 자리에서 점역한다. fixture 의 `context`
//!   (`strip_prefix:` 포함) 는 `test_by_testcase` 와 똑같이 따른다.
//! - 점자세상·점사랑: entry 의 `world`·`jeomsarang` (수집해 둔 원본). 빈 결과는
//!   점역하지 못한 것이므로 불일치로 센다.
//! - 경쟁 점역기는 한글 모드만 제공하므로, 영문자로 시작/끝나는 입력의 외곽
//!   로마자표(⠴)/종료표(⠲) 는 세 결과와 정답 모두에서 똑같이 떼고 비교한다.
//!   경쟁 결과의 ASCII 공백은 점자 빈칸(⠀)으로 맞춘다.
//! - fixture 의 LaTeX 변형은 경쟁 점역기가 LaTeX 를 읽지 못하므로 따로 센다.
//!
//! Usage (release 권장, 약 2분):
//!   cargo run --release -p braillify --example three_way_bench
//!
//! 결과: `bench/THREE_WAY_BENCH.md`, 표준 출력 요약.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;

const FIXTURE_GROUPS: [&str; 4] = ["korean", "math", "english", "science"];

#[derive(Default, Clone, Copy)]
struct Counts {
    entries: usize,
    latex: usize,
    measured: usize,
    braillify: usize,
    world: usize,
    love: usize,
    world_empty: usize,
    love_empty: usize,
    braillify_only: usize,
    world_only: usize,
    love_only: usize,
    all_three: usize,
    none: usize,
}

impl Counts {
    fn merge(&mut self, other: &Counts) {
        self.entries += other.entries;
        self.latex += other.latex;
        self.measured += other.measured;
        self.braillify += other.braillify;
        self.world += other.world;
        self.love += other.love;
        self.world_empty += other.world_empty;
        self.love_empty += other.love_empty;
        self.braillify_only += other.braillify_only;
        self.world_only += other.world_only;
        self.love_only += other.love_only;
        self.all_three += other.all_three;
        self.none += other.none;
    }
}

/// 영문자로 시작/끝나는 입력의 외곽 로마자표/종료표를 뗀다.
fn strip_outer(value: &str, input: &str) -> String {
    let mut out = value;
    if input.starts_with(|c: char| c.is_ascii_alphabetic()) {
        out = out.strip_prefix('⠴').unwrap_or(out);
    }
    if input.ends_with(|c: char| c.is_ascii_alphabetic()) {
        out = out.strip_suffix('⠲').unwrap_or(out);
    }
    out.to_string()
}

fn answers(record: &serde_json::Value) -> Vec<&str> {
    if let Some(alternatives) = record["alternatives"].as_array() {
        return alternatives
            .iter()
            .filter_map(|a| a["unicode"].as_str())
            .filter(|u| !u.is_empty())
            .collect();
    }
    record["unicode"]
        .as_str()
        .filter(|u| !u.is_empty())
        .into_iter()
        .collect()
}

/// `test_by_testcase` 와 같은 방식으로 fixture 의 `context` 를 따른다.
fn encode(input: &str, context: &str) -> String {
    let result = match context.strip_prefix("strip_prefix:") {
        Some(prefix) => braillify::encode_to_unicode(input.strip_prefix(prefix).unwrap_or(input)),
        None if context.is_empty() => braillify::encode_to_unicode(input),
        None => braillify::encode_to_unicode_in_context(input, context),
    };
    result.unwrap_or_default()
}

fn measure(path: &Path) -> Counts {
    let content = fs::read_to_string(path).unwrap();
    let records: Vec<serde_json::Value> = serde_json::from_str(&content).unwrap();
    let mut c = Counts::default();
    for record in &records {
        let input = record["input"].as_str().unwrap_or("");
        let answers = answers(record);
        if input.is_empty() || answers.is_empty() {
            continue;
        }
        c.entries += 1;
        if record["note"].as_str() == Some("LaTeX") {
            c.latex += 1;
            continue;
        }
        c.measured += 1;

        let answers: Vec<String> = answers.iter().map(|a| strip_outer(a, input)).collect();
        let matches = |value: &str| answers.contains(&strip_outer(value, input));
        let competitor = |field: &str| {
            record[field]
                .as_str()
                .unwrap_or("")
                .replace(' ', "\u{2800}")
        };

        let context = record["context"].as_str().unwrap_or("");
        let b_ok = matches(&encode(input, context));
        let world = competitor("world");
        let love = competitor("jeomsarang");
        let w_ok = !world.is_empty() && matches(&world);
        let l_ok = !love.is_empty() && matches(&love);

        c.world_empty += usize::from(world.is_empty());
        c.love_empty += usize::from(love.is_empty());
        c.braillify += usize::from(b_ok);
        c.world += usize::from(w_ok);
        c.love += usize::from(l_ok);
        match (b_ok, w_ok, l_ok) {
            (true, true, true) => c.all_three += 1,
            (true, false, false) => c.braillify_only += 1,
            (false, true, false) => c.world_only += 1,
            (false, false, true) => c.love_only += 1,
            (false, false, false) => c.none += 1,
            _ => {}
        }
    }
    c
}

fn measure_dir(dir: &Path) -> Counts {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    let shared = Mutex::new(Counts::default());
    thread::scope(|scope| {
        for path in &paths {
            let shared = &shared;
            scope.spawn(move || {
                let c = measure(path);
                shared.lock().unwrap().merge(&c);
            });
        }
    });
    shared.into_inner().unwrap()
}

fn pct(part: usize, whole: usize) -> String {
    if whole == 0 {
        return "-".to_string();
    }
    format!("{:.2}%", part as f64 / whole as f64 * 100.0)
}

fn accuracy_row(out: &mut String, name: &str, c: &Counts) {
    writeln!(
        out,
        "| {name} | {} | **{}** | {} | {} |",
        c.measured,
        pct(c.braillify, c.measured),
        pct(c.world, c.measured),
        pct(c.love, c.measured),
    )
    .unwrap();
}

fn accuracy_table(out: &mut String, rows: &[(String, Counts)]) {
    out.push_str("| 구분 | 측정 | braillify | 점자세상 | 점사랑 |\n|---|---:|---:|---:|---:|\n");
    for (name, c) in rows {
        accuracy_row(out, name, c);
    }
    out.push('\n');
}

fn detail_table(out: &mut String, rows: &[(String, Counts)]) {
    out.push_str(
        "| 구분 | 측정 | braillify 일치 | 점자세상 일치 | 점사랑 일치 | 점자세상 빈 결과 | 점사랑 빈 결과 | LaTeX 제외 |\n\
         |---|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    for (name, c) in rows {
        writeln!(
            out,
            "| {name} | {} | {} | {} | {} | {} | {} | {} |",
            c.measured, c.braillify, c.world, c.love, c.world_empty, c.love_empty, c.latex
        )
        .unwrap();
    }
    out.push('\n');
}

fn cross_table(out: &mut String, rows: &[(String, Counts)]) {
    out.push_str(
        "| 구분 | 셋 다 일치 | braillify 만 | 점자세상 만 | 점사랑 만 | 셋 다 불일치 |\n\
         |---|---:|---:|---:|---:|---:|\n",
    );
    for (name, c) in rows {
        writeln!(
            out,
            "| {name} | {} | {} | {} | {} | {} |",
            c.all_three, c.braillify_only, c.world_only, c.love_only, c.none
        )
        .unwrap();
    }
    out.push('\n');
}

fn main() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("../../test_cases");

    let fixtures: Vec<(String, Counts)> = FIXTURE_GROUPS
        .iter()
        .map(|name| (format!("{name}/"), measure_dir(&root.join(name))))
        .collect();

    let mut years: Vec<PathBuf> = fs::read_dir(&root)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.ends_with("_corpus"))
        })
        .collect();
    years.sort();
    let corpus: Vec<(String, Counts)> = years
        .iter()
        .map(|dir| {
            let name = dir.file_name().unwrap().to_string_lossy();
            (
                name.trim_end_matches("_corpus").to_string(),
                measure_dir(dir),
            )
        })
        .collect();

    let total = |rows: &[(String, Counts)]| {
        let mut sum = Counts::default();
        for (_, c) in rows {
            sum.merge(c);
        }
        sum
    };
    let fixture_total = total(&fixtures);
    let corpus_total = total(&corpus);
    let mut grand = fixture_total;
    grand.merge(&corpus_total);

    let mut out = String::new();
    out.push_str("# braillify · 점자세상 · 점사랑 3종 비교 벤치마크\n\n");
    out.push_str(
        "> `cargo run --release -p braillify --example three_way_bench` 가 생성한다. 손으로 고치지 않는다.\n\n",
    );
    out.push_str("- 대상: 규정 fixture 전부 + NIKL 병렬 말뭉치 전부 (entry 단위 완전 일치)\n");
    out.push_str("- 정답: entry 의 `unicode` (복수 정답이면 `alternatives` 중 하나)\n");
    out.push_str("- braillify: 측정 시점의 인코더로 직접 점역. `limitation` 항목도 그대로 센다\n");
    out.push_str(
        "- 점자세상·점사랑: 수집해 둔 `world`·`jeomsarang`. 빈 결과(점역 불가·입력 거부·크래시)는 불일치\n",
    );
    out.push_str(
        "- 경쟁 점역기는 한글 모드만 있으므로, 영문자로 시작/끝나는 입력의 외곽 ⠴/⠲ 는 세 결과·정답 모두에서 똑같이 뗀다\n",
    );
    out.push_str("- fixture 의 LaTeX 변형은 경쟁 점역기가 읽지 못하므로 측정에서 뺀다\n\n");

    out.push_str("## 전체 요약\n\n");
    accuracy_table(
        &mut out,
        &[
            ("규정 fixture".to_string(), fixture_total),
            ("NIKL 말뭉치".to_string(), corpus_total),
            ("**전체**".to_string(), grand),
        ],
    );

    out.push_str("## 규정 fixture\n\n");
    let mut rows = fixtures.clone();
    rows.push(("합계".to_string(), fixture_total));
    accuracy_table(&mut out, &rows);
    detail_table(&mut out, &rows);
    cross_table(&mut out, &rows);

    out.push_str("## NIKL 병렬 말뭉치 (판본별)\n\n");
    let mut rows = corpus.clone();
    rows.push(("합계".to_string(), corpus_total));
    accuracy_table(&mut out, &rows);
    detail_table(&mut out, &rows);
    cross_table(&mut out, &rows);

    let report = manifest.join("../../bench/THREE_WAY_BENCH.md");
    fs::write(&report, &out).unwrap();
    println!(
        "fixture   braillify {}  world {}  jeomsarang {}  ({} measured)",
        pct(fixture_total.braillify, fixture_total.measured),
        pct(fixture_total.world, fixture_total.measured),
        pct(fixture_total.love, fixture_total.measured),
        fixture_total.measured
    );
    println!(
        "corpus    braillify {}  world {}  jeomsarang {}  ({} measured)",
        pct(corpus_total.braillify, corpus_total.measured),
        pct(corpus_total.world, corpus_total.measured),
        pct(corpus_total.love, corpus_total.measured),
        corpus_total.measured
    );
    println!("report    {}", report.display());
}
