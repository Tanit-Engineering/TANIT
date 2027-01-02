//! Native CAD animation evaluation, sketch/edge camera path extraction, automatic explosion
//! generation, and editable preset builders.
//!
//! All evaluation is non-destructive: the caller receives computed transforms, visibility sets,
//! and an optional camera pose without mutating [`tanit_doc::Document`] geometry or placements.

use std::collections::{BTreeMap, BTreeSet};

pub use cad_geom::animation as math;
use cad_geom::animation as am;
use cad_values::Vec3;
use tanit_doc::Mat;
use tanit_doc::animation::{
    AnimTarget, AnimationSequence, AnimationTrack, CameraFollowMode, CameraPath, CameraPathSource, ExplosionConfig, ExplosionDirectionMode,
    ExplosionMove, ExportSettings, InterpMode, Keyframe, KeyframeValue, SimAnimMode, SpinConfig, TimelineMarker, TrackKind,
};
use tanit_geom::Aabb3;
use tanit_viewport::{Camera, UpAxis};

use crate::{EngineError, Result, Session};

/// Simulation display state evaluated at a frame time from a [`TrackKind::SimResult`] track.
#[derive(Clone, Debug)]
pub struct EvaluatedSimState {
    pub mode: SimAnimMode,
    pub warp_scale: f64,
    pub show_mesh: bool,
    pub field: String,
}

/// Screen-space engineering callout annotation evaluated from a [`TrackKind::Annotation`] track.
#[derive(Clone, Debug)]
pub struct EvaluatedAnnotation {
    pub target: AnimTarget,
    pub text: String,
    pub offset: Vec3,
}

/// Resolved non-destructive frame state produced by evaluating an [`AnimationSequence`].
#[derive(Clone, Debug, Default)]
pub struct EvaluatedFrame {
    pub time_secs: f64,
    /// Per-occurrence local transform overrides (matching `Session::pending_moves` conventions).
    pub occurrence_moves: BTreeMap<u64, Mat>,
    /// Occurrences hidden by visibility tracks at this time.
    pub hidden_occurrences: BTreeSet<u64>,
    /// Body names hidden by visibility tracks at this time.
    pub hidden_bodies: BTreeSet<String>,
    /// Camera pose if an active, unmuted camera track exists.
    pub camera: Option<Camera>,
    /// Active explosion progress per explosion id.
    pub explosion_progress: BTreeMap<u64, f64>,
    /// Normalized parametric CAD history build-up progress (`0.0..=1.0`).
    pub history_progress: Option<f64>,
    /// Active simulation visualization state (FEM/CFD/Thermal/Mesh).
    pub sim_state: Option<EvaluatedSimState>,
    /// Active callout annotations to render in the viewport.
    pub annotations: Vec<EvaluatedAnnotation>,
    /// Isolated occurrence id (when an Isolate track is active).
    pub isolated_occurrence: Option<u64>,
}

/// All named presets available in the Animation workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationPreset {
    ProductShowcase,
    Rotation360,
    AssemblyExplosion,
    AssemblyReassembly,
    CameraFlythrough,
    OrbitCamera,
    TechnicalDemo,
    PartByPart,
    EngineeringInspection,
    FullHistoryBuild,
    EngineeringPipeline,
}

impl AnimationPreset {
    pub const ALL: [Self; 11] = [
        Self::ProductShowcase,
        Self::Rotation360,
        Self::AssemblyExplosion,
        Self::AssemblyReassembly,
        Self::CameraFlythrough,
        Self::OrbitCamera,
        Self::TechnicalDemo,
        Self::PartByPart,
        Self::EngineeringInspection,
        Self::FullHistoryBuild,
        Self::EngineeringPipeline,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::ProductShowcase => "product_showcase",
            Self::Rotation360 => "rotation_360",
            Self::AssemblyExplosion => "assembly_explosion",
            Self::AssemblyReassembly => "assembly_reassembly",
            Self::CameraFlythrough => "camera_flythrough",
            Self::OrbitCamera => "orbit_camera",
            Self::TechnicalDemo => "technical_demo",
            Self::PartByPart => "part_by_part",
            Self::EngineeringInspection => "engineering_inspection",
            Self::FullHistoryBuild => "full_history_build",
            Self::EngineeringPipeline => "engineering_pipeline",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ProductShowcase => "Product Showcase",
            Self::Rotation360 => "360° Product Rotation",
            Self::AssemblyExplosion => "Assembly Explosion",
            Self::AssemblyReassembly => "Assembly Reassembly",
            Self::CameraFlythrough => "Camera Flythrough",
            Self::OrbitCamera => "Orbit Camera",
            Self::TechnicalDemo => "Technical Demonstration",
            Self::PartByPart => "Part-by-Part Assembly",
            Self::EngineeringInspection => "Engineering Inspection",
            Self::FullHistoryBuild => "Full History Build-Up",
            Self::EngineeringPipeline => "Full Pipeline (CAD → Explode → SIM)",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "product_showcase" | "showcase" => Some(Self::ProductShowcase),
            "rotation_360" | "rotate_360" | "turntable" | "spin" => Some(Self::Rotation360),
            "assembly_explosion" | "explosion" | "explode" => Some(Self::AssemblyExplosion),
            "assembly_reassembly" | "reassembly" | "reassemble" => Some(Self::AssemblyReassembly),
            "camera_flythrough" | "flythrough" => Some(Self::CameraFlythrough),
            "orbit_camera" | "orbit" => Some(Self::OrbitCamera),
            "technical_demo" | "technical_demonstration" | "demo" => Some(Self::TechnicalDemo),
            "part_by_part" | "part_by_part_assembly" => Some(Self::PartByPart),
            "engineering_inspection" | "inspection" => Some(Self::EngineeringInspection),
            "full_history_build" | "history" | "build_history" => Some(Self::FullHistoryBuild),
            "engineering_pipeline" | "pipeline" | "sim_pipeline" => Some(Self::EngineeringPipeline),
            _ => None,
        }
    }
}

