//! Floating left Animation Studio inspector card modeled after `previewanimation.html`.
//!
//! Includes crisp custom sliders (never squished!), 3×2 pill tabs (Props, Camera, Explode,
//! SIM/Hist, Code, Presets), SIM result tracks, CAD history build-up, annotations, part
//! isolation, and an interactive Animation-by-Code script editor.

use cad_values::Vec3;
use egui::{Rect, Sense, Stroke, pos2, vec2};
use serde_json::json;
use tanit_engine::animation::{AnimationPreset, cfd_script_template, default_pipeline_script, math as am};
use tanit_engine::doc::animation::{CameraFollowMode, CameraPathSource, InterpMode, KeyframeValue, SimAnimMode, TrackKind};
use tanit_theme::Tokens;

use super::{InspectorTab, apply_preset, floating_card_frame, record_camera_keyframe, sync_selection};
use crate::SolveApp;

/// Clean full-width slider row matching `previewanimation.html` (label left, monospace value right,
/// thin track + accent thumb below). Never squishes or wraps inside narrow panels.
fn slider_row(ui: &mut egui::Ui, label: &str, value: &mut f64, min: f64, max: f64, fmt: impl FnOnce(f64) -> String) -> bool {
    let t = Tokens::get();
    let w = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click_and_drag());
    ui.painter().text(pos2(rect.left(), rect.top() + 1.0), egui::Align2::LEFT_TOP, label, egui::FontId::proportional(t.font_small), t.text_dim);
    ui.painter().text(pos2(rect.right(), rect.top() + 1.0), egui::Align2::RIGHT_TOP, fmt(*value), egui::FontId::monospace(t.font_small), t.text);

    let ty = rect.bottom() - 7.0;
    let span = (max - min).max(1e-9);
    let frac = ((*value - min) / span).clamp(0.0, 1.0) as f32;
    let kx = rect.left() + frac * rect.width();
    ui.painter().hline(rect.x_range(), ty, Stroke::new(4.0, t.border));
    ui.painter().hline(rect.left()..=kx, ty, Stroke::new(4.0, t.accent));
    ui.painter().circle(pos2(kx, ty), 5.5, t.accent, Stroke::new(2.0, t.panel));

    let mut changed = false;
    if (resp.clicked() || resp.dragged()) && let Some(pos) = resp.interact_pointer_pos() {
        let nf = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0) as f64;
        let next = min + nf * span;
        if (next - *value).abs() > 1e-6 {
            *value = next;
            changed = true;
        }
    }
    ui.add_space(2.0);
    changed
}

