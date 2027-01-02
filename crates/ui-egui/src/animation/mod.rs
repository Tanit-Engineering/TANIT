//! Complete native CAD Animation Workspace (`CAD → Animation`).
//!
//! Layout and visual hierarchy modeled after `previewanimation.html`, built natively on TANIT's
//! 3D viewport, camera controller, document model, command system, `ui_kit::Container` /
//! `ui_kit::Window`, and `theme::Tokens`. All preview motion is non-destructive: exiting
//! Animation restores the user's pre-animation placements, hidden bodies, and camera.

pub mod export_dialog;
pub mod inspector;
pub mod overlay;
pub mod timeline;

use std::collections::BTreeMap;
use std::sync::Arc;

use egui::{Color32, CornerRadius, Margin, Rect, Sense, Stroke, pos2, vec2};
use serde_json::json;
use tanit_engine::animation::{AnimationPreset, evaluate_sequence, refresh_camera_paths};
use tanit_engine::animation_export::{ExportProgress, ExportRequest};
use tanit_engine::doc::Mat;
use tanit_engine::doc::animation::{AnimationSequence, ExportFormat, Keyframe, KeyframeValue};
use tanit_theme::Tokens;
use tanit_viewport::{Camera, UpAxis};

use crate::SolveApp;
use crate::ui_kit::{BackingTooltipExt as _, Container, Surface};

/// Active inspector tab shown inside the left floating inspector card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorTab {
    #[default]
    Properties,
    CameraPaths,
    Explode,
    SimHistory,
    Code,
    Presets,
}

/// Saved snapshot of non-animation viewport & SIM state restored when leaving the workspace.
#[derive(Clone, Debug)]
pub struct PreAnimationSnapshot {
    pub pending_moves: BTreeMap<u64, Mat>,
    pub hidden_bodies: Vec<String>,
    pub camera: Camera,
    pub doc_marker: Option<usize>,
    pub sim_show_mesh: bool,
    pub sim_show_contour: bool,
    pub sim_field: Option<String>,
    pub sim_warp_enabled: bool,
    pub sim_warp_factor: f32,
}

/// Copied keyframe held in memory for timeline copy/paste.
#[derive(Clone, Debug)]
pub struct KeyframeClipboard {
    pub track_id: u64,
    pub keyframe: Keyframe,
}

/// Transient UI state for the Animation workspace (never saved into `.tn` files).
pub struct AnimationUiState {
    pub active_was_on: bool,
    pub playing: bool,
    pub preview_mode: bool,
    pub auto_key: bool,
    pub snap_frames: bool,
    pub current_time_secs: f64,
    pub last_tick_secs: Option<f64>,
    pub drive_camera: bool,
    pub show_paths: bool,
    pub show_explode_vectors: bool,
    pub placing_path_points: bool,
    pub selected_track: Option<u64>,
    pub selected_keyframe: Option<(u64, u64)>,
    pub selected_camera_path: Option<u64>,
    pub selected_explosion: Option<u64>,
    pub inspector_tab: InspectorTab,
    pub inspector_collapsed: bool,
    pub timeline_zoom: f32,
    pub timeline_height: f32,
    pub sidebar_width: f32,
    pub timeline_scroll_y: f32,
    pub script_buf: String,
    pub inspector_width: f32,
    pub show_inspector: bool,
    pub show_timeline: bool,
    pub rename_buf: String,
    pub renaming: bool,
    pub clipboard: Option<KeyframeClipboard>,
    pub dragging_keyframe: Option<(u64, u64)>,
    pub dragging_control_point: Option<(u64, usize)>,
    pub preview_explode_amount: f64,
    pub snapshot: Option<PreAnimationSnapshot>,
    pub export_dialog: export_dialog::ExportDialogState,
    pub export_progress: Option<Arc<ExportProgress>>,
    pub last_applied_key: Option<(u64, u64, usize)>,
}

