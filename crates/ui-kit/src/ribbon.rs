//! The Tanit UI Puzzle Ribbon layout and components.
//!
//! Tools are packed on a 6-row grid per group:
//! - Hero (`xl`): 2 cols x 6 rows (62px wide x 70px high).
//! - Key Hero (`pz-key`): 3 cols x 6 rows (94px wide x 70px high).
//! - Start Tool (`pz-sk`): 78px wide x 70px high.
//! - Icon (`s`): 1 col x span rows (span 2 -> 22px high, span 3 -> 34px high, span 6 -> 70px high).
//! - Select button (`mode == S`): 68px min-width x 36px high.
//!
//! Groups scroll horizontally in a `ScrollArea` without collapsing or `>>` overflow menus.

use crate::BackingTooltipExt as _;
use crate::ribbon_puzzle::{self, Mode, TileKind};
use crate::type_face::RichTextExt as _;
use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};
use tanit_theme::{TabAccent, Tokens};

pub const COLLAPSED_WIDTH: f32 = 72.0;
pub const PANEL_GAP: f32 = 1.0;
pub const GROUP_HEIGHT: f32 = 88.0;
pub const BUTTON_HEIGHT: f32 = 60.0;
pub const ICON_BUTTON_HEIGHT: f32 = 36.0;
pub const ICON_GROUP_HEIGHT: f32 = 62.0;