/// Evaluate `seq` at `time_secs` against `session` without modifying the document.
pub fn evaluate_sequence(session: &Session, seq: &AnimationSequence, time_secs: f64, fallback_cam: &Camera) -> EvaluatedFrame {
    let t = time_secs.clamp(0.0, seq.duration_secs.max(0.1));
    let z_up = fallback_cam.up == UpAxis::Z;
    let mut frame = EvaluatedFrame { time_secs: t, ..Default::default() };

    let mut occ_deltas: BTreeMap<u64, Mat> = BTreeMap::new();
    let base_local: BTreeMap<u64, Mat> = session.doc.occurrences.iter().map(|o| (o.id, o.transform)).collect();
    let mut world_offsets: BTreeMap<u64, Vec3> = BTreeMap::new();

    // 1. Evaluate explosion tracks first so part tweaks layer cleanly on top.
    for track in seq.tracks.iter().filter(|tr| tr.visible && !tr.muted && tr.kind == TrackKind::Explosion) {
        let AnimTarget::Explosion { id } = track.target else { continue };
        let Some(cfg) = seq.explosion(id) else { continue };
        let local_t = effective_track_time(track, t);
        let progress = eval_scalar_track(track, local_t).unwrap_or_else(|| {
            let span = (track.end_secs - track.start_secs).max(1e-6);
            ((local_t - track.start_secs) / span).clamp(0.0, 1.0)
        });
        frame.explosion_progress.insert(id, progress);
        for (occ_id, off) in cfg.offsets_at(progress) {
            let entry = world_offsets.entry(occ_id).or_insert(Vec3::ZERO);
            *entry = *entry + off;
        }
    }

    // Apply accumulated explosion world translations in each occurrence's parent frame.
    for (occ_id, world_off) in world_offsets {
        let local_off = world_offset_to_parent(session, occ_id, world_off);
        let m = am::translation_col_major(local_off);
        occ_deltas.insert(occ_id, m);
    }

    // 2. Evaluate visibility, translation, rotation, scale, and transform tracks.
    let all_occ_ids: Vec<u64> = session.doc.occurrences.iter().map(|o| o.id).collect();
    for track in seq.tracks.iter().filter(|tr| tr.visible && !tr.muted) {
        let local_t = effective_track_time(track, t);
        match track.kind {
            TrackKind::Visibility => {
                if let Some(vis) = eval_visibility_track(track, local_t) {
                    if !vis {
                        match &track.target {
                            AnimTarget::Occurrence { id } => {
                                frame.hidden_occurrences.insert(*id);
                            }
                            AnimTarget::Body { name } => {
                                frame.hidden_bodies.insert(name.clone());
                            }
                            AnimTarget::Assembly => {
                                frame.hidden_occurrences.extend(all_occ_ids.iter().copied());
                            }
                            _ => {}
                        }
                    }
                }
            }
            TrackKind::Translation => {
                if let Some(off) = eval_translation_track(track, local_t) {
                    let targets = target_occurrences(&track.target, &all_occ_ids);
                    for occ_id in targets {
                        let local_off = world_offset_to_parent(session, occ_id, off);
                        let delta = am::translation_col_major(local_off);
                        compose_occ_delta(&mut occ_deltas, occ_id, delta);
                    }
                }
            }
            TrackKind::Rotation => {
                if let Some((axis, angle_rad, pivot)) = eval_rotation_track(track, local_t, seq.duration_secs) {
                    let targets = target_occurrences(&track.target, &all_occ_ids);
                    for occ_id in targets {
                        let delta = am::compose_pivot_transform(pivot, Vec3::ZERO, axis, angle_rad, Vec3::new(1.0, 1.0, 1.0));
                        compose_occ_delta(&mut occ_deltas, occ_id, delta);
                    }
                }
            }
            TrackKind::Scale => {
                if let Some(scale) = eval_scale_track(track, local_t) {
                    let targets = target_occurrences(&track.target, &all_occ_ids);
                    for occ_id in targets {
                        let pivot = occurrence_world_center(session, occ_id).unwrap_or(Vec3::ZERO);
                        let delta = am::compose_pivot_transform(pivot, Vec3::ZERO, Vec3::Z, 0.0, scale);
                        compose_occ_delta(&mut occ_deltas, occ_id, delta);
                    }
                }
            }
            TrackKind::Transform => {
                if let Some((trans, axis, angle_rad, pivot, scale)) = eval_transform_track(track, local_t) {
                    let targets = target_occurrences(&track.target, &all_occ_ids);
                    for occ_id in targets {
                        let delta = am::compose_pivot_transform(pivot, trans, axis, angle_rad, scale);
                        compose_occ_delta(&mut occ_deltas, occ_id, delta);
                    }
                }
            }
            TrackKind::HistoryBuild => {
                if let Some(p) = eval_scalar_track(track, local_t) {
                    frame.history_progress = Some(p.clamp(0.0, 1.0));
                }
            }
            TrackKind::SimResult => {
                if let Some(sim) = eval_sim_track(track, local_t) {
                    frame.sim_state = Some(sim);
                }
            }
            TrackKind::Annotation => {
                if let Some(ann) = eval_annotation_track(track, local_t) {
                    frame.annotations.push(ann);
                }
            }
            TrackKind::Isolate => {
                if let Some(occ_opt) = eval_isolate_track(track, local_t) {
                    if let Some(keep) = occ_opt {
                        frame.isolated_occurrence = Some(keep);
                        for id in &all_occ_ids {
                            if *id != keep {
                                frame.hidden_occurrences.insert(*id);
                            }
                        }
                    }
                }
            }
            TrackKind::Camera | TrackKind::Explosion => {}
        }
    }

    // Build final `occurrence_moves` relative to each occurrence's saved base transform.
    for (occ_id, delta) in occ_deltas {
        if let Some(base) = base_local.get(&occ_id) {
            let next = tanit_doc::mat_mul(&delta, base);
            if !tanit_doc::is_identity(&delta) {
                frame.occurrence_moves.insert(occ_id, next);
            }
        }
    }

    // 3. Evaluate camera track (first visible unmuted camera track wins).
    if let Some(cam_track) = seq.tracks.iter().find(|tr| tr.visible && !tr.muted && tr.kind == TrackKind::Camera) {
        let local_t = effective_track_time(cam_track, t);
        let path = cam_track.camera_path_id.and_then(|id| seq.camera_path(id));
        if let Some(cam) = eval_camera_track(session, cam_track, path, local_t, seq.duration_secs, fallback_cam, z_up) {
            frame.camera = Some(cam);
        }
    }

    frame
}

fn target_occurrences(target: &AnimTarget, all_occ_ids: &[u64]) -> Vec<u64> {
    match target {
        AnimTarget::Occurrence { id } => vec![*id],
        AnimTarget::Assembly => all_occ_ids.to_vec(),
        _ => Vec::new(),
    }
}

fn compose_occ_delta(map: &mut BTreeMap<u64, Mat>, occ_id: u64, delta: Mat) {
    let next = match map.get(&occ_id) {
        Some(prev) => tanit_doc::mat_mul(&delta, prev),
        None => delta,
    };
    map.insert(occ_id, next);
}

fn effective_track_time(track: &AnimationTrack, seq_time: f64) -> f64 {
    let speed = if track.speed.is_finite() && track.speed > 1e-4 { track.speed.clamp(0.01, 20.0) } else { 1.0 };
    track.start_secs + (seq_time - track.start_secs) * speed
}

fn world_offset_to_parent(session: &Session, occ_id: u64, world_off: Vec3) -> Vec3 {
    let Some(occ) = session.doc.occurrence_of(occ_id) else {
        return world_off;
    };
    if occ.parent == 0 {
        return world_off;
    }
    let Some(frame) = session.doc.occurrence_of(occ.parent) else {
        return world_off;
    };
    match tanit_doc::mat_inverse(&tanit_doc::joints::occurrence_world(&session.doc, frame.id)) {
        Some(inv) => tanit_doc::apply_vector(&inv, world_off),
        None => world_off,
    }
}

fn key_pair<'a>(keys: &'a [Keyframe], t: f64) -> Option<(&'a Keyframe, Option<&'a Keyframe>, f64)> {
    let first = keys.first()?;
    if t <= first.time_secs || keys.len() == 1 {
        return Some((first, None, 0.0));
    }
    let last = keys.last()?;
    if t >= last.time_secs {
        return Some((last, None, 0.0));
    }
    for w in keys.windows(2) {
        if w[0].time_secs <= t && t <= w[1].time_secs {
            let span = (w[1].time_secs - w[0].time_secs).max(1e-9);
            let u = ((t - w[0].time_secs) / span).clamp(0.0, 1.0);
            let eased = w[0].interp.apply(u);
            return Some((&w[0], Some(&w[1]), eased));
        }
    }
    Some((last, None, 0.0))
}

fn eval_scalar_track(track: &AnimationTrack, t: f64) -> Option<f64> {
    let (k0, k1, e) = key_pair(&track.keyframes, t)?;
    let KeyframeValue::Scalar { value: v0 } = k0.value else { return None };
    match k1.map(|k| &k.value) {
        Some(KeyframeValue::Scalar { value: v1 }) => Some(v0 + (v1 - v0) * e),
        _ => Some(v0),
    }
}

fn eval_sim_track(track: &AnimationTrack, t: f64) -> Option<EvaluatedSimState> {
    let mut chosen: Option<&KeyframeValue> = None;
    let mut warp_interp: Option<f64> = None;
    for k in &track.keyframes {
        if k.time_secs <= t + 1e-9 {
            chosen = Some(&k.value);
        }
    }
    if let Some((k0, k1, e)) = key_pair(&track.keyframes, t) {
        if let (
            KeyframeValue::SimState { warp_scale: w0, .. },
            Some(KeyframeValue::SimState { warp_scale: w1, .. }),
        ) = (&k0.value, k1.map(|k| &k.value))
        {
            warp_interp = Some(w0 + (w1 - w0) * e);
        }
    }
    match chosen.or_else(|| track.keyframes.first().map(|k| &k.value))? {
        KeyframeValue::SimState { mode, warp_scale, show_mesh, field } => Some(EvaluatedSimState {
            mode: *mode,
            warp_scale: warp_interp.unwrap_or(*warp_scale),
            show_mesh: *show_mesh,
            field: if field.is_empty() { mode.field_name().unwrap_or("").to_string() } else { field.clone() },
        }),
        _ => None,
    }
}