impl Default for AnimationUiState {
    fn default() -> Self {
        Self {
            active_was_on: false,
            playing: false,
            preview_mode: false,
            auto_key: true,
            snap_frames: true,
            current_time_secs: 0.0,
            last_tick_secs: None,
            drive_camera: true,
            show_paths: true,
            show_explode_vectors: true,
            placing_path_points: false,
            selected_track: None,
            selected_keyframe: None,
            selected_camera_path: None,
            selected_explosion: None,
            inspector_tab: InspectorTab::Properties,
            inspector_collapsed: false,
            timeline_zoom: 1.0,
            timeline_height: 228.0,
            sidebar_width: 196.0,
            timeline_scroll_y: 0.0,
            script_buf: String::new(),
            inspector_width: 256.0,
            show_inspector: true,
            show_timeline: true,
            rename_buf: String::new(),
            renaming: false,
            clipboard: None,
            dragging_keyframe: None,
            dragging_control_point: None,
            preview_explode_amount: 0.0,
            snapshot: None,
            export_dialog: export_dialog::ExportDialogState::default(),
            export_progress: None,
            last_applied_key: None,
        }
    }
}

/// Called once per UI frame from `SolveApp::ui` to manage enter/leave lifecycle, playback clock,
/// and non-destructive live viewport evaluation.
pub fn tick(app: &mut SolveApp, ctx: &egui::Context) {
    let is_active = crate::workspace::animation_active(app);
    if is_active && !app.animation.active_was_on {
        on_enter(app);
    } else if !is_active && app.animation.active_was_on {
        on_leave(app);
    }
    app.animation.active_was_on = is_active;
    if !is_active {
        return;
    }

    if app.animation.preview_mode && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.animation.preview_mode = false;
    }

    let now = ctx.input(|i| i.time);
    if app.animation.playing {
        let dt = app.animation.last_tick_secs.map_or(0.0, |prev| (now - prev).clamp(0.0, 0.2));
        app.animation.last_tick_secs = Some(now);
        if let Some(seq) = app.session.doc.animations.active_sequence() {
            let dur = seq.duration_secs.max(0.1);
            let mut next_t = app.animation.current_time_secs + dt;
            if next_t >= dur {
                if seq.looping {
                    next_t %= dur;
                } else {
                    next_t = dur;
                    app.animation.playing = false;
                }
            }
            app.animation.current_time_secs = next_t;
        }
        ctx.request_repaint();
    } else {
        app.animation.last_tick_secs = Some(now);
    }

    if let Some(progress) = app.animation.export_progress.clone() {
        if progress.finished.load(std::sync::atomic::Ordering::Acquire) {
            let err = progress.error.lock().ok().and_then(|g| g.clone());
            if let Some(msg) = err {
                app.set_status(format!("Animation export failed: {msg}"), true);
            } else {
                let path = progress.output_path.lock().map(|g| g.clone()).unwrap_or_default();
                let frames = progress.current_frame.load(std::sync::atomic::Ordering::Relaxed);
                app.set_status(format!("Exported {frames} frames to {path}"), false);
            }
            app.animation.export_progress = None;
        } else {
            ctx.request_repaint();
        }
    }

    apply_live_preview(app);
}

fn on_enter(app: &mut SolveApp) {
    app.animation.snapshot = Some(PreAnimationSnapshot {
        pending_moves: app.session.pending_moves.clone(),
        hidden_bodies: app.session.visibility.hidden_bodies.clone(),
        camera: app.cam,
        doc_marker: app.session.doc.marker,
        sim_show_mesh: app.sim.show_mesh_wireframe,
        sim_show_contour: app.sim.show_results_contour,
        sim_field: app.sim.active_result_field.clone(),
        sim_warp_enabled: app.sim.warp_enabled,
        sim_warp_factor: app.sim.warp_factor,
    });
    app.animation.playing = false;
    app.animation.preview_mode = false;
    app.animation.last_tick_secs = None;
    app.animation.placing_path_points = false;

    if app.session.doc.animations.sequences.is_empty() {
        let _ = app.run("animation.sequence.create", json!({ "name": "Animation 1", "duration_secs": 5.0, "fps": 30.0 }));
    }
    sync_selection(app);
}

fn on_leave(app: &mut SolveApp) {
    app.animation.playing = false;
    app.animation.preview_mode = false;
    app.animation.placing_path_points = false;
    if let Some(snap) = app.animation.snapshot.take() {
        app.session.pending_moves = snap.pending_moves;
        app.session.visibility.hidden_bodies = snap.hidden_bodies;
        app.cam = snap.camera;
        if app.session.doc.marker != snap.doc_marker {
            let _ = app.run("timeline.roll_to", match snap.doc_marker {
                Some(pos) => json!({ "position": pos }),
                None => json!({}),
            });
        }
        app.sim.show_mesh_wireframe = snap.sim_show_mesh;
        app.sim.show_results_contour = snap.sim_show_contour;
        app.sim.active_result_field = snap.sim_field;
        app.sim.warp_enabled = snap.sim_warp_enabled;
        app.sim.warp_factor = snap.sim_warp_factor;
        app.session.revision = app.session.revision.wrapping_add(1);
    }
}