pub const BUTTON_GAP: f32 = 3.0;
pub const BUTTON_MIN_WIDTH: f32 = 54.0;
pub const BUTTON_MAX_WIDTH: f32 = 76.0;
pub const BUTTON_LABEL_PADDING: f32 = 10.0;
pub const BUTTON_LABEL_TOP: f32 = 32.0;
pub const BUTTON_LABEL_BOTTOM: f32 = 2.0;
pub const SECTION_HEIGHT: f32 = 20.0;
pub const MORE_ROOM: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Buttons,
    Collapsed,
    More,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonSize {
    pub width: f32,
    pub min_width: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelSize {
    pub buttons: Vec<ButtonSize>,
    pub gallery: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub fit: Fit,
    pub shown: usize,
    pub widths: Vec<f32>,
    pub gallery: bool,
}

impl Plan {
    pub fn full(panel: &PanelSize) -> Self {
        Self { fit: Fit::Buttons, shown: panel.buttons.len(), widths: panel.buttons.iter().map(|b| b.width).collect(), gallery: panel.gallery }
    }

    pub fn gallery_shown(&self) -> bool {
        self.gallery && self.fit == Fit::Buttons && self.shown >= 1
    }

    pub fn visible(&self) -> Vec<f32> {
        if self.fit != Fit::Buttons {
            return Vec::new();
        }
        self.widths.iter().copied().take(self.shown).collect()
    }

    pub fn width(&self) -> f32 {
        match self.fit {
            Fit::More => 0.0,
            Fit::Collapsed => COLLAPSED_WIDTH,
            Fit::Buttons => panel_width(&self.visible()),
        }
    }
}

pub fn panel_width(buttons: &[f32]) -> f32 {
    (buttons.iter().sum::<f32>() + buttons.len().saturating_sub(1) as f32 * BUTTON_GAP + 8.0).max(COLLAPSED_WIDTH)
}

pub fn fit(panels: &[PanelSize], _room: f32) -> Vec<Plan> {
    panels.iter().map(Plan::full).collect()
}

pub const GALLERY_WIDTH: f32 = 82.0;

pub fn gallery_columns(labels: bool, cells: usize) -> usize {
    if labels { cells.div_ceil(2).max(3) } else { cells.max(6) }
}

pub const SMALL_ICON_ROWS: usize = 3;

pub fn gallery_width(cells: usize, labels: bool, small_icons: bool) -> f32 {
    if small_icons {
        let rows = if labels { SMALL_ICON_ROWS } else { 1 };
        cells.div_ceil(rows).max(1) as f32 * 26.0 - 2.0
    } else if labels {
        GALLERY_WIDTH + gallery_columns(true, cells).saturating_sub(3) as f32 * 27.0
    } else {
        gallery_columns(false, cells) as f32 * 27.0
    }
}

pub fn gallery_cell(at: Pos2, index: usize, labels: bool, small_icons: bool) -> Rect {
    let (column, line, offset, step) = if small_icons {
        let rows = if labels { SMALL_ICON_ROWS } else { 1 };
        (index / rows, index % rows, if labels { 3.0 } else { 10.0 }, vec2(26.0, 21.0))
    } else if !labels {
        (index, 0, 6.0, vec2(27.0, 23.0))
    } else if index < 6 {
        (index % 3, index / 3, 6.0, vec2(27.0, 23.0))
    } else {
        (3 + (index - 6) / 2, (index - 6) % 2, 6.0, vec2(27.0, 23.0))
    };
    Rect::from_min_size(at + vec2(column as f32 * step.x, offset + line as f32 * step.y), vec2(24.0, 20.0))
}

pub fn section_height(small_icons: bool) -> f32 {
    if small_icons { 16.0 } else { SECTION_HEIGHT }
}

pub fn button_lines(painter: &egui::Painter, label: &str, width: f32) -> Vec<String> {
    let mut lines = label_lines(painter, label, width);
    let rtl = tanit_ui_text::bidi::has_rtl(label);
    for line in &mut lines {
        if label_width(painter, line) > width {
            while !line.is_empty() {
                if rtl {
                    line.remove(0);
                } else {
                    line.pop();
                }
                let shortened = if rtl { format!("…{}", line.trim_start()) } else { format!("{}…", line.trim_end()) };
                if label_width(painter, &shortened) <= width {
                    break;
                }
            }
            *line = if rtl { format!("…{}", line.trim_start()) } else { format!("{}…", line.trim_end()) };
        }
    }
    lines
}

pub fn label_width(painter: &egui::Painter, text: &str) -> f32 {
    let mut job = egui::text::LayoutJob::simple(
        text.to_owned(),
        FontId::proportional(tanit_theme::Tokens::get().font_body),
        tanit_theme::Tokens::get().text,
        f32::INFINITY,
    );
    job.halign = egui::Align::Center;
    painter.layout_job(job).size().x
}

pub fn button_width(painter: &egui::Painter, label: &str) -> f32 {
    let widest =
        label_lines(painter, label, BUTTON_MAX_WIDTH - BUTTON_LABEL_PADDING).iter().map(|line| label_width(painter, line)).fold(0.0_f32, f32::max);
    (widest + BUTTON_LABEL_PADDING).clamp(BUTTON_MIN_WIDTH, BUTTON_MAX_WIDTH)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CjkScript {
    Han,
    Hiragana,
    Katakana,
    Other,
}

fn cjk_script(c: char) -> CjkScript {
    match c {
        '\u{3040}'..='\u{309F}' => CjkScript::Hiragana,
        '\u{30A0}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF65}'..='\u{FF9F}' => CjkScript::Katakana,
        '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' => CjkScript::Han,
        _ => CjkScript::Other,
    }
}

pub fn cjk_word_break(label: &str, end: usize) -> bool {
    let (Some(prev), Some(next)) = (label.get(..end).and_then(|s| s.chars().next_back()), label.get(end..).and_then(|s| s.chars().next())) else {
        return false;
    };
    let (a, b) = (cjk_script(prev), cjk_script(next));
    if a == CjkScript::Katakana && b == CjkScript::Katakana {
        let before = label.get(..end).unwrap_or_default();
        return before.ends_with("サーフェス") || before.ends_with("フラット");
    }
    match (a, b) {
        (CjkScript::Han, CjkScript::Katakana)
        | (CjkScript::Katakana, CjkScript::Han | CjkScript::Hiragana)
        | (CjkScript::Hiragana, CjkScript::Han | CjkScript::Katakana) => true,
        (CjkScript::Han, CjkScript::Hiragana) => next == 'を',
        (CjkScript::Other, CjkScript::Katakana | CjkScript::Hiragana) => prev.is_ascii_alphabetic(),
        (CjkScript::Katakana | CjkScript::Hiragana, CjkScript::Other) => next.is_ascii_alphabetic(),
        _ => false,
    }
}

pub fn label_lines(painter: &egui::Painter, label: &str, width: f32) -> Vec<String> {
    if let Some((first, second)) = label.split_once('\n') {
        let first = first.trim();
        let second = second.trim();
        if !first.is_empty() && !second.is_empty() {
            return vec![first.to_owned(), second.to_owned()];
        }
    }
    let measure = |text: &str| label_width(painter, text);
    let normalized = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let label = normalized.as_str();
    let mut end = 0;
    for (at, ch) in label.char_indices() {
        let next = at + ch.len_utf8();
        let is_break = next == label.len() || ch.is_whitespace() || ch == '/';
        if !is_break {
            continue;
        }
        if end > 0 && measure(label.get(..next).unwrap_or_default().trim()) > width {
            break;
        }
        end = next;
    }
    let (first, rest) = label.split_at(end);
    let mut lines = vec![first.trim().to_owned()];
    if !rest.trim().is_empty() {
        lines.push(rest.trim().to_owned());
    }
    lines
}

pub fn button_galley(painter: &egui::Painter, label: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    button_galley_weight(painter, label, width, color, false)
}

pub fn button_galley_weight(painter: &egui::Painter, label: &str, width: f32, color: Color32, selected: bool) -> std::sync::Arc<egui::Galley> {
    let lines = button_lines(painter, label, width);
    let size = tanit_theme::Tokens::get().font_body;
    let mut job = egui::text::LayoutJob::simple(
        lines.join("\n"),
        if selected { crate::type_face::semibold(size) } else { FontId::proportional(size) },
        color,
        f32::INFINITY,
    );
    job.halign = egui::Align::Center;
    if lines.len() > 1
        && let Some(section) = job.sections.first_mut()
    {
        section.format.line_height = Some(size + 2.0);
    }
    painter.layout_job(job)
}

pub fn label_top(whole: Rect, height: f32) -> f32 {
    (whole.top() + BUTTON_LABEL_TOP).min(whole.bottom() - BUTTON_LABEL_BOTTOM - height)
}

pub const CARD_INSET: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct Handles<'a> {
    pub button: &'a [&'a str],
    pub button_rect: &'a str,
    pub split: &'a str,
    pub cell: &'a [&'a str],
    pub collapsed: &'a str,
    pub section: &'a str,
    pub section_target: &'a str,
    pub group: &'a str,
    pub running: &'a str,
    pub reveal: &'a str,
    pub more: &'a str,
    pub more_row: &'a str,
    pub collapsed_count: &'a str,
    pub more_count: &'a str,
    pub trimmed_count: &'a str,
    pub drag: &'a str,
    pub drag_remove: &'a str,
}

pub struct Row<'a> {
    pub groups: Vec<Group<'a>>,
    pub labels: bool,
    pub small_icons: bool,
    pub accent: TabAccent,
    pub exit: bool,
    pub reveal: Option<Reveal<'a>>,
    pub more_tip: &'a str,
    pub handles: Handles<'a>,
}

#[derive(Clone, Copy, Debug)]
pub struct Reveal<'a> {
    pub id: &'a str,
    pub preview: bool,
    pub strength: f32,
}

