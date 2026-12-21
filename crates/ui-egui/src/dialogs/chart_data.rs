use std::sync::{Arc, Mutex};

use craft::i18n::Word;
use craft::table::ui::grid::{CellAt, CellGrid, GridEdit, GridModel, GridState, LineIndex};
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, PaintUi, Show as _, ShowContainer as _, clicked};
use craft::ui::dialog::DialogHost;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::patterns::form_dialogs::{DialogFields, FieldValue, HostedParamDialog, Param, ParamDialog, ParamKind, ParamLayout, ParamResult};
use craft::ui::primitives::TextRun;
use craft::ui::runtime::env::Env;
use craft::ui::style::TypeRole;
use serde_json::{Value, json};

fn grid_value(fields: &DialogFields) -> Result<Vec<Vec<String>>, String> {
    fields
        .get("grid")
        .and_then(|value| serde_json::to_value(value).ok())
        .and_then(|value| serde_json::from_value(value).ok())
        .ok_or_else(|| "Chart data must be rows of text cells".to_owned())
}

/// The most rows and columns a pasted block can grow the sheet to.
const MAX_ROWS: usize = 1000;
const MAX_COLUMNS: usize = 100;

/// A rectangle of cells: rows and columns, both inclusive, in sheet order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Block {
    rows: (usize, usize),
    columns: (usize, usize),
}

impl Block {
    /// The blocks the selection covers.
    fn of(selection: &craft::behavior::CellSelection<u32>) -> Vec<Block> {
        selection
            .ranges()
            .iter()
            .map(|r| Block {
                rows: (r.first.min(r.last) as usize, r.first.max(r.last) as usize),
                columns: (r.columns.start as usize, r.columns.end.saturating_sub(1).max(r.columns.start) as usize),
            })
            .collect()
    }
}

