//! Native CAD Animation Workspace commands (`animation.*`).
//!
//! Every command validates its JSON parameters strictly against document limits, is undoable by
//! default (except read-only `animation.list` and `animation.export`), and never mutates CAD
//! geometry, sketches, features, or saved assembly placements.

use cad_values::Vec3;
use serde_json::{Value, json};
use tanit_doc::animation::{
    AnimTarget, AnimationSequence, AnimationTrack, CameraFollowMode, CameraPath, CameraPathSource, ExplosionDirectionMode, ExplosionMove,
    ExportBackground, ExportFormat, InterpMode, Keyframe, KeyframeValue, MAX_CAMERA_PATHS, MAX_DURATION_SECS, MAX_EXPLOSIONS, MAX_EXPLOSION_MOVES,
    MAX_FPS, MAX_KEYFRAMES_PER_TRACK, MAX_PATH_POINTS, MAX_SEQUENCES, MAX_TRACKS_PER_SEQUENCE, SpinConfig, TimelineMarker, TrackKind,
};
use tanit_viewport::{Camera, UpAxis};

use super::CommandSpec;
use crate::animation::{AnimationPreset, build_preset_sequence, compile_script, extract_edge_path, extract_sketch_path, generate_explosion, refresh_camera_paths};
use crate::animation_export::{ExportRequest, export_sequence};
use crate::params::{bad, bool_, str_, vec3};
use crate::{Result, Session};

pub static COMMANDS: &[CommandSpec] = &[
    CommandSpec::new("animation.list", "List Animations", list)
        .icon("list")
        .noundo()
        .read_only()
        .doc_only()
        .params("→ {active?, sequences: [...]} — all animation sequences saved in the design"),
    CommandSpec::new("animation.sequence.create", "New Animation", seq_create)
        .icon("add")
        .params("name?: string; duration_secs?: number (0.1…3600); fps?: number (1…120); looping?: bool → {id, name}"),
    CommandSpec::new("animation.sequence.rename", "Rename Animation", seq_rename)
        .icon("edit")
        .params("sequence: id; name: string → {id, name}"),
    CommandSpec::new("animation.sequence.duplicate", "Duplicate Animation", seq_duplicate)
        .icon("copy")
        .params("sequence: id; name?: string → {id, name}"),
    CommandSpec::new("animation.sequence.delete", "Delete Animation", seq_delete)
        .icon("delete")
        .params("sequence: id → {deleted: id}"),
    CommandSpec::new("animation.sequence.select", "Select Animation", seq_select)
        .icon("list")
        .noundo()
        .params("sequence: id → {active: id}"),
    CommandSpec::new("animation.sequence.update", "Update Animation Settings", seq_update)
        .icon("settings")
        .params("sequence: id; duration_secs?; fps?; looping?; export?: {...} → {id}"),
    CommandSpec::new("animation.preset.apply", "Apply Animation Preset", preset_apply)
        .icon("ws_animation")
        .params("preset: product_showcase|rotation_360|assembly_explosion|assembly_reassembly|camera_flythrough|orbit_camera|technical_demo|part_by_part|engineering_inspection; name?: string → {id, name}"),
    CommandSpec::new("animation.track.add", "Add Animation Track", track_add)
        .icon("add")
        .params("sequence?: id; name?: string; kind: camera|transform|rotation|translation|scale|visibility|explosion; target: {kind: camera|assembly|occurrence|body|explosion, ...}; camera_path_id?: id; spin?: {...}; start_secs?; end_secs?; speed? → {id}"),
    CommandSpec::new("animation.track.update", "Update Animation Track", track_update)
        .icon("edit")
        .params("sequence?: id; track: id; name?; visible?; locked?; muted?; speed?; start_secs?; end_secs?; camera_path_id?; spin? → {id}"),
    CommandSpec::new("animation.track.duplicate", "Duplicate Animation Track", track_duplicate)
        .icon("copy")
        .params("sequence?: id; track: id → {id}"),
    CommandSpec::new("animation.track.delete", "Delete Animation Track", track_delete)
        .icon("delete")
        .params("sequence?: id; track: id → {deleted: id}"),
    CommandSpec::new("animation.keyframe.set", "Set Keyframe", keyframe_set)
        .icon("add")
        .params("sequence?: id; track: id; keyframe?: id; time_secs: number; interp?: linear|ease_in|ease_out|ease_in_out|smooth|step; value: {...} → {id}"),
    CommandSpec::new("animation.keyframe.move", "Move Keyframe", keyframe_move)
        .icon("move")
        .params("sequence?: id; track: id; keyframe: id; time_secs: number → {id, time_secs}"),
    CommandSpec::new("animation.keyframe.interp", "Set Keyframe Interpolation", keyframe_interp)
        .icon("edit")
        .params("sequence?: id; track: id; keyframe: id; interp: linear|ease_in|ease_out|ease_in_out|smooth|step → {id}"),
    CommandSpec::new("animation.keyframe.delete", "Delete Keyframe", keyframe_delete)
        .icon("delete")
        .params("sequence?: id; track: id; keyframe: id → {deleted: id}"),
    CommandSpec::new("animation.keyframe.copy_paste", "Copy/Paste Keyframe", keyframe_copy_paste)
        .icon("copy")
        .params("sequence?: id; source_track: id; keyframe: id; target_track?: id; time_secs: number → {id}"),
    CommandSpec::new("animation.camera_path.create", "Create Camera Path", path_create)
        .icon("curve")
        .params("sequence?: id; name?: string; source: {kind: control_points|orbit, ...}; follow_mode?: {...}; roll_deg?; speed?; fov_deg?; orthographic?; attach_track?: bool → {id, track_id?}"),
    CommandSpec::new("animation.camera_path.from_sketch", "Camera Path from Sketch", path_from_sketch)
        .icon("sketch")
        .params("sequence?: id; sketch: id; curve_indices?: [usize]; reverse?: bool; name?: string; follow_mode?: {...}; attach_track?: bool → {id, samples, track_id?}"),
    CommandSpec::new("animation.camera_path.from_edge", "Camera Path from Edge", path_from_edge)
        .icon("curve")
        .params("sequence?: id; body: string; point_hint: [x,y,z]; reverse?: bool; name?: string; attach_track?: bool → {id, samples, track_id?}"),
    CommandSpec::new("animation.camera_path.update", "Update Camera Path", path_update)
        .icon("edit")
        .params("sequence?: id; path: id; name?; source?; follow_mode?; roll_deg?; speed?; start_u?; end_u?; fov_deg?; orthographic?; visible? → {id}"),
    CommandSpec::new("animation.camera_path.delete", "Delete Camera Path", path_delete)
        .icon("delete")
        .params("sequence?: id; path: id → {deleted: id}"),
    CommandSpec::new("animation.explosion.create", "Create Explosion", explosion_create)
        .icon("exploded_view")
        .params("sequence?: id; name?: string; direction_mode?: radial|axial_x|axial_y|axial_z|custom; distance_scale?: number; sequential?: bool; reverse?: bool; attach_track?: bool → {id, moves, track_id?}"),
    CommandSpec::new("animation.explosion.update", "Update Explosion", explosion_update)
        .icon("edit")
        .params("sequence?: id; explosion: id; name?; distance_scale?; sequential?; reverse?; direction_mode?; interp?; moves?: [...] → {id}"),
    CommandSpec::new("animation.explosion.delete", "Delete Explosion", explosion_delete)
        .icon("delete")
        .params("sequence?: id; explosion: id → {deleted: id}"),
    CommandSpec::new("animation.marker.add", "Add Timeline Marker", marker_add)
        .icon("add")
        .params("sequence?: id; time_secs: number; label: string → {id}"),
    CommandSpec::new("animation.marker.delete", "Delete Timeline Marker", marker_delete)
        .icon("delete")
        .params("sequence?: id; marker: id → {deleted: id}"),
    CommandSpec::new("animation.script.run", "Run Animation Script", script_run)
        .icon("ws_animation")
        .params("sequence?: id; script: string; name?: string → {id, tracks}"),
    CommandSpec::new("animation.export", "Export Animation Video", export_cmd)
        .icon("export")
        .noundo()
        .read_only()
        .params("sequence?: id; path: string; format?: mp4|webm|png_sequence|gif|apng; width?; height?; fps?; start_frame?; end_frame?; quality?; bitrate_kbps?; background?; show_edges?; show_shadows?; show_grid?; show_axes?; final_quality? → {path, format, frames, width, height, fps, bytes, renderer}"),
];