pub struct Group<'a> {
    pub key: &'a str,
    pub name: &'a str,
    pub label: &'a str,
    pub tip: &'a str,
    pub buttons: Vec<Button<'a>>,
    pub cells: Vec<Button<'a>>,
    pub commands: Vec<&'a str>,
    pub icon: Option<&'a str>,
    pub enabled: bool,
    pub open: bool,
    pub running: Option<&'a str>,
    pub more: Vec<crate::Item>,
}

pub struct Button<'a> {
    pub id: &'a str,
    pub run: &'a str,
    pub label: &'a str,
    pub name: &'a str,
    pub icon: &'a str,
    pub size: ButtonSize,
    pub enabled: bool,
    pub planned: bool,
    pub pressed: bool,
    pub exit: bool,
    pub split: Option<Split<'a>>,
    pub app_paints: bool,
    pub covers: &'a [&'a str],
}

#[derive(Clone, Copy, Debug)]
pub struct Split<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub name: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Button,
    Cell,
    More,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Run { id: String, rect: Rect, place: Place },
    Menu { id: String, at: Pos2 },
    Section { group: usize },
    Open { group: usize },
    Drop { id: String, group: usize, before: Option<String> },
}

pub struct Drawn {
    pub group: usize,
    pub index: usize,
    pub cell: bool,
    pub whole: Rect,
    pub rect: Rect,
    pub response: egui::Response,
    pub split: Option<egui::Response>,
    pub deferred: Option<Deferred>,
}

pub struct GroupOut {
    pub group: usize,
    pub rect: Rect,
    pub label: Rect,
    pub label_response: egui::Response,
    pub collapsed: bool,
    pub trimmed: bool,
    pub buttons: usize,
    pub cells: bool,
    pub slots: Vec<Rect>,
    pub hot: bool,
    pub previewed: bool,
}

pub struct Out {
    pub actions: Vec<Action>,
    pub groups: Vec<GroupOut>,
    pub buttons: Vec<Drawn>,
    pub menu_picked: Vec<crate::Item>,
    pub menu_rows: Vec<(crate::Item, egui::Response)>,
}

pub fn dropdown_arrow(painter: &egui::Painter, at: Pos2, ink: Color32) {
    crate::dropdown_indicator(painter, Rect::from_center_size(at, vec2(10.0, 10.0)), ink);
}

pub fn paint_reveal(painter: &egui::Painter, rect: Rect, accent: &TabAccent, strength: f32, fill: bool) {
    if strength <= 0.0 {
        return;
    }
    let t = Tokens::get();
    painter.rect(
        rect,
        t.radius_sm,
        if fill { accent.soft.gamma_multiply(strength) } else { Color32::TRANSPARENT },
        Stroke::new(2.0, accent.color.gamma_multiply(strength)),
        egui::StrokeKind::Inside,
    );
}

pub fn text(ui: &egui::Ui, at: Pos2, text: &str, size: f32, color: Color32, bold: bool) {
    let text = egui::RichText::new(text).size(size).color(color);
    let text = if bold { text.semibold() } else { text };
    let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    galley_at(ui, at, galley, color);
}

pub fn galley_at(ui: &egui::Ui, at: Pos2, galley: std::sync::Arc<egui::Galley>, color: Color32) {
    let origin = at - galley.size() / 2.0;
    let ppp = ui.ctx().pixels_per_point().max(0.5);
    let origin = pos2((origin.x * ppp).round() / ppp, (origin.y * ppp).round() / ppp);
    ui.painter().galley(origin, galley, color);
}

fn handle(prefix: &str, key: &str) -> String {
    format!("{prefix}{key}")
}

pub fn button_icon_side(labels: bool) -> f32 {
    if labels { 28.0 } else { 32.0 }
}

