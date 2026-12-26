//! Tables (SPEC.md §12.1) and printed page numbers (§12.2) in the text of
//! books, commentaries and dictionaries.
//!
//! A table comes to the views as one "line" of runs (see `lines` and
//! `line_spans`, which keep a table's runs together); [`view`] lays it out
//! as a CSS grid, each cell placed by its row and column, so cells spanning
//! rows and columns sit where HTML would put them. A wide table scrolls
//! sideways in its own box rather than squeezing the text.

use barley_core::Run;

use super::*;

/// Is this run a line break to the code that splits text into lines? A
/// table is one line: breaks inside it are its rows, cells and the lines
/// of its cells.
pub fn breaks(runs: &[Run], i: usize) -> bool {
    let r = &runs[i];
    let prev = &runs[i - 1];
    if r.table != prev.table {
        return true;
    }
    r.table.is_none() && r.break_before.is_some()
}

/// One cell, placed: its row and column (from 1), the rows and columns it
/// spans, and its runs (from `start` in the line).
struct Placed {
    row: u32,
    col: u32,
    rows: u32,
    cols: u32,
    head: bool,
    start: usize,
    end: usize,
}

/// Place a table's cells as HTML does: left to right, each in the first
/// column not taken by a cell above that spans rows down into this one.
fn place(runs: &[Run]) -> (Vec<Placed>, u32) {
    // the runs of each cell: a new one where a cell starts (a table's first
    // run starts one, whatever it says)
    let mut cells: Vec<(usize, usize)> = Vec::new();
    for (i, r) in runs.iter().enumerate() {
        if i == 0 || r.cell.is_some() {
            cells.push((i, i + 1));
        } else if let Some(c) = cells.last_mut() {
            c.1 = i + 1;
        }
    }
    let mut out = Vec::new();
    // rows still taken below, by column (from 0): how many rows more
    let mut taken: Vec<u32> = Vec::new();
    let (mut row, mut col) = (0u32, 0u32);
    let mut ncols = 0;
    for (k, (start, end)) in cells.into_iter().enumerate() {
        let c = runs[start].cell.clone().unwrap_or(barley_core::CellStart { row: k == 0, empty_before: 0, cols: 1, rows: 1 });
        if c.row || k == 0 {
            if k > 0 {
                row += 1;
                for t in taken.iter_mut() {
                    *t = t.saturating_sub(1);
                }
            } else {
                row = 1;
            }
            col = 0;
        }
        let free = |taken: &Vec<u32>, mut col: u32| {
            while taken.get(col as usize).is_some_and(|t| *t > 0) {
                col += 1;
            }
            col
        };
        // empty cells before this one take a column each
        for _ in 0..c.empty_before {
            col = free(&taken, col) + 1;
        }
        col = free(&taken, col);
        let (cols, rows) = (c.cols.max(1), c.rows.max(1));
        let need = (col + cols) as usize;
        if taken.len() < need {
            taken.resize(need, 0);
        }
        for t in &mut taken[col as usize..need] {
            *t = rows;
        }
        out.push(Placed { row, col: col + 1, rows, cols, head: runs[start].cell_head, start, end });
        col += cols;
        ncols = ncols.max(col);
    }
    (out, ncols.max(1))
}

/// A table: `line` is its runs, `at` the first one's index in the text
/// (for views that number them), and `run` draws one run.
pub fn view(line: &[Run], at: usize, run: &dyn Fn(usize, &Run) -> Element) -> Element {
    let (cells, ncols) = place(line);
    rsx! {
        div { class: "tbl-wrap",
            div { class: "tbl", style: "grid-template-columns: repeat({ncols}, auto);",
                for c in cells {
                    div {
                        class: if c.head { "tcell head" } else { "tcell" },
                        style: "grid-row: {c.row} / span {c.rows}; grid-column: {c.col} / span {c.cols};",
                        for (a, b) in cell_lines(&line[c.start..c.end]) {
                            div { class: "tline",
                                for j in a..b {
                                    {run(at + c.start + j, &line[c.start + j])}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The lines of a cell: split at its paragraphs and line breaks.
fn cell_lines(runs: &[Run]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, r) in runs.iter().enumerate() {
        if i > start && r.cell.is_none() && r.break_before.is_some() {
            out.push((start, i));
            start = i;
        }
    }
    if start < runs.len() {
        out.push((start, runs.len()));
    }
    out
}

/// The printed pages that begin at this run, when the reader asked to see
/// them (Settings › Printed page numbers).
pub fn pages(ui: Ui, r: &Run) -> Element {
    if r.pages.is_empty() || !(ui.settings)().page_numbers {
        return rsx! {};
    }
    rsx! {
        for p in r.pages.iter() {
            span { class: "pgnum", title: "Page {p} of the printed edition", "[p. {p}] " }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use barley_core::CellStart;

    fn cell(text: &str, row: bool, empty_before: u32, cols: u32, rows: u32) -> Run {
        Run { text: text.into(), table: Some("1".into()), cell: Some(CellStart { row, empty_before, cols, rows }), ..Run::default() }
    }

    #[test]
    fn cells_are_placed_as_html_places_them() {
        // | A (2 rows) | B     | C |
        // |            | (empty) D |
        // | E (2 columns)     | F |
        let runs = vec![
            cell("A", true, 0, 1, 2),
            cell("B", false, 0, 1, 1),
            Run { text: "more of B".into(), table: Some("1".into()), break_before: Some("line".into()), ..Run::default() },
            cell("C", false, 0, 1, 1),
            cell("D", true, 1, 1, 1),
            cell("E", true, 0, 2, 1),
            cell("F", false, 0, 1, 1),
        ];
        let (cells, ncols) = place(&runs);
        let at: Vec<(&str, u32, u32)> = cells.iter().map(|c| (runs[c.start].text.as_str(), c.row, c.col)).collect();
        assert_eq!(at, [("A", 1, 1), ("B", 1, 2), ("C", 1, 3), ("D", 2, 3), ("E", 3, 1), ("F", 3, 3)]);
        assert_eq!(ncols, 3);
        assert_eq!((cells[1].start, cells[1].end), (1, 3), "a cell's runs run on to the next cell");
        assert_eq!(cell_lines(&runs[1..3]), [(0, 1), (1, 2)]);
    }
}