/// The text of `blocks`' first block, tab between cells and a line break between rows: what a
/// spreadsheet copies and pastes.
fn copy_text(cells: &[Vec<String>], blocks: &[Block]) -> String {
    let Some(b) = blocks.first() else { return String::new() };
    (b.rows.0..=b.rows.1)
        .map(|r| {
            (b.columns.0..=b.columns.1).map(|c| cells.get(r).and_then(|row| row.get(c)).map_or("", String::as_str)).collect::<Vec<_>>().join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Empties every selected cell.
fn clear(cells: &mut [Vec<String>], blocks: &[Block]) -> bool {
    let mut changed = false;
    for b in blocks {
        for row in cells.iter_mut().take(b.rows.1 + 1).skip(b.rows.0) {
            for cell in row.iter_mut().take(b.columns.1 + 1).skip(b.columns.0) {
                changed |= !cell.is_empty();
                cell.clear();
            }
        }
    }
    changed
}

/// Writes pasted `text` (tab-separated cells, one row per line) with its top-left cell at (`row`,
/// `column`), growing the sheet as needed up to [`MAX_ROWS`] by [`MAX_COLUMNS`]. Whether any cell changed.
fn paste(cells: &mut Vec<Vec<String>>, (row, column): (usize, usize), text: &str) -> bool {
    let mut changed = false;
    let lines: Vec<&str> = text.lines().collect();
    for (dr, line) in lines.iter().enumerate() {
        let r = row + dr;
        if r >= MAX_ROWS {
            break;
        }
        for (dc, value) in line.split('\t').enumerate() {
            let c = column + dc;
            if c >= MAX_COLUMNS {
                break;
            }
            let width = cells.iter().map(Vec::len).max().unwrap_or(0).max(c + 1);
            while cells.len() <= r {
                cells.push(vec![String::new(); width]);
            }
            for existing in cells.iter_mut() {
                existing.resize(width, String::new());
            }
            let value = value.trim();
            changed |= cells[r][c] != value;
            cells[r][c] = value.to_owned();
        }
    }
    changed
}

/// Removes the rows the selection touches (not the first, which holds the series names).
fn remove_rows(cells: &mut Vec<Vec<String>>, blocks: &[Block]) -> bool {
    let before = cells.len();
    let gone = |r: usize| r > 0 && blocks.iter().any(|b| (b.rows.0..=b.rows.1).contains(&r));
    let mut at = 0;
    cells.retain(|_| {
        at += 1;
        !gone(at - 1)
    });
    cells.len() != before
}

/// Removes the series (columns) the selection touches (not the first, which holds the categories).
fn remove_series(cells: &mut [Vec<String>], blocks: &[Block]) -> bool {
    let gone = |c: usize| c > 0 && blocks.iter().any(|b| (b.columns.0..=b.columns.1).contains(&c));
    let mut changed = false;
    for row in cells {
        let before = row.len();
        let mut at = 0;
        row.retain(|_| {
            at += 1;
            !gone(at - 1)
        });
        changed |= row.len() != before;
    }
    changed
}

/// Swaps rows and columns: the categories become the series and the other way round.
fn transpose(cells: &[Vec<String>]) -> Vec<Vec<String>> {
    let width = cells.iter().map(Vec::len).max().unwrap_or(0);
    (0..width).map(|c| cells.iter().map(|row| row.get(c).cloned().unwrap_or_default()).collect()).collect()
}

struct ChartGrid {
    cells: Vec<Vec<String>>,
    rows: LineIndex,
    columns: LineIndex,
    pad: f32,
}

impl ChartGrid {
    fn new(cells: Vec<Vec<String>>, env: &Env) -> Self {
        let rows = cells.len() as u32;
        let columns = cells.iter().map(Vec::len).max().unwrap_or_default() as u32;
        Self {
            cells,
            rows: LineIndex::uniform(env.tokens.typography.body.line_height, rows),
            columns: LineIndex::uniform(env.tokens.size.length.number.sm, columns),
            pad: env.tokens.space.gap.inline,
        }
    }
}

impl GridModel for ChartGrid {
    fn rows(&self) -> &LineIndex {
        &self.rows
    }

    fn columns(&self) -> &LineIndex {
        &self.columns
    }

    fn last_used(&self) -> CellAt<u32> {
        CellAt::new(self.rows.count().saturating_sub(1), self.columns.count().saturating_sub(1))
    }

    fn paint_cell(&self, ui: &mut PaintUi<'_>, rect: egui::Rect, cell: CellAt<u32>, zoom: f32) {
        let text = self.cell_text(cell);
        let inner = rect.shrink2(egui::vec2(self.pad * zoom, 0.0));
        ui.draw().text(inner, &TextRun::new(text.as_str()).role(TypeRole::Body).elide());
    }

    fn cell_text(&self, cell: CellAt<u32>) -> String {
        self.cells.get(cell.row as usize).and_then(|row| row.get(cell.column as usize)).cloned().unwrap_or_default()
    }
}

/// The X values every series of a scatter chart shares, when they do; `None` for any other chart and
/// for a scatter chart whose series each have their own X (the dialog then leaves those alone).
fn shared_x(chart: &deckcraft_model::chart::Chart) -> Option<Vec<Option<f64>>> {
    if chart.kind != deckcraft_model::chart::ChartType::Scatter {
        return None;
    }
    let first = chart.series.first()?.x_values.clone();
    (!first.is_empty() && chart.series.iter().all(|series| series.x_values == first)).then_some(first)
}

/// Opens the selected chart's categories and series as an editable sheet.
pub(crate) fn open(app: &crate::SlideApp, ctx: &egui::Context, _params: &Value) -> HostedParamDialog {
    let selected = app.session.active().and_then(|doc| {
        doc.selected_shapes().into_iter().find_map(|shape| match &shape.kind {
            deckcraft_model::ShapeKind::Chart(chart) => Some((chart.as_ref(), shape.id)),
            _ => None,
        })
    });
    let Some((chart, id)) = selected else {
        return HostedParamDialog::new(ctx, "chartData", DialogFields::new(), |fields| {
            let note = Param::read_only_text("note", "", Word::plain(tl!("Select a chart first."))).full_width();
            ParamDialog::new("chartData", Word::plain(tl!("Chart Data")), vec![note])
                .values(Bind::bound(fields))
                .layout(ParamLayout::Document)
                .caption_column(true)
                .close_unchanged(true)
        });
    };
    let shared_x = shared_x(chart);
    let first = if shared_x.is_some() { tl!("X").to_owned() } else { String::new() };
    let mut cells: Vec<Vec<String>> = vec![std::iter::once(first).chain(chart.series.iter().map(|series| series.name.clone())).collect()];
    let rows = shared_x.as_ref().map_or(chart.categories.len(), Vec::len);
    for at in 0..rows {
        let label = match &shared_x {
            Some(xs) => xs.get(at).copied().flatten().map(|value| value.to_string()).unwrap_or_default(),
            None => chart.categories.get(at).cloned().unwrap_or_default(),
        };
        let values = chart.series.iter().map(|series| series.values.get(at).copied().flatten().map(|value| value.to_string()).unwrap_or_default());
        cells.push(std::iter::once(label).chain(values).collect());
    }
    let fields = DialogFields::from_pairs([
        ("id", FieldValue::Int(i64::from(id.0))),
        ("xy", FieldValue::Int(i64::from(shared_x.is_some()))),
        ("grid", FieldValue::Json(json!(cells))),
    ]);
    let hint = if shared_x.is_some() {
        tl!("Edit the data: first row = series names, first column = X values.")
    } else {
        tl!("Edit the data: first row = series names, first column = categories.")
    };
    let state = Arc::new(Mutex::new(GridState::default()));
    let grid = Param::custom("grid", Word::plain("Chart data"), move |ui, fields, custom| {
        Stack::new()
            .show(ui, |ui, _| {
                let Ok(cells) = grid_value(fields) else {
                    custom.unparsed(true);
                    return;
                };
                let mut model = ChartGrid::new(cells, &Env::of(ui));
                let mut changed = false;
                let mut state = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                // Every row shows, as the dialog's other rows do; the dialog's body scrolls a long sheet.
                let out = CellGrid::new(Word::plain("Chart data"), &model, &mut state).headings(false).natural_height(true).show_sheet(ui);
                let blocks = Block::of(&state.selection);
                let active = state.selection.active().map(|a| (a.row as usize, a.column as usize));
                for edit in &out.edits {
                    match edit {
                        GridEdit::Clear => changed |= clear(&mut model.cells, &blocks),
                        GridEdit::Copy => ui.ctx().copy_text(copy_text(&model.cells, &blocks)),
                        GridEdit::Cut => {
                            ui.ctx().copy_text(copy_text(&model.cells, &blocks));
                            changed |= clear(&mut model.cells, &blocks);
                        }
                        GridEdit::Paste(text) => changed |= active.is_some_and(|at| paste(&mut model.cells, at, text)),
                        _ => {}
                    }
                }
                if let Some(edit) = out.committed
                    && let Some(cell) = model.cells.get_mut(edit.cell.row as usize).and_then(|row| row.get_mut(edit.cell.column as usize))
                {
                    changed |= *cell != edit.text;
                    *cell = edit.text;
                }
                Row::new().show(ui, |ui, _| {
                    if clicked(&Button::new(Word::plain(tl!("+ Row"))).show(ui)) {
                        model.cells.push(vec![String::new(); model.columns.count() as usize]);
                        changed = true;
                    }
                    if clicked(&Button::new(Word::plain(tl!("+ Series"))).show(ui)) {
                        changed |= !model.cells.is_empty();
                        for row in &mut model.cells {
                            row.push(String::new());
                        }
                    }
                    if clicked(&Button::new(Word::plain(tl!("− Row"))).show(ui)) {
                        changed |= remove_rows(&mut model.cells, &blocks);
                    }
                    if clicked(&Button::new(Word::plain(tl!("− Series"))).show(ui)) {
                        changed |= remove_series(&mut model.cells, &blocks);
                    }
                    // The X column of a scatter chart is not a row of categories to turn into series.
                    if fields.int("xy") != Some(1) && clicked(&Button::new(Word::plain(tl!("Switch Row/Column"))).show(ui)) {
                        model.cells = transpose(&model.cells);
                        changed = true;
                    }
                });
                if changed {
                    fields.set("grid", FieldValue::Json(json!(model.cells)));
                }
            })
            .output
    })
    .full_width();
    // The rows are built on each pass, so their translated labels follow a language switch.
    HostedParamDialog::new(ctx, "chartData", fields, move |fields| {
        let rows = vec![
            Param::new("id", "", ParamKind::int(None, None, i64::from(id.0))).shown(false),
            Param::new("xy", "", ParamKind::int(None, None, 0)).shown(false),
            Param::read_only_text("hint", "", Word::plain(hint)).full_width(),
            grid.clone(),
        ];
        ParamDialog::new("chartData", Word::plain(tl!("Chart Data")), rows)
            .values(Bind::bound(fields))
            .layout(ParamLayout::Document)
            .caption_column(true)
    })
}

/// Applies the confirmed sheet to its chart, returning any command refusal to the held form.
pub(crate) fn finish(app: &mut crate::SlideApp, result: &ParamResult, _host: &mut DialogHost) -> Result<(), String> {
    let Some(id) = result.fields.int("id") else { return Ok(()) };
    let cells = grid_value(&result.fields)?;
    // A scatter chart whose series share their X values: the first column holds those, not categories.
    let xy = result.fields.int("xy") == Some(1);
    let first_column = || cells.iter().skip(1).map(|row| row.first().cloned().unwrap_or_default());
    let categories: Vec<String> = if xy { Vec::new() } else { first_column().collect() };
    let x_values: Vec<Option<f64>> = if xy { first_column().map(|cell| cell.trim().parse::<f64>().ok()).collect() } else { Vec::new() };
    let series: Vec<_> = cells
        .first()
        .into_iter()
        .flatten()
        .skip(1)
        .enumerate()
        .map(|(at, name)| {
            let values: Vec<_> = cells.iter().skip(1).map(|row| row.get(at + 1).and_then(|cell| cell.trim().parse::<f64>().ok())).collect();
            if xy { json!({"name": name, "values": values, "xValues": x_values}) } else { json!({"name": name, "values": values}) }
        })
        .collect();
    let mut params = json!({"id": id, "series": series});
    if !xy {
        params["categories"] = json!(categories);
    }
    app.run("chart.data", params).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet() -> Vec<Vec<String>> {
        [["", "Sales", "Costs"], ["Q1", "10", "4"], ["Q2", "12", "5"], ["Q3", "9", "6"]]
            .iter()
            .map(|r| r.iter().map(|c| (*c).to_owned()).collect())
            .collect()
    }

    fn block(rows: (usize, usize), columns: (usize, usize)) -> Vec<Block> {
        vec![Block { rows, columns }]
    }

    #[test]
    fn a_pasted_block_lands_at_the_cell_and_grows_the_sheet() {
        let mut cells = sheet();
        assert!(paste(&mut cells, (3, 1), "7\t8\t9\n1\t2\t3\n"));
        assert_eq!(cells[3][1..], ["7", "8", "9"], "overwrites from the active cell, growing a column");
        assert_eq!(cells[4][1..], ["1", "2", "3"], "and a row");
        assert!(cells.iter().all(|r| r.len() == cells[0].len()), "every row stays as wide as the sheet");
        assert_eq!(cells[1][1], "10", "cells outside the block stay");
        assert!(!paste(&mut cells, (3, 1), "7"), "the same text again changes nothing");
    }

    #[test]
    fn a_huge_paste_stops_at_the_limits() {
        let mut cells = sheet();
        let wide = vec!["x"; 300].join("\t");
        let text = vec![wide; 3000].join("\n");
        paste(&mut cells, (0, 0), &text);
        assert!(cells.len() <= MAX_ROWS && cells.iter().all(|r| r.len() <= MAX_COLUMNS));
    }

    #[test]
    fn copy_and_clear_cover_the_selected_cells() {
        let mut cells = sheet();
        let b = block((1, 2), (1, 2));
        assert_eq!(copy_text(&cells, &b), "10\t4\n12\t5");
        assert!(clear(&mut cells, &b));
        assert_eq!(copy_text(&cells, &b), "\t\n\t");
        assert_eq!(cells[3][1], "9", "outside the selection nothing is cleared");
    }

    #[test]
    fn rows_and_series_go_but_the_headers_stay() {
        let mut cells = sheet();
        assert!(!remove_rows(&mut cells, &block((0, 0), (0, 2))), "the series-name row is not removable");
        assert!(remove_rows(&mut cells, &block((1, 2), (0, 0))));
        assert_eq!(cells.len(), 2);
        assert_eq!(cells[1][0], "Q3");
        let mut cells = sheet();
        assert!(!remove_series(&mut cells, &block((0, 3), (0, 0))), "the category column is not removable");
        assert!(remove_series(&mut cells, &block((0, 0), (1, 1))));
        assert_eq!(cells[0], ["", "Costs"]);
    }

    #[test]
    fn switching_row_and_column_twice_gives_the_sheet_back() {
        let cells = sheet();
        let swapped = transpose(&cells);
        assert_eq!((swapped.len(), swapped[0].len()), (3, 4));
        assert_eq!(swapped[1], ["Sales", "10", "12", "9"]);
        assert_eq!(transpose(&swapped), cells);
    }

    #[test]
    fn switch_row_column_in_the_dialog_swaps_the_charts_series_and_categories() {
        use egui_kittest::kittest::Queryable;
        let mut session = deckcraft_engine::Session::with_new();
        session.execute("slide.new", &json!({"layout": "blank"})).unwrap();
        session.execute("insert.chart", &json!({})).unwrap();
        let mut h = crate::test_harness::harness(session, crate::Services::default());
        h.run_steps(3);
        let chart = |h: &egui_kittest::Harness<'_, crate::SlideApp>| {
            let doc = &h.state().session.active().unwrap().doc;
            let slide = &doc.slides[h.state().session.active().unwrap().selection.slide];
            slide.shapes.iter().find_map(|s| match &s.kind {
                deckcraft_model::ShapeKind::Chart(c) => Some((c.categories.len(), c.series.len())),
                _ => None,
            })
        };
        let (categories, series) = chart(&h).expect("a chart");
        assert!(categories != series, "the sample chart is not square: {categories}x{series}");
        let ctx = h.ctx.clone();
        crate::dialogs::control(h.state_mut(), &ctx, "ui.dialog.open", &json!({"id": "chartData"})).unwrap().unwrap();
        h.run_steps(3);
        h.get_by_label("Switch Row/Column").click();
        h.run_steps(3);
        let ctx = h.ctx.clone();
        crate::dialogs::control(h.state_mut(), &ctx, "ui.dialog.confirm", &json!({"dialog": "top"})).unwrap().unwrap();
        h.run_steps(3);
        assert_eq!(chart(&h), Some((series, categories)), "rows and columns traded places");
    }

    /// A scatter chart's X values show in the first column and come back from it: before, the
    /// dialog showed categories there and left the points' X as they were, whatever was typed.
    #[test]
    fn a_scatter_chart_edits_its_x_values_in_the_first_column() {
        use egui_kittest::kittest::Queryable;
        let mut session = deckcraft_engine::Session::with_new();
        session.execute("slide.new", &json!({"layout": "blank"})).unwrap();
        session.execute("insert.chart", &json!({})).unwrap();
        session.execute("chart.type", &json!({"type": "scatter"})).unwrap();
        session
            .execute(
                "chart.data",
                &json!({"series": [{"name": "A", "values": [1, 4, 9], "xValues": [1, 2, 3]}, {"name": "B", "values": [2, 3, 5], "xValues": [1, 2, 3]}]}),
            )
            .unwrap();
        let mut h = crate::test_harness::harness(session, crate::Services::default());
        h.run_steps(3);
        let xs = |h: &egui_kittest::Harness<'_, crate::SlideApp>| {
            let doc = &h.state().session.active().unwrap().doc;
            let slide = &doc.slides[h.state().session.active().unwrap().selection.slide];
            slide.shapes.iter().find_map(|s| match &s.kind {
                deckcraft_model::ShapeKind::Chart(c) => Some(c.series.iter().map(|s| s.x_values.clone()).collect::<Vec<_>>()),
                _ => None,
            })
        };
        let before = xs(&h).expect("a chart");
        assert_eq!(before[0], [Some(1.0), Some(2.0), Some(3.0)]);
        let ctx = h.ctx.clone();
        crate::dialogs::control(h.state_mut(), &ctx, "ui.dialog.open", &json!({"id": "chartData"})).unwrap().unwrap();
        h.run_steps(3);
        // The dialog wrote its sheet from the X column: swapping rows and columns would lose it, so only confirm.
        h.get_by_label("+ Row").click();
        h.run_steps(3);
        let ctx = h.ctx.clone();
        crate::dialogs::control(h.state_mut(), &ctx, "ui.dialog.confirm", &json!({"dialog": "top"})).unwrap().unwrap();
        h.run_steps(3);
        let after = xs(&h).expect("a chart");
        assert_eq!(after[0][..3], before[0][..], "the X values survive the round trip");
        assert_eq!(after[1][..3], before[1][..], "for every series");
        assert_eq!(after[0].len(), 4, "the added row has a (blank) X of its own");
    }
}