fn active_seq_id(s: &Session, p: &Value, cmd: &str) -> Result<u64> {
    if let Some(id) = p.get("sequence").and_then(Value::as_u64) {
        if s.doc.animations.sequence(id).is_some() {
            return Ok(id);
        }
        return Err(bad(cmd, format!("no animation sequence {id}")));
    }
    s.doc
        .animations
        .active_sequence()
        .map(|seq| seq.id)
        .ok_or_else(|| bad(cmd, "no active animation sequence; create one first"))
}

fn ensure_active_seq(s: &mut Session, p: &Value, cmd: &str) -> Result<u64> {
    if let Some(id) = p.get("sequence").and_then(Value::as_u64) {
        if s.doc.animations.sequence(id).is_some() {
            return Ok(id);
        }
        return Err(bad(cmd, format!("no animation sequence {id}")));
    }
    if let Some(seq) = s.doc.animations.active_sequence() {
        return Ok(seq.id);
    }
    let id = s.doc_mut().allocate_id()?;
    let seq = AnimationSequence {
        id,
        name: "Animation 1".to_string(),
        duration_secs: 5.0,
        fps: 30.0,
        looping: false,
        tracks: Vec::new(),
        camera_paths: Vec::new(),
        explosions: Vec::new(),
        markers: Vec::new(),
        script: String::new(),
        export: Default::default(),
    };
    let anim = &mut s.doc_mut().animations;
    anim.sequences.push(seq);
    anim.active = Some(id);
    Ok(id)
}

fn default_camera(s: &Session) -> Camera {
    s.camera.unwrap_or_else(|| crate::view::home_camera(s).unwrap_or_default())
}

fn safe_name(s: Option<&str>, fallback: &str) -> String {
    let trimmed = s.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(128).collect()
    }
}

fn list(s: &mut Session, _p: &Value) -> Result<Value> {
    serde_json::to_value(&s.doc.animations).map_err(|e| bad("animation.list", e.to_string()))
}

fn seq_create(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.sequence.create";
    if s.doc.animations.sequences.len() >= MAX_SEQUENCES {
        return Err(bad(CMD, "maximum number of animation sequences reached"));
    }
    let id = s.doc_mut().allocate_id()?;
    let fallback = format!("Animation {}", s.doc.animations.sequences.len() + 1);
    let name = safe_name(str_(p, "name"), &fallback);
    let duration_secs = p.get("duration_secs").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(5.0).clamp(0.1, MAX_DURATION_SECS);
    let fps = p.get("fps").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(30.0).clamp(1.0, MAX_FPS);
    let looping = bool_(p, "looping").unwrap_or(false);
    let seq = AnimationSequence {
        id,
        name: name.clone(),
        duration_secs,
        fps,
        looping,
        tracks: Vec::new(),
        camera_paths: Vec::new(),
        explosions: Vec::new(),
        markers: Vec::new(),
        script: String::new(),
        export: Default::default(),
    };
    let anim = &mut s.doc_mut().animations;
    anim.sequences.push(seq);
    anim.active = Some(id);
    Ok(json!({ "id": id, "name": name }))
}

fn seq_rename(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.sequence.rename";
    let id = active_seq_id(s, p, CMD)?;
    let name = str_(p, "name").map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| bad(CMD, "`name` is required"))?;
    let name: String = name.chars().take(128).collect();
    let seq = s.doc_mut().animations.sequence_mut(id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.name.clone_from(&name);
    Ok(json!({ "id": id, "name": name }))
}

fn seq_duplicate(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.sequence.duplicate";
    if s.doc.animations.sequences.len() >= MAX_SEQUENCES {
        return Err(bad(CMD, "maximum number of animation sequences reached"));
    }
    let src_id = active_seq_id(s, p, CMD)?;
    let mut copy = s.doc.animations.sequence(src_id).cloned().ok_or_else(|| bad(CMD, "sequence not found"))?;
    let new_id = s.doc_mut().allocate_id()?;
    let fallback = format!("{} Copy", copy.name);
    copy.id = new_id;
    copy.name = safe_name(str_(p, "name"), &fallback);
    // Re-assign ids for tracks, keyframes, paths, and explosions while keeping internal links valid.
    let mut path_map = std::collections::BTreeMap::new();
    for cp in &mut copy.camera_paths {
        let nid = s.doc_mut().allocate_id()?;
        path_map.insert(cp.id, nid);
        cp.id = nid;
    }
    let mut exp_map = std::collections::BTreeMap::new();
    for ex in &mut copy.explosions {
        let nid = s.doc_mut().allocate_id()?;
        exp_map.insert(ex.id, nid);
        ex.id = nid;
    }
    for tr in &mut copy.tracks {
        tr.id = s.doc_mut().allocate_id()?;
        if let Some(pid) = tr.camera_path_id {
            tr.camera_path_id = path_map.get(&pid).copied();
        }
        if let AnimTarget::Explosion { id } = tr.target {
            if let Some(&nid) = exp_map.get(&id) {
                tr.target = AnimTarget::Explosion { id: nid };
            }
        }
        for kf in &mut tr.keyframes {
            kf.id = s.doc_mut().allocate_id()?;
        }
    }
    let name = copy.name.clone();
    let anim = &mut s.doc_mut().animations;
    anim.sequences.push(copy);
    anim.active = Some(new_id);
    Ok(json!({ "id": new_id, "name": name }))
}

