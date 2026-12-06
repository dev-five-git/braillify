//! A table with column headings, laid out by *Braille Formats: Principles of
//! Print-to-Braille Transcription 2016* §11 (국립국어원 번역 「점자 형식: 점역의
//! 원칙」), which UEB §16.1 leaves table layout to.
//!
//! Print gives the table as rows: heading rows, each closed by a row of column
//! separator lines (`──`), then the data rows. Braille does not copy the print
//! cells. Every column is as wide as its widest heading or entry (§11.2.5c),
//! columns stand two blank cells apart (§11.2.5b), headings and entries are
//! left-aligned in their column (§11.4.1c, §11.6.1c), and each separator runs
//! the full width of the column or column group it closes (§11.4.2b, §11.4.3a/c).

use super::SPACE;
use crate::unicode::decode_unicode;

const NEWLINE: u8 = 255;

/// §11.2.5b: two blank cells between columns.
const COLUMN_GAP: usize = 2;

/// A run of non-blank print characters: its first print column and its text.
struct Field {
    at: usize,
    text: String,
}

/// Print columns `start..end` of one separator line.
#[derive(Clone, Copy)]
struct Segment {
    start: usize,
    end: usize,
}

enum Row {
    Text(Vec<Field>),
    Rule(Vec<Segment>),
}

impl Row {
    fn as_text(&self) -> Option<&[Field]> {
        match self {
            Row::Text(fields) => Some(fields),
            Row::Rule(_) => None,
        }
    }

    fn as_rule(&self) -> Option<&[Segment]> {
        match self {
            Row::Rule(segments) => Some(segments),
            Row::Text(_) => None,
        }
    }
}

fn is_rule_char(c: char) -> bool {
    c == '─'
}

/// Fields of a text row: runs separated by two or more blanks, so that a
/// heading of several words (`At. #`) stays one entry.
fn fields(row: &[char]) -> Vec<Field> {
    let mut out: Vec<Field> = Vec::new();
    let mut at = 0;
    while at < row.len() {
        if row[at] == ' ' {
            at += 1;
            continue;
        }
        let start = at;
        while at < row.len() && !(row[at] == ' ' && row.get(at + 1).is_none_or(|c| *c == ' ')) {
            at += 1;
        }
        out.push(Field {
            at: start,
            text: row[start..at].iter().collect(),
        });
    }
    out
}

fn segments(row: &[char]) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < row.len() {
        if is_rule_char(row[at]) {
            let start = at;
            while at < row.len() && is_rule_char(row[at]) {
                at += 1;
            }
            out.push(Segment { start, end: at });
        } else {
            at += 1;
        }
    }
    out
}

fn classify(row: &[char]) -> Option<Row> {
    if row.iter().any(|c| is_rule_char(*c)) {
        return row
            .iter()
            .all(|c| *c == ' ' || is_rule_char(*c))
            .then(|| Row::Rule(segments(row)));
    }
    row.iter()
        .all(|c| c.is_ascii_graphic() || *c == ' ')
        .then(|| Row::Text(fields(row)))
}

/// The segment of `segments` whose print span holds `at`: from its own start up
/// to the next segment's start. `None` before the first segment.
fn segment_holding(segments: &[Segment], at: usize) -> Option<usize> {
    segments.iter().rposition(|segment| segment.start <= at)
}

