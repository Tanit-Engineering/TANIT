//! Native CAD animation data model saved inside `.tn` documents (`Document::animations`).
//!
//! All animation data is strictly non-destructive: playing, scrubbing, or exporting an animation
//! never mutates CAD geometry, sketches, features, or saved assembly placements.

use cad_values::Vec3;
use serde::{Deserialize, Serialize};

/// Hard caps protecting document loading and command handling from hostile input.
pub const MAX_SEQUENCES: usize = 128;
pub const MAX_TRACKS_PER_SEQUENCE: usize = 512;
pub const MAX_KEYFRAMES_PER_TRACK: usize = 4_096;
pub const MAX_CAMERA_PATHS: usize = 64;
pub const MAX_PATH_POINTS: usize = 1_024;
pub const MAX_EXPLOSIONS: usize = 64;
pub const MAX_EXPLOSION_MOVES: usize = 2_048;
pub const MAX_DURATION_SECS: f64 = 3_600.0;
pub const MAX_FPS: f64 = 120.0;

/// Interpolation curve applied from a keyframe to the next keyframe on its track.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterpMode {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    Smooth,
    Step,
}

impl InterpMode {
    pub const ALL: [Self; 6] = [
        Self::Linear,
        Self::EaseIn,
        Self::EaseOut,
        Self::EaseInOut,
        Self::Smooth,
        Self::Step,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::EaseIn => "Ease In",
            Self::EaseOut => "Ease Out",
            Self::EaseInOut => "Ease In-Out",
            Self::Smooth => "Smooth",
            Self::Step => "Step",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::EaseIn => "ease_in",
            Self::EaseOut => "ease_out",
            Self::EaseInOut => "ease_in_out",
            Self::Smooth => "smooth",
            Self::Step => "step",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "linear" => Some(Self::Linear),
            "ease_in" | "ease-in" | "ease in" => Some(Self::EaseIn),
            "ease_out" | "ease-out" | "ease out" => Some(Self::EaseOut),
            "ease_in_out" | "ease-in-out" | "ease in-out" => Some(Self::EaseInOut),
            "smooth" | "smootherstep" => Some(Self::Smooth),
            "step" | "hold" => Some(Self::Step),
            _ => None,
        }
    }

    #[must_use]
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => cad_geom::animation::ease_linear(t),
            Self::EaseIn => cad_geom::animation::ease_in(t),
            Self::EaseOut => cad_geom::animation::ease_out(t),
            Self::EaseInOut => cad_geom::animation::ease_in_out(t),
            Self::Smooth => cad_geom::animation::ease_smooth(t),
            Self::Step => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

/// Top-level container saved on [`crate::Document`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AnimationDocument {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sequences: Vec<AnimationSequence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<u64>,
}

impl AnimationDocument {
    pub fn is_empty(&self) -> bool {
        self.sequences.is_empty() && self.active.is_none()
    }

    pub fn active_sequence(&self) -> Option<&AnimationSequence> {
        self.active
            .and_then(|id| self.sequences.iter().find(|s| s.id == id))
            .or_else(|| self.sequences.first())
    }

    pub fn active_sequence_mut(&mut self) -> Option<&mut AnimationSequence> {
        let id = self.active.or_else(|| self.sequences.first().map(|s| s.id))?;
        self.sequences.iter_mut().find(|s| s.id == id)
    }

    pub fn sequence(&self, id: u64) -> Option<&AnimationSequence> {
        self.sequences.iter().find(|s| s.id == id)
    }

    pub fn sequence_mut(&mut self, id: u64) -> Option<&mut AnimationSequence> {
        self.sequences.iter_mut().find(|s| s.id == id)
    }
}

/// Export container formats supported by the animation pipeline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    #[default]
    Mp4,
    Webm,
    PngSequence,
    Gif,
    Apng,
}

impl ExportFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "MP4 (H.264)",
            Self::Webm => "WebM (VP9)",
            Self::PngSequence => "PNG Sequence",
            Self::Gif => "Animated GIF",
            Self::Apng => "Animated PNG (APNG)",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Webm => "webm",
            Self::PngSequence => "png",
            Self::Gif => "gif",
            Self::Apng => "apng",
        }
    }
}

