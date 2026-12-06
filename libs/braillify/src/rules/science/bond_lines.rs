//! 과학 제13항 3~7 — 결합선으로 그린 환핵 그림의 공간 표기 형식.
//!
//! 오른쪽 위로 가는 사선은 ⠜, 왼쪽 위로 가는 사선은 ⠣, 세로선은 ⠸, 가로선은 선 모드
//! (⠐ 로 열고 ⠒ 를 이어 ⠚ 로 닫는다)로 적는다. 국립국어원 회신(2026-09-29, 점자
//! 상담 1942)은 "환핵의 모양에 맞게 결합선의 형태를 유지하는 것을 우선으로 하되,
//! 원소 기호가 결합하는 지점과 그 기호의 점자 길이를 고려하여 전체 배치를 조정"하라고
//! 했다. 규정 점자본의 그림은 결합선이 점 단위로 끊기지 않게 이어지도록 칸을 놓는다.
//!
//! - ⠜ 은 위 끝이 칸 오른쪽(4점), 아래 끝이 칸 왼쪽(3점)이다.
//! - ⠣ 은 위 끝이 칸 왼쪽(1점), 아래 끝이 칸 오른쪽(6점)이다.
//! - ⠸ 은 칸 오른쪽 열(4·5·6점)이다. 그래서 ⠜ 아래의 세로선은 한 칸 왼쪽, ⠣ 아래의
//!   세로선은 같은 칸에 온다.
//! - 가로선의 ⠐(5점)과 ⠚(4·5점)도 오른쪽 열에서 위의 선을 이어받는다.
//! - 꼭짓점에 놓인 원소는 선이 닿는 자리에 결합하는 원소(수소가 아니면 그 원소, 아니면
//!   첫 원소)의 글자 칸을 놓는다. 대문자 기호표 같은 앞 칸은 그 앞에 둔다.
//! - 환핵 옆에 따로 붙은 원소는 가장 바깥 결합선과 한 칸 띄운다.
//!
//! 사선의 자리는 묵자 그림대로 두고, 나머지는 위 규칙으로 사선에서 끌어낸다. 그림
//! 전체의 왼쪽 여백은 묵자 그림의 여백을 따른다.

use super::formula::{self, Item};
use crate::unicode::decode_unicode;

const LINE_BREAK: u8 = 255;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stroke {
    /// `/` — ⠜.
    Rise,
    /// `\` — ⠣.
    Fall,
    /// `|` — ⠸.
    Vertical,
}

impl Stroke {
    fn of(ch: char) -> Option<Self> {
        match ch {
            '/' => Some(Self::Rise),
            '\\' => Some(Self::Fall),
            '|' | '│' => Some(Self::Vertical),
            _ => None,
        }
    }

    fn cell(self) -> u8 {
        decode_unicode(match self {
            Self::Rise => '⠜',
            Self::Fall => '⠣',
            Self::Vertical => '⠸',
        })
    }

    /// 묵자 그림에서 사선이 다음 줄로 이어지는 칸. 세로선은 위 선의 끝을 그대로
    /// 이어받으므로 [`encode`] 가 따로 잇는다.
    fn next_column(self, column: isize) -> isize {
        debug_assert!(self != Self::Vertical, "a vertical line continues in place");
        if self == Self::Rise {
            column - 1
        } else {
            column + 1
        }
    }

    /// 점자 칸 `cell` 에 놓인 이 선의 아래 끝(칸 경계 좌표: 칸 `c` 의 왼쪽이 `c`).
    fn bottom_edge(self, cell: isize) -> isize {
        match self {
            Self::Rise => cell,
            Self::Fall | Self::Vertical => cell + 1,
        }
    }
}

/// 묵자 한 줄의 한 덩어리. 칸은 묵자 그림의 칸 번호다.
enum Piece {
    Strokes {
        stroke: Stroke,
        from: isize,
        count: isize,
    },
    Line {
        from: isize,
        to: isize,
    },
    Atom {
        from: isize,
        to: isize,
        text: String,
        items: Vec<Item>,
    },
}

fn is_atom_char(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ('₀'..='₉').contains(&ch)
}