fn seq_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.sequence.delete";
    let id = active_seq_id(s, p, CMD)?;
    let anim = &mut s.doc_mut().animations;
    anim.sequences.retain(|seq| seq.id != id);
    if anim.active == Some(id) {
        anim.active = anim.sequences.first().map(|seq| seq.id);
    }
    Ok(json!({ "deleted": id }))
}

fn seq_select(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.sequence.select";
    let id = active_seq_id(s, p, CMD)?;
    s.doc_mut().animations.active = Some(id);
    Ok(json!({ "active": id }))
}

fn seq_update(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.sequence.update";
    let id = active_seq_id(s, p, CMD)?;
    let seq = s.doc_mut().animations.sequence_mut(id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    if let Some(d) = p.get("duration_secs").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        seq.duration_secs = d.clamp(0.1, MAX_DURATION_SECS);
    }
    if let Some(fps) = p.get("fps").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        seq.fps = fps.clamp(1.0, MAX_FPS);
    }
    if let Some(looping) = bool_(p, "looping") {
        seq.looping = looping;
    }
    if let Some(exp) = p.get("export") {
        if let Ok(parsed) = serde_json::from_value(exp.clone()) {
            seq.export = parsed;
        } else {
            return Err(bad(CMD, "invalid `export` settings object"));
        }
    }
    Ok(json!({ "id": id }))
}

fn preset_apply(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.preset.apply";
    if s.doc.animations.sequences.len() >= MAX_SEQUENCES {
        return Err(bad(CMD, "maximum number of animation sequences reached"));
    }
    let key = str_(p, "preset").ok_or_else(|| bad(CMD, "`preset` is required"))?;
    let preset = AnimationPreset::parse(key).ok_or_else(|| bad(CMD, format!("unknown animation preset `{key}`")))?;
    let cam = default_camera(s);
    let mut next_id = s.doc.next_id;
    let mut alloc = || -> Result<u64> {
        let id = next_id.max(1);
        next_id = id.checked_add(1).ok_or_else(|| bad(CMD, "id overflow"))?;
        Ok(id)
    };
    let mut seq = build_preset_sequence(s, preset, &cam, &mut alloc)?;
    if let Some(name) = str_(p, "name").map(str::trim).filter(|n| !n.is_empty()) {
        seq.name = name.chars().take(128).collect();
    }
    let doc = s.doc_mut();
    doc.next_id = next_id;
    let id = seq.id;
    let name = seq.name.clone();
    doc.animations.sequences.push(seq);
    doc.animations.active = Some(id);
    Ok(json!({ "id": id, "name": name }))
}

fn track_add(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.track.add";
    let seq_id = ensure_active_seq(s, p, CMD)?;
    let kind: TrackKind = p
        .get("kind")
        .ok_or_else(|| bad(CMD, "`kind` is required"))
        .and_then(|v| serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid track `kind`")))?;
    let target: AnimTarget = match p.get("target") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid track `target`"))?,
        None => match kind {
            TrackKind::Camera => AnimTarget::Camera,
            _ => AnimTarget::Assembly,
        },
    };
    let dur = s.doc.animations.sequence(seq_id).map(|sq| sq.duration_secs).unwrap_or(5.0);
    let count = s.doc.animations.sequence(seq_id).map(|sq| sq.tracks.len()).unwrap_or(0);
    if count >= MAX_TRACKS_PER_SEQUENCE {
        return Err(bad(CMD, "maximum number of tracks reached"));
    }
    let tid = s.doc_mut().allocate_id()?;
    let fallback = format!("{} {}", kind.label(), count + 1);
    let name = safe_name(str_(p, "name"), &fallback);
    let speed = p.get("speed").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(1.0).clamp(0.01, 20.0);
    let start_secs = p.get("start_secs").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0).clamp(0.0, MAX_DURATION_SECS);
    let end_secs = p.get("end_secs").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(dur).clamp(start_secs, MAX_DURATION_SECS);
    let camera_path_id = p.get("camera_path_id").and_then(Value::as_u64);
    let spin: Option<SpinConfig> = match p.get("spin") {
        Some(v) if !v.is_null() => Some(serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid `spin` object"))?),
        _ => None,
    };
    let track = AnimationTrack {
        id: tid,
        name,
        kind,
        target,
        visible: true,
        locked: false,
        muted: false,
        speed,
        start_secs,
        end_secs,
        color_index: (count % 6) as u8,
        keyframes: Vec::new(),
        camera_path_id,
        spin,
    };
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.tracks.push(track);
    Ok(json!({ "id": tid, "sequence": seq_id }))
}

fn track_update(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.track.update";
    let seq_id = active_seq_id(s, p, CMD)?;
    let tid = p.get("track").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`track` id required"))?;
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    let tr = seq.track_mut(tid).ok_or_else(|| bad(CMD, format!("no track {tid}")))?;
    if let Some(name) = str_(p, "name").map(str::trim).filter(|n| !n.is_empty()) {
        tr.name = name.chars().take(128).collect();
    }
    if let Some(v) = bool_(p, "visible") {
        tr.visible = v;
    }
    if let Some(v) = bool_(p, "locked") {
        tr.locked = v;
    }
    if let Some(v) = bool_(p, "muted") {
        tr.muted = v;
    }
    if let Some(sp) = p.get("speed").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        tr.speed = sp.clamp(0.01, 20.0);
    }
    if let Some(st) = p.get("start_secs").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        tr.start_secs = st.clamp(0.0, MAX_DURATION_SECS);
    }
    if let Some(en) = p.get("end_secs").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        tr.end_secs = en.clamp(tr.start_secs, MAX_DURATION_SECS);
    }
    if let Some(cp) = p.get("camera_path_id") {
        tr.camera_path_id = cp.as_u64();
    }
    if let Some(spin_v) = p.get("spin") {
        tr.spin = if spin_v.is_null() {
            None
        } else {
            Some(serde_json::from_value(spin_v.clone()).map_err(|_| bad(CMD, "invalid `spin` object"))?)
        };
    }
    Ok(json!({ "id": tid }))
}

fn track_duplicate(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.track.duplicate";
    let seq_id = active_seq_id(s, p, CMD)?;
    let tid = p.get("track").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`track` id required"))?;
    let seq_len = s.doc.animations.sequence(seq_id).map(|sq| sq.tracks.len()).unwrap_or(0);
    if seq_len >= MAX_TRACKS_PER_SEQUENCE {
        return Err(bad(CMD, "maximum number of tracks reached"));
    }
    let mut copy = s
        .doc
        .animations
        .sequence(seq_id)
        .and_then(|sq| sq.track(tid))
        .cloned()
        .ok_or_else(|| bad(CMD, format!("no track {tid}")))?;
    let new_tid = s.doc_mut().allocate_id()?;
    copy.id = new_tid;
    copy.name = format!("{} Copy", copy.name);
    for kf in &mut copy.keyframes {
        kf.id = s.doc_mut().allocate_id()?;
    }
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.tracks.push(copy);
    Ok(json!({ "id": new_tid }))
}

