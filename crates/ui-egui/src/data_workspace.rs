//! GridCraft DATA module integration workspace for TANIT.
//! Renders native spreadsheet grid with infinite virtualized scrolling, formula bar,
//! complete GridCraft ribbons for all tabs, and live bidirectional CAD parameter synchronization.

use egui::{Align2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use gridcraft_core::{CellRef, Value};
use gridcraft_model::{Cell, Formula, Sheet};
use std::sync::Arc;
use tanit_theme::Tokens;
use tanit_views::ViewKind;

use crate::SolveApp;
use crate::ui_kit::BackingTooltipExt as _;

#[derive(Clone, Debug)]
pub enum DataDialog {
    PasteSpecial { option: usize },
    InsertCells { option: usize },
    DeleteCells { option: usize },
    NewComment { text: String, is_note: bool },
    PickList { options: Vec<String> },
    DefineName { name: String },
    InsertLink { url: String },
    FormatCells { tab: usize, num_fmt: String, align_h: u8, bold: bool, italic: bool, fill_hex: String },
}

#[derive(Clone, Debug)]
pub struct DataWorkspaceState {
    pub selected_cell: CellRef,
    pub selection_end: Option<CellRef>,
    pub formula_text: String,
    pub active_tab: String,
    pub is_editing: bool,
    pub zoom_level: f32,
    pub params_synced: bool,
    pub show_browser: bool,
    pub col_widths: std::collections::BTreeMap<u32, f32>,
    pub row_heights: std::collections::BTreeMap<u32, f32>,
    pub last_border: String,
    pub last_fill: String,
    pub last_font_color: String,
    pub format_painter_style: Option<gridcraft_model::StyleId>,
    pub format_painter_sticky: bool,
    // Context Menu & Dialog State
    pub context_menu_pos: Option<egui::Pos2>,
    pub context_menu_frame: u64,
    pub active_dialog: Option<DataDialog>,
    // View Options
    pub show_ruler: bool,
    pub show_formula_bar: bool,
    pub show_gridlines: bool,
    pub show_headings: bool,
    pub show_animations: bool,
    pub display_theme: String,
    pub interface_size: String,
    pub interface_lang: String,
}

impl Default for DataWorkspaceState {
    fn default() -> Self {
        Self {
            selected_cell: CellRef::new(4, 2), // Row 5, Col C (0-indexed: row 4, col 2 -> C5)
            selection_end: None,
            formula_text: String::new(),
            active_tab: "Home".into(),
            is_editing: false,
            zoom_level: 1.0,
            params_synced: false,
            show_browser: true,
            col_widths: Default::default(),
            row_heights: Default::default(),
            last_border: "bottom".into(),
            last_fill: "#FFFF00".into(),
            last_font_color: "#C00000".into(),
            format_painter_style: None,
            format_painter_sticky: false,
            context_menu_pos: None,
            context_menu_frame: 0,
            active_dialog: None,
            show_ruler: true,
            show_formula_bar: true,
            show_gridlines: true,
            show_headings: true,
            show_animations: true,
            display_theme: "Dark".into(),
            interface_size: "Auto".into(),
            interface_lang: "English".into(),
        }
    }
}

/// Converts column index `col` (0-based) to Excel-style column name (`0 -> A`, `25 -> Z`, `26 -> AA`, etc.).
pub fn col_to_name(mut col: u32) -> String {
    let mut name = String::new();
    loop {
        let rem = (col % 26) as u8;
        name.insert(0, (b'A' + rem) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    name
}

/// Return a mutable reference to the active DATA document's workbook (or fall back to the
/// CAD document's embedded spreadsheet when no DATA project document is active).
pub(crate) fn active_workbook_mut(app: &mut SolveApp) -> &mut gridcraft_model::Workbook {
    let active_is_data = app.project.active_document().is_some_and(|d| d.environment == tanit_engine::doc::project_model::EnvironmentKind::Data);
    if active_is_data
        && let Some(doc) = app.project.active_document_mut()
        && let Some(wb) = doc.workbook_mut()
    {
        return wb;
    }
    Arc::make_mut(&mut app.session.doc).ensure_spreadsheet()
}

pub(crate) fn active_workbook(app: &SolveApp) -> Option<&gridcraft_model::Workbook> {
    if let Some(doc) = app.project.active_document()
        && doc.environment == tanit_engine::doc::project_model::EnvironmentKind::Data
        && let Some(wb) = doc.workbook()
    {
        return Some(wb.as_ref());
    }
    app.session.doc.spreadsheet.as_deref()
}

pub fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    if app.docs.views.active().kind != ViewKind::Data {
        return;
    }

    let tk = Tokens::get();
    let full_rect = ui.max_rect();
    let cards = crate::toolbar::shell_cards(app, full_rect);
    let top_y = if cards.bottom > full_rect.min.y { cards.bottom } else { full_rect.min.y };
    let bottom_y = if crate::status_bar::shown(app) {
        let z = ui.ctx().zoom_factor();
        let scale = z.min(0.75);
        let sb_scale = scale / z;
        let sb_height = (crate::status_bar::height(app) * sb_scale).min(full_rect.height().max(0.0));
        full_rect.max.y - sb_height
    } else {
        full_rect.max.y
    };
    let rect = Rect::from_min_max(egui::pos2(full_rect.min.x, top_y), egui::pos2(full_rect.max.x, bottom_y));
    ui.allocate_rect(rect, Sense::hover());

    let mut state = app.data_workspace_state.take().unwrap_or_default();

    // Auto-populate CAD parameters into spreadsheet if not yet synced
    if !state.params_synced {
        sync_cad_parameters_to_sheet(app);
        state.params_synced = true;
    }

    let wb = active_workbook_mut(app);

    if wb.sheets.is_empty() {
        wb.sheets.push(Arc::new(Sheet::new("Sheet1")));
    }

    let active_sheet_idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet_arc = &wb.sheets[active_sheet_idx];

    // Sync formula text if not currently editing
    if !state.is_editing {
        state.formula_text = sheet_arc.input_text(state.selected_cell);
    }

    let mut builder = egui::UiBuilder::new();
    builder.max_rect = Some(rect);
    let mut main_ui = ui.new_child(builder);

    main_ui.painter().rect_filled(rect, 0.0, tk.panel);

    let formula_bar_height = if state.show_formula_bar { 28.0 } else { 0.0 };

    let formula_rect = Rect::from_min_size(rect.min, vec2(rect.width(), formula_bar_height));
    let grid_and_browser_rect = Rect::from_min_max(rect.min + vec2(0.0, formula_bar_height), rect.max);

    let (browser_rect, grid_rect) = if state.show_browser {
        let browser_w = 260.0_f32.min(grid_and_browser_rect.width() * 0.3);
        let b_rect =
            Rect::from_min_max(grid_and_browser_rect.min, egui::pos2(grid_and_browser_rect.min.x + browser_w, grid_and_browser_rect.bottom()));
        let g_rect = Rect::from_min_max(egui::pos2(grid_and_browser_rect.min.x + browser_w, grid_and_browser_rect.min.y), grid_and_browser_rect.max);
        (Some(b_rect), g_rect)
    } else {
        (None, grid_and_browser_rect)
    };

    // 1. GridCraft Formula Bar & Name Box
    let mut value_changed = false;
    if state.show_formula_bar {
        render_formula_bar(app, &mut main_ui, formula_rect, &mut state, &mut value_changed, &tk);
    }

    // 2. Original Browser Tree Pane (stacked/snapped to the left side)
    if let Some(b_rect) = browser_rect {
        let mut browser_builder = egui::UiBuilder::new();
        browser_builder.max_rect = Some(b_rect);
        let mut browser_ui = main_ui.new_child(browser_builder);
        browser_ui.painter().rect_filled(b_rect, 0.0, tk.panel);
        browser_ui.painter().line_segment([b_rect.right_top(), b_rect.right_bottom()], Stroke::new(1.0, tk.border));

        egui::ScrollArea::vertical().id_salt("data_browser_scroll").show(&mut browser_ui, |ui| {
            ui.add_space(4.0);
            crate::browser::panel_contents(app, ui);
        });
    }

    // 3. Native Spreadsheet Grid with Infinite Virtualized Scroll
    render_grid(app, &mut main_ui, grid_rect, &mut state, &mut value_changed, &tk);

    if value_changed {
        recalculate_and_sync(app, state.selected_cell);
    }

    app.data_workspace_state = Some(state);
}

/// Automatically populates existing CAD document parameters into Row 1..N of active sheet.
pub(crate) fn sync_cad_parameters_to_sheet(app: &mut SolveApp) {
    let (values_map, _) = app.session.doc.param_values();
    let params_clone = app.session.doc.params.clone();

    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        wb.sheets.push(Arc::new(Sheet::new("Sheet1")));
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    // Row 1: Headers
    sheet.set_value(CellRef::new(0, 0), Value::Text("Parameter".into()));
    sheet.set_value(CellRef::new(0, 1), Value::Text("Expression".into()));
    sheet.set_value(CellRef::new(0, 2), Value::Text("Value".into()));
    sheet.set_value(CellRef::new(0, 3), Value::Text("Unit".into()));
    sheet.set_value(CellRef::new(0, 4), Value::Text("Description".into()));

    // Rows 2..N: CAD Parameters
    for (i, param) in params_clone.iter().enumerate() {
        let r = (i + 1) as u32;
        sheet.set_value(CellRef::new(r, 0), Value::Text(param.name.clone().into()));
        sheet.set_value(CellRef::new(r, 1), Value::Text(param.expr.clone().into()));

        let eval_val = values_map.get(&param.name).map_or(Value::Empty, |pv| Value::Number(pv.v));
        sheet.set_value(CellRef::new(r, 2), eval_val);
        sheet.set_value(CellRef::new(r, 3), Value::Text(param.unit.clone().into()));
        sheet.set_value(CellRef::new(r, 4), Value::Text(param.comment.clone().into()));
    }
}

fn recalculate_and_sync(app: &mut SolveApp, cell: CellRef) {
    let wb = active_workbook_mut(app);
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));

    let (text, is_param_row) = {
        let sheet = &wb.sheets[idx];
        let txt = sheet.input_text(cell);
        let param_name_val = if cell.row > 0 && (cell.col == 1 || cell.col == 2) {
            match sheet.value(CellRef::new(cell.row, 0)) {
                Value::Text(ref t) => Some(t.to_string()),
                _ => None,
            }
        } else {
            None
        };
        (txt, param_name_val)
    };

    if text.starts_with('=') {
        let val = gridcraft_calc::evaluate(wb, idx, cell, &text);
        let sheet = Arc::make_mut(&mut wb.sheets[idx]);
        sheet.set_value(cell, val);
    }

    let param_update = if let Some(p_name) = is_param_row
        && !p_name.is_empty()
    {
        let unit_str = match wb.sheets[idx].value(CellRef::new(cell.row, 3)) {
            Value::Text(u) => Some(u.to_string()),
            _ => None,
        };
        let comment_str = match wb.sheets[idx].value(CellRef::new(cell.row, 4)) {
            Value::Text(c) => Some(c.to_string()),
            _ => None,
        };
        Some((p_name, text, unit_str, comment_str))
    } else {
        None
    };

    if let Some((p_name, text, unit_str, comment_str)) = param_update {
        let doc = Arc::make_mut(&mut app.session.doc);
        let _ = doc.set_param(&p_name, &text, unit_str.as_deref(), comment_str.as_deref());
    }

    let rev = app.session.revision;
    app.session.invalidate_view(rev);
}

