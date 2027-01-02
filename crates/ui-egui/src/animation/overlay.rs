//! 3D viewport overlays for the Animation workspace: camera path curves, draggable spline
//! control points, interactive click-to-place path mode, assembly explosion direction vectors,
//! and engineering callout annotations.
//!
//! Strictly clipped to `clip_rect` (below the ribbon and above the timeline) so overlays NEVER
//! draw over the ribbon, inspector, timeline, or status bar.

use cad_values::Vec3;
use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, pos2, vec2};
use serde_json::json;
use tanit_engine::animation::{evaluate_sequence, math as am};
use tanit_engine::doc::animation::{AnimTarget, CameraPathSource};
use tanit_theme::Tokens;

use crate::SolveApp;

pub fn show(app: &mut SolveApp, ui: &mut egui::Ui, viewport_rect: Rect, clip_rect: Rect) {
    let t = Tokens::get();
    let Some(seq) = app.session.doc.animations.active_sequence().cloned() else {
        return;
    };
    let bounds = tanit_engine::animation::model_bounds(&app.session);
    let radius = (am::vec3_len(bounds.max - bounds.min) * 0.5).max(50.0);
    let cam = app.cam;
    let w = viewport_rect.width() as f64;
    let h = viewport_rect.height() as f64;

    // Clipped painter: nothing inside this overlay may ever paint over ribbon/timeline/status bar.
    let painter = ui.painter().with_clip_rect(clip_rect);

    let project = |p: Vec3| -> Option<Pos2> {
        let (sx, sy, depth) = cam.to_screen(p, w, h, radius)?;
        if depth <= 0.0 || !sx.is_finite() || !sy.is_finite() {
            return None;
        }
        Some(pos2(viewport_rect.left() + sx as f32, viewport_rect.top() + sy as f32))
    };

    // Draw camera paths and control points.
    if app.animation.show_paths {
        let mut updated_source: Option<(u64, CameraPathSource)> = None;
        for cp in &seq.camera_paths {
            if !cp.visible {
                continue;
            }
            let is_sel = app.animation.selected_camera_path == Some(cp.id);
            let stroke_col = if is_sel { t.accent } else { t.form_success };
            let stroke = Stroke::new(if is_sel { 2.2 } else { 1.4 }, stroke_col);
            let mut prev: Option<Pos2> = None;
            for pt in &cp.sampled_points {
                let cur = project(*pt);
                if let (Some(a), Some(b)) = (prev, cur) {
                    // Skip wildly off-screen segments that wrap across the eye plane.
                    if (a - b).length() < 4000.0 {
                        painter.line_segment([a, b], stroke);
                    }
                }
                prev = cur;
            }
            if let Some(p0) = cp.sampled_points.first().and_then(|p| project(*p)) {
                painter.circle_filled(p0, 4.5, t.form_success);
            }
            if let Some(p1) = cp.sampled_points.last().and_then(|p| project(*p)) {
                painter.circle_filled(p1, 4.5, t.error);
            }

            // Draggable control point handles (only interactive inside clip_rect & not over panels).
            if let CameraPathSource::ControlPoints { mut points, closed, tension } = cp.source.clone() {
                let mut changed = false;
                for (idx, pt) in points.iter_mut().enumerate() {
                    let Some(sp) = project(*pt) else { continue };
                    if !clip_rect.contains(sp) || app.shell.workspace_panels.values().any(|r| r.contains(sp)) {
                        continue;
                    }
                    let hr = Rect::from_center_size(sp, vec2(14.0, 14.0));
                    let resp = ui.allocate_rect(hr, Sense::click_and_drag());
                    painter.circle(sp, if is_sel { 5.5 } else { 4.0 }, t.panel, Stroke::new(1.8, stroke_col));
                    painter.text(pos2(sp.x + 8.0, sp.y - 8.0), egui::Align2::LEFT_BOTTOM, format!("P{}", idx + 1), egui::FontId::monospace(9.0), stroke_col);
                    if resp.dragged() && let Some(pos) = resp.interact_pointer_pos() {
                        let (orig, dir) = cam.ray((pos.x - viewport_rect.left()) as f64, (pos.y - viewport_rect.top()) as f64, w, h);
                        let back = cam.back();
                        let denom = am::vec3_dot(dir, back);
                        if denom.abs() > 1e-6 {
                            let plane_pt = *pt;
                            let num = am::vec3_dot(plane_pt - orig, back);
                            let t_hit = num / denom;
                            if t_hit.is_finite() && t_hit > 0.0 {
                                *pt = orig + dir * t_hit;
                                changed = true;
                                app.animation.selected_camera_path = Some(cp.id);
                            }
                        }
                    }
                }
                if changed {
                    updated_source = Some((cp.id, CameraPathSource::ControlPoints { points, closed, tension }));
                }
            }
        }
        if let Some((pid, src)) = updated_source
            && let Ok(src_v) = serde_json::to_value(src)
        {
            let _ = app.run("animation.camera_path.update", json!({ "path": pid, "source": src_v }));
        }
    }

    // Draw explosion direction vectors.
    if app.animation.show_explode_vectors {
        for ex in &seq.explosions {
            for mv in &ex.moves {
                let Some(center) = tanit_engine::animation::occurrence_world_center(&app.session, mv.occurrence) else {
                    continue;
                };
                let dir = am::vec3_normalize(mv.direction).unwrap_or(Vec3::Z);
                let tip = center + dir * (mv.distance * ex.distance_scale);
                if let (Some(a), Some(b)) = (project(center), project(tip)) {
                    painter.line_segment([a, b], Stroke::new(1.5, t.warning));
                    painter.circle_filled(b, 3.5, t.warning);
                }
            }
        }
    }

    // Draw active engineering callout annotations (for exploded views / technical demos).
    let fallback_cam = app.animation.snapshot.as_ref().map(|s| s.camera).unwrap_or(cam);
    let eval = evaluate_sequence(&app.session, &seq, app.animation.current_time_secs, &fallback_cam);
    for ann in &eval.annotations {
        let anchor_3d = match &ann.target {
            AnimTarget::Occurrence { id } => tanit_engine::animation::occurrence_world_center(&app.session, *id).unwrap_or(bounds.center()),
            _ => bounds.center(),
        };
        let label_3d = anchor_3d + ann.offset;
        if let (Some(pa), Some(pl)) = (project(anchor_3d), project(label_3d)) {
            painter.circle_filled(pa, 3.5, t.warning);
            painter.line_segment([pa, pl], Stroke::new(1.2, t.warning));
            let text_w = (ann.text.len() as f32 * 6.8 + 18.0).clamp(64.0, 220.0);
            let badge = Rect::from_min_size(pos2(pl.x + 4.0, pl.y - 12.0), vec2(text_w, 22.0));
            painter.rect(badge, CornerRadius::same(6), t.panel.gamma_multiply(0.95), Stroke::new(1.2, t.warning), egui::StrokeKind::Inside);
            painter.text(badge.center(), egui::Align2::CENTER_CENTER, &ann.text, egui::FontId::proportional(t.font_small), t.text);
        }
    }

    // Interactive click-to-place camera control points mode (banner sits cleanly BELOW ribbon).
    if app.animation.placing_path_points && let Some(pid) = app.animation.selected_camera_path {
        let banner = Rect::from_center_size(pos2(clip_rect.center().x, clip_rect.top() + 22.0), vec2(320.0, 26.0));
        painter.rect(banner, 13.0, t.accent.gamma_multiply(0.92), Stroke::NONE, egui::StrokeKind::Inside);
        painter.text(
            banner.center(),
            egui::Align2::CENTER_CENTER,
            "Click in viewport to add control point · Esc to stop",
            egui::FontId::proportional(t.font_small),
            t.on_accent,
        );
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.animation.placing_path_points = false;
        }
        let click_resp = ui.input(|i| if i.pointer.primary_clicked() { i.pointer.interact_pos() } else { None });
        if let Some(pos) = click_resp
            && clip_rect.contains(pos)
            && !app.shell.workspace_panels.values().any(|r| r.contains(pos))
            && let Some(cp) = seq.camera_path(pid)
            && let CameraPathSource::ControlPoints { mut points, closed, tension } = cp.source.clone()
        {
            let (orig, dir) = cam.ray((pos.x - viewport_rect.left()) as f64, (pos.y - viewport_rect.top()) as f64, w, h);
            let back = cam.back();
            let denom = am::vec3_dot(dir, back);
            if denom.abs() > 1e-6 {
                let num = am::vec3_dot(cam.target - orig, back);
                let hit = orig + dir * (num / denom).max(1.0);
                points.push(hit);
                if let Ok(src_v) = serde_json::to_value(CameraPathSource::ControlPoints { points, closed, tension }) {
                    let _ = app.run("animation.camera_path.update", json!({ "path": pid, "source": src_v }));
                }
            }
        }
    }
}