/// Background mode for animation rendering and video export.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExportBackground {
    #[default]
    Light,
    Dark,
    Transparent,
    Solid {
        rgb: [u8; 3],
    },
    Gradient {
        top: [u8; 3],
        bottom: [u8; 3],
    },
}

/// Saved per-sequence export defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportSettings {
    #[serde(default)]
    pub format: ExportFormat,
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default = "default_fps")]
    pub fps: f64,
    #[serde(default = "default_quality")]
    pub quality: u8,
    #[serde(default = "default_bitrate_kbps")]
    pub bitrate_kbps: u32,
    #[serde(default)]
    pub background: ExportBackground,
    #[serde(default = "default_true")]
    pub show_edges: bool,
    #[serde(default = "default_true")]
    pub show_shadows: bool,
    #[serde(default)]
    pub show_grid: bool,
    #[serde(default)]
    pub show_axes: bool,
    #[serde(default = "default_true")]
    pub final_quality: bool,
}

fn default_width() -> u32 {
    1920
}
fn default_height() -> u32 {
    1080
}
fn default_fps() -> f64 {
    30.0
}
fn default_quality() -> u8 {
    85
}
fn default_bitrate_kbps() -> u32 {
    8_000
}
fn default_true() -> bool {
    true
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            format: ExportFormat::Mp4,
            width: 1920,
            height: 1080,
            fps: 30.0,
            quality: 85,
            bitrate_kbps: 8_000,
            background: ExportBackground::Light,
            show_edges: true,
            show_shadows: true,
            show_grid: false,
            show_axes: false,
            final_quality: true,
        }
    }
}

/// One complete named animation sequence within a CAD document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimationSequence {
    pub id: u64,
    pub name: String,
    #[serde(default = "default_duration")]
    pub duration_secs: f64,
    #[serde(default = "default_fps")]
    pub fps: f64,
    #[serde(default)]
    pub looping: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<AnimationTrack>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub camera_paths: Vec<CameraPath>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub explosions: Vec<ExplosionConfig>,
    /// Named timeline markers along the ruler (e.g. "Intro", "Explode", "SIM Peak").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<TimelineMarker>,
    /// Optional animation-by-code source script compiled into editable tracks.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub script: String,
    #[serde(default)]
    pub export: ExportSettings,
}

/// Named marker displayed on the timeline ruler for organizing long sequences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimelineMarker {
    pub id: u64,
    pub time_secs: f64,
    pub label: String,
}

/// Simulation visualization mode driven by a [`TrackKind::SimResult`] track.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimAnimMode {
    #[default]
    Off,
    Mesh,
    Stress,
    Displacement,
    Velocity,
    Pressure,
    Temperature,
}

impl SimAnimMode {
    pub const ALL: [Self; 7] = [
        Self::Off,
        Self::Mesh,
        Self::Stress,
        Self::Displacement,
        Self::Velocity,
        Self::Pressure,
        Self::Temperature,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Mesh => "Mesh",
            Self::Stress => "Stress (FEM)",
            Self::Displacement => "Displacement",
            Self::Velocity => "Velocity (CFD)",
            Self::Pressure => "Pressure (CFD)",
            Self::Temperature => "Temperature",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Mesh => "mesh",
            Self::Stress => "stress",
            Self::Displacement => "displacement",
            Self::Velocity => "velocity",
            Self::Pressure => "pressure",
            Self::Temperature => "temperature",
        }
    }

    pub fn field_name(self) -> Option<&'static str> {
        match self {
            Self::Off | Self::Mesh => None,
            Self::Stress => Some("von_mises"),
            Self::Displacement => Some("displacement"),
            Self::Velocity => Some("velocity"),
            Self::Pressure => Some("pressure"),
            Self::Temperature => Some("temperature"),
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "none" | "hide" => Some(Self::Off),
            "mesh" | "wireframe" => Some(Self::Mesh),
            "stress" | "fem" | "von_mises" => Some(Self::Stress),
            "displacement" | "disp" | "deform" => Some(Self::Displacement),
            "velocity" | "cfd" | "flow" => Some(Self::Velocity),
            "pressure" | "press" => Some(Self::Pressure),
            "temperature" | "temp" | "thermal" => Some(Self::Temperature),
            _ => None,
        }
    }
}

