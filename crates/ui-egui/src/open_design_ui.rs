//! Event-driven opening design dialog in egui conforming to the spec in `opening-design.html` and `TANIT-Loading-state.svg`.

use tanit_engine::open_design::{ItemInfo, Kind, OpenEvent};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DialogStatus {
    Running,
    Ready,
    Problems,
    Fatal,
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct ItemUiState {
    pub info: ItemInfo,
    pub state: ItemState,
    pub fraction: f32,
    pub error_msg: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemState {
    Pending,
    Running,
    Done,
    Failed,
    Skipped,
}

pub struct OpenDialogState {
    pub name: String,
    pub size: Option<u64>,
    pub status: DialogStatus,
    pub phase: usize, // 0: reading, 1: rebuilding, 2: preparing, 3: finished
    pub read_loaded: u64,
    pub read_total: u64,
    pub items: Vec<ItemUiState>,
    pub fatal_code: Option<String>,
    pub fatal_message: Option<String>,
    pub fatal_detail: Option<String>,
    pub fatal_retryable: bool,
    pub failed_count: u32,
    pub skipped_count: u32,
    pub close_timer: Option<std::time::Instant>,
    pub show_details: bool,
}

impl OpenDialogState {
    pub fn new(name: String, size: Option<u64>) -> Self {
        Self {
            name,
            size,
            status: DialogStatus::Running,
            phase: 0,
            read_loaded: 0,
            read_total: 0,
            items: vec![],
            fatal_code: None,
            fatal_message: None,
            fatal_detail: None,
            fatal_retryable: false,
            failed_count: 0,
            skipped_count: 0,
            close_timer: None,
            show_details: false,
        }
    }

    pub fn handle_event(&mut self, e: &OpenEvent) {
        match e {
            OpenEvent::Reading { loaded, total } => {
                self.phase = 0;
                self.read_loaded = *loaded;
                self.read_total = *total;
            }
            OpenEvent::Manifest { items } => {
                self.items =
                    items.iter().map(|it| ItemUiState { info: it.clone(), state: ItemState::Pending, fraction: 0.0, error_msg: None }).collect();
                self.phase = 1;
            }
            OpenEvent::ItemStarted { id } => {
                if let Some(it) = self.items.iter_mut().find(|i| i.info.id == *id) {
                    it.state = ItemState::Running;
                    it.fraction = 0.0;
                }
            }
            OpenEvent::ItemProgress { id, fraction } => {
                if let Some(it) = self.items.iter_mut().find(|i| i.info.id == *id) {
                    it.fraction = *fraction;
                }
            }
            OpenEvent::ItemDone { id } => {
                if let Some(it) = self.items.iter_mut().find(|i| i.info.id == *id) {
                    it.state = ItemState::Done;
                    it.fraction = 1.0;
                }
            }
            OpenEvent::ItemFailed { id, code, message } => {
                if let Some(it) = self.items.iter_mut().find(|i| i.info.id == *id) {
                    it.state = ItemState::Failed;
                    it.error_msg = Some(format!("{code}: {message}"));
                }
            }
            OpenEvent::ItemSkipped { id, reason } => {
                if let Some(it) = self.items.iter_mut().find(|i| i.info.id == *id) {
                    it.state = ItemState::Skipped;
                    it.error_msg = Some(reason.clone());
                }
            }
            OpenEvent::Preparing { .. } => {
                self.phase = 2;
            }
            OpenEvent::Finished { failed, skipped } => {
                self.phase = 3;
                self.failed_count = *failed;
                self.skipped_count = *skipped;
                if *failed > 0 || *skipped > 0 {
                    self.status = DialogStatus::Problems;
                } else {
                    self.status = DialogStatus::Ready;
                    self.close_timer = Some(std::time::Instant::now());
                }
            }
            OpenEvent::Fatal { code, message, detail, retryable } => {
                self.status = DialogStatus::Fatal;
                self.fatal_code = Some(code.clone());
                self.fatal_message = Some(message.clone());
                self.fatal_detail = detail.clone();
                self.fatal_retryable = *retryable;
            }
            OpenEvent::Cancelled => {
                self.status = DialogStatus::Cancelled;
            }
        }
    }

    pub fn overall_progress(&self) -> f32 {
        let cum = [0.0, 0.12, 0.88, 1.0];
        let p = self.phase;
        let frac = match p {
            0 => {
                if self.read_total > 0 {
                    self.read_loaded as f32 / self.read_total as f32
                } else {
                    0.0
                }
            }
            1 => {
                if self.items.is_empty() {
                    0.0
                } else {
                    let finished = self.items.iter().filter(|i| matches!(i.state, ItemState::Done | ItemState::Failed | ItemState::Skipped)).count();
                    let running_frac = self.items.iter().find(|i| i.state == ItemState::Running).map_or(0.0, |i| i.fraction);
                    (finished as f32 + running_frac) / self.items.len() as f32
                }
            }
            2 => 0.5,
            _ => 1.0,
        };
        (cum[p] + (if p < 3 { (cum[p + 1] - cum[p]) * frac } else { 0.0 })).clamp(0.0, 1.0)
    }
}

fn bytes_fmt(b: u64) -> String {
    if b < 1024 {
        format!("{b} B")
    } else if b < 1048576 {
        format!("{:.1} KB", b as f32 / 1024.0)
    } else {
        format!("{:.1} MB", b as f32 / 1048576.0)
    }
}

/// Render Tanit logo animation geometry matching `TANIT-Loading-state.svg`
fn render_tanit_loading_logo(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32, time: f32) {
    let scale = rect.width() / 128.0;
    let map = |x: f32, y: f32| egui::pos2(rect.left() + x * scale, rect.top() + y * scale);

    // 1. Base Triangle: m64 57 -40 55 h80 z
    let tri = vec![map(64.0, 57.0), map(24.0, 112.0), map(104.0, 112.0)];
    painter.add(egui::Shape::convex_polygon(tri, color, egui::Stroke::NONE));

    // 2. Circle at top: cx=64 + oscillating offset, cy=24, r=11
    let osc = (time * std::f32::consts::PI).sin();
    let cx = 64.0 + osc * 21.0;
    let circle_center = map(cx, 24.0);
    painter.circle_filled(circle_center, 11.0 * scale, color);

    // 3. Middle bar: M18 34h8l8 10h60l8-10h8L98 51H30z, rotated around (64, 54)
    let rot_angle = osc * 14.0 * (std::f32::consts::PI / 180.0);
    let pivot_x = 64.0;
    let pivot_y = 54.0;

    let bar_raw = [(18.0, 34.0), (26.0, 34.0), (34.0, 44.0), (94.0, 44.0), (102.0, 34.0), (110.0, 34.0), (98.0, 51.0), (30.0, 51.0)];

    let cos_a = rot_angle.cos();
    let sin_a = rot_angle.sin();

    let bar_rotated: Vec<egui::Pos2> = bar_raw
        .iter()
        .map(|&(x, y)| {
            let dx = x - pivot_x;
            let dy = y - pivot_y;
            let rx = pivot_x + dx * cos_a - dy * sin_a;
            let ry = pivot_y + dx * sin_a + dy * cos_a;
            map(rx, ry)
        })
        .collect();

    painter.add(egui::Shape::convex_polygon(bar_rotated, color, egui::Stroke::NONE));
}

pub enum DialogAction {
    None,
    Cancel,
    Retry,
    OpenAnyway,
    Close,
}

pub fn render_open_dialog(ctx: &egui::Context, state: &mut OpenDialogState, preview: Option<&crate::ui_kit::PreviewTextures>) -> DialogAction {
    let mut action = DialogAction::None;

    // Continuously request repaints while running for smooth 60fps animations & progress updates
    if state.status == DialogStatus::Running {
        ctx.request_repaint();
    }

    // Handle 320ms auto-close for Ready state
    if state.status == DialogStatus::Ready
        && let Some(t) = state.close_timer
    {
        if t.elapsed().as_millis() >= 320 {
            return DialogAction::Close;
        }
        ctx.request_repaint();
    }

    let title_text = match state.status {
        DialogStatus::Running => "Opening design",
        DialogStatus::Ready => "Design ready",
        DialogStatus::Problems => "Opened with problems",
        DialogStatus::Fatal => "Couldn't open design",
        DialogStatus::Cancelled => "Opening cancelled",
    };

    let card_id = egui::Id::unique("open_design_dialog_card");

    let _modal = tanit_ui_kit::Container::new(ctx, tanit_ui_kit::Surface::Window).modal(card_id).show(ctx, |ui| {
        let tokens = tanit_theme::Tokens::get();
        let is_dark = ui.visuals().dark_mode;

        let background_col = if is_dark { egui::Color32::from_rgb(13, 17, 23) } else { egui::Color32::from_rgb(255, 255, 255) };
        let border_col = if is_dark { egui::Color32::from_rgb(48, 54, 61) } else { egui::Color32::from_rgb(208, 215, 222) };
        let surface_col = if is_dark { egui::Color32::from_rgb(22, 27, 34) } else { egui::Color32::from_rgb(246, 248, 250) };
        let text_primary = if is_dark { egui::Color32::from_rgb(201, 209, 217) } else { egui::Color32::from_rgb(31, 35, 40) };
        let text_secondary = if is_dark { egui::Color32::from_rgb(139, 148, 158) } else { egui::Color32::from_rgb(101, 109, 118) };
        let text_muted = if is_dark { egui::Color32::from_rgb(139, 148, 158) } else { egui::Color32::from_rgb(140, 149, 159) };

        let accent_col = tokens.accent;
        let warning_col = tokens.warning;
        let error_col = tokens.error;

        let frame = egui::Frame::new().fill(background_col).stroke(egui::Stroke::new(1.0, border_col)).inner_margin(22.0).corner_radius(20.0);

        frame.show(ui, |ui| {
            ui.set_width(416.0);

            let time = ui.input(|i| i.time as f32);

            // Top Header Row (.od-h)
            ui.horizontal(|ui| {
                let header_color = match state.status {
                    DialogStatus::Running | DialogStatus::Ready => accent_col,
                    DialogStatus::Problems => warning_col,
                    DialogStatus::Fatal => error_col,
                    DialogStatus::Cancelled => text_secondary,
                };

                // 48x48 Rounded Icon Box (.od-i)
                let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                let icon_bg = egui::Color32::from_rgba_premultiplied(
                    (header_color.r() as f32 * 0.15) as u8,
                    (header_color.g() as f32 * 0.15) as u8,
                    (header_color.b() as f32 * 0.15) as u8,
                    (header_color.a() as f32 * 0.15) as u8,
                );
                ui.painter().rect_filled(icon_rect, 14.0, icon_bg);
                ui.painter().rect_stroke(
                    icon_rect,
                    14.0,
                    egui::Stroke::new(
                        1.0,
                        egui::Color32::from_rgba_premultiplied(
                            (header_color.r() as f32 * 0.35) as u8,
                            (header_color.g() as f32 * 0.35) as u8,
                            (header_color.b() as f32 * 0.35) as u8,
                            100,
                        ),
                    ),
                    egui::StrokeKind::Inside,
                );

                // Render TANIT Logo animation inside top-left icon box
                if matches!(state.status, DialogStatus::Running | DialogStatus::Ready) {
                    let inner_logo_rect = icon_rect.shrink(8.0);
                    render_tanit_loading_logo(ui.painter(), inner_logo_rect, header_color, time);
                } else {
                    let icon_str = match state.status {
                        DialogStatus::Problems => "⚠️",
                        DialogStatus::Fatal => "⛔",
                        _ => "📁",
                    };
                    ui.painter().text(icon_rect.center(), egui::Align2::CENTER_CENTER, icon_str, egui::FontId::proportional(22.0), header_color);
                }

                ui.add_space(8.0);

                // Title & Subtitle (.od-t)
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(title_text).strong().size(17.0).color(text_primary));
                    let sub = state.name.clone();
                    ui.label(egui::RichText::new(sub).size(12.5).color(text_secondary));
                });

                // Close Button X (.od-x)
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn = ui.add(egui::Button::new(egui::RichText::new("✕").size(14.0).color(text_secondary)).frame(false));
                    if btn.clicked() {
                        action = match state.status {
                            DialogStatus::Running => DialogAction::Cancel,
                            _ => DialogAction::Close,
                        };
                    }
                });
            });

            ui.add_space(12.0);

            // Badges/Pills Row (.od-g)
            ui.horizontal(|ui| {
                let models_cnt = if !state.items.is_empty() { state.items.iter().filter(|i| i.info.kind == Kind::Model).count() } else { 1 };
                let pill_label = if models_cnt == 1 { "1 Model".to_string() } else { format!("{models_cnt} Models") };

                let pill_bg = egui::Color32::from_rgba_premultiplied(
                    (accent_col.r() as f32 * 0.12) as u8,
                    (accent_col.g() as f32 * 0.12) as u8,
                    (accent_col.b() as f32 * 0.12) as u8,
                    30,
                );
                let pill_stroke = egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgba_premultiplied(
                        (accent_col.r() as f32 * 0.4) as u8,
                        (accent_col.g() as f32 * 0.4) as u8,
                        (accent_col.b() as f32 * 0.4) as u8,
                        100,
                    ),
                );

                let (rect1, _) = ui.allocate_exact_size(egui::vec2(68.0, 20.0), egui::Sense::hover());
                ui.painter().rect_filled(rect1, 99.0, pill_bg);
                ui.painter().rect_stroke(rect1, 99.0, pill_stroke, egui::StrokeKind::Inside);
                ui.painter().text(rect1.center(), egui::Align2::CENTER_CENTER, &pill_label, egui::FontId::proportional(11.5), accent_col);

                if let Some(sz) = state.size {
                    let sz_str = bytes_fmt(sz);
                    let (rect2, _) = ui.allocate_exact_size(egui::vec2(64.0, 20.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect2, 99.0, surface_col);
                    ui.painter().rect_stroke(rect2, 99.0, egui::Stroke::new(1.0, border_col), egui::StrokeKind::Inside);
                    ui.painter().text(rect2.center(), egui::Align2::CENTER_CENTER, &sz_str, egui::FontId::proportional(11.5), text_secondary);
                }
            });

            ui.add_space(14.0);

            // Steps Timeline (.od-s)
            let step_labels = ["Reading the file", "Rebuilding the contents", "Preparing the view"];
            for (k, step_name) in step_labels.iter().enumerate() {
                let is_done = state.phase > k;
                let is_act = state.phase == k && state.status == DialogStatus::Running;
                let is_fail = state.status == DialogStatus::Fatal && state.phase == k;

                ui.horizontal(|ui| {
                    // Circle Indicator (.od-d)
                    let (circle_rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                    let center = circle_rect.center();
                    if is_done {
                        ui.painter().circle_filled(center, 11.0, accent_col);
                        ui.painter().text(center, egui::Align2::CENTER_CENTER, "✓", egui::FontId::proportional(12.0), egui::Color32::WHITE);
                    } else if is_act {
                        ui.painter().circle_stroke(center, 10.0, egui::Stroke::new(1.5, border_col));
                        let angle = time * 6.0;
                        let start_angle = angle;
                        let end_angle = angle + std::f32::consts::TAU * 0.7;
                        let n_points = 20;
                        let points: Vec<egui::Pos2> = (0..=n_points)
                            .map(|i| {
                                let a = start_angle + (end_angle - start_angle) * (i as f32 / n_points as f32);
                                center + egui::vec2(a.cos() * 10.0, a.sin() * 10.0)
                            })
                            .collect();
                        ui.painter().add(egui::epaint::PathShape::line(points, egui::Stroke::new(2.5, accent_col)));
                    } else if is_fail {
                        ui.painter().circle_filled(center, 11.0, error_col);
                        ui.painter().text(center, egui::Align2::CENTER_CENTER, "✕", egui::FontId::proportional(12.0), egui::Color32::WHITE);
                    } else {
                        ui.painter().circle_stroke(center, 10.0, egui::Stroke::new(2.0, border_col));
                    }

                    ui.add_space(6.0);

                    let step_color = if is_done {
                        text_secondary
                    } else if is_act {
                        text_primary
                    } else {
                        text_muted
                    };
                    let txt = egui::RichText::new(*step_name).size(13.5).color(step_color);
                    let txt = if is_act { txt.strong() } else { txt };
                    ui.label(txt);

                    // Right details (e.g. 40.0 MB / 40.0 MB or 0 / 1)
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if k == 0 && (state.phase == 0 || is_done) && state.read_total > 0 {
                            let read_str = format!("{} / {}", bytes_fmt(state.read_loaded.max(state.read_total)), bytes_fmt(state.read_total));
                            ui.label(egui::RichText::new(read_str).size(12.0).color(text_muted));
                        } else if k == 1 {
                            let total_items = state.items.len().max(1);
                            let done_items = state.items.iter().filter(|i| i.state == ItemState::Done).count();
                            ui.label(egui::RichText::new(format!("{done_items} / {total_items}")).size(12.0).color(text_muted));
                        }
                    });
                });

                // Item Content Lanes under Step 2 (.od-lw -> .od-l)
                if k == 1 {
                    ui.add_space(4.0);
                    ui.indent("lane_box", |ui| {
                        let kinds = [Kind::Model, Kind::Pcb, Kind::Data, Kind::Sim];
                        for kind in kinds {
                            let lane_items: Vec<_> = state.items.iter().filter(|i| i.info.kind == kind).collect();
                            let lane_cnt = if !lane_items.is_empty() { lane_items.len() } else { 1 };
                            let done_cnt = lane_items.iter().filter(|i| i.state == ItemState::Done).count();
                            let running_item = lane_items.iter().find(|i| i.state == ItemState::Running);

                            let kind_title = match kind {
                                Kind::Model => "Models",
                                Kind::Pcb => "PCBs",
                                Kind::Data => "Data sheets",
                                Kind::Sim => "Sims",
                            };

                            let (lane_rect, _) = ui.allocate_exact_size(egui::vec2(340.0, 48.0), egui::Sense::hover());

                            let is_lane_act = running_item.is_some() || (kind == Kind::Model && state.phase == 1);
                            let is_lane_done = done_cnt == lane_cnt && state.phase > 1;

                            let lane_bg = if is_lane_act {
                                egui::Color32::from_rgba_premultiplied(
                                    (accent_col.r() as f32 * 0.08) as u8,
                                    (accent_col.g() as f32 * 0.08) as u8,
                                    (accent_col.b() as f32 * 0.08) as u8,
                                    25,
                                )
                            } else {
                                surface_col
                            };

                            let lane_border = if is_lane_act {
                                egui::Stroke::new(
                                    1.0,
                                    egui::Color32::from_rgba_premultiplied(
                                        (accent_col.r() as f32 * 0.45) as u8,
                                        (accent_col.g() as f32 * 0.45) as u8,
                                        (accent_col.b() as f32 * 0.45) as u8,
                                        120,
                                    ),
                                )
                            } else {
                                egui::Stroke::new(1.0, border_col)
                            };

                            ui.painter().rect_filled(lane_rect, 10.0, lane_bg);
                            ui.painter().rect_stroke(lane_rect, 10.0, lane_border, egui::StrokeKind::Inside);

                            // 30x30 Left Icon Box (.od-li) / Live Model Preview thumbnail
                            let icon_box_rect =
                                egui::Rect::from_min_size(egui::pos2(lane_rect.left() + 8.0, lane_rect.top() + 9.0), egui::vec2(30.0, 30.0));

                            if kind == Kind::Model
                                && let Some(prev) = preview
                            {
                                let preview_id = egui::Id::unique("lane_model_preview");
                                tanit_ui_kit::file_preview(ui, preview_id, icon_box_rect, Some(prev.art()), false, 1.0);
                            } else {
                                let icon_box_bg = egui::Color32::from_rgba_premultiplied(
                                    (accent_col.r() as f32 * 0.14) as u8,
                                    (accent_col.g() as f32 * 0.14) as u8,
                                    (accent_col.b() as f32 * 0.14) as u8,
                                    40,
                                );
                                ui.painter().rect_filled(icon_box_rect, 9.0, icon_box_bg);
                                ui.painter().text(
                                    icon_box_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    if is_lane_done { "✓" } else { "📦" },
                                    egui::FontId::proportional(14.0),
                                    accent_col,
                                );
                            }

                            // Text Title & Subtitle (.od-lt)
                            let title_pos = egui::pos2(lane_rect.left() + 46.0, lane_rect.top() + 8.0);
                            ui.painter().text(title_pos, egui::Align2::LEFT_TOP, kind_title, egui::FontId::proportional(13.0), text_primary);

                            let sub_text = if let Some(run) = running_item {
                                if let Some(err) = run.error_msg.as_deref() {
                                    err.to_string()
                                } else {
                                    format!("Rebuilding {} · features", run.info.name)
                                }
                            } else if is_lane_done {
                                format!("{lane_cnt} model ready")
                            } else {
                                "Queued".to_string()
                            };
                            let sub_pos = egui::pos2(lane_rect.left() + 46.0, lane_rect.top() + 26.0);
                            ui.painter().text(sub_pos, egui::Align2::LEFT_TOP, &sub_text, egui::FontId::proportional(11.5), text_muted);

                            // Right count (.od-lc)
                            let count_pos = egui::pos2(lane_rect.right() - 12.0, lane_rect.top() + 16.0);
                            ui.painter().text(
                                count_pos,
                                egui::Align2::RIGHT_TOP,
                                format!("{done_cnt} / {lane_cnt}"),
                                egui::FontId::proportional(12.0),
                                text_muted,
                            );

                            // Bottom progress bar line (.od-lp)
                            if is_lane_act {
                                let progress_frac = if lane_cnt > 0 {
                                    ((done_cnt as f32 + running_item.map_or(0.0, |i| i.fraction)) / lane_cnt as f32).clamp(0.05, 1.0)
                                } else {
                                    0.05
                                };
                                let lp_rect = egui::Rect::from_min_size(
                                    egui::pos2(lane_rect.left(), lane_rect.bottom() - 2.0),
                                    egui::vec2(lane_rect.width() * progress_frac, 2.0),
                                );
                                ui.painter().rect_filled(lp_rect, 0.0, accent_col);
                            }

                            if kind == Kind::Model {
                                break;
                            } // Default 1 lane
                        }
                    });
                    ui.add_space(4.0);
                }
            }

            ui.add_space(14.0);

            // Problem or Fatal Panels (.od-pr)
            if state.status == DialogStatus::Problems {
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} problem(s) encountered", state.failed_count + state.skipped_count))
                            .strong()
                            .color(warning_col),
                    );
                    ui.label(
                        egui::RichText::new("Everything else is ready. You can open the design now and fix this later.")
                            .size(12.5)
                            .color(text_secondary),
                    );
                });
            } else if state.status == DialogStatus::Fatal {
                ui.group(|ui| {
                    let msg = state.fatal_message.as_deref().unwrap_or("Failed to open design");
                    ui.label(egui::RichText::new(msg).strong().color(error_col));
                    if let Some(detail) = &state.fatal_detail {
                        ui.collapsing("Technical details", |ui| {
                            ui.code(detail);
                        });
                    }
                });
            }

            // Main Progress Bar (.od-p)
            let overall = state.overall_progress();
            let pct = (overall * 100.0) as u32;

            let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(370.0, 6.0), egui::Sense::hover());
            ui.painter().rect_filled(bar_rect, 99.0, surface_col);
            ui.painter().rect_stroke(bar_rect, 99.0, egui::Stroke::new(1.0, border_col), egui::StrokeKind::Inside);

            let fill_width = (bar_rect.width() * overall).max(4.0);
            let fill_rect = egui::Rect::from_min_size(bar_rect.min, egui::vec2(fill_width, 6.0));
            let bar_color = if state.status == DialogStatus::Fatal {
                error_col
            } else if state.status == DialogStatus::Problems {
                warning_col
            } else {
                accent_col
            };
            ui.painter().rect_filled(fill_rect, 99.0, bar_color);

            ui.add_space(14.0);

            // Footer Controls Row (.od-f)
            ui.horizontal(|ui| {
                let footer_text = if state.status == DialogStatus::Fatal {
                    format!("Stopped at {pct}%")
                } else if state.status == DialogStatus::Ready {
                    "Design ready".to_string()
                } else {
                    format!("{pct}%")
                };
                ui.label(egui::RichText::new(footer_text).size(13.0).strong().color(text_secondary));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match state.status {
                    DialogStatus::Running => {
                        let btn = ui.add(egui::Button::new(egui::RichText::new("Cancel").size(13.0).color(text_primary)).corner_radius(10.0));
                        if btn.clicked() {
                            action = DialogAction::Cancel;
                        }
                    }
                    DialogStatus::Problems => {
                        let btn_open = ui.add(
                            egui::Button::new(egui::RichText::new("Open anyway").strong().color(egui::Color32::WHITE))
                                .fill(accent_col)
                                .corner_radius(10.0),
                        );
                        if btn_open.clicked() {
                            action = DialogAction::OpenAnyway;
                        }
                        if ui.button("Retry failed").clicked() {
                            action = DialogAction::Retry;
                        }
                        if ui.button("Close").clicked() {
                            action = DialogAction::Close;
                        }
                    }
                    DialogStatus::Fatal => {
                        if state.fatal_retryable && ui.button("Try again").clicked() {
                            action = DialogAction::Retry;
                        }
                        if ui.button("Close").clicked() {
                            action = DialogAction::Close;
                        }
                    }
                    _ => {}
                });
            });
        });
    });

    // Keyboard Esc handling
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        action = match state.status {
            DialogStatus::Running => DialogAction::Cancel,
            _ => DialogAction::Close,
        };
    }

    action
}