/// Draws the puzzle ribbon groups in `rect`, scrolling horizontally as needed.
pub fn show(ui: &mut egui::Ui, row: &Row, rect: Rect, _more_items: &mut dyn FnMut(usize) -> Option<Vec<crate::Item>>) -> Out {
    let t = Tokens::get();
    let accent = row.accent;
    let h = &row.handles;

    let mut out = Out { actions: Vec::new(), groups: Vec::new(), buttons: Vec::new(), menu_picked: Vec::new(), menu_rows: Vec::new() };

    let pz_tab_spec = convert_row_to_group_specs(row);
    let tab_name = row.groups.first().map_or("", |g| g.key.split(':').next().unwrap_or(""));
    let plan = ribbon_puzzle::plan_tab(tab_name, &pz_tab_spec);

    let scroll_rect = Rect::from_min_max(rect.left_top(), pos2(rect.right(), rect.top() + GROUP_HEIGHT));

    ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
        ui.set_clip_rect(scroll_rect);
        egui::ScrollArea::horizontal()
            .id_salt("puzzle_ribbon_scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;

                    for (gi, (group, group_plan)) in row.groups.iter().zip(&plan.groups).enumerate() {
                        let group_width = compute_group_width(group_plan);
                        let (group_rect, _) = ui.allocate_exact_size(vec2(group_width, GROUP_HEIGHT), Sense::hover());
                        let painter = ui.painter_at(group_rect);

                        let items_rect = Rect::from_min_size(group_rect.left_top() + vec2(8.0, 3.0), vec2(group_width - 16.0, 70.0));
                        let title_rect = Rect::from_min_size(pos2(group_rect.left(), group_rect.top() + 74.0), vec2(group_width, 12.0));

                        let mut col_x = items_rect.left();
                        for col in &group_plan.columns {
                            let col_w = match col.kind {
                                TileKind::Xl => {
                                    if col.key {
                                        94.0
                                    } else if col.tiles.first().is_some_and(|t| t.name == "Create Sketch" || t.name == "New Sketch") {
                                        78.0
                                    } else {
                                        62.0
                                    }
                                }
                                TileKind::S => 30.0,
                                TileKind::Select => 68.0,
                            };

                            let mut tile_y = items_rect.top();
                            for tile in &col.tiles {
                                let tile_h = match col.span {
                                    2 => 22.0,
                                    3 => 34.0,
                                    _ => 70.0,
                                };

                                let tile_rect = Rect::from_min_size(pos2(col_x, tile_y), vec2(col_w, tile_h));
                                tile_y += tile_h + 2.0;

                                let matches_b = |b: &Button| {
                                    b.name == tile.name
                                        || b.label == tile.label
                                        || b.id == tile.name
                                        || b.name.eq_ignore_ascii_case(&tile.name)
                                        || b.label.eq_ignore_ascii_case(&tile.label)
                                        || tile.shortcut.as_deref().is_some_and(|s| s == b.id || s == b.run)
                                        || (tile.name == "New Sketch"
                                            && (b.id == "sketch.create" || b.name == "Create Sketch" || b.label == "Create Sketch"))
                                        || (tile.name == "Pattern" && (b.id == "solid.pattern.rectangular" || b.name == "Rectangular Pattern"))
                                        || (tile.name == "Parameters" && (b.id == "parameters.change" || b.name == "Change Parameters"))
                                        || (tile.name == "Config Table" && (b.id == "config.table" || b.name == "Display Configuration Table"))
                                        || (tile.name == "Move / Copy" && (b.id == "solid.move" || b.name == "Move"))
                                        || (tile.name == "Plane" && b.id == "construct.plane.offset")
                                        || (tile.name == "Axis" && b.id == "construct.axis.through_cylinder")
                                        || (tile.name == "Point" && b.id == "construct.point.vertex")
                                };

                                let (b_index, is_cell, b_opt) = if col.kind == TileKind::S {
                                    if let Some((idx, b)) = group.cells.iter().enumerate().find(|(_, b)| matches_b(b)) {
                                        (idx, true, Some(b))
                                    } else if let Some((idx, b)) = group.buttons.iter().enumerate().find(|(_, b)| matches_b(b)) {
                                        (idx, false, Some(b))
                                    } else {
                                        (0, false, None)
                                    }
                                } else {
                                    if let Some((idx, b)) = group.buttons.iter().enumerate().find(|(_, b)| matches_b(b)) {
                                        (idx, false, Some(b))
                                    } else if let Some((idx, b)) = group.cells.iter().enumerate().find(|(_, b)| matches_b(b)) {
                                        (idx, true, Some(b))
                                    } else {
                                        (0, false, None)
                                    }
                                };

                                let is_key = col.key;
                                let is_start = tile.name == "Create Sketch" || tile.name == "New Sketch";
                                let is_toggle = b_opt.is_some_and(|b| b.pressed);
                                let is_disabled = b_opt.is_some_and(|b| !b.enabled);
                                let has_vars = tile.vars.as_ref().is_some_and(|v| !v.is_empty());

                                let tile_resp = ui.interact(tile_rect, ui.scope_id().with(("pz_tile", gi, &tile.name)), Sense::click_and_drag());
                                let tip_text = b_opt.map_or(tile.label.as_str(), |b| if !b.name.is_empty() { b.name } else { b.label });
                                let tile_resp = tile_resp.backing_on_hover_text(tip_text);

                                if let Some(b) = b_opt {
                                    for prefix in h.button {
                                        tanit_ui_registry::publish_handle(&handle(prefix, b.id), tile_rect.center());
                                    }
                                    tanit_ui_registry::publish_rect(&handle(h.button_rect, b.id), tile_rect);
                                }

                                let bg_color = if is_key || is_toggle {
                                    accent.soft
                                } else if tile_resp.hovered() && !is_disabled {
                                    t.hover
                                } else if col.kind == TileKind::Xl {
                                    t.panel
                                } else {
                                    Color32::TRANSPARENT
                                };

                                let border_stroke = if is_key {
                                    Stroke::new(1.0, accent.color.gamma_multiply(0.4))
                                } else if is_toggle || tile_resp.hovered() {
                                    Stroke::new(1.0, accent.color)
                                } else {
                                    Stroke::new(1.0, Color32::TRANSPARENT)
                                };

                                painter.rect(tile_rect, 6.0, bg_color, border_stroke, egui::StrokeKind::Inside);

                                if col.kind == TileKind::Xl {
                                    let icon_size: f32 = if is_start {
                                        46.0
                                    } else if is_key {
                                        42.0
                                    } else {
                                        36.0
                                    };
                                    let main_rect = if has_vars {
                                        Rect::from_min_size(tile_rect.left_top(), vec2(tile_rect.width(), tile_rect.height() - 13.0))
                                    } else {
                                        tile_rect
                                    };

                                    let font = if is_start { crate::type_face::semibold(11.0) } else { crate::type_face::semibold(10.0) };
                                    let text_color = if is_disabled { t.text_dim } else { t.text };
                                    let max_label_w = (main_rect.width() - 4.0).max(16.0);
                                    let measure_w = |s: &str| {
                                        let job = egui::text::LayoutJob::simple(s.to_owned(), font.clone(), text_color, f32::INFINITY);
                                        painter.layout_job(job).size().x
                                    };
                                    let lines: Vec<String> = {
                                        let normalized = tile.label.split_whitespace().collect::<Vec<_>>().join(" ");
                                        let mut out_lines: Vec<String> = if measure_w(&normalized) <= max_label_w {
                                            vec![normalized]
                                        } else if let Some((first, second)) = normalized.split_once('\n') {
                                            vec![first.trim().to_owned(), second.trim().to_owned()]
                                        } else {
                                            let mut end = 0;
                                            for (at, ch) in normalized.char_indices() {
                                                let next = at + ch.len_utf8();
                                                let is_break = next == normalized.len() || ch.is_whitespace() || ch == '/';
                                                if !is_break {
                                                    continue;
                                                }
                                                if end > 0 && measure_w(normalized.get(..next).unwrap_or_default().trim()) > max_label_w {
                                                    break;
                                                }
                                                end = next;
                                            }
                                            let (first, rest) = normalized.split_at(end);
                                            let mut v = vec![first.trim().to_owned()];
                                            if !rest.trim().is_empty() {
                                                v.push(rest.trim().to_owned());
                                            }
                                            v
                                        };
                                        if out_lines.len() > 2 {
                                            out_lines.truncate(2);
                                        }
                                        for line in &mut out_lines {
                                            if measure_w(line) > max_label_w {
                                                while !line.is_empty() {
                                                    line.pop();
                                                    let shortened = format!("{}…", line.trim_end());
                                                    if measure_w(&shortened) <= max_label_w {
                                                        break;
                                                    }
                                                }
                                                *line = format!("{}…", line.trim_end());
                                            }
                                        }
                                        out_lines
                                    };
                                    let two_line = lines.len() > 1;
                                    let icon_cy = if two_line { main_rect.top() + 20.0 } else { main_rect.top() + 24.0 };
                                    let icon_draw_size = if two_line { icon_size.min(32.0) } else { icon_size };
                                    let icon_rect = Rect::from_center_size(pos2(main_rect.center().x, icon_cy), vec2(icon_draw_size, icon_draw_size));
                                    let icon_name = b_opt.map_or("sketch", |b| b.icon);
                                    crate::tint::icon(&painter, icon_rect, icon_name, if is_disabled { 0.35 } else { 1.0 });

                                    let mut job = egui::text::LayoutJob::simple(lines.join("\n"), font.clone(), text_color, f32::INFINITY);
                                    job.halign = egui::Align::Center;
                                    if two_line && let Some(section) = job.sections.first_mut() {
                                        section.format.line_height = Some(font.size + 1.0);
                                    }
                                    let galley = painter.layout_job(job);
                                    let label_cy = if two_line { main_rect.bottom() - 12.0 } else { main_rect.bottom() - 10.0 };
                                    let origin = pos2(main_rect.center().x, label_cy - galley.size().y * 0.5);
                                    painter.with_clip_rect(main_rect.intersect(painter.clip_rect())).galley(origin, galley, text_color);

                                    if has_vars {
                                        let caret_rect =
                                            Rect::from_min_max(pos2(tile_rect.left(), tile_rect.bottom() - 13.0), tile_rect.right_bottom());
                                        let caret_resp = ui.interact(caret_rect, ui.scope_id().with(("pz_caret", gi, &tile.name)), Sense::click());

                                        painter.line_segment([caret_rect.left_top(), caret_rect.right_top()], Stroke::new(1.0, t.border));
                                        if caret_resp.hovered() {
                                            painter.rect_filled(caret_rect, 0.0, t.hover);
                                        }
                                        dropdown_arrow(&painter, caret_rect.center(), if caret_resp.hovered() { accent.color } else { t.text_dim });

                                        if caret_resp.clicked() && !is_disabled {
                                            out.actions.push(Action::Menu {
                                                id: b_opt.map_or(tile.name.clone(), |b| b.id.to_string()),
                                                at: caret_rect.left_bottom(),
                                            });
                                        }
                                    }

                                    if tile_resp.clicked() && !is_disabled {
                                        tile_resp.scroll_to_me(Some(egui::Align::Center));
                                        let run_id = b_opt.map_or(tile.name.clone(), |b| b.run.to_string());
                                        out.actions.push(Action::Run { id: run_id, rect: tile_rect, place: Place::Button });
                                    }
                                } else if col.kind == TileKind::S {
                                    let icon_size = if col.span == 6 {
                                        40.0
                                    } else if col.span == 3 {
                                        28.0
                                    } else {
                                        18.0
                                    };
                                    let icon_rect = Rect::from_center_size(tile_rect.center(), vec2(icon_size, icon_size));
                                    let icon_name = b_opt.map_or("sketch", |b| b.icon);
                                    crate::tint::icon(&painter, icon_rect, icon_name, if is_disabled { 0.35 } else { 1.0 });

                                    if tile_resp.clicked() && !is_disabled {
                                        tile_resp.scroll_to_me(Some(egui::Align::Center));
                                        let run_id = b_opt.map_or(tile.name.clone(), |b| b.run.to_string());
                                        out.actions.push(Action::Run { id: run_id, rect: tile_rect, place: Place::Cell });
                                    }
                                } else if col.kind == TileKind::Select {
                                    let font = crate::type_face::semibold(11.0);
                                    let label = format!("{} ⌄", tile.label);
                                    text(ui, tile_rect.center(), &label, font.size, if is_disabled { t.text_dim } else { t.text }, true);

                                    if tile_resp.clicked() && !is_disabled {
                                        out.actions.push(Action::Section { group: gi });
                                    }
                                }

                                if let Some(_b) = b_opt {
                                    out.buttons.push(Drawn {
                                        group: gi,
                                        index: b_index,
                                        cell: is_cell,
                                        whole: tile_rect,
                                        rect: tile_rect,
                                        response: tile_resp,
                                        split: None,
                                        deferred: None,
                                    });
                                }
                            }

                            col_x += col_w + 2.0;
                        }

                        let title_resp = ui.interact(title_rect, ui.scope_id().with(("pz_title", &group.key)), Sense::click());
                        let show_dropdown = group.enabled;

                        if title_resp.hovered() && group.enabled {
                            painter.rect_filled(title_rect, 4.0, t.hover);
                        }

                        let font = FontId::proportional(9.0);
                        let title_text = group.name.to_uppercase();
                        let text_w = painter.layout_no_wrap(title_text.clone(), font, t.text_dim).size().x;

                        let text_pos = if show_dropdown { pos2(title_rect.center().x - 6.0, title_rect.center().y) } else { title_rect.center() };
                        text(ui, text_pos, &title_text, 9.0, t.text_dim, false);

                        if show_dropdown {
                            dropdown_arrow(&painter, pos2(title_rect.center().x + text_w / 2.0 + 2.0, title_rect.center().y), t.text_dim);
                        }

                        if title_resp.clicked() && group.enabled {
                            out.actions.push(Action::Section { group: gi });
                        }

                        painter.line_segment(
                            [pos2(group_rect.right() - 0.5, group_rect.top() + 3.0), pos2(group_rect.right() - 0.5, group_rect.bottom() - 2.0)],
                            Stroke::new(1.0, t.border),
                        );

                        out.groups.push(GroupOut {
                            group: gi,
                            rect: group_rect,
                            label: title_rect,
                            label_response: title_resp,
                            collapsed: false,
                            trimmed: false,
                            buttons: group.buttons.len(),
                            cells: !group.cells.is_empty(),
                            slots: vec![group_rect],
                            hot: group.enabled,
                            previewed: false,
                        });

                        tanit_ui_registry::publish_handle(&handle(h.section, group.key), title_rect.center());
                        tanit_ui_registry::publish_handle(&handle(h.section_target, group.key), title_rect.center());
                        tanit_ui_registry::publish_rect(&handle(h.section, group.key), title_rect);
                    }
                });
            });
    });

    out
}

