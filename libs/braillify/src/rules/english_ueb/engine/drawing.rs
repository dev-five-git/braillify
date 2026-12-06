//! UEB §16 line mode for a drawing given as rows of line characters.
//!
//! The drawing is copied row by row, character by character, so that lines that
//! touch in print stay adjacent in braille (§16.4.1). Only the cells §16 itself
//! fixes are chosen here; anything wider than one cell (an arrow, a label) takes
//! its own width.

use super::super::rule_16;
use super::{CAPITAL, GRADE1, SPACE};
use crate::unicode::decode_unicode;

const NEWLINE: u8 = 255;

/// §16.2.2: a character of a horizontal line — a segment, a corner or a crossing.
fn is_horizontal(c: char) -> bool {
    matches!(
        c,
        '─' | '═' | '≡' | '┌' | '┐' | '└' | '┘' | '├' | '┤' | '┬' | '┴' | '┼' | '╳'
    )
}

/// A segment that only continues a line, as opposed to a corner or crossing
/// where it meets another line.
fn is_plain_segment(c: char) -> bool {
    matches!(c, '─' | '═' | '≡')
}

/// §16.3 diagonal line segments, solid and variant.
fn diagonal(c: char) -> Option<Vec<u8>> {
    Some(match c {
        '╲' => vec![decode_unicode('⠣')],
        '╱' => vec![decode_unicode('⠜')],
        // Double diagonals are drawn with the variant segments.
        '⑊' => vec![CAPITAL, decode_unicode('⠣')],
        '⫽' => vec![CAPITAL, decode_unicode('⠜')],
        _ => return None,
    })
}

/// §16.3 vertical line segments.
fn vertical(c: char) -> Option<u8> {
    Some(match c {
        '│' => decode_unicode('⠸'),
        '┊' => decode_unicode('⠘'),
        _ => return None,
    })
}

fn arrow(c: char) -> Option<Vec<u8>> {
    rule_16::line_arrow(c).or_else(|| rule_16::spatial_symbol(c).filter(|cells| cells.len() == 2))
}

/// A letter standing alone needs the grade 1 indicator unless it is one of the
/// letters that are words in themselves (§5.7.1).
fn lone_letter_needs_grade1(c: char) -> bool {
    !matches!(c.to_ascii_lowercase(), 'a' | 'i' | 'o')
}

fn encode_letter(c: char) -> Option<Vec<u8>> {
    let cell = crate::english::encode_english(c).ok()?;
    Some(if c.is_ascii_uppercase() {
        vec![CAPITAL, cell]
    } else {
        vec![cell]
    })
}

struct Row {
    cells: Vec<u8>,
    /// Where a symbols-sequence that needs the grade 1 indicator starts.
    grade1_at: Vec<usize>,
}

