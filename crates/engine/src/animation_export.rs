//! Frame-by-frame animation rendering and video export backend.
//!
//! Reuses TANIT's installed headless renderer ([`crate::capture`]) and supports:
//! - MP4 (H.264) via FFmpeg rawvideo stdin pipe
//! - WebM (VP9) via FFmpeg rawvideo stdin pipe
//! - PNG image sequence (supports transparent background)
//! - Animated GIF (existing two-pass palette encoder in `tanit_render::gif`)
//! - Animated PNG / APNG (existing encoder in `tanit_render::apng`, supports transparency)

#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tanit_doc::animation::{AnimationSequence, ExportBackground, ExportFormat, ExportSettings};
use tanit_viewport::{Camera, Rgb};

use crate::animation::{evaluate_sequence, refresh_camera_paths};
use crate::capture::{self, Renderer, SequenceRenderer};
use crate::view::{Guides, Palette};
use crate::{EngineError, Result, Session};

/// Thread-safe progress handle shared between a background export worker and the UI.
#[derive(Debug)]
pub struct ExportProgress {
    pub current_frame: AtomicUsize,
    pub total_frames: AtomicUsize,
    pub cancelled: AtomicBool,
    pub finished: AtomicBool,
    pub started_ms: AtomicU64,
    pub error: Mutex<Option<String>>,
    pub output_path: Mutex<String>,
    pub bytes_written: AtomicU64,
    pub renderer_name: Mutex<String>,
}

