//! Modular 3D garage workshop environment: bundled GLB loader (Y-up metres -> Z-up mm),
//! automatic workbench/floor placement solver, enclosed camera confinement, and wgpu renderer.
//!
//! Zero cost when Scene Mode is disabled: GPU resources are lazily created on first draw.

use cad_values::Vec3;
use tanit_viewport::Camera;
use tanit_viewport::vec::Bounds;
use wgpu::util::DeviceExt;

/// The bundled default garage workshop GLB (Y-up, metres; origin = Large Part Zone centre).
#[cfg(not(target_arch = "wasm32"))]
pub const BUNDLED_GARAGE_GLB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/package-inputs/assets/garage/garage_workshop_TANIT.glb"));

/// The bundled 747-8 hangar & 500×500 m yard GLB (Y-up, metres; origin = hangar floor centre).
#[cfg(not(target_arch = "wasm32"))]
pub const BUNDLED_HANGAR_GLB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/package-inputs/assets/garage/hangar_747_yard.glb"));

/// Compact vertex for environment meshes: position (mm, Z-up), normal, UV, vertex color (RGB).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EnvVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 3],
}

impl EnvVertex {
    fn to_bytes(self) -> [u8; 44] {
        let mut b = [0u8; 44];
        for (i, v) in self.pos.iter().chain(&self.normal).chain(&self.uv).chain(&self.color).enumerate() {
            b[i * 4..(i + 1) * 4].copy_from_slice(&v.to_le_bytes());
        }
        b
    }
}

/// Which physical environment GLB owns a placement zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvKind {
    /// Enclosed garage workshop (`garage_workshop_TANIT.glb`).
    Garage = 0,
    /// 747-8 maintenance hangar & 500×500 m apron yard (`hangar_747_yard.glb`).
    HangarYard = 1,
}

impl EnvKind {
    pub fn as_f32(self) -> f32 {
        self as u8 as f32
    }
}

/// Hard safety limits so malformed/untrusted GLB files can never exhaust memory.
const MAX_GLB_BYTES: usize = 64 * 1024 * 1024;
const MAX_TRIANGLES: usize = 2_000_000;
const MAX_VERTICES: usize = 4_000_000;
const MAX_IMAGE_DIM: u32 = 4096;
const MM_PER_METRE: f64 = 1000.0;

/// Rendering quality level for the Garage 3D Scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GarageQuality {
    /// Single diffuse key light, skips glass blending (fastest).
    Low = 0,
    /// Two ceiling lights with specular, skips glass blending.
    Medium = 1,
    /// All 4 ceiling lights + task light + full PBR specular + glass.
    High = 2,
    /// Full PBR + ambient lift + Fresnel rim highlights + glass.
    Ultra = 3,
}

impl GarageQuality {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "low" => Self::Low,
            "medium" | "med" => Self::Medium,
            "ultra" => Self::Ultra,
            _ => Self::High,
        }
    }

    pub fn as_f32(self) -> f32 {
        self as u8 as f32
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Ultra => "Ultra",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        }
    }
}

/// Designation of where a CAD model is placed across the Garage -> Hangar -> Yard hierarchy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementZone {
    /// Zone A: green cutting mat on the garage workbench (`Sketch_Table`).
    WorkbenchMat,
    /// Zone B: yellow-bordered floor square inside the garage (`Large_Part_Zone`).
    GarageFloor,
    /// Zone C: 747-8 maintenance hangar hall (`84 × 92 m`, `68.4 × 76.3 × 24 m` envelope).
    HangarHall,
    /// Zone D: central aircraft taxi lane outside the hangar (`80 × 350 m`, open sky).
    YardTaxiLane,
    /// Zone E: yellow-bordered Large Vessel Zone (`80 × 420 m`, open sky).
    YardLargeVessel,
    /// Zone F: wide open apron staging area (`165 × 300 m`, open sky).
    YardOpenApron,
    /// The model does not fit inside any zone without clipping.
    ExceedsSpace,
}

impl PlacementZone {
    /// Which GLB asset hosts this zone. Only ONE GLB is kept on the GPU at a time.
    pub fn env_kind(self) -> EnvKind {
        match self {
            Self::WorkbenchMat | Self::GarageFloor => EnvKind::Garage,
            Self::HangarHall | Self::YardTaxiLane | Self::YardLargeVessel | Self::YardOpenApron | Self::ExceedsSpace => EnvKind::HangarYard,
        }
    }

    /// True if this zone is enclosed (room walls + ceiling clamp the camera).
    pub fn is_enclosed(self) -> bool {
        matches!(self, Self::WorkbenchMat | Self::GarageFloor | Self::HangarHall)
    }

    /// Interior confinement box (local mm, Z-up) for this zone.
    pub fn room_bounds(self, config: &GarageConfig) -> (Vec3, Vec3) {
        match self {
            Self::WorkbenchMat | Self::GarageFloor => (config.room_min, config.room_max),
            Self::HangarHall => (config.hangar_room_min, config.hangar_room_max),
            Self::YardTaxiLane | Self::YardLargeVessel | Self::YardOpenApron | Self::ExceedsSpace => (config.yard_bounds_min, config.yard_bounds_max),
        }
    }
}

/// Physical dimensions of a horizontal placement zone in environment-local Z-up millimetres.
#[derive(Clone, Copy, Debug)]
pub struct ZoneSpec {
    pub center_xy: [f64; 2],
    pub usable_size_xy: [f64; 2],
    pub top_z: f64,
    pub max_height_z: f64,
}

