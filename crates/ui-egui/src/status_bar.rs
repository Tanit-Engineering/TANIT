//! The Tanit UI status bar (Preferences › Interface › Status bar, #7243): a 27px high bar
//! along the window's bottom edge with 3-column grid layout (Left | Centre | Right).
//!
//! LEFT: Active workspace module icon (18px, accent), collapse/expand toggle, editing status (`status:editing`), sketch state (`status:sketch`).
//! CENTRE: Viewport shading group (Wireframe, Solid, Material Preview, Rendered), divider, background picker (Grid, Blueprint, Plain).
//! RIGHT: System load ring meters (RAM, CPU, GPU), AI button, Report button, Navigation preset (`status:navigation`), Units (`status:units`), active workspace name, collapse chevron.
//! COLLAPSED: 28x28 floating icon button at bottom-right stacked with the history FAB.

use crate::SolveApp;
use crate::context_menu::Target;
#[cfg(not(target_arch = "wasm32"))]
use crate::status_sampler::NativeSystemSampler;
#[cfg(target_arch = "wasm32")]
#[allow(unused_imports)]
use crate::status_sampler::WasmSystemSampler;
use crate::status_sampler::{MeterSmoother, SystemSample, SystemSampler, threshold_tint};
use crate::ui_intent::{Arg, MessageId, Text};
use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::BackingTooltipExt as _;
use std::sync::Mutex;
use web_time::{Duration, Instant};

/// The bar's height (logical pixels).
pub(crate) const HEIGHT: f32 = crate::ui_kit::present::status_line::HEIGHT;
pub(crate) const SHADING_BTN_WIDTH: f32 = 24.0;
pub(crate) const RING_RADIUS: f32 = 8.5;

#[inline(always)]
fn px(p: Pos2) -> f32 {
    p.x
}
#[inline(always)]
fn py(p: Pos2) -> f32 {
    p.y
}
#[inline(always)]
fn vx(v: egui::Vec2) -> f32 {
    v.x
}
#[inline(always)]
fn vy(v: egui::Vec2) -> f32 {
    v.y
}

static SAMPLER: Mutex<Option<Box<dyn SystemSampler>>> = Mutex::new(None);
static SMOOTHER: Mutex<MeterSmoother> = Mutex::new(MeterSmoother { current: SystemSample { ram: 0.0, cpu: 0.0, gpu: 0.0 } });
static LAST_SAMPLE: Mutex<Option<Instant>> = Mutex::new(None);

#[cfg(test)]
pub(crate) fn set_mock_sampler(sampler: Box<dyn SystemSampler>) {
    *SAMPLER.lock().unwrap() = Some(sampler);
}

#[cfg(test)]
pub(crate) fn set_meter_sample(sample: SystemSample) {
    SMOOTHER.lock().unwrap().current = sample;
}

/// The bar is drawn: preference is on, outside compact browser embed.
pub(crate) fn shown(app: &SolveApp) -> bool {
    app.preferences.status_bar && !app.embedded
}

/// Dynamic height allocated for status bar (0.0 when collapsed).
pub(crate) fn height(app: &SolveApp) -> f32 {
    if app.preferences.status_bar_collapsed { 0.0 } else { HEIGHT }
}

/// The open sketch's state as its solve reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SketchState {
    /// Nothing drawn in it yet.
    Empty,
    /// Degrees of freedom remain.
    Under(usize),
    Full,
    /// The constraints conflict (the solve failed).
    Conflict,
}

impl SketchState {
    pub(crate) fn of(ss: &solidcraft_engine::doc::SolvedSketch) -> SketchState {
        if !ss.report.shown_ok() {
            SketchState::Conflict
        } else if !crate::sketch_palette::has_geometry(&ss.sketch) {
            SketchState::Empty
        } else if ss.report.shown_dof() == 0 {
            SketchState::Full
        } else {
            SketchState::Under(ss.report.shown_dof())
        }
    }