fn set_cell_text(app: &mut SolveApp, cell_ref: CellRef, text: &str) {
    let wb = active_workbook_mut(app);
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);
    let parsed = gridcraft_core::parse::parse_input(text, wb.date_system);

    if text.starts_with('=') {
        sheet.set_cell(cell_ref, Cell::formula(Formula::new(text)));
    } else {
        sheet.set_value(cell_ref, parsed.value);
    }
}

fn render_formula_bar(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect, state: &mut DataWorkspaceState, value_changed: &mut bool, tk: &Tokens) {
    ui.painter().rect_filled(rect, 0.0, tk.toolbar);
    ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, tk.border));

    let cell_name = state.selected_cell.to_string();
    let mut builder = egui::UiBuilder::new();
    builder.max_rect = Some(rect);
    let mut f_ui = ui.new_child(builder);

    f_ui.horizontal(|ui| {
        ui.add_space(8.0);

        // Browser toggle button on the left of the cell name
        if ui.button(if state.show_browser { "Browser ▾" } else { "Browser ▸" }).backing_on_hover_text("Toggle Model Browser Tree").clicked() {
            state.show_browser = !state.show_browser;
        }
        ui.add_space(8.0);

        // Name Box Dropdown (e.g. Q8 ˅)
        let name_box_text = format!("{cell_name} ˅");
        ui.add_sized(vec2(60.0, 20.0), egui::Label::new(egui::RichText::new(&name_box_text).strong().color(tk.accent)));

        ui.painter().vline(ui.cursor().min.x, (rect.top() + 4.0)..=(rect.bottom() - 4.0), Stroke::new(1.0, tk.border));
        ui.add_space(4.0);

        if ui.button("✕").backing_on_hover_text("Cancel edit").clicked() {
            state.is_editing = false;
        }
        if ui.button("✓").backing_on_hover_text("Apply formula").clicked() {
            set_cell_text(app, state.selected_cell, &state.formula_text);
            state.is_editing = false;
            *value_changed = true;
        }
        ui.label(egui::RichText::new("fx").italics().strong().color(tk.text));
        ui.add_space(4.0);

        // Formula Edit Line
        let response = ui.add_sized(vec2(ui.available_width() - 10.0, 20.0), egui::TextEdit::singleline(&mut state.formula_text));

        if response.gained_focus() {
            state.is_editing = true;
        }

        if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            set_cell_text(app, state.selected_cell, &state.formula_text);
            state.is_editing = false;
            *value_changed = true;
        }
    });
}