fn compute_group_width(plan: &ribbon_puzzle::GroupPlan) -> f32 {
    let mut w: f32 = 16.0; // 8px side padding each side
    for col in &plan.columns {
        let col_w = match col.kind {
            TileKind::Xl => {
                if col.key {
                    94.0
                } else if col.tiles.first().is_some_and(|t| t.name == "Create Sketch" || t.name == "New Sketch") {
                    78.0
                } else {
                    62.0
                }
            }
            TileKind::S => 30.0,
            TileKind::Select => 68.0,
        };
        w += col_w + 2.0;
    }
    w.max(60.0)
}

fn convert_row_to_group_specs(row: &Row) -> Vec<ribbon_puzzle::GroupSpec> {
    row.groups
        .iter()
        .map(|g| {
            let items = g
                .buttons
                .iter()
                .chain(&g.cells)
                .map(|b| ribbon_puzzle::ItemSpec {
                    name: b.name.to_string(),
                    icon: b.icon.to_string(),
                    mode: Mode::R,
                    shortcut: (!b.id.is_empty()).then(|| b.id.to_string()),
                    label: b.label.to_string(),
                    sub_heading: None,
                    is_toggle: b.pressed,
                    toggle_on: b.pressed,
                    variants: Vec::new(),
                })
                .collect();

            ribbon_puzzle::GroupSpec { name: g.name.to_string(), layout: None, items }
        })
        .collect()
}