fn eval_annotation_track(track: &AnimationTrack, t: f64) -> Option<EvaluatedAnnotation> {
    if t < track.start_secs - 1e-6 || t > track.end_secs + 1e-6 {
        return None;
    }
    let mut chosen: Option<&KeyframeValue> = None;
    for k in &track.keyframes {
        if k.time_secs <= t + 1e-9 {
            chosen = Some(&k.value);
        }
    }
    match chosen.or_else(|| track.keyframes.first().map(|k| &k.value))? {
        KeyframeValue::Annotation { text, offset, visible } if *visible && !text.is_empty() => Some(EvaluatedAnnotation {
            target: track.target.clone(),
            text: text.clone(),
            offset: *offset,
        }),
        _ => None,
    }
}

fn eval_isolate_track(track: &AnimationTrack, t: f64) -> Option<Option<u64>> {
    if t < track.start_secs - 1e-6 || t > track.end_secs + 1e-6 {
        return None;
    }
    let mut chosen: Option<&KeyframeValue> = None;
    for k in &track.keyframes {
        if k.time_secs <= t + 1e-9 {
            chosen = Some(&k.value);
        }
    }
    match chosen.or_else(|| track.keyframes.first().map(|k| &k.value))? {
        KeyframeValue::Isolate { occurrence, active } if *active => {
            let occ = occurrence.or(match track.target {
                AnimTarget::Occurrence { id } => Some(id),
                _ => None,
            });
            Some(occ)
        }
        _ => None,
    }
}

fn eval_visibility_track(track: &AnimationTrack, t: f64) -> Option<bool> {
    let mut visible = None;
    for k in &track.keyframes {
        if k.time_secs <= t + 1e-9 {
            if let KeyframeValue::Visibility { visible: v } = k.value {
                visible = Some(v);
            }
        }
    }
    visible.or_else(|| match track.keyframes.first()?.value {
        KeyframeValue::Visibility { visible: v } => Some(v),
        _ => None,
    })
}

fn eval_translation_track(track: &AnimationTrack, t: f64) -> Option<Vec3> {
    let (k0, k1, e) = key_pair(&track.keyframes, t)?;
    let KeyframeValue::Translation { offset: o0 } = k0.value else { return None };
    match k1.map(|k| &k.value) {
        Some(KeyframeValue::Translation { offset: o1 }) => Some(am::lerp_vec3(o0, *o1, e)),
        _ => Some(o0),
    }
}

fn eval_scale_track(track: &AnimationTrack, t: f64) -> Option<Vec3> {
    let (k0, k1, e) = key_pair(&track.keyframes, t)?;
    let KeyframeValue::Scale { factor: s0 } = k0.value else { return None };
    match k1.map(|k| &k.value) {
        Some(KeyframeValue::Scale { factor: s1 }) => Some(am::lerp_vec3(s0, *s1, e)),
        _ => Some(s0),
    }
}

fn eval_rotation_track(track: &AnimationTrack, t: f64, seq_duration: f64) -> Option<(Vec3, f64, Vec3)> {
    if let Some(spin) = &track.spin {
        let start = track.start_secs;
        let end = if track.end_secs > start + 1e-6 { track.end_secs } else { seq_duration.max(start + 0.1) };
        let span = (end - start).max(1e-6);
        let u = if spin.continuous {
            ((t - start) / span).max(0.0)
        } else {
            spin.interp.apply(((t - start) / span).clamp(0.0, 1.0))
        };
        let sign = if spin.reverse { -1.0 } else { 1.0 };
        let total_deg = if spin.revolutions.abs() > 1e-6 { spin.revolutions * 360.0 } else { spin.angle_deg };
        return Some((spin.axis, (total_deg * u * sign).to_radians(), spin.pivot));
    }
    let (k0, k1, e) = key_pair(&track.keyframes, t)?;
    let KeyframeValue::Rotation { axis: a0, angle_deg: d0, pivot: p0 } = k0.value else { return None };
    match k1.map(|k| &k.value) {
        Some(KeyframeValue::Rotation { axis: _, angle_deg: d1, pivot: p1 }) => {
            Some((a0, (d0 + (d1 - d0) * e).to_radians(), am::lerp_vec3(p0, *p1, e)))
        }
        _ => Some((a0, d0.to_radians(), p0)),
    }
}

fn eval_transform_track(track: &AnimationTrack, t: f64) -> Option<(Vec3, Vec3, f64, Vec3, Vec3)> {
    let (k0, k1, e) = key_pair(&track.keyframes, t)?;
    let KeyframeValue::Transform { translation: t0, axis: a0, angle_deg: d0, pivot: p0, scale: s0 } = k0.value else {
        return None;
    };
    match k1.map(|k| &k.value) {
        Some(KeyframeValue::Transform { translation: t1, axis: _, angle_deg: d1, pivot: p1, scale: s1 }) => {
            Some((am::lerp_vec3(t0, *t1, e), a0, (d0 + (d1 - d0) * e).to_radians(), am::lerp_vec3(p0, *p1, e), am::lerp_vec3(s0, *s1, e)))
        }
        _ => Some((t0, a0, d0.to_radians(), p0, s0)),
    }
}

fn eval_camera_track(
    session: &Session,
    track: &AnimationTrack,
    path: Option<&CameraPath>,
    t: f64,
    seq_duration: f64,
    fallback: &Camera,
    z_up: bool,
) -> Option<Camera> {
    let lim = std::f64::consts::FRAC_PI_2 - 1e-5;
    if let Some(cp) = path {
        let pts = &cp.sampled_points;
        if pts.len() >= 2 {
            let start = track.start_secs;
            let end = if track.end_secs > start + 1e-6 { track.end_secs } else { seq_duration.max(start + 0.1) };
            let span = (end - start).max(1e-6);
            let raw_u = ((t - start) / span * cp.speed.max(0.01)).clamp(0.0, 1.0);
            let key_u = key_pair(&track.keyframes, t).and_then(|(k0, k1, e)| match (&k0.value, k1.map(|k| &k.value)) {
                (KeyframeValue::Camera { path_u: Some(u0), .. }, Some(KeyframeValue::Camera { path_u: Some(u1), .. })) => {
                    Some(u0 + (u1 - u0) * e)
                }
                (KeyframeValue::Camera { path_u: Some(u0), .. }, _) => Some(*u0),
                _ => None,
            });
            let norm_u = key_u.unwrap_or(raw_u).clamp(0.0, 1.0);
            let u = (cp.start_u + (cp.end_u - cp.start_u) * norm_u).clamp(0.0, 1.0);
            if let Some((eye, tangent)) = am::sample_polyline_at(pts, u) {
                let target = match &cp.follow_mode {
                    CameraFollowMode::FollowPath => {
                        let look_dist = (am::polyline_length(pts) * 0.1).clamp(10.0, 500.0);
                        eye + tangent * look_dist
                    }
                    CameraFollowMode::LookAtTarget { target, occurrence } => {
                        occurrence.and_then(|id| occurrence_world_center(session, id)).unwrap_or(*target)
                    }
                    CameraFollowMode::FixedTarget { target } => *target,
                    CameraFollowMode::FreeCamera => {
                        // Fall back to keyframes if present, else aim along tangent.
                        let look_dist = 100.0;
                        eye + tangent * look_dist
                    }
                };
                if let Some((yaw, pitch, distance)) = am::look_at_angles(eye, target, z_up, Some(fallback.yaw)) {
                    let fov = if cp.orthographic { 0.0 } else { cp.fov_deg.clamp(5.0, 120.0).to_radians() };
                    return Some(Camera {
                        target,
                        yaw,
                        pitch: pitch.clamp(-lim, lim),
                        roll: cp.roll_deg.to_radians(),
                        distance: distance.max(1e-2),
                        fov,
                        up: fallback.up,
                        frame: fallback.frame,
                    });
                }
            }
        }
    }

    let (k0, k1, e) = key_pair(&track.keyframes, t)?;
    let KeyframeValue::Camera { target: t0, yaw: y0, pitch: p0, roll: r0, distance: d0, fov: f0, orthographic: o0, .. } = k0.value else {
        return None;
    };
    Some(match k1.map(|k| &k.value) {
        Some(KeyframeValue::Camera { target: t1, yaw: y1, pitch: p1, roll: r1, distance: d1, fov: f1, orthographic: o1, .. }) => {
            let yaw = y0 + (y1 - y0) * e;
            let ortho = if e < 0.5 { o0 } else { *o1 };
            Camera {
                target: am::lerp_vec3(t0, *t1, e),
                yaw,
                pitch: (p0 + (p1 - p0) * e).clamp(-lim, lim),
                roll: r0 + (r1 - r0) * e,
                distance: (d0 + (d1 - d0) * e).max(1e-2),
                fov: if ortho { 0.0 } else { (f0 + (f1 - f0) * e).clamp(0.0, 2.8) },
                up: fallback.up,
                frame: fallback.frame,
            }
        }
        _ => Camera {
            target: t0,
            yaw: y0,
            pitch: p0.clamp(-lim, lim),
            roll: r0,
            distance: d0.max(1e-2),
            fov: if o0 { 0.0 } else { f0.clamp(0.0, 2.8) },
            up: fallback.up,
            frame: fallback.frame,
        },
    })
}