fn parse_row(line: &str) -> Option<Vec<Piece>> {
    let chars: Vec<char> = line.chars().collect();
    let mut pieces = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let ch = chars[at];
        let start = at;
        let run = |at: &mut usize, keep: &dyn Fn(char) -> bool| {
            while chars.get(*at).copied().is_some_and(keep) {
                *at += 1;
            }
        };
        if ch == ' ' {
            at += 1;
        } else if let Some(stroke) = Stroke::of(ch) {
            run(&mut at, &|c| c == ch);
            pieces.push(Piece::Strokes {
                stroke,
                from: start as isize,
                count: (at - start) as isize,
            });
        } else if ch == '─' {
            run(&mut at, &|c| c == '─');
            pieces.push(Piece::Line {
                from: start as isize,
                to: (at - 1) as isize,
            });
        } else if is_atom_char(ch) {
            run(&mut at, &is_atom_char);
            let text: String = chars[start..at].iter().collect();
            let items = formula::parse(&text)?;
            let elements_only = items
                .iter()
                .all(|item| matches!(item, Item::Capital { element: true, .. } | Item::Sub(_)));
            if !elements_only {
                return None;
            }
            pieces.push(Piece::Atom {
                from: start as isize,
                to: (at - 1) as isize,
                text,
                items,
            });
        } else {
            return None;
        }
    }
    (!pieces.is_empty()).then_some(pieces)
}

/// 한 줄에서 마주 보는 두 사선 묶음 — 환핵의 왼쪽 변과 오른쪽 변.
struct Pair {
    /// 위 꼭짓점 쪽(`/` … `\`)이면 `true`, 아래 꼭짓점 쪽(`\` … `/`)이면 `false`.
    top: bool,
    /// 서로 마주 보는 안쪽 칸.
    inner: (isize, isize),
}

impl Pair {
    /// 두 선이 모이는 칸 — 두 끝의 가운데. 경계에 걸리면 왼쪽 칸.
    fn apex(&self) -> isize {
        let (left, right) = self.inner;
        let sum = left + 1 + right;
        (sum + 1).div_euclid(2) - 1
    }
}

/// 사선 묶음 하나의 바깥 칸(선이 이어지는 칸)과 겹선이 놓이는 쪽.
struct Side {
    outer: isize,
    inward: isize,
}

fn pairs(row: &[Piece]) -> Option<(Vec<Pair>, Vec<Option<Side>>)> {
    // 사선 묶음: (줄 안 자리, 사선, 첫 칸, 칸 수).
    let slashes: Vec<(usize, Stroke, isize, isize)> = row
        .iter()
        .enumerate()
        .filter_map(|(at, piece)| match piece {
            Piece::Strokes {
                stroke,
                from,
                count,
            } if *stroke != Stroke::Vertical => Some((at, *stroke, *from, *count)),
            _ => None,
        })
        .collect();
    if !slashes.len().is_multiple_of(2) {
        return None;
    }
    let mut sides: Vec<Option<Side>> = row.iter().map(|_| None).collect();
    let mut found = Vec::new();
    for couple in slashes.chunks(2) {
        let [
            (left_at, left, left_from, left_count),
            (right_at, right, right_from, right_count),
        ] = [couple[0], couple[1]];
        let top = match (left, right) {
            (Stroke::Rise, Stroke::Fall) => true,
            (Stroke::Fall, Stroke::Rise) => false,
            _ => return None,
        };
        let left_inner = left_from + left_count - 1;
        let right_outer = right_from + right_count - 1;
        sides[left_at] = Some(Side {
            outer: left_from,
            inward: 1,
        });
        sides[right_at] = Some(Side {
            outer: right_outer,
            inward: -1,
        });
        found.push(Pair {
            top,
            inner: (left_inner, right_from),
        });
    }
    Some((found, sides))
}

/// 아래 줄로 이어지는 선의 끝.
#[derive(Clone, Copy)]
struct Node {
    /// 묵자 그림에서 다음 줄로 이어지는 칸.
    next: isize,
    /// 점자에서 선의 아래 끝(칸 경계 좌표).
    edge: isize,
    /// 아래 끝이 칸 왼쪽이면(⠜) 이어지는 원소는 그 왼쪽 칸에 놓는다.
    leftward: bool,
    inward: isize,
}