/// Write one row. `grade1_passage` spells labels letter by letter, as grade 1
/// mode reads them.
fn encode_row(row: &[char], grade1_passage: bool) -> Option<Row> {
    let mut cells = Vec::new();
    let mut grade1_at = Vec::new();
    let mut at = 0;
    let starts_sequence = |at: usize| at == 0 || row[at - 1] == ' ';
    while at < row.len() {
        let c = row[at];
        if c == ' ' {
            cells.push(SPACE);
            at += 1;
        } else if is_horizontal(c) {
            let mut end = at;
            while end < row.len() && is_horizontal(row[end]) {
                end += 1;
            }
            let run = &row[at..end];
            // §16.4.2: a line that meets another line keeps its print cells, so
            // the indicator takes the place of the first one; a line on its own
            // is opened before its first segment (§16.2.1).
            if run.iter().all(|c| is_plain_segment(*c)) {
                cells.push(decode_unicode('⠐'));
                if run[0] != '─' {
                    cells.push(decode_unicode('⠒'));
                }
                for c in run {
                    cells.push(rule_16::line_segment(*c)?);
                }
            } else {
                cells.push(decode_unicode('⠐'));
                for c in &run[1..] {
                    cells.push(rule_16::line_segment(*c)?);
                }
            }
            at = end;
            // §16.2.3: an arrow continuous with the line belongs to it.
            if let Some(cells_of_arrow) = row.get(at).and_then(|c| rule_16::line_arrow(*c)) {
                cells.extend(cells_of_arrow);
                at += 1;
            }
            // §16.2.5: text straight after the line ends line mode.
            if row.get(at).is_some_and(char::is_ascii_alphabetic) {
                cells.push(decode_unicode('⠄'));
            }
        } else if let Some(cell) = vertical(c) {
            // §16.4.3: a vertical line touching a diagonal is drawn as that diagonal.
            let touching = [at.checked_sub(1), Some(at + 1)]
                .into_iter()
                .flatten()
                .find_map(|near| row.get(near).copied().and_then(diagonal));
            match touching {
                Some(diagonal_cells) => cells.extend(diagonal_cells),
                None => cells.push(cell),
            }
            at += 1;
        } else if let Some(diagonal_cells) = diagonal(c) {
            cells.extend(diagonal_cells);
            at += 1;
        } else if let Some(arrow_cells) = arrow(c) {
            if starts_sequence(at) {
                grade1_at.push(cells.len());
            }
            cells.extend(arrow_cells);
            at += 1;
        } else if c.is_ascii_alphabetic() {
            let mut end = at;
            while end < row.len() && row[end].is_ascii_alphabetic() {
                end += 1;
            }
            let word: String = row[at..end].iter().collect();
            if end - at == 1 {
                if starts_sequence(at)
                    && row.get(end).is_none_or(|c| *c == ' ')
                    && lone_letter_needs_grade1(c)
                {
                    grade1_at.push(cells.len());
                }
                cells.extend(encode_letter(c)?);
            } else if grade1_passage {
                for c in word.chars() {
                    cells.extend(encode_letter(c)?);
                }
            } else {
                cells.extend(super::super::encode_forced(&word)?);
            }
            at = end;
        } else {
            return None;
        }
    }
    Some(Row { cells, grade1_at })
}

/// §16.3.2: two or more diagonal cells side by side, standing apart from the
/// rest, would read as contractions, so the drawing goes into grade 1 mode.
fn has_diagonal_string(cells: &[u8]) -> bool {
    let diagonals = [decode_unicode('⠜'), decode_unicode('⠣')];
    cells
        .split(|cell| *cell == SPACE)
        .any(|group| group.len() >= 2 && group.iter().all(|cell| diagonals.contains(cell)))
}

