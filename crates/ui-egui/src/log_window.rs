//! Log (#3810): recent log output, kept so it can be read and copied.
//! Help › Log… and a click on the status bar log button open the window; the
//! control channel reads them as `ui.log`.

use egui::{Color32, RichText, Vec2};
use serde_json::{Value, json};

use crate::SolveApp;
use crate::ui_kit::BackingTooltipExt;
use tanit_theme::Tokens;

/// Amber warning colour readable on both light and dark themes (`#BF8700`).
const WARN_COLOR: Color32 = Color32::from_rgb(0xBF, 0x87, 0x00);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogLevelFilter {
    #[default]
    All,
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevelFilter {
    pub fn name(&self) -> &'static str {
        match self {
            LogLevelFilter::All => "All",
            LogLevelFilter::Trace => "Trace",
            LogLevelFilter::Debug => "Debug",
            LogLevelFilter::Info => "Info",
            LogLevelFilter::Warn => "Warn",
            LogLevelFilter::Error => "Error",
        }
    }

    pub fn matches(&self, level_str: &str) -> bool {
        let l = level_str.to_lowercase();
        match self {
            LogLevelFilter::All => true,
            LogLevelFilter::Trace => l == "trace",
            LogLevelFilter::Debug => l == "debug" || l == "trace",
            LogLevelFilter::Info => l == "info" || l == "debug" || l == "trace",
            LogLevelFilter::Warn => l == "warn" || l == "info" || l == "debug" || l == "trace",
            LogLevelFilter::Error => l == "error",
        }
    }
}

pub struct LogWindow {
    pub open: bool,
    pub paused: bool,
    pub auto_scroll: bool,
    pub search_query: String,
    pub level_filter: LogLevelFilter,
    pub paused_buffer: Vec<crate::log_file::LogEntry>,
    pub displayed_entries: Vec<crate::log_file::LogEntry>,
    pub extra_width: f32,
}

impl Default for LogWindow {
    fn default() -> Self {
        Self {
            open: false,
            paused: false,
            auto_scroll: true,
            search_query: String::new(),
            level_filter: LogLevelFilter::All,
            paused_buffer: Vec::new(),
            displayed_entries: Vec::new(),
            extra_width: 0.0,
        }
    }
}

impl LogWindow {
    pub fn sync_logs(&mut self) {
        let memory = crate::log_file::get_memory_logs();
        if self.paused {
            let current_len = self.displayed_entries.len() + self.paused_buffer.len();
            if memory.len() > current_len {
                let new_items = memory.iter().skip(current_len).cloned();
                self.paused_buffer.extend(new_items);
            }
        } else {
            if !self.paused_buffer.is_empty() {
                self.displayed_entries.append(&mut self.paused_buffer);
            }
            if memory.is_empty() {
                let disk_lines = crate::log_file::tail(1000, 200_000);
                self.displayed_entries = disk_lines
                    .into_iter()
                    .map(|l| crate::log_file::LogEntry { timestamp: String::new(), level: "info".to_string(), target: String::new(), message: l })
                    .collect();
            } else {
                self.displayed_entries = memory;
            }
        }
    }

    pub fn lines(&self, app: &SolveApp) -> Vec<String> {
        let memory = crate::log_file::get_memory_logs();
        let lines: Vec<String> = if memory.is_empty() {
            crate::log_file::tail(500, 200_000)
        } else {
            memory.iter().map(|e| format!("{} [{} {}] {}", e.timestamp, e.level, e.target, e.message)).collect()
        };
        if lines.is_empty() { app.messages.iter().map(|m| format!("{}{}", if m.error { "error: " } else { "" }, m.text)).collect() } else { lines }
    }
}

pub fn control(app: &mut SolveApp, p: &Value) -> Value {
    if let Some(open) = p.get("open").and_then(Value::as_bool) {
        app.log_window.open = open;
    }
    if let Some(paused) = p.get("paused").and_then(Value::as_bool) {
        app.log_window.paused = paused;
    }
    let lines = app.log_window.lines(app);
    json!({ "log": lines, "open": app.log_window.open, "paused": app.log_window.paused })
}

fn icon_action_button(ui: &mut egui::Ui, id: &str, icon: &str, tooltip: &str, enabled: bool, t: &Tokens) -> egui::Response {
    let size = Vec2::splat(t.control_height);
    let (rect, response) = ui.allocate_exact_size(size, if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    if enabled && response.hovered() {
        ui.painter().rect_filled(rect, t.radius_sm, t.hover);
    }
    if enabled && response.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, t.radius_sm, t.nav_press);
    }
    let icon_rect = rect.shrink(t.space_4);
    crate::icons::paint_icon(ui.painter(), icon_rect, icon, if enabled { 1.0 } else { 0.45 });
    let response = if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tooltip));
    let _ = id;
    response.backing_on_hover_text(tooltip)
}

fn level_style(level: &str, t: &Tokens) -> (&'static str, Color32) {
    let l = level.to_lowercase();
    if l.contains("error") {
        ("ERROR", t.error)
    } else if l.contains("warn") {
        ("WARN ", WARN_COLOR)
    } else if l.contains("debug") {
        ("DEBUG", t.text_dim)
    } else if l.contains("trace") {
        ("TRACE", t.text_dim)
    } else {
        ("INFO ", t.text)
    }
}