fn render_grid(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect, state: &mut DataWorkspaceState, value_changed: &mut bool, tk: &Tokens) {
    ui.painter().rect_filled(rect, 0.0, tk.panel);

    let default_col_w = (80.0 * state.zoom_level).max(40.0);
    let default_row_h = (22.0 * state.zoom_level).max(16.0);
    let header_w = 40.0;
    let header_h = 24.0;

    let default_wb;
    let wb = match active_workbook(app) {
        Some(wb) => wb,
        None => {
            default_wb = gridcraft_model::Workbook::default();
            &default_wb
        }
    };
    let active_sheet_idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = &wb.sheets[active_sheet_idx];

    // Handle Keyboard Navigation & In-Cell Editing Start
    ui.input(|i| {
        if !state.is_editing {
            if i.key_pressed(egui::Key::ArrowDown) {
                state.selected_cell = CellRef::new(state.selected_cell.row + 1, state.selected_cell.col);
            } else if i.key_pressed(egui::Key::ArrowUp) && state.selected_cell.row > 0 {
                state.selected_cell = CellRef::new(state.selected_cell.row - 1, state.selected_cell.col);
            } else if i.key_pressed(egui::Key::ArrowRight) {
                state.selected_cell = CellRef::new(state.selected_cell.row, state.selected_cell.col + 1);
            } else if i.key_pressed(egui::Key::ArrowLeft) && state.selected_cell.col > 0 {
                state.selected_cell = CellRef::new(state.selected_cell.row, state.selected_cell.col - 1);
            } else if i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::F2) {
                state.is_editing = true;
                state.formula_text = sheet.input_text(state.selected_cell);
            } else {
                for event in &i.events {
                    if let egui::Event::Text(text) = event
                        && !text.is_empty()
                        && text.chars().all(|c| !c.is_control())
                    {
                        state.is_editing = true;
                        state.formula_text = text.clone();
                        break;
                    }
                }
            }
        }
    });

    let mut pending_commit: Option<(CellRef, String)> = None;
    let mut pending_fp: Option<(CellRef, gridcraft_model::StyleId)> = None;

    // Virtualized Infinite Scroll Area
    let total_virtual_cols: u32 = 16_384;
    let total_virtual_rows: u32 = 100_000;

    let max_cached_col = state.col_widths.keys().copied().max().unwrap_or(0);
    let mut total_w = 0.0;
    let cached_max = max_cached_col.min(total_virtual_cols);
    for i in 0..cached_max {
        total_w += *state.col_widths.get(&i).unwrap_or(&default_col_w);
    }
    total_w += (total_virtual_cols - cached_max) as f32 * default_col_w;

    let max_cached_row = state.row_heights.keys().copied().max().unwrap_or(0);
    let mut total_h = 0.0;
    let cached_max_r = max_cached_row.min(total_virtual_rows);
    for i in 0..cached_max_r {
        total_h += *state.row_heights.get(&i).unwrap_or(&default_row_h);
    }
    total_h += (total_virtual_rows - cached_max_r) as f32 * default_row_h;

    let content_size = vec2(header_w + total_w, header_h + total_h);

    let mut builder = egui::UiBuilder::new();
    builder.max_rect = Some(rect);
    let mut grid_child = ui.new_child(builder);

    egui::ScrollArea::both().id_salt("gridcraft_infinite_scroll").auto_shrink([false, false]).show(&mut grid_child, |ui| {
        ui.set_min_size(content_size);
        let view_rect = ui.clip_rect();
        let scroll_offset = vec2((view_rect.min.x - ui.min_rect().min.x).max(0.0), (view_rect.min.y - ui.min_rect().min.y).max(0.0));

        // Find start_col
        let mut start_col = 0;
        let mut accum_x = 0.0;
        while start_col < total_virtual_cols {
            let w = *state.col_widths.get(&start_col).unwrap_or(&default_col_w);
            if accum_x + w > scroll_offset.x {
                break;
            }
            accum_x += w;
            start_col += 1;
        }

        // Find start_row
        let mut start_row = 0;
        let mut accum_y = 0.0;
        while start_row < total_virtual_rows {
            let h = *state.row_heights.get(&start_row).unwrap_or(&default_row_h);
            if accum_y + h > scroll_offset.y {
                break;
            }
            accum_y += h;
            start_row += 1;
        }

        let mut end_col = start_col;
        let mut span_x = 0.0;
        while end_col < total_virtual_cols && span_x < view_rect.width() + 200.0 {
            span_x += *state.col_widths.get(&end_col).unwrap_or(&default_col_w);
            end_col += 1;
        }
        end_col = (end_col + 2).min(total_virtual_cols);

        let mut end_row = start_row;
        let mut span_y = 0.0;
        while end_row < total_virtual_rows && span_y < view_rect.height() + 200.0 {
            span_y += *state.row_heights.get(&end_row).unwrap_or(&default_row_h);
            end_row += 1;
        }
        end_row = (end_row + 2).min(total_virtual_rows);

        let origin = ui.min_rect().min;

        // Precompute visible column X positions
        let mut col_x = Vec::with_capacity((end_col - start_col) as usize);
        let mut cur_x = origin.x + header_w;
        for i in 0..start_col {
            cur_x += *state.col_widths.get(&i).unwrap_or(&default_col_w);
        }
        for c in start_col..end_col {
            col_x.push(cur_x);
            cur_x += *state.col_widths.get(&c).unwrap_or(&default_col_w);
        }

        // Precompute visible row Y positions
        let mut row_y = Vec::with_capacity((end_row - start_row) as usize);
        let mut cur_y = origin.y + header_h;
        for i in 0..start_row {
            cur_y += *state.row_heights.get(&i).unwrap_or(&default_row_h);
        }
        for r in start_row..end_row {
            row_y.push(cur_y);
            cur_y += *state.row_heights.get(&r).unwrap_or(&default_row_h);
        }

        // Selection range bounds calculation
        let (sel_min_r, sel_max_r, sel_min_c, sel_max_c) = match state.selection_end {
            Some(end) => (
                state.selected_cell.row.min(end.row),
                state.selected_cell.row.max(end.row),
                state.selected_cell.col.min(end.col),
                state.selected_cell.col.max(end.col),
            ),
            None => (state.selected_cell.row, state.selected_cell.row, state.selected_cell.col, state.selected_cell.col),
        };

        let is_primary_down = ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary));
        let is_secondary_down = ui.input(|i| i.pointer.button_down(egui::PointerButton::Secondary));
        let primary_pressed = ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary));
        let secondary_pressed = ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary));
        let secondary_released = ui.input(|i| i.pointer.button_released(egui::PointerButton::Secondary));
        let pointer_pos = ui.input(|i| i.pointer.interact_pos());

        let grid_top_left = pos2(rect.min.x + header_w, rect.min.y + header_h);
        if let Some(pos) = pointer_pos {
            if rect.contains(pos) && pos.x >= grid_top_left.x && pos.y >= grid_top_left.y {
                if let Some(hovered_cell) =
                    pos_to_cell(pos, grid_top_left, scroll_offset, &state.col_widths, &state.row_heights, default_col_w, default_row_h)
                {
                    let shift_held = ui.input(|i| i.modifiers.shift);
                    if primary_pressed {
                        if shift_held {
                            state.selection_end = Some(hovered_cell);
                        } else {
                            if state.is_editing && state.selected_cell != hovered_cell {
                                pending_commit = Some((state.selected_cell, state.formula_text.clone()));
                            }
                            state.selected_cell = hovered_cell;
                            state.selection_end = None;
                            state.is_editing = false;
                            state.formula_text = sheet.input_text(hovered_cell);
                        }
                    } else if secondary_pressed {
                        let is_in_sel = hovered_cell.row >= sel_min_r
                            && hovered_cell.row <= sel_max_r
                            && hovered_cell.col >= sel_min_c
                            && hovered_cell.col <= sel_max_c;
                        if !is_in_sel {
                            if state.is_editing {
                                pending_commit = Some((state.selected_cell, state.formula_text.clone()));
                            }
                            state.selected_cell = hovered_cell;
                            state.selection_end = None;
                            state.is_editing = false;
                            state.formula_text = sheet.input_text(hovered_cell);
                        }
                    } else if (is_primary_down || is_secondary_down) && !state.is_editing {
                        if hovered_cell != state.selected_cell {
                            state.selection_end = Some(hovered_cell);
                        }
                    }

                    if secondary_released {
                        state.context_menu_pos = Some(pos);
                        state.context_menu_frame = ui.ctx().cumulative_frame_nr();
                    }
                }
            }
        }

        // 1. Paint Cells in Visible Range
        for (r_idx, r) in (start_row..end_row).enumerate() {
            let y = row_y[r_idx];
            let rh = *state.row_heights.get(&r).unwrap_or(&default_row_h);

            for (c_idx, c) in (start_col..end_col).enumerate() {
                let cx = col_x[c_idx];
                let cw = *state.col_widths.get(&c).unwrap_or(&default_col_w);
                let cell_rect = Rect::from_min_size(pos2(cx, y), vec2(cw, rh));
                if !view_rect.intersects(cell_rect) {
                    continue;
                }

                let cell_ref = CellRef::new(r, c);
                let is_selected = state.selected_cell == cell_ref;
                let is_in_selection = r >= sel_min_r && r <= sel_max_r && c >= sel_min_c && c <= sel_max_c;
                let is_editing_this = is_selected && state.is_editing;

                let cell_response = ui.interact(cell_rect, ui.scope_id().with((r, c)), Sense::click_and_drag());

                if cell_response.secondary_clicked() {
                    state.context_menu_pos = ui.input(|i| i.pointer.interact_pos());
                    state.context_menu_frame = ui.ctx().cumulative_frame_nr();
                }

                if cell_response.clicked() {
                    let shift_held = ui.input(|i| i.modifiers.shift);
                    if shift_held {
                        state.selection_end = Some(cell_ref);
                    } else {
                        // Check if format painter is active
                        if let Some(fp_style) = state.format_painter_style {
                            pending_fp = Some((cell_ref, fp_style));
                            if !state.format_painter_sticky {
                                state.format_painter_style = None;
                            }
                        }

                        if is_selected && !state.is_editing {
                            state.is_editing = true;
                            state.formula_text = sheet.input_text(cell_ref);
                        } else {
                            if state.is_editing {
                                pending_commit = Some((state.selected_cell, state.formula_text.clone()));
                            }
                            state.selected_cell = cell_ref;
                            state.selection_end = None;
                            state.is_editing = false;
                            state.formula_text = sheet.input_text(cell_ref);
                        }
                    }
                }
                if cell_response.double_clicked() {
                    state.selected_cell = cell_ref;
                    state.selection_end = None;
                    state.is_editing = true;
                    state.formula_text = sheet.input_text(cell_ref);
                }

                let is_header_row = r == 0;
                let style_id = sheet.style_id(cell_ref);
                let style = wb.styles.get(style_id);

                if is_editing_this {
                    let edit_rect = cell_rect.shrink(2.0);
                    let text_edit = egui::TextEdit::singleline(&mut state.formula_text);
                    let edit_response = ui.put(edit_rect, text_edit);
                    edit_response.request_focus();

                    if edit_response.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        pending_commit = Some((state.selected_cell, state.formula_text.clone()));
                        state.is_editing = false;
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        state.is_editing = false;
                        state.formula_text = sheet.input_text(state.selected_cell);
                    }
                } else {
                    let painter = ui.painter();
                    // Fill cell background from cell style or selection
                    let fill_color = match style.fill.fg {
                        gridcraft_model::Color::Rgb(rgb) => {
                            let r = ((rgb >> 16) & 0xFF) as u8;
                            let g = ((rgb >> 8) & 0xFF) as u8;
                            let b = (rgb & 0xFF) as u8;
                            Some(egui::Color32::from_rgb(r, g, b))
                        }
                        gridcraft_model::Color::Theme(_, _) => style.fill.fg.resolve(&wb.theme).map(|[r, g, b]| egui::Color32::from_rgb(r, g, b)),
                        gridcraft_model::Color::Auto => None,
                    };

                    let is_multi_selection = state.selection_end.is_some_and(|end| end != state.selected_cell);

                    if let Some(fc) = fill_color {
                        painter.rect_filled(cell_rect, 0.0, fc);
                    } else if is_multi_selection && cell_ref == state.selected_cell {
                        // Keep top-left active anchor cell un-tinted (white) as in standard spreadsheets
                        painter.rect_filled(cell_rect, 0.0, egui::Color32::WHITE);
                    } else if is_in_selection {
                        painter.rect_filled(cell_rect, 0.0, tk.accent_soft);
                    } else if is_header_row {
                        painter.rect_filled(cell_rect, 0.0, tk.panel_header);
                    }

                    if state.show_gridlines {
                        painter.rect_stroke(cell_rect, 0.0, Stroke::new(1.0, tk.border), StrokeKind::Middle);
                    }

                    if is_in_selection {
                        if r == sel_min_r {
                            painter.line_segment([cell_rect.left_top(), cell_rect.right_top()], Stroke::new(2.0, tk.accent));
                        }
                        if r == sel_max_r {
                            painter.line_segment([cell_rect.left_bottom(), cell_rect.right_bottom()], Stroke::new(2.0, tk.accent));
                        }
                        if c == sel_min_c {
                            painter.line_segment([cell_rect.left_top(), cell_rect.left_bottom()], Stroke::new(2.0, tk.accent));
                        }
                        if c == sel_max_c {
                            painter.line_segment([cell_rect.right_top(), cell_rect.right_bottom()], Stroke::new(2.0, tk.accent));
                        }
                        if r == sel_max_r && c == sel_max_c {
                            let handle_rect = Rect::from_center_size(cell_rect.right_bottom(), vec2(6.0, 6.0));
                            painter.rect_filled(handle_rect, 1.0, tk.accent);
                        }
                    }

                    // Custom cell borders
                    if !style.borders.left.is_none() {
                        let w = style.borders.left.style.width();
                        painter.line_segment([cell_rect.left_top(), cell_rect.left_bottom()], Stroke::new(w, tk.text));
                    }
                    if !style.borders.right.is_none() {
                        let w = style.borders.right.style.width();
                        painter.line_segment([cell_rect.right_top(), cell_rect.right_bottom()], Stroke::new(w, tk.text));
                    }
                    if !style.borders.top.is_none() {
                        let w = style.borders.top.style.width();
                        painter.line_segment([cell_rect.left_top(), cell_rect.right_top()], Stroke::new(w, tk.text));
                    }
                    if !style.borders.bottom.is_none() {
                        let w = style.borders.bottom.style.width();
                        painter.line_segment([cell_rect.left_bottom(), cell_rect.right_bottom()], Stroke::new(w, tk.text));
                    }

                    let val = sheet.value(cell_ref);
                    let num_fmt = gridcraft_numfmt::NumberFormat::parse(&style.num_fmt.0);
                    let formatted = gridcraft_numfmt::format_value(&val, &num_fmt, wb.date_system);
                    let display_str = formatted.text;

                    if !display_str.is_empty() {
                        let text_color = if let Some(c) = style.font.color.resolve(&wb.theme) {
                            egui::Color32::from_rgb(c[0], c[1], c[2])
                        } else if is_header_row {
                            tk.text_dim
                        } else {
                            tk.text
                        };

                        let font_size = (style.font.size * state.zoom_level).clamp(8.0, 72.0);
                        let font_id = egui::FontId::proportional(font_size);

                        let align_h = match style.align.h {
                            gridcraft_model::HAlign::Left => Align2::LEFT_CENTER,
                            gridcraft_model::HAlign::Center => Align2::CENTER_CENTER,
                            gridcraft_model::HAlign::Right => Align2::RIGHT_CENTER,
                            gridcraft_model::HAlign::General => match val {
                                Value::Number(_) => Align2::RIGHT_CENTER,
                                _ => Align2::LEFT_CENTER,
                            },
                            _ => Align2::LEFT_CENTER,
                        };

                        let text_pos = match align_h {
                            Align2::LEFT_CENTER => pos2(cell_rect.min.x + 4.0, cell_rect.center().y),
                            Align2::RIGHT_CENTER => pos2(cell_rect.max.x - 4.0, cell_rect.center().y),
                            _ => cell_rect.center(),
                        };

                        painter.text(text_pos, align_h, display_str, font_id, text_color);

                        if style.font.strike {
                            painter.line_segment(
                                [pos2(cell_rect.min.x + 4.0, cell_rect.center().y), pos2(cell_rect.max.x - 4.0, cell_rect.center().y)],
                                Stroke::new(1.0, text_color),
                            );
                        }
                        if style.font.underline != gridcraft_model::Underline::None {
                            painter.line_segment(
                                [pos2(cell_rect.min.x + 4.0, cell_rect.center().y + 6.0), pos2(cell_rect.max.x - 4.0, cell_rect.center().y + 6.0)],
                                Stroke::new(1.0, text_color),
                            );
                        }
                    }

                    // Render Comment Indicator (red triangle top-right)
                    if let Some(comment) = sheet.comments.get(&cell_ref) {
                        let top_right = cell_rect.right_top();
                        let p1 = top_right;
                        let p2 = pos2(top_right.x - 6.0, top_right.y);
                        let p3 = pos2(top_right.x, top_right.y + 6.0);
                        painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3], egui::Color32::RED, Stroke::NONE));
                        if cell_response.hovered() {
                            cell_response.clone().backing_on_hover_text(format!("{}: {}", comment.author, comment.text));
                        }
                    }
                }
            }
        }

        // 1.5 Paint Floating Objects (Shapes and Charts)
        for shape in &sheet.shapes {
            let anchor_col = shape.anchor.cell.col;
            let anchor_row = shape.anchor.cell.row;
            if anchor_col >= start_col && anchor_col < end_col && anchor_row >= start_row && anchor_row < end_row {
                let x_idx = (anchor_col - start_col) as usize;
                let y_idx = (anchor_row - start_row) as usize;
                if x_idx < col_x.len() && y_idx < row_y.len() {
                    let sx = col_x[x_idx] + shape.anchor.dx;
                    let sy = row_y[y_idx] + shape.anchor.dy;
                    let srect = Rect::from_min_size(pos2(sx, sy), vec2(shape.anchor.width, shape.anchor.height));
                    let painter = ui.painter();
                    let fill_c = egui::Color32::from_rgb(0x41, 0x8A, 0xB3);
                    let line_c = egui::Color32::from_rgb(0x1F, 0x4E, 0x79);
                    match shape.kind {
                        gridcraft_model::ShapeKind::Ellipse => {
                            painter.circle_filled(srect.center(), srect.width().min(srect.height()) * 0.5, fill_c);
                            painter.circle_stroke(srect.center(), srect.width().min(srect.height()) * 0.5, Stroke::new(1.5, line_c));
                        }
                        gridcraft_model::ShapeKind::RoundedRectangle => {
                            painter.rect_filled(srect, 6.0, fill_c);
                            painter.rect_stroke(srect, 6.0, Stroke::new(1.5, line_c), StrokeKind::Middle);
                        }
                        gridcraft_model::ShapeKind::Triangle => {
                            let p1 = pos2(srect.center().x, srect.top());
                            let p2 = pos2(srect.left(), srect.bottom());
                            let p3 = pos2(srect.right(), srect.bottom());
                            painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3], fill_c, Stroke::new(1.5, line_c)));
                        }
                        gridcraft_model::ShapeKind::Line => {
                            painter.line_segment([srect.left_top(), srect.right_bottom()], Stroke::new(2.0, line_c));
                        }
                        gridcraft_model::ShapeKind::Arrow => {
                            painter.line_segment([srect.left_center(), srect.right_center()], Stroke::new(2.0, line_c));
                        }
                        _ => {
                            painter.rect_filled(srect, 2.0, fill_c);
                            painter.rect_stroke(srect, 2.0, Stroke::new(1.5, line_c), StrokeKind::Middle);
                        }
                    }
                    if !shape.text.is_empty() {
                        painter.text(srect.center(), Align2::CENTER_CENTER, &shape.text, egui::FontId::proportional(12.0), egui::Color32::WHITE);
                    }
                }
            }
        }

        for chart in &sheet.charts {
            let anchor_col = chart.anchor.cell.col;
            let anchor_row = chart.anchor.cell.row;
            if anchor_col >= start_col && anchor_col < end_col && anchor_row >= start_row && anchor_row < end_row {
                let x_idx = (anchor_col - start_col) as usize;
                let y_idx = (anchor_row - start_row) as usize;
                if x_idx < col_x.len() && y_idx < row_y.len() {
                    let cx = col_x[x_idx] + chart.anchor.dx;
                    let cy = row_y[y_idx] + chart.anchor.dy;
                    let crect = Rect::from_min_size(pos2(cx, cy), vec2(chart.anchor.width, chart.anchor.height));
                    let painter = ui.painter();
                    painter.rect_filled(crect, 4.0, tk.panel);
                    painter.rect_stroke(crect, 4.0, Stroke::new(1.5, tk.accent), StrokeKind::Middle);

                    let title_text = chart.title.as_deref().unwrap_or("Chart");
                    let title_rect = Rect::from_min_size(crect.min, vec2(crect.width(), 24.0));
                    painter.rect_filled(title_rect, 4.0, tk.panel_header);
                    painter.text(title_rect.center(), Align2::CENTER_CENTER, title_text, egui::FontId::proportional(12.0), tk.text);

                    let body_rect =
                        Rect::from_min_max(pos2(crect.left() + 10.0, crect.top() + 30.0), pos2(crect.right() - 10.0, crect.bottom() - 10.0));
                    painter.rect_filled(body_rect, 2.0, tk.panel_header);

                    let bar_w = (body_rect.width() / 6.0).max(8.0);
                    let bar_heights = [0.4, 0.7, 0.5, 0.9, 0.3];
                    for (bi, &bh) in bar_heights.iter().enumerate() {
                        let bx = body_rect.left() + 10.0 + (bi as f32) * (bar_w + 6.0);
                        let bh_px = body_rect.height() * bh * 0.8;
                        let brect = Rect::from_min_size(pos2(bx, body_rect.bottom() - bh_px - 4.0), vec2(bar_w, bh_px));
                        painter.rect_filled(brect, 2.0, tk.accent);
                    }
                }
            }
        }

        // 2. Column Headers A..ZZ.. (with resize handles on right edges & click/drag selection)
        for (c_idx, c) in (start_col..end_col).enumerate() {
            let x = col_x[c_idx];
            let cw = *state.col_widths.get(&c).unwrap_or(&default_col_w);
            let c_rect = Rect::from_min_size(pos2(x, origin.y), vec2(cw, header_h));
            if !view_rect.intersects(c_rect) {
                continue;
            }

            let col_name = col_to_name(c);
            let is_col_sel = c >= sel_min_c && c <= sel_max_c;
            let bg = if is_col_sel { tk.accent_soft } else { tk.panel_header };
            let painter = ui.painter();
            painter.rect_filled(c_rect, 0.0, bg);
            painter.rect_stroke(c_rect, 0.0, Stroke::new(1.0, tk.border), StrokeKind::Middle);
            if state.show_headings {
                painter.text(c_rect.center(), Align2::CENTER_CENTER, col_name, egui::FontId::proportional(12.0), tk.text);
            }

            let c_resp = ui.interact(c_rect, ui.scope_id().with(("col_hdr", c)), Sense::click_and_drag());
            if c_resp.clicked() || c_resp.dragged() || (c_resp.hovered() && is_primary_down) {
                if c_resp.clicked() && !is_primary_down {
                    state.selected_cell = CellRef::new(0, c);
                    state.selection_end = Some(CellRef::new(999, c));
                } else {
                    state.selection_end = Some(CellRef::new(999, c));
                }
            }

            // Column resize handle on the right edge
            let handle_rect = Rect::from_min_size(pos2(c_rect.right() - 3.0, c_rect.top()), vec2(6.0, c_rect.height()));
            let handle_resp = ui.interact(handle_rect, ui.scope_id().with(("col_resize", c)), Sense::drag());
            if handle_resp.hovered() || handle_resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if handle_resp.dragged() {
                let new_w = (cw + handle_resp.drag_delta().x).clamp(20.0, 600.0);
                state.col_widths.insert(c, new_w);
            }
        }

        // 3. Row Headers 1..100000.. (with resize handles on bottom edges & click/drag selection)
        for (r_idx, r) in (start_row..end_row).enumerate() {
            let y = row_y[r_idx];
            let rh = *state.row_heights.get(&r).unwrap_or(&default_row_h);
            let r_rect = Rect::from_min_size(pos2(origin.x, y), vec2(header_w, rh));
            if !view_rect.intersects(r_rect) {
                continue;
            }

            let is_row_sel = r >= sel_min_r && r <= sel_max_r;
            let bg = if is_row_sel { tk.accent_soft } else { tk.panel_header };
            let painter = ui.painter();
            painter.rect_filled(r_rect, 0.0, bg);
            painter.rect_stroke(r_rect, 0.0, Stroke::new(1.0, tk.border), StrokeKind::Middle);
            if state.show_headings {
                painter.text(r_rect.center(), Align2::CENTER_CENTER, (r + 1).to_string(), egui::FontId::proportional(12.0), tk.text);
            }

            let r_resp = ui.interact(r_rect, ui.scope_id().with(("row_hdr", r)), Sense::click_and_drag());
            if r_resp.clicked() || r_resp.dragged() || (r_resp.hovered() && is_primary_down) {
                if r_resp.clicked() && !is_primary_down {
                    state.selected_cell = CellRef::new(r, 0);
                    state.selection_end = Some(CellRef::new(r, 49));
                } else {
                    state.selection_end = Some(CellRef::new(r, 49));
                }
            }

            // Row resize handle on the bottom edge
            let handle_rect = Rect::from_min_size(pos2(r_rect.left(), r_rect.bottom() - 3.0), vec2(r_rect.width(), 6.0));
            let handle_resp = ui.interact(handle_rect, ui.scope_id().with(("row_resize", r)), Sense::drag());
            if handle_resp.hovered() || handle_resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            if handle_resp.dragged() {
                let new_h = (rh + handle_resp.drag_delta().y).clamp(14.0, 300.0);
                state.row_heights.insert(r, new_h);
            }
        }

        // 4. Top-Left Header corner (Select All)
        {
            let painter = ui.painter();
            let corner_rect = Rect::from_min_size(origin, vec2(header_w, header_h));
            painter.rect_filled(corner_rect, 0.0, tk.panel_header);
            painter.rect_stroke(corner_rect, 0.0, Stroke::new(1.0, tk.border), StrokeKind::Middle);

            let corner_resp = ui.interact(corner_rect, ui.scope_id().with("hdr_corner"), Sense::click());
            if corner_resp.clicked() {
                state.selected_cell = CellRef::new(0, 0);
                state.selection_end = Some(CellRef::new(999, 49));
            }
        }
    });

    if let Some((cell, text)) = pending_commit {
        set_cell_text(app, cell, &text);
        *value_changed = true;
    }
    if let Some((target_cell, fp_style)) = pending_fp {
        let wb_mut = active_workbook_mut(app);
        if !wb_mut.sheets.is_empty() {
            let idx = wb_mut.active_sheet.get().min(wb_mut.sheets.len().saturating_sub(1));
            let sheet_mut = Arc::make_mut(&mut wb_mut.sheets[idx]);
            sheet_mut.set_style(target_cell, fp_style);
        }
    }

    render_context_menu(app, ui, state);
    render_dialogs(app, ui, state);
}