/// Configuration for both environments (garage workshop + 747-8 hangar & 500×500 m yard).
#[derive(Clone, Copy, Debug)]
pub struct GarageConfig {
    /// Garage interior walls/floor/ceiling box (mm, Z-up).
    pub room_min: Vec3,
    pub room_max: Vec3,
    /// Hangar interior walls/floor/ceiling box (mm, Z-up; `84 × 92 m`, `24.5 m` under lamps).
    pub hangar_room_min: Vec3,
    pub hangar_room_max: Vec3,
    /// Outer 500×500 m yard perimeter bounds with open-sky headroom (mm, Z-up).
    pub yard_bounds_min: Vec3,
    pub yard_bounds_max: Vec3,
    /// Zone A: green cutting mat on the workbench (1800 x 600 mat; 1700 x 500 inner grid).
    pub workbench_mat: ZoneSpec,
    /// Zone B: yellow-bordered floor square (3000 x 3000).
    pub floor_zone: ZoneSpec,
    /// Zone C: 747-8 envelope inside the hangar hall (68.4 × 76.3 × 24.0 m).
    pub hangar_hall: ZoneSpec,
    /// Zone D: central aircraft taxi lane outside the hangar (80 × 350 m, open sky).
    pub yard_taxi_lane: ZoneSpec,
    /// Zone E: Large Vessel Zone (80 × 420 m, yellow border, open sky).
    pub yard_large_vessel: ZoneSpec,
    /// Zone F: wide open apron staging area (165 × 300 m, open sky, clear of containers).
    pub yard_open_apron: ZoneSpec,
}

impl Default for GarageConfig {
    fn default() -> Self {
        Self {
            room_min: Vec3::new(-2920.0, -1920.0, 0.0),
            room_max: Vec3::new(2920.0, 2920.0, 2850.0),
            hangar_room_min: Vec3::new(-41_500.0, -45_800.0, 0.0),
            hangar_room_max: Vec3::new(41_500.0, 45_800.0, 24_500.0),
            yard_bounds_min: Vec3::new(-248_000.0, -418_000.0, 0.0),
            yard_bounds_max: Vec3::new(248_000.0, 78_000.0, 350_000.0),
            workbench_mat: ZoneSpec { center_xy: [0.0, 2520.0], usable_size_xy: [1700.0, 500.0], top_z: 903.0, max_height_z: 1300.0 },
            floor_zone: ZoneSpec { center_xy: [0.0, 0.0], usable_size_xy: [3000.0, 3000.0], top_z: 1.0, max_height_z: 2600.0 },
            hangar_hall: ZoneSpec { center_xy: [0.0, 0.0], usable_size_xy: [68_400.0, 76_300.0], top_z: 0.0, max_height_z: 24_000.0 },
            yard_taxi_lane: ZoneSpec { center_xy: [0.0, -226_500.0], usable_size_xy: [80_000.0, 350_000.0], top_z: 0.0, max_height_z: 1_000_000.0 },
            yard_large_vessel: ZoneSpec {
                center_xy: [-160_000.0, -195_000.0],
                usable_size_xy: [80_000.0, 420_000.0],
                top_z: 0.0,
                max_height_z: 1_000_000.0,
            },
            yard_open_apron: ZoneSpec {
                center_xy: [157_500.0, -142_500.0],
                usable_size_xy: [165_000.0, 300_000.0],
                top_z: 0.0,
                max_height_z: 1_000_000.0,
            },
        }
    }
}

/// Result of automatically placing a CAD model in the garage.
#[derive(Clone, Debug)]
pub struct PlacementResult {
    pub zone: PlacementZone,
    /// Rigid placement translation in mm (after yaw about world Z around local centre).
    pub anchor: Vec3,
    /// Auto-selected yaw in radians (0 or π/2 to best match zone aspect).
    pub yaw_rad: f64,
    /// Local bounding-box centre XY and bottom Z (mm).
    pub local_center_xy: [f64; 2],
    pub local_min_z: f64,
    /// Zone surface elevation (mm).
    pub surface_z: f64,
    /// Human-readable status summary.
    pub message: String,
}