/// Extract a continuous world-space polyline from a CAD sketch without modifying it.
pub fn extract_sketch_path(session: &Session, sketch_id: u64, curve_indices: &[usize], reverse: bool) -> Result<Vec<Vec3>> {
    let state = session.model.state();
    let solved = state
        .sketches
        .iter()
        .find(|s| s.feature == sketch_id)
        .ok_or_else(|| EngineError::BadParams { cmd: "animation.camera_path.from_sketch".into(), msg: format!("no solved sketch with id {sketch_id}") })?;
    let mut parts: Vec<Vec<Vec3>> = Vec::new();
    for i in 0..solved.sketch.curves.len() {
        if !curve_indices.is_empty() && !curve_indices.contains(&i) {
            continue;
        }
        let Some(curve) = solved.sketch.curves.get(i) else { continue };
        if curve.construction {
            continue;
        }
        for seg_pts in crate::view::world_curve_parts(&solved.sketch, i, &solved.plane) {
            if seg_pts.len() >= 2 {
                parts.push(seg_pts);
            }
        }
    }
    if parts.is_empty() {
        return Err(EngineError::BadParams {
            cmd: "animation.camera_path.from_sketch".into(),
            msg: format!("sketch {sketch_id} has no non-construction curves to use as a camera path"),
        });
    }
    let mut chained = chain_polylines(parts);
    if reverse {
        chained.reverse();
    }
    Ok(chained)
}

/// Chain unordered curve segments end-to-end into one smooth trajectory.
fn chain_polylines(mut parts: Vec<Vec<Vec3>>) -> Vec<Vec3> {
    let Some(mut out) = parts.first().cloned() else { return Vec::new() };
    parts.remove(0);
    while !parts.is_empty() {
        let Some(end) = out.last().copied() else { break };
        let mut best_idx = 0usize;
        let mut best_dist = f64::INFINITY;
        let mut best_rev = false;
        for (i, seg) in parts.iter().enumerate() {
            if let Some(s) = seg.first() {
                let d = am::vec3_dist(end, *s);
                if d < best_dist {
                    best_dist = d;
                    best_idx = i;
                    best_rev = false;
                }
            }
            if let Some(e) = seg.last() {
                let d = am::vec3_dist(end, *e);
                if d < best_dist {
                    best_dist = d;
                    best_idx = i;
                    best_rev = true;
                }
            }
        }
        let mut next = parts.swap_remove(best_idx);
        if best_rev {
            next.reverse();
        }
        if best_dist < 1e-3 && next.len() > 1 {
            out.extend_from_slice(&next[1..]);
        } else {
            out.extend(next);
        }
    }
    out
}

/// Extract a polyline from the nearest edge of a named body.
pub fn extract_edge_path(session: &Session, body_name: &str, point_hint: Vec3, reverse: bool) -> Result<Vec<Vec3>> {
    let st = session.world_state()?;
    let body = st
        .bodies
        .iter()
        .find(|b| b.name == body_name)
        .ok_or_else(|| EngineError::BadParams { cmd: "animation.camera_path.from_edge".into(), msg: format!("no body `{body_name}`") })?;
    let mut best_pts: Option<Vec<Vec3>> = None;
    let mut best_dist = f64::INFINITY;
    let edges = body.body.edge_polylines(0.1).map_err(|e| EngineError::BadParams {
        cmd: "animation.camera_path.from_edge".into(),
        msg: format!("failed to sample edges of `{body_name}`: {e}"),
    })?;
    for edge_pts in edges {
        if edge_pts.len() < 2 {
            continue;
        }
        let d = edge_pts.iter().map(|p| am::vec3_dist(*p, point_hint)).fold(f64::INFINITY, f64::min);
        if d < best_dist {
            best_dist = d;
            best_pts = Some(edge_pts);
        }
    }
    let mut pts = best_pts.ok_or_else(|| EngineError::BadParams {
        cmd: "animation.camera_path.from_edge".into(),
        msg: format!("body `{body_name}` has no sampleable edges"),
    })?;
    if reverse {
        pts.reverse();
    }
    Ok(pts)
}

/// Refresh cached polylines for every camera path in `seq` that references live CAD geometry.
pub fn refresh_camera_paths(session: &Session, seq: &mut AnimationSequence, z_up: bool) {
    for cp in &mut seq.camera_paths {
        match &cp.source {
            CameraPathSource::ControlPoints { .. } | CameraPathSource::Orbit { .. } => cp.refresh_local_samples(z_up),
            CameraPathSource::Sketch { sketch_id, curve_indices, reverse } => {
                if let Ok(pts) = extract_sketch_path(session, *sketch_id, curve_indices, *reverse) {
                    cp.sampled_points = pts;
                }
            }
            CameraPathSource::Edge { body_name, point_hint, reverse } => {
                if let Ok(pts) = extract_edge_path(session, body_name, *point_hint, *reverse) {
                    cp.sampled_points = pts;
                }
            }
        }
    }
}

/// Bounding-box centre of an occurrence in world space.
pub fn occurrence_world_center(session: &Session, occ_id: u64) -> Option<Vec3> {
    let st = session.model.state();
    let mut acc = Aabb3::EMPTY;
    for (comp, path, m) in session.doc.placements() {
        if comp == 0 || !path.contains(&occ_id) {
            continue;
        }
        for b in st.bodies.iter().filter(|b| session.doc.model_body_component(b) == comp) {
            let frame = session.doc.model_body_offset(b).map(|off| tanit_doc::mat_mul(&m, off)).unwrap_or(m);
            if let Ok(placed) = tanit_kernel::transform_matrix(&b.body, frame) {
                if let Ok(bb) = placed.exact_bounds() {
                    if !bb.is_empty() {
                        acc = acc.union(&bb);
                    }
                }
            }
        }
    }
    if acc.is_empty() { None } else { Some(acc.center()) }
}

/// Overall world bounding box of the model (falling back to a reasonable default box).
pub fn model_bounds(session: &Session) -> Aabb3 {
    crate::view::bounds(session).ok().filter(|b| !b.is_empty()).unwrap_or_else(|| Aabb3 {
        min: Vec3::new(-50.0, -50.0, -50.0),
        max: Vec3::new(50.0, 50.0, 50.0),
    })
}