pub fn sync_selection(app: &mut SolveApp) {
    let Some(seq) = app.session.doc.animations.active_sequence() else {
        app.animation.selected_track = None;
        app.animation.selected_camera_path = None;
        app.animation.selected_explosion = None;
        app.animation.selected_keyframe = None;
        return;
    };
    if app.animation.selected_track.is_some_and(|id| seq.track(id).is_none()) {
        app.animation.selected_track = seq.tracks.first().map(|t| t.id);
    }
    if app.animation.selected_track.is_none() {
        app.animation.selected_track = seq.tracks.first().map(|t| t.id);
    }
    if app.animation.selected_camera_path.is_some_and(|id| seq.camera_path(id).is_none()) {
        app.animation.selected_camera_path = seq.camera_paths.first().map(|p| p.id);
    }
    if app.animation.selected_camera_path.is_none() {
        app.animation.selected_camera_path = seq.camera_paths.first().map(|p| p.id);
    }
    if app.animation.selected_explosion.is_some_and(|id| seq.explosion(id).is_none()) {
        app.animation.selected_explosion = seq.explosions.first().map(|e| e.id);
    }
    if app.animation.selected_explosion.is_none() {
        app.animation.selected_explosion = seq.explosions.first().map(|e| e.id);
    }
}

fn apply_live_preview(app: &mut SolveApp) {
    let Some(mut seq) = app.session.doc.animations.active_sequence().cloned() else {
        return;
    };
    let t = app.animation.current_time_secs.clamp(0.0, seq.duration_secs.max(0.1));
    let z_up = app.cam.up == UpAxis::Z;
    refresh_camera_paths(&app.session, &mut seq, z_up);
    let fallback_cam = app.animation.snapshot.as_ref().map(|s| s.camera).unwrap_or(app.cam);
    let eval = evaluate_sequence(&app.session, &seq, t, &fallback_cam);

    let base_moves = app.animation.snapshot.as_ref().map(|s| s.pending_moves.clone()).unwrap_or_default();
    let mut merged = base_moves;
    for (occ, m) in eval.occurrence_moves {
        merged.insert(occ, m);
    }
    if app.session.pending_moves != merged {
        app.session.pending_moves = merged;
        app.session.revision = app.session.revision.wrapping_add(1);
    }

    let mut hidden: Vec<String> = app.animation.snapshot.as_ref().map(|s| s.hidden_bodies.clone()).unwrap_or_default();
    for body_name in eval.hidden_bodies {
        if !hidden.contains(&body_name) {
            hidden.push(body_name);
        }
    }
    if !eval.hidden_occurrences.is_empty() {
        let st = app.session.model.state();
        for (comp, path, _) in app.session.doc.placements() {
            if path.iter().any(|id| eval.hidden_occurrences.contains(id)) {
                for b in st.bodies.iter().filter(|b| app.session.doc.model_body_component(b) == comp) {
                    if !hidden.contains(&b.name) {
                        hidden.push(b.name.clone());
                    }
                }
            }
        }
    }
    hidden.sort();
    hidden.dedup();
    if app.session.visibility.hidden_bodies != hidden {
        app.session.visibility.hidden_bodies = hidden;
        app.session.revision = app.session.revision.wrapping_add(1);
    }

    // Apply non-destructive SIM visualization state (Mesh / FEM Stress / CFD Velocity / Pressure / Thermal).
    if let Some(sim_eval) = eval.sim_state {
        use tanit_engine::doc::animation::SimAnimMode;
        match sim_eval.mode {
            SimAnimMode::Off => {
                app.sim.show_mesh_wireframe = sim_eval.show_mesh;
                app.sim.show_results_contour = false;
                app.sim.warp_enabled = false;
            }
            SimAnimMode::Mesh => {
                app.sim.show_mesh_wireframe = true;
                app.sim.show_results_contour = false;
                app.sim.warp_enabled = false;
            }
            _ => {
                app.sim.show_mesh_wireframe = sim_eval.show_mesh;
                app.sim.show_results_contour = true;
                app.sim.active_result_field = Some(sim_eval.field);
                app.sim.warp_enabled = sim_eval.warp_scale > 0.01;
                app.sim.warp_factor = sim_eval.warp_scale as f32;
            }
        }
    }

    // Apply non-destructive parametric CAD history build-up (`doc.marker`) during playback/scrubbing.
    if let Some(prog) = eval.history_progress {
        let total_feats = app.session.doc.features.len();
        if total_feats > 0 {
            let target_pos = ((prog * total_feats as f64).round() as usize).clamp(1, total_feats);
            let cur_pos = app.session.doc.marker.unwrap_or(total_feats);
            if target_pos != cur_pos {
                app.session.doc_mut().marker = if target_pos >= total_feats { None } else { Some(target_pos) };
                app.session.revision = app.session.revision.wrapping_add(1);
            }
        }
    }

    if app.animation.drive_camera && app.animation.playing {
        if let Some(cam) = eval.camera {
            app.cancel_view_animation();
            app.cam = cam;
        }
    }
}

