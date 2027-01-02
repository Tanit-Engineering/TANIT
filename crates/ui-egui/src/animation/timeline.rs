//! Floating bottom Animation Studio timeline card with vertical resize grip, horizontal
//! sidebar splitter, synchronized vertical scrolling, mouse-wheel zoom, and named markers.

use egui::{Color32, CursorIcon, Rect, Sense, Stroke, pos2, vec2};
use serde_json::json;
use tanit_engine::doc::animation::{InterpMode, Keyframe};
use tanit_theme::Tokens;

use super::{KeyframeClipboard, floating_card_frame, format_timecode, sync_selection};
use crate::SolveApp;
use crate::ui_kit::{BackingTooltipExt as _, Container, Surface};

const TRANSPORT_H: f32 = 36.0;
const RULER_H: f32 = 24.0;
const ROW_H: f32 = 26.0;

pub fn show(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect, max_height: f32) {
    let t = Tokens::get();

    // ---- Vertical resize grip along the top edge of the timeline ----
    if app.animation.show_timeline {
        let grip = Rect::from_min_max(pos2(rect.left() + 18.0, rect.top() - 4.0), pos2(rect.right() - 18.0, rect.top() + 5.0));
        let g_resp = ui.allocate_rect(grip, Sense::drag());
        if g_resp.hovered() || g_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        }
        if g_resp.dragged() {
            let dy = g_resp.drag_delta().y;
            app.animation.timeline_height = (app.animation.timeline_height - dy).clamp(150.0, max_height.max(180.0));
        }
        let grip_bar = Rect::from_center_size(pos2(rect.center().x, rect.top() + 3.0), vec2(44.0, 3.0));
        ui.painter().rect_filled(grip_bar, 2.0, if g_resp.hovered() || g_resp.dragged() { t.accent } else { t.border });
    }

    let frame = floating_card_frame(ui.ctx(), 12.0);
    ui.painter().add(frame.paint(rect));

    let inner = rect.shrink(1.0);
    ui.scope_builder(egui::UiBuilder::new().id_salt("anim_timeline_card").max_rect(inner), |ui| {
        ui.set_clip_rect(inner);

        let top_rect = Rect::from_min_size(inner.min, vec2(inner.width(), TRANSPORT_H));
        ui.painter().rect_filled(top_rect, egui::CornerRadius { nw: 11, ne: 11, sw: 0, se: 0 }, t.panel_header);
        ui.painter().hline(top_rect.x_range(), top_rect.bottom(), Stroke::new(1.0, t.border));
        show_transport_bar(app, ui, top_rect);

        if !app.animation.show_timeline {
            return;
        }

        let body_rect = Rect::from_min_max(pos2(inner.left(), top_rect.bottom()), inner.max);
        let Some(seq) = app.session.doc.animations.active_sequence().cloned() else {
            ui.painter().text(
                body_rect.center(),
                egui::Align2::CENTER_CENTER,
                "No animation sequence — click New Anim in the ribbon to begin",
                egui::FontId::proportional(t.font_body),
                t.text_dim,
            );
            return;
        };

        let duration = seq.duration_secs.max(0.1);
        let fps = seq.fps.max(1.0);

        let sidebar_w = app.animation.sidebar_width.clamp(120.0, (body_rect.width() * 0.45).max(150.0));
        let left_col = Rect::from_min_max(body_rect.min, pos2(body_rect.left() + sidebar_w, body_rect.bottom()));
        let right_area = Rect::from_min_max(pos2(left_col.right(), body_rect.top()), body_rect.max);

        // ---- Horizontal resize splitter between track sidebar and lanes ----
        let split_r = Rect::from_min_max(pos2(left_col.right() - 4.0, body_rect.top()), pos2(left_col.right() + 4.0, body_rect.bottom()));
        let s_resp = ui.allocate_rect(split_r, Sense::drag());
        if s_resp.hovered() || s_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if s_resp.dragged() {
            app.animation.sidebar_width = (app.animation.sidebar_width + s_resp.drag_delta().x).clamp(120.0, 380.0);
        }
        ui.painter().vline(
            left_col.right(),
            body_rect.y_range(),
            Stroke::new(if s_resp.hovered() || s_resp.dragged() { 2.0 } else { 1.0 }, if s_resp.hovered() || s_resp.dragged() { t.accent } else { t.border }),
        );

        let px_per_sec = ((right_area.width() - 28.0).max(120.0) / duration as f32) * app.animation.timeline_zoom.clamp(0.5, 16.0);
        let content_w = (duration as f32 * px_per_sec + 40.0).max(right_area.width());
        let tracks_h = seq.tracks.len() as f32 * ROW_H;
        let max_scroll_y = (tracks_h - (body_rect.height() - RULER_H)).max(0.0);

        // Handle mouse-wheel zoom & vertical track scrolling inside the timeline.
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) && body_rect.contains(pos) {
            let wheel = ui.input(|i| i.smooth_scroll_delta);
            let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
            if ctrl && wheel.y.abs() > 0.1 {
                let factor = if wheel.y > 0.0 { 1.12 } else { 0.89 };
                app.animation.timeline_zoom = (app.animation.timeline_zoom * factor).clamp(0.5, 16.0);
            } else if wheel.y.abs() > 0.1 && max_scroll_y > 0.0 {
                app.animation.timeline_scroll_y = (app.animation.timeline_scroll_y - wheel.y).clamp(0.0, max_scroll_y);
            }
        }
        app.animation.timeline_scroll_y = app.animation.timeline_scroll_y.clamp(0.0, max_scroll_y);
        let scroll_y = app.animation.timeline_scroll_y;

        show_track_sidebar(app, ui, left_col, &seq, scroll_y);

        let mut pending_kf_move: Option<(u64, u64, f64)> = None;
        let mut pending_kf_delete: Option<(u64, u64)> = None;
        let mut pending_kf_interp: Option<(u64, u64, InterpMode)> = None;
        let mut pending_kf_copy: Option<(u64, Keyframe)> = None;
        let mut pending_kf_paste: Option<(u64, f64)> = None;
        let mut pending_marker_del: Option<u64> = None;

        ui.scope_builder(egui::UiBuilder::new().id_salt("anim_timeline_right").max_rect(right_area), |ui| {
            ui.set_clip_rect(right_area);
            egui::ScrollArea::horizontal()
                .id_salt("anim_timeline_hscroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let (full_rect, _) = ui.allocate_exact_size(vec2(content_w, right_area.height()), Sense::hover());
                    let origin_x = full_rect.left() + 10.0;
                    let time_to_x = |sec: f64| origin_x + (sec as f32) * px_per_sec;
                    let x_to_time = |x: f32| {
                        let raw = (((x - origin_x) / px_per_sec) as f64).clamp(0.0, duration);
                        if app.animation.snap_frames { (raw * fps).round() / fps } else { raw }
                    };

                    // Ruler bar.
                    let ruler_rect = Rect::from_min_size(full_rect.min, vec2(content_w, RULER_H));
                    ui.painter().rect_filled(ruler_rect, 0.0, t.panel_header);
                    ui.painter().hline(ruler_rect.x_range(), ruler_rect.bottom(), Stroke::new(1.0, t.border));
                    let ruler_resp = ui.allocate_rect(ruler_rect, Sense::click_and_drag());
                    if (ruler_resp.clicked() || ruler_resp.dragged()) && let Some(pos) = ruler_resp.interact_pointer_pos() {
                        app.animation.playing = false;
                        app.animation.current_time_secs = x_to_time(pos.x);
                    }

                    let step_secs = choose_ruler_step(px_per_sec);
                    let mut tick_t = 0.0;
                    while tick_t <= duration + 1e-6 {
                        let x = time_to_x(tick_t);
                        let frame_num = (tick_t * fps).round() as usize;
                        ui.painter().vline(x, ruler_rect.top()..=ruler_rect.bottom(), Stroke::new(1.0, t.border));
                        ui.painter().vline(x, ruler_rect.bottom()..=full_rect.bottom(), Stroke::new(1.0, t.border.gamma_multiply(0.35)));
                        ui.painter().text(
                            pos2(x + 4.0, ruler_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            format!("{tick_t:.1}s  f{frame_num}"),
                            egui::FontId::monospace(9.0),
                            t.text_dim,
                        );
                        tick_t += step_secs;
                    }

                    // Named blue timeline markers on ruler.
                    for mk in &seq.markers {
                        let mx = time_to_x(mk.time_secs);
                        ui.painter().vline(mx, ruler_rect.top()..=full_rect.bottom(), Stroke::new(1.5, t.accent.gamma_multiply(0.65)));
                        let mr = Rect::from_min_size(pos2(mx - 2.0, ruler_rect.top()), vec2((mk.label.len() as f32 * 5.8 + 10.0).max(28.0), 13.0));
                        let m_resp = ui.allocate_rect(mr, Sense::click());
                        ui.painter().rect_filled(mr, 2.0, t.accent);
                        ui.painter().text(mr.center(), egui::Align2::CENTER_CENTER, &mk.label, egui::FontId::proportional(8.5), t.on_accent);
                        if m_resp.clicked() {
                            app.animation.current_time_secs = mk.time_secs;
                        }
                        Container::new(ui.ctx(), Surface::Popup).context_menu(&m_resp).show(|ui| {
                            if ui.button("Delete Marker").clicked() {
                                pending_marker_del = Some(mk.id);
                                ui.close();
                            }
                        });
                    }

                    // Track lanes clipped below the ruler.
                    let lanes_clip = Rect::from_min_max(pos2(right_area.left(), ruler_rect.bottom()), right_area.max);
                    let lanes_painter = ui.painter().with_clip_rect(lanes_clip);
                    let lane_top = ruler_rect.bottom();
                    let colors = [t.form_success, t.warning, t.accent, t.error, t.text_dim, t.accent];

                    for (i, tr) in seq.tracks.iter().enumerate() {
                        let y0 = lane_top + i as f32 * ROW_H - scroll_y;
                        if y0 + ROW_H < lane_top || y0 > right_area.bottom() {
                            continue;
                        }
                        let lane_rect = Rect::from_min_size(pos2(full_rect.left(), y0), vec2(content_w, ROW_H));
                        let is_sel = app.animation.selected_track == Some(tr.id);
                        if is_sel {
                            lanes_painter.rect_filled(lane_rect, 0.0, t.warning.gamma_multiply(0.09));
                        } else if i % 2 == 1 {
                            lanes_painter.rect_filled(lane_rect, 0.0, t.panel_header.gamma_multiply(0.4));
                        }
                        lanes_painter.hline(lane_rect.x_range(), lane_rect.bottom(), Stroke::new(1.0, t.border.gamma_multiply(0.55)));

                        let x0 = time_to_x(tr.start_secs);
                        let x1 = time_to_x(tr.end_secs.max(tr.start_secs + 0.05));
                        let col = colors[(tr.color_index as usize) % colors.len()];
                        let bar = Rect::from_min_max(pos2(x0, y0 + 7.0), pos2(x1, y0 + ROW_H - 7.0));
                        lanes_painter.rect(
                            bar,
                            3.0,
                            col.gamma_multiply(if tr.muted { 0.06 } else { 0.16 }),
                            Stroke::new(1.0, col.gamma_multiply(if tr.muted { 0.25 } else { 0.45 })),
                            egui::StrokeKind::Inside,
                        );

                        for kf in &tr.keyframes {
                            let kx = time_to_x(kf.time_secs);
                            let ky = y0 + ROW_H * 0.5;
                            let r = 5.5f32;
                            let hit = Rect::from_center_size(pos2(kx, ky), vec2(15.0, 15.0));
                            let k_resp = ui.allocate_rect(hit, Sense::click_and_drag());
                            let selected = app.animation.selected_keyframe == Some((tr.id, kf.id));
                            let diamond = vec![pos2(kx, ky - r), pos2(kx + r, ky), pos2(kx, ky + r), pos2(kx - r, ky)];
                            let fill = if selected {
                                t.warning
                            } else if tr.locked {
                                t.text_dim
                            } else {
                                col
                            };
                            lanes_painter.add(egui::Shape::convex_polygon(diamond, fill, Stroke::new(1.5, t.panel)));
                            let _ = k_resp.clone().backing_on_hover_text(format!("{:.2}s · {}", kf.time_secs, kf.interp.label()));

                            if k_resp.clicked() {
                                app.animation.selected_track = Some(tr.id);
                                app.animation.selected_keyframe = Some((tr.id, kf.id));
                                app.animation.current_time_secs = kf.time_secs;
                            }
                            if k_resp.dragged() && !tr.locked && let Some(pos) = k_resp.interact_pointer_pos() {
                                let nt = x_to_time(pos.x);
                                pending_kf_move = Some((tr.id, kf.id, nt));
                                app.animation.selected_keyframe = Some((tr.id, kf.id));
                                app.animation.current_time_secs = nt;
                            }
                            Container::new(ui.ctx(), Surface::Popup).context_menu(&k_resp).show(|ui| {
                                ui.label(format!("Keyframe @ {:.2}s", kf.time_secs));
                                ui.separator();
                                for mode in InterpMode::ALL {
                                    if ui.selectable_label(kf.interp == mode, mode.label()).clicked() {
                                        pending_kf_interp = Some((tr.id, kf.id, mode));
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                if ui.button("Copy Keyframe").clicked() {
                                    pending_kf_copy = Some((tr.id, kf.clone()));
                                    ui.close();
                                }
                                if app.animation.clipboard.is_some() && ui.button("Paste at Playhead").clicked() {
                                    pending_kf_paste = Some((tr.id, app.animation.current_time_secs));
                                    ui.close();
                                }
                                if !tr.locked && ui.button("Delete Keyframe").clicked() {
                                    pending_kf_delete = Some((tr.id, kf.id));
                                    ui.close();
                                }
                            });
                        }
                    }

                    // Orange playhead line + inverted triangle cap.
                    let px = time_to_x(app.animation.current_time_secs);
                    ui.painter().vline(px, ruler_rect.top()..=full_rect.bottom(), Stroke::new(2.0, t.warning));
                    let cap = vec![pos2(px - 6.0, ruler_rect.top()), pos2(px + 6.0, ruler_rect.top()), pos2(px, ruler_rect.top() + 9.0)];
                    ui.painter().add(egui::Shape::convex_polygon(cap, t.warning, Stroke::NONE));
                });
        });

        if let Some(mid) = pending_marker_del {
            let _ = app.run("animation.marker.delete", json!({ "marker": mid }));
        }
        if let Some((tid, kid, nt)) = pending_kf_move {
            let _ = app.run("animation.keyframe.move", json!({ "track": tid, "keyframe": kid, "time_secs": nt }));
        }
        if let Some((tid, kid)) = pending_kf_delete {
            let _ = app.run("animation.keyframe.delete", json!({ "track": tid, "keyframe": kid }));
            app.animation.selected_keyframe = None;
        }
        if let Some((tid, kid, mode)) = pending_kf_interp {
            let _ = app.run("animation.keyframe.interp", json!({ "track": tid, "keyframe": kid, "interp": mode.as_str() }));
        }
        if let Some((tid, kf)) = pending_kf_copy {
            app.animation.clipboard = Some(KeyframeClipboard { track_id: tid, keyframe: kf });
        }
        if let Some((dst_tid, at_t)) = pending_kf_paste
            && let Some(cb) = app.animation.clipboard.clone()
        {
            let _ = app.run(
                "animation.keyframe.copy_paste",
                json!({ "source_track": cb.track_id, "keyframe": cb.keyframe.id, "target_track": dst_tid, "time_secs": at_t }),
            );
        }
    });
}