/// Generate an automatic, editable [`ExplosionConfig`] from the session's assembly structure.
pub fn generate_explosion(
    session: &Session,
    id: u64,
    name: String,
    direction_mode: ExplosionDirectionMode,
    distance_scale: f64,
    sequential: bool,
    reverse: bool,
) -> Result<ExplosionConfig> {
    let st = session.model.state();
    let mut groups: BTreeMap<u64, Aabb3> = BTreeMap::new();
    let mut placed: Vec<(Vec<u64>, Aabb3)> = Vec::new();
    for (comp, path, m) in session.doc.placements() {
        if comp == 0 || path.is_empty() {
            continue;
        }
        for b in st.bodies.iter().filter(|b| session.doc.model_body_component(b) == comp) {
            let frame = session.doc.model_body_offset(b).map(|off| tanit_doc::mat_mul(&m, off)).unwrap_or(m);
            if let Ok(body) = tanit_kernel::transform_matrix(&b.body, frame) {
                if let Ok(bb) = body.exact_bounds() {
                    if !bb.is_empty() {
                        placed.push((path.clone(), bb));
                    }
                }
            }
        }
    }
    if let Some((first, _)) = placed.first() {
        let depth = first.iter().enumerate().take_while(|(i, id)| placed.iter().all(|(p, _)| p.get(*i) == Some(*id))).count();
        for (path, bb) in &placed {
            if let Some(occ) = path.get(depth) {
                let entry = groups.entry(*occ).or_insert(Aabb3::EMPTY);
                *entry = entry.union(bb);
            }
        }
    }
    let overall = model_bounds(session);
    let asm_center = overall.center();
    let span = overall.max - overall.min;
    let base_dist = (am::vec3_len(span) * 0.45).max(20.0);

    let mut moves = Vec::new();
    let mut order = 0usize;
    if groups.is_empty() {
        // Fallback: enumerate top-level occurrences evenly so user can still edit vectors.
        for occ in session.doc.occurrences.iter().filter(|o| o.parent == 0) {
            let dir = match direction_mode {
                ExplosionDirectionMode::AxialX => Vec3::X,
                ExplosionDirectionMode::AxialY => Vec3::Y,
                ExplosionDirectionMode::AxialZ => Vec3::Z,
                ExplosionDirectionMode::Radial | ExplosionDirectionMode::Custom => am::auto_explode_direction(Vec3::ZERO, Vec3::ZERO, order),
            };
            moves.push(ExplosionMove { occurrence: occ.id, direction: dir, distance: base_dist * 0.5, order, start_u: 0.0, end_u: 1.0 });
            order += 1;
        }
    } else {
        for (occ_id, bb) in groups {
            let c = bb.center();
            let raw_dir = match direction_mode {
                ExplosionDirectionMode::AxialX => {
                    if c.x >= asm_center.x { Vec3::X } else { Vec3::new(-1.0, 0.0, 0.0) }
                }
                ExplosionDirectionMode::AxialY => {
                    if c.y >= asm_center.y { Vec3::Y } else { Vec3::new(0.0, -1.0, 0.0) }
                }
                ExplosionDirectionMode::AxialZ => {
                    if c.z >= asm_center.z { Vec3::Z } else { Vec3::new(0.0, 0.0, -1.0) }
                }
                ExplosionDirectionMode::Radial | ExplosionDirectionMode::Custom => am::auto_explode_direction(c, asm_center, order),
            };
            let dist_from_center = am::vec3_dist(c, asm_center);
            let distance = (dist_from_center * 0.9).max(base_dist * 0.35);
            moves.push(ExplosionMove { occurrence: occ_id, direction: raw_dir, distance, order, start_u: 0.0, end_u: 1.0 });
            order += 1;
        }
    }

    Ok(ExplosionConfig {
        id,
        name,
        distance_scale: if distance_scale.is_finite() { distance_scale.clamp(0.05, 100.0) } else { 1.0 },
        sequential,
        reverse,
        direction_mode,
        interp: InterpMode::Smooth,
        moves,
    })
}