/// 원소 묶음의 점자와, 선이 닿는 글자 칸이 몇째 칸인지·묵자에서 몇째 글자인지.
struct AtomCells {
    cells: Vec<u8>,
    letter: isize,
    letter_char: isize,
}

type Encoder = fn(&[Item]) -> Result<Vec<u8>, String>;

fn atom_cells(text: &str, items: &[Item], encode: Encoder) -> Option<AtomCells> {
    let capitals: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item, Item::Capital { .. }))
        .map(|(at, _)| at)
        .collect();
    let element = capitals
        .iter()
        .position(|&at| !matches!(&items[at], Item::Capital { symbol, .. } if symbol == "H"))
        .unwrap_or(0);
    let item = *capitals.get(element)?;
    let cells = encode(items).ok()?;
    let through = encode(&items[..=item]).ok()?.len();
    let alone = encode(&items[item..=item]).ok()?;
    let capital = decode_unicode('⠠');
    let marks = alone.iter().take_while(|cell| **cell == capital).count();
    let letter_char = text
        .chars()
        .enumerate()
        .filter(|(_, ch)| ch.is_ascii_uppercase())
        .nth(element)?
        .0;
    Some(AtomCells {
        cells,
        letter: (through - alone.len() + marks) as isize,
        letter_char: letter_char as isize,
    })
}

/// 제11항 2 — 한 글자 원소가 붙어 나오는 묶음(`CH₃`, `H₂C`)이 있으면 대문자 구절표로
/// 감싸고 원소 기호마다의 대문자 기호표는 적지 않는다.
fn needs_passage(rows: &[Vec<Piece>]) -> bool {
    rows.iter().flatten().any(|piece| match piece {
        Piece::Atom { items, .. } => {
            items
                .iter()
                .filter(|item| matches!(item, Item::Capital { symbol, .. } if symbol.len() == 1))
                .count()
                >= 2
        }
        _ => false,
    })
}

struct Placed {
    start: isize,
    cells: Vec<u8>,
}

/// 원소 하나를 어디에 놓을지 — 선이 닿는 칸. 두 사선이 모이는 꼭짓점이면 그 가운데,
/// 아니면 위에서 내려오는 선의 끝.
fn atom_column(
    (from, to): (isize, isize),
    letter_char: isize,
    above: &[Node],
    pairs_above: &[Pair],
    pairs_below: &[Pair],
) -> Option<isize> {
    let near = |pair: &&Pair| {
        let (left, right) = pair.inner;
        let middle = (left + right).div_euclid(2);
        (from - 1..=to + 1).contains(&middle)
    };
    let apex = pairs_above
        .iter()
        .filter(|pair| !pair.top)
        .find(near)
        .or_else(|| pairs_below.iter().filter(|pair| pair.top).find(near));
    if let Some(pair) = apex {
        return Some(pair.apex());
    }
    let column = from + letter_char;
    above
        .iter()
        .find(|node| (from..=to).contains(&node.next) || node.next == column)
        .map(|node| {
            if node.leftward {
                node.edge - 1
            } else {
                node.edge
            }
        })
}