impl ExportProgress {
    pub fn new(total_frames: usize, output_path: String) -> Arc<Self> {
        Arc::new(Self {
            current_frame: AtomicUsize::new(0),
            total_frames: AtomicUsize::new(total_frames),
            cancelled: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            started_ms: AtomicU64::new(now_ms()),
            error: Mutex::new(None),
            output_path: Mutex::new(output_path),
            bytes_written: AtomicU64::new(0),
            renderer_name: Mutex::new(String::new()),
        })
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn fraction(&self) -> f32 {
        let total = self.total_frames.load(Ordering::Relaxed).max(1);
        let cur = self.current_frame.load(Ordering::Relaxed).min(total);
        cur as f32 / total as f32
    }

    pub fn eta_secs(&self) -> Option<f64> {
        let cur = self.current_frame.load(Ordering::Relaxed);
        let total = self.total_frames.load(Ordering::Relaxed);
        if cur == 0 || cur >= total {
            return None;
        }
        let elapsed = (now_ms().saturating_sub(self.started_ms.load(Ordering::Relaxed))) as f64 / 1000.0;
        if elapsed < 0.05 {
            return None;
        }
        let per_frame = elapsed / cur as f64;
        Some((total - cur) as f64 * per_frame)
    }

    fn set_error(&self, msg: String) {
        if let Ok(mut guard) = self.error.lock() {
            *guard = Some(msg);
        }
        self.finished.store(true, Ordering::Release);
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Result summary returned after a synchronous or completed animation export.
#[derive(Clone, Debug)]
pub struct ExportOutcome {
    pub path: String,
    pub format: ExportFormat,
    pub frames: usize,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub bytes: u64,
    pub renderer: String,
}

/// Detect whether `ffmpeg` is available on `PATH`.
#[cfg(not(target_arch = "wasm32"))]
pub fn ffmpeg_available() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Detect whether `ffmpeg` is available on `PATH`.
#[cfg(target_arch = "wasm32")]
pub fn ffmpeg_available() -> bool {
    false
}

/// Full export request derived from an [`AnimationSequence`] and user settings.
#[derive(Clone, Debug)]
pub struct ExportRequest {
    pub output_path: String,
    pub settings: ExportSettings,
    pub start_frame: usize,
    pub end_frame: usize,
}

/// Run an animation export synchronously on the caller's thread (intended to be called directly
/// by tests/CLI or inside a background `std::thread::spawn` from the UI).
pub fn export_sequence(
    session: &Session,
    seq: &AnimationSequence,
    base_cam: Camera,
    req: &ExportRequest,
    progress: Option<&Arc<ExportProgress>>,
) -> Result<ExportOutcome> {
    export_sequence_with(
        session,
        seq,
        base_cam,
        req,
        capture::installed().as_deref(),
        capture::installed_sequence().as_deref(),
        progress,
    )
}

/// Run an animation export using explicit renderer hooks.
pub fn export_sequence_with(
    session: &Session,
    seq: &AnimationSequence,
    base_cam: Camera,
    req: &ExportRequest,
    renderer: Option<&Renderer>,
    _seq_renderer: Option<&SequenceRenderer>,
    progress: Option<&Arc<ExportProgress>>,
) -> Result<ExportOutcome> {
    let cmd = "animation.export";
    if renderer.is_none() {
        let msg = "no renderer is installed to draw animation frames in this process".to_string();
        if let Some(p) = progress {
            p.set_error(msg.clone());
        }
        return Err(EngineError::BadParams { cmd: cmd.into(), msg });
    }
    let path_str = req.output_path.trim();
    if path_str.is_empty() || path_str.len() > 4096 || path_str.chars().any(char::is_control) {
        return Err(EngineError::BadParams { cmd: cmd.into(), msg: "invalid output path".into() });
    }
    let format = req.settings.format;
    let fps = req.settings.fps.clamp(1.0, 120.0);
    let (width, height) = if matches!(format, ExportFormat::Mp4 | ExportFormat::Webm) {
        cad_geom::animation::even_video_dims(req.settings.width.min(3840), req.settings.height.min(2160))
    } else {
        (req.settings.width.clamp(16, 4096), req.settings.height.clamp(16, 4096))
    };

    let total_seq_frames = seq.total_frames().max(2);
    let f0 = req.start_frame.min(total_seq_frames - 1);
    let f1 = req.end_frame.max(f0).min(total_seq_frames - 1);
    let count = (f1 - f0) + 1;
    if count > 3600 {
        return Err(EngineError::BadParams { cmd: cmd.into(), msg: "export frame count exceeds 3600".into() });
    }

    if let Some(p) = progress {
        p.total_frames.store(count, Ordering::Relaxed);
        p.current_frame.store(0, Ordering::Relaxed);
    }

    let transparent = req.settings.background == ExportBackground::Transparent;
    if transparent && matches!(format, ExportFormat::Gif | ExportFormat::Mp4) {
        return Err(EngineError::BadParams {
            cmd: cmd.into(),
            msg: "transparent background requires PNG Sequence, APNG, or WebM".into(),
        });
    }

    let palette = palette_for(&req.settings.background);
    let guides = Guides { grid: req.settings.show_grid, axes: req.settings.show_axes };

    let mut local_seq = seq.clone();
    refresh_camera_paths(session, &mut local_seq, base_cam.up == tanit_viewport::UpAxis::Z);
    local_seq.sort_keyframes();

    // Verify sandbox/VFS path permissions before rendering frame 0.
    tanit_io::vfs::check(path_str).map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: format!("{path_str}: {e}") })?;

    let mut scratch = session.scratch();
    scratch.section_hatch = session.section_hatch;
    let cuts = session.section_cuts();
    let mut drawn_by = String::new();
    let mut bytes_written: u64 = 0;

    let render_one = |k: usize, sc: &mut Session| -> Result<capture::Picture> {
        let frame_idx = f0 + k;
        let t_secs = if total_seq_frames <= 1 {
            0.0
        } else {
            (frame_idx as f64 / (total_seq_frames - 1) as f64) * seq.duration_secs
        };
        let eval = evaluate_sequence(session, &local_seq, t_secs, &base_cam);
        sc.pending_moves = eval.occurrence_moves;
        sc.visibility.hidden_bodies = eval.hidden_bodies.into_iter().collect();
        let cam = eval.camera.unwrap_or(base_cam);
        let mut scene = crate::view::scene_with_palette_and_guides(sc, &cam, &cuts, crate::view::world_curve_parts, &palette, guides)?;
        scene.supersample = Some(if req.settings.final_quality { 2 } else { 1 });
        scene.transparent = transparent;
        if transparent {
            capture::rgba_transparent_with(renderer, &mut scene, &cam, width, height)
                .map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: e })
        } else {
            capture::rgba_with(renderer, &mut scene, &cam, width, height)
                .map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: e })
        }
    };

    match format {
        ExportFormat::Mp4 | ExportFormat::Webm => {
            #[cfg(target_arch = "wasm32")]
            {
                let msg = "MP4/WebM export via FFmpeg is available on desktop builds; use GIF or APNG in the browser".to_string();
                if let Some(p) = progress {
                    p.set_error(msg.clone());
                }
                return Err(EngineError::BadParams { cmd: cmd.into(), msg });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
            if !ffmpeg_available() {
                let msg = "FFmpeg was not found on PATH; install FFmpeg to export MP4/WebM, or choose PNG Sequence / GIF / APNG".to_string();
                if let Some(p) = progress {
                    p.set_error(msg.clone());
                }
                return Err(EngineError::BadParams { cmd: cmd.into(), msg });
            }
            if let Some(parent) = Path::new(path_str).parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent)
                    .map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: format!("create output dir: {e}") })?;
            }
            let tmp_path = format!("{path_str}.part");
            let mut child = spawn_ffmpeg(format, &tmp_path, width, height, fps, &req.settings)
                .map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: e })?;
            let mut stdin = child
                .stdin
                .take()
                .ok_or_else(|| EngineError::BadParams { cmd: cmd.into(), msg: "failed to open ffmpeg stdin".into() })?;

            for k in 0..count {
                if progress.is_some_and(|p| p.cancelled.load(Ordering::Relaxed)) {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err(EngineError::Cancelled(cmd.into()));
                }
                let pic = render_one(k, &mut scratch)?;
                drawn_by = pic.renderer.to_string();
                if let Some(p) = progress {
                    if k == 0 {
                        if let Ok(mut rn) = p.renderer_name.lock() {
                            rn.clone_from(&drawn_by);
                        }
                    }
                    p.current_frame.store(k + 1, Ordering::Relaxed);
                }
                if let Err(e) = stdin.write_all(&pic.rgba) {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err(EngineError::BadParams { cmd: cmd.into(), msg: format!("ffmpeg pipe write failed: {e}") });
                }
            }
            drop(stdin);
            let output = child.wait_with_output().map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: format!("ffmpeg wait failed: {e}") })?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let _ = std::fs::remove_file(&tmp_path);
                let msg = format!("ffmpeg encoding failed: {}", stderr.lines().last().unwrap_or("unknown error"));
                if let Some(p) = progress {
                    p.set_error(msg.clone());
                }
                return Err(EngineError::BadParams { cmd: cmd.into(), msg });
            }
            std::fs::rename(&tmp_path, path_str)
                .map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: format!("finalize video file: {e}") })?;
            bytes_written = std::fs::metadata(path_str).map(|m| m.len()).unwrap_or(0);
            }
        }
        ExportFormat::PngSequence => {
            tanit_io::vfs::create_dir_all(path_str)
                .map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: format!("{path_str}: {e}") })?;
            for k in 0..count {
                if progress.is_some_and(|p| p.cancelled.load(Ordering::Relaxed)) {
                    return Err(EngineError::Cancelled(cmd.into()));
                }
                let pic = render_one(k, &mut scratch)?;
                drawn_by = pic.renderer.to_string();
                let png = tanit_viewport::png(width as usize, height as usize, pic.rgba)
                    .ok_or_else(|| EngineError::BadParams { cmd: cmd.into(), msg: "PNG encoding failed".into() })?;
                let file = Path::new(path_str).join(format!("frame-{:04}.png", k + 1));
                let file_str = file.to_string_lossy().to_string();
                tanit_io::vfs::write(&file_str, &png)
                    .map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: format!("{file_str}: {e}") })?;
                bytes_written += png.len() as u64;
                if let Some(p) = progress {
                    p.current_frame.store(k + 1, Ordering::Relaxed);
                    p.bytes_written.store(bytes_written, Ordering::Relaxed);
                }
            }
        }
        ExportFormat::Gif => {
            let delays = tanit_render::gif_delays(count, fps);
            let mut frames = Vec::with_capacity(count);
            for k in 0..count {
                if progress.is_some_and(|p| p.cancelled.load(Ordering::Relaxed)) {
                    return Err(EngineError::Cancelled(cmd.into()));
                }
                let pic = render_one(k, &mut scratch)?;
                drawn_by = pic.renderer.to_string();
                frames.push(pic.rgba);
                if let Some(p) = progress {
                    p.current_frame.store(k + 1, Ordering::Relaxed);
                }
            }
            let bytes = tanit_render::gif(width as usize, height as usize, &frames, &delays)
                .ok_or_else(|| EngineError::BadParams { cmd: cmd.into(), msg: "GIF encoding failed".into() })?;
            tanit_io::write_atomic(Path::new(path_str), &bytes, false)
                .map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: format!("{path_str}: {e}") })?;
            bytes_written = bytes.len() as u64;
        }
        ExportFormat::Apng => {
            let delays = tanit_render::gif_delays(count, fps);
            let fc = u32::try_from(count).map_err(|_| EngineError::BadParams { cmd: cmd.into(), msg: "too many frames for APNG".into() })?;
            let mut enc = tanit_render::ApngEncoder::new(width, height, fc)
                .ok_or_else(|| EngineError::BadParams { cmd: cmd.into(), msg: "APNG init failed".into() })?;
            for (k, &delay) in delays.iter().enumerate().take(count) {
                if progress.is_some_and(|p| p.cancelled.load(Ordering::Relaxed)) {
                    return Err(EngineError::Cancelled(cmd.into()));
                }
                let pic = render_one(k, &mut scratch)?;
                drawn_by = pic.renderer.to_string();
                enc.push_frame(&pic.rgba, delay, 100)
                    .ok_or_else(|| EngineError::BadParams { cmd: cmd.into(), msg: "APNG frame failed".into() })?;
                if let Some(p) = progress {
                    p.current_frame.store(k + 1, Ordering::Relaxed);
                }
            }
            let bytes = enc.finish().ok_or_else(|| EngineError::BadParams { cmd: cmd.into(), msg: "APNG finish failed".into() })?;
            tanit_io::write_atomic(Path::new(path_str), &bytes, false)
                .map_err(|e| EngineError::BadParams { cmd: cmd.into(), msg: format!("{path_str}: {e}") })?;
            bytes_written = bytes.len() as u64;
        }
    }

    if let Some(p) = progress {
        p.bytes_written.store(bytes_written, Ordering::Relaxed);
        p.finished.store(true, Ordering::Release);
    }

    Ok(ExportOutcome {
        path: path_str.to_string(),
        format,
        frames: count,
        width,
        height,
        fps,
        bytes: bytes_written,
        renderer: drawn_by,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_ffmpeg(format: ExportFormat, out_path: &str, width: u32, height: u32, fps: f64, settings: &ExportSettings) -> std::result::Result<std::process::Child, String> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        &format!("{width}x{height}"),
        "-r",
        &format!("{fps:.3}"),
        "-i",
        "-",
    ]);
    match format {
        ExportFormat::Mp4 => {
            let crf = ((100u32.saturating_sub(u32::from(settings.quality.clamp(10, 100)))) * 28 / 90 + 16).clamp(16, 40);
            cmd.args([
                "-c:v",
                "libx264",
                "-preset",
                "medium",
                "-crf",
                &crf.to_string(),
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-f",
                "mp4",
                out_path,
            ]);
        }
        ExportFormat::Webm => {
            let crf = ((100u32.saturating_sub(u32::from(settings.quality.clamp(10, 100)))) * 32 / 90 + 18).clamp(18, 50);
            let pix_fmt = if settings.background == ExportBackground::Transparent { "yuva420p" } else { "yuv420p" };
            cmd.args([
                "-c:v",
                "libvpx-vp9",
                "-b:v",
                &format!("{}k", settings.bitrate_kbps.clamp(500, 100_000)),
                "-crf",
                &crf.to_string(),
                "-pix_fmt",
                pix_fmt,
                "-f",
                "webm",
                out_path,
            ]);
        }
        _ => return Err("unsupported ffmpeg format".into()),
    }
    cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    cmd.spawn().map_err(|e| format!("failed to launch ffmpeg: {e}"))
}

fn palette_for(bg: &ExportBackground) -> Palette {
    match bg {
        ExportBackground::Light | ExportBackground::Transparent => Palette::DEFAULT,
        ExportBackground::Dark => Palette::DARK,
        ExportBackground::Solid { rgb: [r, g, b] } => {
            let lum = 0.2126 * f64::from(*r) + 0.7152 * f64::from(*g) + 0.0722 * f64::from(*b);
            let mut p = if lum < 128.0 { Palette::DARK } else { Palette::DEFAULT };
            p.background = (Rgb(*r, *g, *b), Rgb(*r, *g, *b));
            p.background_middle = None;
            p
        }
        ExportBackground::Gradient { top: [tr, tg, tb], bottom: [br, bg_, bb] } => {
            let lum = 0.2126 * f64::from(*tr) + 0.7152 * f64::from(*tg) + 0.0722 * f64::from(*tb);
            let mut p = if lum < 128.0 { Palette::DARK } else { Palette::DEFAULT };
            p.background = (Rgb(*tr, *tg, *tb), Rgb(*br, *bg_, *bb));
            p.background_middle = None;
            p
        }
    }
}