pub fn show(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect) {
    let t = Tokens::get();
    let frame = floating_card_frame(ui.ctx(), 10.0);
    ui.painter().add(frame.paint(rect));

    let inner = rect.shrink(1.0);
    ui.scope_builder(egui::UiBuilder::new().id_salt("anim_inspector_card").max_rect(inner), |ui| {
        ui.set_clip_rect(inner);

        let head = Rect::from_min_size(inner.min, vec2(inner.width(), 34.0));
        if !app.animation.inspector_collapsed {
            ui.painter().hline(head.x_range().shrink(8.0), head.bottom(), Stroke::new(1.0, t.border));
        }
        ui.painter().circle_filled(pos2(head.left() + 14.0, head.center().y), 4.0, t.warning);
        let title = app.session.doc.animations.active_sequence().map(|s| s.name.as_str()).unwrap_or("Animation Studio");
        ui.painter().text(pos2(head.left() + 24.0, head.center().y), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(t.font_body), t.text);

        let col_r = Rect::from_center_size(pos2(head.right() - 18.0, head.center().y), vec2(22.0, 22.0));
        let col_resp = ui.allocate_rect(col_r, Sense::click());
        if col_resp.hovered() {
            ui.painter().rect_filled(col_r, 4.0, t.hover);
        }
        ui.painter().text(col_r.center(), egui::Align2::CENTER_CENTER, if app.animation.inspector_collapsed { "+" } else { "−" }, egui::FontId::proportional(14.0), t.text_dim);
        if col_resp.clicked() {
            app.animation.inspector_collapsed = !app.animation.inspector_collapsed;
        }
        if app.animation.inspector_collapsed {
            return;
        }

        // 3×2 pill selector grid.
        let pills_top = head.bottom() + 8.0;
        let pad = 10.0;
        let gap = 4.0;
        let pw = (inner.width() - pad * 2.0 - gap * 2.0) / 3.0;
        let ph = 23.0;
        let tabs = [
            (InspectorTab::Properties, "Props"),
            (InspectorTab::CameraPaths, "Camera"),
            (InspectorTab::Explode, "Explode"),
            (InspectorTab::SimHistory, "SIM/Hist"),
            (InspectorTab::Code, "Code"),
            (InspectorTab::Presets, "Presets"),
        ];
        for (i, (tab, lbl)) in tabs.iter().enumerate() {
            let col = (i % 3) as f32;
            let row = (i / 3) as f32;
            let r = Rect::from_min_size(pos2(inner.left() + pad + col * (pw + gap), pills_top + row * (ph + gap)), vec2(pw, ph));
            let resp = ui.allocate_rect(r, Sense::click());
            let sel = app.animation.inspector_tab == *tab;
            let fill = if sel { t.warning.gamma_multiply(0.16) } else if resp.hovered() { t.hover } else { t.panel_header };
            let stroke = Stroke::new(1.0, if sel { t.warning } else { t.border });
            ui.painter().rect(r, 6.0, fill, stroke, egui::StrokeKind::Inside);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *lbl, egui::FontId::proportional((t.font_small - 0.5).max(9.5)), if sel { t.warning } else { t.text_dim });
            if resp.clicked() {
                app.animation.inspector_tab = *tab;
            }
        }

        let body_top = pills_top + ph * 2.0 + gap + 10.0;
        let body = Rect::from_min_max(pos2(inner.left() + pad, body_top), pos2(inner.right() - pad, inner.bottom() - pad));
        ui.scope_builder(egui::UiBuilder::new().id_salt("anim_inspector_body").max_rect(body), |ui| {
            egui::ScrollArea::vertical().id_salt("anim_inspector_scroll").show(ui, |ui| match app.animation.inspector_tab {
                InspectorTab::Properties => show_properties(app, ui),
                InspectorTab::CameraPaths => show_camera_paths(app, ui),
                InspectorTab::Explode => show_explode(app, ui),
                InspectorTab::SimHistory => show_sim_history(app, ui),
                InspectorTab::Code => show_code_editor(app, ui),
                InspectorTab::Presets => show_presets(app, ui),
            });
        });
    });
}

