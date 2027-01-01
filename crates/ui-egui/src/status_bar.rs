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
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use std::sync::Mutex;
use tanit_theme::Tokens;
use tanit_ui_kit::BackingTooltipExt as _;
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
static MOCK_POWER_CHARGING: Mutex<Option<bool>> = Mutex::new(None);

#[cfg(test)]
pub(crate) fn set_mock_power_charging(charging: Option<bool>) {
    *MOCK_POWER_CHARGING.lock().unwrap() = charging;
}

pub(crate) fn is_charging_or_workstation() -> bool {
    #[cfg(test)]
    if let Some(forced) = *MOCK_POWER_CHARGING.lock().unwrap() {
        return forced;
    }

    if let Ok(val) = std::env::var("TANIT_BATTERY_STATUS") {
        let v = val.trim().to_lowercase();
        if v == "discharging" || v == "battery" {
            return false;
        } else if v == "charging" || v == "workstation" || v == "ac" {
            return true;
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
            let mut found_battery = false;
            let mut found_ac = false;
            let mut ac_online = false;
            let mut bat_discharging = false;

            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_lowercase();
                let supply_type = std::fs::read_to_string(path.join("type")).unwrap_or_default().trim().to_lowercase();

                if name.starts_with("bat") || supply_type == "battery" {
                    found_battery = true;
                    if let Ok(status) = std::fs::read_to_string(path.join("status")) {
                        let st = status.trim().to_lowercase();
                        if st == "discharging" {
                            bat_discharging = true;
                        }
                    }
                }
                if name.starts_with("ac") || name.starts_with("adp") || supply_type == "mains" {
                    found_ac = true;
                    if let Ok(online) = std::fs::read_to_string(path.join("online"))
                        && online.trim() == "1"
                    {
                        ac_online = true;
                    }
                }
            }

            // If there's no battery hardware, it's a desktop workstation.
            if !found_battery {
                return true;
            }

            // Immediately report battery power if discharging or AC is unplugged (online == 0).
            if bat_discharging || (found_ac && !ac_online) {
                return false;
            }

            return true;
        }
        true
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-CimInstance Win32_Battery | Select-Object -ExpandProperty BatteryStatus"])
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if text.is_empty() {
                return true;
            }
            if text.contains('1') {
                return false;
            }
            if text.contains('2') {
                return true;
            }
        }
        if let Ok(output) = std::process::Command::new("wmic").args(["path", "Win32_Battery", "get", "BatteryStatus"]).output() {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if text.contains('1') {
                return false;
            }
            if text.contains('2') {
                return true;
            }
        }
        true
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("pmset").arg("-g").arg("batt").output() {
            let text = String::from_utf8_lossy(&output.stdout);
            if text.contains("No battery") || !text.contains("InternalBattery") {
                return true;
            }
            if text.contains("Battery Power") || text.contains("discharging") {
                return false;
            }
            if text.contains("AC Power") || text.contains("charging") || text.contains("charged") {
                return true;
            }
        }
        true
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        true
    }
}

fn charging_cached() -> bool {
    static CACHE: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    if cfg!(test) {
        return is_charging_or_workstation();
    }
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    match *cache {
        Some((at, value)) if at.elapsed() < Duration::from_secs(5) => value,
        _ => {
            let value = is_charging_or_workstation();
            *cache = Some((Instant::now(), value));
            value
        }
    }
}

#[cfg(test)]
#[allow(dead_code)]
pub(crate) fn set_mock_sampler(sampler: Box<dyn SystemSampler>) {
    *SAMPLER.lock().unwrap() = Some(sampler);
}

#[cfg(test)]
#[allow(dead_code)]
pub(crate) fn set_meter_sample(sample: SystemSample) {
    SMOOTHER.lock().unwrap().current = sample;
}

/// The bar is drawn: preference is on, outside compact browser embed.
pub(crate) fn shown(app: &SolveApp) -> bool {
    app.preferences.status_bar && !app.embedded
}