pub const TAB_ROW_HEIGHT: f32 = 44.0;

#[derive(Clone, Copy, Debug)]
pub struct TabHandles<'a> {
    pub tab: &'a str,
    pub tab_rect: &'a str,
    pub add: &'a str,
    pub action: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct Tab<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub accent: TabAccent,
    pub contextual: bool,
    pub aliases: &'a [&'a str],
}

#[derive(Clone, Copy, Debug)]
pub struct TabButton<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub ready: Result<(), &'a str>,
}

pub struct Tabs<'a> {
    pub tabs: Vec<Tab<'a>>,
    pub active: &'a str,
    pub add: Option<&'a str>,
    pub menu_open_from: &'a dyn Fn(Rect) -> bool,
    pub search_width: f32,
    pub buttons: Vec<TabButton<'a>>,
    pub floating: bool,
    pub underline: Option<Color32>,
    pub handles: TabHandles<'a>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TabAction {
    Select { index: usize, already: bool },
    Menu { at: Pos2 },
    Add { rect: Rect },
    Run { id: String },
}

pub struct TabsOut {
    pub actions: Vec<TabAction>,
    pub search: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabStyle {
    pub fill: Color32,
    pub ink: Color32,
    pub outline: Color32,
}

pub fn tab_style(t: &Tokens, accent: TabAccent, contextual: bool, active: bool, hovered: bool) -> TabStyle {
    let (fill, ink, outline) = match (contextual, active) {
        (_, true) => (accent.color, Color32::WHITE, accent.color),
        (true, false) => (t.field, accent.color, accent.color),
        (false, false) => (Color32::TRANSPARENT, if hovered { t.text } else { t.text_dim }, Color32::TRANSPARENT),
    };
    TabStyle { fill, ink, outline }
}

fn tab_width(ui: &egui::Ui, label: &str) -> f32 {
    let t = Tokens::get();
    ui.painter().layout_no_wrap(label.to_string(), crate::type_face::semibold(t.font_button), t.text).size().x + 24.0
}

pub fn tabs(ui: &mut egui::Ui, row_data: &Tabs, row: Rect) -> TabsOut {
    let t = Tokens::get();
    let h = &row_data.handles;
    let widths: Vec<f32> = row_data.tabs.iter().map(|tab| tab_width(ui, tab.label)).collect();
    let inset = CARD_INSET;
    let add_size = 26.0;
    let tabs_width: f32 = widths.iter().sum::<f32>()
        + row_data.tabs.len().saturating_sub(1) as f32 * 2.0
        + row_data.tabs.iter().filter(|tab| tab.contextual).count() as f32 * 6.0
        + if row_data.add.is_some() { 2.0 + add_size } else { 0.0 };
    let tab_corner = egui::CornerRadius { nw: t.radius_md, ne: t.radius_md, sw: 0, se: 0 };
    let button_widths: Vec<f32> = row_data.buttons.iter().map(|b| tab_width(ui, b.label)).collect();
    let buttons_width = if row_data.buttons.is_empty() { 0.0 } else { button_widths.iter().sum::<f32>() + 2.0 * t.space_2 };
    let search = Rect::from_min_size(
        pos2(row.right() - row_data.search_width - inset - buttons_width, row.top() + inset),
        vec2(row_data.search_width, TAB_ROW_HEIGHT - 2.0 * inset),
    );
    let mut actions = Vec::new();
    let mut x = search.right() + t.space_2;
    for (b, width) in row_data.buttons.iter().zip(button_widths) {
        let rect = Rect::from_min_size(pos2(x, row.top() + inset), vec2(width, search.height()));
        let response = crate::button_at(ui, b.id, rect, b.label, crate::Button::Enabled(b.ready.is_ok()));
        tanit_ui_registry::publish_target(&handle(h.action, b.id), response.rect);
        if response.clicked() {
            actions.push(TabAction::Run { id: b.id.to_string() });
        }
        if let Err(reason) = b.ready {
            response.backing_on_disabled_hover_text(reason);
        }
        x += width + t.space_2;
    }
    let changed = ui.ctx().data_mut(|d| {
        let id = ui.scope_id().with("visible_tab");
        let state = (row_data.active.to_string(), row.width());
        let changed = d.get_temp::<(String, f32)>(id) != Some(state.clone());
        d.insert_temp(id, state);
        changed
    });
    let end = if row_data.search_width > 0.0 { search.left() - 6.0 } else { row.right() - inset };
    let span = Rect::from_min_max(row.left_top() + vec2(inset, 0.0), pos2(end.max(row.left() + inset), row.bottom()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(span), |ui| {
        ui.set_clip_rect(span);
        ui.style_mut().always_scroll_the_only_direction = true;
        egui::ScrollArea::horizontal()
            .id_salt("ribbon_tabs")
            .animated(false)
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                let (all, _) = ui.allocate_exact_size(vec2(tabs_width, TAB_ROW_HEIGHT), Sense::hover());
                let mut x = all.left();
                for (index, (tab, width)) in row_data.tabs.iter().zip(widths).enumerate() {
                    if tab.contextual {
                        x += 6.0;
                    }
                    let tr = Rect::from_min_max(pos2(x, all.bottom() - 30.0), pos2(x + width, all.bottom()));
                    let active = row_data.active == tab.id;
                    if active && changed {
                        ui.scroll_to_rect(tr, Some(egui::Align::Center));
                    }
                    let response = ui.interact(tr, ui.scope_id().with(("tab", tab.id)), Sense::click());
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tab.label));
                    let style = tab_style(&t, tab.accent, tab.contextual, active, response.hovered());
                    ui.painter().rect(tr, tab_corner, style.fill, Stroke::new(1.0, style.outline), egui::StrokeKind::Inside);
                    text(ui, tr.center(), tab.label, t.font_button, style.ink, active || tab.contextual);
                    if ui.clip_rect().contains(tr.center()) {
                        let visible = tr.intersect(ui.clip_rect());
                        tanit_ui_registry::publish_target(&handle(h.tab, tab.id), tr);
                        tanit_ui_registry::publish_rect(&handle(h.tab_rect, tab.id), visible);
                        for alias in tab.aliases {
                            tanit_ui_registry::publish_handle(&handle(h.tab, alias), tr.center());
                        }
                    }
                    if response.clicked() {
                        actions.push(TabAction::Select { index, already: active });
                    }
                    if response.secondary_clicked() {
                        actions.push(TabAction::Menu { at: response.interact_pointer_pos().unwrap_or(tr.left_bottom()) });
                    }
                    x += width + 2.0;
                }
                if let Some(tip) = row_data.add {
                    let pr = Rect::from_center_size(pos2(x + add_size / 2.0, all.bottom() - 15.0), vec2(add_size, add_size));
                    if (row_data.menu_open_from)(pr) && !ui.rect_contains_pointer(pr) {
                        ui.painter().rect_filled(pr, t.control_radius, t.hover);
                    }
                    let response = crate::quiet_icon_button_at(ui, pr, "plus", tip);
                    if ui.clip_rect().contains(pr.center()) {
                        tanit_ui_registry::publish_target(h.add, pr);
                    }
                    if response.clicked() {
                        response.surrender_focus();
                        actions.push(TabAction::Add { rect: pr });
                    }
                }
            });
    });
    if let Some(color) = row_data.underline {
        ui.painter().line_segment([row.left_bottom() - vec2(0.0, 1.0), row.right_bottom() - vec2(0.0, 1.0)], Stroke::new(2.0, color));
    } else {
        t.secondary_line(
            ui.painter(),
            [row.left_bottom() - vec2(0.0, 0.5), row.right_bottom() - vec2(0.0, 0.5)],
            t.toolbar.lerp_to_gamma(t.border, 0.5),
        );
    }
    TabsOut { actions, search }
}