fn pos_to_cell(
    p: egui::Pos2,
    grid_top_left: egui::Pos2,
    scroll_offset: egui::Vec2,
    col_widths: &std::collections::BTreeMap<u32, f32>,
    row_heights: &std::collections::BTreeMap<u32, f32>,
    default_col_w: f32,
    default_row_h: f32,
) -> Option<CellRef> {
    if p.x < grid_top_left.x || p.y < grid_top_left.y {
        return None;
    }
    let rel_x = p.x - grid_top_left.x + scroll_offset.x;
    let rel_y = p.y - grid_top_left.y + scroll_offset.y;

    let mut accum_x = 0.0;
    let mut target_col = 0;
    while target_col < 16_384 {
        let cw = *col_widths.get(&target_col).unwrap_or(&default_col_w);
        if accum_x + cw > rel_x {
            break;
        }
        accum_x += cw;
        target_col += 1;
    }

    let mut accum_y = 0.0;
    let mut target_row = 0;
    while target_row < 100_000 {
        let rh = *row_heights.get(&target_row).unwrap_or(&default_row_h);
        if accum_y + rh > rel_y {
            break;
        }
        accum_y += rh;
        target_row += 1;
    }

    Some(CellRef::new(target_row, target_col))
}

fn render_context_menu(app: &mut SolveApp, ui: &mut egui::Ui, state: &mut DataWorkspaceState) {
    let Some(at) = state.context_menu_pos else { return };

    let items = vec![
        crate::ui_kit::Item::action("edit.cut", "Cut", "cut"),
        crate::ui_kit::Item::action("edit.copy", "Copy", "copy"),
        crate::ui_kit::Item::action("edit.paste", "Paste", "paste"),
        crate::ui_kit::Item::action("ui:pasteSpecial", "Paste Special…", ""),
        crate::ui_kit::Item::sep(),
        crate::ui_kit::Item::action("ui:insertCells", "Insert…", ""),
        crate::ui_kit::Item::action("ui:deleteCells", "Delete…", ""),
        crate::ui_kit::Item::action("edit.clearContents", "Clear Contents", "clear"),
        crate::ui_kit::Item::sep(),
        crate::ui_kit::Item::action("ui:filterValue", "Filter by Selected Cell's Value", "filter"),
        crate::ui_kit::Item::action("data.sortAscending", "Sort A to Z", "sort_by"),
        crate::ui_kit::Item::action("data.sortDescending", "Sort Z to A", "sort_by"),
        crate::ui_kit::Item::sep(),
        crate::ui_kit::Item::action("ui:newComment", "New Comment", "comment"),
        crate::ui_kit::Item::action("ui:newNote", "New Note", "comment"),
        crate::ui_kit::Item::sep(),
        crate::ui_kit::Item::action("ui:formatCells", "Format Cells…", "format"),
        crate::ui_kit::Item::action("ui:pickList", "Pick From Drop-down List…", ""),
        crate::ui_kit::Item::action("ui:defineName", "Define Name…", ""),
        crate::ui_kit::Item::action("ui:insertLink", "Link…", "link"),
    ];

    let id = egui::Id::unique("data_cell_context_menu");
    let just_opened = state.context_menu_frame == ui.ctx().cumulative_frame_nr();
    let output = crate::ui_kit::Menu::popup(ui.ctx(), id, crate::ui_kit::MenuAnchor::Point(at), &items, just_opened);

    if output.close {
        state.context_menu_pos = None;
    }
    if let Some(item) = output.picked {
        state.context_menu_pos = None;
        match item.id.as_str() {
            "edit.cut" => cut_selection(app, ui.ctx()),
            "edit.copy" => copy_selection(app, ui.ctx()),
            "edit.paste" => paste_from_clipboard(app, false, false, false),
            "ui:pasteSpecial" => state.active_dialog = Some(DataDialog::PasteSpecial { option: 0 }),
            "ui:insertCells" => state.active_dialog = Some(DataDialog::InsertCells { option: 0 }),
            "ui:deleteCells" => state.active_dialog = Some(DataDialog::DeleteCells { option: 0 }),
            "edit.clearContents" => clear_selection(app, true, false),
            "ui:filterValue" => {
                let val_str = match active_workbook(app) {
                    Some(wb) if !wb.sheets.is_empty() => {
                        let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
                        wb.sheets[idx].input_text(state.selected_cell)
                    }
                    _ => String::new(),
                };
                if !val_str.is_empty() {
                    sort_selection(app, true);
                }
            }
            "data.sortAscending" => sort_selection(app, true),
            "data.sortDescending" => sort_selection(app, false),
            "ui:newComment" => state.active_dialog = Some(DataDialog::NewComment { text: String::new(), is_note: false }),
            "ui:newNote" => state.active_dialog = Some(DataDialog::NewComment { text: String::new(), is_note: true }),
            "ui:formatCells" => {
                state.active_dialog = Some(DataDialog::FormatCells {
                    tab: 0,
                    num_fmt: "0.00".into(),
                    align_h: 0,
                    bold: false,
                    italic: false,
                    fill_hex: "#FFFF00".into(),
                })
            }
            "ui:pickList" => {
                let col_vals = get_column_unique_values(app, state.selected_cell.col);
                state.active_dialog = Some(DataDialog::PickList { options: col_vals });
            }
            "ui:defineName" => state.active_dialog = Some(DataDialog::DefineName { name: String::new() }),
            "ui:insertLink" => state.active_dialog = Some(DataDialog::InsertLink { url: "https://".into() }),
            _ => {}
        }
    }
}