impl PlacementResult {
    /// Compose the final world-space 4×4 column-major transform including manual gizmo offset.
    pub fn transform(&self, manual_offset: Vec3, manual_yaw: f64) -> [[f64; 4]; 4] {
        let yaw = self.yaw_rad + manual_yaw;
        let (s, c) = yaw.sin_cos();
        let (lx, ly) = (self.local_center_xy[0], self.local_center_xy[1]);
        let tx = self.anchor.x + manual_offset.x - (c * lx - s * ly);
        let ty = self.anchor.y + manual_offset.y - (s * lx + c * ly);
        let tz = self.anchor.z + manual_offset.z - self.local_min_z;
        [[c, s, 0.0, 0.0], [-s, c, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [tx, ty, tz, 1.0]]
    }

    /// World-space gizmo anchor point at the model's stationary bottom center (plus manual offset).
    pub fn gizmo_center(&self, manual_offset: Vec3) -> Vec3 {
        Vec3::new(self.local_center_xy[0] + manual_offset.x, self.local_center_xy[1] + manual_offset.y, self.local_min_z)
    }

    /// Transform the **garage** (from garage-local mm to CAD world mm) so that the CAD solid
    /// **stands completely still** while the chosen support surface (green mat or floor zone)
    /// aligns directly beneath the solid's bottom (`local_min_z`).
    ///
    /// Guarantees `solid.min_z >= support_surface_z` (never sinks below the table or ground).
    pub fn garage_transform(&self, manual_offset: Vec3, manual_yaw: f64) -> [[f64; 4]; 4] {
        let yaw = -(self.yaw_rad + manual_yaw);
        let (s, c) = yaw.sin_cos();
        let rx = c * self.anchor.x - s * self.anchor.y;
        let ry = s * self.anchor.x + c * self.anchor.y;
        let wx = self.local_center_xy[0] - manual_offset.x;
        let wy = self.local_center_xy[1] - manual_offset.y;
        // Clamp downward shift so the table/floor can never rise above the solid's bottom.
        let wz = self.local_min_z - manual_offset.z.max(0.0);
        let tx = wx - rx;
        let ty = wy - ry;
        let tz = wz - self.anchor.z;
        [[c, s, 0.0, 0.0], [-s, c, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [tx, ty, tz, 1.0]]
    }

    /// Rigid motion rows (3×4) matching `tanit_viewport_gpu::view::motions::MotionRows`.
    pub fn motion_rows(&self, manual_offset: Vec3, manual_yaw: f64) -> [[f32; 4]; 3] {
        let m = self.transform(manual_offset, manual_yaw);
        [
            [m[0][0] as f32, m[1][0] as f32, m[2][0] as f32, m[3][0] as f32],
            [m[0][1] as f32, m[1][1] as f32, m[2][1] as f32, m[3][1] as f32],
            [m[0][2] as f32, m[1][2] as f32, m[2][2] as f32, m[3][2] as f32],
        ]
    }
}

/// Automatically choose Zone A (workbench cutting mat) or Zone B (garage floor) from `bounds`.
/// Never rescales CAD geometry.
pub fn compute_placement(bounds: &Bounds, config: &GarageConfig, margin_mm: f64) -> PlacementResult {
    let margin = margin_mm.max(0.0).min(250.0);
    if bounds.is_empty() || !bounds.min.is_finite() || !bounds.max.is_finite() {
        return PlacementResult {
            zone: PlacementZone::WorkbenchMat,
            anchor: Vec3::new(config.workbench_mat.center_xy[0], config.workbench_mat.center_xy[1], config.workbench_mat.top_z),
            yaw_rad: 0.0,
            local_center_xy: [0.0, 0.0],
            local_min_z: 0.0,
            surface_z: config.workbench_mat.top_z,
            message: "Garage Scene: empty model — ready on workbench mat".into(),
        };
    }

    let size = bounds.max - bounds.min;
    let (w, d, h) = (size.x.abs(), size.y.abs(), size.z.abs());
    let local_center_xy = [(bounds.min.x + bounds.max.x) * 0.5, (bounds.min.y + bounds.max.y) * 0.5];
    let local_min_z = bounds.min.z;

    let try_zone = |zone: ZoneSpec, kind: PlacementZone, label: &str| -> Option<PlacementResult> {
        let fit_0 = w + 2.0 * margin <= zone.usable_size_xy[0] && d + 2.0 * margin <= zone.usable_size_xy[1];
        let fit_90 = d + 2.0 * margin <= zone.usable_size_xy[0] && w + 2.0 * margin <= zone.usable_size_xy[1];
        if (fit_0 || fit_90) && h <= zone.max_height_z {
            // Prefer keeping 0° if it fits; rotate 90° only when needed.
            let yaw_rad = if fit_0 { 0.0 } else { std::f64::consts::FRAC_PI_2 };
            let rotated = if fit_0 { "" } else { " (rotated 90°)" };
            Some(PlacementResult {
                zone: kind,
                anchor: Vec3::new(zone.center_xy[0], zone.center_xy[1], zone.top_z),
                yaw_rad,
                local_center_xy,
                local_min_z,
                surface_z: zone.top_z,
                message: format!("Placed on {label}{rotated} ({w:.0} × {d:.0} × {h:.0} mm)"),
            })
        } else {
            None
        }
    };

    if let Some(p) = try_zone(config.workbench_mat, PlacementZone::WorkbenchMat, "workbench cutting mat") {
        return p;
    }
    if let Some(p) = try_zone(config.floor_zone, PlacementZone::GarageFloor, "garage floor zone") {
        return p;
    }
    if let Some(p) = try_zone(config.hangar_hall, PlacementZone::HangarHall, "747-8 hangar hall") {
        return p;
    }
    if let Some(p) = try_zone(config.yard_taxi_lane, PlacementZone::YardTaxiLane, "yard aircraft taxi lane") {
        return p;
    }
    if let Some(p) = try_zone(config.yard_large_vessel, PlacementZone::YardLargeVessel, "yard large vessel zone") {
        return p;
    }
    if let Some(p) = try_zone(config.yard_open_apron, PlacementZone::YardOpenApron, "yard open apron") {
        return p;
    }

    PlacementResult {
        zone: PlacementZone::ExceedsSpace,
        anchor: Vec3::new(config.yard_open_apron.center_xy[0], config.yard_open_apron.center_xy[1], config.yard_open_apron.top_z),
        yaw_rad: 0.0,
        local_center_xy,
        local_min_z,
        surface_z: config.yard_open_apron.top_z,
        message: format!(
            "Model ({:.1} × {:.1} × {:.1} m) exceeds yard apron ({:.0} × {:.0} m)",
            w / 1000.0,
            d / 1000.0,
            h / 1000.0,
            config.yard_open_apron.usable_size_xy[0] / 1000.0,
            config.yard_open_apron.usable_size_xy[1] / 1000.0
        ),
    }
}

/// Clamp `cam.target` and `cam.distance` so the camera eye and near plane can never leave the enclosed garage.
pub fn confine_camera(cam: &mut Camera, config: &GarageConfig) {
    // Always enforce perspective and Z-up inside the enclosed garage so walls never clip or rotate out of frame.
    cam.up = tanit_viewport::UpAxis::Z;
    cam.frame = None;
    if !(cam.fov > 0.2) {
        cam.fov = 52.0_f64.to_radians();
    }

    let target_margin = 300.0;
    let eye_margin = 260.0;
    let lo = Vec3::new(config.room_min.x + target_margin, config.room_min.y + target_margin, config.room_min.z + 120.0);
    let hi = Vec3::new(config.room_max.x - target_margin, config.room_max.y - target_margin, config.room_max.z - target_margin);
    cam.target.x = cam.target.x.clamp(lo.x, hi.x);
    cam.target.y = cam.target.y.clamp(lo.y, hi.y);
    cam.target.z = cam.target.z.clamp(lo.z, hi.z);

    // Ray-vs-inner-room-box clamp along `target -> eye`.
    let dir = cam.back();
    let e_lo = [config.room_min.x + eye_margin, config.room_min.y + eye_margin, config.room_min.z + eye_margin];
    let e_hi = [config.room_max.x - eye_margin, config.room_max.y - eye_margin, config.room_max.z - eye_margin];
    let t = [cam.target.x, cam.target.y, cam.target.z];
    let d = [dir.x, dir.y, dir.z];

    let mut max_dist = f64::INFINITY;
    for i in 0..3 {
        if d[i] > 1e-6 {
            max_dist = max_dist.min((e_hi[i] - t[i]) / d[i]);
        } else if d[i] < -1e-6 {
            max_dist = max_dist.min((e_lo[i] - t[i]) / d[i]);
        }
    }
    if max_dist.is_finite() {
        cam.distance = cam.distance.clamp(50.0, max_dist.max(50.0));
    }
}

/// Apply an affine Z-rotation + translation matrix (column-major) to a point.
pub fn apply_rigid(m: &[[f64; 4]; 4], p: Vec3) -> Vec3 {
    Vec3::new(
        m[0][0] * p.x + m[1][0] * p.y + m[2][0] * p.z + m[3][0],
        m[0][1] * p.x + m[1][1] * p.y + m[2][1] * p.z + m[3][1],
        m[0][2] * p.x + m[1][2] * p.y + m[2][2] * p.z + m[3][2],
    )
}

/// Transform a point from world space into garage-local space using the inverse of rigid `m`.
pub fn inverse_apply_rigid(m: &[[f64; 4]; 4], p: Vec3) -> Vec3 {
    let dx = p.x - m[3][0];
    let dy = p.y - m[3][1];
    let dz = p.z - m[3][2];
    Vec3::new(m[0][0] * dx + m[0][1] * dy + m[0][2] * dz, m[1][0] * dx + m[1][1] * dy + m[1][2] * dz, m[2][0] * dx + m[2][1] * dy + m[2][2] * dz)
}

/// Confine a world-space camera inside the active environment box (garage, hangar hall, or 500×500m yard).
pub fn confine_camera_in_bounds(cam: &mut Camera, bounds_min: Vec3, bounds_max: Vec3, env_model: &[[f64; 4]; 4]) {
    cam.up = tanit_viewport::UpAxis::Z;
    cam.frame = None;
    if !(cam.fov > 0.2) {
        cam.fov = 52.0_f64.to_radians();
    }

    let target_margin = 300.0;
    let eye_margin = 260.0;
    let mut local_target = inverse_apply_rigid(env_model, cam.target);
    local_target.x = local_target.x.clamp(bounds_min.x + target_margin, bounds_max.x - target_margin);
    local_target.y = local_target.y.clamp(bounds_min.y + target_margin, bounds_max.y - target_margin);
    local_target.z = local_target.z.clamp(bounds_min.z + 120.0, bounds_max.z - target_margin);
    cam.target = apply_rigid(env_model, local_target);

    let world_dir = cam.back();
    let local_dir = Vec3::new(
        env_model[0][0] * world_dir.x + env_model[0][1] * world_dir.y + env_model[0][2] * world_dir.z,
        env_model[1][0] * world_dir.x + env_model[1][1] * world_dir.y + env_model[1][2] * world_dir.z,
        env_model[2][0] * world_dir.x + env_model[2][1] * world_dir.y + env_model[2][2] * world_dir.z,
    );
    let e_lo = [bounds_min.x + eye_margin, bounds_min.y + eye_margin, bounds_min.z + eye_margin];
    let e_hi = [bounds_max.x - eye_margin, bounds_max.y - eye_margin, bounds_max.z - eye_margin];
    let t = [local_target.x, local_target.y, local_target.z];
    let d = [local_dir.x, local_dir.y, local_dir.z];

    let mut max_dist = f64::INFINITY;
    for i in 0..3 {
        if d[i] > 1e-6 {
            max_dist = max_dist.min((e_hi[i] - t[i]) / d[i]);
        } else if d[i] < -1e-6 {
            max_dist = max_dist.min((e_lo[i] - t[i]) / d[i]);
        }
    }
    if max_dist.is_finite() {
        cam.distance = cam.distance.clamp(50.0, max_dist.max(50.0));
    }
}

/// Confine a world-space camera inside a transformed (positioned & rotated) garage box.
pub fn confine_camera_in_garage(cam: &mut Camera, config: &GarageConfig, env_model: &[[f64; 4]; 4]) {
    confine_camera_in_bounds(cam, config.room_min, config.room_max, env_model);
}

/// Transform a local bounding box into world space.
pub fn transformed_box_bounds(bounds_min: Vec3, bounds_max: Vec3, env_model: &[[f64; 4]; 4]) -> Bounds {
    let mut b = Bounds::default();
    for x in [bounds_min.x, bounds_max.x] {
        for y in [bounds_min.y, bounds_max.y] {
            for z in [bounds_min.z, bounds_max.z] {
                b.add(apply_rigid(env_model, Vec3::new(x, y, z)));
            }
        }
    }
    b
}

/// Transform the garage's interior room bounds into world space.
pub fn transformed_room_bounds(config: &GarageConfig, env_model: &[[f64; 4]; 4]) -> Bounds {
    transformed_box_bounds(config.room_min, config.room_max, env_model)
}

/// Decoded RGBA8 texture from embedded GLB PNG data.
pub struct DecodedTexture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// CPU-side material + merged geometry batch ready to upload to wgpu.
pub struct GarageMaterialData {
    pub base_color: [f32; 4],
    pub emissive: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub alpha_blend: bool,
    pub texture: Option<DecodedTexture>,
    pub vertices: Vec<EnvVertex>,
    pub indices: Vec<u32>,
}

/// Parsed garage environment scene (CPU side).
pub struct GarageData {
    pub materials: Vec<GarageMaterialData>,
    pub triangle_count: usize,
}

fn mat4_mul(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut r = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for row in 0..4 {
            r[c][row] = (0..4).map(|k| a[k][row] * b[c][k]).sum();
        }
    }
    r
}

fn transform_point_yup_m_to_zup_mm(m: &[[f32; 4]; 4], p: [f32; 3]) -> [f32; 3] {
    let x = f64::from(m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0]);
    let y = f64::from(m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1]);
    let z = f64::from(m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2]);
    // glTF Y-up metres -> TANIT Z-up millimetres
    [(x * MM_PER_METRE) as f32, (-z * MM_PER_METRE) as f32, (y * MM_PER_METRE) as f32]
}