fn default_duration() -> f64 {
    5.0
}

impl AnimationSequence {
    pub fn total_frames(&self) -> usize {
        let f = (self.duration_secs.clamp(0.1, MAX_DURATION_SECS) * self.fps.clamp(1.0, MAX_FPS)).round();
        (f as usize).max(2)
    }

    pub fn track(&self, id: u64) -> Option<&AnimationTrack> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn track_mut(&mut self, id: u64) -> Option<&mut AnimationTrack> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }

    pub fn camera_path(&self, id: u64) -> Option<&CameraPath> {
        self.camera_paths.iter().find(|p| p.id == id)
    }

    pub fn camera_path_mut(&mut self, id: u64) -> Option<&mut CameraPath> {
        self.camera_paths.iter_mut().find(|p| p.id == id)
    }

    pub fn explosion(&self, id: u64) -> Option<&ExplosionConfig> {
        self.explosions.iter().find(|e| e.id == id)
    }

    pub fn explosion_mut(&mut self, id: u64) -> Option<&mut ExplosionConfig> {
        self.explosions.iter_mut().find(|e| e.id == id)
    }

    /// Sort all tracks' keyframes chronologically by `time_secs`.
    pub fn sort_keyframes(&mut self) {
        for t in &mut self.tracks {
            t.sort_keyframes();
        }
    }
}

/// Which CAD entity an animation track drives.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnimTarget {
    Camera,
    Assembly,
    Occurrence { id: u64 },
    Body { name: String },
    Explosion { id: u64 },
}

impl AnimTarget {
    pub fn label(&self) -> String {
        match self {
            Self::Camera => "Camera".to_string(),
            Self::Assembly => "Assembly".to_string(),
            Self::Occurrence { id } => format!("Part #{id}"),
            Self::Body { name } => name.clone(),
            Self::Explosion { id } => format!("Explosion #{id}"),
        }
    }
}

/// Semantic kind of an animation track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Camera,
    Transform,
    Rotation,
    Translation,
    Scale,
    Visibility,
    Explosion,
    HistoryBuild,
    SimResult,
    Annotation,
    Isolate,
}

impl TrackKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Camera => "Camera",
            Self::Transform => "Transform",
            Self::Rotation => "Rotation",
            Self::Translation => "Translation",
            Self::Scale => "Scale",
            Self::Visibility => "Visibility",
            Self::Explosion => "Explosion",
            Self::HistoryBuild => "History Build",
            Self::SimResult => "SIM Result",
            Self::Annotation => "Annotation",
            Self::Isolate => "Isolate",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Camera => "CAM",
            Self::Transform => "XFM",
            Self::Rotation => "ROT",
            Self::Translation => "TRN",
            Self::Scale => "SCL",
            Self::Visibility => "VIS",
            Self::Explosion => "EXP",
            Self::HistoryBuild => "HIS",
            Self::SimResult => "SIM",
            Self::Annotation => "ANN",
            Self::Isolate => "ISO",
        }
    }
}

/// One independent track in an [`AnimationSequence`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimationTrack {
    pub id: u64,
    pub name: String,
    pub kind: TrackKind,
    pub target: AnimTarget,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(default = "default_speed")]
    pub speed: f64,
    #[serde(default)]
    pub start_secs: f64,
    #[serde(default = "default_duration")]
    pub end_secs: f64,
    #[serde(default)]
    pub color_index: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keyframes: Vec<Keyframe>,
    /// Optional reference to a [`CameraPath`] for `TrackKind::Camera` tracks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_path_id: Option<u64>,
    /// Optional continuous spin settings for `TrackKind::Rotation` tracks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spin: Option<SpinConfig>,
}

fn default_speed() -> f64 {
    1.0
}

impl AnimationTrack {
    pub fn sort_keyframes(&mut self) {
        self.keyframes.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
    }

    pub fn keyframe(&self, id: u64) -> Option<&Keyframe> {
        self.keyframes.iter().find(|k| k.id == id)
    }

    pub fn keyframe_mut(&mut self, id: u64) -> Option<&mut Keyframe> {
        self.keyframes.iter_mut().find(|k| k.id == id)
    }
}

