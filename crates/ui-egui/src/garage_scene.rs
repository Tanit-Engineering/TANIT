//! Modular 3D Environment Scene Mode controller for TANIT (Garage -> Hangar -> Yard).
//!
//! - The CAD solid **never moves**: instead, the active environment smoothly transforms around
//!   the solid so the chosen support surface (green cutting mat, garage floor zone, 747-8 hangar
//!   hall, taxi lane, large vessel zone, or open apron) always sits flush beneath
//!   `model_bounds.min.z` — guaranteeing the solid never sinks under the table or floor.
//! - Only **one** environment GLB (`garage_workshop_TANIT.glb` OR `hangar_747_yard.glb`) is ever
//!   loaded on the GPU at a time; switching tiers lazily drops the previous GLB to keep VRAM flat.
//! - Smooth continuous fade transition (`0.0..=1.0`) when toggling Scene Mode or swapping GLBs.
//! - Manual 3D gizmo (`Triad`) translates/rotates the environment offset relative to the stationary solid.

use crate::SolveApp;
use crate::gizmo::{Change, Triad};
use cad_values::Vec3;
use tanit_viewport::Camera;
use tanit_viewport::vec::Bounds;
use tanit_viewport_gpu::garage::{
    EnvKind, GarageConfig, GarageQuality, PlacementResult, PlacementZone, compute_placement, confine_camera_in_bounds, transformed_box_bounds,
};