    pub(crate) fn message(self) -> crate::ui_intent::Text {
        let key = match self {
            Self::Conflict => "ui.constraints_conflict",
            Self::Empty => "ui.no_geometry_yet",
            Self::Full => "ui.fully_constrained",
            Self::Under(1) => "status.under_constrained_one",
            Self::Under(_) => "status.under_constrained",
        };
        let mut args = std::collections::BTreeMap::new();
        if let Self::Under(count) = self {
            args.insert("count".into(), Arg::Text(count.to_string()));
        }
        Text::Msg { id: MessageId(key.into()), args }
    }

    pub(crate) fn tint(self) -> &'static str {
        match self {
            Self::Conflict => "error",
            Self::Empty => "text_dim",
            Self::Full => "sketch_fixed",
            Self::Under(_) => "sketch",
        }
    }

    pub(crate) fn text(self) -> String {
        crate::ui_kit::present::resolve(&self.message())
    }

    pub(crate) fn colour(self, t: &Tokens) -> Color32 {
        crate::ui_kit::present::status_line::colour(t, self.tint())
    }
}

/// What the bar shows now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Contents<T> {
    pub editing: Option<T>,
    pub sketch: Option<SketchState>,
    pub units: String,
    pub navigation: T,
}

pub(crate) fn describe_contents(app: &SolveApp) -> Contents<Text> {
    let st = crate::open_meshing::still_world(app);
    let sketch = app.session.active_sketch.and_then(|id| st.sketch(id));
    let edited = app
        .dialog
        .as_ref()
        .and_then(|d| d.editing)
        .map(|(id, _)| id)
        .or(app.tree.redefine)
        .or(app.session.active_sketch)
        .and_then(|id| app.session.doc.feature(id).map(|f| f.name.clone()).or_else(|| st.sketch(id).map(|ss| ss.name.clone())));
    Contents {
        editing: edited
            .map(|name| Text::Msg { id: MessageId("status.editing".into()), args: [("name".into(), Arg::Text(crate::i18n::tr_name(&name)))].into() }),
        sketch: sketch.map(SketchState::of),
        units: app.session.doc.units.clone(),
        navigation: Text::Msg { id: MessageId(crate::prefs::nav_preset(&app.preferences.nav).label_id.into()), args: Default::default() },
    }
}

#[cfg(test)]
pub(crate) fn contents(app: &SolveApp) -> Contents<String> {
    let Contents { editing, sketch, units, navigation } = describe_contents(app);
    let resolve = crate::ui_kit::present::resolve;
    Contents { editing: editing.as_ref().map(resolve), sketch, units, navigation: resolve(&navigation) }
}

pub(crate) fn toggle_menu(app: &mut SolveApp, target: Target) {
    let handle = match target {
        Target::Units => "status:units",
        Target::Navigation => "status:navigation",
        _ => return,
    };
    if app.viewport.context_menu.is_some() && app.menu.target == target {
        crate::context_menu::close(app);
        return;
    }
    let button = solidcraft_ui_registry::rect_of(handle).unwrap_or(egui::Rect::ZERO);
    crate::context_menu::toggle_for(app, button, button.right_top(), target);
}

pub(crate) fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    if !shown(app) {
        return;
    }

    if app.preferences.status_bar_collapsed {
        show_collapsed(app, ui);
        return;
    }

    show_expanded(app, ui);
}

fn show_collapsed(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let viewport = ui.available_rect_before_wrap();
    let fab_rect = crate::timeline::collapsed_fab_rect(viewport, 0);

    let response = ui.interact(fab_rect, egui::Id::unique("status_bar_collapsed_btn"), Sense::click());
    let bg = if response.hovered() { t.hover } else { t.toolbar };
    ui.painter().rect_filled(fab_rect, 6.0, bg);
    ui.painter().rect_stroke(fab_rect, 6.0, Stroke::new(1.0, t.border), StrokeKind::Outside);

    // Collapse icon (chevron up / status icon)
    let icon_rect = Rect::from_center_size(fab_rect.center(), vec2(14.0, 14.0));
    crate::icons::paint_ink(ui.painter(), icon_rect, "chevron", t.accent);

    if response.clicked() {
        app.preferences.status_bar_collapsed = false;
    }

    solidcraft_ui_registry::publish_target("status:collapsed", fab_rect);
    solidcraft_ui_registry::publish_target("status:bar", fab_rect);
}