/// Build an editable [`AnimationSequence`] from one of the 9 built-in presets.
pub fn build_preset_sequence(
    session: &Session,
    preset: AnimationPreset,
    fallback_cam: &Camera,
    mut alloc_id: impl FnMut() -> Result<u64>,
) -> Result<AnimationSequence> {
    let seq_id = alloc_id()?;
    let bb = model_bounds(session);
    let center = bb.center();
    let diag = am::vec3_len(bb.max - bb.min).max(40.0);
    let z_up = fallback_cam.up == UpAxis::Z;
    let orbit_radius = diag * 1.65;
    let fov_deg = if fallback_cam.fov > 0.01 { fallback_cam.fov.to_degrees().clamp(15.0, 80.0) } else { 35.0 };

    let mut seq = AnimationSequence {
        id: seq_id,
        name: preset.label().to_string(),
        duration_secs: 6.0,
        fps: 30.0,
        looping: matches!(preset, AnimationPreset::Rotation360 | AnimationPreset::OrbitCamera),
        tracks: Vec::new(),
        camera_paths: Vec::new(),
        explosions: Vec::new(),
        markers: Vec::new(),
        script: String::new(),
        export: ExportSettings::default(),
    };

    let make_orbit_track = |name: &str, sweep: f64, h0: f64, h1: f64, dur: f64, alloc: &mut dyn FnMut() -> Result<u64>| -> Result<(CameraPath, AnimationTrack)> {
        let path_id = alloc()?;
        let mut path = CameraPath {
            id: path_id,
            name: format!("{name} Path"),
            source: CameraPathSource::Orbit {
                center,
                radius: orbit_radius,
                start_angle_deg: 30.0,
                sweep_deg: sweep,
                height_start: h0,
                height_end: h1,
            },
            follow_mode: CameraFollowMode::LookAtTarget { target: center, occurrence: None },
            roll_deg: 0.0,
            speed: 1.0,
            start_u: 0.0,
            end_u: 1.0,
            fov_deg,
            orthographic: false,
            visible: true,
            sampled_points: Vec::new(),
        };
        path.refresh_local_samples(z_up);
        let track = AnimationTrack {
            id: alloc()?,
            name: name.to_string(),
            kind: TrackKind::Camera,
            target: AnimTarget::Camera,
            visible: true,
            locked: false,
            muted: false,
            speed: 1.0,
            start_secs: 0.0,
            end_secs: dur,
            color_index: 0,
            keyframes: vec![
                Keyframe {
                    id: alloc()?,
                    time_secs: 0.0,
                    interp: InterpMode::EaseInOut,
                    value: KeyframeValue::Camera {
                        target: center,
                        yaw: fallback_cam.yaw,
                        pitch: fallback_cam.pitch,
                        roll: 0.0,
                        distance: orbit_radius,
                        fov: fov_deg.to_radians(),
                        orthographic: false,
                        path_u: Some(0.0),
                    },
                },
                Keyframe {
                    id: alloc()?,
                    time_secs: dur,
                    interp: InterpMode::EaseInOut,
                    value: KeyframeValue::Camera {
                        target: center,
                        yaw: fallback_cam.yaw + sweep.to_radians(),
                        pitch: fallback_cam.pitch,
                        roll: 0.0,
                        distance: orbit_radius,
                        fov: fov_deg.to_radians(),
                        orthographic: false,
                        path_u: Some(1.0),
                    },
                },
            ],
            camera_path_id: Some(path_id),
            spin: None,
        };
        Ok((path, track))
    };

    match preset {
        AnimationPreset::ProductShowcase => {
            seq.duration_secs = 8.0;
            let (p, t) = make_orbit_track("Showcase Camera", 360.0, diag * 0.45, diag * 0.25, 8.0, &mut alloc_id)?;
            seq.camera_paths.push(p);
            seq.tracks.push(t);
        }
        AnimationPreset::OrbitCamera => {
            seq.duration_secs = 6.0;
            let (p, t) = make_orbit_track("Orbit Camera", 360.0, diag * 0.35, diag * 0.35, 6.0, &mut alloc_id)?;
            seq.camera_paths.push(p);
            seq.tracks.push(t);
        }
        AnimationPreset::Rotation360 => {
            seq.duration_secs = 5.0;
            let axis = if z_up { Vec3::Z } else { Vec3::Y };
            seq.tracks.push(AnimationTrack {
                id: alloc_id()?,
                name: "360° Spin".into(),
                kind: TrackKind::Rotation,
                target: AnimTarget::Assembly,
                visible: true,
                locked: false,
                muted: false,
                speed: 1.0,
                start_secs: 0.0,
                end_secs: 5.0,
                color_index: 2,
                keyframes: Vec::new(),
                camera_path_id: None,
                spin: Some(SpinConfig {
                    axis,
                    pivot: center,
                    angle_deg: 360.0,
                    revolutions: 1.0,
                    continuous: false,
                    reverse: false,
                    interp: InterpMode::Linear,
                }),
            });
        }
        AnimationPreset::AssemblyExplosion | AnimationPreset::AssemblyReassembly => {
            let reverse = preset == AnimationPreset::AssemblyReassembly;
            seq.duration_secs = 5.0;
            let exp_id = alloc_id()?;
            let cfg = generate_explosion(session, exp_id, if reverse { "Reassembly".into() } else { "Explosion".into() }, ExplosionDirectionMode::Radial, 1.0, false, reverse)?;
            seq.explosions.push(cfg);
            seq.tracks.push(AnimationTrack {
                id: alloc_id()?,
                name: if reverse { "Reassemble".into() } else { "Explode".into() },
                kind: TrackKind::Explosion,
                target: AnimTarget::Explosion { id: exp_id },
                visible: true,
                locked: false,
                muted: false,
                speed: 1.0,
                start_secs: 0.4,
                end_secs: 4.6,
                color_index: 4,
                keyframes: vec![
                    Keyframe { id: alloc_id()?, time_secs: 0.4, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: 0.0 } },
                    Keyframe { id: alloc_id()?, time_secs: 4.6, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: 1.0 } },
                ],
                camera_path_id: None,
                spin: None,
            });
        }
        AnimationPreset::CameraFlythrough => {
            seq.duration_secs = 7.0;
            let path_id = alloc_id()?;
            let pts = vec![
                center + Vec3::new(-orbit_radius, -orbit_radius * 0.6, diag * 0.8),
                center + Vec3::new(-orbit_radius * 0.4, -orbit_radius * 0.9, diag * 0.25),
                center + Vec3::new(orbit_radius * 0.6, -orbit_radius * 0.7, diag * 0.2),
                center + Vec3::new(orbit_radius * 0.9, orbit_radius * 0.4, diag * 0.55),
            ];
            let mut path = CameraPath {
                id: path_id,
                name: "Flythrough Path".into(),
                source: CameraPathSource::ControlPoints { points: pts, closed: false, tension: 0.5 },
                follow_mode: CameraFollowMode::LookAtTarget { target: center, occurrence: None },
                roll_deg: 0.0,
                speed: 1.0,
                start_u: 0.0,
                end_u: 1.0,
                fov_deg,
                orthographic: false,
                visible: true,
                sampled_points: Vec::new(),
            };
            path.refresh_local_samples(z_up);
            seq.camera_paths.push(path);
            seq.tracks.push(AnimationTrack {
                id: alloc_id()?,
                name: "Flythrough Camera".into(),
                kind: TrackKind::Camera,
                target: AnimTarget::Camera,
                visible: true,
                locked: false,
                muted: false,
                speed: 1.0,
                start_secs: 0.0,
                end_secs: 7.0,
                color_index: 0,
                keyframes: vec![
                    Keyframe {
                        id: alloc_id()?,
                        time_secs: 0.0,
                        interp: InterpMode::Smooth,
                        value: KeyframeValue::Camera { target: center, yaw: fallback_cam.yaw, pitch: fallback_cam.pitch, roll: 0.0, distance: orbit_radius, fov: fov_deg.to_radians(), orthographic: false, path_u: Some(0.0) },
                    },
                    Keyframe {
                        id: alloc_id()?,
                        time_secs: 7.0,
                        interp: InterpMode::Smooth,
                        value: KeyframeValue::Camera { target: center, yaw: fallback_cam.yaw, pitch: fallback_cam.pitch, roll: 0.0, distance: orbit_radius, fov: fov_deg.to_radians(), orthographic: false, path_u: Some(1.0) },
                    },
                ],
                camera_path_id: Some(path_id),
                spin: None,
            });
        }
        AnimationPreset::TechnicalDemo => {
            seq.duration_secs = 10.0;
            let (p, t) = make_orbit_track("Demo Camera", 240.0, diag * 0.4, diag * 0.5, 10.0, &mut alloc_id)?;
            seq.camera_paths.push(p);
            seq.tracks.push(t);
            let exp_id = alloc_id()?;
            let cfg = generate_explosion(session, exp_id, "Tech Explode".into(), ExplosionDirectionMode::Radial, 1.0, true, false)?;
            seq.explosions.push(cfg);
            seq.tracks.push(AnimationTrack {
                id: alloc_id()?,
                name: "Explode & Reassemble".into(),
                kind: TrackKind::Explosion,
                target: AnimTarget::Explosion { id: exp_id },
                visible: true,
                locked: false,
                muted: false,
                speed: 1.0,
                start_secs: 1.0,
                end_secs: 9.0,
                color_index: 4,
                keyframes: vec![
                    Keyframe { id: alloc_id()?, time_secs: 1.0, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: 0.0 } },
                    Keyframe { id: alloc_id()?, time_secs: 4.0, interp: InterpMode::Linear, value: KeyframeValue::Scalar { value: 1.0 } },
                    Keyframe { id: alloc_id()?, time_secs: 6.0, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: 1.0 } },
                    Keyframe { id: alloc_id()?, time_secs: 9.0, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: 0.0 } },
                ],
                camera_path_id: None,
                spin: None,
            });
        }
        AnimationPreset::PartByPart => {
            let occs: Vec<(u64, String)> = session.doc.occurrences.iter().map(|o| (o.id, o.name.clone())).collect();
            let count = occs.len().max(1);
            let dur = (count as f64 * 1.2).clamp(4.0, 30.0);
            seq.duration_secs = dur;
            let step = dur / count as f64;
            for (i, (occ_id, name)) in occs.into_iter().enumerate() {
                let appear = i as f64 * step;
                seq.tracks.push(AnimationTrack {
                    id: alloc_id()?,
                    name: format!("Show {name}"),
                    kind: TrackKind::Visibility,
                    target: AnimTarget::Occurrence { id: occ_id },
                    visible: true,
                    locked: false,
                    muted: false,
                    speed: 1.0,
                    start_secs: 0.0,
                    end_secs: dur,
                    color_index: ((i + 1) % 6) as u8,
                    keyframes: vec![
                        Keyframe { id: alloc_id()?, time_secs: 0.0, interp: InterpMode::Step, value: KeyframeValue::Visibility { visible: i == 0 } },
                        Keyframe { id: alloc_id()?, time_secs: appear, interp: InterpMode::Step, value: KeyframeValue::Visibility { visible: true } },
                    ],
                    camera_path_id: None,
                    spin: None,
                });
                if i > 0 {
                    seq.tracks.push(AnimationTrack {
                        id: alloc_id()?,
                        name: format!("Slide {name}"),
                        kind: TrackKind::Translation,
                        target: AnimTarget::Occurrence { id: occ_id },
                        visible: true,
                        locked: false,
                        muted: false,
                        speed: 1.0,
                        start_secs: appear,
                        end_secs: (appear + step * 0.8).min(dur),
                        color_index: ((i + 3) % 6) as u8,
                        keyframes: vec![
                            Keyframe { id: alloc_id()?, time_secs: appear, interp: InterpMode::EaseOut, value: KeyframeValue::Translation { offset: Vec3::new(0.0, 0.0, diag * 0.45) } },
                            Keyframe { id: alloc_id()?, time_secs: (appear + step * 0.8).min(dur), interp: InterpMode::EaseOut, value: KeyframeValue::Translation { offset: Vec3::ZERO } },
                        ],
                        camera_path_id: None,
                        spin: None,
                    });
                }
            }
        }
        AnimationPreset::EngineeringInspection => {
            seq.duration_secs = 8.0;
            let shots = [
                (0.0, 0.78, 0.55, false),
                (2.0, 0.0, 0.0, true),
                (4.0, std::f64::consts::FRAC_PI_2, 0.0, true),
                (6.0, 0.0, 1.35, true),
                (8.0, 0.78, 0.55, false),
            ];
            let kfs: Result<Vec<Keyframe>> = shots
                .iter()
                .map(|&(time, yaw, pitch, ortho)| {
                    Ok(Keyframe {
                        id: alloc_id()?,
                        time_secs: time,
                        interp: InterpMode::EaseInOut,
                        value: KeyframeValue::Camera {
                            target: center,
                            yaw,
                            pitch,
                            roll: 0.0,
                            distance: orbit_radius,
                            fov: fov_deg.to_radians(),
                            orthographic: ortho,
                            path_u: None,
                        },
                    })
                })
                .collect();
            seq.tracks.push(AnimationTrack {
                id: alloc_id()?,
                name: "Inspection Views".into(),
                kind: TrackKind::Camera,
                target: AnimTarget::Camera,
                visible: true,
                locked: false,
                muted: false,
                speed: 1.0,
                start_secs: 0.0,
                end_secs: 8.0,
                color_index: 1,
                keyframes: kfs?,
                camera_path_id: None,
                spin: None,
            });
        }
        AnimationPreset::FullHistoryBuild => {
            seq.duration_secs = 8.0;
            let (p, t) = make_orbit_track("History Camera", 180.0, diag * 0.4, diag * 0.3, 8.0, &mut alloc_id)?;
            seq.camera_paths.push(p);
            seq.tracks.push(t);
            seq.tracks.push(AnimationTrack {
                id: alloc_id()?,
                name: "CAD History Build-Up".into(),
                kind: TrackKind::HistoryBuild,
                target: AnimTarget::Assembly,
                visible: true,
                locked: false,
                muted: false,
                speed: 1.0,
                start_secs: 0.0,
                end_secs: 7.5,
                color_index: 2,
                keyframes: vec![
                    Keyframe { id: alloc_id()?, time_secs: 0.0, interp: InterpMode::Linear, value: KeyframeValue::Scalar { value: 0.0 } },
                    Keyframe { id: alloc_id()?, time_secs: 7.5, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: 1.0 } },
                ],
                camera_path_id: None,
                spin: None,
            });
            seq.markers.push(TimelineMarker { id: alloc_id()?, time_secs: 0.0, label: "Sketch".into() });
            seq.markers.push(TimelineMarker { id: alloc_id()?, time_secs: 7.5, label: "Complete".into() });
        }
        AnimationPreset::EngineeringPipeline => {
            let script = default_pipeline_script();
            seq = compile_script(session, &script, fallback_cam, seq.id, "Full Pipeline", alloc_id)?;
        }
    }

    Ok(seq)
}

