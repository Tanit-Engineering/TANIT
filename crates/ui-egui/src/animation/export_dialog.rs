//! Animation video export dialog (`ui_kit::Window`): MP4 (H.264), WebM (VP9), PNG Sequence,
//! Animated GIF, and APNG with resolution/FPS presets, quality, background customization,
//! progress bar, ETA remaining, and Cancel support.

use std::sync::atomic::Ordering;

use tanit_engine::doc::animation::{ExportBackground, ExportFormat, ExportSettings};
use tanit_engine::animation_export::{ExportRequest, ffmpeg_available};

use super::start_export_job;
use crate::SolveApp;

pub struct ExportDialogState {
    pub open: bool,
    pub output_path: String,
    pub settings: ExportSettings,
    pub start_frame: usize,
    pub end_frame: usize,
    pub ffmpeg_ok: Option<bool>,
}

impl Default for ExportDialogState {
    fn default() -> Self {
        Self {
            open: false,
            output_path: "animation.mp4".to_string(),
            settings: ExportSettings::default(),
            start_frame: 0,
            end_frame: 150,
            ffmpeg_ok: None,
        }
    }
}

pub fn show(app: &mut SolveApp, ctx: &egui::Context) {
    if !app.animation.export_dialog.open {
        return;
    }
    if app.animation.export_dialog.ffmpeg_ok.is_none() {
        app.animation.export_dialog.ffmpeg_ok = Some(ffmpeg_available());
    }
    let ffmpeg_ok = app.animation.export_dialog.ffmpeg_ok.unwrap_or(false);
    let total_seq_frames = app.session.doc.animations.active_sequence().map(|s| s.total_frames()).unwrap_or(150);

    let mut close_clicked = false;
    let mut start_clicked = false;
    let running_progress = app.animation.export_progress.clone();

    let closed = crate::ui_kit::Window::new(egui::Id::unique("sc_anim_export_dialog"), "export", "Export Animation Video")
        .show_body(ctx, |ui| {
            ui.set_min_width(420.0);

            if let Some(ref prog) = running_progress {
                let cur = prog.current_frame.load(Ordering::Relaxed);
                let tot = prog.total_frames.load(Ordering::Relaxed).max(1);
                let frac = prog.fraction();
                ui.strong("Rendering & Encoding...");
                ui.add(egui::ProgressBar::new(frac).show_percentage().text(format!("Frame {cur} / {tot}")));
                if let Some(eta) = prog.eta_secs() {
                    ui.label(format!("Estimated remaining: {:.1} s", eta));
                }
                if ui.button("Cancel Export").clicked() {
                    prog.cancel();
                }
                return;
            }

            let d = &mut app.animation.export_dialog;

            // Format selection.
            ui.horizontal(|ui| {
                ui.label("Format:");
                egui::ComboBox::from_id_salt("anim_exp_fmt")
                    .selected_text(d.settings.format.label())
                    .show_ui(ui, |ui| {
                        for fmt in [
                            ExportFormat::Mp4,
                            ExportFormat::Webm,
                            ExportFormat::PngSequence,
                            ExportFormat::Gif,
                            ExportFormat::Apng,
                        ] {
                            if ui.selectable_label(d.settings.format == fmt, fmt.label()).clicked() {
                                d.settings.format = fmt;
                                let stem = d.output_path.rsplit_once('.').map(|(s, _)| s).unwrap_or(&d.output_path);
                                d.output_path = match fmt {
                                    ExportFormat::PngSequence => stem.to_string(),
                                    _ => format!("{stem}.{}", fmt.extension()),
                                };
                            }
                        }
                    });
            });
            if matches!(d.settings.format, ExportFormat::Mp4 | ExportFormat::Webm) {
                if ffmpeg_ok {
                    ui.small("FFmpeg detected — native H.264 / VP9 encoding ready.");
                } else {
                    ui.colored_label(tanit_theme::Tokens::get().error, "FFmpeg not found on PATH — install FFmpeg or use PNG Sequence / GIF / APNG.");
                }
            }

            ui.separator();

            // Resolution presets.
            ui.horizontal(|ui| {
                ui.label("Resolution:");
                for (lbl, w, h) in [("720p", 1280, 720), ("1080p", 1920, 1080), ("1440p", 2560, 1440), ("4K", 3840, 2160)] {
                    if ui.selectable_label(d.settings.width == w && d.settings.height == h, lbl).clicked() {
                        d.settings.width = w;
                        d.settings.height = h;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut d.settings.width).range(16..=4096).prefix("W "));
                ui.add(egui::DragValue::new(&mut d.settings.height).range(16..=4096).prefix("H "));
            });

            // FPS presets.
            ui.horizontal(|ui| {
                ui.label("Frame Rate:");
                for fps in [24.0, 25.0, 30.0, 50.0, 60.0] {
                    if ui.selectable_label((d.settings.fps - fps).abs() < 0.1, format!("{}", fps as u32)).clicked() {
                        d.settings.fps = fps;
                    }
                }
                ui.add(egui::DragValue::new(&mut d.settings.fps).range(1.0..=120.0).suffix(" fps"));
            });

            // Frame range.
            ui.horizontal(|ui| {
                ui.label("Frames:");
                ui.add(egui::DragValue::new(&mut d.start_frame).range(0..=total_seq_frames.saturating_sub(1)).prefix("Start "));
                ui.add(egui::DragValue::new(&mut d.end_frame).range(d.start_frame..=total_seq_frames.saturating_sub(1)).prefix("End "));
            });

            // Quality / Bitrate.
            ui.add(egui::Slider::new(&mut d.settings.quality, 10..=100).text("Quality"));
            ui.add(egui::Slider::new(&mut d.settings.bitrate_kbps, 500..=50_000).text("Bitrate (kbps)"));

            // Background.
            ui.horizontal(|ui| {
                ui.label("Background:");
                let bg = &mut d.settings.background;
                if ui.selectable_label(*bg == ExportBackground::Light, "Light").clicked() {
                    *bg = ExportBackground::Light;
                }
                if ui.selectable_label(*bg == ExportBackground::Dark, "Dark").clicked() {
                    *bg = ExportBackground::Dark;
                }
                if matches!(d.settings.format, ExportFormat::PngSequence | ExportFormat::Apng | ExportFormat::Webm)
                    && ui.selectable_label(*bg == ExportBackground::Transparent, "Transparent").clicked()
                {
                    *bg = ExportBackground::Transparent;
                }
            });

            // Render quality toggles.
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut d.settings.final_quality, "Final Quality (AA)");
                ui.checkbox(&mut d.settings.show_edges, "Edges");
                ui.checkbox(&mut d.settings.show_shadows, "Shadows");
                ui.checkbox(&mut d.settings.show_grid, "Grid");
                ui.checkbox(&mut d.settings.show_axes, "Axes");
            });

            // Output path.
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Output:");
                ui.text_edit_singleline(&mut d.output_path);
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Export").clicked() {
                    start_clicked = true;
                }
                if ui.button("Close").clicked() {
                    close_clicked = true;
                }
            });
        });

    if closed || close_clicked {
        app.animation.export_dialog.open = false;
    }
    if start_clicked {
        let req = ExportRequest {
            output_path: app.animation.export_dialog.output_path.clone(),
            settings: app.animation.export_dialog.settings.clone(),
            start_frame: app.animation.export_dialog.start_frame,
            end_frame: app.animation.export_dialog.end_frame,
        };
        start_export_job(app, req);
    }
}