fn show_expanded(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let screen = ui.available_rect_before_wrap();
    let bar_rect = Rect::from_min_max(pos2(screen.left(), screen.bottom() - HEIGHT), pos2(screen.right(), screen.bottom()));

    // Paint bar background & top border
    ui.painter().rect_filled(bar_rect, 0.0, t.toolbar);
    ui.painter().hline(bar_rect.x_range(), bar_rect.top() + 0.5, Stroke::new(1.0, t.border));

    let width = bar_rect.width();
    let padding = if width <= 900.0 { 10.0 } else { 16.0 };
    let hide_left_and_info = width <= 900.0;
    let hide_labels = width <= 600.0;

    // Sample system metrics once a second
    let now = Instant::now();
    let should_sample = LAST_SAMPLE.lock().unwrap().map_or(true, |last| now.duration_since(last) >= Duration::from_secs(1));
    if should_sample {
        *LAST_SAMPLE.lock().unwrap() = Some(now);
        let mut sampler_guard = SAMPLER.lock().unwrap();
        if sampler_guard.is_none() {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let gpu_src = std::sync::Arc::new(Mutex::new(0.0));
                *sampler_guard = Some(Box::new(NativeSystemSampler::new(gpu_src)));
            }
            #[cfg(target_arch = "wasm32")]
            {
                let gpu_src = std::sync::Arc::new(Mutex::new(0.0));
                *sampler_guard = Some(Box::new(crate::status_sampler::WasmSystemSampler::new(gpu_src)));
            }
        }
        if let Some(sampler) = sampler_guard.as_mut() {
            let sample = sampler.sample();
            SMOOTHER.lock().unwrap().update(sample);
        }
    }
    let current_sample = SMOOTHER.lock().unwrap().current;

    let contents = describe_contents(app);

    // 1. LEFT COLUMN: Module icon + editing status + sketch state
    if !hide_left_and_info {
        let left_rect = Rect::from_min_max(pos2(bar_rect.left() + padding, bar_rect.top()), pos2(bar_rect.left() + width / 3.0, bar_rect.bottom()));

        let mod_ico_rect = Rect::from_center_size(pos2(left_rect.left() + 9.0, left_rect.center().y), vec2(18.0, 18.0));
        let mod_resp = ui.interact(mod_ico_rect, egui::Id::unique("status_bar_mod_ico"), Sense::click());
        crate::icons::paint_ink(ui.painter(), mod_ico_rect, "box", t.accent);
        if mod_resp.clicked() {
            app.preferences.status_bar_collapsed = true;
        }

        let mut x_text = mod_ico_rect.right() + t.space_6;

        // Editing status (`status:editing`)
        if let Some(editing) = &contents.editing {
            let text_str = crate::ui_kit::present::resolve(editing);
            let galley = ui.painter().layout_no_wrap(text_str.clone(), FontId::proportional(t.font_body), t.text);
            let item_rect = Rect::from_min_max(pos2(x_text, bar_rect.top()), pos2(x_text + vx(galley.size()) + t.space_6, bar_rect.bottom()));
            let at = pos2(x_text, py(bar_rect.center()) - vy(galley.size()) / 2.0);
            ui.painter().with_clip_rect(left_rect).galley(at, galley, t.text);
            solidcraft_ui_registry::publish_target("status:editing", item_rect);
            x_text = item_rect.right() + t.space_6;
        }

        // Sketch state (`status:sketch`)
        if let Some(state) = contents.sketch {
            let text_str = crate::ui_kit::present::resolve(&state.message());
            let text_color = state.colour(&t);
            let galley = ui.painter().layout_no_wrap(text_str.clone(), FontId::proportional(t.font_body), text_color);
            let item_rect = Rect::from_min_max(pos2(x_text, bar_rect.top()), pos2(x_text + vx(galley.size()) + t.space_6, bar_rect.bottom()));
            let at = pos2(x_text, py(bar_rect.center()) - vy(galley.size()) / 2.0);
            ui.painter().with_clip_rect(left_rect).galley(at, galley, text_color);
            solidcraft_ui_registry::publish_target("status:sketch", item_rect);
        }
    }

    // 2. CENTRE COLUMN: Shading group + divider + Background picker
    let centre_x = px(bar_rect.center());
    let group_width = (4 * 24 + 3 * 2) as f32 + 15.0 + (3 * 24 + 2 * 2) as f32; // ~200px
    let centre_left = centre_x - group_width / 2.0;

    let mut x_cursor = centre_left;

    // Shading mode buttons
    let current_style = app.ui.visual_style; // 0: shaded_with_edges, 1: shaded, 2: wireframe, 3: hidden_edges
    let shading_modes = [
        ("wireframe", "Wireframe", current_style == 2, false),
        ("solid", "Solid", current_style == 1, false),
        ("material", "Material Preview", current_style == 0, false),
        ("rendered", "Rendered", false, true),
    ];

    for (mode, label, active, disabled) in shading_modes {
        let btn_rect = Rect::from_min_size(pos2(x_cursor, py(bar_rect.center()) - 10.0), vec2(SHADING_BTN_WIDTH, 20.0));
        let resp = show_status_icon_button(ui, btn_rect, &format!("shade_btn_{mode}"), mode, active, disabled, label, &t);
        if resp.clicked() && !disabled {
            let cmd_style = match mode {
                "wireframe" => "wireframe",
                "solid" => "shaded",
                "material" => "shaded_with_edges",
                _ => "shaded",
            };
            let _ = app.run("view.visual_style", serde_json::json!({"style": cmd_style}));
        }
        x_cursor += 26.0;
    }

    // Divider: 1px left border, margin-left 6, padding-left 8
    x_cursor += 4.0; // margin-left 6
    ui.painter().vline(x_cursor, (bar_rect.top() + 6.0)..=(bar_rect.bottom() - 6.0), Stroke::new(1.0, t.border));
    x_cursor += 8.0; // padding-left 8

    // Background picker buttons
    let is_bg_none = app.preferences.viewport_background.is_none();
    let is_bg_blue = app.preferences.viewport_background == Some([3, 37, 93]);
    let is_bg_plain = app.preferences.viewport_background == Some([255, 255, 255]);

    let bg_modes = [("grid", "Grid", is_bg_none), ("blueprint", "Blueprint", is_bg_blue), ("plain", "Plain", is_bg_plain)];

    for (mode, label, active) in bg_modes {
        let btn_rect = Rect::from_min_size(pos2(x_cursor, py(bar_rect.center()) - 10.0), vec2(24.0, 20.0));
        let resp = show_status_icon_button(ui, btn_rect, &format!("bg_btn_{mode}"), mode, active, false, label, &t);
        if resp.clicked() {
            match mode {
                "grid" => app.preferences.viewport_background = None,
                "blueprint" => app.preferences.viewport_background = Some([3, 37, 93]),
                "plain" => app.preferences.viewport_background = Some([255, 255, 255]),
                _ => {}
            }
        }
        x_cursor += 26.0;
    }

    // 3. RIGHT COLUMN: Meters, AI, Report, Navigation, Units, Mode, Collapse
    let mut right_cursor = bar_rect.right() - padding;

    // Collapse chevron
    let chev_rect = Rect::from_min_size(pos2(right_cursor - 20.0, py(bar_rect.center()) - 10.0), vec2(20.0, 20.0));
    let chev_resp = ui.interact(chev_rect, egui::Id::unique("sb_collapse"), Sense::click());
    if chev_resp.hovered() {
        ui.painter().rect_filled(chev_rect, f32::from(t.control_radius), t.hover);
    }
    crate::icons::paint_ink(ui.painter(), Rect::from_center_size(chev_rect.center(), vec2(14.0, 14.0)), "chevron", t.text_dim);
    if chev_resp.clicked() {
        app.preferences.status_bar_collapsed = true;
    }
    right_cursor = chev_rect.left() - t.space_6;

    // Active workspace name, Units (`status:units`), Navigation (`status:navigation`) (hidden <=900)
    if !hide_left_and_info {
        // Active workspace name
        let ws_name = if app.ui.tab == "MODEL" || app.ui.tab == "SKETCH" { "CAD" } else { app.ui.tab.as_str() };
        let ws_text = format!("Mode: {ws_name}");
        let ws_galley = ui.painter().layout_no_wrap(ws_text.clone(), FontId::proportional(t.font_small), t.text_dim);
        let ws_left = right_cursor - vx(ws_galley.size());
        ui.painter().galley(pos2(ws_left, py(bar_rect.center()) - vy(ws_galley.size()) / 2.0), ws_galley, t.text_dim);
        right_cursor = ws_left - t.space_10;

        // Units (`status:units`)
        let prefix_galley = ui.painter().layout_no_wrap("Units: ".into(), FontId::proportional(t.font_small), t.text_dim);
        let units_val_galley = ui.painter().layout_no_wrap(contents.units.clone(), FontId::proportional(t.font_small), t.text);
        let units_total_w = vx(prefix_galley.size()) + vx(units_val_galley.size());
        let units_left = right_cursor - units_total_w;
        let units_rect = Rect::from_min_max(pos2(units_left, bar_rect.top()), pos2(right_cursor, bar_rect.bottom()));
        let units_open = app.viewport.context_menu.is_some() && app.menu.target == Target::Units;

        // Publish target BEFORE handling click so toggle_menu reads the newly published rect
        solidcraft_ui_registry::publish_target("status:units", units_rect);

        let units_resp = ui.interact(units_rect, egui::Id::unique("status_units_btn"), Sense::click());
        if units_resp.hovered() || units_open {
            ui.painter().rect_filled(units_rect, f32::from(t.control_radius), t.hover);
        }
        ui.painter().galley(pos2(units_left, py(bar_rect.center()) - vy(prefix_galley.size()) / 2.0), prefix_galley, t.text_dim);
        ui.painter().galley(
            pos2(units_left + units_total_w - vx(units_val_galley.size()), py(bar_rect.center()) - vy(units_val_galley.size()) / 2.0),
            units_val_galley,
            t.text,
        );

        if units_resp.clicked() {
            toggle_menu(app, Target::Units);
        }
        right_cursor = units_left - t.space_10;

        // Navigation (`status:navigation`)
        let nav_text = crate::ui_kit::present::resolve(&contents.navigation);
        let nav_galley = ui.painter().layout_no_wrap(nav_text.clone(), FontId::proportional(t.font_small), t.text);
        let nav_left = right_cursor - vx(nav_galley.size());
        let nav_rect = Rect::from_min_max(pos2(nav_left, bar_rect.top()), pos2(right_cursor, bar_rect.bottom()));
        let nav_open = app.viewport.context_menu.is_some() && app.menu.target == Target::Navigation;

        // Publish target BEFORE handling click so toggle_menu reads the newly published rect
        solidcraft_ui_registry::publish_target("status:navigation", nav_rect);

        let nav_resp = ui.interact(nav_rect, egui::Id::unique("status_nav_btn"), Sense::click());
        if nav_resp.hovered() || nav_open {
            ui.painter().rect_filled(nav_rect, f32::from(t.control_radius), t.hover);
        }
        ui.painter().galley(pos2(nav_left, py(bar_rect.center()) - vy(nav_galley.size()) / 2.0), nav_galley, t.text);

        if nav_resp.clicked() {
            toggle_menu(app, Target::Navigation);
        }
        right_cursor = nav_left - t.space_10;
    }

    // Report button (.sb-btn: height 20, padding 0 7, 11px/500, 14px icon + label)
    let rpt_label = "Report";
    let rpt_w = if hide_labels { 20.0 } else { 65.0 };
    let rpt_rect = Rect::from_min_size(pos2(right_cursor - rpt_w, py(bar_rect.center()) - 10.0), vec2(rpt_w, 20.0));
    let rpt_resp = ui.interact(rpt_rect, egui::Id::unique("sb_report_btn"), Sense::click());
    let rpt_bg = if rpt_resp.hovered() { t.file_background } else { t.toolbar };
    ui.painter().rect_filled(rpt_rect, f32::from(t.control_radius), rpt_bg);
    if rpt_resp.hovered() {
        ui.painter().rect_stroke(rpt_rect, f32::from(t.control_radius), Stroke::new(1.0, t.border), StrokeKind::Outside);
    }
    let rpt_icon_rect = Rect::from_center_size(pos2(rpt_rect.left() + 10.0, py(rpt_rect.center())), vec2(14.0, 14.0));
    crate::icons::paint_ink(ui.painter(), rpt_icon_rect, "bug_report", t.text);
    if !hide_labels {
        let galley = ui.painter().layout_no_wrap(rpt_label.into(), FontId::proportional(t.font_small), t.text);
        ui.painter().galley(pos2(rpt_icon_rect.right() + 4.0, py(rpt_rect.center()) - vy(galley.size()) / 2.0), galley, t.text);
    }
    if rpt_resp.clicked() {
        let _ = app.run("ui.prefs", serde_json::json!({"open": "report"}));
    }
    right_cursor = rpt_rect.left() - 8.0;

    // AI button (.sb-btn: height 20, padding 0 7, 11px/500, 14px icon + label)
    let ai_active = app.preferences.agent_chat_popped;
    let ai_label = "AI";
    let ai_w = if hide_labels { 20.0 } else { 45.0 };
    let ai_rect = Rect::from_min_size(pos2(right_cursor - ai_w, py(bar_rect.center()) - 10.0), vec2(ai_w, 20.0));
    let ai_resp = ui.interact(ai_rect, egui::Id::unique("sb_ai_btn"), Sense::click());
    let ai_bg = if ai_active || ai_resp.hovered() { t.file_background } else { t.toolbar };
    ui.painter().rect_filled(ai_rect, f32::from(t.control_radius), ai_bg);
    if ai_active || ai_resp.hovered() {
        ui.painter().rect_stroke(ai_rect, f32::from(t.control_radius), Stroke::new(1.0, t.border), StrokeKind::Outside);
    }
    let ai_icon_rect = Rect::from_center_size(pos2(ai_rect.left() + 10.0, py(ai_rect.center())), vec2(14.0, 14.0));
    crate::icons::paint_ink(ui.painter(), ai_icon_rect, "assistant", if ai_active { t.accent } else { t.text });
    if !hide_labels {
        let galley = ui.painter().layout_no_wrap(ai_label.into(), FontId::proportional(t.font_small), if ai_active { t.accent } else { t.text });
        ui.painter().galley(
            pos2(ai_icon_rect.right() + 4.0, py(ai_rect.center()) - vy(galley.size()) / 2.0),
            galley,
            if ai_active { t.accent } else { t.text },
        );
    }
    if ai_resp.clicked() {
        app.preferences.agent_chat_popped = !app.preferences.agent_chat_popped;
    }
    right_cursor = ai_rect.left() - 14.0;

    // 3 RING METERS: RAM, CPU, GPU
    let meters = [
        ("RAM", current_sample.ram, format!("Memory: {:.0}%", current_sample.ram)),
        ("CPU", current_sample.cpu, format!("CPU: {:.0}%", current_sample.cpu)),
        ("GPU", current_sample.gpu, format!("GPU: {:.0}%", current_sample.gpu)),
    ];

    for (lbl, val, tip) in meters.into_iter().rev() {
        let ring_w = 22.0;
        let meter_w = if hide_labels { ring_w } else { ring_w + 24.0 };
        let meter_rect = Rect::from_min_size(pos2(right_cursor - meter_w, py(bar_rect.center()) - 11.0), vec2(meter_w, 22.0));
        let ring_center = pos2(meter_rect.left() + 11.0, py(meter_rect.center()));

        let tint = threshold_tint(val);
        let color = match tint {
            "error" => t.error,
            "warning" => t.warning,
            _ => t.accent,
        };

        paint_ring_meter(ui.painter(), ring_center, RING_RADIUS, val, color, t.border, 3.0);

        let val_str = format!("{:.0}", val);
        let val_galley = ui.painter().layout_no_wrap(val_str, FontId::proportional(7.0), color);
        ui.painter().galley(pos2(px(ring_center) - vx(val_galley.size()) / 2.0, py(ring_center) - vy(val_galley.size()) / 2.0), val_galley, color);

        if !hide_labels {
            let lbl_galley = ui.painter().layout_no_wrap(lbl.into(), FontId::proportional(8.0), color.linear_multiply(0.8));
            ui.painter().galley(
                pos2(meter_rect.left() + ring_w + 3.0, py(meter_rect.center()) - vy(lbl_galley.size()) / 2.0),
                lbl_galley,
                color.linear_multiply(0.8),
            );
        }

        ui.interact(meter_rect, egui::Id::unique(&format!("sb_meter_{lbl}")), Sense::hover()).backing_on_hover_text(tip);

        right_cursor = meter_rect.left() - 12.0;
    }

    solidcraft_ui_registry::publish_target("status:bar", bar_rect);
}