type DragPayload = crate::ReorderPayload<String>;

pub fn dragging(ctx: &egui::Context) -> bool {
    egui::DragAndDrop::has_payload_of_type::<DragPayload>(ctx)
}

pub fn drag_end(
    ui: &egui::Ui,
    ribbon: Rect,
    menu: Option<Rect>,
    dropped: bool,
    icon_of: &dyn Fn(&str) -> Option<String>,
    handles: &Handles,
) -> Option<String> {
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let (Some(d), Some(p)) = (egui::DragAndDrop::payload::<DragPayload>(ui.ctx()), pointer) else { return None };
    let leaves = !ribbon.contains(p) || menu.is_some_and(|menu| menu.contains(p));
    let removing = !d.from_menu && leaves;
    if let Some(icon) = icon_of(&d.id) {
        drag_ghost(ui, &icon, p, removing, handles);
    }
    if ui.input(|i| i.pointer.any_released()) && !dropped {
        egui::DragAndDrop::clear_payload(ui.ctx());
        if removing {
            return Some(d.id.clone());
        }
    }
    None
}

#[allow(dead_code)]
fn drag_onto(painter: &egui::Painter, resp: &egui::Response, id: &str, marker: Option<Rect>, group: usize, actions: &mut Vec<Action>) {
    if resp.drag_started() {
        resp.dnd_set_drag_payload(DragPayload { id: id.to_string(), from_menu: false });
    }
    if let Some(at) = marker
        && let Some(dragged) = resp.dnd_hover_payload::<DragPayload>()
        && dragged.id != id
    {
        crate::insertion_marker(painter, at.left() - 1.0, at.top() + 2.0, at.bottom() - 2.0);
    }
    if let Some(dragged) = resp.dnd_release_payload::<DragPayload>()
        && dragged.id != id
    {
        actions.push(Action::Drop { id: dragged.id.clone(), group, before: Some(id.to_string()) });
    }
}