fn show_properties(app: &mut SolveApp, ui: &mut egui::Ui) {
    let Some(seq) = app.session.doc.animations.active_sequence().cloned() else {
        ui.label("Create an animation sequence to begin.");
        return;
    };

    ui.horizontal(|ui| {
        if ui.button("New").clicked() {
            let _ = app.run("animation.sequence.create", json!({}));
            sync_selection(app);
        }
        if ui.button("Dup").clicked() {
            let _ = app.run("animation.sequence.duplicate", json!({ "sequence": seq.id }));
            sync_selection(app);
        }
        if ui.button("Del").clicked() {
            let _ = app.run("animation.sequence.delete", json!({ "sequence": seq.id }));
            sync_selection(app);
        }
    });
    ui.horizontal(|ui| {
        if app.animation.renaming {
            ui.text_edit_singleline(&mut app.animation.rename_buf);
            if ui.button("OK").clicked() {
                let _ = app.run("animation.sequence.rename", json!({ "sequence": seq.id, "name": app.animation.rename_buf }));
                app.animation.renaming = false;
            }
        } else if ui.small_button("Rename sequence").clicked() {
            app.animation.rename_buf.clone_from(&seq.name);
            app.animation.renaming = true;
        }
    });
    ui.separator();

    let Some(tid) = app.animation.selected_track else {
        ui.label("Select a track on the timeline, or apply a preset.");
        return;
    };
    let Some(tr) = seq.track(tid).cloned() else { return };

    ui.strong(&tr.name);
    let mut start = tr.start_secs;
    let mut end = tr.end_secs;
    let mut speed = tr.speed;
    let mut muted = tr.muted;
    ui.horizontal(|ui| {
        if ui.add(egui::DragValue::new(&mut start).speed(0.1).range(0.0..=seq.duration_secs).prefix("In ").suffix(" s")).changed() {
            let _ = app.run("animation.track.update", json!({ "track": tid, "start_secs": start }));
        }
        if ui.add(egui::DragValue::new(&mut end).speed(0.1).range(start..=seq.duration_secs).prefix("Out ").suffix(" s")).changed() {
            let _ = app.run("animation.track.update", json!({ "track": tid, "end_secs": end }));
        }
    });
    if slider_row(ui, "Speed", &mut speed, 0.1, 5.0, |v| format!("{v:.2}×")) {
        let _ = app.run("animation.track.update", json!({ "track": tid, "speed": speed }));
    }
    if ui.checkbox(&mut muted, "Muted").changed() {
        let _ = app.run("animation.track.update", json!({ "track": tid, "muted": muted }));
    }

    if tr.kind == TrackKind::Rotation {
        ui.separator();
        ui.strong("Rotation / Spin");
        let mut spin = tr.spin.clone().unwrap_or_default();
        let mut changed = false;
        ui.horizontal(|ui| {
            for (lbl, axis) in [("X", Vec3::X), ("Y", Vec3::Y), ("Z", Vec3::Z)] {
                if ui.selectable_label(spin.axis == axis, lbl).clicked() {
                    spin.axis = axis;
                    changed = true;
                }
            }
            changed |= ui.checkbox(&mut spin.continuous, "Loop").changed();
            changed |= ui.checkbox(&mut spin.reverse, "Rev").changed();
        });
        changed |= slider_row(ui, "Revolutions", &mut spin.revolutions, -10.0, 10.0, |v| format!("{v:.2}"));
        if changed && let Ok(v) = serde_json::to_value(&spin) {
            let _ = app.run("animation.track.update", json!({ "track": tid, "spin": v }));
        }
    }

    ui.separator();
    ui.horizontal(|ui| {
        ui.strong("Keyframe");
        if ui.small_button("+ Add @ Playhead").clicked() {
            let t = app.animation.current_time_secs;
            let val = match tr.kind {
                TrackKind::Camera => {
                    record_camera_keyframe(app);
                    return;
                }
                TrackKind::Translation => KeyframeValue::Translation { offset: Vec3::ZERO },
                TrackKind::Rotation => KeyframeValue::Rotation { axis: Vec3::Z, angle_deg: 90.0, pivot: Vec3::ZERO },
                TrackKind::Scale => KeyframeValue::Scale { factor: Vec3::new(1.0, 1.0, 1.0) },
                TrackKind::Visibility => KeyframeValue::Visibility { visible: true },
                TrackKind::Transform => KeyframeValue::Transform { translation: Vec3::ZERO, axis: Vec3::Z, angle_deg: 0.0, pivot: Vec3::ZERO, scale: Vec3::new(1.0, 1.0, 1.0) },
                TrackKind::Explosion | TrackKind::HistoryBuild => KeyframeValue::Scalar { value: 1.0 },
                TrackKind::SimResult => KeyframeValue::SimState { mode: SimAnimMode::Stress, warp_scale: 1.0, show_mesh: false, field: "von_mises".into() },
                TrackKind::Annotation => KeyframeValue::Annotation { text: "Callout".into(), offset: Vec3::new(0.0, 0.0, 30.0), visible: true },
                TrackKind::Isolate => KeyframeValue::Isolate { occurrence: app.session.doc.occurrences.first().map(|o| o.id), active: true },
            };
            if let Ok(v) = serde_json::to_value(val) {
                let _ = app.run("animation.keyframe.set", json!({ "track": tid, "time_secs": t, "interp": "ease_in_out", "value": v }));
            }
        }
    });

    if let Some((ktid, kid)) = app.animation.selected_keyframe
        && ktid == tid
        && let Some(kf) = tr.keyframe(kid).cloned()
    {
        ui.small(format!("Selected @ {:.2}s", kf.time_secs));
        let mut interp = kf.interp;
        egui::ComboBox::from_id_salt("anim_kf_interp").selected_text(interp.label()).show_ui(ui, |ui| {
            for m in InterpMode::ALL {
                if ui.selectable_label(interp == m, m.label()).clicked() {
                    interp = m;
                    let _ = app.run("animation.keyframe.interp", json!({ "track": tid, "keyframe": kid, "interp": m.as_str() }));
                }
            }
        });
        let mut val = kf.value.clone();
        let mut dirty = false;
        match &mut val {
            KeyframeValue::Translation { offset } => {
                dirty |= ui.add(egui::DragValue::new(&mut offset.x).speed(1.0).prefix("X ")).changed();
                dirty |= ui.add(egui::DragValue::new(&mut offset.y).speed(1.0).prefix("Y ")).changed();
                dirty |= ui.add(egui::DragValue::new(&mut offset.z).speed(1.0).prefix("Z ")).changed();
            }
            KeyframeValue::Rotation { angle_deg, .. } => {
                dirty |= slider_row(ui, "Angle", angle_deg, -720.0, 720.0, |v| format!("{v:.0}°"));
            }
            KeyframeValue::Scale { factor } => {
                dirty |= slider_row(ui, "Scale", &mut factor.x, 0.05, 10.0, |v| format!("{v:.2}×"));
                if dirty {
                    factor.y = factor.x;
                    factor.z = factor.x;
                }
            }
            KeyframeValue::Visibility { visible } => {
                dirty |= ui.checkbox(visible, "Visible").changed();
            }
            KeyframeValue::Scalar { value } => {
                dirty |= slider_row(ui, "Progress", value, 0.0, 1.0, |v| format!("{:.0}%", v * 100.0));
            }
            KeyframeValue::Camera { fov, roll, orthographic, .. } => {
                dirty |= ui.checkbox(orthographic, "Orthographic").changed();
                if !*orthographic {
                    let mut deg = fov.to_degrees();
                    if slider_row(ui, "FOV", &mut deg, 10.0, 110.0, |v| format!("{v:.1}°")) {
                        *fov = deg.to_radians();
                        dirty = true;
                    }
                }
                let mut rdeg = roll.to_degrees();
                if slider_row(ui, "Roll", &mut rdeg, -180.0, 180.0, |v| format!("{v:.0}°")) {
                    *roll = rdeg.to_radians();
                    dirty = true;
                }
            }
            KeyframeValue::Transform { translation, angle_deg, scale, .. } => {
                ui.horizontal(|ui| {
                    dirty |= ui.add(egui::DragValue::new(&mut translation.x).speed(1.0).prefix("tx ")).changed();
                    dirty |= ui.add(egui::DragValue::new(&mut translation.y).speed(1.0).prefix("ty ")).changed();
                    dirty |= ui.add(egui::DragValue::new(&mut translation.z).speed(1.0).prefix("tz ")).changed();
                });
                dirty |= slider_row(ui, "Angle", angle_deg, -360.0, 360.0, |v| format!("{v:.0}°"));
                dirty |= slider_row(ui, "Scale", &mut scale.x, 0.1, 5.0, |v| format!("{v:.2}×"));
                if dirty {
                    scale.y = scale.x;
                    scale.z = scale.x;
                }
            }
            KeyframeValue::SimState { mode, warp_scale, show_mesh, .. } => {
                egui::ComboBox::from_id_salt("anim_sim_mode").selected_text(mode.label()).show_ui(ui, |ui| {
                    for m in SimAnimMode::ALL {
                        if ui.selectable_label(*mode == m, m.label()).clicked() {
                            *mode = m;
                            dirty = true;
                        }
                    }
                });
                dirty |= ui.checkbox(show_mesh, "Show Mesh").changed();
                dirty |= slider_row(ui, "Warp Scale", warp_scale, 0.0, 10.0, |v| format!("{v:.2}×"));
            }
            KeyframeValue::Annotation { text, visible, .. } => {
                dirty |= ui.text_edit_singleline(text).changed();
                dirty |= ui.checkbox(visible, "Visible").changed();
            }
            KeyframeValue::Isolate { active, .. } => {
                dirty |= ui.checkbox(active, "Isolate Part").changed();
            }
        }
        if dirty && let Ok(v) = serde_json::to_value(val) {
            let _ = app.run("animation.keyframe.set", json!({ "track": tid, "keyframe": kid, "time_secs": kf.time_secs, "interp": interp.as_str(), "value": v }));
        }
    }
}