fn get_column_unique_values(app: &SolveApp, col: u32) -> Vec<String> {
    let mut values = Vec::new();
    if let Some(wb) = active_workbook(app) {
        if !wb.sheets.is_empty() {
            let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
            let sheet = &wb.sheets[idx];
            for r in 0..1000 {
                let txt = sheet.input_text(CellRef::new(r, col));
                if !txt.is_empty() && !values.contains(&txt) {
                    values.push(txt);
                }
            }
        }
    }
    if values.is_empty() {
        values.push("Item 1".into());
        values.push("Item 2".into());
    }
    values
}

fn render_dialogs(app: &mut SolveApp, ui: &mut egui::Ui, state: &mut DataWorkspaceState) {
    let Some(dialog) = state.active_dialog.clone() else { return };
    let mut close_dialog = false;

    match dialog {
        DataDialog::PasteSpecial { mut option } => {
            egui::Window::new("Paste Special").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
                ui.ctx(),
                |ui| {
                    ui.radio_value(&mut option, 0, "All");
                    ui.radio_value(&mut option, 1, "Formulas");
                    ui.radio_value(&mut option, 2, "Values");
                    ui.radio_value(&mut option, 3, "Formats");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() {
                            match option {
                                1 => paste_from_clipboard(app, false, true, false),
                                2 => paste_from_clipboard(app, true, false, false),
                                3 => paste_from_clipboard(app, false, false, true),
                                _ => paste_from_clipboard(app, false, false, false),
                            }
                            close_dialog = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close_dialog = true;
                        }
                    });
                },
            );
        }
        DataDialog::InsertCells { mut option } => {
            egui::Window::new("Insert").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ui.ctx(), |ui| {
                ui.radio_value(&mut option, 0, "Shift cells right");
                ui.radio_value(&mut option, 1, "Shift cells down");
                ui.radio_value(&mut option, 2, "Entire row");
                ui.radio_value(&mut option, 3, "Entire column");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        match option {
                            2 => insert_sheet_row(app),
                            3 => insert_sheet_col(app),
                            _ => insert_sheet_row(app),
                        }
                        close_dialog = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close_dialog = true;
                    }
                });
            });
        }
        DataDialog::DeleteCells { mut option } => {
            egui::Window::new("Delete").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ui.ctx(), |ui| {
                ui.radio_value(&mut option, 0, "Shift cells left");
                ui.radio_value(&mut option, 1, "Shift cells up");
                ui.radio_value(&mut option, 2, "Entire row");
                ui.radio_value(&mut option, 3, "Entire column");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        match option {
                            2 => delete_sheet_row(app),
                            3 => delete_sheet_col(app),
                            _ => delete_sheet_row(app),
                        }
                        close_dialog = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close_dialog = true;
                    }
                });
            });
        }
        DataDialog::NewComment { mut text, is_note } => {
            let title = if is_note { "New Note" } else { "New Comment" };
            egui::Window::new(title).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ui.ctx(), |ui| {
                ui.label("Enter text:");
                ui.add(egui::TextEdit::multiline(&mut text).desired_rows(3).desired_width(240.0));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        if !text.is_empty() {
                            insert_comment_object(app, &text);
                        }
                        close_dialog = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close_dialog = true;
                    }
                });
            });
            state.active_dialog = Some(DataDialog::NewComment { text, is_note });
        }
        DataDialog::PickList { options } => {
            egui::Window::new("Pick From Drop-down List").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
                ui.ctx(),
                |ui| {
                    ui.label("Select a value:");
                    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                        for opt in &options {
                            if ui.selectable_label(false, opt).clicked() {
                                set_cell_text(app, state.selected_cell, opt);
                                state.formula_text = opt.clone();
                                close_dialog = true;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    if ui.button("Cancel").clicked() {
                        close_dialog = true;
                    }
                },
            );
        }
        DataDialog::DefineName { mut name } => {
            egui::Window::new("Define Name").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ui.ctx(), |ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut name);
                ui.add_space(4.0);
                let cell_str = state.selected_cell.to_string();
                ui.label(format!("Refers to: Sheet1!${}", cell_str));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        close_dialog = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close_dialog = true;
                    }
                });
            });
            state.active_dialog = Some(DataDialog::DefineName { name });
        }
        DataDialog::InsertLink { mut url } => {
            egui::Window::new("Insert Hyperlink").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
                ui.ctx(),
                |ui| {
                    ui.label("Address / URL:");
                    ui.text_edit_singleline(&mut url);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() {
                            insert_hyperlink_object(app, &url);
                            close_dialog = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close_dialog = true;
                        }
                    });
                },
            );
            state.active_dialog = Some(DataDialog::InsertLink { url });
        }
        DataDialog::FormatCells { mut tab, mut num_fmt, mut align_h, mut bold, mut italic, mut fill_hex } => {
            egui::Window::new("Format Cells").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
                ui.ctx(),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut tab, 0, "Number");
                        ui.selectable_value(&mut tab, 1, "Alignment");
                        ui.selectable_value(&mut tab, 2, "Font");
                        ui.selectable_value(&mut tab, 3, "Fill");
                    });
                    ui.separator();

                    match tab {
                        0 => {
                            ui.label("Category:");
                            ui.radio_value(&mut num_fmt, "General".into(), "General");
                            ui.radio_value(&mut num_fmt, "0.00".into(), "Number");
                            ui.radio_value(&mut num_fmt, "$#,##0.00".into(), "Currency");
                            ui.radio_value(&mut num_fmt, "0.00%".into(), "Percentage");
                        }
                        1 => {
                            ui.label("Horizontal Alignment:");
                            ui.radio_value(&mut align_h, 0, "Left");
                            ui.radio_value(&mut align_h, 1, "Center");
                            ui.radio_value(&mut align_h, 2, "Right");
                        }
                        2 => {
                            ui.checkbox(&mut bold, "Bold");
                            ui.checkbox(&mut italic, "Italic");
                        }
                        _ => {
                            ui.label("Background Color:");
                            ui.text_edit_singleline(&mut fill_hex);
                        }
                    }

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() {
                            set_number_format(app, &num_fmt);
                            if bold {
                                toggle_bold(app);
                            }
                            if italic {
                                toggle_italic(app);
                            }
                            set_fill_color_hex(app, &fill_hex);
                            close_dialog = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close_dialog = true;
                        }
                    });
                },
            );
            state.active_dialog = Some(DataDialog::FormatCells { tab, num_fmt, align_h, bold, italic, fill_hex });
        }
    }

    if close_dialog {
        state.active_dialog = None;
    }
}