fn short_timestamp(ts: &str) -> &str {
    // Show HH:MM:SS from ISO-8601 timestamps like 2026-12-26T09:30:27Z when possible.
    if let Some(t_pos) = ts.find('T') {
        let rest = &ts[t_pos + 1..];
        let trimmed = rest.trim_end_matches('Z');
        trimmed.split('.').next().unwrap_or(trimmed)
    } else {
        ts
    }
}

pub fn show(app: &mut SolveApp, ctx: &egui::Context) {
    if !app.log_window.open {
        return;
    }
    app.log_window.sync_logs();
    let t = Tokens::get();

    let base_cards = 2.25;
    let card_w = t.form_card_width.max(1.0);
    let max_extra = ((ctx.content_rect().width() - 48.0) - base_cards * card_w).max(0.0);
    app.log_window.extra_width = app.log_window.extra_width.clamp(-card_w * 0.5, max_extra);
    let cards = ((base_cards * card_w + app.log_window.extra_width) / card_w).clamp(1.5, 16.0);

    let (closed, _) = crate::ui_kit::Window::new(egui::Id::unique("sc_log"), "log", tr!("log.title"))
        .cards(cards)
        .fields()
        .actions("", "", None)
        .show(ctx, true, |ui| {
            let total_entries = app.log_window.displayed_entries.len();
            let query = app.log_window.search_query.to_lowercase();
            let filtered_indices: Vec<usize> = app
                .log_window
                .displayed_entries
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    if !app.log_window.level_filter.matches(&e.level) {
                        return false;
                    }
                    if !query.is_empty() {
                        let combined = format!("{} {} {} {}", e.timestamp, e.level, e.target, e.message).to_lowercase();
                        if !combined.contains(&query) {
                            return false;
                        }
                    }
                    true
                })
                .map(|(i, _)| i)
                .collect();

            let lines_to_copy: Vec<String> = filtered_indices
                .iter()
                .filter_map(|&i| app.log_window.displayed_entries.get(i))
                .map(|e| format!("{} [{} {}] {}", e.timestamp, e.level, e.target, e.message))
                .collect();

            // Row 1: Organized icon & action toolbar
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = t.space_4;

                let (pause_icon, pause_tip) = if app.log_window.paused { ("play", "Resume logging") } else { ("pause", "Pause logging") };
                if icon_action_button(ui, "log_pause_toggle", pause_icon, pause_tip, true, &t).clicked() {
                    app.log_window.paused = !app.log_window.paused;
                    if !app.log_window.paused && !app.log_window.paused_buffer.is_empty() {
                        app.log_window.displayed_entries.append(&mut app.log_window.paused_buffer);
                    }
                }

                let copy_resp = icon_action_button(ui, "log_copy_all", "copy", tr!("log.copy_all"), !lines_to_copy.is_empty(), &t);
                crate::scenario::publish_handle("log:copy", copy_resp.rect.center());
                if copy_resp.clicked() && !lines_to_copy.is_empty() {
                    ctx.copy_text(lines_to_copy.join("\n"));
                    app.set_status("Copied log entries to clipboard.", false);
                }

                ui.separator();

                ui.checkbox(&mut app.log_window.auto_scroll, "Auto-scroll");

                ui.separator();

                if ui.button("Refresh").backing_on_hover_text("Reload log entries").clicked() {
                    app.log_window.sync_logs();
                }

                if ui.button("Clear").backing_on_hover_text("Clear visible log view").clicked() {
                    app.log_window.displayed_entries.clear();
                    app.log_window.paused_buffer.clear();
                    crate::log_file::clear_memory_logs();
                }

                if ui.button("Export…").backing_on_hover_text("Copy log entries for export").clicked() {
                    let text = lines_to_copy.join("\n");
                    ctx.copy_text(text);
                    app.set_status("Log copied to clipboard for export.", false);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let count_text = if filtered_indices.len() == total_entries {
                        format!("{total_entries} entries")
                    } else {
                        format!("{} / {total_entries}", filtered_indices.len())
                    };
                    ui.label(RichText::new(count_text).small().color(t.text_dim));
                    if app.log_window.paused {
                        let buffered = app.log_window.paused_buffer.len();
                        let paused_badge = if buffered > 0 { format!("Paused (+{buffered})") } else { "Paused".to_owned() };
                        ui.label(RichText::new(paused_badge).small().color(WARN_COLOR).strong());
                    }
                });
            });

            ui.add_space(t.space_4);

            // Row 2: Search & level filter bar
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = t.space_6;
                ui.label(RichText::new("Search").color(t.text_dim));
                let search_width = (ui.available_width() - 160.0).max(120.0);
                ui.add(
                    egui::TextEdit::singleline(&mut app.log_window.search_query)
                        .hint_text("Filter timestamp, target, or message…")
                        .desired_width(search_width),
                );
                if !app.log_window.search_query.is_empty() && ui.small_button("×").backing_on_hover_text("Clear search").clicked() {
                    app.log_window.search_query.clear();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("log_level_filter").width(84.0).selected_text(app.log_window.level_filter.name()).show_ui(
                        ui,
                        |ui| {
                            for filter in [
                                LogLevelFilter::All,
                                LogLevelFilter::Trace,
                                LogLevelFilter::Debug,
                                LogLevelFilter::Info,
                                LogLevelFilter::Warn,
                                LogLevelFilter::Error,
                            ] {
                                ui.selectable_value(&mut app.log_window.level_filter, filter, filter.name());
                            }
                        },
                    );
                    ui.label(RichText::new("Level").color(t.text_dim));
                });
            });

            ui.add_space(t.space_4);
            ui.separator();

            if app.log_window.displayed_entries.is_empty() {
                ui.add_space(t.space_12);
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new(tr!("log.none")).color(t.text_dim));
                });
                return;
            }

            if filtered_indices.is_empty() {
                ui.add_space(t.space_12);
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new("No matching log entries.").color(t.text_dim));
                });
                return;
            }

            let height = (ui.available_height() - 16.0).max(200.0);
            egui::ScrollArea::vertical()
                .id_salt("log_entries_scroll")
                .max_height(height)
                .auto_shrink([false, false])
                .stick_to_bottom(app.log_window.auto_scroll)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for (row_idx, &entry_idx) in filtered_indices.iter().enumerate() {
                        let Some(entry) = app.log_window.displayed_entries.get(entry_idx) else {
                            continue;
                        };
                        let (level_tag, level_color) = level_style(&entry.level, &t);
                        let is_warn = entry.level.eq_ignore_ascii_case("warn") || entry.level.to_lowercase().contains("warn");
                        let is_error = entry.level.eq_ignore_ascii_case("error") || entry.level.to_lowercase().contains("error");

                        let row_bg = if is_error {
                            t.error.linear_multiply(0.08)
                        } else if is_warn {
                            WARN_COLOR.linear_multiply(0.10)
                        } else if row_idx % 2 == 1 {
                            t.text.linear_multiply(0.03)
                        } else {
                            Color32::TRANSPARENT
                        };

                        egui::Frame::NONE.fill(row_bg).corner_radius(t.radius_sm).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                if !entry.timestamp.is_empty() {
                                    let ts = short_timestamp(&entry.timestamp);
                                    ui.add(egui::Label::new(RichText::new(ts).monospace().small().color(t.text_dim)));
                                }

                                let badge_bg = level_color.linear_multiply(0.14);
                                egui::Frame::NONE.fill(badge_bg).corner_radius(3.0).inner_margin(egui::Margin::symmetric(4, 0)).show(ui, |ui| {
                                    ui.label(RichText::new(level_tag).monospace().small().strong().color(level_color));
                                });

                                let msg_color = if is_error || is_warn { level_color } else { t.text };
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    if !entry.target.is_empty() {
                                        ui.add(egui::Label::new(RichText::new(&entry.target).monospace().small().color(t.text_dim)).selectable(true));
                                    }
                                    ui.add(egui::Label::new(RichText::new(&entry.message).color(msg_color)).wrap().selectable(true));
                                });
                            });
                        });
                    }
                });

            // Subtle bottom-right resize grip to widen/narrow the log window.
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (grip_rect, grip_resp) = ui.allocate_exact_size(Vec2::new(18.0, 12.0), egui::Sense::drag());
                    let grip_color = if grip_resp.hovered() || grip_resp.dragged() { t.text } else { t.text_dim };
                    let p = ui.painter();
                    for offset in [0.0, 4.0, 8.0] {
                        p.line_segment(
                            [
                                egui::pos2(grip_rect.right() - 2.0 - offset, grip_rect.bottom() - 1.0),
                                egui::pos2(grip_rect.right() - 1.0, grip_rect.bottom() - 2.0 - offset),
                            ],
                            egui::Stroke::new(1.2, grip_color),
                        );
                    }
                    if grip_resp.dragged() {
                        app.log_window.extra_width += grip_resp.drag_delta().x;
                    }
                    grip_resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal).backing_on_hover_text("Drag to resize width");
                });
            });
        });
    if closed {
        app.log_window.open = false;
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn log_window_opens_and_copies() {
        use serde_json::json;
        let mut h = crate::scenario::Harness::new();
        h.app.home.open = false;
        h.app.set_status("Test status message", false);
        h.frames(2);
        let log_btn = crate::scenario::handle_at("status:log").expect("status:log button should be present");
        h.call("ui.click", json!({"x": log_btn.x, "y": log_btn.y}));
        h.frames(2);
        assert!(h.app.log_window.open, "a click on the log status button opens the log window");
        assert!(crate::scenario::handle_at("log:copy").is_some());
        let out = h.call("ui.log", json!({}));
        let logs: Vec<&str> = out["result"]["log"].as_array().into_iter().flatten().filter_map(|m| m.as_str()).collect();
        assert!(!logs.is_empty(), "{out}");
        let out = h.call("ui.log", json!({"open": false}));
        assert_eq!(out["result"]["open"].as_bool(), Some(false));
    }
}