fn drag_ghost(ui: &egui::Ui, icon: &str, at: Pos2, removing: bool, handles: &Handles) {
    let t = Tokens::get();
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("ribbon_drag_ghost")));
    let r = Rect::from_center_size(at + vec2(14.0, 16.0), vec2(30.0, 30.0));
    p.rect(r, t.radius_sm, t.toolbar.gamma_multiply(0.92), Stroke::new(1.0, if removing { t.error } else { t.accent }), egui::StrokeKind::Inside);
    crate::icons::paint_icon(&p, r.shrink(5.0), icon, f32::from(t.icon.a()) / 255.0);
    if removing {
        let s = Stroke::new(2.0, t.error);
        let x = Rect::from_center_size(r.right_top(), vec2(9.0, 9.0));
        p.circle_filled(x.center(), 7.0, t.toolbar);
        crate::icons::glyphs::cross(&p, x, s);
    }
    tanit_ui_registry::publish_handle(if removing { handles.drag_remove } else { handles.drag }, at);
}

pub struct Deferred {
    pub response: egui::Response,
    pub painter: egui::Painter,
    pub rect: Rect,
    pub background: egui::layers::ShapeIdx,
    pub label_slot: egui::layers::ShapeIdx,
    pub neutral: egui::Shape,
}

pub struct DeferredLook {
    pub id: String,
    pub selected: bool,
    pub kept: bool,
    pub running: bool,
    pub focus_ring: bool,
    pub label: Option<String>,
    pub enabled: bool,
    pub name: String,
    pub checkable: bool,
    pub accent: TabAccent,
}

pub fn paint_deferred(ui: &egui::Ui, items: Vec<(Deferred, DeferredLook)>, namespace: &str) {
    let t = Tokens::get();
    let mut count = 0;
    for (paint, look) in items {
        let ink = if !look.enabled {
            t.text_dim
        } else if look.selected {
            t.selected_ink
        } else {
            t.text
        };
        let neutral = if look.running {
            egui::Shape::Rect(egui::epaint::RectShape::new(
                paint.rect,
                t.radius_sm,
                look.accent.soft,
                Stroke::new(1.0, look.accent.color),
                egui::StrokeKind::Inside,
            ))
        } else {
            paint.neutral
        };
        let background = if look.selected {
            count += 1;
            tanit_ui_registry::publish_target(&format!("{namespace}:pressed:{}", look.id), paint.rect);
            if look.kept {
                egui::Shape::Vec(vec![neutral, crate::persistent_kept_shape(ui, &paint.response, paint.rect)])
            } else {
                crate::persistent_button_shape(ui, &paint.response, paint.rect)
            }
        } else if paint.response.has_focus() && look.focus_ring {
            egui::Shape::Vec(vec![neutral, crate::native_button_focus(ui, &paint.response, paint.rect)])
        } else {
            neutral
        };
        paint.painter.set(paint.background, background);
        if paint.response.has_focus() {
            tanit_ui_registry::publish_target(&format!("{namespace}:focus:{}", look.id), paint.rect);
        }
        if let Some(label) = &look.label {
            let galley = button_galley_weight(&paint.painter, label, paint.rect.width() - BUTTON_LABEL_PADDING, ink, look.selected);
            let at = pos2(paint.rect.center().x, label_top(paint.rect, galley.size().y));
            paint.painter.set(paint.label_slot, egui::Shape::galley(at, galley, ink));
        }
        paint.response.widget_info(|| {
            if look.checkable {
                egui::WidgetInfo::selected(egui::Role::Button, look.enabled, look.selected, &look.name)
            } else {
                egui::WidgetInfo::labeled(egui::Role::Button, look.enabled, &look.name)
            }
        });
    }
    tanit_ui_registry::publish_count(&format!("{namespace}:pressed"), count as f64);
}

#[cfg(test)]
#[path = "ribbon_tests.rs"]
mod tests;