/// Draw the Animation workspace ribbon matching `previewanimation.html`'s grouped icon-over-label layout.
pub fn ribbon(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect) {
    let t = Tokens::get();
    let mut cursor_x = rect.left() + 8.0;
    let body_top = rect.top() + 6.0;
    let title_y = rect.bottom() - 4.0;
    let btn_h = (rect.height() - 22.0).clamp(32.0, 50.0);

    let group_start = |ui: &mut egui::Ui, label: &str, x: &mut f32| {
        if *x > rect.left() + 12.0 {
            ui.painter().vline(*x, (rect.top() + 6.0)..=(rect.bottom() - 8.0), Stroke::new(1.0, t.border));
            *x += 8.0;
        }
        ui.painter().text(
            pos2(*x + 2.0, title_y),
            egui::Align2::LEFT_BOTTOM,
            label,
            egui::FontId::proportional((t.font_small - 2.0).max(8.5)),
            t.text_dim,
        );
    };

    let button = |ui: &mut egui::Ui, x: &mut f32, icon: &str, label: &str, tip: &str, active: bool, accent_dot: Option<Color32>| -> bool {
        let w = (label.len() as f32 * 6.2 + 20.0).clamp(52.0, 88.0);
        let r = Rect::from_min_size(pos2(*x, body_top), vec2(w, btn_h));
        let resp = ui.allocate_rect(r, Sense::click());
        let fill = if active {
            t.accent.gamma_multiply(0.16)
        } else if resp.hovered() {
            t.hover
        } else {
            Color32::TRANSPARENT
        };
        let border = if active { Stroke::new(1.0, t.accent.gamma_multiply(0.75)) } else { Stroke::NONE };
        ui.painter().rect(r, 7.0, fill, border, egui::StrokeKind::Inside);

        let icon_center = pos2(r.center().x, r.top() + btn_h * 0.36);
        if let Some(dot_col) = accent_dot {
            ui.painter().circle_filled(icon_center, 7.0, dot_col);
        } else {
            let icon_rect = Rect::from_center_size(icon_center, vec2(17.0, 17.0));
            crate::icons::paint_icon(ui.painter(), icon_rect, icon, 1.0);
        }
        ui.painter().text(
            pos2(r.center().x, r.bottom() - 3.0),
            egui::Align2::CENTER_BOTTOM,
            label,
            egui::FontId::proportional((t.font_small - 0.5).max(9.5)),
            if active { t.accent } else { t.text },
        );
        let _ = resp.clone().backing_on_hover_text(tip);
        *x += w + 3.0;
        resp.clicked()
    };

    group_start(ui, "ANIMATE", &mut cursor_x);
    if button(ui, &mut cursor_x, "play", if app.animation.playing { "Pause" } else { "Start" }, "Play or pause animation preview", app.animation.playing, None) {
        app.animation.playing = !app.animation.playing;
    }
    if button(ui, &mut cursor_x, "stop", "Stop", "Stop and rewind to frame 0", false, None) {
        app.animation.playing = false;
        app.animation.current_time_secs = 0.0;
    }
    if button(ui, &mut cursor_x, "export", "Export", "Render & export MP4 / WebM / PNG / GIF / APNG", app.animation.export_dialog.open, Some(t.error)) {
        open_export_dialog(app);
    }

    group_start(ui, "KEYFRAMES", &mut cursor_x);
    if button(ui, &mut cursor_x, "add", "New Anim", "Create a new empty animation sequence", false, None) {
        let _ = app.run("animation.sequence.create", json!({}));
        sync_selection(app);
    }
    if button(ui, &mut cursor_x, "camera", "Cam Key", "Capture current viewport camera as a keyframe", false, None) {
        record_camera_keyframe(app);
    }
    if button(ui, &mut cursor_x, "record", "Auto-Key", "Automatically insert keyframe on edit", app.animation.auto_key, None) {
        app.animation.auto_key = !app.animation.auto_key;
    }
    if button(ui, &mut cursor_x, "delete", "Del Key", "Delete selected keyframe", false, None) {
        if let Some((tid, kid)) = app.animation.selected_keyframe {
            let _ = app.run("animation.keyframe.delete", json!({ "track": tid, "keyframe": kid }));
            app.animation.selected_keyframe = None;
        }
    }
    if button(ui, &mut cursor_x, "undo", "Revert", "Revert playhead to frame 0", false, None) {
        app.animation.playing = false;
        app.animation.current_time_secs = 0.0;
    }

    group_start(ui, "MOTION", &mut cursor_x);
    if button(ui, &mut cursor_x, "move", "Move", "Add part translation track", false, None) {
        add_part_track(app, "translation");
    }
    if button(ui, &mut cursor_x, "rotate", "Rotate", "Add part rotation / spin track", false, None) {
        add_part_track(app, "rotation");
    }
    if button(ui, &mut cursor_x, "exploded_view", "Explode", "Auto-generate an exploded view animation", false, None) {
        if let Ok(val) = app.run(
            "animation.explosion.create",
            json!({ "direction_mode": "radial", "distance_scale": 1.0, "sequential": false, "reverse": false, "attach_track": true }),
        ) {
            app.animation.selected_explosion = val.get("id").and_then(serde_json::Value::as_u64);
            app.animation.selected_track = val.get("track_id").and_then(serde_json::Value::as_u64);
            app.animation.inspector_tab = InspectorTab::Explode;
            app.animation.inspector_collapsed = false;
            app.animation.show_inspector = true;
        }
    }
    if button(ui, &mut cursor_x, "curve", "Path", "Create / place 3D camera spline path", app.animation.placing_path_points, None) {
        app.animation.placing_path_points = !app.animation.placing_path_points;
        if app.animation.placing_path_points && app.animation.selected_camera_path.is_none() {
            let center = tanit_engine::animation::model_bounds(&app.session).center();
            if let Ok(val) = app.run(
                "animation.camera_path.create",
                json!({
                    "name": "Custom Path",
                    "source": { "kind": "control_points", "points": [[center.x - 100.0, center.y - 100.0, center.z + 40.0]], "closed": false, "tension": 0.5 },
                    "attach_track": true
                }),
            ) {
                app.animation.selected_camera_path = val.get("id").and_then(serde_json::Value::as_u64);
                app.animation.selected_track = val.get("track_id").and_then(serde_json::Value::as_u64);
            }
        }
        app.animation.inspector_tab = InspectorTab::CameraPaths;
        app.animation.inspector_collapsed = false;
        app.animation.show_inspector = true;
    }

    group_start(ui, "WORKSPACE", &mut cursor_x);
    let ortho = app.cam.fov <= 1e-4;
    if button(ui, &mut cursor_x, "display", if ortho { "Ortho" } else { "Persp" }, "Toggle perspective / orthographic camera", !ortho, None) {
        app.cam.fov = if ortho { 35.0_f64.to_radians() } else { 0.0 };
    }
    if button(ui, &mut cursor_x, "ws_animation", "Presets", "Apply an editable animation preset", app.animation.inspector_tab == InspectorTab::Presets && app.animation.show_inspector && !app.animation.inspector_collapsed, None) {
        app.animation.inspector_tab = InspectorTab::Presets;
        app.animation.inspector_collapsed = false;
        app.animation.show_inspector = true;
    }
    if button(ui, &mut cursor_x, "curve", "Paths", "Show/hide camera paths & explosion vectors in viewport", app.animation.show_paths, None) {
        app.animation.show_paths = !app.animation.show_paths;
        app.animation.show_explode_vectors = app.animation.show_paths;
    }
    if button(ui, &mut cursor_x, "eye", "Preview", "Fullscreen preview mode (Esc to exit)", app.animation.preview_mode, None) {
        app.animation.preview_mode = !app.animation.preview_mode;
    }
    if button(ui, &mut cursor_x, "grid", "Snap", "Snap keyframes to frames", app.animation.snap_frames, None) {
        app.animation.snap_frames = !app.animation.snap_frames;
    }
    if button(ui, &mut cursor_x, "list", "Inspector", "Show/hide left animation inspector", app.animation.show_inspector, None) {
        app.animation.show_inspector = !app.animation.show_inspector;
    }
    if button(ui, &mut cursor_x, "timeline", "Timeline", "Show/hide bottom animation timeline", app.animation.show_timeline, None) {
        app.animation.show_timeline = !app.animation.show_timeline;
    }
}