/// Ready-to-run animation-by-code template showing the complete engineering story.
pub fn default_pipeline_script() -> String {
    [
        "# TANIT Animation Script",
        "# Story: History Build -> Orbit -> Explode + Annotations -> Isolate -> Mesh -> FEM SIM -> Assembly",
        "duration 16.0",
        "fps 30",
        "marker 0.0 \"History\"",
        "marker 3.0 \"Orbit\"",
        "marker 5.5 \"Explode\"",
        "marker 8.5 \"SIM Analysis\"",
        "marker 13.0 \"Reassemble\"",
        "orbit 0.0 -> 16.0 radius=1.7 height=0.35 sweep=360",
        "history 0.0 -> 3.0 from=0 to=100",
        "explode 5.0 -> 7.5 mode=radial scale=1.1",
        "annotate 5.5 -> 8.2 part=0 \"Primary Component\"",
        "isolate 8.2 -> 12.2 part=0",
        "sim 8.2 -> 9.2 mode=mesh warp=0.0",
        "sim 9.2 -> 11.8 mode=stress warp=1.0",
        "sim 11.8 -> 12.4 mode=off warp=0.0",
        "explode 12.8 -> 15.5 from=1.0 to=0.0",
    ]
    .join("\n")
}

/// Second built-in script template focused on CFD / Thermal visualization.
pub fn cfd_script_template() -> String {
    [
        "# CFD & Thermal Presentation Script",
        "duration 12.0",
        "fps 30",
        "marker 0.0 \"Mesh\"",
        "marker 3.0 \"Velocity\"",
        "marker 6.5 \"Pressure\"",
        "marker 9.5 \"Temperature\"",
        "orbit 0.0 -> 12.0 radius=1.6 height=0.4 sweep=270",
        "sim 0.0 -> 3.0 mode=mesh warp=0.0",
        "sim 3.0 -> 6.5 mode=velocity warp=0.0",
        "sim 6.5 -> 9.5 mode=pressure warp=0.0",
        "sim 9.5 -> 11.5 mode=temperature warp=0.0",
        "sim 11.5 -> 12.0 mode=off warp=0.0",
    ]
    .join("\n")
}