fn show_camera_paths(app: &mut SolveApp, ui: &mut egui::Ui) {
    let Some(seq) = app.session.doc.animations.active_sequence().cloned() else { return };

    ui.horizontal_wrapped(|ui| {
        if ui.button("Orbit Path").clicked() {
            let b = tanit_engine::animation::model_bounds(&app.session);
            let center = b.center();
            let diag = am::vec3_len(b.max - b.min).max(40.0);
            if let Ok(val) = app.run(
                "animation.camera_path.create",
                json!({
                    "name": "Orbit Path",
                    "source": { "kind": "orbit", "center": [center.x, center.y, center.z], "radius": diag * 1.6, "start_angle_deg": 0.0, "sweep_deg": 360.0, "height_start": diag * 0.35, "height_end": diag * 0.35 },
                    "attach_track": true
                }),
            ) {
                app.animation.selected_camera_path = val.get("id").and_then(serde_json::Value::as_u64);
                app.animation.selected_track = val.get("track_id").and_then(serde_json::Value::as_u64);
            }
        }
        if ui.selectable_label(app.animation.placing_path_points, "Place Points").clicked() {
            app.animation.placing_path_points = !app.animation.placing_path_points;
        }
    });

    ui.separator();
    ui.strong("Sketch as Path");
    let sketches: Vec<(u64, String)> = app.session.model.state().sketches.iter().map(|s| (s.feature, s.name.clone())).collect();
    if sketches.is_empty() {
        ui.small("No solved CAD sketches yet.");
    } else {
        for (sid, sname) in sketches {
            if ui.small_button(format!("Use {sname}")).clicked() {
                if let Ok(val) = app.run("animation.camera_path.from_sketch", json!({ "sketch": sid, "attach_track": true })) {
                    app.animation.selected_camera_path = val.get("id").and_then(serde_json::Value::as_u64);
                    app.animation.selected_track = val.get("track_id").and_then(serde_json::Value::as_u64);
                }
            }
        }
    }

    if !seq.camera_paths.is_empty() {
        ui.separator();
        for cp in &seq.camera_paths {
            let sel = app.animation.selected_camera_path == Some(cp.id);
            if ui.selectable_label(sel, &cp.name).clicked() {
                app.animation.selected_camera_path = Some(cp.id);
            }
        }
    }

    if let Some(pid) = app.animation.selected_camera_path
        && let Some(cp) = seq.camera_path(pid).cloned()
    {
        ui.separator();
        let mut vis = cp.visible;
        let mut ortho = cp.orthographic;
        let mut fov = cp.fov_deg;
        let mut roll = cp.roll_deg;
        let mut speed = cp.speed;
        let mut dirty = false;

        dirty |= ui.checkbox(&mut vis, "Show Path").changed();
        dirty |= ui.checkbox(&mut ortho, "Orthographic").changed();
        if !ortho {
            dirty |= slider_row(ui, "FOV", &mut fov, 8.0, 110.0, |v| format!("{v:.1}°"));
            let mut focal = am::focal_length_mm_from_fov(fov.to_radians());
            if slider_row(ui, "Focal Length", &mut focal, 14.0, 200.0, |v| format!("{v:.0} mm")) {
                fov = am::fov_from_focal_length_mm(focal).to_degrees();
                dirty = true;
            }
        }
        dirty |= slider_row(ui, "Roll", &mut roll, -180.0, 180.0, |v| format!("{v:.0}°"));
        dirty |= slider_row(ui, "Speed", &mut speed, 0.1, 5.0, |v| format!("{v:.2}×"));

        let mode_label = match cp.follow_mode {
            CameraFollowMode::FollowPath => "Follow Path",
            CameraFollowMode::LookAtTarget { .. } => "Look At Target",
            CameraFollowMode::FixedTarget { .. } => "Fixed Target",
            CameraFollowMode::FreeCamera => "Free Camera",
        };
        let mut next_follow = cp.follow_mode.clone();
        egui::ComboBox::from_id_salt("anim_cam_follow_mode").selected_text(mode_label).show_ui(ui, |ui| {
            let c = tanit_engine::animation::model_bounds(&app.session).center();
            if ui.selectable_label(matches!(next_follow, CameraFollowMode::FollowPath), "Follow Path").clicked() {
                next_follow = CameraFollowMode::FollowPath;
                dirty = true;
            }
            if ui.selectable_label(matches!(next_follow, CameraFollowMode::LookAtTarget { .. }), "Look At Target").clicked() {
                next_follow = CameraFollowMode::LookAtTarget { target: c, occurrence: None };
                dirty = true;
            }
            if ui.selectable_label(matches!(next_follow, CameraFollowMode::FixedTarget { .. }), "Fixed Target").clicked() {
                next_follow = CameraFollowMode::FixedTarget { target: c };
                dirty = true;
            }
            if ui.selectable_label(matches!(next_follow, CameraFollowMode::FreeCamera), "Free Camera").clicked() {
                next_follow = CameraFollowMode::FreeCamera;
                dirty = true;
            }
        });

        if let CameraPathSource::ControlPoints { points, mut closed, mut tension } = cp.source.clone() {
            let mut src_dirty = false;
            src_dirty |= ui.checkbox(&mut closed, "Closed Loop").changed();
            src_dirty |= slider_row(ui, "Smoothness", &mut tension, 0.0, 1.2, |v| format!("{v:.2}"));
            if src_dirty && let Ok(src_v) = serde_json::to_value(CameraPathSource::ControlPoints { points, closed, tension }) {
                let _ = app.run("animation.camera_path.update", json!({ "path": pid, "source": src_v }));
            }
        }

        if dirty && let Ok(fm_v) = serde_json::to_value(next_follow) {
            let _ = app.run(
                "animation.camera_path.update",
                json!({ "path": pid, "visible": vis, "orthographic": ortho, "fov_deg": fov, "roll_deg": roll, "speed": speed, "follow_mode": fm_v }),
            );
        }
        if ui.small_button("Delete Path").clicked() {
            let _ = app.run("animation.camera_path.delete", json!({ "path": pid }));
            sync_selection(app);
        }
    }
}