fn track_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.track.delete";
    let seq_id = active_seq_id(s, p, CMD)?;
    let tid = p.get("track").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`track` id required"))?;
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.tracks.retain(|t| t.id != tid);
    Ok(json!({ "deleted": tid }))
}

fn keyframe_set(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.keyframe.set";
    let seq_id = active_seq_id(s, p, CMD)?;
    let tid = p.get("track").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`track` id required"))?;
    let time_secs = p
        .get("time_secs")
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .ok_or_else(|| bad(CMD, "`time_secs` must be a finite number"))?
        .clamp(0.0, MAX_DURATION_SECS);
    let interp = match p.get("interp").and_then(Value::as_str) {
        Some(s_) => InterpMode::parse(s_).ok_or_else(|| bad(CMD, format!("unknown interpolation `{s_}`")))?,
        None => InterpMode::Linear,
    };
    let value: KeyframeValue = p
        .get("value")
        .ok_or_else(|| bad(CMD, "`value` is required"))
        .and_then(|v| serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid keyframe `value`")))?;
    let existing_id = p.get("keyframe").and_then(Value::as_u64);
    let kf_count = s.doc.animations.sequence(seq_id).and_then(|sq| sq.track(tid)).map(|tr| tr.keyframes.len()).unwrap_or(0);
    if existing_id.is_none() && kf_count >= MAX_KEYFRAMES_PER_TRACK {
        return Err(bad(CMD, "maximum number of keyframes reached"));
    }
    let new_id = if existing_id.is_some() { 0 } else { s.doc_mut().allocate_id()? };
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    let tr = seq.track_mut(tid).ok_or_else(|| bad(CMD, format!("no track {tid}")))?;
    if tr.locked {
        return Err(bad(CMD, "track is locked"));
    }
    let out_id = if let Some(kid) = existing_id {
        let kf = tr.keyframe_mut(kid).ok_or_else(|| bad(CMD, format!("no keyframe {kid}")))?;
        kf.time_secs = time_secs;
        kf.interp = interp;
        kf.value = value;
        kid
    } else if let Some(at_same) = tr.keyframes.iter_mut().find(|k| (k.time_secs - time_secs).abs() < 1e-4) {
        at_same.interp = interp;
        at_same.value = value;
        at_same.id
    } else {
        tr.keyframes.push(Keyframe { id: new_id, time_secs, interp, value });
        new_id
    };
    tr.sort_keyframes();
    Ok(json!({ "id": out_id, "time_secs": time_secs }))
}

fn keyframe_move(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.keyframe.move";
    let seq_id = active_seq_id(s, p, CMD)?;
    let tid = p.get("track").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`track` id required"))?;
    let kid = p.get("keyframe").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`keyframe` id required"))?;
    let time_secs = p
        .get("time_secs")
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .ok_or_else(|| bad(CMD, "`time_secs` required"))?
        .clamp(0.0, MAX_DURATION_SECS);
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    let tr = seq.track_mut(tid).ok_or_else(|| bad(CMD, format!("no track {tid}")))?;
    if tr.locked {
        return Err(bad(CMD, "track is locked"));
    }
    let kf = tr.keyframe_mut(kid).ok_or_else(|| bad(CMD, format!("no keyframe {kid}")))?;
    kf.time_secs = time_secs;
    tr.sort_keyframes();
    Ok(json!({ "id": kid, "time_secs": time_secs }))
}

fn keyframe_interp(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.keyframe.interp";
    let seq_id = active_seq_id(s, p, CMD)?;
    let tid = p.get("track").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`track` id required"))?;
    let kid = p.get("keyframe").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`keyframe` id required"))?;
    let interp_s = str_(p, "interp").ok_or_else(|| bad(CMD, "`interp` required"))?;
    let interp = InterpMode::parse(interp_s).ok_or_else(|| bad(CMD, format!("unknown interpolation `{interp_s}`")))?;
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    let tr = seq.track_mut(tid).ok_or_else(|| bad(CMD, format!("no track {tid}")))?;
    let kf = tr.keyframe_mut(kid).ok_or_else(|| bad(CMD, format!("no keyframe {kid}")))?;
    kf.interp = interp;
    Ok(json!({ "id": kid, "interp": interp.as_str() }))
}

fn keyframe_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.keyframe.delete";
    let seq_id = active_seq_id(s, p, CMD)?;
    let tid = p.get("track").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`track` id required"))?;
    let kid = p.get("keyframe").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`keyframe` id required"))?;
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    let tr = seq.track_mut(tid).ok_or_else(|| bad(CMD, format!("no track {tid}")))?;
    if tr.locked {
        return Err(bad(CMD, "track is locked"));
    }
    tr.keyframes.retain(|k| k.id != kid);
    Ok(json!({ "deleted": kid }))
}

fn keyframe_copy_paste(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.keyframe.copy_paste";
    let seq_id = active_seq_id(s, p, CMD)?;
    let src_tid = p.get("source_track").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`source_track` id required"))?;
    let kid = p.get("keyframe").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`keyframe` id required"))?;
    let dst_tid = p.get("target_track").and_then(Value::as_u64).unwrap_or(src_tid);
    let time_secs = p
        .get("time_secs")
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .ok_or_else(|| bad(CMD, "`time_secs` required"))?
        .clamp(0.0, MAX_DURATION_SECS);
    let mut copy = s
        .doc
        .animations
        .sequence(seq_id)
        .and_then(|sq| sq.track(src_tid))
        .and_then(|tr| tr.keyframe(kid))
        .cloned()
        .ok_or_else(|| bad(CMD, "source keyframe not found"))?;
    let new_id = s.doc_mut().allocate_id()?;
    copy.id = new_id;
    copy.time_secs = time_secs;
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    let dst = seq.track_mut(dst_tid).ok_or_else(|| bad(CMD, "target track not found"))?;
    if dst.keyframes.len() >= MAX_KEYFRAMES_PER_TRACK {
        return Err(bad(CMD, "maximum number of keyframes reached"));
    }
    dst.keyframes.push(copy);
    dst.sort_keyframes();
    Ok(json!({ "id": new_id, "time_secs": time_secs }))
}

fn attach_camera_track(s: &mut Session, seq_id: u64, path_id: u64, name: &str, fov_deg: f64, ortho: bool) -> Result<u64> {
    let cam = default_camera(s);
    let tid = s.doc_mut().allocate_id()?;
    let k0 = s.doc_mut().allocate_id()?;
    let k1 = s.doc_mut().allocate_id()?;
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad("animation.camera_path", "sequence not found"))?;
    let dur = seq.duration_secs.max(0.1);
    let track = AnimationTrack {
        id: tid,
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
                id: k0,
                time_secs: 0.0,
                interp: InterpMode::EaseInOut,
                value: KeyframeValue::Camera {
                    target: cam.target,
                    yaw: cam.yaw,
                    pitch: cam.pitch,
                    roll: 0.0,
                    distance: cam.distance,
                    fov: fov_deg.to_radians(),
                    orthographic: ortho,
                    path_u: Some(0.0),
                },
            },
            Keyframe {
                id: k1,
                time_secs: dur,
                interp: InterpMode::EaseInOut,
                value: KeyframeValue::Camera {
                    target: cam.target,
                    yaw: cam.yaw,
                    pitch: cam.pitch,
                    roll: 0.0,
                    distance: cam.distance,
                    fov: fov_deg.to_radians(),
                    orthographic: ortho,
                    path_u: Some(1.0),
                },
            },
        ],
        camera_path_id: Some(path_id),
        spin: None,
    };
    seq.tracks.push(track);
    Ok(tid)
}