/// Continuous or multi-revolution rotation configuration attached to a rotation track.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpinConfig {
    pub axis: Vec3,
    pub pivot: Vec3,
    #[serde(default = "default_angle")]
    pub angle_deg: f64,
    #[serde(default = "default_revs")]
    pub revolutions: f64,
    #[serde(default)]
    pub continuous: bool,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub interp: InterpMode,
}

fn default_angle() -> f64 {
    360.0
}
fn default_revs() -> f64 {
    1.0
}

impl Default for SpinConfig {
    fn default() -> Self {
        Self {
            axis: Vec3::Z,
            pivot: Vec3::ZERO,
            angle_deg: 360.0,
            revolutions: 1.0,
            continuous: false,
            reverse: false,
            interp: InterpMode::Linear,
        }
    }
}

/// A single keyframe on an [`AnimationTrack`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    pub id: u64,
    pub time_secs: f64,
    #[serde(default)]
    pub interp: InterpMode,
    pub value: KeyframeValue,
}

/// Value stored inside a [`Keyframe`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum KeyframeValue {
    Camera {
        target: Vec3,
        yaw: f64,
        pitch: f64,
        #[serde(default)]
        roll: f64,
        distance: f64,
        #[serde(default)]
        fov: f64,
        #[serde(default)]
        orthographic: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path_u: Option<f64>,
    },
    Transform {
        translation: Vec3,
        axis: Vec3,
        angle_deg: f64,
        pivot: Vec3,
        scale: Vec3,
    },
    Rotation {
        axis: Vec3,
        angle_deg: f64,
        pivot: Vec3,
    },
    Translation {
        offset: Vec3,
    },
    Scale {
        factor: Vec3,
    },
    Visibility {
        visible: bool,
    },
    Scalar {
        value: f64,
    },
    SimState {
        mode: SimAnimMode,
        #[serde(default = "default_one")]
        warp_scale: f64,
        #[serde(default)]
        show_mesh: bool,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        field: String,
    },
    Annotation {
        text: String,
        #[serde(default)]
        offset: Vec3,
        #[serde(default = "default_true")]
        visible: bool,
    },
    Isolate {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        occurrence: Option<u64>,
        #[serde(default = "default_true")]
        active: bool,
    },
}

/// How a camera path's geometry is defined.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CameraPathSource {
    /// Interactive 3D control points interpolated with a smooth spline.
    ControlPoints {
        points: Vec<Vec3>,
        #[serde(default)]
        closed: bool,
        #[serde(default = "default_tension")]
        tension: f64,
    },
    /// Non-destructive link to an existing CAD sketch feature.
    Sketch {
        sketch_id: u64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        curve_indices: Vec<usize>,
        #[serde(default)]
        reverse: bool,
    },
    /// Reference to an existing model edge/curve near `point_hint`.
    Edge {
        body_name: String,
        point_hint: Vec3,
        #[serde(default)]
        reverse: bool,
    },
    /// Parametric circular/helical orbit around `center`.
    Orbit {
        center: Vec3,
        radius: f64,
        #[serde(default)]
        start_angle_deg: f64,
        #[serde(default = "default_angle")]
        sweep_deg: f64,
        #[serde(default)]
        height_start: f64,
        #[serde(default)]
        height_end: f64,
    },
}

fn default_tension() -> f64 {
    0.5
}

/// How the camera aims while moving along a [`CameraPath`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CameraFollowMode {
    /// Look forward along the path tangent.
    FollowPath,
    /// Continuously look at a target point (or the centre of `target_occurrence`).
    LookAtTarget {
        target: Vec3,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        occurrence: Option<u64>,
    },
    /// Keep looking at a fixed world point throughout the move.
    FixedTarget { target: Vec3 },
    /// Free orientation driven by camera track keyframes or manual angles.
    FreeCamera,
}

impl Default for CameraFollowMode {
    fn default() -> Self {
        Self::LookAtTarget { target: Vec3::ZERO, occurrence: None }
    }
}