/// A table with column headings (Formats §11.4): heading rows each closed by a
/// separator row, then data rows, the last separator splitting the table into
/// two or more columns. `None` for anything else.
pub(super) fn encode_table(text: &str) -> Option<Vec<u8>> {
    if !text.contains('\n') {
        return None;
    }
    let rows: Vec<Row> = text
        .split('\n')
        .map(|row| classify(&row.trim_end().chars().collect::<Vec<_>>()))
        .collect::<Option<_>>()?;
    let last_rule = rows.iter().rposition(|row| row.as_rule().is_some())?;
    // Heading rows alternate with their separators: every separator follows a
    // heading row, and the table opens with a heading.
    if rows.first().and_then(Row::as_text).is_none()
        || rows
            .windows(2)
            .any(|pair| matches!((&pair[0], &pair[1]), (Row::Rule(_), Row::Rule(_))))
    {
        return None;
    }
    let leaves = rows[last_rule].as_rule()?.to_vec();
    let data = &rows[last_rule + 1..];
    if leaves.len() < 2
        || data.is_empty()
        || data
            .iter()
            .any(|row| row.as_text().is_none_or(|fields| fields.len() < 2))
    {
        return None;
    }

    // Leaf columns: the row-heading column (index 0) and one per final segment.
    let leaf_of = |at: usize| segment_holding(&leaves, at).map_or(0, |k| k + 1);
    let encode = |field: &Field| super::super::encode_forced(&field.text);
    let mut widths = vec![0usize; leaves.len() + 1];
    let heading_rows = &rows[..last_rule];
    // Data rows are all text rows, and so is the row the last separator closes.
    let leaf_heading = heading_rows.last().and_then(Row::as_text);
    for row_fields in data.iter().filter_map(Row::as_text).chain(leaf_heading) {
        for field in row_fields {
            let column = leaf_of(field.at);
            widths[column] = widths[column].max(encode(field)?.len());
        }
    }

    // Each separator above the last one groups leaf columns (§11.4.3a): a group
    // covers the leaves whose separators start inside its own. The group's
    // separator spans from its first leaf to its last, or the group heading if
    // that is wider — the last leaf then widens to keep the columns apart.
    let mut groups_per_rule: Vec<Vec<(usize, usize)>> = Vec::new();
    for (index, row) in heading_rows.iter().enumerate() {
        let Row::Rule(upper) = row else {
            continue;
        };
        let mut groups = Vec::new();
        for segment in upper {
            let covered: Vec<usize> = leaves
                .iter()
                .enumerate()
                .filter(|(_, leaf)| leaf.start >= segment.start && leaf.start < segment.end)
                .map(|(k, _)| k + 1)
                .collect();
            let (&first, &last) = (covered.first()?, covered.last()?);
            groups.push((first, last));
        }
        if let Some(Row::Text(headings)) = index.checked_sub(1).map(|i| &heading_rows[i]) {
            for field in headings {
                let k = segment_holding(upper, field.at)?;
                let (first, last) = groups[k];
                let span: usize =
                    widths[first..=last].iter().sum::<usize>() + COLUMN_GAP * (last - first);
                let width = encode(field)?.len();
                if width > span {
                    widths[last] += width - span;
                }
            }
        }
        groups_per_rule.push(groups);
    }

    // §11.2.5a/§11.4.1a: the first column starts at the margin; an absent
    // row-heading column takes no room.
    let mut starts = vec![0usize; widths.len()];
    let mut next = 0;
    for column in 0..widths.len() {
        if column == 0 && widths[0] == 0 {
            continue;
        }
        starts[column] = next;
        next += widths[column] + COLUMN_GAP;
    }
    let group_extent = |(first, last): (usize, usize)| {
        (starts[first], starts[last] + widths[last] - starts[first])
    };

    let mut out = Vec::new();
    let mut rule_index = 0;
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            out.push(NEWLINE);
        }
        // What each field or separator of this row sits over: a group of the
        // separator below it, or a leaf column.
        let groups_below = rows[index..]
            .iter()
            .position(|row| matches!(row, Row::Rule(_)))
            .map(|offset| index + offset)
            .filter(|&rule| rule < last_rule);
        let mut placed: Vec<(usize, Vec<u8>)> = Vec::new();
        match row {
            Row::Text(row_fields) => {
                for field in row_fields {
                    let start = match groups_below {
                        Some(rule) => {
                            let upper = rows[rule].as_rule()?;
                            let ordinal = rows[..rule]
                                .iter()
                                .filter(|row| matches!(row, Row::Rule(_)))
                                .count();
                            group_extent(
                                groups_per_rule[ordinal][segment_holding(upper, field.at)?],
                            )
                            .0
                        }
                        None => starts[leaf_of(field.at)],
                    };
                    placed.push((start, encode(field)?));
                }
            }
            Row::Rule(_) => {
                let extents: Vec<(usize, usize)> = if index == last_rule {
                    (1..widths.len())
                        .map(|column| (starts[column], widths[column]))
                        .collect()
                } else {
                    groups_per_rule[rule_index]
                        .iter()
                        .map(|group| group_extent(*group))
                        .collect()
                };
                rule_index += 1;
                for (start, width) in extents {
                    // §11.4.2b: dots 5 then dots 2-5 across the full width.
                    let mut cells = vec![decode_unicode('⠐')];
                    cells.resize(width.max(2), decode_unicode('⠒'));
                    placed.push((start, cells));
                }
            }
        }
        let mut line: Vec<u8> = Vec::new();
        for (start, cells) in placed {
            if line.len() > start || (start > 0 && line.len() == start && !line.is_empty()) {
                return None;
            }
            line.resize(start, SPACE);
            line.extend(cells);
        }
        out.extend(line);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(cells: &[u8]) -> String {
        cells
            .iter()
            .map(|cell| match *cell {
                NEWLINE => '\n',
                cell => char::from_u32(0x2800 + u32::from(cell)).unwrap(),
            })
            .collect()
    }

    #[rstest::rstest]
    #[case::grouped_columns(
        "          1         2\n        ──────    ─────\n        x   y     x   y\n        ──  ──    ──  ──\nmode    7   12    5   7\nmedian  9   11    6   7\nmean    10  10    6   8",
        "⠀⠀⠀⠀⠀⠀⠀⠼⠁⠀⠀⠀⠀⠀⠀⠀⠀⠼⠃\n⠀⠀⠀⠀⠀⠀⠀⠐⠒⠒⠒⠒⠒⠒⠒⠀⠀⠐⠒⠒⠒⠒⠒\n⠀⠀⠀⠀⠀⠀⠀⠰⠭⠀⠀⠀⠰⠽⠀⠀⠀⠰⠭⠀⠀⠰⠽\n⠀⠀⠀⠀⠀⠀⠀⠐⠒⠒⠀⠀⠐⠒⠒⠀⠀⠐⠒⠀⠀⠐⠒\n⠍⠕⠙⠑⠀⠀⠀⠼⠛⠀⠀⠀⠼⠁⠃⠀⠀⠼⠑⠀⠀⠼⠛\n⠍⠫⠊⠁⠝⠀⠀⠼⠊⠀⠀⠀⠼⠁⠁⠀⠀⠼⠋⠀⠀⠼⠛\n⠍⠂⠝⠀⠀⠀⠀⠼⠁⠚⠀⠀⠼⠁⠚⠀⠀⠼⠋⠀⠀⠼⠓"
    )]
    #[case::group_heading_wider_than_its_columns(
        "pressure