fn path_create(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.camera_path.create";
    let seq_id = ensure_active_seq(s, p, CMD)?;
    let count = s.doc.animations.sequence(seq_id).map(|sq| sq.camera_paths.len()).unwrap_or(0);
    if count >= MAX_CAMERA_PATHS {
        return Err(bad(CMD, "maximum number of camera paths reached"));
    }
    let source: CameraPathSource = p
        .get("source")
        .ok_or_else(|| bad(CMD, "`source` is required"))
        .and_then(|v| serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid camera path `source`")))?;
    if let CameraPathSource::ControlPoints { points, .. } = &source {
        if points.len() > MAX_PATH_POINTS {
            return Err(bad(CMD, "too many control points"));
        }
    }
    let follow_mode: CameraFollowMode = match p.get("follow_mode") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid `follow_mode`"))?,
        None => CameraFollowMode::LookAtTarget { target: crate::animation::model_bounds(s).center(), occurrence: None },
    };
    let id = s.doc_mut().allocate_id()?;
    let name = safe_name(str_(p, "name"), &format!("Camera Path {}", count + 1));
    let roll_deg = p.get("roll_deg").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0).clamp(-180.0, 180.0);
    let speed = p.get("speed").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(1.0).clamp(0.05, 10.0);
    let fov_deg = p.get("fov_deg").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(35.0).clamp(5.0, 120.0);
    let orthographic = bool_(p, "orthographic").unwrap_or(false);
    let z_up = default_camera(s).up == UpAxis::Z;
    let mut path = CameraPath {
        id,
        name: name.clone(),
        source,
        follow_mode,
        roll_deg,
        speed,
        start_u: 0.0,
        end_u: 1.0,
        fov_deg,
        orthographic,
        visible: true,
        sampled_points: Vec::new(),
    };
    path.refresh_local_samples(z_up);
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.camera_paths.push(path);
    let track_id = if bool_(p, "attach_track").unwrap_or(true) {
        Some(attach_camera_track(s, seq_id, id, &name, fov_deg, orthographic)?)
    } else {
        None
    };
    Ok(json!({ "id": id, "track_id": track_id }))
}

fn path_from_sketch(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.camera_path.from_sketch";
    let sketch_id = p.get("sketch").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`sketch` id is required"))?;
    let curve_indices: Vec<usize> = p
        .get("curve_indices")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as usize)).collect())
        .unwrap_or_default();
    let reverse = bool_(p, "reverse").unwrap_or(false);
    let sampled_points = extract_sketch_path(s, sketch_id, &curve_indices, reverse)?;
    let samples = sampled_points.len();
    let seq_id = ensure_active_seq(s, p, CMD)?;
    let id = s.doc_mut().allocate_id()?;
    let sketch_name = s
        .model
        .state()
        .sketches
        .iter()
        .find(|sk| sk.feature == sketch_id)
        .map(|sk| sk.name.clone())
        .unwrap_or_else(|| format!("Sketch {sketch_id}"));
    let name = safe_name(str_(p, "name"), &format!("Path ({sketch_name})"));
    let follow_mode: CameraFollowMode = match p.get("follow_mode") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid `follow_mode`"))?,
        None => CameraFollowMode::FollowPath,
    };
    let fov_deg = p.get("fov_deg").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(40.0).clamp(5.0, 120.0);
    let path = CameraPath {
        id,
        name: name.clone(),
        source: CameraPathSource::Sketch { sketch_id, curve_indices, reverse },
        follow_mode,
        roll_deg: 0.0,
        speed: 1.0,
        start_u: 0.0,
        end_u: 1.0,
        fov_deg,
        orthographic: false,
        visible: true,
        sampled_points,
    };
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    if seq.camera_paths.len() >= MAX_CAMERA_PATHS {
        return Err(bad(CMD, "maximum number of camera paths reached"));
    }
    seq.camera_paths.push(path);
    let track_id = if bool_(p, "attach_track").unwrap_or(true) {
        Some(attach_camera_track(s, seq_id, id, &name, fov_deg, false)?)
    } else {
        None
    };
    Ok(json!({ "id": id, "samples": samples, "track_id": track_id }))
}

fn path_from_edge(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.camera_path.from_edge";
    let body = str_(p, "body").ok_or_else(|| bad(CMD, "`body` name is required"))?;
    let point_hint = p.get("point_hint").and_then(vec3).unwrap_or(Vec3::ZERO);
    let reverse = bool_(p, "reverse").unwrap_or(false);
    let sampled_points = extract_edge_path(s, body, point_hint, reverse)?;
    let samples = sampled_points.len();
    let seq_id = ensure_active_seq(s, p, CMD)?;
    let id = s.doc_mut().allocate_id()?;
    let name = safe_name(str_(p, "name"), &format!("Edge Path ({body})"));
    let path = CameraPath {
        id,
        name: name.clone(),
        source: CameraPathSource::Edge { body_name: body.to_string(), point_hint, reverse },
        follow_mode: CameraFollowMode::FollowPath,
        roll_deg: 0.0,
        speed: 1.0,
        start_u: 0.0,
        end_u: 1.0,
        fov_deg: 40.0,
        orthographic: false,
        visible: true,
        sampled_points,
    };
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.camera_paths.push(path);
    let track_id = if bool_(p, "attach_track").unwrap_or(true) {
        Some(attach_camera_track(s, seq_id, id, &name, 40.0, false)?)
    } else {
        None
    };
    Ok(json!({ "id": id, "samples": samples, "track_id": track_id }))
}