fn transform_normal_yup_to_zup(m: &[[f32; 4]; 4], n: [f32; 3]) -> [f32; 3] {
    let x = m[0][0] * n[0] + m[1][0] * n[1] + m[2][0] * n[2];
    let y = m[0][1] * n[0] + m[1][1] * n[1] + m[2][1] * n[2];
    let z = m[0][2] * n[0] + m[1][2] * n[1] + m[2][2] * n[2];
    let v = [x, -z, y];
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-6 { [v[0] / len, v[1] / len, v[2] / len] } else { [0.0, 0.0, 1.0] }
}

/// Parse a GLB binary buffer into merged, GPU-ready `GarageData` (Y-up metres -> Z-up mm).
pub fn load_glb(bytes: &[u8]) -> Result<GarageData, String> {
    if bytes.len() > MAX_GLB_BYTES {
        return Err(format!("garage GLB exceeds {} MiB limit", MAX_GLB_BYTES >> 20));
    }
    let glb = gltf::binary::Glb::from_slice(bytes).map_err(|e| format!("invalid GLB header: {e}"))?;
    let bin = glb.bin.as_deref().unwrap_or(&[]);
    let root = gltf::json::Root::from_slice(&glb.json).map_err(|e| format!("invalid glTF JSON: {e}"))?;
    let doc = gltf::Document::from_json(root).map_err(|e| format!("invalid glTF document: {e}"))?;

    // Decode embedded images referenced by baseColorTexture.
    let mut decoded_images: Vec<Option<DecodedTexture>> = Vec::with_capacity(doc.images().len());
    for img in doc.images() {
        let tex = match img.source() {
            gltf::image::Source::View { view, .. } => {
                let start = view.offset();
                let end = start.checked_add(view.length()).ok_or("image buffer overflow")?;
                let slice = bin.get(start..end).ok_or("image buffer out of bounds")?;
                match image::load_from_memory(slice) {
                    Ok(im) if im.width() <= MAX_IMAGE_DIM && im.height() <= MAX_IMAGE_DIM => {
                        let rgba = im.to_rgba8();
                        Some(DecodedTexture { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() })
                    }
                    _ => None,
                }
            }
            gltf::image::Source::Uri { .. } => None,
        };
        decoded_images.push(tex);
    }

    // Build material buckets (last bucket is default fallback for primitives without a material).
    let mat_count = doc.materials().len();
    let mut materials: Vec<GarageMaterialData> = Vec::with_capacity(mat_count + 1);
    for mat in doc.materials() {
        let pbr = mat.pbr_metallic_roughness();
        let tex = pbr
            .base_color_texture()
            .and_then(|info| decoded_images.get(info.texture().source().index()))
            .and_then(|opt| opt.as_ref())
            .map(|d| DecodedTexture { width: d.width, height: d.height, rgba: d.rgba.clone() });
        materials.push(GarageMaterialData {
            base_color: pbr.base_color_factor(),
            emissive: mat.emissive_factor(),
            metallic: pbr.metallic_factor(),
            roughness: pbr.roughness_factor(),
            alpha_blend: matches!(mat.alpha_mode(), gltf::material::AlphaMode::Blend),
            texture: tex,
            vertices: Vec::new(),
            indices: Vec::new(),
        });
    }
    materials.push(GarageMaterialData {
        base_color: [0.75, 0.75, 0.75, 1.0],
        emissive: [0.0; 3],
        metallic: 0.0,
        roughness: 0.7,
        alpha_blend: false,
        texture: None,
        vertices: Vec::new(),
        indices: Vec::new(),
    });

    // Helper to read raw accessor slices safely.
    let read_f32_vec = |acc: gltf::Accessor<'_>, stride_elems: usize| -> Vec<[f32; 3]> {
        let Some(view) = acc.view() else { return Vec::new() };
        let stride = view.stride().unwrap_or(stride_elems * 4);
        let base = view.offset().saturating_add(acc.offset());
        let mut out = Vec::with_capacity(acc.count());
        for i in 0..acc.count() {
            let off = base.saturating_add(i.saturating_mul(stride));
            let need = stride_elems * 4;
            let Some(slice) = bin.get(off..off.saturating_add(need)) else { break };
            let f = |k: usize| {
                let bytes = [slice[k * 4], slice[k * 4 + 1], slice[k * 4 + 2], slice[k * 4 + 3]];
                let v = f32::from_le_bytes(bytes);
                if v.is_finite() { v } else { 0.0 }
            };
            out.push(if stride_elems >= 3 { [f(0), f(1), f(2)] } else { [f(0), f(1), 0.0] });
        }
        out
    };

    let read_indices = |acc: gltf::Accessor<'_>| -> Vec<u32> {
        let Some(view) = acc.view() else { return Vec::new() };
        let base = view.offset().saturating_add(acc.offset());
        let mut out = Vec::with_capacity(acc.count());
        match acc.data_type() {
            gltf::accessor::DataType::U16 => {
                let stride = view.stride().unwrap_or(2);
                for i in 0..acc.count() {
                    let off = base.saturating_add(i.saturating_mul(stride));
                    let Some(s) = bin.get(off..off.saturating_add(2)) else { break };
                    out.push(u32::from(u16::from_le_bytes([s[0], s[1]])));
                }
            }
            gltf::accessor::DataType::U32 => {
                let stride = view.stride().unwrap_or(4);
                for i in 0..acc.count() {
                    let off = base.saturating_add(i.saturating_mul(stride));
                    let Some(s) = bin.get(off..off.saturating_add(4)) else { break };
                    out.push(u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
                }
            }
            gltf::accessor::DataType::U8 => {
                let stride = view.stride().unwrap_or(1);
                for i in 0..acc.count() {
                    let off = base.saturating_add(i.saturating_mul(stride));
                    let Some(&b) = bin.get(off) else { break };
                    out.push(u32::from(b));
                }
            }
            _ => {}
        }
        out
    };

    let mut total_tris = 0usize;
    let mut total_verts = 0usize;

    // Iterative scene-graph traversal.
    let mut stack: Vec<(gltf::Node<'_>, [[f32; 4]; 4])> = Vec::new();
    let ident = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    if let Some(scene) = doc.default_scene().or_else(|| doc.scenes().next()) {
        for node in scene.nodes() {
            stack.push((node, ident));
        }
    } else {
        for node in doc.nodes() {
            stack.push((node, ident));
        }
    }

    while let Some((node, parent_m)) = stack.pop() {
        let local_m = node.transform().matrix();
        let world_m = mat4_mul(&parent_m, &local_m);
        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                if prim.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }
                let mat_idx = prim.material().index().unwrap_or(mat_count);
                let Some(bucket) = materials.get_mut(mat_idx) else { continue };
                let Some(pos_acc) = prim.get(&gltf::Semantic::Positions) else { continue };
                let positions = read_f32_vec(pos_acc, 3);
                if positions.is_empty() {
                    continue;
                }
                let normals = prim.get(&gltf::Semantic::Normals).map(|a| read_f32_vec(a, 3)).unwrap_or_default();
                let uvs = prim.get(&gltf::Semantic::TexCoords(0)).map(|a| read_f32_vec(a, 2)).unwrap_or_default();
                let colors = prim.get(&gltf::Semantic::Colors(0)).map(|a| read_f32_vec(a, 3)).unwrap_or_default();
                let raw_idx = prim.indices().map(read_indices).unwrap_or_else(|| (0..positions.len() as u32).collect());

                if total_verts.saturating_add(positions.len()) > MAX_VERTICES || total_tris.saturating_add(raw_idx.len() / 3) > MAX_TRIANGLES {
                    return Err("garage GLB exceeds geometry limits".into());
                }
                let Ok(base_v) = u32::try_from(bucket.vertices.len()) else { continue };
                for i in 0..positions.len() {
                    let p = transform_point_yup_m_to_zup_mm(&world_m, positions[i]);
                    let n = normals.get(i).copied().map_or([0.0, 0.0, 1.0], |nn| transform_normal_yup_to_zup(&world_m, nn));
                    let uv = uvs.get(i).copied().map_or([0.0, 0.0], |t| [t[0], t[1]]);
                    let color = colors.get(i).copied().unwrap_or([1.0, 1.0, 1.0]);
                    bucket.vertices.push(EnvVertex { pos: p, normal: n, uv, color });
                }
                for idx in raw_idx {
                    if (idx as usize) < positions.len() {
                        bucket.indices.push(base_v.saturating_add(idx));
                    }
                }
                total_verts = total_verts.saturating_add(positions.len());
                total_tris = total_tris.saturating_add(positions.len() / 3);
            }
        }
        for child in node.children() {
            stack.push((child, world_m));
        }
    }

    materials.retain(|m| !m.indices.is_empty());
    let triangle_count = materials.iter().map(|m| m.indices.len() / 3).sum();
    Ok(GarageData { materials, triangle_count })
}