/// A reusable camera trajectory inside an [`AnimationSequence`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraPath {
    pub id: u64,
    pub name: String,
    pub source: CameraPathSource,
    #[serde(default)]
    pub follow_mode: CameraFollowMode,
    #[serde(default)]
    pub roll_deg: f64,
    #[serde(default = "default_speed")]
    pub speed: f64,
    #[serde(default)]
    pub start_u: f64,
    #[serde(default = "default_one")]
    pub end_u: f64,
    #[serde(default = "default_fov_deg")]
    pub fov_deg: f64,
    #[serde(default)]
    pub orthographic: bool,
    #[serde(default = "default_true")]
    pub visible: bool,
    /// Cached world polyline for viewport display and fast evaluation (rebuilt when source changes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sampled_points: Vec<Vec3>,
}

fn default_one() -> f64 {
    1.0
}
fn default_fov_deg() -> f64 {
    35.0
}

impl CameraPath {
    /// Re-sample `sampled_points` for sources that do not require inspecting the live CAD model.
    pub fn refresh_local_samples(&mut self, z_up: bool) {
        match &self.source {
            CameraPathSource::ControlPoints { points, closed, tension } => {
                self.sampled_points = cad_geom::animation::sample_spline(points, *closed, *tension, 20);
            }
            CameraPathSource::Orbit { center, radius, start_angle_deg, sweep_deg, height_start, height_end } => {
                self.sampled_points = cad_geom::animation::orbit_polyline(
                    *center,
                    *radius,
                    start_angle_deg.to_radians(),
                    sweep_deg.to_radians(),
                    *height_start,
                    *height_end,
                    z_up,
                    96,
                );
            }
            CameraPathSource::Sketch { .. } | CameraPathSource::Edge { .. } => {
                // Populated by the engine from live CAD geometry.
            }
        }
    }
}

/// Direction generation mode for automatic assembly explosion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExplosionDirectionMode {
    #[default]
    Radial,
    AxialX,
    AxialY,
    AxialZ,
    Custom,
}

/// One component's separation vector inside an [`ExplosionConfig`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExplosionMove {
    pub occurrence: u64,
    pub direction: Vec3,
    pub distance: f64,
    #[serde(default)]
    pub order: usize,
    #[serde(default)]
    pub start_u: f64,
    #[serde(default = "default_one")]
    pub end_u: f64,
}

/// Configurable non-destructive assembly explosion / reassembly animation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExplosionConfig {
    pub id: u64,
    pub name: String,
    #[serde(default = "default_one")]
    pub distance_scale: f64,
    #[serde(default)]
    pub sequential: bool,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub direction_mode: ExplosionDirectionMode,
    #[serde(default)]
    pub interp: InterpMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<ExplosionMove>,
}

