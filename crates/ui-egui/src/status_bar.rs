//! The Tanit UI status bar (Preferences › Interface › Status bar, #7243): a 27px high bar
//! along the window's bottom edge with 3-column grid layout (Left | Centre | Right).
//!
//! LEFT: Active workspace module icon (18px, accent), collapse/expand toggle, editing status (`status:editing`), sketch state (`status:sketch`).
//! CENTRE: Viewport shading group (Wireframe, Solid, Material Preview, Rendered), divider, background picker (Grid, Blueprint, Plain).
//! RIGHT: System load ring meters (RAM, CPU, GPU), AI button, Report button, Navigation preset (`status:navigation`), Units (`status:units`), active workspace name, collapse chevron.
//! COLLAPSED: 28x28 floating icon button at bottom-right stacked with the history FAB.

use crate::SolveApp;
use crate::context_menu::Target;
use crate::status_sampler::{MeterSmoother, SystemSample, ring_dash_offset, threshold_tint};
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

static SAMPLER: Mutex<Option<Box<dyn crate::status_sampler::SystemSampler>>> = Mutex::new(None);
static SMOOTHER: Mutex<MeterSmoother> = Mutex::new(MeterSmoother { current: SystemSample { ram: 0.0, cpu: 0.0, gpu: 0.0 } });
static LAST_SAMPLE: Mutex<Option<Instant>> = Mutex::new(None);

#[cfg(test)]
pub(crate) fn set_mock_sampler(sampler: Box<dyn crate::status_sampler::SystemSampler>) {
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

    let icon_rect = Rect::from_center_size(fab_rect.center(), vec2(14.0, 14.0));
    crate::icons::paint_ink(ui.painter(), icon_rect, "chevron", t.accent);

    if response.clicked() {
        app.preferences.status_bar_collapsed = false;
    }

    solidcraft_ui_registry::publish_target("status:collapsed", fab_rect);
    solidcraft_ui_registry::publish_target("status:bar", fab_rect);
}

fn show_expanded(app: &mut SolveApp, ui: &mut egui::Ui) {
    let mut line = crate::modules::status_line::StatusLine::new().unwrap_or_else(|_| panic!("status line"));
    let described = line.describe(app);
    let described = solidcraft_ui_intent::Described { root: described, instance: line.instance() };
    let sink = solidcraft_ui_intent::IntentSink::new(Box::new(move |intent| line.handle(app, intent)));
    solidcraft_ui_kit::intent::roles::status_line::show(ui, &described, &sink, &|_, text| Some(app.tr_by_id(&text)));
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
        assert_eq!(fab0.top() - fab1.top(), 32.0);
    }
}