/// 결합선으로 그린 환핵 그림이면 그 점자. 아니면 `None`.
pub(crate) fn encode(text: &str) -> Option<Vec<u8>> {
    if !text.contains('\n') || text.trim().is_empty() {
        return None;
    }
    let rows: Vec<Vec<Piece>> = text.split('\n').map(parse_row).collect::<Option<_>>()?;
    let slashed = rows
        .iter()
        .flatten()
        .any(|piece| matches!(piece, Piece::Strokes { stroke, .. } if *stroke != Stroke::Vertical));
    if !slashed {
        return None;
    }
    let structure: Vec<(Vec<Pair>, Vec<Option<Side>>)> =
        rows.iter().map(|row| pairs(row)).collect::<Option<_>>()?;
    let passage = needs_passage(&rows);
    let encoder: Encoder = if passage {
        formula::encode_in_phrase
    } else {
        formula::encode
    };

    let no_pairs: Vec<Pair> = Vec::new();
    let mut lines: Vec<Vec<Placed>> = Vec::new();
    let mut above: Vec<Node> = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let sides = &structure[at].1;
        let pairs_above = at.checked_sub(1).map_or(&no_pairs, |up| &structure[up].0);
        let pairs_below = structure.get(at + 1).map_or(&no_pairs, |next| &next.0);
        let mut placed = Vec::new();
        let mut nodes = Vec::new();
        let mut beside = Vec::new();
        for (piece, side) in row.iter().zip(sides) {
            match piece {
                Piece::Strokes {
                    stroke: Stroke::Vertical,
                    from,
                    count,
                } => {
                    let mut sources: Vec<&Node> = above
                        .iter()
                        .filter(|node| (from - 1..=from + count).contains(&node.next))
                        .collect();
                    sources.sort_by_key(|node| node.edge);
                    let columns: Vec<(isize, isize)> = match sources.as_slice() {
                        [node] => (0..*count)
                            .map(|step| (node.edge - 1 + step * node.inward, from + step))
                            .collect(),
                        many if many.len() as isize == *count => many
                            .iter()
                            .enumerate()
                            .map(|(step, node)| (node.edge - 1, from + step as isize))
                            .collect(),
                        _ => return None,
                    };
                    for (step, &(column, input)) in columns.iter().enumerate() {
                        placed.push(Placed {
                            start: column,
                            cells: vec![Stroke::Vertical.cell()],
                        });
                        if step == 0 || sources.len() > 1 {
                            let source = sources[step.min(sources.len() - 1)];
                            nodes.push(Node {
                                next: input,
                                edge: column + 1,
                                leftward: true,
                                inward: source.inward,
                            });
                        }
                    }
                }
                Piece::Strokes {
                    stroke,
                    from,
                    count,
                } => {
                    let side = side.as_ref()?;
                    placed.push(Placed {
                        start: *from,
                        cells: vec![stroke.cell(); *count as usize],
                    });
                    nodes.push(Node {
                        next: stroke.next_column(side.outer),
                        edge: stroke.bottom_edge(side.outer),
                        leftward: *stroke == Stroke::Rise,
                        inward: side.inward,
                    });
                }
                Piece::Line { from, to } => {
                    let nearest = |end: isize| {
                        above
                            .iter()
                            .filter(|node| (node.next - end).abs() <= 2)
                            .min_by_key(|node| (node.next - end).abs())
                    };
                    let left = nearest(*from)?.edge - 1;
                    let right = nearest(*to)?.edge - 1;
                    if right - left < 2 {
                        return None;
                    }
                    let mut cells = vec![decode_unicode('⠐')];
                    cells.extend(std::iter::repeat_n(
                        decode_unicode('⠒'),
                        (right - left - 1) as usize,
                    ));
                    cells.push(decode_unicode('⠚'));
                    placed.push(Placed { start: left, cells });
                }
                Piece::Atom {
                    from,
                    to,
                    text,
                    items,
                } => {
                    let atom = atom_cells(text, items, encoder)?;
                    // 결합선과 같은 줄의 원소는 선의 끝에 닿지 않고 옆에 붙는다.
                    let lone = row.iter().all(|piece| matches!(piece, Piece::Atom { .. }));
                    match lone
                        .then(|| {
                            atom_column(
                                (*from, *to),
                                atom.letter_char,
                                &above,
                                pairs_above,
                                pairs_below,
                            )
                        })
                        .flatten()
                    {
                        Some(column) => {
                            nodes.push(Node {
                                next: from + atom.letter_char,
                                edge: column + 1,
                                leftward: true,
                                inward: 0,
                            });
                            placed.push(Placed {
                                start: column - atom.letter,
                                cells: atom.cells,
                            });
                        }
                        None => beside.push((*from, atom.cells)),
                    }
                }
            }
        }
        if !beside.is_empty() {
            let strokes_from = placed.iter().map(|p| p.start).min()?;
            let strokes_to = placed
                .iter()
                .map(|p| p.start + p.cells.len() as isize)
                .max()?;
            let first_stroke = row
                .iter()
                .find_map(|piece| match piece {
                    Piece::Atom { .. } => None,
                    Piece::Strokes { from, .. } | Piece::Line { from, .. } => Some(*from),
                })
                .unwrap_or(isize::MAX);
            for (from, cells) in beside {
                let start = if from < first_stroke {
                    strokes_from - 1 - cells.len() as isize
                } else {
                    strokes_to + 1
                };
                placed.push(Placed { start, cells });
            }
        }
        lines.push(placed);
        above = nodes;
    }

    let margin = text
        .split('\n')
        .filter_map(|line| line.chars().position(|ch| ch != ' '))
        .min()? as isize;
    let leftmost = lines.iter().flatten().map(|p| p.start).min()?;
    let shift = margin - leftmost;
    let mut out_lines: Vec<Vec<u8>> = Vec::new();
    if passage {
        out_lines.push(cells_of("⠐⠐⠿⠠⠠⠠"));
    }
    for mut placed in lines {
        placed.sort_by_key(|p| p.start);
        let mut line = Vec::new();
        for Placed { start, cells } in placed {
            let start = (start + shift) as usize;
            if line.len() > start {
                return None;
            }
            line.resize(start, 0);
            line.extend(cells);
        }
        out_lines.push(line);
    }
    if passage {
        out_lines.push(cells_of("⠐⠐⠿⠠⠄"));
    }
    Some(out_lines.join(&LINE_BREAK))
}