/// A drawing made of rows of line characters, with at most short labels, written
/// in line mode (§16). `None` when `text` is not such a drawing.
pub(super) fn encode_drawing(text: &str) -> Option<Vec<u8>> {
    if !text.contains('\n') {
        return None;
    }
    let rows: Vec<Vec<char>> = text
        .split('\n')
        .map(|row| row.trim_end().chars().collect())
        .collect();
    let has_line = rows
        .iter()
        .flatten()
        .any(|c| is_horizontal(*c) || vertical(*c).is_some() || diagonal(*c).is_some());
    if !has_line {
        return None;
    }
    // A row with anything but spaces, line characters and letters is not a drawing.
    let plain: Vec<Row> = rows
        .iter()
        .map(|row| encode_row(row, false))
        .collect::<Option<_>>()?;
    // §5.5: three or more symbols-sequences in grade 1 make a grade 1 passage.
    let grade1_sequences: usize = plain.iter().map(|row| row.grade1_at.len()).sum();
    let grade1_passage =
        grade1_sequences >= 3 || plain.iter().any(|row| has_diagonal_string(&row.cells));
    let rows: Vec<Row> = if grade1_passage {
        rows.iter()
            .map(|row| encode_row(row, true))
            .collect::<Option<_>>()?
    } else {
        plain
    };
    let mut out = Vec::new();
    if grade1_passage {
        out.extend("⠐⠐⠿⠰⠰⠰".chars().map(decode_unicode));
        out.push(NEWLINE);
    }
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            out.push(NEWLINE);
        }
        let mut cells = row.cells;
        if !grade1_passage {
            for at in row.grade1_at.into_iter().rev() {
                cells.insert(at, GRADE1);
            }
        }
        out.extend(cells);
    }
    if grade1_passage {
        out.push(NEWLINE);
        out.extend("⠐⠐⠿⠰⠄".chars().map(decode_unicode));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(cells: &[u8]) -> String {
        cells
            .iter()
            .map(|cell| {
                if *cell == NEWLINE {
                    '\n'
                } else {
                    char::from_u32(0x2800 + u32::from(*cell)).unwrap()
                }
            })
            .collect()
    }

    #[rstest::rstest]
    #[case::box_corner_takes_the_indicator("┌──┐\n│  │\n└──┘", "⠐⠒⠒⠲\n⠸⠀⠀⠸\n⠐⠒⠒⠚")]
    #[case::junction_on_the_left("│\n├──\n│", "⠸\n⠐⠒⠒\n⠸")]
    #[case::crossing_keeps_columns("  │\n──┼──\n  │", "⠀⠀⠸\n⠐⠒⠺⠒⠒\n⠀⠀⠸")]
    #[case::line_on_its_own_opens_before("│\n──\n│", "⠸\n⠐⠒⠒\n⠸")]
    #[case::arrow_continues_the_line("│ ─→ │\n│    │", "⠸⠀⠐⠒⠳⠕⠀⠸\n⠸⠀⠀⠀⠀⠸")]
    #[case::vertical_touching_a_diagonal("│╲\n│ ╲", "⠐⠐⠿⠰⠰⠰\n⠣⠣\n⠸⠀⠣\n⠐⠐⠿⠰⠄")]
    #[case::lone_diagonals_stay_in_grade_2("╲\n ╲", "⠣\n⠀⠣")]
    #[case::double_diagonal_is_a_variant("╲  ⫽\n ╲⫽", "⠣⠀⠀⠠⠜\n⠀⠣⠠⠜")]
    #[case::word_label_is_contracted("│ water │\n│       │", "⠸⠀⠺⠁⠞⠻⠀⠸\n⠸⠀⠀⠀⠀⠀⠀⠀⠸")]
    #[case::one_lone_letter_takes_the_indicator("x │\n──┼", "⠰⠭⠀⠸\n⠐⠒⠺")]
    #[case::forward_and_variant_diagonals(
        "⑊
 ╱",
        "⠠⠣
⠀⠜"
    )]
    #[case::dotted_vertical(
        "┊
──
┊",
        "⠘
⠐⠒⠒
⠘"
    )]
    #[case::double_line_on_its_own(
        "│
══
│",
        "⠸
⠐⠒⠶⠶
⠸"
    )]
    #[case::text_straight_after_the_line(
        "│
──x
│",
        "⠸
⠐⠒⠒⠄⠭
⠸"
    )]
    #[case::passage_spells_words(
        "x │ x
──┼──
x │ ab",
        "⠐⠐⠿⠰⠰⠰
⠭⠀⠸⠀⠭
⠐⠒⠺⠒⠒
⠭⠀⠸⠀⠁⠃
⠐⠐⠿⠰⠄"
    )]
    #[case::three_lone_letters_make_a_passage(
        "x │ x\n──┼──\nx │",
        "⠐⠐⠿⠰⠰⠰\n⠭⠀⠸⠀⠭\n⠐⠒⠺⠒⠒\n⠭⠀⠸\n⠐⠐⠿⠰⠄"
    )]
    fn draws_in_line_mode(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(shown(&encode_drawing(text).unwrap()), expected);
    }

    #[rstest::rstest]
    #[case::one_row("────")]
    #[case::numbers_are_a_table("865\n───")]
    #[case::prose("one\ntwo")]
    #[case::punctuation("│ , │\n└───┘")]
    fn leaves_other_text(#[case] text: &str) {
        assert_eq!(encode_drawing(text), None);
    }
}