────────
x    y
───  ───
1    2",
        "⠏⠗⠑⠎⠎⠥⠗⠑
⠐⠒⠒⠒⠒⠒⠒⠒
⠰⠭⠀⠀⠰⠽
⠐⠒⠀⠀⠐⠒⠒⠒
⠼⠁⠀⠀⠼⠃"
    )]
    #[case::no_row_headings("x    y\n───  ───\n1    22", "⠰⠭⠀⠀⠰⠽\n⠐⠒⠀⠀⠐⠒⠒\n⠼⠁⠀⠀⠼⠃⠃")]
    fn lays_out_tables(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(shown(&encode_table(text).unwrap()), expected);
    }

    #[rstest::rstest]
    #[case::one_line("a  b")]
    #[case::total_under_one_column(
        "Income       865.73\nExpenditure  700.41\n             ──────\nBalance      165.32"
    )]
    #[case::no_data_rows("a    b\n───  ───")]
    #[case::opens_with_a_separator(
        "───  ───
x    y
1    2"
    )]
    #[case::adjacent_separators(
        "x    y
───  ───
───  ───
1    2"
    )]
    #[case::two_entries_in_one_column(
        "x    y
───  ───
1    2  3"
    )]
    #[case::drawing("┌──┐\n│  │\n└──┘")]
    fn leaves_other_text(#[case] text: &str) {
        assert!(encode_table(text).is_none());
    }
}