fn cells_of(pattern: &str) -> Vec<u8> {
    pattern.chars().map(decode_unicode).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn braille(text: &str) -> Option<String> {
        encode(text).map(|cells| {
            cells
                .into_iter()
                .map(|c| {
                    if c == LINE_BREAK {
                        '\n'
                    } else {
                        crate::unicode::encode_unicode(c)
                    }
                })
                .collect()
        })
    }

    #[rstest::rstest]
    // ⠜ 아래 끝은 칸 왼쪽이라 그 아래 세로선은 한 칸 왼쪽, ⠣ 아래는 같은 칸.
    #[case::vertical_under_slopes(" /\\\n/  \\\n|  |", "  ⠜⠣\n ⠜  ⠣\n⠸   ⠸")]
    // 겹선은 바깥 선의 안쪽에 붙는다.
    #[case::double_vertical(" /\\\n/  \\\n|  ||", "  ⠜⠣\n ⠜  ⠣\n⠸  ⠸⠸")]
    // 두 사선이 모이는 꼭짓점 위의 원소는 그 가운데 칸에 글자를 놓는다.
    #[case::apex_atom("  H\n /\\\n/  \\", "⠠⠓\n ⠜⠣\n⠜  ⠣")]
    #[case::bottom_apex_atom("\\  /\n \\/\n  H", "⠣  ⠜\n ⠣⠜\n⠠⠓")]
    // 결합선과 같은 줄의 원소는 바깥 선과 한 칸 띄운다.
    #[case::atoms_beside_a_line("  /\\\n /  \\\nH────C", "     ⠜⠣\n    ⠜  ⠣\n⠠⠓ ⠐⠒⠒⠒⠚ ⠠⠉")]
    // 가로선은 위 선이 끝난 자리에서 ⠐ 로 열고 ⠚ 로 닫는다.
    #[case::line_mode(" /\\\n/  \\\n────", "  ⠜⠣\n ⠜  ⠣\n⠐⠒⠒⠒⠚")]
    fn draws_the_ring_by_dot_continuity(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(
            braille(text).as_deref(),
            Some(expected.replace(' ', "⠀").as_str())
        );
    }

    #[rstest::rstest]
    #[case::one_line("/\\")]
    #[case::no_slope("|\n|")]
    #[case::unpaired_slope("/\n/")]
    #[case::other_mark(" /\\\n/ ? \\")]
    #[case::not_an_element("  R\n /\\\n/  \\")]
    #[case::parallel_slopes("/ /\n/ /")]
    #[case::vertical_under_no_line(" /\\\n/  \\\n       |")]
    #[case::line_between_one_end(" /\\\n/  \\\n─")]
    #[case::atoms_run_into_the_line("  /\\\n /  \\\nHOH──C")]
    #[case::atom_against_a_vertical(" /\\\n/  \\\nH|  |")]
    #[case::two_atoms_on_one_side("  /\\\n /  \\\nH────C O")]
    fn leaves_other_text_alone(#[case] text: &str) {
        assert_eq!(braille(text), None);
    }
}