impl ExplosionConfig {
    /// Compute per-occurrence world translation vector at normalized explosion progress `u` in `[0, 1]`.
    #[must_use]
    pub fn offsets_at(&self, u: f64) -> Vec<(u64, Vec3)> {
        let mut t = u.clamp(0.0, 1.0);
        if self.reverse {
            t = 1.0 - t;
        }
        let scale = if self.distance_scale.is_finite() { self.distance_scale.clamp(-100.0, 100.0) } else { 1.0 };
        let count = self.moves.len().max(1);
        self.moves
            .iter()
            .enumerate()
            .map(|(idx, mv)| {
                let (s0, s1) = if self.sequential {
                    let slot = mv.order.min(count - 1);
                    let w = 1.0 / count as f64;
                    (slot as f64 * w, (slot + 1) as f64 * w)
                } else {
                    let a = mv.start_u.clamp(0.0, 1.0);
                    let b = mv.end_u.clamp(a, 1.0);
                    if (b - a).abs() < 1e-9 { (0.0, 1.0) } else { (a, b) }
                };
                let span = (s1 - s0).max(1e-9);
                let local = if idx < self.moves.len() && t <= s0 {
                    0.0
                } else if t >= s1 {
                    1.0
                } else {
                    self.interp.apply((t - s0) / span)
                };
                let d = mv.distance * scale * local;
                let dir = cad_geom::animation::vec3_normalize(mv.direction).unwrap_or(Vec3::Z);
                (mv.occurrence, Vec3::new(dir.x * d, dir.y * d, dir.z * d))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animation_document_round_trips_and_omits_when_empty() {
        let empty = AnimationDocument::default();
        assert!(empty.is_empty());
        let json = serde_json::to_string(&empty).unwrap();
        assert_eq!(json, "{}");

        let mut path = CameraPath {
            id: 10,
            name: "Orbit".into(),
            source: CameraPathSource::Orbit {
                center: Vec3::ZERO,
                radius: 100.0,
                start_angle_deg: 0.0,
                sweep_deg: 360.0,
                height_start: 20.0,
                height_end: 20.0,
            },
            follow_mode: CameraFollowMode::LookAtTarget { target: Vec3::ZERO, occurrence: None },
            roll_deg: 0.0,
            speed: 1.0,
            start_u: 0.0,
            end_u: 1.0,
            fov_deg: 35.0,
            orthographic: false,
            visible: true,
            sampled_points: Vec::new(),
        };
        path.refresh_local_samples(true);
        assert!(path.sampled_points.len() > 20);

        let doc = AnimationDocument {
            active: Some(1),
            sequences: vec![AnimationSequence {
                id: 1,
                name: "Showcase".into(),
                duration_secs: 6.0,
                fps: 30.0,
                looping: true,
                tracks: vec![AnimationTrack {
                    id: 2,
                    name: "Camera".into(),
                    kind: TrackKind::Camera,
                    target: AnimTarget::Camera,
                    visible: true,
                    locked: false,
                    muted: false,
                    speed: 1.0,
                    start_secs: 0.0,
                    end_secs: 6.0,
                    color_index: 0,
                    keyframes: vec![Keyframe {
                        id: 3,
                        time_secs: 0.0,
                        interp: InterpMode::EaseInOut,
                        value: KeyframeValue::Camera {
                            target: Vec3::ZERO,
                            yaw: 0.0,
                            pitch: 0.4,
                            roll: 0.0,
                            distance: 150.0,
                            fov: 0.6,
                            orthographic: false,
                            path_u: Some(0.0),
                        },
                    }],
                    camera_path_id: Some(10),
                    spin: None,
                }],
                camera_paths: vec![path],
                explosions: vec![ExplosionConfig {
                    id: 20,
                    name: "Explode".into(),
                    distance_scale: 1.5,
                    sequential: true,
                    reverse: false,
                    direction_mode: ExplosionDirectionMode::Radial,
                    interp: InterpMode::Smooth,
                    moves: vec![
                        ExplosionMove { occurrence: 100, direction: Vec3::X, distance: 40.0, order: 0, start_u: 0.0, end_u: 1.0 },
                        ExplosionMove { occurrence: 101, direction: Vec3::Y, distance: 30.0, order: 1, start_u: 0.0, end_u: 1.0 },
                    ],
                }],
                markers: Vec::new(),
                script: String::new(),
                export: ExportSettings::default(),
            }],
        };

        let s = serde_json::to_string(&doc).unwrap();
        let back: AnimationDocument = serde_json::from_str(&s).unwrap();
        assert_eq!(back, doc);
    }

    #[test]
    fn sequential_and_reverse_explosion_offsets() {
        let cfg = ExplosionConfig {
            id: 1,
            name: "E".into(),
            distance_scale: 1.0,
            sequential: true,
            reverse: false,
            direction_mode: ExplosionDirectionMode::Radial,
            interp: InterpMode::Linear,
            moves: vec![
                ExplosionMove { occurrence: 1, direction: Vec3::X, distance: 100.0, order: 0, start_u: 0.0, end_u: 1.0 },
                ExplosionMove { occurrence: 2, direction: Vec3::Y, distance: 100.0, order: 1, start_u: 0.0, end_u: 1.0 },
            ],
        };
        let mid = cfg.offsets_at(0.5);
        assert!((mid[0].1.x - 100.0).abs() < 1e-6);
        assert!(mid[1].1.y.abs() < 1e-6);
        let q3 = cfg.offsets_at(0.75);
        assert!((q3[0].1.x - 100.0).abs() < 1e-6);
        assert!((q3[1].1.y - 50.0).abs() < 1e-6);

        let mut rev = cfg;
        rev.reverse = true;
        let end = rev.offsets_at(1.0);
        assert!(end[0].1.x.abs() < 1e-6);
        assert!(end[1].1.y.abs() < 1e-6);
    }
}