fn show_track_sidebar(app: &mut SolveApp, ui: &mut egui::Ui, left_col: Rect, seq: &tanit_engine::doc::animation::AnimationSequence, scroll_y: f32) {
    let t = Tokens::get();
    let head = Rect::from_min_size(left_col.min, vec2(left_col.width(), RULER_H));
    ui.painter().rect_filled(head, 0.0, t.panel_header);
    ui.painter().hline(head.x_range(), head.bottom(), Stroke::new(1.0, t.border));
    ui.painter().text(pos2(head.left() + 10.0, head.center().y), egui::Align2::LEFT_CENTER, format!("TRACKS ({})", seq.tracks.len()), egui::FontId::proportional(9.5), t.text_dim);

    let add_r = Rect::from_min_size(pos2(head.right() - 26.0, head.top() + 3.0), vec2(20.0, 18.0));
    let add_resp = ui.allocate_rect(add_r, Sense::click());
    if add_resp.hovered() {
        ui.painter().rect_filled(add_r, 4.0, t.hover);
    }
    ui.painter().text(add_r.center(), egui::Align2::CENTER_CENTER, "+", egui::FontId::proportional(14.0), t.text);
    let _ = add_resp.clone().backing_on_hover_text("Add track");
    if add_resp.clicked() {
        let target = app
            .session
            .doc
            .occurrences
            .first()
            .map(|o| json!({ "kind": "occurrence", "id": o.id }))
            .unwrap_or_else(|| json!({ "kind": "assembly" }));
        if let Ok(v) = app.run("animation.track.add", json!({ "kind": "translation", "target": target })) {
            app.animation.selected_track = v.get("id").and_then(serde_json::Value::as_u64);
        }
    }

    let list_clip = Rect::from_min_max(pos2(left_col.left(), head.bottom()), left_col.max);
    let painter = ui.painter().with_clip_rect(list_clip);
    let colors = [t.form_success, t.warning, t.accent, t.error, t.text_dim, t.accent];
    let mut toggle: Option<(u64, &str, bool)> = None;
    let mut del: Option<u64> = None;

    for (i, tr) in seq.tracks.iter().enumerate() {
        let y0 = head.bottom() + i as f32 * ROW_H - scroll_y;
        if y0 + ROW_H < head.bottom() || y0 > left_col.bottom() {
            continue;
        }
        let row_r = Rect::from_min_size(pos2(left_col.left(), y0), vec2(left_col.width(), ROW_H));
        let is_sel = app.animation.selected_track == Some(tr.id);
        if is_sel {
            painter.rect_filled(row_r, 0.0, t.warning.gamma_multiply(0.14));
        }
        painter.hline(row_r.x_range(), row_r.bottom(), Stroke::new(1.0, t.border.gamma_multiply(0.55)));

        let click_r = Rect::from_min_max(row_r.min, pos2(row_r.right() - 56.0, row_r.bottom()));
        let resp = ui.allocate_rect(click_r, Sense::click());
        let dot_col = colors[(tr.color_index as usize) % colors.len()];
        painter.circle_filled(pos2(row_r.left() + 11.0, row_r.center().y), 3.5, dot_col);
        painter.text(pos2(row_r.left() + 20.0, row_r.center().y), egui::Align2::LEFT_CENTER, tr.kind.badge(), egui::FontId::monospace(8.5), dot_col);
        painter.text(
            pos2(row_r.left() + 44.0, row_r.center().y),
            egui::Align2::LEFT_CENTER,
            &tr.name,
            egui::FontId::proportional(t.font_small),
            if is_sel { t.warning } else if tr.muted { t.text_dim } else { t.text },
        );
        if resp.clicked() {
            app.animation.selected_track = Some(tr.id);
            if let Some(pid) = tr.camera_path_id {
                app.animation.selected_camera_path = Some(pid);
            }
        }

        let mut bx = row_r.right() - 54.0;
        let ibtn = |ui: &mut egui::Ui, x: &mut f32, lbl: &str, tip: &str, lit: bool| -> bool {
            let r = Rect::from_min_size(pos2(*x, row_r.center().y - 8.0), vec2(16.0, 16.0));
            let br = ui.allocate_rect(r, Sense::click());
            if br.hovered() || lit {
                painter.rect_filled(r, 3.0, if lit { t.warning.gamma_multiply(0.2) } else { t.hover });
            }
            painter.text(r.center(), egui::Align2::CENTER_CENTER, lbl, egui::FontId::monospace(9.5), if lit { t.warning } else { t.text_dim });
            let _ = br.clone().backing_on_hover_text(tip);
            *x += 17.5;
            br.clicked()
        };
        if ibtn(ui, &mut bx, if tr.visible { "●" } else { "○" }, "Toggle visibility", !tr.visible) {
            toggle = Some((tr.id, "visible", !tr.visible));
        }
        if ibtn(ui, &mut bx, if tr.locked { "L" } else { "U" }, "Toggle lock", tr.locked) {
            toggle = Some((tr.id, "locked", !tr.locked));
        }
        if ibtn(ui, &mut bx, "×", "Delete track", false) {
            del = Some(tr.id);
        }
    }

    if let Some((tid, k, v)) = toggle {
        let _ = app.run("animation.track.update", json!({ "track": tid, k: v }));
    }
    if let Some(tid) = del {
        let _ = app.run("animation.track.delete", json!({ "track": tid }));
        sync_selection(app);
    }
}