fn add_part_track(app: &mut SolveApp, kind: &str) {
    let occ = app.session.doc.occurrences.first().map(|o| o.id);
    let target = match occ {
        Some(id) => json!({ "kind": "occurrence", "id": id }),
        None => json!({ "kind": "assembly" }),
    };
    if let Ok(val) = app.run("animation.track.add", json!({ "kind": kind, "target": target })) {
        app.animation.selected_track = val.get("id").and_then(serde_json::Value::as_u64);
        app.animation.inspector_tab = InspectorTab::Properties;
        app.animation.inspector_collapsed = false;
        app.animation.show_inspector = true;
    }
}

pub fn open_export_dialog(app: &mut SolveApp) {
    app.animation.export_dialog.open = true;
    if app.animation.export_dialog.output_path.is_empty() {
        let name = app
            .session
            .doc
            .animations
            .active_sequence()
            .map(|s| s.name.replace(' ', "_"))
            .unwrap_or_else(|| "animation".to_string());
        app.animation.export_dialog.output_path = format!("{name}.mp4");
    }
    if let Some(seq) = app.session.doc.animations.active_sequence() {
        app.animation.export_dialog.end_frame = seq.total_frames().saturating_sub(1);
        app.animation.export_dialog.settings = seq.export.clone();
    }
}