fn path_update(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.camera_path.update";
    let seq_id = active_seq_id(s, p, CMD)?;
    let pid = p.get("path").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`path` id required"))?;
    let z_up = default_camera(s).up == UpAxis::Z;
    let source_override: Option<CameraPathSource> = match p.get("source") {
        Some(v) => Some(serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid `source`"))?),
        None => None,
    };
    let follow_override: Option<CameraFollowMode> = match p.get("follow_mode") {
        Some(v) => Some(serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid `follow_mode`"))?),
        None => None,
    };
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    let cp = seq.camera_path_mut(pid).ok_or_else(|| bad(CMD, format!("no camera path {pid}")))?;
    if let Some(n) = str_(p, "name").map(str::trim).filter(|x| !x.is_empty()) {
        cp.name = n.chars().take(128).collect();
    }
    if let Some(src) = source_override {
        cp.source = src;
    }
    if let Some(fm) = follow_override {
        cp.follow_mode = fm;
    }
    if let Some(r) = p.get("roll_deg").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        cp.roll_deg = r.clamp(-180.0, 180.0);
    }
    if let Some(sp) = p.get("speed").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        cp.speed = sp.clamp(0.05, 10.0);
    }
    if let Some(u0) = p.get("start_u").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        cp.start_u = u0.clamp(0.0, 1.0);
    }
    if let Some(u1) = p.get("end_u").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        cp.end_u = u1.clamp(0.0, 1.0);
    }
    if let Some(fov) = p.get("fov_deg").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        cp.fov_deg = fov.clamp(5.0, 120.0);
    }
    if let Some(o) = bool_(p, "orthographic") {
        cp.orthographic = o;
    }
    if let Some(v) = bool_(p, "visible") {
        cp.visible = v;
    }
    cp.refresh_local_samples(z_up);
    let mut seq_copy = s.doc.animations.sequence(seq_id).cloned();
    if let Some(ref mut sq) = seq_copy {
        refresh_camera_paths(s, sq, z_up);
        if let Some(target_sq) = s.doc_mut().animations.sequence_mut(seq_id) {
            *target_sq = sq.clone();
        }
    }
    Ok(json!({ "id": pid }))
}

fn path_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.camera_path.delete";
    let seq_id = active_seq_id(s, p, CMD)?;
    let pid = p.get("path").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`path` id required"))?;
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.camera_paths.retain(|cp| cp.id != pid);
    for tr in &mut seq.tracks {
        if tr.camera_path_id == Some(pid) {
            tr.camera_path_id = None;
        }
    }
    Ok(json!({ "deleted": pid }))
}

fn explosion_create(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.explosion.create";
    let seq_id = ensure_active_seq(s, p, CMD)?;
    let count = s.doc.animations.sequence(seq_id).map(|sq| sq.explosions.len()).unwrap_or(0);
    if count >= MAX_EXPLOSIONS {
        return Err(bad(CMD, "maximum number of explosions reached"));
    }
    let direction_mode: ExplosionDirectionMode = match p.get("direction_mode") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid `direction_mode`"))?,
        None => ExplosionDirectionMode::Radial,
    };
    let distance_scale = p.get("distance_scale").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(1.0).clamp(0.05, 100.0);
    let sequential = bool_(p, "sequential").unwrap_or(false);
    let reverse = bool_(p, "reverse").unwrap_or(false);
    let id = s.doc_mut().allocate_id()?;
    let name = safe_name(str_(p, "name"), &format!("Explosion {}", count + 1));
    let cfg = generate_explosion(s, id, name.clone(), direction_mode, distance_scale, sequential, reverse)?;
    let moves_count = cfg.moves.len();
    let dur = s.doc.animations.sequence(seq_id).map(|sq| sq.duration_secs).unwrap_or(5.0);
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.explosions.push(cfg);
    let track_id = if bool_(p, "attach_track").unwrap_or(true) {
        let tid = s.doc_mut().allocate_id()?;
        let k0 = s.doc_mut().allocate_id()?;
        let k1 = s.doc_mut().allocate_id()?;
        let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
        seq.tracks.push(AnimationTrack {
            id: tid,
            name: if reverse { format!("Reassemble ({name})") } else { name },
            kind: TrackKind::Explosion,
            target: AnimTarget::Explosion { id },
            visible: true,
            locked: false,
            muted: false,
            speed: 1.0,
            start_secs: 0.0,
            end_secs: dur,
            color_index: 4,
            keyframes: vec![
                Keyframe { id: k0, time_secs: 0.0, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: 0.0 } },
                Keyframe { id: k1, time_secs: dur, interp: InterpMode::Smooth, value: KeyframeValue::Scalar { value: 1.0 } },
            ],
            camera_path_id: None,
            spin: None,
        });
        Some(tid)
    } else {
        None
    };
    Ok(json!({ "id": id, "moves": moves_count, "track_id": track_id }))
}

fn explosion_update(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.explosion.update";
    let seq_id = active_seq_id(s, p, CMD)?;
    let eid = p.get("explosion").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`explosion` id required"))?;
    let moves_override: Option<Vec<ExplosionMove>> = match p.get("moves") {
        Some(v) => {
            let mv: Vec<ExplosionMove> = serde_json::from_value(v.clone()).map_err(|_| bad(CMD, "invalid `moves` list"))?;
            if mv.len() > MAX_EXPLOSION_MOVES {
                return Err(bad(CMD, "too many explosion moves"));
            }
            Some(mv)
        }
        None => None,
    };
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    let ex = seq.explosion_mut(eid).ok_or_else(|| bad(CMD, format!("no explosion {eid}")))?;
    if let Some(n) = str_(p, "name").map(str::trim).filter(|x| !x.is_empty()) {
        ex.name = n.chars().take(128).collect();
    }
    if let Some(sc) = p.get("distance_scale").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        ex.distance_scale = sc.clamp(0.05, 100.0);
    }
    if let Some(sq) = bool_(p, "sequential") {
        ex.sequential = sq;
    }
    if let Some(rv) = bool_(p, "reverse") {
        ex.reverse = rv;
    }
    if let Some(dm) = p.get("direction_mode") {
        if let Ok(m) = serde_json::from_value(dm.clone()) {
            ex.direction_mode = m;
        }
    }
    if let Some(ip) = p.get("interp").and_then(Value::as_str).and_then(InterpMode::parse) {
        ex.interp = ip;
    }
    if let Some(mv) = moves_override {
        ex.moves = mv;
    }
    Ok(json!({ "id": eid }))
}

fn explosion_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.explosion.delete";
    let seq_id = active_seq_id(s, p, CMD)?;
    let eid = p.get("explosion").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`explosion` id required"))?;
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.explosions.retain(|ex| ex.id != eid);
    seq.tracks.retain(|tr| tr.target != AnimTarget::Explosion { id: eid });
    Ok(json!({ "deleted": eid }))
}

fn marker_add(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.marker.add";
    let seq_id = ensure_active_seq(s, p, CMD)?;
    let time_secs = p.get("time_secs").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0).clamp(0.0, MAX_DURATION_SECS);
    let label = safe_name(str_(p, "label"), "Marker");
    let id = s.doc_mut().allocate_id()?;
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.markers.push(TimelineMarker { id, time_secs, label });
    seq.markers.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
    Ok(json!({ "id": id }))
}

fn marker_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.marker.delete";
    let seq_id = active_seq_id(s, p, CMD)?;
    let mid = p.get("marker").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "`marker` id required"))?;
    let seq = s.doc_mut().animations.sequence_mut(seq_id).ok_or_else(|| bad(CMD, "sequence not found"))?;
    seq.markers.retain(|m| m.id != mid);
    Ok(json!({ "deleted": mid }))
}