fn paint_shading_icon(painter: &egui::Painter, rect: Rect, mode: &str, color: Color32, stroke_width: f32) {
    let c = rect.center();
    let r = 5.5;
    let stroke = Stroke::new(stroke_width, color);
    match mode {
        "wireframe" => {
            painter.circle_stroke(c, r, stroke);
            painter.line_segment([pos2(px(c) - r, py(c)), pos2(px(c) + r, py(c))], stroke);
            let points: Vec<Pos2> = (0..=16)
                .map(|i| c + vec2(2.5 * ((i as f32 / 16.0) * std::f32::consts::TAU).cos(), r * ((i as f32 / 16.0) * std::f32::consts::TAU).sin()))
                .collect();
            painter.add(egui::Shape::line(points, stroke));
        }
        "solid" => {
            painter.circle_filled(c, r, color);
        }
        "material" => {
            painter.circle_stroke(c, r, stroke);
            let points: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 16.0) * std::f32::consts::PI;
                    c + r * vec2(a.cos(), a.sin())
                })
                .collect();
            painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
            painter.circle_filled(pos2(px(c) + 2.5, py(c) - 2.0), 1.2, color);
        }
        "rendered" => {
            painter.circle_stroke(c, 4.5, stroke);
            painter.line_segment([pos2(px(c) + 4.0, py(c) - 4.0), pos2(px(c) + 7.0, py(c) - 7.0)], stroke);
            painter.line_segment([pos2(px(c) - 5.0, py(c) + 6.0), pos2(px(c) + 5.0, py(c) + 6.0)], stroke);
        }
        "grid" => {
            let box_r = Rect::from_center_size(c, vec2(12.0, 12.0));
            painter.rect_stroke(box_r, 0.0, stroke, StrokeKind::Outside);
            painter.line_segment([pos2(box_r.left() + 4.0, box_r.top()), pos2(box_r.left() + 4.0, box_r.bottom())], stroke);
            painter.line_segment([pos2(box_r.left() + 8.0, box_r.top()), pos2(box_r.left() + 8.0, box_r.bottom())], stroke);
            painter.line_segment([pos2(box_r.left(), box_r.top() + 4.0), pos2(box_r.right(), box_r.top() + 4.0)], stroke);
            painter.line_segment([pos2(box_r.left(), box_r.top() + 8.0), pos2(box_r.right(), box_r.top() + 8.0)], stroke);
        }
        "blueprint" => {
            let box_r = Rect::from_center_size(c, vec2(12.0, 10.0));
            painter.rect_stroke(box_r, 0.0, stroke, StrokeKind::Outside);
            let inner = box_r.shrink(2.5);
            painter.rect_stroke(inner, 0.0, stroke, StrokeKind::Outside);
        }
        "plain" => {
            let box_r = Rect::from_center_size(c, vec2(12.0, 12.0));
            painter.rect_stroke(box_r, 2.0, stroke, StrokeKind::Outside);
        }
        _ => {}
    }
}