pub fn record_camera_keyframe(app: &mut SolveApp) {
    let mut track_id = app
        .session
        .doc
        .animations
        .active_sequence()
        .and_then(|s| s.tracks.iter().find(|t| t.kind == tanit_engine::doc::animation::TrackKind::Camera).map(|t| t.id));
    if track_id.is_none() {
        if let Ok(val) = app.run("animation.track.add", json!({ "name": "Camera", "kind": "camera", "target": { "kind": "camera" } })) {
            track_id = val.get("id").and_then(serde_json::Value::as_u64);
        }
    }
    let Some(tid) = track_id else { return };
    let cam = app.cam;
    let value = KeyframeValue::Camera {
        target: cam.target,
        yaw: cam.yaw,
        pitch: cam.pitch,
        roll: cam.roll,
        distance: cam.distance,
        fov: cam.fov,
        orthographic: cam.fov <= 1e-4,
        path_u: None,
    };
    if let Ok(v) = serde_json::to_value(value) {
        let t = app.animation.current_time_secs;
        let _ = app.run("animation.keyframe.set", json!({ "track": tid, "time_secs": t, "interp": "ease_in_out", "value": v }));
        app.animation.selected_track = Some(tid);
    }
}

pub fn apply_preset(app: &mut SolveApp, preset: AnimationPreset) {
    if let Ok(val) = app.run("animation.preset.apply", json!({ "preset": preset.id() })) {
        app.animation.current_time_secs = 0.0;
        app.animation.playing = true;
        sync_selection(app);
        let name = val.get("name").and_then(serde_json::Value::as_str).unwrap_or(preset.label());
        app.set_status(format!("Applied preset: {name}"), false);
    }
}