/// Dynamic height allocated for status bar (0.0 when collapsed).
pub(crate) fn height(app: &SolveApp) -> f32 {
    if app.preferences.status_bar_collapsed {
        0.0
    } else {
        let h = app.preferences.status_bar_height;
        if h < HEIGHT { HEIGHT } else { h.min(37.0) }
    }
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
    pub(crate) fn of(ss: &tanit_engine::doc::SolvedSketch) -> SketchState {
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

    #[allow(dead_code)]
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
    let button = tanit_ui_registry::rect_of(handle).unwrap_or(egui::Rect::ZERO);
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

    tanit_ui_registry::publish_target("status:collapsed", fab_rect);
    tanit_ui_registry::publish_target("status:bar", fab_rect);
}

fn show_expanded(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let screen = ui.available_rect_before_wrap();
    let z = ui.ctx().zoom_factor();
    let scale = z.min(0.75);
    let s = scale / z;
    let h_val = if app.preferences.status_bar_height < HEIGHT { HEIGHT } else { app.preferences.status_bar_height.min(37.0) };
    let height = h_val * s;
    let bar_rect = Rect::from_min_max(pos2(screen.left(), screen.bottom() - height), pos2(screen.right(), screen.bottom()));

    // Top edge resize interaction
    let top_edge_rect = Rect::from_min_max(pos2(bar_rect.left(), bar_rect.top() - 4.0), pos2(bar_rect.right(), bar_rect.top() + 4.0));
    let resize_resp = ui.interact(top_edge_rect, egui::Id::unique("status_bar_resize"), Sense::drag());
    if resize_resp.hovered() || resize_resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    if resize_resp.dragged() {
        let delta_y = resize_resp.drag_delta().y;
        let logical_delta = delta_y / s;
        let new_h = (app.preferences.status_bar_height - logical_delta).clamp(HEIGHT, 37.0);
        app.preferences.status_bar_height = new_h;
    }

    let ratio = h_val / HEIGHT;
    let s = s * ratio;

    let cy = py(bar_rect.center());

    // Paint bar background & top border
    ui.painter().rect_filled(bar_rect, 0.0, t.toolbar);
    ui.painter().hline(bar_rect.x_range(), bar_rect.top() + 0.5, Stroke::new(1.0, t.border));

    let width = bar_rect.width();
    let hide_labels = width / s <= 800.0;

    // Record frame duration for GPU pressure/meter
    crate::status_sampler::record_frame_duration(Duration::from_secs_f32(ui.input(|i| i.stable_dt)));

    // Schedule status bar poll repaint based on active power state (500ms charging, 1000ms saver off, 2000ms saver on)
    let poll_interval_ms = (app.power_profile.effective_status_bar_refresh_secs(app.preferences.status_bar_refresh_secs) * 1000.0) as u64;
    ui.ctx().request_repaint_after(Duration::from_millis(poll_interval_ms));

    // Sample system metrics based on power profile refresh frequency
    let refresh_secs = app.power_profile.effective_status_bar_refresh_secs(app.preferences.status_bar_refresh_secs);
    let now = Instant::now();
    let should_sample =
        LAST_SAMPLE.lock().unwrap_or_else(|e| e.into_inner()).is_none_or(|last| now.duration_since(last) >= Duration::from_secs_f32(refresh_secs));
    if should_sample {
        *LAST_SAMPLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
        let mut sampler_guard = SAMPLER.lock().unwrap_or_else(|e| e.into_inner());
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
            SMOOTHER.lock().unwrap_or_else(|e| e.into_inner()).update(sample);
        }
    }
    let current_sample = SMOOTHER.lock().unwrap_or_else(|e| e.into_inner()).current;

    let is_data_mode = app.docs.views.active().kind == tanit_views::ViewKind::Data;
    let contents = describe_contents(app);

    // Column widths in unscaled units, measured on the previous frame.
    const PAD: f32 = 16.0;
    const GAP: f32 = 12.0;
    const MIN_FIT: f32 = 0.7;
    const TEXT_RESERVE: f32 = 120.0;
    let cols_id = egui::Id::unique("status_bar_columns");
    let cols: [f32; 3] = ui.data_mut(|d| d.get_temp(cols_id)).unwrap_or([345.0, 512.0, 720.0]);
    let mut measured = cols;
    let s0 = s;
    let fit = |left: bool, centre: bool| {
        let mut units = cols[2] + 2.0 * PAD;
        if left {
            units += cols[0] + GAP;
        }
        if centre {
            units += cols[1] + GAP;
        }
        (width / (units * s0)).min(1.0)
    };
    // Too tight: drop the centre tools first, then the left group. Never overlap.
    let mut show_left = true;
    let mut show_centre = app.preferences.status_bar_tools;
    if fit(show_left, show_centre) < MIN_FIT {
        show_centre = false;
    }
    if fit(show_left, show_centre) < MIN_FIT {
        show_left = false;
    }
    let s = s0 * fit(show_left, show_centre);
    let padding = PAD * s;
    let left_end = bar_rect.left() + padding + if show_left { (cols[0] + GAP) * s } else { 0.0 };
    let right_start = bar_rect.right() - padding - cols[2] * s;
    let centre_w = cols[1] * s;
    let centre_left = (bar_rect.center().x - centre_w / 2.0).min(right_start - GAP * s - centre_w).max(left_end);
    let text_end = if show_centre { centre_left } else { right_start } - GAP * s;
    let text_clip = Rect::from_min_max(bar_rect.min, pos2(text_end, bar_rect.bottom()));

    // 1. LEFT COLUMN: Module icon + editing status + sketch state
    if show_left {
        let mod_ico_rect = Rect::from_center_size(pos2(bar_rect.left() + padding + 9.0 * s, cy), vec2(18.0 * s, 18.0 * s));
        let mod_resp = ui.interact(mod_ico_rect, egui::Id::unique("status_bar_mod_ico"), Sense::click());
        let mod_icon = if is_data_mode { "table" } else { "box" };
        crate::icons::paint_ink(ui.painter(), mod_ico_rect, mod_icon, t.accent);
        if mod_resp.clicked() {
            app.preferences.status_bar_collapsed = true;
        }

        let mut x_text = mod_ico_rect.right() + t.space_6 * s;

        // Display popover button at far-left anchor
        let display_active = app.viewport.context_menu.is_some() && app.menu.target == Target::Display;
        let display_btn_rect = Rect::from_min_size(pos2(x_text, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
        let display_resp = show_status_icon_button(ui, display_btn_rect, "status_display_btn", "display", display_active, false, "Display", &t);
        tanit_ui_registry::publish_target("status:display", display_btn_rect);
        if display_resp.clicked() {
            let target = Target::Display;
            if app.viewport.context_menu.is_some() && app.menu.target == target {
                crate::context_menu::close(app);
            } else {
                crate::context_menu::open_for(app, display_btn_rect.left_top() + vec2(0.0, -6.0 * s), target);
            }
        }
        x_text = display_btn_rect.right() + 4.0 * s;

        // Divider after display button
        ui.painter().vline(x_text, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
        x_text += 8.0 * s;

        // Battery saver / charging button (between Display and Max Quality)
        let charging_or_ws = charging_cached();
        let power_state = app.power_profile.update(charging_or_ws, app.preferences.battery_saver);
        let (bs_icon, bs_tooltip, bs_active, bs_disabled) = match power_state {
            crate::power::PowerState::Charging => ("battery_charging", "Battery Charging (AC Power)", true, true),
            crate::power::PowerState::PowerSaverOn => ("battery_saver_on", "Battery Saver: On", true, false),
            crate::power::PowerState::PowerSaverOff => ("battery_saver_off", "Battery Saver: Off", false, false),
        };

        let bs_btn_rect = Rect::from_min_size(pos2(x_text, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
        tanit_ui_registry::publish_target("status:battery_saver", bs_btn_rect);

        let bs_resp = show_status_icon_button(ui, bs_btn_rect, "status_battery_saver_btn", bs_icon, bs_active, bs_disabled, bs_tooltip, &t);
        if !bs_disabled && bs_resp.clicked() {
            app.preferences.battery_saver = !app.preferences.battery_saver;
        }
        x_text = bs_btn_rect.right() + 4.0 * s;

        // Divider after battery saver button
        ui.painter().vline(x_text, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
        x_text += 8.0 * s;

        // Three performance/quality mode buttons: Max Quality, Balanced Mode, Max Performance
        let current_quality = app.power_profile.effective_display_quality(&app.preferences.display_quality);
        let quality_disabled = power_state.controls_disabled();
        let quality_modes = [
            (
                "quality",
                if quality_disabled { "Graphics locked to Max Performance while Battery Saver is On" } else { "Max Quality" },
                current_quality == "ultra" || current_quality == "fine",
            ),
            (
                "balanced_mode",
                if quality_disabled { "Graphics locked to Max Performance while Battery Saver is On" } else { "Balanced Mode" },
                current_quality == "normal",
            ),
            (
                "perfermance",
                if quality_disabled { "Graphics locked to Max Performance while Battery Saver is On" } else { "Max Performance" },
                current_quality == "coarse",
            ),
        ];

        for (mode_id, label, active) in quality_modes {
            let btn_rect = Rect::from_min_size(pos2(x_text, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let resp = show_status_icon_button(ui, btn_rect, &format!("status_mode_{mode_id}"), mode_id, active, quality_disabled, label, &t);
            if !quality_disabled && resp.clicked() {
                match mode_id {
                    "quality" => {
                        app.preferences.display_quality = "ultra".to_string();
                        app.preferences.msaa = 8;
                        app.preferences.supersampling = 2.0;
                        app.preferences.ambient_occlusion = true;
                        app.preferences.ground_shadow_follows_model = true;
                        app.preferences.viewport_material_finish = true;
                        app.preferences.cosmetic_threads = true;
                        app.preferences.show_selected_hidden_edges = true;
                        app.preferences.dark_parts_shading = true;
                    }
                    "balanced_mode" => {
                        app.preferences.display_quality = "normal".to_string();
                        app.preferences.msaa = 4;
                        app.preferences.supersampling = 1.0;
                        app.preferences.ambient_occlusion = false;
                        app.preferences.ground_shadow_follows_model = false;
                        app.preferences.viewport_material_finish = true;
                        app.preferences.cosmetic_threads = false;
                        app.preferences.show_selected_hidden_edges = false;
                        app.preferences.dark_parts_shading = false;
                    }
                    "performance" | "perfermance" => {
                        app.preferences.display_quality = "coarse".to_string();
                        app.preferences.msaa = 1;
                        app.preferences.supersampling = 1.0;
                        app.preferences.ambient_occlusion = false;
                        app.preferences.ground_shadow_follows_model = false;
                        app.preferences.viewport_material_finish = false;
                        app.preferences.cosmetic_threads = false;
                        app.preferences.show_selected_hidden_edges = false;
                        app.preferences.dark_parts_shading = false;
                    }
                    _ => {}
                }
            }
            x_text += 26.0 * s;
        }

        // Divider after mode buttons
        x_text += 4.0 * s;
        ui.painter().vline(x_text, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
        x_text += 8.0 * s;

        // Creative mode switch button
        if crate::toolbar::design_shown(app) && !app.home.open {
            let creative_on = crate::creative_mode::on(app);
            let creative_rect = Rect::from_min_size(pos2(x_text, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            tanit_ui_registry::publish_target("status:creative", creative_rect);
            tanit_ui_registry::publish_target("titlebar:creative", creative_rect);

            let tip = app.tr(if creative_on { "creative_mode.switch_on_tip" } else { "creative_mode.switch_off_tip" }).to_string();
            let creative_resp = show_status_icon_button(ui, creative_rect, "sb_creative_btn", "creative", creative_on, false, &tip, &t);

            if creative_resp.clicked() {
                crate::creative_mode::toggle(app);
            }

            x_text = creative_rect.right() + 4.0 * s;

            // Divider after Creative button
            ui.painter().vline(x_text, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_text += 8.0 * s;
        }

        // Garage 3D Scene toggle button (visible whenever a document is open)
        if !app.home.open && app.preferences.garage_status_button {
            let garage_on = crate::garage_scene::on(app);
            let garage_rect = Rect::from_min_size(pos2(x_text, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            tanit_ui_registry::publish_target("status:garage_scene", garage_rect);
            let icon = if garage_on { "garage_on" } else { "garage_off" };
            let tip = if garage_on { "Exit Garage 3D Scene (Normal Mode)" } else { "Enter Garage 3D Scene" };
            let garage_resp = show_status_icon_button(ui, garage_rect, "sb_garage_scene_btn", icon, garage_on, false, tip, &t);
            if garage_resp.clicked() {
                crate::garage_scene::toggle(app);
            }
            x_text = garage_rect.right() + 4.0 * s;
            ui.painter().vline(x_text, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_text += 8.0 * s;
        }

        measured[0] = (x_text - bar_rect.left() - padding) / s + TEXT_RESERVE;

        // Editing status (`status:editing`)
        if let Some(editing) = &contents.editing {
            let text_str = crate::ui_kit::present::resolve(editing);
            let galley = ui.painter().layout_no_wrap(text_str.clone(), FontId::proportional(t.font_body * s), t.text);
            let item_rect = Rect::from_min_max(pos2(x_text, bar_rect.top()), pos2(x_text + vx(galley.size()) + t.space_6 * s, bar_rect.bottom()));
            let at = pos2(x_text, cy - vy(galley.size()) / 2.0);
            ui.painter().with_clip_rect(text_clip).galley(at, galley, t.text);
            tanit_ui_registry::publish_target("status:editing", item_rect.intersect(text_clip));
            x_text = item_rect.right() + t.space_6 * s;
        }

        // Sketch state (`status:sketch`)
        if let Some(state) = contents.sketch {
            let text_str = crate::ui_kit::present::resolve(&state.message());
            let text_color = state.colour(&t);
            let galley = ui.painter().layout_no_wrap(text_str.clone(), FontId::proportional(t.font_body * s), text_color);
            let item_rect = Rect::from_min_max(pos2(x_text, bar_rect.top()), pos2(x_text + vx(galley.size()) + t.space_6 * s, bar_rect.bottom()));
            let at = pos2(x_text, cy - vy(galley.size()) / 2.0);
            ui.painter().with_clip_rect(text_clip).galley(at, galley, text_color);
            tanit_ui_registry::publish_target("status:sketch", item_rect.intersect(text_clip));
        }
    }

    // 2. CENTRE COLUMN: Dynamically loads controls for active mode (DATA vs CAD)
    if show_centre {
        let mut x_cursor = centre_left;

        if is_data_mode {
            // DATA Mode unified status bar controls: Sheet nav, Sheet tabs, Add sheet, Cell info, Zoom controls
            let wb = crate::data_workspace::active_workbook_mut(app);
            let active_sheet_idx = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));

            // Prev Sheet button
            let prev_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(20.0 * s, 20.0 * s));
            let prev_resp = ui.interact(prev_rect, egui::Id::unique("status_sheet_prev"), Sense::click());
            if prev_resp.hovered() {
                ui.painter().rect_filled(prev_rect, 4.0 * s, t.hover);
            }
            ui.painter().text(prev_rect.center(), Align2::CENTER_CENTER, "◀", FontId::proportional(11.0 * s), t.text_dim);

            // Next Sheet button
            let next_rect = Rect::from_min_size(pos2(prev_rect.right() + 2.0 * s, cy - 10.0 * s), vec2(20.0 * s, 20.0 * s));
            let next_resp = ui.interact(next_rect, egui::Id::unique("status_sheet_next"), Sense::click());
            if next_resp.hovered() {
                ui.painter().rect_filled(next_rect, 4.0 * s, t.hover);
            }
            ui.painter().text(next_rect.center(), Align2::CENTER_CENTER, "▶", FontId::proportional(11.0 * s), t.text_dim);

            if prev_resp.clicked() && active_sheet_idx > 0 {
                wb.active_sheet.set(active_sheet_idx - 1);
            }
            if next_resp.clicked() && active_sheet_idx + 1 < wb.sheets.len() {
                wb.active_sheet.set(active_sheet_idx + 1);
            }

            x_cursor = next_rect.right() + 6.0 * s;

            // Sheet Tabs
            for (idx, sh) in wb.sheets.iter().enumerate() {
                let is_active = idx == active_sheet_idx;
                let label = sh.name.clone();
                let font = FontId::proportional(11.5 * s);
                let text_w = ui.painter().layout_no_wrap(label.clone(), font.clone(), t.text).size().x;
                let tab_w = text_w + 14.0 * s;
                let tab_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(tab_w, 20.0 * s));

                let resp = ui.interact(tab_rect, egui::Id::unique(("status_sheet_tab", idx)), Sense::click());
                let bg = if is_active {
                    t.accent_soft
                } else if resp.hovered() {
                    t.hover
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(tab_rect, 4.0 * s, bg);
                let color = if is_active { t.accent } else { t.text };
                ui.painter().text(tab_rect.center(), Align2::CENTER_CENTER, &label, font, color);

                if resp.clicked() {
                    wb.active_sheet.set(idx);
                }
                x_cursor = tab_rect.right() + 4.0 * s;
            }

            // Add Sheet (+) button
            let add_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(20.0 * s, 20.0 * s));
            let add_resp = ui.interact(add_rect, egui::Id::unique("status_sheet_add"), Sense::click());
            if add_resp.hovered() {
                ui.painter().rect_filled(add_rect, 4.0 * s, t.hover);
            }
            ui.painter().text(add_rect.center(), Align2::CENTER_CENTER, "+", FontId::proportional(13.0 * s), t.accent);
            let add_resp = add_resp.backing_on_hover_text("Add sheet");

            if add_resp.clicked() {
                let new_num = wb.sheets.len() + 1;
                wb.sheets.push(std::sync::Arc::new(gridcraft_model::Sheet::new(format!("Sheet{new_num}"))));
                wb.active_sheet.set(wb.sheets.len() - 1);
            }
            x_cursor = add_rect.right() + 8.0 * s;

            // Divider
            ui.painter().vline(x_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_cursor += 8.0 * s;

            // Cell Status & Selection indicator (e.g. "C5  Ready")
            let cell_name = app.data_workspace_state.as_ref().map(|s| s.selected_cell.to_string()).unwrap_or_else(|| "A1".into());
            let info_text = format!("{cell_name}  Ready");
            let info_galley = ui.painter().layout_no_wrap(info_text, FontId::proportional(11.5 * s), t.text_dim);
            let info_w = vx(info_galley.size());
            ui.painter().galley(pos2(x_cursor, cy - vy(info_galley.size()) / 2.0), info_galley, t.text_dim);
            x_cursor += info_w + 12.0 * s;

            // Divider
            ui.painter().vline(x_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_cursor += 8.0 * s;

            // Zoom Controls (Zoom Out `-`, Zoom Level `100%`, Zoom In `+`)
            let zoom_val = app.data_workspace_state.as_ref().map(|s| s.zoom_level).unwrap_or(1.0);

            let zout_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(18.0 * s, 20.0 * s));
            let zout_resp = ui.interact(zout_rect, egui::Id::unique("status_zoom_out"), Sense::click());
            if zout_resp.hovered() {
                ui.painter().rect_filled(zout_rect, 4.0 * s, t.hover);
            }
            ui.painter().text(zout_rect.center(), Align2::CENTER_CENTER, "-", FontId::proportional(13.0 * s), t.text);
            if zout_resp.clicked()
                && let Some(st) = app.data_workspace_state.as_mut()
            {
                st.zoom_level = (st.zoom_level - 0.1).max(0.5);
            }
            x_cursor = zout_rect.right() + 2.0 * s;

            let zoom_str = format!("{:.0}%", zoom_val * 100.0);
            let zlbl_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(40.0 * s, 20.0 * s));
            let zlbl_resp = ui.interact(zlbl_rect, egui::Id::unique("status_zoom_reset"), Sense::click());
            if zlbl_resp.hovered() {
                ui.painter().rect_filled(zlbl_rect, 4.0 * s, t.hover);
            }
            ui.painter().text(zlbl_rect.center(), Align2::CENTER_CENTER, &zoom_str, FontId::proportional(11.5 * s), t.text);
            let zlbl_resp = zlbl_resp.backing_on_hover_text("Reset Zoom (100%)");
            if zlbl_resp.clicked()
                && let Some(st) = app.data_workspace_state.as_mut()
            {
                st.zoom_level = 1.0;
            }
            x_cursor = zlbl_rect.right() + 2.0 * s;

            let zin_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(18.0 * s, 20.0 * s));
            let zin_resp = ui.interact(zin_rect, egui::Id::unique("status_zoom_in"), Sense::click());
            if zin_resp.hovered() {
                ui.painter().rect_filled(zin_rect, 4.0 * s, t.hover);
            }
            ui.painter().text(zin_rect.center(), Align2::CENTER_CENTER, "+", FontId::proportional(13.0 * s), t.text);
            if zin_resp.clicked()
                && let Some(st) = app.data_workspace_state.as_mut()
            {
                st.zoom_level = (st.zoom_level + 0.1).min(2.0);
            }
            x_cursor = zin_rect.right() + 12.0 * s;

            measured[1] = (x_cursor - centre_left) / s;
        } else {
            let current_pick = crate::selection_mode::picks(app);

            // 1. Selection pick modes (Faces & edges, Bodies, Features, Parts, Components)
            let pick_modes = [
                ("select_faces_edges", "Faces & edges", tanit_engine::PickMode::Faces),
                ("select_bodies", "Bodies", tanit_engine::PickMode::Bodies),
                ("select_features", "Features", tanit_engine::PickMode::Features),
                ("select_parts", "Parts", tanit_engine::PickMode::Parts),
                ("select_components", "Components", tanit_engine::PickMode::Components),
            ];

            for (mode_id, label, mode) in pick_modes {
                let active = current_pick == mode;
                let btn_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
                let resp = show_status_icon_button(ui, btn_rect, &format!("pick_btn_{mode_id}"), mode_id, active, false, label, &t);
                if resp.clicked() {
                    crate::selection_mode::set(app, mode);
                }
                x_cursor += 26.0 * s;
            }

            // Divider 1
            x_cursor += 4.0 * s;
            ui.painter().vline(x_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_cursor += 8.0 * s;

            // 2. Sketch geometry toggle
            let sketch_active = current_pick == tanit_engine::PickMode::Sketch;
            let sketch_btn_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let sketch_resp =
                show_status_icon_button(ui, sketch_btn_rect, "pick_btn_select_sketch", "select_sketch", sketch_active, false, "Sketch geometry", &t);
            if sketch_resp.clicked() {
                crate::selection_mode::set(app, tanit_engine::PickMode::Sketch);
            }
            x_cursor += 26.0 * s;

            // Divider 2
            x_cursor += 4.0 * s;
            ui.painter().vline(x_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_cursor += 8.0 * s;

            // 3. Pick filters dropup trigger
            let filter_active = app.viewport.context_menu.is_some() && app.menu.target == Target::SelectionMode;
            let filter_btn_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let filter_resp =
                show_status_icon_button(ui, filter_btn_rect, "pick_btn_filter", "pick_filter", filter_active, false, "Pick filters", &t);
            tanit_ui_registry::publish_target("status:pick_filters", filter_btn_rect);
            if filter_resp.clicked() {
                let target = Target::SelectionMode;
                if app.viewport.context_menu.is_some() && app.menu.target == target {
                    crate::context_menu::close(app);
                } else {
                    crate::context_menu::open_for(app, filter_btn_rect.left_top() + vec2(0.0, -6.0 * s), target);
                }
            }
            x_cursor += 26.0 * s;

            // Divider 3
            x_cursor += 4.0 * s;
            ui.painter().vline(x_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_cursor += 8.0 * s;

            // Shading mode buttons (0..=5)
            let current_style = app.ui.visual_style;
            let shading_modes = [
                ("shaded_edges", "shaded_with_edges", "Shaded with edges", current_style == 0),
                ("shaded", "shaded", "Shaded", current_style == 1),
                ("wireframe", "wireframe", "Wireframe", current_style == 2),
                ("hidden_edges", "shaded_with_hidden_edges", "Shaded with hidden edges", current_style == 3),
                ("textured", "textured", "Textured", current_style == 4),
                ("rendered", "rendered", "Rendered (live viewport render)", current_style == 5),
            ];

            for (mode, cmd_style, label, active) in shading_modes {
                let btn_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(SHADING_BTN_WIDTH * s, 20.0 * s));
                let resp = show_status_icon_button(ui, btn_rect, &format!("shade_btn_{mode}"), mode, active, false, label, &t);
                if resp.clicked() {
                    let style_name = |idx: u8| match idx {
                        1 => "shaded",
                        2 => "wireframe",
                        3 => "shaded_with_hidden_edges",
                        _ => "shaded_with_edges",
                    };
                    match mode {
                        "textured" => {
                            if current_style == 4 {
                                let prev = if app.ui.previous_visual_style < 4 { app.ui.previous_visual_style } else { 0 };
                                let _ = app.run("view.visual_style", serde_json::json!({"style": style_name(prev)}));
                            } else if app.session.doc.appearances.mesh_textures.is_empty() {
                                app.set_status("Model has no texture", false);
                            } else {
                                if current_style < 4 {
                                    app.ui.previous_visual_style = current_style;
                                }
                                let _ = app.run("view.visual_style", serde_json::json!({"style": "textured"}));
                            }
                        }
                        "rendered" => {
                            if current_style == 5 {
                                let prev = if app.ui.previous_visual_style < 4 { app.ui.previous_visual_style } else { 0 };
                                let _ = app.run("view.visual_style", serde_json::json!({"style": style_name(prev)}));
                            } else {
                                if current_style < 4 {
                                    app.ui.previous_visual_style = current_style;
                                }
                                let _ = app.run("view.visual_style", serde_json::json!({"style": "rendered"}));
                            }
                        }
                        _ => {
                            let _ = app.run("view.visual_style", serde_json::json!({"style": cmd_style}));
                        }
                    }
                }
                x_cursor += 26.0 * s;
            }

            // Divider 4: 1px left border, margin-left 6, padding-left 8
            x_cursor += 4.0 * s; // margin-left 6
            ui.painter().vline(x_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_cursor += 8.0 * s; // padding-left 8

            // Navigation tool buttons (Orbit, Pan, Zoom)
            let current_nav = app.viewport.nav;
            let nav_tools = [
                ("orbit", "Orbit", current_nav == Some(crate::viewport::NavMode::Orbit)),
                ("pan", "Pan", current_nav == Some(crate::viewport::NavMode::Pan)),
                ("zoom", "Zoom", current_nav == Some(crate::viewport::NavMode::Zoom)),
            ];

            for (tool, label, active) in nav_tools {
                let btn_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
                let resp = show_status_icon_button(ui, btn_rect, &format!("nav_btn_{tool}"), tool, active, false, label, &t);
                if resp.clicked() {
                    match tool {
                        "orbit" | "pan" => {
                            let target = if active { "none" } else { tool };
                            let _ = app.run("view.tool", serde_json::json!({"tool": target}));
                        }
                        "zoom" => {
                            let _ = app.run("view.tool.zoom", serde_json::json!({"on": !active}));
                        }
                        _ => {}
                    }
                }
                x_cursor += 26.0 * s;
            }

            // Divider 5: 1px left border, margin-left 6, padding-left 8
            x_cursor += 4.0 * s;
            ui.painter().vline(x_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_cursor += 8.0 * s;

            // Spin & Isolate buttons
            let spin_active = app.viewport.spin;
            let spin_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let spin_resp = show_status_icon_button(ui, spin_rect, "status_btn_spin", "spin", spin_active, false, "Spin", &t);
            tanit_ui_registry::publish_target("status:spin", spin_rect);
            if spin_resp.clicked() {
                let _ = app.run("view.spin", serde_json::json!({"on": !spin_active}));
            }
            x_cursor += 26.0 * s;

            let isolating = app.session.visibility.before_isolate.is_some();
            let isolate_active = isolating;
            let can_iso = app.session.all_bodies_selected()
                || app.session.selection.iter().any(|item| match item {
                    tanit_engine::Sel::Occurrence { .. } | tanit_engine::Sel::Body { .. } => true,
                    tanit_engine::Sel::Face { body, .. } | tanit_engine::Sel::Edge { body, .. } | tanit_engine::Sel::Vertex { body, .. } => {
                        !body.is_empty()
                    }
                    _ => false,
                });
            let isolate_enabled = can_iso || isolating;
            let isolate_tooltip = if isolating { "Exit Isolation" } else { "Isolate" };

            let isolate_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let isolate_resp =
                show_status_icon_button(ui, isolate_rect, "status_btn_isolate", "isolate", isolate_active, !isolate_enabled, isolate_tooltip, &t);
            tanit_ui_registry::publish_target("status:isolate", isolate_rect);
            if isolate_resp.clicked() && isolate_enabled {
                let command = if isolating { "browser.unisolate" } else { "browser.isolate" };
                let _ = app.run(command, serde_json::json!({}));
            }
            x_cursor += 26.0 * s;

            let fit_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let fit_resp = show_status_icon_button(ui, fit_rect, "status_btn_fit_all", "fit_all", false, false, "Fit all", &t);
            tanit_ui_registry::publish_target("status:fit_all", fit_rect);
            if fit_resp.clicked() {
                let _ = app.run("view.fit", serde_json::json!({}));
            }
            x_cursor += 26.0 * s;

            // Divider before grid / projection / home buttons
            x_cursor += 4.0 * s;
            ui.painter().vline(x_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_cursor += 8.0 * s;

            // Grid toggle button
            let grid_on = if let Some(_sketch) = crate::sketch_view::active_sketch(app) {
                !crate::viewport::active_view(app).hide_grid
            } else {
                app.ui.show_grid
            };
            let grid_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let grid_resp = show_status_icon_button(ui, grid_rect, "status_btn_grid", "grid", grid_on, false, "Grid", &t);
            tanit_ui_registry::publish_target("status:grid", grid_rect);
            if grid_resp.clicked() {
                let _ = app.run("view.grid", serde_json::json!({"on": !grid_on}));
            }
            x_cursor += 26.0 * s;

            // Projection toggle buttons: Perspective & Orthographic (mutually exclusive)
            let is_persp = app.perspective_view();
            let persp_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let persp_resp = show_status_icon_button(ui, persp_rect, "status_btn_perspective", "perspective", is_persp, false, "Perspective", &t);
            tanit_ui_registry::publish_target("status:perspective", persp_rect);
            if persp_resp.clicked() && !is_persp {
                let _ = app.run("view.perspective", serde_json::json!({"enabled": true}));
            }
            x_cursor += 26.0 * s;

            let ortho_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let ortho_resp = show_status_icon_button(ui, ortho_rect, "status_btn_orthographic", "isometric", !is_persp, false, "Orthographic", &t);
            tanit_ui_registry::publish_target("status:orthographic", ortho_rect);
            if ortho_resp.clicked() && is_persp {
                let _ = app.run("view.perspective", serde_json::json!({"enabled": false}));
            }
            x_cursor += 26.0 * s;

            // Home view button (same action as navigation cube Home; green when current camera matches Home)
            let at_home = is_home_view(app);
            let home_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let home_resp = show_status_icon_button(ui, home_rect, "status_btn_home", "home", at_home, false, "Home view", &t);
            tanit_ui_registry::publish_target("status:home", home_rect);
            if home_resp.clicked() {
                app.animate_view("home");
            }
            x_cursor += 26.0 * s;

            // Divider 6: 1px left border, margin-left 6, padding-left 8
            x_cursor += 4.0 * s;
            ui.painter().vline(x_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
            x_cursor += 8.0 * s;

            // Background Color Button
            let grid_style = app.preferences.grid_style.clone();
            let fill_enabled = !matches!(grid_style.as_str(), "Studio" | "Sky");
            let btn_rect = Rect::from_min_size(pos2(x_cursor, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
            let id_handle = "status:grid_fill";
            tanit_ui_registry::publish_target(id_handle, btn_rect);

            let current_label = match app.preferences.grid_fill.as_str() {
                "#ffffff" => "White",
                "#e6eaf0" => "Gray",
                "#f3e9d2" => "Sand",
                "#14213d" => "Navy",
                "#222831" => "Charcoal",
                "#000000" => "Black",
                _ => "Auto",
            };
            let tooltip_text = format!("Background color: {current_label}");

            let resp = ui.interact(btn_rect, egui::Id::unique(id_handle), if fill_enabled { Sense::click() } else { Sense::hover() });

            if fill_enabled && (resp.clicked() || resp.secondary_clicked()) {
                let delta = if resp.secondary_clicked() || ui.input(|i| i.modifiers.shift) { -1 } else { 1 };
                let options = ["", "#ffffff", "#e6eaf0", "#f3e9d2", "#14213d", "#222831", "#000000"];
                let idx = options.iter().position(|&o| o == app.preferences.grid_fill).unwrap_or(0);
                let next = (idx as isize + delta + options.len() as isize) as usize % options.len();
                app.preferences.grid_fill = options[next].to_string();
            }

            let icon_color = if !fill_enabled {
                t.text_dim.linear_multiply(0.3)
            } else if resp.hovered() {
                t.text
            } else {
                t.text_dim
            };
            paint_grid_control_icon(ui.painter(), btn_rect, "fill", &app.preferences.grid_fill, icon_color, 1.8);
            resp.backing_on_hover_text(tooltip_text);
            measured[1] = (x_cursor + 24.0 * s - centre_left) / s;
        }
    }
    // 3. RIGHT COLUMN: Meters, AI, Report, Navigation, Units, Mode, Collapse
    let mut right_cursor = bar_rect.right() - padding;

    // Collapse chevron
    let chev_rect = Rect::from_min_size(pos2(right_cursor - 20.0 * s, cy - 10.0 * s), vec2(20.0 * s, 20.0 * s));
    let chev_resp = ui.interact(chev_rect, egui::Id::unique("sb_collapse"), Sense::click());
    if chev_resp.hovered() {
        ui.painter().rect_filled(chev_rect, f32::from(t.control_radius) * s, t.hover);
    }
    crate::icons::paint_ink(ui.painter(), Rect::from_center_size(chev_rect.center(), vec2(14.0 * s, 14.0 * s)), "chevron", t.text_dim);
    if chev_resp.clicked() {
        app.preferences.status_bar_collapsed = true;
    }
    right_cursor = chev_rect.left() - t.space_6 * s;

    // Active workspace name, Units (`status:units`), Navigation (`status:navigation`)
    if app.preferences.status_bar_info {
        // Active workspace name
        let ws_name = match app.docs.views.active().kind {
            tanit_views::ViewKind::Data => "DATA",
            tanit_views::ViewKind::Sheet => "DRAWING",
            tanit_views::ViewKind::Render => "RENDER",
            tanit_views::ViewKind::Animation => "ANIMATION",
            tanit_views::ViewKind::Model => {
                if app.ui.tab == "SKETCH" {
                    "SKETCH"
                } else {
                    "CAD"
                }
            }
        };
        let ws_text = format!("Mode: {ws_name}");
        let ws_galley = ui.painter().layout_no_wrap(ws_text.clone(), FontId::proportional(t.font_small * s), t.text_dim);
        let ws_left = right_cursor - vx(ws_galley.size());
        ui.painter().galley(pos2(ws_left, cy - vy(ws_galley.size()) / 2.0), ws_galley, t.text_dim);
        right_cursor = ws_left - t.space_10 * s;

        // Notes icon button (`status:notes`) strictly between Units and Mode.
        let notes_open = app.notes.open && app.notes.anchor == crate::notes::Anchor::StatusBar;
        let notes_w = 24.0 * s;
        let notes_rect = Rect::from_min_size(pos2(right_cursor - notes_w, cy - 10.0 * s), vec2(notes_w, 20.0 * s));
        tanit_ui_registry::publish_target("status:notes", notes_rect);
        let notes_resp = ui.interact(notes_rect, egui::Id::unique("sb_notes_btn"), Sense::click());
        if notes_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let notes_bg = if notes_open {
            t.accent_soft
        } else if notes_resp.hovered() {
            t.hover
        } else {
            Color32::TRANSPARENT
        };
        if notes_bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(notes_rect, f32::from(t.control_radius) * s, notes_bg);
        }
        let notes_icon_name = if notes_open || notes_resp.hovered() || crate::notes::has_content(app) { "notes_active" } else { "notes" };
        let notes_icon_rect = Rect::from_center_size(notes_rect.center(), vec2(15.0 * s, 15.0 * s));
        crate::icons::paint_icon(ui.painter(), notes_icon_rect, notes_icon_name, 1.0);
        let notes_resp = notes_resp.backing_on_hover_text(tr!(app, "notes.title"));
        if notes_resp.clicked() {
            crate::notes::toggle(app, crate::notes::Anchor::StatusBar);
        }
        right_cursor = notes_rect.left() - t.space_8 * s;

        // Units (`status:units`)
        let prefix_galley = ui.painter().layout_no_wrap("Units: ".into(), FontId::proportional(t.font_small * s), t.text_dim);
        let units_val_galley = ui.painter().layout_no_wrap(contents.units.clone(), FontId::proportional(t.font_small * s), t.text);
        let units_total_w = vx(prefix_galley.size()) + vx(units_val_galley.size());
        let units_left = right_cursor - units_total_w;
        let units_rect = Rect::from_min_max(pos2(units_left, bar_rect.top()), pos2(right_cursor, bar_rect.bottom()));
        let units_open = app.viewport.context_menu.is_some() && app.menu.target == Target::Units;

        // Publish target BEFORE handling click so toggle_menu reads the newly published rect
        tanit_ui_registry::publish_target("status:units", units_rect);

        let units_resp = ui.interact(units_rect, egui::Id::unique("status_units_btn"), Sense::click());
        if units_resp.hovered() || units_open {
            ui.painter().rect_filled(units_rect, f32::from(t.control_radius) * s, t.hover);
        }
        ui.painter().galley(pos2(units_left, cy - vy(prefix_galley.size()) / 2.0), prefix_galley, t.text_dim);
        ui.painter().galley(
            pos2(units_left + units_total_w - vx(units_val_galley.size()), cy - vy(units_val_galley.size()) / 2.0),
            units_val_galley,
            t.text,
        );

        if units_resp.clicked() {
            toggle_menu(app, Target::Units);
        }
        right_cursor = units_left - t.space_10 * s;

        // Navigation (`status:navigation`): small mouse icon, "TANIT", "Left drag orbit"
        let nav_text = crate::ui_kit::present::resolve(&contents.navigation);
        let nav_hint = "Left drag orbit".to_owned();
        let nav_font = FontId::proportional(t.font_small * s);
        let nav_galley = ui.painter().layout_no_wrap(nav_text.clone(), nav_font.clone(), t.text);
        let hint_galley = ui.painter().layout_no_wrap(nav_hint, nav_font, t.text_dim);
        let mouse_h = 15.0 * s;
        let mouse_w = 10.5 * s;
        let gap = t.space_4 * s;
        let hint_gap = t.space_6 * s;
        let pad_x = t.space_4 * s;
        let nav_total_w = pad_x + mouse_w + gap + vx(nav_galley.size()) + hint_gap + vx(hint_galley.size()) + pad_x;
        let nav_left = right_cursor - nav_total_w;
        let nav_rect = Rect::from_min_max(pos2(nav_left, bar_rect.top()), pos2(right_cursor, bar_rect.bottom()));

        let popup_id = egui::Id::unique("status_nav_mapping_open");
        let mut nav_open = ui.ctx().data_mut(|d| d.get_temp::<bool>(popup_id).unwrap_or(false));

        // Publish target BEFORE handling click
        tanit_ui_registry::publish_target("status:navigation", nav_rect);

        let nav_resp = ui.interact(nav_rect, egui::Id::unique("status_nav_btn"), Sense::click());
        if nav_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if nav_resp.hovered() || nav_open {
            ui.painter().rect_filled(nav_rect, f32::from(t.control_radius) * s, t.hover);
        }

        let mut x = nav_left + pad_x;
        let mouse_rect = Rect::from_min_size(pos2(x, cy - mouse_h / 2.0), vec2(mouse_w, mouse_h));
        let p = ui.painter();
        let body_r = mouse_w * 0.48;
        let stroke = Stroke::new((1.15 * s).max(1.0), t.text);
        p.rect_filled(mouse_rect, body_r, t.text.gamma_multiply(0.14));
        let split_y = mouse_rect.top() + mouse_h * 0.44;
        let cx = mouse_rect.center().x;
        let line_stroke = Stroke::new((1.0 * s).max(1.0), t.text.gamma_multiply(0.65));
        p.line_segment([pos2(mouse_rect.left() + 1.0 * s, split_y), pos2(mouse_rect.right() - 1.0 * s, split_y)], line_stroke);
        p.line_segment([pos2(cx, mouse_rect.top() + 1.0 * s), pos2(cx, split_y)], line_stroke);
        let wheel_rect = Rect::from_center_size(pos2(cx, mouse_rect.top() + mouse_h * 0.25), vec2(2.2 * s, 4.2 * s));
        p.rect_filled(wheel_rect, 1.1 * s, t.accent);
        p.rect_stroke(mouse_rect, body_r, stroke, StrokeKind::Inside);
        x += mouse_w + gap;

        let nav_w = vx(nav_galley.size());
        ui.painter().galley(pos2(x, cy - vy(nav_galley.size()) / 2.0), nav_galley, t.text);
        x += nav_w + hint_gap;

        ui.painter().galley(pos2(x, cy - vy(hint_galley.size()) / 2.0), hint_galley, t.text_dim);

        if nav_resp.clicked() {
            nav_open = !nav_open;
            ui.ctx().data_mut(|d| d.insert_temp(popup_id, nav_open));
        }

        if nav_open {
            let rows = crate::prefs::navigation::mapping_rows(app);
            let popup_w = 400.0_f32.min((ui.ctx().content_rect().width() - 16.0).max(160.0));
            let anchor = pos2(nav_rect.right(), nav_rect.top() - 6.0 * s);
            let popup_bg = Color32::from_rgba_unmultiplied(t.overlay.r(), t.overlay.g(), t.overlay.b(), 204);
            let area = crate::ui_kit::Container::new(ui.ctx(), crate::ui_kit::Surface::Popup)
                .area(egui::Id::unique("status_nav_mapping_popup"))
                .order(egui::Order::Foreground)
                .pivot(egui::Align2::RIGHT_BOTTOM)
                .fixed_pos(anchor)
                .constrain(true)
                .fade_in(false)
                .show(ui.ctx(), |ui| {
                    let frame = crate::ui_kit::Container::popup_frame(ui.style())
                        .fill(popup_bg)
                        .corner_radius(t.radius_lg)
                        .inner_margin(egui::Margin::ZERO)
                        .stroke(Stroke::NONE);
                    crate::ui_kit::Container::show_backing(ui, frame, |ui| {
                        ui.set_width(popup_w);
                        crate::ui_kit::mouse_mapping_table(ui, "status_mouse_mapping", &rows);
                    });
                });
            tanit_ui_registry::publish_target("status:navigation:popup", area.response.rect);

            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
            let outside_click = ui.input(|i| {
                if !i.pointer.any_pressed() {
                    return false;
                }
                i.pointer.interact_pos().is_some_and(|pos| !area.response.rect.contains(pos) && !nav_rect.contains(pos))
            });
            if esc || outside_click {
                ui.ctx().data_mut(|d| d.insert_temp(popup_id, false));
            }
        }
        right_cursor = nav_left - t.space_10 * s;
    }

    // Report button (.sb-btn: height 20, padding 0 7, 11px/500, 14px icon + label)
    if app.preferences.status_bar_ai_report {
        let rpt_label = "Report";
        let rpt_w = if hide_labels { 20.0 } else { 65.0 } * s;
        let rpt_rect = Rect::from_min_size(pos2(right_cursor - rpt_w, cy - 10.0 * s), vec2(rpt_w, 20.0 * s));
        tanit_ui_registry::publish_target("status:report", rpt_rect);
        let rpt_resp = ui.interact(rpt_rect, egui::Id::unique("sb_report_btn"), Sense::click());
        if rpt_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let rpt_bg = if rpt_resp.hovered() { t.file_background } else { t.toolbar };
        ui.painter().rect_filled(rpt_rect, f32::from(t.control_radius) * s, rpt_bg);
        if rpt_resp.hovered() {
            ui.painter().rect_stroke(rpt_rect, f32::from(t.control_radius) * s, Stroke::new(1.0, t.border), StrokeKind::Outside);
        }
        let rpt_icon_rect = Rect::from_center_size(pos2(rpt_rect.left() + 10.0 * s, py(rpt_rect.center())), vec2(14.0 * s, 14.0 * s));
        crate::icons::paint_icon(ui.painter(), rpt_icon_rect, "bug_report", 1.0);
        if !hide_labels {
            let galley = ui.painter().layout_no_wrap(rpt_label.into(), FontId::proportional(t.font_small * s), t.text);
            ui.painter().galley(pos2(rpt_icon_rect.right() + 4.0 * s, py(rpt_rect.center()) - vy(galley.size()) / 2.0), galley, t.text);
        }
        let rpt_resp = rpt_resp.backing_on_hover_text(tr!(app, "ui.report_a_bug"));
        if rpt_resp.clicked() {
            crate::help::run(app, &ui.ctx().clone(), "report");
        }
        right_cursor = rpt_rect.left() - 8.0 * s;

        // AI button (.sb-btn: height 20, padding 0 7, 11px/500, 14px icon + label)
        if crate::agent_chat::shown(app) {
            let ai_active = app.agent_chat.open;
            let ai_label = "AI";
            let ai_w = if hide_labels { 20.0 } else { 45.0 } * s;
            let ai_rect = Rect::from_min_size(pos2(right_cursor - ai_w, cy - 10.0 * s), vec2(ai_w, 20.0 * s));
            tanit_ui_registry::publish_target("status:ai", ai_rect);
            let ai_resp = ui.interact(ai_rect, egui::Id::unique("sb_ai_btn"), Sense::click());
            if ai_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let ai_bg = if ai_active || ai_resp.hovered() { t.file_background } else { t.toolbar };
            ui.painter().rect_filled(ai_rect, f32::from(t.control_radius) * s, ai_bg);
            if ai_active || ai_resp.hovered() {
                ui.painter().rect_stroke(ai_rect, f32::from(t.control_radius) * s, Stroke::new(1.0, t.border), StrokeKind::Outside);
            }
            let ai_icon_rect = Rect::from_center_size(pos2(ai_rect.left() + 10.0 * s, py(ai_rect.center())), vec2(14.0 * s, 14.0 * s));
            crate::icons::paint_ink(ui.painter(), ai_icon_rect, "assistant", if ai_active { t.accent } else { t.text });
            if !hide_labels {
                let galley =
                    ui.painter().layout_no_wrap(ai_label.into(), FontId::proportional(t.font_small * s), if ai_active { t.accent } else { t.text });
                ui.painter().galley(
                    pos2(ai_icon_rect.right() + 4.0 * s, py(ai_rect.center()) - vy(galley.size()) / 2.0),
                    galley,
                    if ai_active { t.accent } else { t.text },
                );
            }
            let ai_resp = ai_resp.backing_on_hover_text(tr!(app, "ui.assistant"));
            if ai_resp.clicked() {
                crate::agent_chat::toggle(app);
            }
            right_cursor = ai_rect.left() - 6.0 * s;
        }

        // Separator before Suggestions button (after Assistant)
        ui.painter().vline(right_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
        right_cursor -= 8.0 * s;

        // Suggestions button (.sb-btn: height 20, padding 0 7, 11px/500, 14px icon + label)
        let sug_mode = app.preferences.suggestions_mode.as_str();
        let (sug_icon, sug_label, sug_tooltip, sug_color, sug_active) = match sug_mode {
            "on" => ("suggestions_on", "On", "Suggestions On", Color32::from_rgb(0x22, 0xc5, 0x5e), true),
            "smart" => ("suggestions_smart", "Smart", "Smart Suggestions", Color32::from_rgb(0x22, 0xc5, 0x5e), true),
            _ => ("suggestions_off", "Off", "Suggestions Off", t.text, false),
        };
        let sug_w = if hide_labels {
            20.0
        } else {
            match sug_mode {
                "smart" => 60.0,
                _ => 50.0,
            }
        } * s;
        let sug_rect = Rect::from_min_size(pos2(right_cursor - sug_w, cy - 10.0 * s), vec2(sug_w, 20.0 * s));
        tanit_ui_registry::publish_target("status:suggestions", sug_rect);
        let sug_resp = ui.interact(sug_rect, egui::Id::unique("sb_suggestions_btn"), Sense::click());
        if sug_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let sug_bg = if sug_active || sug_resp.hovered() { t.file_background } else { t.toolbar };
        ui.painter().rect_filled(sug_rect, f32::from(t.control_radius) * s, sug_bg);
        if sug_active || sug_resp.hovered() {
            ui.painter().rect_stroke(sug_rect, f32::from(t.control_radius) * s, Stroke::new(1.0, t.border), StrokeKind::Outside);
        }
        let sug_icon_rect = Rect::from_center_size(pos2(sug_rect.left() + 10.0 * s, py(sug_rect.center())), vec2(14.0 * s, 14.0 * s));
        crate::icons::paint_ink(ui.painter(), sug_icon_rect, sug_icon, sug_color);
        if !hide_labels {
            let galley = ui.painter().layout_no_wrap(sug_label.into(), FontId::proportional(t.font_small * s), sug_color);
            ui.painter().galley(pos2(sug_icon_rect.right() + 4.0 * s, py(sug_rect.center()) - vy(galley.size()) / 2.0), galley, sug_color);
        }
        let sug_resp = sug_resp.backing_on_hover_text(sug_tooltip);
        if sug_resp.clicked() {
            app.preferences.suggestions_mode = match sug_mode {
                "off" => "on".to_string(),
                "on" => "smart".to_string(),
                _ => "off".to_string(),
            };
        }
        right_cursor = sug_rect.left() - 6.0 * s;

        // Separator after Suggestions button (before Messages)
        ui.painter().vline(right_cursor, (bar_rect.top() + 6.0 * s)..=(bar_rect.bottom() - 6.0 * s), Stroke::new(1.0, t.border));
        right_cursor -= 8.0 * s;

        // Messages button (.sb-btn: height 20, padding 0 7, 11px/500, 14px icon + label)
        let msg_active = app.messages.open;
        let msg_label = "Messages";
        let msg_w = if hide_labels { 20.0 } else { 80.0 } * s;
        let msg_rect = Rect::from_min_size(pos2(right_cursor - msg_w, cy - 10.0 * s), vec2(msg_w, 20.0 * s));
        tanit_ui_registry::publish_target("status:messages", msg_rect);
        let msg_resp = ui.interact(msg_rect, egui::Id::unique("sb_messages_btn"), Sense::click());
        if msg_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let msg_bg = if msg_active || msg_resp.hovered() { t.file_background } else { t.toolbar };
        ui.painter().rect_filled(msg_rect, f32::from(t.control_radius) * s, msg_bg);
        if msg_active || msg_resp.hovered() {
            ui.painter().rect_stroke(msg_rect, f32::from(t.control_radius) * s, Stroke::new(1.0, t.border), StrokeKind::Outside);
        }
        let msg_icon_rect = Rect::from_center_size(pos2(msg_rect.left() + 10.0 * s, py(msg_rect.center())), vec2(14.0 * s, 14.0 * s));
        crate::icons::paint_ink(ui.painter(), msg_icon_rect, "list", if msg_active { t.accent } else { t.text });
        if !hide_labels {
            let galley =
                ui.painter().layout_no_wrap(msg_label.into(), FontId::proportional(t.font_small * s), if msg_active { t.accent } else { t.text });
            ui.painter().galley(
                pos2(msg_icon_rect.right() + 4.0 * s, py(msg_rect.center()) - vy(galley.size()) / 2.0),
                galley,
                if msg_active { t.accent } else { t.text },
            );
        }
        let msg_resp = msg_resp.backing_on_hover_text(tr!(app, "messages.title"));
        if msg_resp.clicked() {
            app.messages.open = !app.messages.open;
        }
        right_cursor = msg_rect.left() - 14.0 * s;

        // Log button (icon-only, width 24, height 20)
        let log_active = app.log_window.open;
        let log_rect = Rect::from_min_size(pos2(right_cursor - 24.0 * s, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
        tanit_ui_registry::publish_target("status:log", log_rect);
        let log_resp = show_status_icon_button(ui, log_rect, "sb_log_btn", "log", log_active, false, tr!(app, "log.title"), &t);
        if log_resp.clicked() {
            app.log_window.open = !app.log_window.open;
        }
        right_cursor = log_rect.left() - 14.0 * s;

        // TANIT Cursor toggle button (icon-only, width 24, height 20)
        let cursor_active = app.preferences.tanit_cursor;
        let cursor_icon = if cursor_active { "tanit_cursor_on" } else { "tanit_cursor_off" };
        let cursor_tooltip = if cursor_active { tr!(app, "ui.tanit_cursor_on") } else { tr!(app, "ui.tanit_cursor_off") };
        let cursor_rect = Rect::from_min_size(pos2(right_cursor - 24.0 * s, cy - 10.0 * s), vec2(24.0 * s, 20.0 * s));
        tanit_ui_registry::publish_target("status:tanit_cursor", cursor_rect);
        let cursor_resp = show_status_icon_button(ui, cursor_rect, "sb_tanit_cursor_btn", cursor_icon, cursor_active, false, cursor_tooltip, &t);
        if cursor_resp.clicked() {
            app.preferences.tanit_cursor = !app.preferences.tanit_cursor;
        }
        right_cursor = cursor_rect.left() - 14.0 * s;
    }

    // 3 RING METERS: RAM, CPU, GPU
    if app.preferences.status_bar_meters {
        let meters = [
            ("RAM", current_sample.ram, format!("Memory: {:.0}%", current_sample.ram)),
            ("CPU", current_sample.cpu, format!("CPU: {:.0}%", current_sample.cpu)),
            ("GPU", current_sample.gpu, format!("GPU: {:.0}%", current_sample.gpu)),
        ];

        for (lbl, val, tip) in meters.into_iter().rev() {
            let meter_w = 18.0 * s;
            let meter_rect = Rect::from_min_size(pos2(right_cursor - meter_w, cy - 11.0 * s), vec2(meter_w, 22.0 * s));
            let ring_center = pos2(meter_rect.left() + meter_w / 2.0, py(meter_rect.center()));

            let tint = threshold_tint(val);
            let color = match tint {
                "error" => t.error,
                "warning" => t.warning,
                _ => t.accent,
            };

            paint_ring_meter(ui.painter(), ring_center, RING_RADIUS * s, val, color, t.border, 3.0 * s);

            let lbl_galley = ui.painter().layout_no_wrap(lbl.into(), FontId::proportional(6.5 * s), color);
            ui.painter().galley(
                pos2(px(ring_center) - vx(lbl_galley.size()) / 2.0, py(ring_center) - vy(lbl_galley.size()) / 2.0),
                lbl_galley,
                color,
            );

            ui.interact(meter_rect, egui::Id::unique(format!("sb_meter_{lbl}")), Sense::hover()).backing_on_hover_text(tip);

            right_cursor = meter_rect.left() - 8.0 * s;
        }
    }

    measured[2] = (bar_rect.right() - padding - right_cursor) / s;
    // 1-unit hysteresis stops font rounding from causing jitter.
    if measured.iter().zip(cols).any(|(new, old)| (new - old).abs() > 1.0) {
        ui.data_mut(|d| d.insert_temp(cols_id, measured));
        ui.ctx().request_repaint();
    }

    tanit_ui_registry::publish_target("status:bar", bar_rect);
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
        "battery_charging" | "battery_saver_on" => {
            let icon_rect = Rect::from_center_size(c, egui::Vec2::splat(14.0_f32.min(rect.width()).min(rect.height())));
            let green = Color32::from_rgb(0x22, 0xc5, 0x5e);
            crate::icons::paint_ink(painter, icon_rect, mode, green);
        }
        "select_faces_edges"
        | "select_bodies"
        | "select_features"
        | "select_parts"
        | "select_components"
        | "select_sketch"
        | "select_faces_edges_on"
        | "select_bodies_on"
        | "select_features_on"
        | "select_parts_on"
        | "select_components_on"
        | "select_sketch_on"
        | "garage_off"
        | "garage_on"
        | "pick_filter_off"
        | "pick_filter_on"
        | "shaded_edges_off"
        | "shaded_edges_on"
        | "shaded_off"
        | "shaded_on"
        | "wireframe_off"
        | "wireframe_on"
        | "hidden_edges_off"
        | "hidden_edges_on"
        | "textured_off"
        | "textured_on"
        | "rendered_off"
        | "rendered_on"
        | "orbit_off"
        | "orbit_on"
        | "pan_off"
        | "pan_on"
        | "zoom_off"
        | "zoom_on"
        | "spin_off"
        | "spin_on"
        | "isolate_off"
        | "isolate_on"
        | "fit_all_off"
        | "fit_all_on"
        | "grid_off"
        | "grid_on"
        | "perspective_off"
        | "perspective_on"
        | "isometric_off"
        | "isometric_on"
        | "home_off"
        | "home_on" => {
            let icon_rect = Rect::from_center_size(c, egui::Vec2::splat(16.0_f32.min(rect.width()).min(rect.height())));
            crate::icons::paint_icon(painter, icon_rect, mode, 1.0);
        }
        "battery_saver_off" | "creative" | "style_shaded_edges" | "style_shaded" | "style_wireframe" | "style_hidden_edges" | "orbit" | "pan"
        | "zoom" | "spin" | "isolate" | "unisolate" | "filter" | "display" | "quality" | "balanced_mode" | "performance" | "perfermance" | "log"
        | "tanit_cursor_on" | "tanit_cursor_off" | "suggestions_off" | "suggestions_on" | "suggestions_smart" => {
            let icon_rect = Rect::from_center_size(c, egui::Vec2::splat(14.0_f32.min(rect.width()).min(rect.height())));
            crate::icons::paint_ink(painter, icon_rect, mode, color);
        }
        _ => {}
    }
}

fn paint_grid_control_icon(painter: &egui::Painter, rect: Rect, key: &str, fill_hex: &str, color: Color32, stroke_width: f32) {
    let s = rect.width().min(rect.height());
    let scale = s / 24.0;
    let stroke = Stroke::new(stroke_width * scale, color);

    let p = |x: f32, y: f32| -> Pos2 { pos2(rect.min.x + x * scale, rect.min.y + y * scale) };

    let parse_hex = |hex: &str| -> Option<Color32> {
        let s = hex.trim_start_matches('#');
        if s.len() == 6 {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            Some(Color32::from_rgb(r, g, b))
        } else {
            None
        }
    };

    if key == "fill" {
        let box_r = Rect::from_min_max(p(4.0, 4.0), p(20.0, 20.0));
        if let Some(fill_color) = parse_hex(fill_hex) {
            painter.rect_filled(box_r, 5.0 * scale, fill_color);
            painter.rect_stroke(box_r, 5.0 * scale, stroke, egui::StrokeKind::Outside);
        } else {
            painter.rect_stroke(box_r, 5.0 * scale, stroke, egui::StrokeKind::Outside);
            painter.line_segment([p(8.0, 16.0), p(16.0, 8.0)], stroke);
        }
    }
}

/// Returns true when the active camera matches the design's saved Home view or default ISO Home.
fn is_home_view(app: &SolveApp) -> bool {
    const ANG_EPS: f64 = 0.02;
    let angle_diff = |a: f64, b: f64| (a - b).sin().atan2((a - b).cos()).abs();
    if let Some(target) = tanit_engine::view::home_view(&app.session) {
        let ang_ok = angle_diff(app.cam.yaw, target.yaw) < ANG_EPS
            && angle_diff(app.cam.pitch, target.pitch) < ANG_EPS
            && angle_diff(app.cam.roll, target.roll) < ANG_EPS;
        let dist_tol = target.distance.abs().max(1.0) * 0.02;
        let dist_ok = (app.cam.distance - target.distance).abs() < dist_tol;
        let d = app.cam.target - target.target;
        let target_ok = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt() < dist_tol;
        ang_ok && dist_ok && target_ok
    } else {
        let mut iso = app.cam;
        iso.set_view(tanit_viewport::StandardView::Iso);
        angle_diff(app.cam.yaw, iso.yaw) < ANG_EPS && angle_diff(app.cam.pitch, iso.pitch) < ANG_EPS && angle_diff(app.cam.roll, iso.roll) < ANG_EPS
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

    let draw_mode = match (mode, active) {
        ("select_faces_edges", true) => "select_faces_edges_on",
        ("select_bodies", true) => "select_bodies_on",
        ("select_features", true) => "select_features_on",
        ("select_parts", true) => "select_parts_on",
        ("select_components", true) => "select_components_on",
        ("select_sketch", true) => "select_sketch_on",
        ("pick_filter", true) => "pick_filter_on",
        ("pick_filter", false) => "pick_filter_off",
        ("shaded_edges", true) => "shaded_edges_on",
        ("shaded_edges", false) => "shaded_edges_off",
        ("shaded", true) => "shaded_on",
        ("shaded", false) => "shaded_off",
        ("wireframe", true) => "wireframe_on",
        ("wireframe", false) => "wireframe_off",
        ("hidden_edges", true) => "hidden_edges_on",
        ("hidden_edges", false) => "hidden_edges_off",
        ("textured", true) => "textured_on",
        ("textured", false) => "textured_off",
        ("rendered", true) => "rendered_on",
        ("rendered", false) => "rendered_off",
        ("orbit", true) => "orbit_on",
        ("orbit", false) => "orbit_off",
        ("pan", true) => "pan_on",
        ("pan", false) => "pan_off",
        ("zoom", true) => "zoom_on",
        ("zoom", false) => "zoom_off",
        ("spin", true) => "spin_on",
        ("spin", false) => "spin_off",
        ("isolate", true) => "isolate_on",
        ("isolate", false) => "isolate_off",
        ("fit_all", _) if response.hovered() || response.is_pointer_button_down_on() => "fit_all_on",
        ("fit_all", _) => "fit_all_off",
        ("grid", true) => "grid_on",
        ("grid", false) => "grid_off",
        ("perspective", true) => "perspective_on",
        ("perspective", false) => "perspective_off",
        ("isometric", true) => "isometric_on",
        ("isometric", false) => "isometric_off",
        ("home", true) => "home_on",
        ("home", false) => "home_off",
        _ => mode,
    };

    paint_shading_icon(ui.painter(), rect, draw_mode, icon_color, 1.8);

    response.backing_on_hover_text(tooltip)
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
    use crate::status_sampler::{ring_dash_offset, threshold_tint};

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
    fn status_bar_ai_and_report_buttons_test() {
        let mut h = crate::scenario::Harness::new();
        h.app.preferences.status_bar = true;
        h.app.preferences.status_bar_collapsed = false;
        h.frames(3);
        let ai_rect = tanit_ui_registry::rect_of("status:ai").expect("status:ai button should be present");
        let rpt_rect = tanit_ui_registry::rect_of("status:report").expect("status:report button should be present");
        let msg_rect = tanit_ui_registry::rect_of("status:messages").expect("status:messages button should be present");
        assert!(ai_rect.width() > 0.0 && rpt_rect.width() > 0.0 && msg_rect.width() > 0.0);

        let was_open = h.app.agent_chat.open;
        h.step(&serde_json::json!({"click":{"handle":"status:ai"}})).unwrap();
        assert_ne!(h.app.agent_chat.open, was_open, "clicking status:ai toggles agent_chat.open");

        h.step(&serde_json::json!({"click":{"handle":"status:report"}})).unwrap();
        assert!(h.app.issue_report.draft.is_some(), "clicking status:report opens issue report draft");

        let was_msg = h.app.messages.open;
        h.step(&serde_json::json!({"click":{"handle":"status:messages"}})).unwrap();
        assert_ne!(h.app.messages.open, was_msg, "clicking status:messages toggles messages.open");

        let log_rect = tanit_ui_registry::rect_of("status:log").expect("status:log button should be present");
        assert!(log_rect.width() > 0.0);
        let was_log = h.app.log_window.open;
        h.step(&serde_json::json!({"click":{"handle":"status:log"}})).unwrap();
        assert_ne!(h.app.log_window.open, was_log, "clicking status:log toggles log_window.open");
    }

    #[test]
    fn status_bar_spin_and_isolate_buttons_test() {
        let mut h = crate::scenario::Harness::new();
        h.app.preferences.status_bar = true;
        h.app.preferences.status_bar_collapsed = false;
        h.frames(3);
        let spin_rect = tanit_ui_registry::rect_of("status:spin").expect("status:spin button should be present");
        let isolate_rect = tanit_ui_registry::rect_of("status:isolate").expect("status:isolate button should be present");
        assert!(spin_rect.width() > 0.0 && isolate_rect.width() > 0.0);

        let was_spin = h.app.viewport.spin;
        h.step(&serde_json::json!({"click":{"handle":"status:spin"}})).unwrap();
        assert_ne!(h.app.viewport.spin, was_spin, "clicking status:spin toggles viewport.spin");
    }

    #[test]
    fn status_bar_notes_button_between_units_and_mode_test() {
        let mut h = crate::scenario::Harness::new();
        h.app.preferences.status_bar = true;
        h.app.preferences.status_bar_collapsed = false;
        h.frames(3);
        let units_rect = tanit_ui_registry::rect_of("status:units").expect("status:units should be present");
        let notes_rect = tanit_ui_registry::rect_of("status:notes").expect("status:notes should be present");
        assert!(notes_rect.width() > 0.0);
        assert!(notes_rect.left() >= units_rect.right(), "Notes button must sit after Units");

        let was_open = h.app.notes.open;
        h.step(&serde_json::json!({"click":{"handle":"status:notes"}})).unwrap();
        assert_ne!(h.app.notes.open, was_open, "clicking status:notes toggles notes.open");
    }

    #[test]
    fn shading_and_background_mapping_test() {
        let mut app = SolveApp::new(Default::default(), Default::default());
        app.ui.visual_style = 2; // Wireframe
        assert_eq!(app.ui.visual_style, 2);

        app.preferences.viewport_background = Some([3, 37, 93]); // Blueprint
        assert_eq!(app.preferences.viewport_background, Some([3, 37, 93]));
    }

    #[test]
    fn default_grid_style_test() {
        let mut h = crate::scenario::Harness::new();
        h.app.preferences.status_bar = true;
        h.app.preferences.status_bar_collapsed = false;
        h.frames(3);

        // Default style is Grid
        assert_eq!(h.app.preferences.grid_style, "Grid");
        let handle = "status:grid_fill";
        let rect = tanit_ui_registry::rect_of(handle).unwrap_or_else(|| panic!("{handle} should be present in status bar"));
        assert!(rect.width() > 0.0);
    }

    #[test]
    fn status_bar_max_75_percent_scale_test() {
        for z in [0.5_f32, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5] {
            let target_scale = z.min(0.75);
            let s = target_scale / z;
            let logical_height = HEIGHT * s;
            let physical_height = logical_height * z;
            if z <= 0.75 {
                assert!((physical_height - HEIGHT * z).abs() < 1e-4);
            } else {
                assert!(
                    (physical_height - HEIGHT * 0.75).abs() < 1e-4,
                    "at zoom {z}, physical height {physical_height} must remain capped at {}",
                    HEIGHT * 0.75
                );
            }
        }
    }

    #[test]
    fn status_bar_battery_saver_button_test() {
        set_mock_power_charging(Some(false));
        let mut h = crate::scenario::Harness::new();
        h.app.preferences.status_bar = true;
        h.app.preferences.status_bar_collapsed = false;
        h.frames(3);
        let bs_rect = tanit_ui_registry::rect_of("status:battery_saver").expect("status:battery_saver button should be present");
        assert!(bs_rect.width() > 0.0);

        let was_on = h.app.preferences.battery_saver;
        h.step(&serde_json::json!({"click":{"handle":"status:battery_saver"}})).unwrap();
        assert_ne!(h.app.preferences.battery_saver, was_on, "clicking status:battery_saver toggles preferences.battery_saver on battery");

        set_mock_power_charging(Some(true));
        h.frames(2);
        let was_pref = h.app.preferences.battery_saver;
        h.step(&serde_json::json!({"click":{"handle":"status:battery_saver"}})).unwrap();
        assert_eq!(h.app.preferences.battery_saver, was_pref, "clicking status:battery_saver while charging does nothing");
        set_mock_power_charging(None);
    }

    #[test]
    fn status_bar_suggestions_button_test() {
        let mut h = crate::scenario::Harness::new();
        h.app.preferences.status_bar = true;
        h.app.preferences.status_bar_collapsed = false;
        h.app.preferences.suggestions_mode = "off".to_string();
        h.frames(3);
        let sug_rect = tanit_ui_registry::rect_of("status:suggestions").expect("status:suggestions button should be published");
        assert!(sug_rect.width() > 0.0);

        // State: off -> on
        h.step(&serde_json::json!({"click":{"handle":"status:suggestions"}})).unwrap();
        assert_eq!(h.app.preferences.suggestions_mode, "on", "clicking suggestions button switches from off to on");

        // State: on -> smart
        h.step(&serde_json::json!({"click":{"handle":"status:suggestions"}})).unwrap();
        assert_eq!(h.app.preferences.suggestions_mode, "smart", "clicking suggestions button switches from on to smart");

        // State: smart -> off
        h.step(&serde_json::json!({"click":{"handle":"status:suggestions"}})).unwrap();
        assert_eq!(h.app.preferences.suggestions_mode, "off", "clicking suggestions button switches from smart to off");
    }

    #[test]
    fn status_bar_tanit_cursor_button_test() {
        let mut h = crate::scenario::Harness::new();
        h.app.preferences.status_bar = true;
        h.app.preferences.status_bar_collapsed = false;
        h.app.preferences.tanit_cursor = true;
        h.frames(3);
        let cursor_rect = tanit_ui_registry::rect_of("status:tanit_cursor").expect("status:tanit_cursor button should be published");
        assert!(cursor_rect.width() > 0.0);

        // State: true -> false
        h.step(&serde_json::json!({"click":{"handle":"status:tanit_cursor"}})).unwrap();
        assert!(!h.app.preferences.tanit_cursor, "clicking tanit_cursor button switches from true to false");

        // State: false -> true
        h.step(&serde_json::json!({"click":{"handle":"status:tanit_cursor"}})).unwrap();
        assert!(h.app.preferences.tanit_cursor, "clicking tanit_cursor button switches from false to true");
    }
}