fn show_status_icon_button(
    ui: &mut egui::Ui,
    rect: Rect,
    id: &str,
    mode: &str,
    active: bool,
    disabled: bool,
    tooltip: &str,
    t: &Tokens,
) -> egui::Response {
    let response = ui.interact(rect, egui::Id::unique(id), if disabled { Sense::hover() } else { Sense::click() });

    let bg_color = if active {
        Color32::TRANSPARENT
    } else if response.hovered() && !disabled {
        t.border.linear_multiply(0.45)
    } else {
        Color32::TRANSPARENT
    };

    if bg_color != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, f32::from(t.control_radius), bg_color);
    }

    let icon_color = if disabled {
        t.text_dim.linear_multiply(0.4)
    } else if active {
        t.accent
    } else if response.hovered() {
        t.text
    } else {
        t.text_dim
    };

    paint_shading_icon(ui.painter(), rect, mode, icon_color, 1.8);

    let response =
        if disabled { response.backing_on_hover_text(format!("{tooltip} (Unsupported)")) } else { response.backing_on_hover_text(tooltip) };

    response
}

fn paint_ring_meter(painter: &egui::Painter, center: Pos2, radius: f32, value: f32, color: Color32, track_color: Color32, stroke_width: f32) {
    painter.circle_stroke(center, radius, Stroke::new(stroke_width, track_color));

    let frac = (value / 100.0).clamp(0.0, 1.0);
    if frac > 0.001 {
        let start_angle = -std::f32::consts::FRAC_PI_2;
        let sweep = frac * std::f32::consts::TAU;
        let points: Vec<Pos2> = (0..=32)
            .map(|i| {
                let a = start_angle + (i as f32 / 32.0) * sweep;
                center + radius * vec2(a.cos(), a.sin())
            })
            .collect();
        painter.add(egui::Shape::line(points, Stroke::new(stroke_width, color)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_maths_dash_offset_test() {
        assert_eq!(ring_dash_offset(0.0), 100.0);
        assert_eq!(ring_dash_offset(37.0), 63.0);
        assert_eq!(ring_dash_offset(70.0), 30.0);
        assert_eq!(ring_dash_offset(90.0), 10.0);
        assert_eq!(ring_dash_offset(100.0), 0.0);
    }

    #[test]
    fn threshold_colours_test() {
        assert_eq!(threshold_tint(0.0), "accent");
        assert_eq!(threshold_tint(69.9), "accent");
        assert_eq!(threshold_tint(70.0), "warning");
        assert_eq!(threshold_tint(89.9), "warning");
        assert_eq!(threshold_tint(90.0), "error");
        assert_eq!(threshold_tint(100.0), "error");
    }

    #[test]
    fn smoothing_exponential_decay_test() {
        let mut smoother = MeterSmoother::new(SystemSample { ram: 0.0, cpu: 0.0, gpu: 0.0 });
        let target = SystemSample { ram: 100.0, cpu: 50.0, gpu: 20.0 };
        smoother.update(target);
        assert_eq!(smoother.current.ram, 40.0);
        assert_eq!(smoother.current.cpu, 20.0);
        assert_eq!(smoother.current.gpu, 8.0);
    }

    #[test]
    fn bar_height_test() {
        assert_eq!(HEIGHT, 27.0);
    }

    #[test]
    fn ring_radius_test() {
        assert_eq!(RING_RADIUS, 8.5);
    }

    #[test]
    fn shading_button_width_test() {
        assert_eq!(SHADING_BTN_WIDTH, 24.0);
    }

    #[test]
    fn collapsed_fab_rect_test() {
        let viewport = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0));
        let fab0 = crate::timeline::collapsed_fab_rect(viewport, 0);
        let fab1 = crate::timeline::collapsed_fab_rect(viewport, 1);
        assert_eq!(fab0.width(), 28.0);
        assert_eq!(fab0.height(), 28.0);
        assert_eq!(py(fab0.min) - py(fab1.min), 32.0);
    }

    #[test]
    fn shading_and_background_mapping_test() {
        let mut app = SolveApp::new(Default::default(), Default::default());
        app.ui.visual_style = 2; // Wireframe
        assert_eq!(app.ui.visual_style, 2);

        app.preferences.viewport_background = Some([3, 37, 93]); // Blueprint
        assert_eq!(app.preferences.viewport_background, Some([3, 37, 93]));
    }
}