fn show_transport_bar(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect) {
    let t = Tokens::get();
    let Some(seq) = app.session.doc.animations.active_sequence().cloned() else { return };
    let duration = seq.duration_secs.max(0.1);
    let fps = seq.fps.max(1.0);
    let total_frames = seq.total_frames();
    let cur_frame = ((app.animation.current_time_secs * fps).round() as usize).min(total_frames.saturating_sub(1));

    let mut x = rect.left() + 10.0;
    let cy = rect.center().y;

    let tbtn = |ui: &mut egui::Ui, x: &mut f32, lbl: &str, w: f32, tip: &str, active: bool| -> bool {
        let r = Rect::from_min_size(pos2(*x, cy - 12.0), vec2(w, 24.0));
        let resp = ui.allocate_rect(r, Sense::click());
        let fill = if active { t.accent.gamma_multiply(0.18) } else if resp.hovered() { t.hover } else { Color32::TRANSPARENT };
        let border = if active { Stroke::new(1.0, t.accent.gamma_multiply(0.5)) } else { Stroke::NONE };
        ui.painter().rect(r, 6.0, fill, border, egui::StrokeKind::Inside);
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, lbl, egui::FontId::proportional(t.font_small), if active { t.accent } else { t.text_dim });
        let _ = resp.clone().backing_on_hover_text(tip);
        *x += w + 3.0;
        resp.clicked()
    };

    if tbtn(ui, &mut x, "|<", 24.0, "Jump to start", false) {
        app.animation.playing = false;
        app.animation.current_time_secs = 0.0;
    }
    if tbtn(ui, &mut x, "<", 22.0, "Previous frame", false) {
        app.animation.playing = false;
        app.animation.current_time_secs = (app.animation.current_time_secs - 1.0 / fps).max(0.0);
    }

    let play_r = Rect::from_center_size(pos2(x + 14.0, cy), vec2(26.0, 26.0));
    let play_resp = ui.allocate_rect(play_r, Sense::click());
    ui.painter().circle_filled(play_r.center(), 13.0, t.accent);
    ui.painter().text(
        play_r.center() + vec2(if app.animation.playing { 0.0 } else { 1.0 }, 0.0),
        egui::Align2::CENTER_CENTER,
        if app.animation.playing { "❚❚" } else { "▶" },
        egui::FontId::proportional(10.0),
        t.on_accent,
    );
    let _ = play_resp.clone().backing_on_hover_text("Play / Pause");
    if play_resp.clicked() {
        app.animation.playing = !app.animation.playing;
    }
    x += 32.0;

    if tbtn(ui, &mut x, ">", 22.0, "Next frame", false) {
        app.animation.playing = false;
        app.animation.current_time_secs = (app.animation.current_time_secs + 1.0 / fps).min(duration);
    }
    if tbtn(ui, &mut x, ">|", 24.0, "Jump to end", false) {
        app.animation.playing = false;
        app.animation.current_time_secs = duration;
    }

    let tc_r = Rect::from_min_size(pos2(x + 6.0, cy - 11.0), vec2(126.0, 22.0));
    ui.painter().rect(tc_r, 6.0, t.panel, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    ui.painter().text(tc_r.center(), egui::Align2::CENTER_CENTER, format!("{} / {}", format_timecode(app.animation.current_time_secs), format_timecode(duration)), egui::FontId::monospace(10.0), t.text);
    x += 138.0;

    let fr_r = Rect::from_min_size(pos2(x, cy - 11.0), vec2(66.0, 22.0));
    ui.painter().rect(fr_r, 6.0, t.panel, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    ui.painter().text(fr_r.center(), egui::Align2::CENTER_CENTER, format!("f{cur_frame}/{total_frames}"), egui::FontId::monospace(9.5), t.text_dim);
    x += 72.0;

    if tbtn(ui, &mut x, "Loop", 40.0, "Toggle loop playback", seq.looping) {
        let _ = app.run("animation.sequence.update", json!({ "sequence": seq.id, "looping": !seq.looping }));
    }
    if tbtn(ui, &mut x, "Cam", 36.0, "Follow camera track during playback", app.animation.drive_camera) {
        app.animation.drive_camera = !app.animation.drive_camera;
    }
    if tbtn(ui, &mut x, "+M", 28.0, "Add marker at playhead", false) {
        let label = format!("M{}", seq.markers.len() + 1);
        let _ = app.run("animation.marker.add", json!({ "time_secs": app.animation.current_time_secs, "label": label }));
    }

    let seqs: Vec<(u64, String)> = app.session.doc.animations.sequences.iter().map(|s| (s.id, s.name.clone())).collect();
    let right_rect = Rect::from_min_max(pos2(x + 8.0, rect.top() + 5.0), pos2(rect.right() - 10.0, rect.bottom() - 5.0));
    if right_rect.width() > 60.0 {
        ui.scope_builder(egui::UiBuilder::new().id_salt("anim_transport_right").max_rect(right_rect), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut dur_v = seq.duration_secs;
                if ui.add(egui::DragValue::new(&mut dur_v).speed(0.1).range(0.5..=3600.0).suffix(" s")).changed() {
                    let _ = app.run("animation.sequence.update", json!({ "sequence": seq.id, "duration_secs": dur_v }));
                }
                let mut fps_v = seq.fps;
                if ui.add(egui::DragValue::new(&mut fps_v).speed(1.0).range(1.0..=120.0).suffix(" fps")).changed() {
                    let _ = app.run("animation.sequence.update", json!({ "sequence": seq.id, "fps": fps_v }));
                }
                if ui.small_button("+").clicked() {
                    app.animation.timeline_zoom = (app.animation.timeline_zoom * 1.25).min(16.0);
                }
                let (zr, zresp) = ui.allocate_exact_size(vec2(64.0, 16.0), Sense::click_and_drag());
                let frac = ((app.animation.timeline_zoom - 0.5) / 15.5).clamp(0.0, 1.0);
                ui.painter().hline(zr.x_range(), zr.center().y, Stroke::new(3.0, t.border));
                let kx = zr.left() + frac * zr.width();
                ui.painter().hline(zr.left()..=kx, zr.center().y, Stroke::new(3.0, t.accent));
                ui.painter().circle(pos2(kx, zr.center().y), 5.0, t.accent, Stroke::new(1.5, t.panel));
                if (zresp.clicked() || zresp.dragged()) && let Some(pos) = zresp.interact_pointer_pos() {
                    let nf = ((pos.x - zr.left()) / zr.width()).clamp(0.0, 1.0);
                    app.animation.timeline_zoom = 0.5 + nf * 15.5;
                }
                if ui.small_button("−").clicked() {
                    app.animation.timeline_zoom = (app.animation.timeline_zoom / 1.25).max(0.5);
                }
                egui::ComboBox::from_id_salt("anim_seq_selector")
                    .selected_text(&seq.name)
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        for (id, name) in &seqs {
                            if ui.selectable_label(*id == seq.id, name).clicked() {
                                let _ = app.run("animation.sequence.select", json!({ "sequence": id }));
                                app.animation.current_time_secs = 0.0;
                                sync_selection(app);
                            }
                        }
                    });
            });
        });
    }
}

fn choose_ruler_step(px_per_sec: f32) -> f64 {
    let target = 78.0 / px_per_sec.max(1.0);
    for step in [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0] {
        if step >= target as f64 {
            return step;
        }
    }
    60.0
}