fn show_explode(app: &mut SolveApp, ui: &mut egui::Ui) {
    let Some(seq) = app.session.doc.animations.active_sequence().cloned() else { return };

    ui.horizontal_wrapped(|ui| {
        for (lbl, mode) in [("Radial", "radial"), ("X", "axial_x"), ("Y", "axial_y"), ("Z", "axial_z")] {
            if ui.button(lbl).clicked() {
                if let Ok(val) = app.run(
                    "animation.explosion.create",
                    json!({ "direction_mode": mode, "distance_scale": 1.0, "sequential": false, "reverse": false, "attach_track": true }),
                ) {
                    app.animation.selected_explosion = val.get("id").and_then(serde_json::Value::as_u64);
                    app.animation.selected_track = val.get("track_id").and_then(serde_json::Value::as_u64);
                }
            }
        }
    });
    ui.checkbox(&mut app.animation.show_explode_vectors, "Show Vectors");

    if let Some(eid) = app.animation.selected_explosion
        && let Some(ex) = seq.explosion(eid).cloned()
    {
        ui.separator();
        let mut scale = ex.distance_scale;
        let mut seq_mode = ex.sequential;
        let mut rev = ex.reverse;
        let mut dirty = false;
        dirty |= slider_row(ui, "Distance Scale", &mut scale, 0.1, 5.0, |v| format!("{v:.2}×"));
        dirty |= ui.checkbox(&mut seq_mode, "Sequential").changed();
        dirty |= ui.checkbox(&mut rev, "Reverse (Reassemble)").changed();
        let mut moves = ex.moves.clone();
        for mv in &mut moves {
            let name = app.session.doc.occurrence_of(mv.occurrence).map(|o| o.name.clone()).unwrap_or_else(|| format!("Occ #{}", mv.occurrence));
            ui.horizontal(|ui| {
                ui.label(name);
                dirty |= ui.add(egui::DragValue::new(&mut mv.distance).speed(1.0).range(-2000.0..=2000.0).suffix(" mm")).changed();
            });
        }
        if dirty && let Ok(mv_v) = serde_json::to_value(moves) {
            let _ = app.run(
                "animation.explosion.update",
                json!({ "explosion": eid, "distance_scale": scale, "sequential": seq_mode, "reverse": rev, "moves": mv_v }),
            );
        }
        if ui.small_button("Delete Explosion").clicked() {
            let _ = app.run("animation.explosion.delete", json!({ "explosion": eid }));
            sync_selection(app);
        }
    }
}