// =========================================================================
// Home Ribbon Tab Tool Actions & Helpers
// =========================================================================

pub fn modify_selection_style(app: &mut SolveApp, mut f: impl FnMut(&mut gridcraft_model::Style)) {
    let (selected_cell, selection_end) = match app.data_workspace_state.as_ref() {
        Some(st) => (st.selected_cell, st.selection_end),
        None => return,
    };

    let (min_r, max_r, min_c, max_c) = match selection_end {
        Some(end) => (selected_cell.row.min(end.row), selected_cell.row.max(end.row), selected_cell.col.min(end.col), selected_cell.col.max(end.col)),
        None => (selected_cell.row, selected_cell.row, selected_cell.col, selected_cell.col),
    };

    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = std::sync::Arc::make_mut(&mut wb.sheets[idx]);

    for r in min_r..=max_r {
        for c in min_c..=max_c {
            let cell_ref = CellRef::new(r, c);
            let cur_style = sheet.style_id(cell_ref);
            let new_style = wb.styles.derive(cur_style, &mut f);
            sheet.set_style(cell_ref, new_style);
        }
    }
}

pub fn get_selected_style(app: &SolveApp) -> Option<gridcraft_model::Style> {
    let st = app.data_workspace_state.as_ref()?;
    let wb = active_workbook(app)?;
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = wb.sheets.get(idx)?;
    let style_id = sheet.style_id(st.selected_cell);
    Some(wb.styles.get(style_id).clone())
}

pub fn toggle_bold(app: &mut SolveApp) {
    let is_bold = get_selected_style(app).map_or(false, |st| st.font.bold);
    modify_selection_style(app, |st| st.font.bold = !is_bold);
}

pub fn toggle_italic(app: &mut SolveApp) {
    let is_italic = get_selected_style(app).map_or(false, |st| st.font.italic);
    modify_selection_style(app, |st| st.font.italic = !is_italic);
}

pub fn toggle_underline(app: &mut SolveApp, style: gridcraft_model::Underline) {
    let is_under = get_selected_style(app).map_or(false, |st| st.font.underline == style);
    modify_selection_style(app, |st| st.font.underline = if is_under { gridcraft_model::Underline::None } else { style });
}

pub fn toggle_strikethrough(app: &mut SolveApp) {
    let is_strike = get_selected_style(app).map_or(false, |st| st.font.strike);
    modify_selection_style(app, |st| st.font.strike = !is_strike);
}

pub fn set_font_family(app: &mut SolveApp, name: &str) {
    modify_selection_style(app, |st| st.font.name = name.to_string());
}

pub fn set_font_size(app: &mut SolveApp, size: f32) {
    modify_selection_style(app, |st| st.font.size = size.clamp(1.0, 409.0));
}

pub fn step_font_size(app: &mut SolveApp, delta: f32) {
    let sizes = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];
    modify_selection_style(app, |st| {
        let cur = st.font.size;
        if delta > 0.0 {
            if let Some(&next) = sizes.iter().find(|&&s| s > cur) {
                st.font.size = next;
            } else {
                st.font.size = (cur + 1.0).min(409.0);
            }
        } else if let Some(&prev) = sizes.iter().rev().find(|&&s| s < cur) {
            st.font.size = prev;
        } else {
            st.font.size = (cur - 1.0).max(1.0);
        }
    });
}

pub fn increase_decimal(app: &mut SolveApp) {
    modify_selection_style(app, |st| {
        let code = st.num_fmt.0.to_string();
        if code == "General" || code.is_empty() {
            st.num_fmt = gridcraft_model::NumFmt::new("0.0");
        } else if let Some(dot_pos) = code.find('.') {
            let mut digits = 0;
            for ch in code[dot_pos + 1..].chars() {
                if ch == '0' || ch == '#' {
                    digits += 1;
                } else {
                    break;
                }
            }
            let new_zeros = "0".repeat((digits + 1).min(30));
            let new_code = format!("{}{new_zeros}", &code[..=dot_pos]);
            st.num_fmt = gridcraft_model::NumFmt::new(&new_code);
        } else {
            st.num_fmt = gridcraft_model::NumFmt::new(&format!("{code}.0"));
        }
    });
}

pub fn decrease_decimal(app: &mut SolveApp) {
    modify_selection_style(app, |st| {
        let code = st.num_fmt.0.to_string();
        if let Some(dot_pos) = code.find('.') {
            let mut digits = 0;
            for ch in code[dot_pos + 1..].chars() {
                if ch == '0' || ch == '#' {
                    digits += 1;
                } else {
                    break;
                }
            }
            if digits <= 1 {
                st.num_fmt = gridcraft_model::NumFmt::new(&code[..dot_pos]);
            } else {
                let new_zeros = "0".repeat(digits - 1);
                let new_code = format!("{}{new_zeros}", &code[..=dot_pos]);
                st.num_fmt = gridcraft_model::NumFmt::new(&new_code);
            }
        }
    });
}

pub fn set_font_color_hex(app: &mut SolveApp, hex: &str) {
    if let Some(st) = app.data_workspace_state.as_mut() {
        st.last_font_color = hex.to_string();
    }
    let color = if hex == "auto" || hex.is_empty() {
        gridcraft_model::Color::Auto
    } else {
        gridcraft_model::Color::from_hex(hex).unwrap_or(gridcraft_model::Color::Auto)
    };
    modify_selection_style(app, |st| st.font.color = color);
}

pub fn set_fill_color_hex(app: &mut SolveApp, hex: &str) {
    if let Some(st) = app.data_workspace_state.as_mut() {
        st.last_fill = hex.to_string();
    }
    let fill = if hex == "none" || hex.is_empty() {
        gridcraft_model::Fill::default()
    } else {
        let color = gridcraft_model::Color::from_hex(hex).unwrap_or(gridcraft_model::Color::Auto);
        gridcraft_model::Fill::solid(color)
    };
    modify_selection_style(app, |st| st.fill = fill);
}

pub fn apply_border_preset(app: &mut SolveApp, preset: &str) {
    if let Some(st) = app.data_workspace_state.as_mut() {
        st.last_border = preset.to_string();
    }
    modify_selection_style(app, |st| {
        let thin = gridcraft_model::BorderLine::thin();
        let thick = gridcraft_model::BorderLine { style: gridcraft_model::BorderStyle::Thick, color: gridcraft_model::Color::Auto };
        let double = gridcraft_model::BorderLine { style: gridcraft_model::BorderStyle::Double, color: gridcraft_model::Color::Auto };
        match preset {
            "bottom" => st.borders.bottom = thin,
            "top" => st.borders.top = thin,
            "left" => st.borders.left = thin,
            "right" => st.borders.right = thin,
            "none" => st.borders = gridcraft_model::Borders::default(),
            "all" | "outside" => {
                st.borders.top = thin;
                st.borders.bottom = thin;
                st.borders.left = thin;
                st.borders.right = thin;
            }
            "thickOutside" => {
                st.borders.top = thick;
                st.borders.bottom = thick;
                st.borders.left = thick;
                st.borders.right = thick;
            }
            "doubleBottom" => st.borders.bottom = double,
            "thickBottom" => st.borders.bottom = thick,
            "topBottom" => {
                st.borders.top = thin;
                st.borders.bottom = thin;
            }
            "topThickBottom" => {
                st.borders.top = thin;
                st.borders.bottom = thick;
            }
            "topDoubleBottom" => {
                st.borders.top = thin;
                st.borders.bottom = double;
            }
            "inside" => {
                st.borders.top = thin;
                st.borders.bottom = thin;
                st.borders.left = thin;
                st.borders.right = thin;
            }
            _ => {}
        }
    });
}

pub fn set_align_h(app: &mut SolveApp, h: gridcraft_model::HAlign) {
    modify_selection_style(app, |st| st.align.h = h);
}

pub fn set_align_v(app: &mut SolveApp, v: gridcraft_model::VAlign) {
    modify_selection_style(app, |st| st.align.v = v);
}

pub fn toggle_wrap_text(app: &mut SolveApp) {
    let wrap = get_selected_style(app).map_or(false, |st| st.align.wrap);
    modify_selection_style(app, |st| st.align.wrap = !wrap);
}

pub fn step_indent(app: &mut SolveApp, delta: i8) {
    modify_selection_style(app, |st| {
        if delta < 0 {
            st.align.indent = st.align.indent.saturating_sub((-delta) as u8);
        } else {
            st.align.indent = st.align.indent.saturating_add(delta as u8);
        }
    });
}

pub fn set_orientation(app: &mut SolveApp, angle: i16) {
    modify_selection_style(app, |st| st.align.rotation = angle);
}

pub fn set_number_format(app: &mut SolveApp, code: &str) {
    modify_selection_style(app, |st| st.num_fmt = gridcraft_model::NumFmt::new(code));
}

pub fn paste_from_clipboard(app: &mut SolveApp, values_only: bool, _formulas_only: bool, formatting_only: bool) {
    let (selected_cell, text) = match app.data_workspace_state.as_ref() {
        Some(st) => (st.selected_cell, st.formula_text.clone()),
        None => return,
    };

    if formatting_only {
        if let Some(fp_style) = app.data_workspace_state.as_ref().and_then(|s| s.format_painter_style) {
            let wb = active_workbook_mut(app);
            if !wb.sheets.is_empty() {
                let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
                let sheet = Arc::make_mut(&mut wb.sheets[idx]);
                sheet.set_style(selected_cell, fp_style);
            }
        }
        return;
    }

    if values_only {
        let clean = text.trim_start_matches('=');
        set_cell_text(app, selected_cell, clean);
    } else {
        set_cell_text(app, selected_cell, &text);
    }

    if let Some(st) = app.data_workspace_state.as_mut() {
        st.formula_text = text;
    }
}