/// Compile a human-readable TANIT animation script into a fully editable [`AnimationSequence`].
pub fn compile_script(
    session: &Session,
    script: &str,
    fallback_cam: &Camera,
    seq_id: u64,
    name: &str,
    mut alloc_id: impl FnMut() -> Result<u64>,
) -> Result<AnimationSequence> {
    let bb = model_bounds(session);
    let center = bb.center();
    let diag = am::vec3_len(bb.max - bb.min).max(40.0);
    let z_up = fallback_cam.up == UpAxis::Z;
    let fov_deg = if fallback_cam.fov > 0.01 { fallback_cam.fov.to_degrees().clamp(15.0, 80.0) } else { 35.0 };

    let mut seq = AnimationSequence {
        id: seq_id,
        name: name.to_string(),
        duration_secs: 10.0,
        fps: 30.0,
        looping: false,
        tracks: Vec::new(),
        camera_paths: Vec::new(),
        explosions: Vec::new(),
        markers: Vec::new(),
        script: script.to_string(),
        export: ExportSettings::default(),
    };

    let parse_kv = |tokens: &[&str], key: &str| -> Option<String> {
        let prefix = format!("{key}=");
        tokens.iter().find_map(|tok| tok.strip_prefix(&prefix).map(str::to_string))
    };
    let parse_range = |tokens: &[&str], default_end: f64| -> (f64, f64) {
        let t0 = tokens.get(1).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0).max(0.0);
        let t1 = if tokens.get(2) == Some(&"->") {
            tokens.get(3).and_then(|s| s.parse::<f64>().ok()).unwrap_or(default_end)
        } else {
            tokens.get(2).and_then(|s| s.parse::<f64>().ok()).unwrap_or(default_end)
        };
        (t0, t1.max(t0 + 0.05))
    };
    let resolve_part = |idx: usize| -> Option<u64> { session.doc.occurrences.get(idx).map(|o| o.id) };

    let mut sim_track_id: Option<u64> = None;
    let mut exp_id_opt: Option<u64> = None;

    for raw_line in script.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(&cmd) = tokens.first() else { continue };
        match cmd.to_ascii_lowercase().as_str() {
            "duration" => {
                if let Some(d) = tokens.get(1).and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite()) {
                    seq.duration_secs = d.clamp(0.5, 3600.0);
                }
            }
            "fps" => {
                if let Some(f) = tokens.get(1).and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite()) {
                    seq.fps = f.clamp(1.0, 120.0);
                }
            }
            "loop" => {
                seq.looping = tokens.get(1).is_none_or(|s| !matches!(s.to_ascii_lowercase().as_str(), "false" | "0" | "off"));
            }
            "marker" => {
                let t = tokens.get(1).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0).max(0.0);
                let label = line
                    .split_once('"')
                    .and_then(|(_, rest)| rest.split_once('"').map(|(l, _)| l))
                    .unwrap_or("Marker")
                    .to_string();
                seq.markers.push(TimelineMarker { id: alloc_id()?, time_secs: t, label });
            }
            "orbit" => {
                let (t0, t1) = parse_range(&tokens, seq.duration_secs);
                let radius_mult = parse_kv(&tokens, "radius").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.65).clamp(0.3, 10.0);
                let height_mult = parse_kv(&tokens, "height").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.35).clamp(-3.0, 5.0);
                let sweep = parse_kv(&tokens, "sweep").and_then(|v| v.parse::<f64>().ok()).unwrap_or(360.0).clamp(-720.0, 720.0);
                let pid = alloc_id()?;
                let r = diag * radius_mult;
                let h = diag * height_mult;
                let mut path = CameraPath {
                    id: pid,
                    name: "Script Orbit".into(),
                    source: CameraPathSource::Orbit {
                        center,
                        radius: r,
                        start_angle_deg: 25.0,
                        sweep_deg: sweep,
                        height_start: h,
                        height_end: h,
                    },
                    follow_mode: CameraFollowMode::LookAtTarget { target: center, occurrence: None },
                    roll_deg: 0.0,
                    speed: 1.0,
                    start_u: 0.0,
                    end_u: 1.0,
                    fov_deg,
                    orthographic: false,
                    visible: true,
                    sampled_points: Vec::new(),
                };
                path.refresh_local_samples(z_up);
                seq.camera_paths.push(path);
                seq.tracks.push(AnimationTrack {
                    id: alloc_id()?,
                    name: "Orbit Camera".into(),
                    kind: TrackKind::Camera,
                    target: AnimTarget::Camera,
                    visible: true,
                    locked: false,
                    muted: false,
                    speed: 1.0,
                    start_secs: t0,
                    end_secs: t1,
                    color_index: 0,
                    keyframes: vec![
                        Keyframe {
                            id: alloc_id()?,
                            time_secs: t0,
                            interp: InterpMode::EaseInOut,
                            value: KeyframeValue::Camera { target: center, yaw: fallback_cam.yaw, pitch: fallback_cam.pitch, roll: 0.0, distance: r, fov: fov_deg.to_radians(), orthographic: false, path_u: Some(0.0) },
                        },
                        Keyframe {
                            id: alloc_id()?,
                            time_secs: t1,
                            interp: InterpMode::EaseInOut,
                            value: KeyframeValue::Camera { target: center, yaw: fallback_cam.yaw + sweep.to_radians(), pitch: fallback_cam.pitch, roll: 0.0, distance: r, fov: fov_deg.to_radians(), orthographic: false, path_u: Some(1.0) },
                        },
                    ],
                    camera_path_id: Some(pid),
                    spin: None,
                });
            }
            "history" => {
                let (t0, t1) = parse_range(&tokens, seq.duration_secs);
                let from = parse_kv(&tokens, "from").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / 100.0;
                let to = parse_kv(&tokens, "to").and_then(|v| v.parse::<f64>().ok()).unwrap_or(100.0) / 100.0;
                seq.tracks.push(AnimationTrack {
                    id: alloc_id()?,
                    name: "History Build-Up".into(),
                    kind: TrackKind::HistoryBuild,
                    target: AnimTarget::Assembly,
                    visible: true,
                    locked: false,
                    muted: false,
                    speed: 1.0,
                    start_secs: t0,
                    end_secs: t1,
                    color_index: 2,
                    keyframes: vec![
                        Keyframe { id: alloc_id()?, time_secs: t0, interp: InterpMode::Linear, value: KeyframeValue::Scalar { value: from.clamp(0.0, 1.0) } },
                        Keyframe { id: alloc_id()?, time_secs: t1, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: to.clamp(0.0, 1.0) } },
                    ],
                    camera_path_id: None,
                    spin: None,
                });
            }
            "explode" => {
                let (t0, t1) = parse_range(&tokens, seq.duration_secs);
                let mode = match parse_kv(&tokens, "mode").as_deref() {
                    Some("axial_x" | "x") => ExplosionDirectionMode::AxialX,
                    Some("axial_y" | "y") => ExplosionDirectionMode::AxialY,
                    Some("axial_z" | "z") => ExplosionDirectionMode::AxialZ,
                    _ => ExplosionDirectionMode::Radial,
                };
                let scale = parse_kv(&tokens, "scale").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0).clamp(0.1, 20.0);
                let from = parse_kv(&tokens, "from").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0).clamp(0.0, 1.0);
                let to = parse_kv(&tokens, "to").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0).clamp(0.0, 1.0);
                let eid = match exp_id_opt {
                    Some(existing) => existing,
                    None => {
                        let new_eid = alloc_id()?;
                        let cfg = generate_explosion(session, new_eid, "Script Explode".into(), mode, scale, false, false)?;
                        seq.explosions.push(cfg);
                        exp_id_opt = Some(new_eid);
                        new_eid
                    }
                };
                seq.tracks.push(AnimationTrack {
                    id: alloc_id()?,
                    name: if to < from { "Reassemble".into() } else { "Explode".into() },
                    kind: TrackKind::Explosion,
                    target: AnimTarget::Explosion { id: eid },
                    visible: true,
                    locked: false,
                    muted: false,
                    speed: 1.0,
                    start_secs: t0,
                    end_secs: t1,
                    color_index: 1,
                    keyframes: vec![
                        Keyframe { id: alloc_id()?, time_secs: t0, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: from } },
                        Keyframe { id: alloc_id()?, time_secs: t1, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: to } },
                    ],
                    camera_path_id: None,
                    spin: None,
                });
            }
            "sim" => {
                let (t0, t1) = parse_range(&tokens, seq.duration_secs);
                let mode = parse_kv(&tokens, "mode").and_then(|m| SimAnimMode::parse(&m)).unwrap_or(SimAnimMode::Stress);
                let warp = parse_kv(&tokens, "warp").and_then(|v| v.parse::<f64>().ok()).unwrap_or(if mode == SimAnimMode::Stress { 1.0 } else { 0.0 }).clamp(0.0, 20.0);
                let show_mesh = mode == SimAnimMode::Mesh || parse_kv(&tokens, "mesh").is_some_and(|v| v == "true" || v == "1");
                let tid = match sim_track_id {
                    Some(id) => id,
                    None => {
                        let id = alloc_id()?;
                        seq.tracks.push(AnimationTrack {
                            id,
                            name: "SIM Results".into(),
                            kind: TrackKind::SimResult,
                            target: AnimTarget::Assembly,
                            visible: true,
                            locked: false,
                            muted: false,
                            speed: 1.0,
                            start_secs: 0.0,
                            end_secs: seq.duration_secs,
                            color_index: 3,
                            keyframes: Vec::new(),
                            camera_path_id: None,
                            spin: None,
                        });
                        sim_track_id = Some(id);
                        id
                    }
                };
                if let Some(tr) = seq.track_mut(tid) {
                    tr.keyframes.push(Keyframe {
                        id: alloc_id()?,
                        time_secs: t0,
                        interp: InterpMode::Step,
                        value: KeyframeValue::SimState {
                            mode,
                            warp_scale: warp,
                            show_mesh,
                            field: mode.field_name().unwrap_or("").to_string(),
                        },
                    });
                    if mode != SimAnimMode::Off && (t1 - t0) > 0.05 {
                        tr.keyframes.push(Keyframe {
                            id: alloc_id()?,
                            time_secs: t1,
                            interp: InterpMode::Step,
                            value: KeyframeValue::SimState {
                                mode: SimAnimMode::Off,
                                warp_scale: 0.0,
                                show_mesh: false,
                                field: String::new(),
                            },
                        });
                    }
                    tr.sort_keyframes();
                }
            }
            "annotate" => {
                let (t0, t1) = parse_range(&tokens, seq.duration_secs);
                let part_idx = parse_kv(&tokens, "part").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                let text = line
                    .split_once('"')
                    .and_then(|(_, rest)| rest.split_once('"').map(|(l, _)| l))
                    .unwrap_or("Callout")
                    .to_string();
                let target = resolve_part(part_idx).map(|id| AnimTarget::Occurrence { id }).unwrap_or(AnimTarget::Assembly);
                seq.tracks.push(AnimationTrack {
                    id: alloc_id()?,
                    name: format!("Note: {text}"),
                    kind: TrackKind::Annotation,
                    target,
                    visible: true,
                    locked: false,
                    muted: false,
                    speed: 1.0,
                    start_secs: t0,
                    end_secs: t1,
                    color_index: 4,
                    keyframes: vec![Keyframe {
                        id: alloc_id()?,
                        time_secs: t0,
                        interp: InterpMode::Step,
                        value: KeyframeValue::Annotation { text, offset: Vec3::new(0.0, 0.0, diag * 0.2), visible: true },
                    }],
                    camera_path_id: None,
                    spin: None,
                });
            }
            "isolate" => {
                let (t0, t1) = parse_range(&tokens, seq.duration_secs);
                let part_idx = parse_kv(&tokens, "part").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                let occ = resolve_part(part_idx);
                let target = occ.map(|id| AnimTarget::Occurrence { id }).unwrap_or(AnimTarget::Assembly);
                seq.tracks.push(AnimationTrack {
                    id: alloc_id()?,
                    name: format!("Isolate Part {}", part_idx + 1),
                    kind: TrackKind::Isolate,
                    target,
                    visible: true,
                    locked: false,
                    muted: false,
                    speed: 1.0,
                    start_secs: t0,
                    end_secs: t1,
                    color_index: 5,
                    keyframes: vec![Keyframe {
                        id: alloc_id()?,
                        time_secs: t0,
                        interp: InterpMode::Step,
                        value: KeyframeValue::Isolate { occurrence: occ, active: true },
                    }],
                    camera_path_id: None,
                    spin: None,
                });
            }
            "spin" | "rotate" => {
                let (t0, t1) = parse_range(&tokens, seq.duration_secs);
                let revs = parse_kv(&tokens, "revs").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0);
                let axis = match parse_kv(&tokens, "axis").as_deref() {
                    Some("x" | "X") => Vec3::X,
                    Some("y" | "Y") => Vec3::Y,
                    _ => Vec3::Z,
                };
                seq.tracks.push(AnimationTrack {
                    id: alloc_id()?,
                    name: "Spin".into(),
                    kind: TrackKind::Rotation,
                    target: AnimTarget::Assembly,
                    visible: true,
                    locked: false,
                    muted: false,
                    speed: 1.0,
                    start_secs: t0,
                    end_secs: t1,
                    color_index: 2,
                    keyframes: Vec::new(),
                    camera_path_id: None,
                    spin: Some(SpinConfig {
                        axis,
                        pivot: center,
                        angle_deg: revs * 360.0,
                        revolutions: revs,
                        continuous: false,
                        reverse: revs < 0.0,
                        interp: InterpMode::EaseInOut,
                    }),
                });
            }
            _ => {}
        }
    }

    Ok(seq)
}