fn show_sim_history(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.strong("Engineering Storytelling");
    ui.small("Combine CAD history, exploded callouts, part isolation, mesh & SIM results in one timeline.");
    ui.add_space(4.0);

    if ui.add_sized(vec2(ui.available_width(), 28.0), egui::Button::new("Build Full Pipeline Preset")).clicked() {
        apply_preset(app, AnimationPreset::EngineeringPipeline);
    }
    if ui.add_sized(vec2(ui.available_width(), 26.0), egui::Button::new("+ History Build-Up Track")).clicked() {
        if let Ok(val) = app.run("animation.track.add", json!({ "name": "CAD History", "kind": "history_build", "target": { "kind": "assembly" } })) {
            if let Some(tid) = val.get("id").and_then(serde_json::Value::as_u64) {
                let dur = app.session.doc.animations.active_sequence().map(|s| s.duration_secs).unwrap_or(5.0);
                let _ = app.run("animation.keyframe.set", json!({ "track": tid, "time_secs": 0.0, "interp": "linear", "value": { "type": "scalar", "value": 0.0 } }));
                let _ = app.run("animation.keyframe.set", json!({ "track": tid, "time_secs": dur, "interp": "smooth", "value": { "type": "scalar", "value": 1.0 } }));
                app.animation.selected_track = Some(tid);
            }
        }
    }
    ui.separator();
    ui.strong("SIM Result Track");
    ui.horizontal_wrapped(|ui| {
        for mode in [SimAnimMode::Mesh, SimAnimMode::Stress, SimAnimMode::Displacement, SimAnimMode::Velocity, SimAnimMode::Pressure, SimAnimMode::Temperature] {
            if ui.small_button(mode.label()).clicked() {
                if let Ok(val) = app.run("animation.track.add", json!({ "name": format!("SIM: {}", mode.label()), "kind": "sim_result", "target": { "kind": "assembly" } })) {
                    if let Some(tid) = val.get("id").and_then(serde_json::Value::as_u64) {
                        let t0 = app.animation.current_time_secs;
                        let dur = app.session.doc.animations.active_sequence().map(|s| s.duration_secs).unwrap_or(5.0);
                        let t1 = (t0 + 2.5).min(dur);
                        let _ = app.run(
                            "animation.keyframe.set",
                            json!({ "track": tid, "time_secs": t0, "interp": "step", "value": { "type": "sim_state", "mode": mode.as_str(), "warp_scale": 1.0, "show_mesh": mode == SimAnimMode::Mesh } }),
                        );
                        if t1 > t0 + 0.1 {
                            let _ = app.run(
                                "animation.keyframe.set",
                                json!({ "track": tid, "time_secs": t1, "interp": "step", "value": { "type": "sim_state", "mode": "off", "warp_scale": 0.0, "show_mesh": false } }),
                            );
                        }
                        app.animation.selected_track = Some(tid);
                    }
                }
            }
        }
    });
    ui.separator();
    ui.strong("Callout & Isolate");
    let target = app.session.doc.occurrences.first().map(|o| json!({ "kind": "occurrence", "id": o.id })).unwrap_or_else(|| json!({ "kind": "assembly" }));
    ui.horizontal(|ui| {
        if ui.button("+ Annotation").clicked() {
            if let Ok(val) = app.run("animation.track.add", json!({ "name": "Callout", "kind": "annotation", "target": target })) {
                if let Some(tid) = val.get("id").and_then(serde_json::Value::as_u64) {
                    let _ = app.run(
                        "animation.keyframe.set",
                        json!({ "track": tid, "time_secs": app.animation.current_time_secs, "interp": "step", "value": { "type": "annotation", "text": "Part Callout", "offset": [0, 0, 30], "visible": true } }),
                    );
                    app.animation.selected_track = Some(tid);
                }
            }
        }
        if ui.button("+ Isolate Part").clicked() {
            if let Ok(val) = app.run("animation.track.add", json!({ "name": "Isolate Part", "kind": "isolate", "target": target })) {
                if let Some(tid) = val.get("id").and_then(serde_json::Value::as_u64) {
                    let occ = app.session.doc.occurrences.first().map(|o| o.id);
                    let _ = app.run(
                        "animation.keyframe.set",
                        json!({ "track": tid, "time_secs": app.animation.current_time_secs, "interp": "step", "value": { "type": "isolate", "occurrence": occ, "active": true } }),
                    );
                    app.animation.selected_track = Some(tid);
                }
            }
        }
    });
}