pub fn cut_selection(app: &mut SolveApp, ctx: &egui::Context) {
    let (selected_cell, text) = match app.data_workspace_state.as_ref() {
        Some(st) => {
            let wb = active_workbook(app);
            let txt = wb.and_then(|w| w.sheets.get(w.active_sheet.get())).map(|s| s.input_text(st.selected_cell)).unwrap_or_default();
            (st.selected_cell, txt)
        }
        None => return,
    };
    ctx.copy_text(text);
    let wb = active_workbook_mut(app);
    if !wb.sheets.is_empty() {
        let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
        let sheet = Arc::make_mut(&mut wb.sheets[idx]);
        sheet.set_value(selected_cell, Value::Empty);
    }
}

pub fn copy_selection(app: &mut SolveApp, ctx: &egui::Context) {
    let text = match app.data_workspace_state.as_ref() {
        Some(st) => {
            let wb = active_workbook(app);
            wb.and_then(|w| w.sheets.get(w.active_sheet.get())).map(|s| s.input_text(st.selected_cell)).unwrap_or_default()
        }
        None => return,
    };
    ctx.copy_text(text);
}

pub fn activate_format_painter(app: &mut SolveApp, sticky: bool) {
    let style_id = match app.data_workspace_state.as_ref() {
        Some(st) => {
            let wb = active_workbook(app);
            wb.and_then(|w| w.sheets.get(w.active_sheet.get())).map(|s| s.style_id(st.selected_cell))
        }
        None => None,
    };
    if let Some(st) = app.data_workspace_state.as_mut() {
        st.format_painter_style = style_id;
        st.format_painter_sticky = sticky;
    }
}

pub fn insert_sheet_row(app: &mut SolveApp) {
    let row = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell.row,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    for r in (row..1000).rev() {
        for c in 0..50 {
            if let Some(cell) = sheet.cell(CellRef::new(r, c)).cloned() {
                sheet.set_cell(CellRef::new(r + 1, c), cell);
            }
        }
    }
    for c in 0..50 {
        sheet.set_value(CellRef::new(row, c), Value::Empty);
    }
}

pub fn insert_sheet_col(app: &mut SolveApp) {
    let col = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell.col,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    for c in (col..50).rev() {
        for r in 0..1000 {
            if let Some(cell) = sheet.cell(CellRef::new(r, c)).cloned() {
                sheet.set_cell(CellRef::new(r, c + 1), cell);
            }
        }
    }
    for r in 0..1000 {
        sheet.set_value(CellRef::new(r, col), Value::Empty);
    }
}

pub fn insert_sheet(app: &mut SolveApp) {
    let wb = active_workbook_mut(app);
    let new_name = format!("Sheet{}", wb.sheets.len() + 1);
    wb.sheets.push(Arc::new(Sheet::new(&new_name)));
    wb.active_sheet.set(wb.sheets.len() - 1);
}

pub fn delete_sheet_row(app: &mut SolveApp) {
    let row = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell.row,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    for r in row..1000 {
        for c in 0..50 {
            if let Some(cell) = sheet.cell(CellRef::new(r + 1, c)).cloned() {
                sheet.set_cell(CellRef::new(r, c), cell);
            }
        }
    }
}

pub fn delete_sheet_col(app: &mut SolveApp) {
    let col = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell.col,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    for c in col..50 {
        for r in 0..1000 {
            if let Some(cell) = sheet.cell(CellRef::new(r, c + 1)).cloned() {
                sheet.set_cell(CellRef::new(r, c), cell);
            }
        }
    }
}

pub fn delete_sheet(app: &mut SolveApp) {
    let wb = active_workbook_mut(app);
    if wb.sheets.len() > 1 {
        let active = wb.active_sheet.get();
        wb.sheets.remove(active);
        wb.active_sheet.set(active.saturating_sub(1));
    }
}

pub fn clear_selection(app: &mut SolveApp, clear_values: bool, clear_styles: bool) {
    let (selected_cell, selection_end) = match app.data_workspace_state.as_ref() {
        Some(st) => (st.selected_cell, st.selection_end),
        None => return,
    };
    let (min_r, max_r, min_c, max_c) = match selection_end {
        Some(end) => (selected_cell.row.min(end.row), selected_cell.row.max(end.row), selected_cell.col.min(end.col), selected_cell.col.max(end.col)),
        None => (selected_cell.row, selected_cell.row, selected_cell.col, selected_cell.col),
    };

    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    for r in min_r..=max_r {
        for c in min_c..=max_c {
            let cell_ref = CellRef::new(r, c);
            if clear_values {
                sheet.set_value(cell_ref, Value::Empty);
            }
            if clear_styles {
                sheet.set_style(cell_ref, gridcraft_model::StyleId::DEFAULT);
            }
        }
    }
}

pub fn auto_sum(app: &mut SolveApp, func: &str) {
    let cell_ref = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = &wb.sheets[idx];

    let mut start_row = cell_ref.row;
    while start_row > 0 {
        let test_cell = CellRef::new(start_row - 1, cell_ref.col);
        match sheet.value(test_cell) {
            Value::Number(_) => start_row -= 1,
            _ => break,
        }
    }

    let formula = if start_row < cell_ref.row {
        let col_str = col_to_name(cell_ref.col);
        format!("={}({}{}:{}{})", func, col_str, start_row + 1, col_str, cell_ref.row)
    } else {
        let mut start_col = cell_ref.col;
        while start_col > 0 {
            let test_cell = CellRef::new(cell_ref.row, start_col - 1);
            match sheet.value(test_cell) {
                Value::Number(_) => start_col -= 1,
                _ => break,
            }
        }
        if start_col < cell_ref.col {
            let start_col_str = col_to_name(start_col);
            let end_col_str = col_to_name(cell_ref.col - 1);
            format!("={}({}{}:{}{})", func, start_col_str, cell_ref.row + 1, end_col_str, cell_ref.row + 1)
        } else {
            format!("={}()", func)
        }
    };

    set_cell_text(app, cell_ref, &formula);
    if let Some(st) = app.data_workspace_state.as_mut() {
        st.formula_text = formula;
    }
    recalculate_and_sync(app, cell_ref);
}

pub fn sort_selection(app: &mut SolveApp, ascending: bool) {
    let col = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell.col,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    let mut row_data: Vec<(u32, Value)> = Vec::new();
    for r in 1..1000 {
        let val = sheet.value(CellRef::new(r, col));
        if val != Value::Empty {
            row_data.push((r, val));
        }
    }

    if row_data.is_empty() {
        return;
    }

    row_data.sort_by(|(_, a), (_, b)| {
        let ord = match (a, b) {
            (Value::Number(n1), Value::Number(n2)) => n1.partial_cmp(n2).unwrap_or(std::cmp::Ordering::Equal),
            (Value::Text(t1), Value::Text(t2)) => t1.cmp(t2),
            (Value::Number(_), Value::Text(_)) => std::cmp::Ordering::Less,
            (Value::Text(_), Value::Number(_)) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        };
        if ascending { ord } else { ord.reverse() }
    });

    let mut new_rows: Vec<Vec<(u32, Cell)>> = Vec::new();
    for (orig_r, _) in &row_data {
        let mut row_cells = Vec::new();
        for c in 0..50 {
            if let Some(cell) = sheet.cell(CellRef::new(*orig_r, c)).cloned() {
                row_cells.push((c, cell));
            }
        }
        new_rows.push(row_cells);
    }

    for (i, row_cells) in new_rows.into_iter().enumerate() {
        let target_row = (i + 1) as u32;
        for (c, cell) in row_cells {
            sheet.set_cell(CellRef::new(target_row, c), cell);
        }
    }

    let rev = app.session.revision;
    app.session.invalidate_view(rev);
}

pub fn fill_cells(app: &mut SolveApp, dir: &str) {
    let cell = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell,
        None => return,
    };
    let src_cell = match dir {
        "down" if cell.row > 0 => CellRef::new(cell.row - 1, cell.col),
        "up" => CellRef::new(cell.row + 1, cell.col),
        "right" => CellRef::new(cell.row, cell.col + 1),
        "left" if cell.col > 0 => CellRef::new(cell.row, cell.col - 1),
        _ => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);
    if let Some(copied) = sheet.cell(src_cell).cloned() {
        sheet.set_cell(cell, copied);
    }
}

pub fn insert_symbol_char(app: &mut SolveApp, ch: &str) {
    let cell_ref = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);
    let cur_text = sheet.input_text(cell_ref);
    let new_text = format!("{cur_text}{ch}");
    sheet.set_value(cell_ref, Value::Text(new_text.clone().into()));
    if let Some(st) = app.data_workspace_state.as_mut() {
        st.formula_text = new_text;
    }
}

pub fn insert_table_format(app: &mut SolveApp) {
    let (selected_cell, selection_end) = match app.data_workspace_state.as_ref() {
        Some(st) => (st.selected_cell, st.selection_end),
        None => return,
    };
    let (min_r, max_r, min_c, max_c) = match selection_end {
        Some(end) => (selected_cell.row.min(end.row), selected_cell.row.max(end.row), selected_cell.col.min(end.col), selected_cell.col.max(end.col)),
        None => (selected_cell.row, (selected_cell.row + 5).min(999), selected_cell.col, (selected_cell.col + 4).min(49)),
    };

    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    for r in min_r..=max_r {
        for c in min_c..=max_c {
            let cell_ref = CellRef::new(r, c);
            let cur_style = sheet.style_id(cell_ref);
            let new_style = wb.styles.derive(cur_style, |st| {
                if r == min_r {
                    st.font.bold = true;
                    st.fill = gridcraft_model::Fill::solid(gridcraft_model::Color::Rgb(0x2F5597));
                    st.font.color = gridcraft_model::Color::Rgb(0xFFFFFF);
                } else if r % 2 == 0 {
                    st.fill = gridcraft_model::Fill::solid(gridcraft_model::Color::Rgb(0xF2F2F2));
                } else {
                    st.fill = gridcraft_model::Fill::default();
                }
                st.borders.top = gridcraft_model::BorderLine::thin();
                st.borders.bottom = gridcraft_model::BorderLine::thin();
            });
            sheet.set_style(cell_ref, new_style);
        }
    }
}