fn script_run(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.script.run";
    let script = str_(p, "script").ok_or_else(|| bad(CMD, "`script` string is required"))?;
    if script.len() > 64_000 {
        return Err(bad(CMD, "script exceeds 64 KB limit"));
    }
    let seq_id = ensure_active_seq(s, p, CMD)?;
    let existing_name = s.doc.animations.sequence(seq_id).map(|sq| sq.name.clone()).unwrap_or_else(|| "Script Animation".to_string());
    let name = safe_name(str_(p, "name"), &existing_name);
    let cam = default_camera(s);
    let mut next_id = s.doc.next_id;
    let mut alloc = || -> Result<u64> {
        let id = next_id.max(1);
        next_id = id.checked_add(1).ok_or_else(|| bad(CMD, "id overflow"))?;
        Ok(id)
    };
    let compiled = compile_script(s, script, &cam, seq_id, &name, &mut alloc)?;
    let track_count = compiled.tracks.len();
    let doc = s.doc_mut();
    doc.next_id = next_id;
    if let Some(target) = doc.animations.sequence_mut(seq_id) {
        *target = compiled;
    }
    Ok(json!({ "id": seq_id, "tracks": track_count }))
}

fn export_cmd(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "animation.export";
    let seq_id = active_seq_id(s, p, CMD)?;
    let seq = s.doc.animations.sequence(seq_id).cloned().ok_or_else(|| bad(CMD, "sequence not found"))?;
    let path = str_(p, "path").filter(|x| !x.trim().is_empty()).ok_or_else(|| bad(CMD, "`path` is required"))?.to_string();
    let mut settings = seq.export.clone();
    if let Some(fmt) = p.get("format").and_then(Value::as_str) {
        settings.format = match fmt.to_ascii_lowercase().as_str() {
            "mp4" | "h264" => ExportFormat::Mp4,
            "webm" | "vp9" => ExportFormat::Webm,
            "png" | "png_sequence" => ExportFormat::PngSequence,
            "gif" => ExportFormat::Gif,
            "apng" => ExportFormat::Apng,
            _ => return Err(bad(CMD, format!("unknown export format `{fmt}`"))),
        };
    }
    if let Some(w) = p.get("width").and_then(Value::as_u64) {
        settings.width = (w as u32).clamp(16, 4096);
    }
    if let Some(h) = p.get("height").and_then(Value::as_u64) {
        settings.height = (h as u32).clamp(16, 4096);
    }
    if let Some(fps) = p.get("fps").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        settings.fps = fps.clamp(1.0, 120.0);
    }
    if let Some(q) = p.get("quality").and_then(Value::as_u64) {
        settings.quality = (q as u8).clamp(10, 100);
    }
    if let Some(br) = p.get("bitrate_kbps").and_then(Value::as_u64) {
        settings.bitrate_kbps = (br as u32).clamp(500, 100_000);
    }
    if let Some(bg) = p.get("background") {
        if let Some(name) = bg.as_str() {
            settings.background = match name.to_ascii_lowercase().as_str() {
                "light" => ExportBackground::Light,
                "dark" => ExportBackground::Dark,
                "transparent" => ExportBackground::Transparent,
                _ => return Err(bad(CMD, format!("unknown background `{name}`"))),
            };
        } else if let Ok(parsed) = serde_json::from_value(bg.clone()) {
            settings.background = parsed;
        }
    }
    if let Some(v) = bool_(p, "show_edges") {
        settings.show_edges = v;
    }
    if let Some(v) = bool_(p, "show_shadows") {
        settings.show_shadows = v;
    }
    if let Some(v) = bool_(p, "show_grid") {
        settings.show_grid = v;
    }
    if let Some(v) = bool_(p, "show_axes") {
        settings.show_axes = v;
    }
    if let Some(v) = bool_(p, "final_quality") {
        settings.final_quality = v;
    }
    let total = seq.total_frames();
    let start_frame = p.get("start_frame").and_then(Value::as_u64).unwrap_or(0) as usize;
    let end_frame = p.get("end_frame").and_then(Value::as_u64).map(|n| n as usize).unwrap_or(total.saturating_sub(1));
    let req = ExportRequest { output_path: path, settings, start_frame, end_frame };
    let out = export_sequence(s, &seq, default_camera(s), &req, None)?;
    Ok(json!({
        "path": out.path,
        "format": out.format.extension(),
        "frames": out.frames,
        "width": out.width,
        "height": out.height,
        "fps": out.fps,
        "bytes": out.bytes,
        "renderer": out.renderer,
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;
    use tanit_doc::animation::{ExportBackground, ExportFormat, ExportSettings};

    use crate::animation::{AnimationPreset, evaluate_sequence};
    use crate::animation_export::{ExportRequest, export_sequence_with, ffmpeg_available};
    use crate::capture::{Picture, Renderer};
    use crate::Session;

    #[test]
    fn sequence_track_keyframe_lifecycle_and_locked_refusal() {
        let mut s = Session::new();
        let created = s.execute("animation.sequence.create", &json!({"name": "Demo", "duration_secs": 8.0, "fps": 24.0, "looping": true})).unwrap();
        let seq_id = created["id"].as_u64().unwrap();

        let renamed = s.execute("animation.sequence.rename", &json!({"sequence": seq_id, "name": "Product Demo"})).unwrap();
        assert_eq!(renamed["name"], "Product Demo");

        let dup = s.execute("animation.sequence.duplicate", &json!({"sequence": seq_id})).unwrap();
        let dup_id = dup["id"].as_u64().unwrap();
        assert_ne!(dup_id, seq_id);
        s.execute("animation.sequence.select", &json!({"sequence": seq_id})).unwrap();

        let tr = s.execute("animation.track.add", &json!({"kind": "translation", "target": {"kind": "assembly"}, "name": "Slide"})).unwrap();
        let tid = tr["id"].as_u64().unwrap();

        let k0 = s
            .execute(
                "animation.keyframe.set",
                &json!({"track": tid, "time_secs": 0.0, "interp": "ease_in_out", "value": {"type": "translation", "offset": [0, 0, 0]}}),
            )
            .unwrap()["id"]
            .as_u64()
            .unwrap();
        let k1 = s
            .execute(
                "animation.keyframe.set",
                &json!({"track": tid, "time_secs": 4.0, "interp": "smooth", "value": {"type": "translation", "offset": [100, 0, 0]}}),
            )
            .unwrap()["id"]
            .as_u64()
            .unwrap();

        s.execute("animation.keyframe.move", &json!({"track": tid, "keyframe": k1, "time_secs": 6.0})).unwrap();
        s.execute("animation.keyframe.interp", &json!({"track": tid, "keyframe": k0, "interp": "ease_out"})).unwrap();
        let pasted = s.execute("animation.keyframe.copy_paste", &json!({"source_track": tid, "keyframe": k1, "time_secs": 7.5})).unwrap()["id"].as_u64().unwrap();
        assert_ne!(pasted, k1);

        // Lock track prevents edits.
        s.execute("animation.track.update", &json!({"track": tid, "locked": true})).unwrap();
        assert!(s.execute("animation.keyframe.delete", &json!({"track": tid, "keyframe": pasted})).is_err());
        s.execute("animation.track.update", &json!({"track": tid, "locked": false})).unwrap();
        s.execute("animation.keyframe.delete", &json!({"track": tid, "keyframe": pasted})).unwrap();

        // Duplicate & delete track.
        let tdup = s.execute("animation.track.duplicate", &json!({"track": tid})).unwrap()["id"].as_u64().unwrap();
        s.execute("animation.track.delete", &json!({"track": tdup})).unwrap();

        // Save/reload JSON round-trip preserves everything.
        let json_str = serde_json::to_string(&s.doc).unwrap();
        let loaded: tanit_doc::Document = serde_json::from_str(&json_str).unwrap();
        assert_eq!(loaded.animations.sequences.len(), 2);
        assert_eq!(loaded.animations.sequence(seq_id).unwrap().tracks.len(), 1);

        // Delete duplicate sequence.
        s.execute("animation.sequence.delete", &json!({"sequence": dup_id})).unwrap();
        assert_eq!(s.doc.animations.sequences.len(), 1);
    }

    #[test]
    fn sketch_as_camera_path_is_non_destructive() {
        let mut s = Session::new();
        let sk = s.execute("sketch.create", &json!({"plane": "XY"})).unwrap();
        let sketch_id = sk["id"].as_u64().or_else(|| sk["sketch"].as_u64()).unwrap();
        s.execute("sketch.line", &json!({"a": [0, 0], "b": [100, 0]})).unwrap();
        s.execute("sketch.line", &json!({"a": [100, 0], "b": [100, 80]})).unwrap();
        s.execute("sketch.finish", &json!({})).unwrap();

        let before_features = s.doc.features.clone();
        let res = s.execute("animation.camera_path.from_sketch", &json!({"sketch": sketch_id, "attach_track": true})).unwrap();
        assert!(res["samples"].as_u64().unwrap() >= 3);
        assert!(res["track_id"].as_u64().is_some());
        assert_eq!(s.doc.features.len(), before_features.len(), "sketch-as-path must not alter CAD features");

        let seq = s.doc.animations.active_sequence().unwrap();
        let frame = evaluate_sequence(&s, seq, 2.5, &tanit_viewport::Camera::default());
        assert!(frame.camera.is_some(), "camera path must evaluate to a camera pose");
    }

    #[test]
    fn all_nine_presets_generate_editable_sequences() {
        let mut s = Session::new();
        for preset in AnimationPreset::ALL {
            let res = s.execute("animation.preset.apply", &json!({"preset": preset.id()})).unwrap();
            let id = res["id"].as_u64().unwrap();
            let seq = s.doc.animations.sequence(id).unwrap();
            assert!(!seq.tracks.is_empty(), "preset {} should create tracks", preset.id());
            let _ = evaluate_sequence(&s, seq, seq.duration_secs * 0.5, &tanit_viewport::Camera::default());
        }
        assert_eq!(s.doc.animations.sequences.len(), 9);
    }

    #[test]
    fn old_document_without_animations_opens_cleanly() {
        let s = Session::new();
        let mut v = serde_json::to_value(&s.doc).unwrap();
        if let Some(obj) = v.as_object_mut() {
            obj.remove("animations");
        }
        let back: tanit_doc::Document = serde_json::from_value(v).unwrap();
        assert!(back.animations.is_empty());
    }

    #[test]
    fn export_mp4_png_gif_apng_with_mock_renderer() {
        let mut s = Session::new();
        s.execute("animation.preset.apply", &json!({"preset": "orbit_camera"})).unwrap();
        let seq = s.doc.animations.active_sequence().unwrap().clone();
        let cam = tanit_viewport::Camera::default();

        let mock: Arc<Renderer> = Arc::new(|_scene, _cam, w, h| {
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    rgba.extend_from_slice(&[((x * 4) & 255) as u8, ((y * 4) & 255) as u8, 160, 255]);
                }
            }
            Ok(Picture { rgba, renderer: "cpu" })
        });

        let dir = std::env::temp_dir().join(format!("tanit-anim-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // PNG sequence with transparency.
        let png_dir = dir.join("frames");
        let out_png = export_sequence_with(
            &s,
            &seq,
            cam,
            &ExportRequest {
                output_path: png_dir.to_string_lossy().to_string(),
                settings: ExportSettings { format: ExportFormat::PngSequence, width: 64, height: 48, fps: 10.0, background: ExportBackground::Transparent, ..Default::default() },
                start_frame: 0,
                end_frame: 3,
            },
            Some(&mock),
            None,
            None,
        )
        .unwrap();
        assert_eq!(out_png.frames, 4);
        assert!(png_dir.join("frame-0001.png").exists());
        assert!(png_dir.join("frame-0004.png").exists());

        // GIF export.
        let gif_path = dir.join("out.gif");
        let out_gif = export_sequence_with(
            &s,
            &seq,
            cam,
            &ExportRequest {
                output_path: gif_path.to_string_lossy().to_string(),
                settings: ExportSettings { format: ExportFormat::Gif, width: 64, height: 48, fps: 10.0, ..Default::default() },
                start_frame: 0,
                end_frame: 3,
            },
            Some(&mock),
            None,
            None,
        )
        .unwrap();
        assert!(out_gif.bytes > 0 && gif_path.exists());

        // APNG export.
        let apng_path = dir.join("out.apng");
        let out_apng = export_sequence_with(
            &s,
            &seq,
            cam,
            &ExportRequest {
                output_path: apng_path.to_string_lossy().to_string(),
                settings: ExportSettings { format: ExportFormat::Apng, width: 64, height: 48, fps: 10.0, background: ExportBackground::Transparent, ..Default::default() },
                start_frame: 0,
                end_frame: 3,
            },
            Some(&mock),
            None,
            None,
        )
        .unwrap();
        assert!(out_apng.bytes > 0 && apng_path.exists());

        // MP4 (H.264) export when FFmpeg is installed.
        if ffmpeg_available() {
            let mp4_path = dir.join("out.mp4");
            let out_mp4 = export_sequence_with(
                &s,
                &seq,
                cam,
                &ExportRequest {
                    output_path: mp4_path.to_string_lossy().to_string(),
                    settings: ExportSettings { format: ExportFormat::Mp4, width: 64, height: 48, fps: 10.0, ..Default::default() },
                    start_frame: 0,
                    end_frame: 4,
                },
                Some(&mock),
                None,
                None,
            )
            .unwrap();
            assert!(out_mp4.bytes > 100 && mp4_path.exists());
            let probe = std::process::Command::new("ffprobe")
                .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=codec_name", "-of", "default=noprint_wrappers=1:nokey=1"])
                .arg(&mp4_path)
                .output()
                .unwrap();
            assert_eq!(String::from_utf8_lossy(&probe.stdout).trim(), "h264");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