const IDENT4: [[f64; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// Runtime state for Scene Mode (never modifies the `.tn` document).
#[derive(Clone, Debug, Default)]
pub struct GarageState {
    pub enabled: bool,
    /// Smooth transition opacity: `0.0` = Normal Mode, `1.0` = fully visible Scene Mode.
    pub transition: f32,
    /// Last frame timestamp (seconds) for smooth delta-time animation.
    last_time: Option<f64>,
    pub placement: Option<PlacementResult>,
    /// User's manual translation offset (mm, Z-up) relative to the stationary solid.
    pub manual_offset: Vec3,
    /// User's manual rotation about world Z (radians) relative to the stationary solid.
    pub manual_yaw: f64,
    /// Smoothly interpolated environment transform (world-space) currently being rendered.
    env_tx: [f64; 3],
    env_yaw: f64,
    env_initialized: bool,
    /// Snapshot captured at the start of a gizmo drag.
    drag_origin_offset: Vec3,
    drag_origin_yaw: f64,
    /// Saved camera states so Normal <-> Scene switches are lossless.
    pub saved_normal_camera: Option<Camera>,
    pub saved_scene_camera: Option<Camera>,
    /// Last GPU load error, if any (cleared on retry or toggle).
    pub load_error: Option<String>,
    /// Last model bounds used for automatic placement.
    last_bounds: Option<Bounds>,
}

/// True when Scene Mode is currently enabled.
pub fn on(app: &SolveApp) -> bool {
    app.garage.enabled
}

/// True when the environment is enabled or still smoothly fading out.
pub fn visible(app: &SolveApp) -> bool {
    app.garage.enabled || app.garage.transition > 0.001
}

/// Active environment GLB kind for the current placement (`Garage` by default).
pub fn active_env_kind(app: &SolveApp) -> EnvKind {
    app.garage.placement.as_ref().map_or(EnvKind::Garage, |p| p.zone.env_kind())
}

/// Active local confinement bounds (garage room, hangar hall, or 500×500m yard).
fn active_local_bounds(app: &SolveApp) -> (Vec3, Vec3) {
    let cfg = GarageConfig::default();
    app.garage.placement.as_ref().map_or((cfg.room_min, cfg.room_max), |p| p.zone.room_bounds(&cfg))
}

/// Smoothstep easing curve on `[0, 1]`.
fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Compute the combined world-space bounds (mm, Z-up) of visible CAD bodies in the active document.
pub fn model_bounds(app: &SolveApp) -> Bounds {
    let bb = crate::viewport::model_bounds(app);
    if bb.is_empty() { Bounds::default() } else { Bounds { min: bb.min, max: bb.max } }
}

/// Current world-space 4×4 matrix placing the active environment around the stationary solid.
pub fn env_matrix_f64(app: &SolveApp) -> [[f64; 4]; 4] {
    if !app.garage.env_initialized {
        if let Some(p) = &app.garage.placement {
            return p.garage_transform(app.garage.manual_offset, app.garage.manual_yaw);
        }
        return IDENT4;
    }
    let (s, c) = app.garage.env_yaw.sin_cos();
    let [tx, ty, tz] = app.garage.env_tx;
    [[c, s, 0.0, 0.0], [-s, c, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [tx, ty, tz, 1.0]]
}

fn env_matrix_f32(m: &[[f64; 4]; 4]) -> [[f32; 4]; 4] {
    m.map(|col| col.map(|v| v as f32))
}

fn extract_tx_yaw(m: &[[f64; 4]; 4]) -> ([f64; 3], f64) {
    let tx = [m[3][0], m[3][1], m[3][2]];
    let yaw = m[0][1].atan2(m[0][0]);
    (tx, yaw)
}

fn bounds_changed(a: Option<&Bounds>, b: &Bounds) -> bool {
    let Some(a) = a else { return true };
    if a.is_empty() != b.is_empty() {
        return true;
    }
    if a.is_empty() {
        return false;
    }
    (a.min.x - b.min.x).abs() > 1.0
        || (a.min.y - b.min.y).abs() > 1.0
        || (a.min.z - b.min.z).abs() > 1.0
        || (a.max.x - b.max.x).abs() > 1.0
        || (a.max.y - b.max.y).abs() > 1.0
        || (a.max.z - b.max.z).abs() > 1.0
}

/// Update placement if the model/sketch bounds changed (e.g. while sketching or extruding).
/// Automatically routes across:
///   Workbench Mat -> Garage Floor -> 747-8 Hangar Hall -> Yard Taxi Lane -> Large Vessel Zone -> Open Apron.
fn refresh_placement_if_needed(app: &mut SolveApp) {
    let bounds = model_bounds(app);
    if !bounds_changed(app.garage.last_bounds.as_ref(), &bounds) && app.garage.placement.is_some() {
        return;
    }
    let prev_zone = app.garage.placement.as_ref().map(|p| p.zone);
    let prev_env = prev_zone.map(PlacementZone::env_kind);
    let cfg = GarageConfig::default();
    let placement = compute_placement(&bounds, &cfg, app.preferences.garage_zone_margin_mm);
    let next_env = placement.zone.env_kind();
    let zone_changed = prev_zone.is_some() && prev_zone != Some(placement.zone);
    let env_changed = prev_env.is_some() && prev_env != Some(next_env);

    if zone_changed {
        app.garage.manual_offset = Vec3::ZERO;
        app.garage.manual_yaw = 0.0;
    }
    if env_changed {
        // Snap transform immediately when swapping GLB asset and fade smoothly back in.
        let target_m = placement.garage_transform(Vec3::ZERO, 0.0);
        let (tx, yaw) = extract_tx_yaw(&target_m);
        app.garage.env_tx = tx;
        app.garage.env_yaw = yaw;
        app.garage.env_initialized = true;
        app.garage.transition = 0.0;
        app.garage.load_error = None;
    }
    if zone_changed || prev_zone.is_none() {
        app.set_status(placement.message.clone(), false);
    }
    app.garage.last_bounds = Some(bounds);
    app.garage.placement = Some(placement);
}

/// Advance the smooth fade transition and smooth environment-to-model sliding.
/// Returns `true` if another animation frame should be requested.
pub fn tick(app: &mut SolveApp) -> bool {
    let now = app.now;
    let dt = match app.garage.last_time {
        Some(prev) => (now - prev).clamp(0.0, 0.05) as f32,
        None => 1.0 / 60.0,
    };
    app.garage.last_time = Some(now);

    let mut animating = false;

    // 1. Keep placement synced to live sketch/solid geometry while in Scene Mode.
    if app.garage.enabled {
        refresh_placement_if_needed(app);
    }

    // 2. Smooth continuous opacity transition (0.0 = Normal, 1.0 = active environment).
    let target_t = if app.garage.enabled { 1.0 } else { 0.0 };
    if (app.garage.transition - target_t).abs() > 0.001 {
        let speed = 2.6; // ~0.38s smooth fade
        if app.garage.transition < target_t {
            app.garage.transition = (app.garage.transition + dt * speed).min(target_t);
        } else {
            app.garage.transition = (app.garage.transition - dt * speed).max(target_t);
        }
        animating = true;
    } else {
        app.garage.transition = target_t;
    }

    // 3. Smoothly slide/rotate the active environment around the stationary solid.
    if let Some(p) = &app.garage.placement {
        let target_m = p.garage_transform(app.garage.manual_offset, app.garage.manual_yaw);
        let (target_tx, target_yaw) = extract_tx_yaw(&target_m);
        if !app.garage.env_initialized {
            app.garage.env_tx = target_tx;
            app.garage.env_yaw = target_yaw;
            app.garage.env_initialized = true;
        } else {
            let alpha = 1.0 - f64::from((-dt * 10.0).exp());
            let mut moved = false;
            for i in 0..3 {
                let diff = target_tx[i] - app.garage.env_tx[i];
                if diff.abs() > 0.25 {
                    app.garage.env_tx[i] += diff * alpha;
                    moved = true;
                } else {
                    app.garage.env_tx[i] = target_tx[i];
                }
            }
            let mut dyaw = target_yaw - app.garage.env_yaw;
            while dyaw > std::f64::consts::PI {
                dyaw -= std::f64::consts::TAU;
            }
            while dyaw < -std::f64::consts::PI {
                dyaw += std::f64::consts::TAU;
            }
            if dyaw.abs() > 1e-4 {
                app.garage.env_yaw += dyaw * alpha;
                moved = true;
            } else {
                app.garage.env_yaw = target_yaw;
            }
            if moved {
                animating = true;
            }
        }
    }

    animating
}

/// Toggle between Normal Mode and Scene Mode with a smooth continuous transition.
/// The CAD solid **never moves** — the right environment smoothly fits around it and fades in/out.
pub fn toggle(app: &mut SolveApp) {
    app.cam_anim = None;
    if app.garage.enabled {
        app.garage.saved_scene_camera = Some(app.cam);
        app.garage.enabled = false;
        if let Some(normal) = app.garage.saved_normal_camera.take() {
            app.cam_anim = Some(tanit_viewport::CameraAnim::new(app.cam, normal, app.now));
        }
        app.set_status("Returning to Normal Mode", false);
        return;
    }

    app.garage.saved_normal_camera = Some(app.cam);
    app.garage.enabled = true;
    app.garage.load_error = None;
    let cfg = GarageConfig::default();
    let bounds = model_bounds(app);
    let placement = compute_placement(&bounds, &cfg, app.preferences.garage_zone_margin_mm);
    let target_m = placement.garage_transform(Vec3::ZERO, 0.0);
    let (target_tx, target_yaw) = extract_tx_yaw(&target_m);
    app.garage.env_tx = target_tx;
    app.garage.env_yaw = target_yaw;
    app.garage.env_initialized = true;
    app.garage.last_bounds = Some(bounds);
    app.garage.manual_offset = Vec3::ZERO;
    app.garage.manual_yaw = 0.0;
    app.set_status(placement.message.clone(), false);

    let (bmin, bmax) = placement.zone.room_bounds(&cfg);
    let mut target_cam = app.cam;
    if !(target_cam.fov > 0.2) {
        target_cam.fov = 52.0_f64.to_radians();
    }
    confine_camera_in_bounds(&mut target_cam, bmin, bmax, &target_m);
    app.garage.placement = Some(placement);
    app.cam_anim = Some(tanit_viewport::CameraAnim::new(app.cam, target_cam, app.now));
}

/// Clear manual gizmo offsets and re-run automatic placement for the current model.
pub fn reset_placement(app: &mut SolveApp) {
    let cfg = GarageConfig::default();
    let bounds = model_bounds(app);
    let placement = compute_placement(&bounds, &cfg, app.preferences.garage_zone_margin_mm);
    app.garage.last_bounds = Some(bounds);
    app.garage.manual_offset = Vec3::ZERO;
    app.garage.manual_yaw = 0.0;
    app.set_status(placement.message.clone(), false);
    app.garage.placement = Some(placement);
}

/// Clamp the active camera inside the active environment box (garage, hangar hall, or yard).
pub fn confine_if_active(app: &mut SolveApp) {
    if app.garage.enabled {
        let m = env_matrix_f64(app);
        let (bmin, bmax) = active_local_bounds(app);
        confine_camera_in_bounds(&mut app.cam, bmin, bmax, &m);
    }
}

/// Return a confined copy of `cam` for rendering while Scene Mode is active.
pub fn confine_camera_copy(app: &SolveApp, mut cam: Camera) -> Camera {
    if app.garage.enabled {
        let m = env_matrix_f64(app);
        let (bmin, bmax) = active_local_bounds(app);
        confine_camera_in_bounds(&mut cam, bmin, bmax, &m);
    }
    cam
}

/// World-space bounding box of the active environment (mm, Z-up).
pub fn room_bounds(app: &SolveApp) -> Bounds {
    let m = env_matrix_f64(app);
    let (bmin, bmax) = active_local_bounds(app);
    transformed_box_bounds(bmin, bmax, &m)
}

/// Synchronize the single-slot lazy `GarageGpu` renderer with `app.garage` and `app.preferences`.
/// Only ONE environment GLB (Garage OR Hangar/Yard) is ever resident on the GPU at a time.
pub fn sync_gpu(app: &mut SolveApp, rs: &egui_wgpu::RenderState) {
    let _animating = tick(app);
    let fade = smoothstep(app.garage.transition);
    let want_visible = app.garage.enabled || fade > 0.001;
    let ambient = app.preferences.garage_ambient;
    let intensity = app.preferences.garage_light_intensity;
    let quality = GarageQuality::from_name(&app.preferences.garage_quality);
    let env_kind = active_env_kind(app);
    let custom_path = app.preferences.garage_custom_glb.clone();
    let model = env_matrix_f32(&env_matrix_f64(app));

    let mut w = rs.renderer.write();
    let Some(renderer) = w.callback_resources.get_mut::<tanit_viewport_gpu::view::Renderer>() else {
        return;
    };

    if want_visible && renderer.loaded_env_kind() != Some(env_kind) && app.garage.load_error.is_none() {
        #[cfg(not(target_arch = "wasm32"))]
        let loaded = if env_kind == EnvKind::Garage && !custom_path.trim().is_empty() {
            match std::fs::read(custom_path.trim()) {
                Ok(bytes) => renderer.ensure_env_loaded(&rs.device, &rs.queue, env_kind, &bytes),
                Err(e) => Err(format!("could not read custom garage GLB ({custom_path}): {e}")),
            }
        } else {
            let bytes = match env_kind {
                EnvKind::Garage => tanit_viewport_gpu::garage::BUNDLED_GARAGE_GLB,
                EnvKind::HangarYard => tanit_viewport_gpu::garage::BUNDLED_HANGAR_GLB,
            };
            renderer.ensure_env_loaded(&rs.device, &rs.queue, env_kind, bytes)
        };
        #[cfg(target_arch = "wasm32")]
        let loaded: Result<(), String> = {
            let _ = custom_path;
            Err("Bundled native environment GLB is unavailable in this web build".into())
        };
        if let Err(err) = loaded {
            app.set_status(err.clone(), true);
            app.garage.load_error = Some(err);
            app.garage.enabled = false;
            app.garage.transition = 0.0;
            renderer.set_garage_state(0.0, model, ambient, intensity, quality, env_kind);
            return;
        }
    }

    renderer.set_garage_state(fade, model, ambient, intensity, quality, env_kind);
}

/// Draw and handle the 3D move/rotate gizmo (`Triad`) on the active support zone.
/// Adjusts the environment position/yaw relative to the stationary solid; Z is clamped so the solid
/// can never sink below the table, hangar floor, or yard apron.
pub fn draw_gizmo(app: &mut SolveApp, ui: &mut egui::Ui, painter: &egui::Painter, proj: &crate::viewport::Proj) {
    // Keep repainting smoothly while fading in/out or sliding between zones.
    let target_t = if app.garage.enabled { 1.0 } else { 0.0 };
    if (app.garage.transition - target_t).abs() > 0.001 {
        ui.ctx().request_repaint();
    }
    if !app.garage.enabled || !app.preferences.garage_show_gizmo {
        return;
    }
    let Some(placement) = app.garage.placement.clone() else { return };
    if placement.zone == PlacementZone::ExceedsSpace {
        return;
    }
    let center = placement.gizmo_center(app.garage.manual_offset);
    let triad =
        Triad { center, translate: true, rotate: true, frame: [Vec3::X, Vec3::Y, Vec3::Z], axes: [true, true, false], rings: [false, false, true] };
    let id = egui::Id::unique("garage_scene_gizmo");
    let Some(drag) = crate::gizmo::show(ui, painter, proj, id, &triad, 1.0) else { return };
    if drag.started {
        app.garage.drag_origin_offset = app.garage.manual_offset;
        app.garage.drag_origin_yaw = app.garage.manual_yaw;
    }
    let cfg = GarageConfig::default();
    let zone = match placement.zone {
        PlacementZone::WorkbenchMat => cfg.workbench_mat,
        PlacementZone::GarageFloor => cfg.floor_zone,
        PlacementZone::HangarHall => cfg.hangar_hall,
        PlacementZone::YardTaxiLane => cfg.yard_taxi_lane,
        PlacementZone::YardLargeVessel => cfg.yard_large_vessel,
        PlacementZone::YardOpenApron | PlacementZone::ExceedsSpace => cfg.yard_open_apron,
    };
    let half_x = (zone.usable_size_xy[0] * 0.5).max(50.0);
    let half_y = (zone.usable_size_xy[1] * 0.5).max(50.0);

    match drag.change {
        Change::Translate(delta) => {
            app.garage.manual_offset.x = (app.garage.drag_origin_offset.x + delta.x).clamp(-half_x, half_x);
            app.garage.manual_offset.y = (app.garage.drag_origin_offset.y + delta.y).clamp(-half_y, half_y);
            // Solid never sinks below the table, hangar floor, or yard apron.
            app.garage.manual_offset.z = 0.0;
        }
        Change::Rotate { axis: 2, angle } => {
            app.garage.manual_yaw = app.garage.drag_origin_yaw + angle;
        }
        Change::Rotate { .. } => {}
    }
}