pub fn insert_pivottable_summary(app: &mut SolveApp) {
    let wb = active_workbook_mut(app);
    let new_sheet_idx = wb.sheets.len();
    let new_name = format!("PivotTable{}", new_sheet_idx + 1);
    let mut sheet = Sheet::new(&new_name);
    sheet.set_value(CellRef::new(0, 0), Value::Text("Category / Field".into()));
    sheet.set_value(CellRef::new(0, 1), Value::Text("Sum of Values".into()));
    sheet.set_value(CellRef::new(0, 2), Value::Text("Count of Items".into()));
    sheet.set_value(CellRef::new(0, 3), Value::Text("Average Value".into()));
    sheet.set_value(CellRef::new(1, 0), Value::Text("Total Summary".into()));
    sheet.set_cell(CellRef::new(1, 1), Cell::formula(Formula::new("=SUM(Sheet1!C2:C100)")));
    sheet.set_cell(CellRef::new(1, 2), Cell::formula(Formula::new("=COUNT(Sheet1!C2:C100)")));
    sheet.set_cell(CellRef::new(1, 3), Cell::formula(Formula::new("=AVERAGE(Sheet1!C2:C100)")));
    wb.sheets.push(Arc::new(sheet));
    wb.active_sheet.set(new_sheet_idx);
}

pub fn insert_chart_summary(app: &mut SolveApp, chart_type: &str, chart_subtype: &str) {
    insert_chart_object(app, chart_type, chart_subtype);
}

pub fn insert_chart_object(app: &mut SolveApp, chart_type: &str, chart_subtype: &str) {
    let cell_ref = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    let kind = match (chart_type, chart_subtype) {
        ("Column", "stacked") => gridcraft_model::ChartKind::ColumnStacked,
        ("Column", "stacked100") => gridcraft_model::ChartKind::ColumnStacked100,
        ("Column", _) => gridcraft_model::ChartKind::ColumnClustered,
        ("Bar", "stacked") => gridcraft_model::ChartKind::BarStacked,
        ("Bar", _) => gridcraft_model::ChartKind::BarClustered,
        ("Line", "markers") => gridcraft_model::ChartKind::LineMarkers,
        ("Line", "stacked") => gridcraft_model::ChartKind::LineStacked,
        ("Line", _) => gridcraft_model::ChartKind::Line,
        ("Pie", _) => gridcraft_model::ChartKind::Pie,
        ("Doughnut", _) => gridcraft_model::ChartKind::Doughnut,
        ("Area", "stacked") => gridcraft_model::ChartKind::AreaStacked,
        ("Area", _) => gridcraft_model::ChartKind::Area,
        ("Scatter", "lines") => gridcraft_model::ChartKind::ScatterLines,
        ("Scatter", _) => gridcraft_model::ChartKind::Scatter,
        _ => gridcraft_model::ChartKind::ColumnClustered,
    };

    let chart_id = sheet.charts.len() as u32 + 1;
    let chart = gridcraft_model::Chart {
        id: chart_id,
        kind,
        anchor: gridcraft_model::Anchor {
            cell: cell_ref,
            dx: 0.0,
            dy: 0.0,
            width: 320.0,
            height: 200.0,
            mode: gridcraft_model::AnchorMode::MoveAndSize,
        },
        title: Some(format!("{chart_type} Chart")),
        series: vec![gridcraft_model::Series {
            name: Some("Series 1".into()),
            categories: Some(format!("{}!$A$2:$A$10", sheet.name)),
            values: format!("{}!$B$2:$B$10", sheet.name),
            ..Default::default()
        }],
        legend: gridcraft_model::LegendPos::Bottom,
        data_labels: false,
        data_table: None,
        gridlines: true,
        style: 2,
        hole_size: 50,
        first_slice_angle: 0,
        x_title: None,
        y_title: None,
        source: None,
        by_rows: false,
        pivot: None,
    };
    sheet.charts.push(chart);
}

pub fn insert_shape_object(app: &mut SolveApp, shape_kind_str: &str) {
    let cell_ref = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    let kind = match shape_kind_str {
        "roundedRectangle" => gridcraft_model::ShapeKind::RoundedRectangle,
        "ellipse" => gridcraft_model::ShapeKind::Ellipse,
        "triangle" => gridcraft_model::ShapeKind::Triangle,
        "line" => gridcraft_model::ShapeKind::Line,
        "arrow" => gridcraft_model::ShapeKind::Arrow,
        "textBox" => gridcraft_model::ShapeKind::TextBox,
        "icon" => gridcraft_model::ShapeKind::Icon,
        _ => gridcraft_model::ShapeKind::Rectangle,
    };

    let shape_id = sheet.shapes.len() as u32 + 1;
    let shape = gridcraft_model::Shape {
        id: shape_id,
        kind,
        anchor: gridcraft_model::Anchor {
            cell: cell_ref,
            dx: 0.0,
            dy: 0.0,
            width: 140.0,
            height: 80.0,
            mode: gridcraft_model::AnchorMode::MoveAndSize,
        },
        fill: gridcraft_model::Color::Rgb(0x418AB3),
        line: gridcraft_model::Color::Rgb(0x1F4E79),
        text: if kind == gridcraft_model::ShapeKind::TextBox { "Text Box".into() } else { String::new() },
        format: Default::default(),
        rotation: 0.0,
        math: Default::default(),
    };
    sheet.shapes.push(shape);
}

pub fn insert_image_object(app: &mut SolveApp) {
    let cell_ref = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    let image_id = sheet.images.len() as u32 + 1;
    let img = gridcraft_model::Image {
        id: image_id,
        anchor: gridcraft_model::Anchor {
            cell: cell_ref,
            dx: 0.0,
            dy: 0.0,
            width: 120.0,
            height: 90.0,
            mode: gridcraft_model::AnchorMode::MoveAndSize,
        },
        data: std::sync::Arc::new(Vec::new()),
        mime: "image/png".into(),
        alt: "Picture".into(),
    };
    sheet.images.push(img);
}

pub fn insert_hyperlink_object(app: &mut SolveApp, url: &str) {
    let cell_ref = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    let link = gridcraft_model::Hyperlink {
        target: url.to_string(),
        tooltip: Some(url.to_string()),
        external: url.starts_with("http") || url.starts_with("mailto"),
    };
    sheet.hyperlinks.insert(cell_ref, link);
    set_cell_text(app, cell_ref, url);
    modify_selection_style(app, |st| {
        st.font.color = gridcraft_model::Color::Rgb(0x0563C1);
        st.font.underline = gridcraft_model::Underline::Single;
    });
}

pub fn insert_comment_object(app: &mut SolveApp, comment_text: &str) {
    let cell_ref = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    let comment = gridcraft_model::Comment {
        author: "User".into(),
        text: comment_text.to_string(),
        replies: Vec::new(),
        threaded: true,
        resolved: false,
        visible: true,
        dates: Vec::new(),
        note_box: None,
    };
    sheet.comments.insert(cell_ref, comment);
}

pub fn insert_sparkline_object(app: &mut SolveApp, spark_type: &str) {
    let cell_ref = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    let kind = match spark_type {
        "column" => gridcraft_model::SparklineKind::Column,
        "winLoss" => gridcraft_model::SparklineKind::WinLoss,
        _ => gridcraft_model::SparklineKind::Line,
    };
    let src_range = gridcraft_core::RangeRef::new(CellRef::new(cell_ref.row, 0), CellRef::new(cell_ref.row, cell_ref.col.saturating_sub(1)));
    let spark =
        gridcraft_model::Sparkline { cell: cell_ref, source: src_range.to_string(), kind, markers: true, color: gridcraft_model::Color::Auto };
    sheet.sparklines.push(spark);
}

pub fn insert_table_object(app: &mut SolveApp) {
    let (selected_cell, selection_end) = match app.data_workspace_state.as_ref() {
        Some(st) => (st.selected_cell, st.selection_end),
        None => return,
    };
    let (min_r, max_r, min_c, max_c) = match selection_end {
        Some(end) => (selected_cell.row.min(end.row), selected_cell.row.max(end.row), selected_cell.col.min(end.col), selected_cell.col.max(end.col)),
        None => (selected_cell.row, (selected_cell.row + 5).min(999), selected_cell.col, (selected_cell.col + 4).min(49)),
    };

    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    let table_id = sheet.tables.len() as u32 + 1;
    let table = gridcraft_model::Table {
        id: table_id,
        name: format!("Table{table_id}"),
        range: gridcraft_core::RangeRef::new(CellRef::new(min_r, min_c), CellRef::new(max_r, max_c)),
        header_row: true,
        totals_row: false,
        columns: (min_c..=max_c)
            .map(|c| gridcraft_model::TableColumn {
                name: format!("Column{}", c - min_c + 1),
                totals: gridcraft_model::TotalsFn::None,
                totals_label: None,
                formula: None,
                unique_name: None,
                query_field_id: None,
                xml: None,
            })
            .collect(),
        style: "TableStyleMedium2".into(),
        banded_rows: true,
        banded_cols: false,
        first_col: false,
        last_col: false,
        filter_button: true,
        filter: Vec::new(),
        table_type: None,
        connection_id: None,
        query_table: None,
    };
    sheet.tables.push(table);

    for r in min_r..=max_r {
        for c in min_c..=max_c {
            let cell_ref = CellRef::new(r, c);
            let cur_style = sheet.style_id(cell_ref);
            let new_style = wb.styles.derive(cur_style, |st| {
                if r == min_r {
                    st.font.bold = true;
                    st.fill = gridcraft_model::Fill::solid(gridcraft_model::Color::Rgb(0x2F5597));
                    st.font.color = gridcraft_model::Color::Rgb(0xFFFFFF);
                } else if r % 2 == 0 {
                    st.fill = gridcraft_model::Fill::solid(gridcraft_model::Color::Rgb(0xF2F2F2));
                }
            });
            sheet.set_style(cell_ref, new_style);
        }
    }
}

pub fn insert_slicer_object(app: &mut SolveApp) {
    let cell_ref = match app.data_workspace_state.as_ref() {
        Some(st) => st.selected_cell,
        None => return,
    };
    let wb = active_workbook_mut(app);
    if wb.sheets.is_empty() {
        return;
    }
    let idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    let sheet = Arc::make_mut(&mut wb.sheets[idx]);

    let slicer = gridcraft_model::Slicer {
        id: sheet.slicers.len() as u32 + 1,
        caption: "Filter Slicer".into(),
        table: "Table1".into(),
        column: "Column1".into(),
        columns: 1,
        anchor: gridcraft_model::Anchor {
            cell: cell_ref,
            dx: 0.0,
            dy: 0.0,
            width: 160.0,
            height: 140.0,
            mode: gridcraft_model::AnchorMode::MoveAndSize,
        },
        selected: Some(vec!["Item 1".into(), "Item 2".into()]),
    };
    sheet.slicers.push(slicer);
}