struct GpuBatch {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    index_count: u32,
    bind: wgpu::BindGroup,
    alpha_blend: bool,
}

/// GPU resources for the garage environment, lazily initialized on first Scene Mode frame.
pub struct GarageGpu {
    opaque_pipeline: wgpu::RenderPipeline,
    blend_pipeline: wgpu::RenderPipeline,
    globals_buf: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    batches: Vec<GpuBatch>,
}

impl GarageGpu {
    /// Compile pipelines and upload `data` into GPU buffers/textures.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, target: crate::view::GpuTarget, data: &GarageData) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tanit_garage"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/garage.wgsl").into()),
        });
        let globals_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tanit_garage_globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let mat_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tanit_garage_mat"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tanit_garage"),
            bind_group_layouts: &[Some(&globals_bgl), Some(&mat_bgl)],
            immediate_size: 0,
        });
        let reversed = crate::view::reversed_depth(target.depth);
        let depth_state = |write: bool| {
            target.depth.map(|format| wgpu::DepthStencilState {
                format,
                depth_write_enabled: Some(write),
                depth_compare: Some(crate::view::depth_compare(reversed, wgpu::CompareFunction::LessEqual)),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            })
        };
        let v_attrs = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 24, shader_location: 2 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 32, shader_location: 3 },
        ];
        let v_layout = wgpu::VertexBufferLayout { array_stride: 44, step_mode: wgpu::VertexStepMode::Vertex, attributes: &v_attrs };
        let make_pipe = |label: &str, blend: Option<wgpu::BlendState>, depth_write: bool, cull_mode: Option<wgpu::Face>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_garage"),
                    buffers: &[Some(v_layout.clone())],
                    compilation_options: Default::default(),
                },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode, ..Default::default() },
                depth_stencil: depth_state(depth_write),
                multisample: wgpu::MultisampleState { count: target.samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_garage"),
                    targets: &[Some(wgpu::ColorTargetState { format: target.format, blend, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let opaque_pipeline = make_pipe("tanit_garage_opaque", None, true, Some(wgpu::Face::Back));
        let blend_pipeline = make_pipe("tanit_garage_blend", Some(wgpu::BlendState::ALPHA_BLENDING), false, None);

        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tanit_garage_globals"),
            size: 176,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tanit_garage_globals"),
            layout: &globals_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals_buf.as_entire_binding() }],
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("tanit_garage_smp"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let white_tex = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("tanit_garage_white"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &[255, 255, 255, 255],
        );
        let white_view = white_tex.create_view(&Default::default());

        let mut batches = Vec::with_capacity(data.materials.len());
        for mat in &data.materials {
            let mut vbytes = Vec::with_capacity(mat.vertices.len() * 44);
            for v in &mat.vertices {
                vbytes.extend_from_slice(&v.to_bytes());
            }
            let mut ibytes = Vec::with_capacity(mat.indices.len() * 4);
            for idx in &mat.indices {
                ibytes.extend_from_slice(&idx.to_le_bytes());
            }
            let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tanit_garage_vb"),
                contents: &vbytes,
                usage: wgpu::BufferUsages::VERTEX,
            });
            let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tanit_garage_ib"),
                contents: &ibytes,
                usage: wgpu::BufferUsages::INDEX,
            });

            let has_tex = if mat.texture.is_some() { 1.0f32 } else { 0.0f32 };
            let mut mbytes = [0u8; 48];
            let vals: [f32; 12] = [
                mat.base_color[0],
                mat.base_color[1],
                mat.base_color[2],
                mat.base_color[3],
                mat.emissive[0],
                mat.emissive[1],
                mat.emissive[2],
                if mat.alpha_blend { 1.0 } else { 0.0 },
                mat.metallic,
                mat.roughness,
                has_tex,
                0.0,
            ];
            for (i, v) in vals.iter().enumerate() {
                mbytes[i * 4..(i + 1) * 4].copy_from_slice(&v.to_le_bytes());
            }
            let mbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tanit_garage_mat"),
                contents: &mbytes,
                usage: wgpu::BufferUsages::UNIFORM,
            });

            let tex_view = if let Some(t) = &mat.texture {
                let tex = device.create_texture_with_data(
                    queue,
                    &wgpu::TextureDescriptor {
                        label: Some("tanit_garage_tex"),
                        size: wgpu::Extent3d { width: t.width, height: t.height, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    },
                    wgpu::util::TextureDataOrder::LayerMajor,
                    &t.rgba,
                );
                tex.create_view(&Default::default())
            } else {
                white_view.clone()
            };

            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tanit_garage_mat"),
                layout: &mat_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: mbuf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&tex_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                ],
            });
            let Ok(index_count) = u32::try_from(mat.indices.len()) else { continue };
            batches.push(GpuBatch { vbuf, ibuf, index_count, bind, alpha_blend: mat.alpha_blend });
        }

        Self { opaque_pipeline, blend_pipeline, globals_buf, globals_bind, batches }
    }

    /// Update per-frame camera, environment transform, fade, lighting, quality, and environment kind uniforms.
    pub fn update_globals(
        &self,
        queue: &wgpu::Queue,
        vp: [[f32; 4]; 4],
        model: [[f32; 4]; 4],
        eye: [f32; 3],
        fade: f32,
        ambient: f32,
        light_intensity: f32,
        linear_out: bool,
        quality: f32,
        env_kind: EnvKind,
    ) {
        let mut bytes = [0u8; 176];
        for (c, col) in vp.iter().enumerate() {
            for (r, v) in col.iter().enumerate() {
                let off = (c * 4 + r) * 4;
                bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        for (c, col) in model.iter().enumerate() {
            for (r, v) in col.iter().enumerate() {
                let off = 64 + (c * 4 + r) * 4;
                bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        let eye_v = [eye[0], eye[1], eye[2], fade.clamp(0.0, 1.0)];
        let params = [ambient, light_intensity, if linear_out { 1.0f32 } else { 0.0f32 }, quality];
        let env_v = [env_kind.as_f32(), 0.0f32, 0.0f32, 0.0f32];
        for (i, v) in eye_v.iter().chain(&params).chain(&env_v).enumerate() {
            let off = 128 + i * 4;
            bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        queue.write_buffer(&self.globals_buf, 0, &bytes);
    }

    /// Draw all garage batches. Uses smooth alpha-blending while transitioning (`fade < 0.999`).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'static>, fade: f32, quality: GarageQuality) {
        if fade <= 0.001 {
            return;
        }
        let fading = fade < 0.999;
        pass.set_bind_group(0, &self.globals_bind, &[]);
        pass.set_pipeline(if fading { &self.blend_pipeline } else { &self.opaque_pipeline });
        for b in self.batches.iter().filter(|b| !b.alpha_blend) {
            pass.set_bind_group(1, &b.bind, &[]);
            pass.set_vertex_buffer(0, b.vbuf.slice(..));
            pass.set_index_buffer(b.ibuf.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..b.index_count, 0, 0..1);
        }
        if matches!(quality, GarageQuality::High | GarageQuality::Ultra) {
            pass.set_pipeline(&self.blend_pipeline);
            for b in self.batches.iter().filter(|b| b.alpha_blend) {
                pass.set_bind_group(1, &b.bind, &[]);
                pass.set_vertex_buffer(0, b.vbuf.slice(..));
                pass.set_index_buffer(b.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..b.index_count, 0, 0..1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_part_places_on_workbench_mat() {
        let cfg = GarageConfig::default();
        let b = Bounds { min: Vec3::new(-50.0, -40.0, -10.0), max: Vec3::new(50.0, 40.0, 90.0) };
        let p = compute_placement(&b, &cfg, 25.0);
        assert_eq!(p.zone, PlacementZone::WorkbenchMat);
        assert!((p.surface_z - 903.0).abs() < 1e-6);
        let m = p.transform(Vec3::ZERO, 0.0);
        // Bottom Z must sit flush on top of the green cutting mat (903 mm).
        let z_bottom = m[3][2] + b.min.z;
        assert!((z_bottom - 903.0).abs() < 1e-6);
    }

    #[test]
    fn rotated_long_part_fits_workbench_mat() {
        let cfg = GarageConfig::default();
        let b = Bounds { min: Vec3::new(0.0, 0.0, 0.0), max: Vec3::new(300.0, 1200.0, 80.0) };
        let p = compute_placement(&b, &cfg, 25.0);
        assert_eq!(p.zone, PlacementZone::WorkbenchMat);
        assert!((p.yaw_rad - std::f64::consts::FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn large_part_places_on_garage_floor() {
        let cfg = GarageConfig::default();
        let b = Bounds { min: Vec3::new(-800.0, -600.0, 50.0), max: Vec3::new(800.0, 600.0, 1100.0) };
        let p = compute_placement(&b, &cfg, 25.0);
        assert_eq!(p.zone, PlacementZone::GarageFloor);
        assert!((p.surface_z - 1.0).abs() < 1e-6);
    }

    #[test]
    fn oversized_part_reports_exceeds_space() {
        let cfg = GarageConfig::default();
        let b = Bounds { min: Vec3::new(0.0, 0.0, 0.0), max: Vec3::new(500_000.0, 500_000.0, 10_000.0) };
        let p = compute_placement(&b, &cfg, 25.0);
        assert_eq!(p.zone, PlacementZone::ExceedsSpace);
    }

    #[test]
    fn hangar_and_yard_zones_route_by_size() {
        let cfg = GarageConfig::default();
        // 15 x 12 x 6 m assembly -> Hangar Hall
        let hangar_b = Bounds { min: Vec3::ZERO, max: Vec3::new(15_000.0, 12_000.0, 6_000.0) };
        let ph = compute_placement(&hangar_b, &cfg, 25.0);
        assert_eq!(ph.zone, PlacementZone::HangarHall);
        assert_eq!(ph.zone.env_kind(), EnvKind::HangarYard);

        // 40 x 180 x 30 m vessel -> Yard Taxi Lane or Large Vessel Zone
        let vessel_b = Bounds { min: Vec3::ZERO, max: Vec3::new(40_000.0, 180_000.0, 30_000.0) };
        let pv = compute_placement(&vessel_b, &cfg, 25.0);
        assert_eq!(pv.zone, PlacementZone::YardTaxiLane);

        // 60 x 380 x 35 m mega vessel -> Large Vessel Zone (420 x 80 m)
        let mega_b = Bounds { min: Vec3::ZERO, max: Vec3::new(60_000.0, 380_000.0, 35_000.0) };
        let pm = compute_placement(&mega_b, &cfg, 25.0);
        assert_eq!(pm.zone, PlacementZone::YardLargeVessel);

        // 140 x 220 x 40 m wide structure -> Yard Open Apron (165 x 300 m)
        let apron_b = Bounds { min: Vec3::ZERO, max: Vec3::new(140_000.0, 220_000.0, 40_000.0) };
        let pa = compute_placement(&apron_b, &cfg, 25.0);
        assert_eq!(pa.zone, PlacementZone::YardOpenApron);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn bundled_hangar_glb_loads_cleanly() {
        let data = load_glb(BUNDLED_HANGAR_GLB).expect("bundled hangar GLB loads");
        assert!(data.triangle_count > 100_000, "triangles={}", data.triangle_count);
        assert!(!data.materials.is_empty());
    }

    #[test]
    fn camera_is_confined_inside_garage() {
        let cfg = GarageConfig::default();
        let mut cam = Camera { target: Vec3::new(9000.0, -9000.0, 5000.0), distance: 20000.0, ..Default::default() };
        confine_camera(&mut cam, &cfg);
        let eye = cam.eye();
        assert!(eye.x >= cfg.room_min.x && eye.x <= cfg.room_max.x);
        assert!(eye.y >= cfg.room_min.y && eye.y <= cfg.room_max.y);
        assert!(eye.z >= cfg.room_min.z && eye.z <= cfg.room_max.z);
    }

    #[test]
    fn solid_never_sinks_below_garage_table_or_floor() {
        let cfg = GarageConfig::default();
        let b = Bounds { min: Vec3::new(-40.0, -30.0, -25.0), max: Vec3::new(40.0, 30.0, 60.0) };
        let p = compute_placement(&b, &cfg, 25.0);
        assert_eq!(p.zone, PlacementZone::WorkbenchMat);
        // Garage moves around the stationary solid; even a negative Z offset must clamp at 0.
        let m = p.garage_transform(Vec3::new(0.0, 0.0, -100.0), 0.0);
        let mat_world = apply_rigid(&m, p.anchor);
        assert!((mat_world.z - b.min.z).abs() < 1e-6, "mat top must stay flush at solid min_z");
        assert!((mat_world.x - (b.min.x + b.max.x) * 0.5).abs() < 1e-6);
        assert!((mat_world.y - (b.min.y + b.max.y) * 0.5).abs() < 1e-6);
    }

    #[test]
    fn camera_is_confined_in_transformed_garage() {
        let cfg = GarageConfig::default();
        let b = Bounds { min: Vec3::new(500.0, -200.0, 100.0), max: Vec3::new(700.0, 0.0, 300.0) };
        let p = compute_placement(&b, &cfg, 25.0);
        let m = p.garage_transform(Vec3::ZERO, 0.35);
        let mut cam = Camera { target: Vec3::new(15000.0, -15000.0, 8000.0), distance: 30000.0, ..Default::default() };
        confine_camera_in_garage(&mut cam, &cfg, &m);
        let local_eye = inverse_apply_rigid(&m, cam.eye());
        assert!(local_eye.x >= cfg.room_min.x && local_eye.x <= cfg.room_max.x);
        assert!(local_eye.y >= cfg.room_min.y && local_eye.y <= cfg.room_max.y);
        assert!(local_eye.z >= cfg.room_min.z && local_eye.z <= cfg.room_max.z);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn bundled_garage_glb_loads_cleanly() {
        let data = load_glb(BUNDLED_GARAGE_GLB).expect("bundled garage GLB loads");
        assert!(data.triangle_count > 100_000, "triangles={}", data.triangle_count);
        assert!(!data.materials.is_empty());
    }
}