fn show_code_editor(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.strong("Animation by Code");
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Full Pipeline").clicked() {
            app.animation.script_buf = default_pipeline_script();
        }
        if ui.small_button("CFD / Thermal").clicked() {
            app.animation.script_buf = cfd_script_template();
        }
    });
    if app.animation.script_buf.is_empty() {
        app.animation.script_buf = default_pipeline_script();
    }
    ui.add(
        egui::TextEdit::multiline(&mut app.animation.script_buf)
            .code_editor()
            .desired_rows(12)
            .desired_width(f32::INFINITY),
    );
    ui.add_space(4.0);
    if ui.add_sized(vec2(ui.available_width(), 28.0), egui::Button::new("▶ Run Script")).clicked() {
        let code = app.animation.script_buf.clone();
        match app.run("animation.script.run", json!({ "script": code })) {
            Ok(val) => {
                app.animation.current_time_secs = 0.0;
                app.animation.playing = true;
                sync_selection(app);
                let tracks = val.get("tracks").and_then(serde_json::Value::as_u64).unwrap_or(0);
                app.set_status(format!("Compiled animation script ({tracks} tracks)"), false);
            }
            Err(e) => app.set_status(format!("Script error: {e}"), true),
        }
    }
}

fn show_presets(app: &mut SolveApp, ui: &mut egui::Ui) {
    for preset in AnimationPreset::ALL {
        if ui.add_sized(vec2(ui.available_width(), 26.0), egui::Button::new(preset.label())).clicked() {
            apply_preset(app, preset);
        }
    }
}