pub fn start_export_job(app: &mut SolveApp, req: ExportRequest) {
    let Some(seq) = app.session.doc.animations.active_sequence().cloned() else {
        app.set_status("No active animation sequence to export", true);
        return;
    };
    let total = seq.total_frames().max(2);
    let f0 = req.start_frame.min(total - 1);
    let f1 = req.end_frame.max(f0).min(total - 1);
    let count = (f1 - f0) + 1;
    let progress = ExportProgress::new(count, req.output_path.clone());
    app.animation.export_progress = Some(Arc::clone(&progress));

    let session_clone = app.session.scratch();
    let base_cam = app.animation.snapshot.as_ref().map(|s| s.camera).unwrap_or(app.cam);

    #[cfg(not(target_arch = "wasm32"))]
    {
        std::thread::spawn(move || {
            let _ = tanit_engine::animation_export::export_sequence(&session_clone, &seq, base_cam, &req, Some(&progress));
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = tanit_engine::animation_export::export_sequence(&session_clone, &seq, base_cam, &req, Some(&progress));
    }
}

/// Draw the floating Animation workspace cards strictly inside their own rectangles so the
/// 3D viewport stays 100% visible everywhere between them.
pub fn show_panels(app: &mut SolveApp, ui: &mut egui::Ui) {
    if !crate::workspace::animation_active(app) {
        return;
    }
    let Some(viewport_rect) = app.viewport.rect.filter(|r| r.is_positive() && r.is_finite()) else {
        return;
    };
    let content = crate::shell::panel_bounds(app, viewport_rect);

    if app.animation.preview_mode {
        overlay::show(app, ui, viewport_rect, viewport_rect);
        crate::shell::register_panel(app, "animation:timeline", None);
        crate::shell::register_panel(app, "animation:inspector", None);
        let t = Tokens::get();
        let pill = Rect::from_center_size(pos2(viewport_rect.center().x, viewport_rect.top() + 26.0), vec2(260.0, 30.0));
        let frame = floating_card_frame(ui.ctx(), 15.0);
        ui.painter().add(frame.paint(pill));
        let tc = format!("{}  ·  Esc to exit preview", format_timecode(app.animation.current_time_secs));
        ui.painter().text(pill.center(), egui::Align2::CENTER_CENTER, tc, egui::FontId::monospace(t.font_small), t.text);
        return;
    }

    let status_h = app.shell.status_bar.filter(|_| crate::status_bar::shown(app)).map_or(0.0, |r| r.height());
    let bottom_y = (viewport_rect.bottom() - status_h - 8.0).max(content.top() + 120.0);
    let max_tl_h = (content.height() * 0.72).max(200.0);
    let timeline_h = if app.animation.show_timeline {
        app.animation.timeline_height.clamp(150.0, max_tl_h)
    } else {
        36.0
    };
    let timeline_rect = Rect::from_min_max(
        pos2(content.left() + 10.0, (bottom_y - timeline_h).max(content.top() + 60.0)),
        pos2(content.right() - 10.0, bottom_y),
    );

    // Clip 3D overlays strictly BELOW the ribbon and ABOVE the timeline so they never cover UI chrome.
    let overlay_clip = Rect::from_min_max(pos2(content.left(), content.top()), pos2(content.right(), timeline_rect.top()));
    overlay::show(app, ui, viewport_rect, overlay_clip);

    timeline::show(app, ui, timeline_rect, max_tl_h);
    crate::shell::register_panel(app, "animation:timeline", Some(timeline_rect));

    if app.animation.show_inspector {
        let insp_w = app.animation.inspector_width.clamp(240.0, 310.0);
        let max_h = (timeline_rect.top() - content.top() - 20.0).max(120.0);
        let insp_h = if app.animation.inspector_collapsed { 38.0 } else { max_h.min(500.0) };
        let insp_rect = Rect::from_min_size(pos2(content.left() + 12.0, content.top() + 10.0), vec2(insp_w, insp_h));
        inspector::show(app, ui, insp_rect);
        crate::shell::register_panel(app, "animation:inspector", Some(insp_rect));
    } else {
        crate::shell::register_panel(app, "animation:inspector", None);
    }

    export_dialog::show(app, ui.ctx());
}

pub fn format_timecode(secs: f64) -> String {
    let s = secs.max(0.0);
    let mins = (s / 60.0).floor() as u64;
    let rem = s - mins as f64 * 60.0;
    format!("{mins:02}:{rem:05.2}")
}

pub fn floating_card_frame(ctx: &egui::Context, radius: f32) -> egui::Frame {
    let t = Tokens::get();
    let base = t.panel;
    let fill = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 242);
    let _ = Container::new(ctx, Surface::Panel);
    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CornerRadius::same(radius.round() as u8))
        .inner_margin(Margin::same(0))
}

pub fn format_label(fmt: ExportFormat) -> &'static str {
    fmt.label()
}

pub fn sequence_summary(seq: &AnimationSequence) -> String {
    format!("{}s · {} FPS · {} tracks", seq.duration_secs, seq.fps.round() as u32, seq.tracks.len())
}
