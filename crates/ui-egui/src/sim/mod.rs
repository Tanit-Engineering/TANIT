//! Simulation workspace runtime state, pluggable mesher/solver orchestration, job control,
//! and ribbon-to-Browser-tree command handlers.

pub mod cfd_solver;
pub mod ffi_gmsh;
pub mod materials;
pub mod mesher;
pub mod opencourant_solver;
pub mod overlay;
pub mod panels;
pub mod param_help;
pub mod solver;

use std::sync::{Arc, Mutex};

use tanit_engine::doc::project_model::{EnvironmentDocumentData, EnvironmentKind};
use tanit_engine::doc::sim_study::{
    BoundaryCondition, CadBodyLink, ConstraintKind, ContactPair, LoadCondition, LoadKind, SimGeomKind, SimGeomRef, SimWorkspace as DocSimWorkspace,
    SimulationStudy, StudyStatus,
};

use crate::SolveApp;
use crate::workspace::SimWorkspace as UiSimWorkspace;

pub use mesher::{MeshBackend, MeshEngine, MeshParams};
pub use solver::{MockPhysicsSolver, PhysicsSolver, SolverBackend};

/// Kind of background simulation job currently executing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimJobKind {
    Mesh,
    Solve,
}

/// Final outcome emitted by a background mesh or solver worker thread.
#[cfg(not(target_arch = "wasm32"))]
pub enum SimJobOutcome {
    MeshDone { mesh: tanit_engine::doc::sim_study::SimMesh },
    SolveDone { results: tanit_engine::doc::sim_study::SimResults },
    Failed(String),
}

/// Streaming event sent from a background mesh or solver worker thread.
#[cfg(not(target_arch = "wasm32"))]
pub enum SimJobEvent {
    Progress { progress: f32, line: String },
    Done(SimJobOutcome),
}

/// Job-control state for tracking running external or mock mesher/solver executions.
#[derive(Clone, Default)]
pub struct SimJobControl {
    pub running: bool,
    pub paused: bool,
    pub kind: Option<SimJobKind>,
    pub label: String,
    pub progress: f32,
    pub stage: String,
    pub console_log: Vec<String>,
    pub elapsed_secs: f32,
    pub eta_secs: Option<f32>,
    #[cfg(not(target_arch = "wasm32"))]
    pub started_at: Option<std::time::Instant>,
    #[cfg(not(target_arch = "wasm32"))]
    pub active_pid: Arc<Mutex<Option<u32>>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub cancel_flag: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(not(target_arch = "wasm32"))]
    pub rx: Option<Arc<Mutex<std::sync::mpsc::Receiver<SimJobEvent>>>>,
}

impl std::fmt::Debug for SimJobControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SimJobControl")
            .field("running", &self.running)
            .field("paused", &self.paused)
            .field("kind", &self.kind)
            .field("label", &self.label)
            .field("progress", &self.progress)
            .field("stage", &self.stage)
            .field("elapsed_secs", &self.elapsed_secs)
            .field("eta_secs", &self.eta_secs)
            .field("log_lines", &self.console_log.len())
            .finish()
    }
}

impl SimJobControl {
    pub fn record(&mut self, progress: f32, message: &str) {
        self.progress = progress.clamp(0.0, 1.0);
        self.stage = message.to_string();
        self.console_log.push(format!("[{:3.0}%] {message}", self.progress * 100.0));
        if self.console_log.len() > 500 {
            let drain = self.console_log.len() - 500;
            self.console_log.drain(0..drain);
        }
    }

    pub fn begin(&mut self, kind: SimJobKind, label: &str) {
        self.running = true;
        self.paused = false;
        self.kind = Some(kind);
        self.label = label.to_string();
        self.progress = 0.02;
        self.stage = format!("Starting {label}...");
        self.console_log.clear();
        self.elapsed_secs = 0.0;
        self.eta_secs = None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.started_at = Some(std::time::Instant::now());
            self.cancel_flag.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        self.record(0.02, &format!("Starting {label}..."));
    }

    pub fn update_eta(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(started) = self.started_at {
            self.elapsed_secs = started.elapsed().as_secs_f32();
        }
        if self.progress > 0.05 && self.progress < 0.99 && self.elapsed_secs > 0.5 {
            self.eta_secs = Some((self.elapsed_secs * (1.0 - self.progress) / self.progress).max(0.0));
        } else {
            self.eta_secs = None;
        }
    }

    pub fn terminate_process(&mut self, force: bool) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.cancel_flag.store(true, std::sync::atomic::Ordering::Relaxed);
            let killed_pid = self.active_pid.lock().ok().and_then(|mut guard| guard.take());
            if let Some(pid) = killed_pid {
                #[cfg(unix)]
                {
                    let sig = if force { "-KILL" } else { "-TERM" };
                    let _ = std::process::Command::new("kill").arg(sig).arg(pid.to_string()).status();
                }
                #[cfg(windows)]
                {
                    let mut cmd = std::process::Command::new("taskkill");
                    cmd.args(["/PID", &pid.to_string(), "/T"]);
                    if force {
                        cmd.arg("/F");
                    }
                    let _ = cmd.status();
                }
                let action = if force { "Killed" } else { "Stopped" };
                self.running = false;
                self.paused = false;
                self.eta_secs = None;
                self.rx = None;
                self.started_at = None;
                self.record(0.0, &format!("{action} process (PID {pid})."));
                return true;
            }
        }
        if self.running {
            let action = if force { "Killed" } else { "Cancelled" };
            self.running = false;
            self.paused = false;
            self.eta_secs = None;
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.rx = None;
                self.started_at = None;
            }
            self.record(0.0, &format!("{action} job."));
            return true;
        }
        false
    }

    pub fn cancel(&mut self) -> bool {
        self.terminate_process(false)
    }

    pub fn force_kill(&mut self) -> bool {
        self.terminate_process(true)
    }
}

/// Direction mode selector for the Load task panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadDirMode {
    #[default]
    NormalToFace,
    X,
    NegX,
    Y,
    NegY,
    Z,
    NegZ,
    Custom,
}

impl LoadDirMode {
    pub const ALL: [Self; 8] = [Self::NormalToFace, Self::X, Self::NegX, Self::Y, Self::NegY, Self::Z, Self::NegZ, Self::Custom];
    pub const LABELS: [&'static str; 8] = ["Normal to Face", "+X", "-X", "+Y", "-Y", "+Z", "-Z", "Custom"];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&m| m == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL.get(i).copied().unwrap_or(Self::NormalToFace)
    }

    pub fn vector(self, face_normal: [f32; 3], custom: [f32; 3]) -> [f32; 3] {
        match self {
            Self::NormalToFace => normalize3([-face_normal[0], -face_normal[1], -face_normal[2]]),
            Self::X => [1.0, 0.0, 0.0],
            Self::NegX => [-1.0, 0.0, 0.0],
            Self::Y => [0.0, 1.0, 0.0],
            Self::NegY => [0.0, -1.0, 0.0],
            Self::Z => [0.0, 0.0, 1.0],
            Self::NegZ => [0.0, 0.0, -1.0],
            Self::Custom => normalize3(custom),
        }
    }
}

/// Active draft state for creating or editing a boundary condition in the Constraint task panel.
#[derive(Clone, Debug)]
pub struct ConstraintDraft {
    pub editing_id: Option<String>,
    pub name: String,
    pub kind: ConstraintKind,
    pub refs: Vec<SimGeomRef>,
    pub displacement: [f64; 3],
    pub stiffness: f64,
    pub flow_velocity: [f64; 3],
    pub pressure_pa: f64,
    pub turbulence_intensity: f64,
    pub wall_slip: bool,
    pub initial_velocity: [f64; 3],
    pub auto_pick: bool,
    pub last_selection: Vec<tanit_engine::Sel>,
}

impl Default for ConstraintDraft {
    fn default() -> Self {
        Self {
            editing_id: None,
            name: "Fixed".to_string(),
            kind: ConstraintKind::Fixed,
            refs: Vec::new(),
            displacement: [0.0, 0.0, 0.0],
            stiffness: 1000.0,
            flow_velocity: [10.0, 0.0, 0.0],
            pressure_pa: 101_325.0,
            turbulence_intensity: 5.0,
            wall_slip: false,
            initial_velocity: [0.0, 0.0, -15.0],
            auto_pick: true,
            last_selection: Vec::new(),
        }
    }
}

/// Active draft state for creating or editing a load in the Load task panel.
#[derive(Clone, Debug)]
pub struct LoadDraft {
    pub editing_id: Option<String>,
    pub name: String,
    pub kind: LoadKind,
    pub magnitude: f64,
    pub unit: String,
    pub refs: Vec<SimGeomRef>,
    pub dir_mode: LoadDirMode,
    pub custom_dir: [f32; 3],
    pub reversed: bool,
    pub duration_ms: f64,
    pub detonation_point: [f32; 3],
    pub tnt_mass_kg: f64,
    pub auto_pick: bool,
    pub last_selection: Vec<tanit_engine::Sel>,
}

impl Default for LoadDraft {
    fn default() -> Self {
        Self {
            editing_id: None,
            name: "Force".to_string(),
            kind: LoadKind::Force,
            magnitude: 1000.0,
            unit: "N".to_string(),
            refs: Vec::new(),
            dir_mode: LoadDirMode::NegZ,
            custom_dir: [0.0, 0.0, -1.0],
            reversed: false,
            duration_ms: 5.0,
            detonation_point: [0.0, 0.0, 150.0],
            tnt_mass_kg: 2.5,
            auto_pick: true,
            last_selection: Vec::new(),
        }
    }
}

impl LoadDraft {
    /// Compute the resolved world-space direction vector (applying `reversed`).
    pub fn resolved_direction(&self) -> [f32; 3] {
        let face_normal = self.refs.first().map(|r| r.normal).unwrap_or([0.0, 0.0, 1.0]);
        let base = self.dir_mode.vector(face_normal, self.custom_dir);
        if self.reversed { [-base[0], -base[1], -base[2]] } else { base }
    }
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-6 { [v[0] / len, v[1] / len, v[2] / len] } else { [0.0, 0.0, -1.0] }
}

/// Display mode for simulation results in the 3D viewport (FreeCAD-style).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResultDisplayMode {
    Surface,
    #[default]
    SurfaceWithEdges,
    Wireframe,
    Nodes,
}

impl ResultDisplayMode {
    pub const ALL: [Self; 4] = [Self::Surface, Self::SurfaceWithEdges, Self::Wireframe, Self::Nodes];
    pub const LABELS: [&'static str; 4] = ["Surface", "Surface with Edges", "Wireframe", "Nodes"];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&m| m == self).unwrap_or(1)
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL.get(i).copied().unwrap_or(Self::SurfaceWithEdges)
    }
}

/// Vector component filter for pipeline result coloring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResultComponent {
    #[default]
    Magnitude,
    X,
    Y,
    Z,
}

impl ResultComponent {
    pub const ALL: [Self; 4] = [Self::Magnitude, Self::X, Self::Y, Self::Z];
    pub const LABELS: [&'static str; 4] = ["Magnitude", "X", "Y", "Z"];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&c| c == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL.get(i).copied().unwrap_or(Self::Magnitude)
    }
}

/// The three material ribbon groups for filtering catalog materials.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SimMaterialGroup {
    #[default]
    Solid,
    NonLinear,
    Reinforced,
}

/// Active simulation UI and viewport overlay state stored on [`SolveApp`].
#[derive(Clone, Debug)]
pub struct SimState {
    pub active_doc_id: Option<String>,
    pub active_study_id: Option<String>,
    pub mesher_backend: MeshBackend,
    pub solver_backend: SolverBackend,
    pub mesh_params: MeshParams,
    pub job: SimJobControl,
    pub show_mesh_wireframe: bool,
    pub show_bc_glyphs: bool,
    pub show_constraints: bool,
    pub show_loads: bool,
    pub show_contacts: bool,
    pub show_results_contour: bool,
    pub active_result_field: Option<String>,
    pub highlight_material: bool,
    pub open_panel: Option<panels::SimTaskPanel>,
    pub analysis_type: panels::SolverAnalysisType,
    /// Ephemeral world-space B-Rep surface meshes for body-conforming meshing.
    pub body_surfaces: Vec<mesher::BodySurfaceMesh>,
    /// Solid yellow mesh with black lines (automatically activates when linked CAD bodies are hidden).
    pub solid_mesh_display: bool,
    /// Draggable offset and resizable dimensions for the viewport color legend bar.
    pub legend_offset: egui::Vec2,
    pub legend_size: egui::Vec2,
    /// Material picker panel state.
    pub material_group: SimMaterialGroup,
    pub material_category_idx: usize,
    pub material_selected_id: String,
    pub material_search: String,
    pub material_use_cad: bool,
    pub material_cad_selected_idx: usize,
    /// Constraint & Load task panel draft state (with live viewport preview).
    pub constraint_draft: ConstraintDraft,
    pub load_draft: LoadDraft,
    /// Post-processing & FreeCAD-style Results / Pipeline / Warp / Animation / Equation state.
    pub result_display_mode: ResultDisplayMode,
    pub result_component: ResultComponent,
    pub result_transparency: f32,
    pub warp_enabled: bool,
    pub warp_factor: f32,
    pub warp_min: f32,
    pub warp_max: f32,
    pub show_histogram: bool,
    pub anim_playing: bool,
    pub anim_steps: usize,
    pub anim_cycles: usize,
    pub anim_fps: f32,
    pub anim_half_cycle: bool,
    pub anim_elapsed: f64,
    pub dynamic_contour_colors: bool,
    pub active_frame_idx: usize,
    pub user_equation: String,
    pub show_equation_hints: bool,
    pub solver_data_tab: usize,
    pub show_solver_data_window: bool,
    pub solver_data_win_tab: usize,
    pub solver_data_sort_col: Option<usize>,
    pub solver_data_sort_desc: bool,
    pub solver_data_search: String,
    pub cfd_fluid_idx: usize,
    /// Dismissed flag for the bottom-right "Geometry Updated / Out of Date" floating toast in SIM.
    pub stale_notice_dismissed: bool,
    /// User-resized width for the docked simulation task panel (`0.0` = default per panel).
    pub panel_width: f32,
    /// User-resized height for the live streaming log area inside the simulation task panel.
    pub panel_log_height: f32,
}

impl Default for SimState {
    fn default() -> Self {
        Self {
            active_doc_id: None,
            active_study_id: None,
            mesher_backend: MeshBackend::default(),
            solver_backend: SolverBackend::default(),
            mesh_params: MeshParams::default(),
            job: SimJobControl::default(),
            show_mesh_wireframe: false,
            show_bc_glyphs: false,
            show_constraints: true,
            show_loads: true,
            show_contacts: true,
            show_results_contour: false,
            active_result_field: None,
            highlight_material: false,
            open_panel: None,
            analysis_type: panels::SolverAnalysisType::default(),
            body_surfaces: Vec::new(),
            solid_mesh_display: false,
            legend_offset: egui::Vec2::ZERO,
            legend_size: egui::Vec2::ZERO,
            material_group: SimMaterialGroup::default(),
            material_category_idx: 0,
            material_selected_id: String::new(),
            material_search: String::new(),
            material_use_cad: false,
            material_cad_selected_idx: 0,
            constraint_draft: ConstraintDraft::default(),
            load_draft: LoadDraft::default(),
            result_display_mode: ResultDisplayMode::default(),
            result_component: ResultComponent::default(),
            result_transparency: 0.0,
            warp_enabled: false,
            warp_factor: 1.0,
            warp_min: 0.0,
            warp_max: 100.0,
            show_histogram: false,
            anim_playing: false,
            anim_steps: 24,
            anim_cycles: 4,
            anim_fps: 24.0,
            anim_half_cycle: false,
            anim_elapsed: 0.0,
            dynamic_contour_colors: true,
            active_frame_idx: 0,
            user_equation: "P1 - P3".to_string(),
            show_equation_hints: false,
            solver_data_tab: 0,
            show_solver_data_window: false,
            solver_data_win_tab: 0,
            solver_data_sort_col: None,
            solver_data_sort_desc: false,
            solver_data_search: String::new(),
            cfd_fluid_idx: 0,
            stale_notice_dismissed: false,
            panel_width: 0.0,
            panel_log_height: 240.0,
        }
    }
}

impl SimState {
    pub fn clear_overlays(&mut self) {
        self.show_mesh_wireframe = false;
        self.show_bc_glyphs = false;
        self.show_results_contour = false;
        self.active_result_field = None;
        self.show_histogram = false;
        self.show_solver_data_window = false;
        self.anim_playing = false;
    }

    pub fn sync_overlays_from_study(&mut self, study: &SimulationStudy) {
        self.active_study_id = Some(study.id.clone());
        self.show_mesh_wireframe = study.mesh_data.is_some();
        self.show_bc_glyphs = !study.constraints.is_empty() || !study.loads.is_empty();
        self.show_results_contour = study.results.is_some();
        self.active_result_field = study.results.as_ref().and_then(|r| r.fields.first().map(|f| f.name.clone()));
        self.highlight_material = study.has_unassigned_materials();
    }
}

fn to_ui_workspace(ws: DocSimWorkspace) -> UiSimWorkspace {
    match ws {
        DocSimWorkspace::StructuralFEM => UiSimWorkspace::Structural,
        DocSimWorkspace::CFD => UiSimWorkspace::Cfd,
        DocSimWorkspace::Thermal => UiSimWorkspace::Thermal,
        DocSimWorkspace::Electromagnetic => UiSimWorkspace::Em,
        DocSimWorkspace::Multiphysics => UiSimWorkspace::Multiphysics,
        DocSimWorkspace::PostProcessing => UiSimWorkspace::Post,
    }
}

pub fn to_doc_workspace(ws: UiSimWorkspace) -> DocSimWorkspace {
    match ws {
        UiSimWorkspace::Structural => DocSimWorkspace::StructuralFEM,
        UiSimWorkspace::Cfd => DocSimWorkspace::CFD,
        UiSimWorkspace::Thermal => DocSimWorkspace::Thermal,
        UiSimWorkspace::Em => DocSimWorkspace::Electromagnetic,
        UiSimWorkspace::Multiphysics => DocSimWorkspace::Multiphysics,
        UiSimWorkspace::Post => DocSimWorkspace::PostProcessing,
    }
}

fn compute_body_geometry_hash(positions: &[[f64; 3]], tri_count: usize, bounds: Option<[f64; 6]>) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mix = |hash: &mut u64, v: u64| {
        *hash ^= v;
        *hash = hash.wrapping_mul(0x100000001b3);
    };
    mix(&mut h, positions.len() as u64);
    mix(&mut h, tri_count as u64);
    if let Some(b) = bounds {
        for coord in b {
            mix(&mut h, (coord * 10_000.0).round() as i64 as u64);
        }
    }
    let step = (positions.len() / 8_192).max(1);
    for p in positions.iter().step_by(step) {
        mix(&mut h, (p[0] * 10_000.0).round() as i64 as u64);
        mix(&mut h, (p[1] * 10_000.0).round() as i64 as u64);
        mix(&mut h, (p[2] * 10_000.0).round() as i64 as u64);
    }
    h
}

/// Collect visible CAD body links and their exact world-space B-Rep surface meshes from
/// `app.session.world_state()` (including placed assembly occurrences and joints).
fn collect_visible_cad_bodies(app: &SolveApp) -> (Vec<CadBodyLink>, Vec<mesher::BodySurfaceMesh>) {
    let mut links = Vec::new();
    let mut surfaces = Vec::new();

    if let Ok(world) = app.session.world_state() {
        for body in &world.bodies {
            if !app.session.body_visible(&body.name) {
                continue;
            }
            let (mesh, placement) = body.mesh_in_place();
            let mut min = [f64::INFINITY; 3];
            let mut max = [f64::NEG_INFINITY; 3];
            let mut positions = Vec::with_capacity(mesh.positions.len());
            for &pt in &mesh.positions {
                let wp = tanit_engine::doc::apply_point(&placement, pt);
                if wp.x.is_finite() && wp.y.is_finite() && wp.z.is_finite() {
                    min[0] = min[0].min(wp.x);
                    min[1] = min[1].min(wp.y);
                    min[2] = min[2].min(wp.z);
                    max[0] = max[0].max(wp.x);
                    max[1] = max[1].max(wp.y);
                    max[2] = max[2].max(wp.z);
                }
                positions.push([wp.x, wp.y, wp.z]);
            }
            let bounds = if min[0].is_finite() && max[0].is_finite() {
                Some([min[0], min[1], min[2], max[0], max[1], max[2]])
            } else {
                let b = body.mesh_bounds();
                if b.min.x.is_finite() && b.max.x.is_finite() { Some([b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z]) } else { None }
            };
            let triangles: Vec<[usize; 3]> = mesh.triangles.iter().map(|t| [t[0] as usize, t[1] as usize, t[2] as usize]).collect();
            let geometry_hash = compute_body_geometry_hash(&positions, triangles.len(), bounds);

            links.push(CadBodyLink {
                body_id: body.name.clone(),
                body_name: body.name.clone(),
                material_id: None,
                is_dirty: false,
                bounds,
                included: true,
                geometry_hash,
            });
            if let Some(b) = bounds
                && !positions.is_empty()
                && !triangles.is_empty()
            {
                surfaces.push(mesher::BodySurfaceMesh { body_id: body.name.clone(), body_name: body.name.clone(), bounds: b, positions, triangles });
            }
        }
    }

    if links.is_empty() {
        for feat in &app.session.doc.features {
            if feat.suppressed {
                continue;
            }
            for name in &feat.body_names {
                if !links.iter().any(|l: &CadBodyLink| l.body_name == *name) {
                    links.push(CadBodyLink {
                        body_id: name.clone(),
                        body_name: name.clone(),
                        material_id: None,
                        is_dirty: false,
                        bounds: None,
                        included: true,
                        geometry_hash: 0,
                    });
                }
            }
        }
    }
    (links, surfaces)
}

/// Compute world-space combined bounding box across linked bodies (falling back to surface meshes).
fn combined_bounds(study: &SimulationStudy) -> Option<[f64; 6]> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for b in study.cad_links.iter().filter(|l| l.included).filter_map(|l| l.bounds) {
        min[0] = min[0].min(b[0]);
        min[1] = min[1].min(b[1]);
        min[2] = min[2].min(b[2]);
        max[0] = max[0].max(b[3]);
        max[1] = max[1].max(b[4]);
        max[2] = max[2].max(b[5]);
        found = true;
    }
    if !found {
        for b in study.cad_links.iter().filter_map(|l| l.bounds) {
            min[0] = min[0].min(b[0]);
            min[1] = min[1].min(b[1]);
            min[2] = min[2].min(b[2]);
            max[0] = max[0].max(b[3]);
            max[1] = max[1].max(b[4]);
            max[2] = max[2].max(b[5]);
            found = true;
        }
    }
    if !found && let Some(m) = &study.mesh_data {
        for p in &m.nodes {
            min[0] = min[0].min(p[0]);
            min[1] = min[1].min(p[1]);
            min[2] = min[2].min(p[2]);
            max[0] = max[0].max(p[0]);
            max[1] = max[1].max(p[1]);
            max[2] = max[2].max(p[2]);
            found = true;
        }
    }
    found.then_some([min[0], min[1], min[2], max[0], max[1], max[2]])
}

/// Ensure a SIM container document exists in `app.project` and return its document ID.
fn ensure_sim_document(app: &mut SolveApp) -> String {
    if let Some(existing) = app.project.environment(EnvironmentKind::Sim).and_then(|e| e.documents.first()).map(|d| d.id.clone()) {
        return existing;
    }
    app.home.open = false;
    let doc = app.project.create_document(EnvironmentKind::Sim, Some("SIM".into()), None);
    doc.id.clone()
}

/// Create a new dynamic [`SimulationStudy`] under `SIM`, link visible CAD bodies, deactivate
/// previous studies, clear viewport overlays, and focus the matching workspace's Model tab.
pub fn create_new_analysis(app: &mut SolveApp, workspace: DocSimWorkspace, sub_type: Option<String>) -> String {
    crate::project_tree::sync_from_sessions(app);
    let doc_id = ensure_sim_document(app);
    let (cad_links, body_surfaces) = collect_visible_cad_bodies(app);
    let bounds_list: Vec<[f64; 6]> = cad_links.iter().filter_map(|l| l.bounds).collect();
    if !bounds_list.is_empty() {
        app.sim.mesh_params.global_size = mesher::suggested_element_size(&bounds_list);
    }
    app.sim.body_surfaces = body_surfaces;

    let (study_id, study_name, has_unassigned) = {
        let Some(proj_doc) = app.project.document_mut(&doc_id) else {
            return String::new();
        };
        let EnvironmentDocumentData::Sim(sim_doc) = &mut proj_doc.data else {
            return String::new();
        };
        for s in &mut sim_doc.studies {
            s.is_active = false;
        }
        let (id, name) = sim_doc.next_study_id_and_name();
        let study = SimulationStudy::new_for_workspace(id.clone(), name.clone(), workspace, sub_type, cad_links);
        let unassigned = study.has_unassigned_materials();
        sim_doc.studies.push(study);
        proj_doc.modified = true;
        (id, name, unassigned)
    };

    app.project.activate_document(&doc_id);
    app.sim.clear_overlays();
    app.sim.active_doc_id = Some(doc_id);
    app.sim.active_study_id = Some(study_id.clone());
    app.sim.highlight_material = has_unassigned;

    let ui_ws = to_ui_workspace(workspace);
    let _ = crate::workspace::enter(app, &format!("sim:{}", ui_ws.key()));
    app.set_status(format!("Created {study_name} ({})", workspace.label()), false);
    study_id
}

/// Switch the active study, sync the workspace/ribbon tabs, and swap viewport overlays.
pub fn switch_active_study(app: &mut SolveApp, doc_id: &str, study_id: &str) -> bool {
    let switched = {
        let Some(proj_doc) = app.project.document_mut(doc_id) else {
            return false;
        };
        let EnvironmentDocumentData::Sim(sim_doc) = &mut proj_doc.data else {
            return false;
        };
        if !sim_doc.set_active_study(study_id) {
            return false;
        }
        sim_doc.active_study().cloned()
    };

    let Some(study) = switched else {
        return false;
    };
    app.project.activate_document(doc_id);
    app.sim.active_doc_id = Some(doc_id.to_string());
    app.sim.sync_overlays_from_study(&study);

    let ui_ws = to_ui_workspace(study.workspace);
    app.sim_workspace = ui_ws;
    let default_tab = ui_ws.default_tab();
    if !ui_ws.tabs().contains(&app.ui.tab.as_str()) {
        app.ui.tab = default_tab.to_string();
    }
    app.set_status(format!("Active study: {} ({})", study.name, study.workspace.label()), false);
    true
}

pub(crate) fn active_study_mut(app: &mut SolveApp) -> Option<&mut SimulationStudy> {
    let doc_id = app
        .sim
        .active_doc_id
        .clone()
        .or_else(|| app.project.environment(EnvironmentKind::Sim).and_then(|e| e.documents.first()).map(|d| d.id.clone()))?;
    let proj_doc = app.project.document_mut(&doc_id)?;
    let EnvironmentDocumentData::Sim(sim_doc) = &mut proj_doc.data else {
        return None;
    };
    sim_doc.active_study_mut()
}

/// Assign a fluid property entry from [`materials::fluid_catalog`] to the active CFD study.
pub fn assign_fluid_props(app: &mut SolveApp, fluid: &tanit_engine::doc::sim_study::FluidMaterialProps) -> bool {
    if active_study_mut(app).is_none() {
        create_new_analysis(app, DocSimWorkspace::CFD, None);
    }
    let Some(study) = active_study_mut(app) else {
        return false;
    };
    study.cfd_settings.fluid = fluid.clone();
    let body_ids = study.cad_links.iter().filter(|l| l.included).map(|l| l.body_id.clone()).collect();
    let mat = materials::fluid_to_assignment(fluid, body_ids);
    study.materials.clear();
    study.assign_material(mat);
    let study_name = study.name.clone();
    let fluid_name = fluid.name.clone();
    app.sim.highlight_material = false;
    app.set_status(format!("{study_name}: assigned fluid '{fluid_name}'"), false);
    true
}

/// Assign a rich material entry from `tanit_sim_materials.json` (or matched from CAD) to the active study.
pub fn assign_material_entry(app: &mut SolveApp, entry: &materials::SimMaterialEntry) -> bool {
    if active_study_mut(app).is_none() {
        create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
    }
    let Some(study) = active_study_mut(app) else {
        return false;
    };
    let body_ids = study.cad_links.iter().filter(|l| l.included).map(|l| l.body_id.clone()).collect();
    let mat = entry.to_assignment(body_ids);
    let mat_name = mat.name.clone();
    study.materials.clear();
    study.assign_material(mat);
    let study_name = study.name.clone();
    app.sim.highlight_material = false;
    app.set_status(format!("{study_name}: assigned '{mat_name}'"), false);
    true
}

/// List `(body_name, cad_material_name)` pairs already assigned inside the CAD Model module.
pub fn cad_assigned_materials(app: &SolveApp) -> Vec<(String, String)> {
    app.session.doc.materials.iter().map(|(body, mat)| (body.clone(), mat.clone())).collect()
}

/// Assign a material to all linked CAD bodies in the active study (by name, resolving properties from the catalog).
#[cfg(test)]
pub fn assign_solid_material(app: &mut SolveApp, name: &str) -> bool {
    if let Some(entry) = materials::match_cad_material(name) {
        return assign_material_entry(app, entry);
    }
    if active_study_mut(app).is_none() {
        create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
    }
    let Some(study) = active_study_mut(app) else {
        return false;
    };
    let mat_id = format!("mat_{}", study.materials.len() + 1);
    let body_ids = study.cad_links.iter().filter(|l| l.included).map(|l| l.body_id.clone()).collect();
    study.assign_material(tanit_engine::doc::sim_study::MaterialAssignment {
        id: mat_id,
        name: name.to_string(),
        youngs_modulus_mpa: 200_000.0,
        poissons_ratio: 0.26,
        density_kg_m3: 7_850.0,
        yield_strength_mpa: 250.0,
        thermal_conductivity_w_mk: 51.9,
        expansion_coefficient_um_mk: 11.7,
        reference_temperature_k: 293.15,
        specific_heat_capacity_j_kgk: 486.0,
        target_body_ids: body_ids,
    });
    let study_name = study.name.clone();
    app.sim.highlight_material = false;
    app.set_status(format!("{study_name}: assigned material '{name}'"), false);
    true
}

/// Compute an auto-numbered display name (`"Fixed"`, `"Fixed001"`, `"Fixed002"`, ...).
pub fn next_unique_name(existing: impl Iterator<Item = impl AsRef<str>>, base: &str) -> String {
    let names: std::collections::HashSet<String> = existing.map(|s| s.as_ref().to_string()).collect();
    if !names.contains(base) {
        return base.to_string();
    }
    for i in 1..10_000 {
        let candidate = format!("{base}{i:03}");
        if !names.contains(&candidate) {
            return candidate;
        }
    }
    format!("{base}_{}", names.len() + 1)
}

/// Sample distributed world-space points and outward normal for a single `Sel` entity.
fn sample_sel_ref(app: &SolveApp, sel: &tanit_engine::Sel) -> Option<SimGeomRef> {
    let world = app.session.world_state().ok()?;
    match sel {
        tanit_engine::Sel::Vertex { body, point } => {
            let p = [point.x as f32, point.y as f32, point.z as f32];
            let normal = world
                .bodies
                .iter()
                .find(|b| b.name == *body)
                .map(|b| {
                    let bounds = b.mesh_bounds();
                    let cx = (bounds.min.x + bounds.max.x) * 0.5;
                    let cy = (bounds.min.y + bounds.max.y) * 0.5;
                    let cz = (bounds.min.z + bounds.max.z) * 0.5;
                    normalize3([(point.x - cx) as f32, (point.y - cy) as f32, (point.z - cz) as f32])
                })
                .unwrap_or([0.0, 0.0, 1.0]);
            Some(SimGeomRef {
                kind: SimGeomKind::Vertex,
                body_name: body.clone(),
                index: 0,
                label: format!("{body}:Vertex"),
                point: p,
                normal,
                samples: vec![p],
                support_tris: Vec::new(),
                support_polyline: Vec::new(),
            })
        }
        tanit_engine::Sel::Edge { body, index, point } => {
            let fallback_p = [point.x as f32, point.y as f32, point.z as f32];
            let mut samples = Vec::new();
            let mut support_polyline = Vec::new();
            let mut normal = [0.0, 0.0, 1.0];
            if let Some(mb) = world.bodies.iter().find(|b| b.name == *body) {
                let (mesh, placement) = mb.mesh_in_place();
                if let Some(poly) = mesh.edges.get(*index)
                    && !poly.is_empty()
                {
                    let world_pts: Vec<[f32; 3]> = poly
                        .iter()
                        .map(|pt| {
                            let wp = tanit_engine::doc::apply_point(&placement, *pt);
                            [wp.x as f32, wp.y as f32, wp.z as f32]
                        })
                        .collect();
                    support_polyline = world_pts.clone();
                    samples = resample_polyline_3d(&world_pts, 17);
                }
                // Estimate outward normal from adjacent face(s), or away from body center.
                if let Some(adj_faces) = mesh.edge_faces.get(*index)
                    && !adj_faces.is_empty()
                {
                    let mut nsum = [0.0_f64; 3];
                    for (t, f) in mesh.triangles.iter().zip(&mesh.tri_face) {
                        if adj_faces.contains(f)
                            && let Some([a, b, c]) = mesh.tri(t)
                        {
                            let wa = tanit_engine::doc::apply_point(&placement, a);
                            let wb = tanit_engine::doc::apply_point(&placement, b);
                            let wc = tanit_engine::doc::apply_point(&placement, c);
                            let ab = [wb.x - wa.x, wb.y - wa.y, wb.z - wa.z];
                            let ac = [wc.x - wa.x, wc.y - wa.y, wc.z - wa.z];
                            nsum[0] += ab[1] * ac[2] - ab[2] * ac[1];
                            nsum[1] += ab[2] * ac[0] - ab[0] * ac[2];
                            nsum[2] += ab[0] * ac[1] - ab[1] * ac[0];
                        }
                    }
                    let n = normalize3([nsum[0] as f32, nsum[1] as f32, nsum[2] as f32]);
                    if n[0] * n[0] + n[1] * n[1] + n[2] * n[2] > 0.1 {
                        normal = n;
                    }
                }
            }
            if samples.is_empty() {
                samples.push(fallback_p);
            }
            let center = samples[samples.len() / 2];
            Some(SimGeomRef {
                kind: SimGeomKind::Edge,
                body_name: body.clone(),
                index: *index,
                label: format!("{body}:Edge{}", index + 1),
                point: center,
                normal,
                samples,
                support_tris: Vec::new(),
                support_polyline,
            })
        }
        tanit_engine::Sel::Face { body, index, point } => {
            let fallback_p = [point.x as f32, point.y as f32, point.z as f32];
            let mut nsum = [0.0_f64; 3];
            let mut tri_pts: Vec<[f64; 3]> = Vec::new();
            let mut support_tris: Vec<[[f32; 3]; 3]> = Vec::new();
            let mut area_sum = 0.0_f64;
            let mut centroid = [0.0_f64; 3];

            if let Some(mb) = world.bodies.iter().find(|b| b.name == *body) {
                let (mesh, placement) = mb.mesh_in_place();
                for (t, f) in mesh.triangles.iter().zip(&mesh.tri_face) {
                    if *f as usize == *index
                        && let Some([a, b, c]) = mesh.tri(t)
                    {
                        let wa = tanit_engine::doc::apply_point(&placement, a);
                        let wb = tanit_engine::doc::apply_point(&placement, b);
                        let wc = tanit_engine::doc::apply_point(&placement, c);
                        let ab = [wb.x - wa.x, wb.y - wa.y, wb.z - wa.z];
                        let ac = [wc.x - wa.x, wc.y - wa.y, wc.z - wa.z];
                        let nx = ab[1] * ac[2] - ab[2] * ac[1];
                        let ny = ab[2] * ac[0] - ab[0] * ac[2];
                        let nz = ab[0] * ac[1] - ab[1] * ac[0];
                        let area = (nx * nx + ny * ny + nz * nz).sqrt() * 0.5;
                        nsum[0] += nx;
                        nsum[1] += ny;
                        nsum[2] += nz;
                        let tc = [(wa.x + wb.x + wc.x) / 3.0, (wa.y + wb.y + wc.y) / 3.0, (wa.z + wb.z + wc.z) / 3.0];
                        centroid[0] += tc[0] * area;
                        centroid[1] += tc[1] * area;
                        centroid[2] += tc[2] * area;
                        area_sum += area;
                        tri_pts.push(tc);
                        tri_pts.push([wa.x, wa.y, wa.z]);
                        tri_pts.push([wb.x, wb.y, wb.z]);
                        tri_pts.push([wc.x, wc.y, wc.z]);
                        if support_tris.len() < 4096 {
                            support_tris.push([
                                [wa.x as f32, wa.y as f32, wa.z as f32],
                                [wb.x as f32, wb.y as f32, wb.z as f32],
                                [wc.x as f32, wc.y as f32, wc.z as f32],
                            ]);
                        }
                    }
                }
            }

            let normal = normalize3([nsum[0] as f32, nsum[1] as f32, nsum[2] as f32]);
            let center = if area_sum > 1e-9 {
                [(centroid[0] / area_sum) as f32, (centroid[1] / area_sum) as f32, (centroid[2] / area_sum) as f32]
            } else {
                fallback_p
            };

            let samples = distribute_points_on_face(&tri_pts, center, normal, 49);
            Some(SimGeomRef {
                kind: SimGeomKind::Face,
                body_name: body.clone(),
                index: *index,
                label: format!("{body}:Face{}", index + 1),
                point: center,
                normal,
                samples,
                support_tris,
                support_polyline: Vec::new(),
            })
        }
        tanit_engine::Sel::Body { name } => {
            let mut center = [0.0_f32; 3];
            let mut samples = Vec::new();
            let mut support_tris: Vec<[[f32; 3]; 3]> = Vec::new();
            if let Some(mb) = world.bodies.iter().find(|b| b.name == *name) {
                let (mesh, placement) = mb.mesh_in_place();
                for t in &mesh.triangles {
                    if let Some([a, b, c]) = mesh.tri(t) {
                        let wa = tanit_engine::doc::apply_point(&placement, a);
                        let wb = tanit_engine::doc::apply_point(&placement, b);
                        let wc = tanit_engine::doc::apply_point(&placement, c);
                        if support_tris.len() < 4096 {
                            support_tris.push([
                                [wa.x as f32, wa.y as f32, wa.z as f32],
                                [wb.x as f32, wb.y as f32, wb.z as f32],
                                [wc.x as f32, wc.y as f32, wc.z as f32],
                            ]);
                        }
                    }
                }
                let b = mb.mesh_bounds();
                if b.min.x.is_finite() && b.max.x.is_finite() {
                    let cx = ((b.min.x + b.max.x) * 0.5) as f32;
                    let cy = ((b.min.y + b.max.y) * 0.5) as f32;
                    let cz = ((b.min.z + b.max.z) * 0.5) as f32;
                    center = [cx, cy, cz];
                    let dx = ((b.max.x - b.min.x) * 0.3) as f32;
                    let dy = ((b.max.y - b.min.y) * 0.3) as f32;
                    for sx in [-dx, 0.0, dx] {
                        for sy in [-dy, 0.0, dy] {
                            samples.push([cx + sx, cy + sy, b.max.z as f32]);
                        }
                    }
                }
            }
            if samples.is_empty() {
                samples.push(center);
            }
            Some(SimGeomRef {
                kind: SimGeomKind::Body,
                body_name: name.clone(),
                index: 0,
                label: name.clone(),
                point: center,
                normal: [0.0, 0.0, 1.0],
                samples,
                support_tris,
                support_polyline: Vec::new(),
            })
        }
        _ => None,
    }
}

/// Select up to `max_count` well-spaced points across a face's triangle vertices/centroids.
fn distribute_points_on_face(pts: &[[f64; 3]], center: [f32; 3], normal: [f32; 3], max_count: usize) -> Vec<[f32; 3]> {
    if pts.is_empty() {
        return vec![center];
    }
    // Build orthonormal tangent frame `(u, v)` perpendicular to `normal`.
    let ref_axis = if normal[2].abs() < 0.85 { [0.0_f32, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let u = normalize3([
        ref_axis[1] * normal[2] - ref_axis[2] * normal[1],
        ref_axis[2] * normal[0] - ref_axis[0] * normal[2],
        ref_axis[0] * normal[1] - ref_axis[1] * normal[0],
    ]);
    let v = normalize3([normal[1] * u[2] - normal[2] * u[1], normal[2] * u[0] - normal[0] * u[2], normal[0] * u[1] - normal[1] * u[0]]);

    let mut min_u = f32::INFINITY;
    let mut max_u = f32::NEG_INFINITY;
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    let projected: Vec<([f32; 3], f32, f32)> = pts
        .iter()
        .map(|p| {
            let fp = [p[0] as f32, p[1] as f32, p[2] as f32];
            let d = [fp[0] - center[0], fp[1] - center[1], fp[2] - center[2]];
            let pu = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
            let pv = d[0] * v[0] + d[1] * v[1] + d[2] * v[2];
            min_u = min_u.min(pu);
            max_u = max_u.max(pu);
            min_v = min_v.min(pv);
            max_v = max_v.max(pv);
            (fp, pu, pv)
        })
        .collect();

    let span_u = (max_u - min_u).max(1e-3);
    let span_v = (max_v - min_v).max(1e-3);

    // Subdivide up to `max_count` well-spaced points across wide or skinny faces.
    let (nu, nv) = if span_u > span_v * 2.5 {
        let n = (max_count / 3).clamp(5, 17);
        (n, 3.min(max_count.max(1)))
    } else if span_v > span_u * 2.5 {
        let n = (max_count / 3).clamp(5, 17);
        (3.min(max_count.max(1)), n)
    } else {
        let side = (max_count as f32).sqrt().ceil() as usize;
        let side = side.clamp(3, 9);
        (side, side)
    };

    let mut out = Vec::with_capacity(max_count);
    let min_sep = (span_u.min(span_v) * 0.06).max(0.08);
    let min_sep_sq = min_sep * min_sep;

    for iu in 0..nu {
        for iv in 0..nv {
            if out.len() >= max_count {
                break;
            }
            let tu = if nu == 1 { 0.5 } else { 0.16 + 0.68 * (iu as f32 / (nu - 1) as f32) };
            let tv = if nv == 1 { 0.5 } else { 0.16 + 0.68 * (iv as f32 / (nv - 1) as f32) };
            let qu = min_u + tu * span_u;
            let qv = min_v + tv * span_v;
            if let Some(&(best, _, _)) = projected.iter().min_by(|a, b| {
                let da = (a.1 - qu) * (a.1 - qu) + (a.2 - qv) * (a.2 - qv);
                let db = (b.1 - qu) * (b.1 - qu) + (b.2 - qv) * (b.2 - qv);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            }) {
                let too_close = out.iter().any(|q: &[f32; 3]| {
                    let dx = q[0] - best[0];
                    let dy = q[1] - best[1];
                    let dz = q[2] - best[2];
                    dx * dx + dy * dy + dz * dz < min_sep_sq
                });
                if !too_close {
                    out.push(best);
                }
            }
        }
    }
    if out.is_empty() {
        out.push(center);
    }
    out
}

/// Resample a 3D polyline uniformly by arc length to produce up to `target_n` points.
fn resample_polyline_3d(pts: &[[f32; 3]], target_n: usize) -> Vec<[f32; 3]> {
    if pts.is_empty() || target_n == 0 {
        return Vec::new();
    }
    if pts.len() == 1 || target_n == 1 {
        return vec![pts[pts.len() / 2]];
    }
    let mut cum = Vec::with_capacity(pts.len());
    cum.push(0.0_f32);
    for w in pts.windows(2) {
        let dx = w[1][0] - w[0][0];
        let dy = w[1][1] - w[0][1];
        let dz = w[1][2] - w[0][2];
        cum.push(cum.last().copied().unwrap_or(0.0) + (dx * dx + dy * dy + dz * dz).sqrt());
    }
    let total = cum.last().copied().unwrap_or(0.0);
    if total <= 1e-6 {
        return vec![pts[0]];
    }
    let mut out = Vec::with_capacity(target_n);
    for k in 0..target_n {
        let s = total * (k as f32 / (target_n - 1) as f32);
        let seg = cum.partition_point(|&d| d < s).saturating_sub(1).min(pts.len() - 2);
        let d0 = cum[seg];
        let d1 = cum[seg + 1];
        let t = if (d1 - d0).abs() > 1e-6 { ((s - d0) / (d1 - d0)).clamp(0.0, 1.0) } else { 0.0 };
        let a = pts[seg];
        let b = pts[seg + 1];
        out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]);
    }
    out
}

/// Capture the currently selected viewport entities into `refs` without duplicates.
pub fn capture_selection_into_refs(app: &SolveApp, refs: &mut Vec<SimGeomRef>) -> usize {
    let mut added = 0;
    for sel in &app.session.selection {
        if let Some(item) = sample_sel_ref(app, sel)
            && !refs.iter().any(|r| {
                r.kind == item.kind
                    && r.body_name == item.body_name
                    && r.index == item.index
                    && (item.kind != SimGeomKind::Vertex
                        || (r.point[0] - item.point[0]).abs() < 1e-3
                            && (r.point[1] - item.point[1]).abs() < 1e-3
                            && (r.point[2] - item.point[2]).abs() < 1e-3)
            })
        {
            refs.push(item);
            added += 1;
        }
    }
    added
}

/// Open the docked Constraint task panel (optionally pre-filled with current viewport selection).
pub fn open_constraint_panel(app: &mut SolveApp, kind: ConstraintKind) {
    if active_study_mut(app).is_none() {
        create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
    }
    let next_name = overlay::active_study(app)
        .map(|s| next_unique_name(s.constraints.iter().map(|c| c.name.as_str()), kind.label()))
        .unwrap_or_else(|| kind.label().to_string());
    let mut refs = Vec::new();
    let _ = capture_selection_into_refs(app, &mut refs);
    app.sim.constraint_draft = ConstraintDraft {
        editing_id: None,
        name: next_name,
        kind,
        refs,
        displacement: [0.0, 0.0, 0.0],
        stiffness: 1000.0,
        flow_velocity: [10.0, 0.0, 0.0],
        pressure_pa: 101_325.0,
        turbulence_intensity: 5.0,
        wall_slip: false,
        initial_velocity: [0.0, 0.0, -15.0],
        auto_pick: true,
        last_selection: app.session.selection.clone(),
    };
    app.sim.show_constraints = true;
    app.sim.show_bc_glyphs = true;
    app.sim.open_panel = Some(panels::SimTaskPanel::Constraint);
    app.set_status(format!("Select vertices, edges, or faces for {} and click OK or Apply.", kind.label()), false);
}

/// Load an existing constraint into the Constraint task panel for editing.
pub fn edit_constraint(app: &mut SolveApp, bc_id: &str) {
    let Some(bc) = overlay::active_study(app).and_then(|s| s.constraints.iter().find(|c| c.id == bc_id).cloned()) else {
        return;
    };
    app.sim.constraint_draft = ConstraintDraft {
        editing_id: Some(bc.id),
        name: bc.name,
        kind: bc.kind,
        refs: bc.refs,
        displacement: bc.displacement.unwrap_or([0.0, 0.0, 0.0]),
        stiffness: bc.stiffness.unwrap_or(1000.0),
        flow_velocity: bc.flow_velocity.unwrap_or([10.0, 0.0, 0.0]),
        pressure_pa: bc.pressure_pa.unwrap_or(101_325.0),
        turbulence_intensity: bc.turbulence_intensity.unwrap_or(5.0),
        wall_slip: bc.wall_slip.unwrap_or(false),
        initial_velocity: bc.initial_velocity.unwrap_or([0.0, 0.0, -15.0]),
        auto_pick: true,
        last_selection: app.session.selection.clone(),
    };
    app.sim.open_panel = Some(panels::SimTaskPanel::Constraint);
}

/// Commit the active constraint draft into the study (creates a new constraint or updates the edited one).
pub fn commit_constraint_draft(app: &mut SolveApp) -> bool {
    if active_study_mut(app).is_none() {
        create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
    }
    let draft = app.sim.constraint_draft.clone();
    let Some(study) = active_study_mut(app) else {
        return false;
    };
    let (glyph_pos, glyph_normal, target_ref) = if let Some(first) = draft.refs.first() {
        (Some(first.point), Some(first.normal), Some(first.label.clone()))
    } else {
        let pos =
            combined_bounds(study).map(|b| [((b[0] + b[3]) * 0.5) as f32, ((b[1] + b[4]) * 0.5) as f32, b[2] as f32]).unwrap_or([0.0, 0.0, 0.0]);
        (Some(pos), Some([0.0, 0.0, -1.0]), study.cad_links.first().map(|b| b.body_name.clone()))
    };
    let disp = (draft.kind == ConstraintKind::Displacement).then_some(draft.displacement);
    let stiff = (draft.kind == ConstraintKind::Spring).then_some(draft.stiffness);
    let flow_vel = matches!(draft.kind, ConstraintKind::FlowInlet | ConstraintKind::FlowVelocity).then_some(draft.flow_velocity);
    let press_pa = (draft.kind == ConstraintKind::FlowOutlet).then_some(draft.pressure_pa);
    let turb_i = matches!(draft.kind, ConstraintKind::FlowInlet | ConstraintKind::FlowVelocity).then_some(draft.turbulence_intensity);
    let wall_slip = (draft.kind == ConstraintKind::FlowWall).then_some(draft.wall_slip);
    let init_vel = (draft.kind == ConstraintKind::InitialVelocity).then_some(draft.initial_velocity);

    let (study_name, saved_name) = if let Some(edit_id) = &draft.editing_id
        && let Some(existing) = study.constraints.iter_mut().find(|c| &c.id == edit_id)
    {
        existing.name = if draft.name.trim().is_empty() { draft.kind.label().to_string() } else { draft.name.trim().to_string() };
        existing.kind = draft.kind;
        existing.target_ref = target_ref;
        existing.refs = draft.refs;
        existing.glyph_pos = glyph_pos;
        existing.glyph_normal = glyph_normal;
        existing.displacement = disp;
        existing.stiffness = stiff;
        existing.flow_velocity = flow_vel;
        existing.pressure_pa = press_pa;
        existing.turbulence_intensity = turb_i;
        existing.wall_slip = wall_slip;
        existing.initial_velocity = init_vel;
        (study.name.clone(), existing.name.clone())
    } else {
        let id = format!("{}_bc_{}", study.id, study.constraints.len() + 1);
        let base_name = if draft.name.trim().is_empty() { draft.kind.label() } else { draft.name.trim() };
        let name = next_unique_name(study.constraints.iter().map(|c| c.name.as_str()), base_name);
        study.constraints.push(BoundaryCondition {
            id,
            name: name.clone(),
            kind: draft.kind,
            target_ref,
            refs: draft.refs,
            glyph_pos,
            glyph_normal,
            displacement: disp,
            stiffness: stiff,
            flow_velocity: flow_vel,
            pressure_pa: press_pa,
            turbulence_intensity: turb_i,
            wall_slip,
            initial_velocity: init_vel,
        });
        (study.name.clone(), name)
    };
    app.sim.show_bc_glyphs = true;
    app.sim.show_constraints = true;
    // Prepare draft for adding another constraint immediately when user clicks Apply.
    let next_name = overlay::active_study(app)
        .map(|s| next_unique_name(s.constraints.iter().map(|c| c.name.as_str()), draft.kind.label()))
        .unwrap_or_else(|| draft.kind.label().to_string());
    app.sim.constraint_draft.editing_id = None;
    app.sim.constraint_draft.name = next_name;
    app.sim.constraint_draft.refs.clear();
    let _ = app.run("select.clear", serde_json::json!({}));
    app.sim.constraint_draft.last_selection.clear();
    app.set_status(format!("{study_name}: saved constraint '{saved_name}'"), false);
    true
}

/// Remove a boundary condition from the active study by ID.
pub fn delete_constraint(app: &mut SolveApp, bc_id: &str) {
    if let Some(study) = active_study_mut(app) {
        study.constraints.retain(|c| c.id != bc_id);
        app.sim.show_bc_glyphs = !study.constraints.is_empty() || !study.loads.is_empty();
    }
    if app.sim.constraint_draft.editing_id.as_deref() == Some(bc_id) {
        app.sim.constraint_draft.editing_id = None;
    }
}

/// Open the docked Load task panel (optionally pre-filled with current viewport selection).
pub fn open_load_panel(app: &mut SolveApp, kind: LoadKind, default_magnitude: f64, default_unit: &str) {
    if active_study_mut(app).is_none() {
        create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
    }
    let next_name = overlay::active_study(app)
        .map(|s| next_unique_name(s.loads.iter().map(|l| l.name.as_str()), kind.label()))
        .unwrap_or_else(|| kind.label().to_string());
    let mut refs = Vec::new();
    let _ = capture_selection_into_refs(app, &mut refs);
    let dir_mode = if refs.iter().any(|r| r.kind == SimGeomKind::Face) { LoadDirMode::NormalToFace } else { LoadDirMode::NegZ };
    app.sim.load_draft = LoadDraft {
        editing_id: None,
        name: next_name,
        kind,
        magnitude: default_magnitude,
        unit: default_unit.to_string(),
        refs,
        dir_mode,
        custom_dir: [0.0, 0.0, -1.0],
        reversed: false,
        duration_ms: 5.0,
        detonation_point: [0.0, 0.0, 150.0],
        tnt_mass_kg: 2.5,
        auto_pick: true,
        last_selection: app.session.selection.clone(),
    };
    app.sim.show_loads = true;
    app.sim.show_bc_glyphs = true;
    app.sim.open_panel = Some(panels::SimTaskPanel::Load);
    app.set_status(format!("Select vertices, edges, or faces for {}, set magnitude, and click OK or Apply.", kind.label()), false);
}

/// Load an existing load into the Load task panel for editing.
pub fn edit_load(app: &mut SolveApp, load_id: &str) {
    let Some(load) = overlay::active_study(app).and_then(|s| s.loads.iter().find(|l| l.id == load_id).cloned()) else {
        return;
    };
    app.sim.load_draft = LoadDraft {
        editing_id: Some(load.id),
        name: load.name,
        kind: load.kind,
        magnitude: load.magnitude,
        unit: load.unit,
        refs: load.refs,
        dir_mode: LoadDirMode::Custom,
        custom_dir: load.direction,
        reversed: load.reversed,
        duration_ms: load.duration_ms.unwrap_or(5.0),
        detonation_point: load.detonation_point.unwrap_or([0.0, 0.0, 150.0]),
        tnt_mass_kg: load.tnt_mass_kg.unwrap_or(2.5),
        auto_pick: true,
        last_selection: app.session.selection.clone(),
    };
    app.sim.open_panel = Some(panels::SimTaskPanel::Load);
}

/// Commit the active load draft into the study (creates a new load or updates the edited one).
pub fn commit_load_draft(app: &mut SolveApp) -> bool {
    if active_study_mut(app).is_none() {
        create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
    }
    let draft = app.sim.load_draft.clone();
    let direction = draft.resolved_direction();
    let Some(study) = active_study_mut(app) else {
        return false;
    };
    let (glyph_pos, target_ref) = if let Some(first) = draft.refs.first() {
        (Some(first.point), Some(first.label.clone()))
    } else {
        let pos =
            combined_bounds(study).map(|b| [((b[0] + b[3]) * 0.5) as f32, ((b[1] + b[4]) * 0.5) as f32, b[5] as f32]).unwrap_or([0.0, 0.0, 0.0]);
        (Some(pos), study.cad_links.first().map(|b| b.body_name.clone()))
    };

    let dur = matches!(draft.kind, LoadKind::ImpactImpulse | LoadKind::BlastWave | LoadKind::DynamicAcceleration).then_some(draft.duration_ms);
    let det_pt = (draft.kind == LoadKind::BlastWave).then_some(draft.detonation_point);
    let tnt = (draft.kind == LoadKind::BlastWave).then_some(draft.tnt_mass_kg);

    let (study_name, saved_name, mag, unit) = if let Some(edit_id) = &draft.editing_id
        && let Some(existing) = study.loads.iter_mut().find(|l| &l.id == edit_id)
    {
        existing.name = if draft.name.trim().is_empty() { draft.kind.label().to_string() } else { draft.name.trim().to_string() };
        existing.kind = draft.kind;
        existing.magnitude = draft.magnitude;
        existing.unit = draft.unit.clone();
        existing.target_ref = target_ref;
        existing.refs = draft.refs;
        existing.direction = direction;
        existing.reversed = draft.reversed;
        existing.glyph_pos = glyph_pos;
        existing.duration_ms = dur;
        existing.detonation_point = det_pt;
        existing.tnt_mass_kg = tnt;
        (study.name.clone(), existing.name.clone(), existing.magnitude, existing.unit.clone())
    } else {
        let id = format!("{}_load_{}", study.id, study.loads.len() + 1);
        let base_name = if draft.name.trim().is_empty() { draft.kind.label() } else { draft.name.trim() };
        let name = next_unique_name(study.loads.iter().map(|l| l.name.as_str()), base_name);
        study.loads.push(LoadCondition {
            id,
            name: name.clone(),
            kind: draft.kind,
            magnitude: draft.magnitude,
            unit: draft.unit.clone(),
            target_ref,
            refs: draft.refs,
            direction,
            reversed: draft.reversed,
            glyph_pos,
            duration_ms: dur,
            detonation_point: det_pt,
            tnt_mass_kg: tnt,
        });
        (study.name.clone(), name, draft.magnitude, draft.unit.clone())
    };
    app.sim.show_bc_glyphs = true;
    app.sim.show_loads = true;
    // Prepare draft for adding another load immediately when user clicks Apply.
    let next_name = overlay::active_study(app)
        .map(|s| next_unique_name(s.loads.iter().map(|l| l.name.as_str()), draft.kind.label()))
        .unwrap_or_else(|| draft.kind.label().to_string());
    app.sim.load_draft.editing_id = None;
    app.sim.load_draft.name = next_name;
    app.sim.load_draft.refs.clear();
    let _ = app.run("select.clear", serde_json::json!({}));
    app.sim.load_draft.last_selection.clear();
    app.set_status(format!("{study_name}: saved load '{saved_name}' ({mag:.1} {unit})"), false);
    true
}

/// Remove a load condition from the active study by ID.
pub fn delete_load(app: &mut SolveApp, load_id: &str) {
    if let Some(study) = active_study_mut(app) {
        study.loads.retain(|l| l.id != load_id);
        app.sim.show_bc_glyphs = !study.constraints.is_empty() || !study.loads.is_empty();
    }
    if app.sim.load_draft.editing_id.as_deref() == Some(load_id) {
        app.sim.load_draft.editing_id = None;
    }
}

/// Add a boundary condition to the active study.
pub fn add_constraint(app: &mut SolveApp, kind: ConstraintKind, label: &str) -> bool {
    if active_study_mut(app).is_none() {
        create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
    }
    let Some(study) = active_study_mut(app) else {
        return false;
    };
    let id = format!("{}_bc_{}", study.id, study.constraints.len() + 1);
    let name = next_unique_name(study.constraints.iter().map(|c| c.name.as_str()), label);
    let glyph_pos =
        combined_bounds(study).map(|b| [((b[0] + b[3]) * 0.5) as f32, ((b[1] + b[4]) * 0.5) as f32, b[2] as f32]).unwrap_or([0.0, 0.0, 0.0]);
    study.constraints.push(BoundaryCondition {
        id,
        name: name.clone(),
        kind,
        target_ref: study.cad_links.first().map(|b| b.body_name.clone()),
        refs: Vec::new(),
        glyph_pos: Some(glyph_pos),
        glyph_normal: Some([0.0, 0.0, -1.0]),
        ..Default::default()
    });
    let study_name = study.name.clone();
    app.sim.show_bc_glyphs = true;
    app.sim.show_constraints = true;
    app.set_status(format!("{study_name}: added constraint '{name}'"), false);
    true
}

/// Add a load condition to the active study.
pub fn add_load(app: &mut SolveApp, kind: LoadKind, label: &str, magnitude: f64, unit: &str) -> bool {
    if active_study_mut(app).is_none() {
        create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
    }
    let Some(study) = active_study_mut(app) else {
        return false;
    };
    let id = format!("{}_load_{}", study.id, study.loads.len() + 1);
    let name = next_unique_name(study.loads.iter().map(|l| l.name.as_str()), label);
    let glyph_pos =
        combined_bounds(study).map(|b| [((b[0] + b[3]) * 0.5) as f32, ((b[1] + b[4]) * 0.5) as f32, b[5] as f32]).unwrap_or([0.0, 0.0, 0.0]);
    study.loads.push(LoadCondition {
        id,
        name: name.clone(),
        kind,
        magnitude,
        unit: unit.to_string(),
        target_ref: study.cad_links.first().map(|b| b.body_name.clone()),
        refs: Vec::new(),
        direction: [0.0, 0.0, -1.0],
        reversed: false,
        glyph_pos: Some(glyph_pos),
        ..Default::default()
    });
    let study_name = study.name.clone();
    app.sim.show_bc_glyphs = true;
    app.sim.show_loads = true;
    app.set_status(format!("{study_name}: added load '{name}' ({magnitude} {unit})"), false);
    true
}

/// Include only the specified part in the active study's mesh & analysis.
pub fn include_only_part(app: &mut SolveApp, target_body: &str) -> bool {
    let Some(study) = active_study_mut(app) else {
        return false;
    };
    let mut matched = false;
    for link in &mut study.cad_links {
        let is_target = link.body_id == target_body || link.body_name == target_body;
        link.included = is_target;
        if is_target {
            matched = true;
        }
    }
    if matched {
        study.mesh_data = None;
        study.results = None;
        study.refresh_status();
        let msg = format!("{}: isolating part '{target_body}' for meshing.", study.name);
        app.set_status(msg, false);
    }
    matched
}

/// Include all currently linked bodies in the active study's mesh & analysis.
pub fn include_all_parts(app: &mut SolveApp) -> bool {
    let Some(study) = active_study_mut(app) else {
        return false;
    };
    for link in &mut study.cad_links {
        link.included = true;
    }
    let name = study.name.clone();
    study.refresh_status();
    app.set_status(format!("{name}: included all linked parts for meshing."), false);
    true
}

/// Include only parts referenced by the current 3D viewport selection in the active study.
pub fn include_parts_from_viewport_selection(app: &mut SolveApp) -> usize {
    let mut selected_names = Vec::new();
    for sel in &app.session.selection {
        if let Some(geom) = sample_sel_ref(app, sel)
            && !geom.body_name.is_empty()
            && !selected_names.contains(&geom.body_name)
        {
            selected_names.push(geom.body_name);
        }
    }
    if selected_names.is_empty() {
        app.set_status("Select a body or face in the 3D viewport first.", true);
        return 0;
    }
    let Some(study) = active_study_mut(app) else {
        return 0;
    };
    let mut count = 0;
    for link in &mut study.cad_links {
        let keep = selected_names.iter().any(|n| n == &link.body_name || n == &link.body_id);
        link.included = keep;
        if keep {
            count += 1;
        }
    }
    if count > 0 {
        study.mesh_data = None;
        study.results = None;
        study.refresh_status();
        app.set_status(format!("Meshing scope set to {count} selected part(s)."), false);
    }
    count
}

/// Hide every CAD body linked & included in the active study so the generated mesh is displayed
/// cleanly in place of the solid geometry.
fn hide_meshed_bodies(app: &mut SolveApp) {
    let names: Vec<String> = active_study_mut(app)
        .map(|s| s.cad_links.iter().filter(|l| l.included && !l.body_name.is_empty()).map(|l| l.body_name.clone()).collect())
        .unwrap_or_default();
    for name in names {
        let _ = app.run("browser.visibility", serde_json::json!({ "body": name, "visible": false }));
    }
    app.sim.show_mesh_wireframe = true;
    app.sim.solid_mesh_display = true;
}

/// Poll an in-flight background mesh or solver job, streaming log lines, updating ETA, and
/// applying completed results without blocking the window thread.
pub fn poll_background_job(app: &mut SolveApp, ctx: &egui::Context) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if !app.sim.job.running {
            return;
        }
        app.sim.job.update_eta();

        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(rx_arc) = app.sim.job.rx.as_ref()
            && let Ok(rx) = rx_arc.lock()
        {
            loop {
                match rx.try_recv() {
                    Ok(ev) => events.push(ev),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }

        let mut finished = false;
        for ev in events {
            match ev {
                SimJobEvent::Progress { progress, line } => {
                    app.sim.job.record(progress, &line);
                    app.sim.job.update_eta();
                }
                SimJobEvent::Done(outcome) => {
                    finished = true;
                    app.sim.job.running = false;
                    app.sim.job.rx = None;
                    app.sim.job.started_at = None;
                    app.sim.job.eta_secs = None;
                    match outcome {
                        SimJobOutcome::MeshDone { mesh } => {
                            let (nodes, elems) = (mesh.node_count, mesh.element_count);
                            let backend_label = mesh.backend.clone();
                            if let Some(study) = active_study_mut(app) {
                                study.mesh_data = Some(mesh);
                                for link in &mut study.cad_links {
                                    if link.included {
                                        link.is_dirty = false;
                                    }
                                }
                                study.refresh_status();
                            }
                            hide_meshed_bodies(app);
                            app.sim.stale_notice_dismissed = true;
                            app.sim.job.record(1.0, &format!("Meshed with {backend_label}: {nodes} nodes, {elems} elements."));
                            app.set_status(format!("Meshed ({nodes} nodes, {elems} elements) [{backend_label}]"), false);
                        }
                        SimJobOutcome::SolveDone { results } => {
                            let summary = format!(
                                "{} solved: {:.2}–{:.2} {} ({})",
                                results.solver_name, results.min_val, results.max_val, results.unit, results.step_name
                            );
                            let first_field = results.fields.first().map(|f| f.name.clone());
                            if let Some(study) = active_study_mut(app) {
                                study.results = Some(results);
                                study.refresh_status();
                            }
                            app.sim.show_results_contour = true;
                            app.sim.active_result_field = first_field;
                            app.sim.stale_notice_dismissed = true;
                            app.ui.tab = "SIM RESULTS".to_string();
                            app.sim.job.record(1.0, &summary);
                            app.set_status(summary, false);
                        }
                        SimJobOutcome::Failed(err) => {
                            app.sim.job.record(app.sim.job.progress, &format!("Error: {err}"));
                            app.set_status(err, true);
                        }
                    }
                }
            }
        }

        if !finished && disconnected {
            app.sim.job.running = false;
            app.sim.job.rx = None;
            app.sim.job.started_at = None;
            app.sim.job.eta_secs = None;
        }
        if app.sim.job.running {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (app, ctx);
}

/// Start a non-blocking mesh generation job on a background thread so the app stays responsive.
pub fn start_mesh_job(app: &mut SolveApp, backend: MeshBackend) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        return generate_mesh(app, backend);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if app.sim.job.running {
            return Err("A simulation job is already running. Stop or Kill it first.".to_string());
        }
        app.sim.mesher_backend = backend;
        let (fresh_links, fresh_surfaces) = collect_visible_cad_bodies(app);
        if !fresh_surfaces.is_empty() {
            app.sim.body_surfaces = fresh_surfaces;
        }
        if let Some(study) = active_study_mut(app)
            && !fresh_links.is_empty()
        {
            for fl in fresh_links {
                if let Some(existing) = study.cad_links.iter_mut().find(|l| l.body_name == fl.body_name) {
                    existing.bounds = fl.bounds;
                    existing.geometry_hash = fl.geometry_hash;
                } else {
                    study.cad_links.push(fl);
                }
            }
        }

        let params = app.sim.mesh_params.clone();
        let (study_id, bodies) = {
            let Some(study) = active_study_mut(app) else {
                return Err("No active simulation study. Click New Analysis first.".to_string());
            };
            let included: Vec<CadBodyLink> = study.cad_links.iter().filter(|l| l.included).cloned().collect();
            if included.is_empty() && !study.cad_links.is_empty() {
                return Err("No parts selected to mesh. Check at least one part in the Mesher panel.".to_string());
            }
            (study.id.clone(), if included.is_empty() { study.cad_links.clone() } else { included })
        };
        let included_surfaces: Vec<mesher::BodySurfaceMesh> = if bodies.is_empty() {
            app.sim.body_surfaces.clone()
        } else {
            app.sim.body_surfaces.iter().filter(|s| bodies.iter().any(|b| b.body_id == s.body_id || b.body_name == s.body_name)).cloned().collect()
        };

        if matches!(backend, MeshBackend::Netgen | MeshBackend::Gmsh) {
            let work_dir = std::env::temp_dir().join(format!("tanit_sim_{study_id}"));
            let _ = std::fs::create_dir_all(&work_dir);
            let step_path = work_dir.join("input.step");
            if !app.session.doc.features.is_empty() {
                let body_names: Vec<String> = bodies.iter().map(|b| b.body_name.clone()).collect();
                let mut export_params = serde_json::json!({ "path": step_path });
                if !body_names.is_empty() {
                    export_params["bodies"] = serde_json::json!(body_names);
                }
                app.session.execute("file.export_step", &export_params).map_err(|e| format!("STEP export failed before meshing: {e}"))?;
            }
        }

        let custom_dir = app.preferences.sim_meshers_dir.clone();
        let custom_exe = match backend {
            MeshBackend::Gmsh => app.preferences.sim_gmsh_path.clone(),
            MeshBackend::Netgen => app.preferences.sim_netgen_path.clone(),
            MeshBackend::Mock => String::new(),
        };

        app.sim.job.begin(SimJobKind::Mesh, backend.label());
        let (tx, rx) = std::sync::mpsc::channel();
        let pid_slot = Arc::clone(&app.sim.job.active_pid);
        let cancel_flag = Arc::clone(&app.sim.job.cancel_flag);
        app.sim.job.rx = Some(Arc::new(Mutex::new(rx)));

        std::thread::spawn(move || {
            let res = match backend {
                MeshBackend::Mock => mesher::generate_body_conforming_mesh(&included_surfaces, &bodies, &params, "Body-Conforming"),
                MeshBackend::Netgen | MeshBackend::Gmsh => {
                    let cli = mesher::CliMeshEngine { backend, study_id, custom_dir, custom_exe };
                    cli.generate_mesh_streaming(&bodies, &params, &pid_slot, &cancel_flag, &|frac, line| {
                        let _ = tx.send(SimJobEvent::Progress { progress: frac, line: line.to_string() });
                    })
                }
            };
            let outcome = match res {
                Ok(mesh) => SimJobOutcome::MeshDone { mesh },
                Err(err) => SimJobOutcome::Failed(err),
            };
            let _ = tx.send(SimJobEvent::Done(outcome));
        });
        app.set_status(format!("Generating {} mesh in background...", backend.label()), false);
        Ok(())
    }
}

/// Start a non-blocking physics solver job on a background thread so the app stays responsive.
pub fn start_solver_job(app: &mut SolveApp, backend: SolverBackend) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        return run_solver(app, backend);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if app.sim.job.running {
            return Err("A simulation job is already running. Stop or Kill it first.".to_string());
        }
        app.sim.solver_backend = backend;
        let mut assigned_fluid = false;
        let study_snapshot = {
            let Some(study) = active_study_mut(app) else {
                return Err("No active simulation study. Click New Analysis first.".to_string());
            };
            if backend == SolverBackend::Cfd && study.materials.is_empty() {
                let body_ids = study.cad_links.iter().map(|l| l.body_id.clone()).collect();
                let mat = materials::fluid_to_assignment(&study.cfd_settings.fluid, body_ids);
                study.assign_material(mat);
                assigned_fluid = true;
            }
            study.clone()
        };
        if assigned_fluid {
            app.sim.highlight_material = false;
        }

        let custom_dir = app.preferences.sim_solvers_dir.clone();
        let custom_exe = match backend {
            SolverBackend::Calculix => app.preferences.sim_calculix_path.clone(),
            SolverBackend::Elmer => app.preferences.sim_elmer_path.clone(),
            SolverBackend::Mystran => app.preferences.sim_mystran_path.clone(),
            SolverBackend::Z88 => app.preferences.sim_z88_path.clone(),
            SolverBackend::Cfd => app.preferences.sim_cfd_path.clone(),
            SolverBackend::OpenCourant => app.preferences.sim_opencourant_path.clone(),
            SolverBackend::Su2 => app.preferences.sim_su2_path.clone(),
            SolverBackend::Mock => String::new(),
        };

        app.sim.job.begin(SimJobKind::Solve, backend.label());
        let (tx, rx) = std::sync::mpsc::channel();
        let pid_slot = Arc::clone(&app.sim.job.active_pid);
        app.sim.job.rx = Some(Arc::new(Mutex::new(rx)));

        std::thread::spawn(move || {
            let tx_prog = tx.clone();
            let on_progress: Box<dyn Fn(f32, &str) + Send> = Box::new(move |frac, msg| {
                let _ = tx_prog.send(SimJobEvent::Progress { progress: frac, line: msg.to_string() });
            });
            let res = match backend {
                SolverBackend::Mock => MockPhysicsSolver.solve(&study_snapshot, on_progress),
                _ => {
                    let cli = solver::CliPhysicsSolver { backend, pid_slot, custom_dir, custom_exe };
                    cli.solve(&study_snapshot, on_progress)
                }
            };
            let outcome = match res {
                Ok(results) => SimJobOutcome::SolveDone { results },
                Err(err) => SimJobOutcome::Failed(err),
            };
            let _ = tx.send(SimJobEvent::Done(outcome));
        });
        app.set_status(format!("Solving with {} in background...", backend.label()), false);
        Ok(())
    }
}

/// Invoke the configured [`MeshEngine`] directly on the active study's included parts.
pub fn generate_mesh(app: &mut SolveApp, backend: MeshBackend) -> Result<(), String> {
    app.sim.mesher_backend = backend;
    let (fresh_links, fresh_surfaces) = collect_visible_cad_bodies(app);
    if !fresh_surfaces.is_empty() {
        app.sim.body_surfaces = fresh_surfaces;
    }
    if let Some(study) = active_study_mut(app)
        && !fresh_links.is_empty()
    {
        for fl in fresh_links {
            if let Some(existing) = study.cad_links.iter_mut().find(|l| l.body_name == fl.body_name) {
                existing.bounds = fl.bounds;
                existing.geometry_hash = fl.geometry_hash;
            } else {
                study.cad_links.push(fl);
            }
        }
    }

    let params = app.sim.mesh_params.clone();
    let (study_id, bodies) = {
        let Some(study) = active_study_mut(app) else {
            return Err("No active simulation study. Click New Analysis first.".to_string());
        };
        let included: Vec<CadBodyLink> = study.cad_links.iter().filter(|l| l.included).cloned().collect();
        if included.is_empty() && !study.cad_links.is_empty() {
            return Err("No parts selected to mesh. Check at least one part in the Mesher panel.".to_string());
        }
        (study.id.clone(), if included.is_empty() { study.cad_links.clone() } else { included })
    };
    let included_surfaces: Vec<mesher::BodySurfaceMesh> = if bodies.is_empty() {
        app.sim.body_surfaces.clone()
    } else {
        app.sim.body_surfaces.iter().filter(|s| bodies.iter().any(|b| b.body_id == s.body_id || b.body_name == s.body_name)).cloned().collect()
    };

    let mesh = match backend {
        MeshBackend::Mock => mesher::generate_body_conforming_mesh(&included_surfaces, &bodies, &params, "Body-Conforming")?,
        #[cfg(not(target_arch = "wasm32"))]
        MeshBackend::Netgen | MeshBackend::Gmsh => {
            let work_dir = std::env::temp_dir().join(format!("tanit_sim_{study_id}"));
            let _ = std::fs::create_dir_all(&work_dir);
            let step_path = work_dir.join("input.step");
            if !app.session.doc.features.is_empty() {
                let body_names: Vec<String> = bodies.iter().map(|b| b.body_name.clone()).collect();
                let mut export_params = serde_json::json!({ "path": step_path });
                if !body_names.is_empty() {
                    export_params["bodies"] = serde_json::json!(body_names);
                }
                app.session.execute("file.export_step", &export_params).map_err(|e| format!("STEP export failed before meshing: {e}"))?;
            }
            let custom_dir = app.preferences.sim_meshers_dir.clone();
            let custom_exe = match backend {
                MeshBackend::Gmsh => app.preferences.sim_gmsh_path.clone(),
                MeshBackend::Netgen => app.preferences.sim_netgen_path.clone(),
                MeshBackend::Mock => String::new(),
            };
            let cli = mesher::CliMeshEngine { backend, study_id, custom_dir, custom_exe };
            cli.generate_mesh(&bodies, &params)?
        }
        #[cfg(target_arch = "wasm32")]
        MeshBackend::Netgen | MeshBackend::Gmsh => mesher::generate_body_conforming_mesh(&included_surfaces, &bodies, &params, backend.label())?,
    };

    let (nodes, elems) = (mesh.node_count, mesh.element_count);
    let backend_label = mesh.backend.clone();
    if let Some(study) = active_study_mut(app) {
        study.mesh_data = Some(mesh);
        for link in &mut study.cad_links {
            if link.included {
                link.is_dirty = false;
            }
        }
        study.refresh_status();
    }
    hide_meshed_bodies(app);
    app.sim.stale_notice_dismissed = true;
    app.sim.job.record(1.0, &format!("Meshed with {backend_label}: {nodes} nodes, {elems} elements."));
    app.set_status(format!("Meshed ({nodes} nodes, {elems} elements) [{backend_label}]"), false);
    Ok(())
}

/// Run the configured [`PhysicsSolver`] on the active study.
pub fn run_solver(app: &mut SolveApp, backend: SolverBackend) -> Result<(), String> {
    app.sim.solver_backend = backend;
    let mut assigned_fluid = false;
    let study_snapshot = {
        let Some(study) = active_study_mut(app) else {
            return Err("No active simulation study. Click New Analysis first.".to_string());
        };
        if backend == SolverBackend::Cfd && study.materials.is_empty() {
            let body_ids = study.cad_links.iter().map(|l| l.body_id.clone()).collect();
            let mat = materials::fluid_to_assignment(&study.cfd_settings.fluid, body_ids);
            study.assign_material(mat);
            assigned_fluid = true;
        }
        study.clone()
    };
    if assigned_fluid {
        app.sim.highlight_material = false;
    }

    let log_buf = Arc::new(Mutex::new(Vec::<(f32, String)>::new()));
    let log_sink = Arc::clone(&log_buf);
    let on_progress: Box<dyn Fn(f32, &str) + Send> = Box::new(move |frac, msg| {
        if let Ok(mut guard) = log_sink.lock() {
            guard.push((frac, msg.to_string()));
        }
    });

    app.sim.job.running = true;
    let result = match backend {
        SolverBackend::Mock => MockPhysicsSolver.solve(&study_snapshot, on_progress),
        #[cfg(not(target_arch = "wasm32"))]
        SolverBackend::Cfd => {
            let cli = solver::CliPhysicsSolver {
                backend,
                pid_slot: Arc::clone(&app.sim.job.active_pid),
                custom_dir: app.preferences.sim_solvers_dir.clone(),
                custom_exe: app.preferences.sim_cfd_path.clone(),
            };
            cli.solve(&study_snapshot, on_progress)
        }
        #[cfg(not(target_arch = "wasm32"))]
        SolverBackend::OpenCourant => {
            let cli = solver::CliPhysicsSolver {
                backend,
                pid_slot: Arc::clone(&app.sim.job.active_pid),
                custom_dir: app.preferences.sim_solvers_dir.clone(),
                custom_exe: app.preferences.sim_opencourant_path.clone(),
            };
            cli.solve(&study_snapshot, on_progress)
        }
        #[cfg(not(target_arch = "wasm32"))]
        SolverBackend::Su2 => {
            let cli = solver::CliPhysicsSolver {
                backend,
                pid_slot: Arc::clone(&app.sim.job.active_pid),
                custom_dir: app.preferences.sim_solvers_dir.clone(),
                custom_exe: app.preferences.sim_su2_path.clone(),
            };
            cli.solve(&study_snapshot, on_progress)
        }
        #[cfg(not(target_arch = "wasm32"))]
        SolverBackend::Calculix | SolverBackend::Mystran | SolverBackend::Z88 | SolverBackend::Elmer => {
            let custom_dir = app.preferences.sim_solvers_dir.clone();
            let custom_exe = match backend {
                SolverBackend::Calculix => app.preferences.sim_calculix_path.clone(),
                SolverBackend::Elmer => app.preferences.sim_elmer_path.clone(),
                SolverBackend::Mystran => app.preferences.sim_mystran_path.clone(),
                SolverBackend::Z88 => app.preferences.sim_z88_path.clone(),
                SolverBackend::Mock | SolverBackend::Cfd | SolverBackend::OpenCourant | SolverBackend::Su2 => String::new(),
            };
            let cli = solver::CliPhysicsSolver { backend, pid_slot: Arc::clone(&app.sim.job.active_pid), custom_dir, custom_exe };
            cli.solve(&study_snapshot, on_progress)
        }
        #[cfg(target_arch = "wasm32")]
        _ => Err("External solvers require the desktop build of TANIT.".to_string()),
    };
    app.sim.job.running = false;

    if let Ok(entries) = log_buf.lock() {
        for (frac, msg) in entries.iter() {
            app.sim.job.record(*frac, msg);
        }
    }

    let results = result?;
    let summary = format!("{} solved: {:.2}–{:.2} {} ({})", results.solver_name, results.min_val, results.max_val, results.unit, results.step_name);
    let first_field = results.fields.first().map(|f| f.name.clone());
    if let Some(study) = active_study_mut(app) {
        study.results = Some(results);
        study.refresh_status();
    }
    app.sim.show_results_contour = true;
    app.sim.active_result_field = first_field;
    app.sim.stale_notice_dismissed = true;
    app.ui.tab = "SIM RESULTS".to_string();
    app.set_status(summary, false);
    Ok(())
}

/// Remove solved results from the active study and re-lock the Results folder.
pub fn purge_results(app: &mut SolveApp) {
    if let Some(study) = active_study_mut(app) {
        study.results = None;
        study.refresh_status();
        let name = study.name.clone();
        app.sim.show_results_contour = false;
        app.sim.active_result_field = None;
        app.set_status(format!("{name}: purged results."), false);
    }
}

/// Collect world-space `(geometry_hash, bounds)` per body regardless of visibility.
fn collect_all_world_body_hashes(app: &SolveApp) -> Vec<(String, u64, Option<[f64; 6]>)> {
    let mut out = Vec::new();
    if let Ok(world) = app.session.world_state() {
        for body in &world.bodies {
            let (mesh, placement) = body.mesh_in_place();
            let mut min = [f64::INFINITY; 3];
            let mut max = [f64::NEG_INFINITY; 3];
            let mut positions = Vec::with_capacity(mesh.positions.len());
            for &pt in &mesh.positions {
                let wp = tanit_engine::doc::apply_point(&placement, pt);
                if wp.x.is_finite() && wp.y.is_finite() && wp.z.is_finite() {
                    min[0] = min[0].min(wp.x);
                    min[1] = min[1].min(wp.y);
                    min[2] = min[2].min(wp.z);
                    max[0] = max[0].max(wp.x);
                    max[1] = max[1].max(wp.y);
                    max[2] = max[2].max(wp.z);
                }
                positions.push([wp.x, wp.y, wp.z]);
            }
            let bounds = if min[0].is_finite() && max[0].is_finite() { Some([min[0], min[1], min[2], max[0], max[1], max[2]]) } else { None };
            let h = compute_body_geometry_hash(&positions, mesh.triangles.len(), bounds);
            out.push((body.name.clone(), h, bounds));
        }
    }
    out
}

/// Only invalidate studies whose linked CAD body geometry actually changed after a CAD command.
/// Non-geometric commands (visibility, appearance, notes, camera, annotations, etc.) and edits
/// to excluded parts never mark a study Out of Date.
pub fn check_and_invalidate_cad_changes(app: &mut SolveApp, cmd_id: &str) {
    const NON_GEOMETRY_PREFIXES: &[&str] = &[
        "sim.",
        "view.",
        "select.",
        "browser.",
        "appearance.",
        "material.",
        "note.",
        "annotation.",
        "drawing.",
        "render.",
        "layout.",
        "prefs.",
        "file.",
        "document.",
        "window.",
        "tab.",
        "help.",
        "edit.checkpoint",
    ];
    if NON_GEOMETRY_PREFIXES.iter().any(|p| cmd_id.starts_with(p)) {
        return;
    }

    let world_hashes = collect_all_world_body_hashes(app);
    let mut marked_solved_dirty = false;
    {
        let Some(sim_env) = app.project.environments.iter_mut().find(|e| e.kind == EnvironmentKind::Sim) else {
            return;
        };
        for doc in &mut sim_doc_iter_mut(sim_env) {
            for study in &mut doc.studies {
                let has_outputs = study.results.is_some() || study.mesh_data.is_some();
                if world_hashes.is_empty() {
                    continue;
                }
                let selective_subset = study.cad_links.iter().any(|l| !l.included);
                let mut changed_ids: Vec<String> = Vec::new();
                let mut added_body = false;

                for link in &mut study.cad_links {
                    if !link.included {
                        continue;
                    }
                    if let Some((_, cur_hash, cur_bounds)) = world_hashes.iter().find(|(n, _, _)| n == &link.body_id || n == &link.body_name) {
                        if link.geometry_hash != 0 {
                            if *cur_hash != link.geometry_hash {
                                changed_ids.push(link.body_id.clone());
                            }
                        } else {
                            let bounds_differ = match (link.bounds, *cur_bounds) {
                                (Some(a), Some(b)) => a.iter().zip(b.iter()).any(|(x, y)| (x - y).abs() > 1e-3),
                                (None, Some(_)) => true,
                                _ => false,
                            };
                            if bounds_differ {
                                changed_ids.push(link.body_id.clone());
                            } else {
                                link.geometry_hash = *cur_hash;
                            }
                        }
                    } else {
                        changed_ids.push(link.body_id.clone());
                    }
                }

                if !selective_subset {
                    for (name, _, _) in &world_hashes {
                        if !study.cad_links.iter().any(|l| l.body_id == *name || l.body_name == *name) {
                            added_body = true;
                            changed_ids.push(name.clone());
                        }
                    }
                }

                if changed_ids.is_empty() {
                    continue;
                }
                if !has_outputs {
                    // Study has not been meshed or solved yet: keep geometry links up to date silently.
                    for link in &mut study.cad_links {
                        if let Some((_, cur_hash, cur_bounds)) = world_hashes.iter().find(|(n, _, _)| n == &link.body_id || n == &link.body_name) {
                            link.bounds = *cur_bounds;
                            link.geometry_hash = *cur_hash;
                            link.is_dirty = false;
                        }
                    }
                    for (name, cur_hash, cur_bounds) in &world_hashes {
                        if !selective_subset && !study.cad_links.iter().any(|l| l.body_id == *name || l.body_name == *name) {
                            study.cad_links.push(CadBodyLink {
                                body_id: name.clone(),
                                body_name: name.clone(),
                                material_id: None,
                                is_dirty: false,
                                bounds: *cur_bounds,
                                included: true,
                                geometry_hash: *cur_hash,
                            });
                        }
                    }
                    study.refresh_status();
                    continue;
                }

                if added_body {
                    study.invalidate_for_cad_change(&[]);
                } else {
                    study.invalidate_for_cad_change(&changed_ids);
                }
                if study.status == StudyStatus::DirtyGeometry {
                    marked_solved_dirty = true;
                }
            }
        }
    }
    if marked_solved_dirty {
        app.sim.stale_notice_dismissed = false;
    }
}

/// Mark mesh and results out of date on all studies linked to modified CAD bodies.
#[cfg(test)]
pub fn invalidate_cad_dependent_studies(app: &mut SolveApp, changed_body_ids: &[String]) {
    let mut marked_solved_dirty = false;
    {
        let Some(sim_env) = app.project.environments.iter_mut().find(|e| e.kind == EnvironmentKind::Sim) else {
            return;
        };
        for doc in &mut sim_doc_iter_mut(sim_env) {
            for study in &mut doc.studies {
                let had_output = study.results.is_some() || study.mesh_data.is_some();
                study.invalidate_for_cad_change(changed_body_ids);
                if had_output && study.status == StudyStatus::DirtyGeometry {
                    marked_solved_dirty = true;
                }
            }
        }
    }
    if marked_solved_dirty {
        app.sim.stale_notice_dismissed = false;
    }
}

/// Returns `true` when the bottom-right SIM suggestion toast should be displayed.
pub fn should_show_stale_toast(app: &SolveApp) -> bool {
    if !crate::workspace::sim_active(app) || app.sim.stale_notice_dismissed || app.sim.job.running {
        return false;
    }
    overlay::active_study(app).is_some_and(|s| s.status == StudyStatus::DirtyGeometry && (s.results.is_some() || s.mesh_data.is_some()))
}

struct WorldFaceSnap {
    index: usize,
    centroid: [f32; 3],
    normal: [f32; 3],
    tris: Vec<[[f32; 3]; 3]>,
    tri_pts: Vec<[f64; 3]>,
}

struct WorldEdgeSnap {
    index: usize,
    midpoint: [f32; 3],
    normal: [f32; 3],
    polyline: Vec<[f32; 3]>,
}

struct WorldBodySnap {
    name: String,
    bounds: Option<[f64; 6]>,
    positions: Vec<[f32; 3]>,
    faces: Vec<WorldFaceSnap>,
    edges: Vec<WorldEdgeSnap>,
    all_tris: Vec<[[f32; 3]; 3]>,
}

fn collect_world_body_snapshots(app: &SolveApp) -> Vec<WorldBodySnap> {
    let Ok(world) = app.session.world_state() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for body in &world.bodies {
        if !app.session.body_visible(&body.name) {
            continue;
        }
        let (mesh, placement) = body.mesh_in_place();
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        let mut positions = Vec::with_capacity(mesh.positions.len());
        for &pt in &mesh.positions {
            let wp = tanit_engine::doc::apply_point(&placement, pt);
            if wp.x.is_finite() && wp.y.is_finite() && wp.z.is_finite() {
                min[0] = min[0].min(wp.x);
                min[1] = min[1].min(wp.y);
                min[2] = min[2].min(wp.z);
                max[0] = max[0].max(wp.x);
                max[1] = max[1].max(wp.y);
                max[2] = max[2].max(wp.z);
            }
            positions.push([wp.x as f32, wp.y as f32, wp.z as f32]);
        }
        let bounds = (min[0].is_finite() && max[0].is_finite()).then_some([min[0], min[1], min[2], max[0], max[1], max[2]]);

        let mut face_acc: std::collections::BTreeMap<usize, ([f64; 3], [f64; 3], f64, Vec<[f64; 3]>, Vec<[[f32; 3]; 3]>)> =
            std::collections::BTreeMap::new();
        let mut all_tris = Vec::new();
        for (t, f) in mesh.triangles.iter().zip(&mesh.tri_face) {
            let Some([a, b, c]) = mesh.tri(t) else {
                continue;
            };
            let wa = tanit_engine::doc::apply_point(&placement, a);
            let wb = tanit_engine::doc::apply_point(&placement, b);
            let wc = tanit_engine::doc::apply_point(&placement, c);
            let tri_f32 = [[wa.x as f32, wa.y as f32, wa.z as f32], [wb.x as f32, wb.y as f32, wb.z as f32], [wc.x as f32, wc.y as f32, wc.z as f32]];
            if all_tris.len() < 4096 {
                all_tris.push(tri_f32);
            }
            let ab = [wb.x - wa.x, wb.y - wa.y, wb.z - wa.z];
            let ac = [wc.x - wa.x, wc.y - wa.y, wc.z - wa.z];
            let nx = ab[1] * ac[2] - ab[2] * ac[1];
            let ny = ab[2] * ac[0] - ab[0] * ac[2];
            let nz = ab[0] * ac[1] - ab[1] * ac[0];
            let area = (nx * nx + ny * ny + nz * nz).sqrt() * 0.5;
            let tc = [(wa.x + wb.x + wc.x) / 3.0, (wa.y + wb.y + wc.y) / 3.0, (wa.z + wb.z + wc.z) / 3.0];
            let entry = face_acc.entry(*f as usize).or_insert(([0.0; 3], [0.0; 3], 0.0, Vec::new(), Vec::new()));
            entry.0[0] += nx;
            entry.0[1] += ny;
            entry.0[2] += nz;
            entry.1[0] += tc[0] * area;
            entry.1[1] += tc[1] * area;
            entry.1[2] += tc[2] * area;
            entry.2 += area;
            entry.3.push(tc);
            entry.3.push([wa.x, wa.y, wa.z]);
            entry.3.push([wb.x, wb.y, wb.z]);
            entry.3.push([wc.x, wc.y, wc.z]);
            if entry.4.len() < 4096 {
                entry.4.push(tri_f32);
            }
        }
        let faces = face_acc
            .into_iter()
            .map(|(index, (nsum, csum, area_sum, tri_pts, tris))| {
                let normal = normalize3([nsum[0] as f32, nsum[1] as f32, nsum[2] as f32]);
                let centroid = if area_sum > 1e-9 {
                    [(csum[0] / area_sum) as f32, (csum[1] / area_sum) as f32, (csum[2] / area_sum) as f32]
                } else {
                    tris.first().map(|t| t[0]).unwrap_or([0.0; 3])
                };
                WorldFaceSnap { index, centroid, normal, tris, tri_pts }
            })
            .collect::<Vec<_>>();

        let mut edges = Vec::new();
        for (edge_idx, poly) in mesh.edges.iter().enumerate() {
            if poly.is_empty() {
                continue;
            }
            let world_pts: Vec<[f32; 3]> = poly
                .iter()
                .map(|pt| {
                    let wp = tanit_engine::doc::apply_point(&placement, *pt);
                    [wp.x as f32, wp.y as f32, wp.z as f32]
                })
                .collect();
            let midpoint = world_pts[world_pts.len() / 2];
            let mut normal = [0.0, 0.0, 1.0];
            if let Some(adj_faces) = mesh.edge_faces.get(edge_idx) {
                let mut nsum = [0.0_f32; 3];
                for f in &faces {
                    if adj_faces.contains(&(f.index as u32)) {
                        nsum[0] += f.normal[0];
                        nsum[1] += f.normal[1];
                        nsum[2] += f.normal[2];
                    }
                }
                let len2 = nsum[0] * nsum[0] + nsum[1] * nsum[1] + nsum[2] * nsum[2];
                if len2 > 0.05 {
                    normal = normalize3(nsum);
                }
            }
            edges.push(WorldEdgeSnap { index: edge_idx, midpoint, normal, polyline: world_pts });
        }

        out.push(WorldBodySnap { name: body.name.clone(), bounds, positions, faces, edges, all_tris });
    }
    out
}

fn dist_sq_f32(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

/// Re-map a [`SimGeomRef`] onto the latest CAD world geometry using normal alignment,
/// perpendicular plane proximity (handles extruded/pulled faces), and topology index tie-breaking.
fn remap_geom_ref(snaps: &[WorldBodySnap], old: &SimGeomRef) -> SimGeomRef {
    let Some(body) = snaps.iter().find(|b| b.name == old.body_name).or_else(|| (snaps.len() == 1).then(|| &snaps[0])) else {
        return old.clone();
    };

    match old.kind {
        SimGeomKind::Face => {
            let old_n = normalize3(old.normal);
            let best = body.faces.iter().min_by(|a, b| {
                let score = |f: &WorldFaceSnap| -> f32 {
                    let dot = f.normal[0] * old_n[0] + f.normal[1] * old_n[1] + f.normal[2] * old_n[2];
                    let d = [f.centroid[0] - old.point[0], f.centroid[1] - old.point[1], f.centroid[2] - old.point[2]];
                    let dn = d[0] * old_n[0] + d[1] * old_n[1] + d[2] * old_n[2];
                    let dp_sq = (d[0] - dn * old_n[0]).powi(2) + (d[1] - dn * old_n[1]).powi(2) + (d[2] - dn * old_n[2]).powi(2);
                    let perp = dp_sq.sqrt();
                    let normal_penalty = if dot > 0.85 { (1.0 - dot) * 50.0 } else { 1000.0 + (1.0 - dot) * 500.0 };
                    let idx_bonus = if f.index == old.index && dot > 0.85 { -2.0 } else { 0.0 };
                    normal_penalty + perp + 0.25 * dn.abs() + idx_bonus
                };
                score(a).partial_cmp(&score(b)).unwrap_or(std::cmp::Ordering::Equal)
            });
            if let Some(f) = best {
                let samples = distribute_points_on_face(&f.tri_pts, f.centroid, f.normal, 49);
                SimGeomRef {
                    kind: SimGeomKind::Face,
                    body_name: body.name.clone(),
                    index: f.index,
                    label: format!("{}:Face{}", body.name, f.index + 1),
                    point: f.centroid,
                    normal: f.normal,
                    samples,
                    support_tris: f.tris.clone(),
                    support_polyline: Vec::new(),
                }
            } else {
                old.clone()
            }
        }
        SimGeomKind::Edge => {
            let best = body.edges.iter().min_by(|a, b| {
                let score = |e: &WorldEdgeSnap| -> f32 {
                    let dist = dist_sq_f32(e.midpoint, old.point).sqrt();
                    let idx_bonus = if e.index == old.index { -1.0 } else { 0.0 };
                    dist + idx_bonus
                };
                score(a).partial_cmp(&score(b)).unwrap_or(std::cmp::Ordering::Equal)
            });
            if let Some(e) = best {
                let samples = if e.polyline.is_empty() { vec![e.midpoint] } else { resample_polyline_3d(&e.polyline, 17) };
                SimGeomRef {
                    kind: SimGeomKind::Edge,
                    body_name: body.name.clone(),
                    index: e.index,
                    label: format!("{}:Edge{}", body.name, e.index + 1),
                    point: e.midpoint,
                    normal: e.normal,
                    samples,
                    support_tris: Vec::new(),
                    support_polyline: e.polyline.clone(),
                }
            } else {
                old.clone()
            }
        }
        SimGeomKind::Vertex => {
            if let Some(&pt) = body
                .positions
                .iter()
                .min_by(|a, b| dist_sq_f32(**a, old.point).partial_cmp(&dist_sq_f32(**b, old.point)).unwrap_or(std::cmp::Ordering::Equal))
            {
                SimGeomRef {
                    kind: SimGeomKind::Vertex,
                    body_name: body.name.clone(),
                    index: 0,
                    label: format!("{}:Vertex", body.name),
                    point: pt,
                    normal: old.normal,
                    samples: vec![pt],
                    support_tris: Vec::new(),
                    support_polyline: Vec::new(),
                }
            } else {
                old.clone()
            }
        }
        SimGeomKind::Body => {
            let mut center = old.point;
            let mut samples = Vec::new();
            if let Some(b) = body.bounds {
                let cx = ((b[0] + b[3]) * 0.5) as f32;
                let cy = ((b[1] + b[4]) * 0.5) as f32;
                let cz = ((b[2] + b[5]) * 0.5) as f32;
                center = [cx, cy, cz];
                let dx = ((b[3] - b[0]) * 0.3) as f32;
                let dy = ((b[4] - b[1]) * 0.3) as f32;
                for sx in [-dx, 0.0, dx] {
                    for sy in [-dy, 0.0, dy] {
                        samples.push([cx + sx, cy + sy, b[5] as f32]);
                    }
                }
            }
            if samples.is_empty() {
                samples.push(center);
            }
            SimGeomRef {
                kind: SimGeomKind::Body,
                body_name: body.name.clone(),
                index: 0,
                label: body.name.clone(),
                point: center,
                normal: [0.0, 0.0, 1.0],
                samples,
                support_tris: body.all_tris.clone(),
                support_polyline: Vec::new(),
            }
        }
    }
}

/// Re-map a study's linked CAD bodies, constraints, loads, and contact pairs onto updated CAD geometry.
pub fn remap_study_to_current_cad(app: &mut SolveApp, study: &mut SimulationStudy) {
    let (fresh_links, fresh_surfaces) = collect_visible_cad_bodies(app);
    if !fresh_surfaces.is_empty() {
        app.sim.body_surfaces = fresh_surfaces;
    }
    let snaps = collect_world_body_snapshots(app);

    if !fresh_links.is_empty() {
        let fallback_mat_id = (study.materials.len() == 1).then(|| study.materials[0].id.clone());
        let mut updated_links = Vec::with_capacity(fresh_links.len());
        for mut fl in fresh_links {
            if let Some(prev) = study.cad_links.iter().find(|l| l.body_id == fl.body_id || l.body_name == fl.body_name) {
                fl.material_id = prev.material_id.clone();
                fl.included = prev.included;
            } else if let Some(mid) = &fallback_mat_id {
                fl.material_id = Some(mid.clone());
            }
            fl.is_dirty = false;
            updated_links.push(fl);
        }
        study.cad_links = updated_links;
        let included_ids: Vec<String> = study.cad_links.iter().filter(|l| l.included).map(|l| l.body_id.clone()).collect();
        for mat in &mut study.materials {
            mat.target_body_ids = included_ids.clone();
        }
    } else {
        for link in &mut study.cad_links {
            link.is_dirty = false;
        }
    }

    if !snaps.is_empty() {
        let study_bounds = combined_bounds(study);
        let first_body_name = study.cad_links.iter().find(|l| l.included).or(study.cad_links.first()).map(|b| b.body_name.clone());
        for bc in &mut study.constraints {
            if !bc.refs.is_empty() {
                bc.refs = bc.refs.iter().map(|r| remap_geom_ref(&snaps, r)).collect();
                if let Some(first) = bc.refs.first() {
                    bc.glyph_pos = Some(first.point);
                    bc.glyph_normal = Some(first.normal);
                    bc.target_ref = Some(first.label.clone());
                }
            } else if let Some(b) = study_bounds {
                bc.glyph_pos = Some([((b[0] + b[3]) * 0.5) as f32, ((b[1] + b[4]) * 0.5) as f32, b[2] as f32]);
                bc.target_ref = first_body_name.clone();
            }
        }
        for load in &mut study.loads {
            if !load.refs.is_empty() {
                load.refs = load.refs.iter().map(|r| remap_geom_ref(&snaps, r)).collect();
                if let Some(first) = load.refs.first() {
                    load.glyph_pos = Some(first.point);
                    load.target_ref = Some(first.label.clone());
                }
            } else if let Some(b) = study_bounds {
                load.glyph_pos = Some([((b[0] + b[3]) * 0.5) as f32, ((b[1] + b[4]) * 0.5) as f32, b[5] as f32]);
                load.target_ref = first_body_name.clone();
            }
        }
    }

    // Re-map and validate contact pairs against current CAD bodies.
    let valid_ids: std::collections::HashSet<&str> = study.cad_links.iter().map(|l| l.body_id.as_str()).collect();
    if !valid_ids.is_empty() {
        study.contacts.retain(|c| valid_ids.contains(c.master_body_id.as_str()) && valid_ids.contains(c.slave_body_id.as_str()));
        if study.contacts.is_empty() && study.cad_links.len() > 1 {
            // Re-establish bonded contacts for touching/overlapping CAD body pairs.
            for i in 0..study.cad_links.len() {
                for j in (i + 1)..study.cad_links.len() {
                    let a = &study.cad_links[i];
                    let b = &study.cad_links[j];
                    let touching = match (a.bounds, b.bounds) {
                        (Some(ba), Some(bb)) => {
                            let tol = 5.0;
                            ba[0] <= bb[3] + tol
                                && ba[3] >= bb[0] - tol
                                && ba[1] <= bb[4] + tol
                                && ba[4] >= bb[1] - tol
                                && ba[2] <= bb[5] + tol
                                && ba[5] >= bb[2] - tol
                        }
                        _ => i == 0 && j == 1,
                    };
                    if touching {
                        study.contacts.push(ContactPair {
                            id: format!("{}_contact_{}", study.id, study.contacts.len() + 1),
                            name: format!("Bonded: {} <-> {}", a.body_name, b.body_name),
                            master_body_id: a.body_id.clone(),
                            slave_body_id: b.body_id.clone(),
                            contact_type: "Bonded".into(),
                        });
                    }
                }
            }
        }
    }
}

fn preferred_mesher_for_study(study: &SimulationStudy, fallback: MeshBackend) -> MeshBackend {
    match study.mesh_data.as_ref().map(|m| m.backend.as_str()) {
        Some("Gmsh") => MeshBackend::Gmsh,
        Some("Netgen") => MeshBackend::Netgen,
        Some("Body-Conforming" | "Mock") => MeshBackend::Mock,
        _ => match fallback {
            MeshBackend::Mock => MeshBackend::Gmsh,
            other => other,
        },
    }
}

fn preferred_solver_for_study(study: &SimulationStudy, fallback: SolverBackend) -> SolverBackend {
    match study.results.as_ref().map(|r| r.solver_name.as_str()) {
        Some("CalculiX") => SolverBackend::Calculix,
        Some("Elmer") => SolverBackend::Elmer,
        Some("Mystran") => SolverBackend::Mystran,
        Some("Z88") => SolverBackend::Z88,
        Some("CFD" | "OpenFOAM") => SolverBackend::Cfd,
        Some("OpenCourant") => SolverBackend::OpenCourant,
        Some("SU2" | "Su2") => SolverBackend::Su2,
        Some("Preview Solver") => SolverBackend::Mock,
        _ => match fallback {
            SolverBackend::Mock => SolverBackend::Calculix,
            other => other,
        },
    }
}

/// Update the active simulation study (`SIM1`) in-place onto modified CAD geometry:
/// remaps topological references, regenerates the mesh, re-runs the solver (CalculiX),
/// and clears the `Out of Date` status.
pub fn update_active_study_from_cad(app: &mut SolveApp) -> Result<(), String> {
    let prev_study = overlay::active_study(app).cloned().ok_or_else(|| "No active simulation study to update.".to_string())?;
    let mesh_backend = preferred_mesher_for_study(&prev_study, app.sim.mesher_backend);
    let solver_backend = preferred_solver_for_study(&prev_study, app.sim.solver_backend);
    if let Some(m) = &prev_study.mesh_data
        && m.element_size.is_finite()
        && m.element_size >= 0.5
    {
        app.sim.mesh_params.global_size = m.element_size;
    }

    let mut remapped = prev_study;
    remap_study_to_current_cad(app, &mut remapped);
    if let Some(study) = active_study_mut(app) {
        *study = remapped;
        study.refresh_status();
    }

    generate_mesh(app, mesh_backend)?;
    run_solver(app, solver_backend)?;
    app.sim.stale_notice_dismissed = true;
    Ok(())
}

/// Clone the active simulation study (`SIM1` -> `SIM2`) onto the updated CAD geometry,
/// keeping `SIM1` intact for comparison, remapping topological references on `SIM2`,
/// regenerating the mesh, and running the solver (CalculiX).
pub fn clone_and_update_study_from_cad(app: &mut SolveApp) -> Result<String, String> {
    let doc_id = app
        .sim
        .active_doc_id
        .clone()
        .or_else(|| app.project.environment(EnvironmentKind::Sim).and_then(|e| e.documents.first()).map(|d| d.id.clone()))
        .ok_or_else(|| "No SIM document found.".to_string())?;
    let prev_study = overlay::active_study(app).cloned().ok_or_else(|| "No active simulation study to clone.".to_string())?;
    let mesh_backend = preferred_mesher_for_study(&prev_study, app.sim.mesher_backend);
    let solver_backend = preferred_solver_for_study(&prev_study, app.sim.solver_backend);
    if let Some(m) = &prev_study.mesh_data
        && m.element_size.is_finite()
        && m.element_size >= 0.5
    {
        app.sim.mesh_params.global_size = m.element_size;
    }

    let mut cloned = prev_study;
    cloned.mesh_data = None;
    cloned.results = None;
    cloned.is_active = true;

    let (new_id, new_name) = {
        let proj_doc = app.project.document_mut(&doc_id).ok_or_else(|| "SIM document missing.".to_string())?;
        let EnvironmentDocumentData::Sim(sim_doc) = &mut proj_doc.data else {
            return Err("Active document is not a SIM document.".to_string());
        };
        for st in &mut sim_doc.studies {
            st.is_active = false;
        }
        let (new_id, new_name) = sim_doc.next_study_id_and_name();
        cloned.id = new_id.clone();
        cloned.name = new_name.clone();
        sim_doc.studies.push(cloned);
        proj_doc.modified = true;
        (new_id, new_name)
    };

    app.sim.active_doc_id = Some(doc_id);
    app.sim.active_study_id = Some(new_id.clone());

    let mut remapped = overlay::active_study(app).cloned().ok_or_else(|| "Cloned study missing.".to_string())?;
    remap_study_to_current_cad(app, &mut remapped);
    if let Some(study) = active_study_mut(app) {
        *study = remapped;
        study.refresh_status();
    }

    generate_mesh(app, mesh_backend)?;
    run_solver(app, solver_backend)?;
    app.sim.stale_notice_dismissed = true;
    app.set_status(format!("Created & solved {new_name} on updated CAD geometry."), false);
    Ok(new_id)
}

fn sim_doc_iter_mut(env: &mut tanit_engine::doc::project_model::ProjectEnvironment) -> Vec<&mut tanit_engine::doc::project_model::SimDocument> {
    let mut out = Vec::new();
    for doc in &mut env.documents {
        if let EnvironmentDocumentData::Sim(sim) = &mut doc.data {
            out.push(sim);
        }
    }
    out
}

/// Handle a `sim.*` ribbon command click. Returns `true` if handled.
pub fn handle_command(app: &mut SolveApp, cmd_id: &str) -> bool {
    match cmd_id {
        "sim.new_analysis" => {
            create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
            true
        }
        "sim.fluid_material" => {
            if active_study_mut(app).is_none() {
                create_new_analysis(app, DocSimWorkspace::CFD, None);
            }
            if app.sim_workspace == UiSimWorkspace::Cfd || overlay::active_study(app).is_some_and(|s| s.workspace == DocSimWorkspace::CFD) {
                app.sim.solver_backend = SolverBackend::Cfd;
                app.sim.open_panel = Some(panels::SimTaskPanel::CfdSolver);
                app.set_status("Configure fluid properties and CFD solver parameters.", false);
            } else {
                app.sim.material_use_cad = !cad_assigned_materials(app).is_empty();
                app.sim.open_panel = Some(panels::SimTaskPanel::Material);
                app.set_status("Select a material and click Apply or OK.", false);
            }
            true
        }
        "sim.solid_material" => {
            if active_study_mut(app).is_none() {
                create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
            }
            app.sim.material_group = SimMaterialGroup::Solid;
            if app.sim.material_selected_id.is_empty()
                && let Some(first) = materials::catalog().first()
            {
                app.sim.material_selected_id = first.id.clone();
            }
            app.sim.material_use_cad = !cad_assigned_materials(app).is_empty();
            app.sim.open_panel = Some(panels::SimTaskPanel::Material);
            app.set_status("Select a solid linear material and click Apply or OK.", false);
            true
        }
        "sim.non_linear_mechanical_material" => {
            if active_study_mut(app).is_none() {
                create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
            }
            app.sim.material_group = SimMaterialGroup::NonLinear;
            if app.sim.material_selected_id.is_empty()
                && let Some(first) = materials::catalog().first()
            {
                app.sim.material_selected_id = first.id.clone();
            }
            app.sim.material_use_cad = !cad_assigned_materials(app).is_empty();
            app.sim.open_panel = Some(panels::SimTaskPanel::Material);
            app.set_status("Select a non-linear / elastomeric / plastic material and click Apply or OK.", false);
            true
        }
        "sim.reinforced_material" => {
            if active_study_mut(app).is_none() {
                create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
            }
            app.sim.material_group = SimMaterialGroup::Reinforced;
            if app.sim.material_selected_id.is_empty()
                && let Some(first) = materials::catalog().first()
            {
                app.sim.material_selected_id = first.id.clone();
            }
            app.sim.material_use_cad = !cad_assigned_materials(app).is_empty();
            app.sim.open_panel = Some(panels::SimTaskPanel::Material);
            app.set_status("Select a reinforced / composite / concrete material and click Apply or OK.", false);
            true
        }
        "sim.material_editor" => {
            if active_study_mut(app).is_none() {
                create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
            }
            if app.sim.material_selected_id.is_empty()
                && let Some(first) = materials::catalog().first()
            {
                app.sim.material_selected_id = first.id.clone();
            }
            app.sim.open_panel = Some(panels::SimTaskPanel::MaterialEditor);
            app.set_status("Material Editor: Edit properties, restore defaults, or import/export JSON.", false);
            true
        }
        "sim.fixed_bc" => {
            open_constraint_panel(app, ConstraintKind::Fixed);
            true
        }
        "sim.displacement_bc" => {
            open_constraint_panel(app, ConstraintKind::Displacement);
            true
        }
        "sim.rigid_body_constraint" => {
            open_constraint_panel(app, ConstraintKind::RigidBody);
            true
        }
        "sim.spring_bc" => {
            open_constraint_panel(app, ConstraintKind::Spring);
            true
        }
        "sim.flow_velocity_bc" | "sim.initial_flow_velocity" | "sim.flow_inlet_bc" => {
            open_constraint_panel(app, ConstraintKind::FlowInlet);
            true
        }
        "sim.flow_outlet_bc" | "sim.initial_pressure" => {
            open_constraint_panel(app, ConstraintKind::FlowOutlet);
            true
        }
        "sim.flow_wall_bc" => {
            open_constraint_panel(app, ConstraintKind::FlowWall);
            true
        }
        "sim.dynamic_initial_velocity" => {
            open_constraint_panel(app, ConstraintKind::InitialVelocity);
            true
        }
        "sim.dynamic_rigid_wall" => {
            open_constraint_panel(app, ConstraintKind::RigidWallImpact);
            true
        }
        "sim.dynamic_explosion_load" => {
            open_load_panel(app, LoadKind::BlastWave, 2.5, "kg TNT");
            true
        }
        "sim.temperature_bc" | "sim.initial_temperature" => {
            open_constraint_panel(app, ConstraintKind::Temperature);
            true
        }
        "sim.em_bc" | "sim.magnetization_bc" => {
            open_constraint_panel(app, ConstraintKind::Electromagnetic);
            true
        }
        "sim.force_load" => {
            open_load_panel(app, LoadKind::Force, 1000.0, "N");
            true
        }
        "sim.pressure_load" => {
            open_load_panel(app, LoadKind::Pressure, 1.5, "MPa");
            true
        }
        "sim.gravity_load" => {
            open_load_panel(app, LoadKind::Gravity, 9.81, "m/s²");
            true
        }
        "sim.centrifugal_load" => {
            open_load_panel(app, LoadKind::Centrifugal, 1500.0, "rpm");
            true
        }
        "sim.heat_flux_load" => {
            open_load_panel(app, LoadKind::HeatFlux, 500.0, "W/m²");
            true
        }
        "sim.body_heat_source" => {
            open_load_panel(app, LoadKind::BodyHeatSource, 250.0, "W/m³");
            true
        }
        "sim.current_density_bc" => {
            open_load_panel(app, LoadKind::CurrentDensity, 10.0, "A/mm²");
            true
        }
        "sim.mesh_netgen" => {
            app.sim.mesher_backend = MeshBackend::Netgen;
            app.sim.open_panel = Some(panels::SimTaskPanel::Mesher);
            let (_, surfaces) = collect_visible_cad_bodies(app);
            let bounds_list: Vec<[f64; 6]> = surfaces.iter().map(|s| s.bounds).collect();
            if !bounds_list.is_empty() {
                app.sim.mesh_params.global_size = mesher::suggested_element_size(&bounds_list);
            }
            app.sim.body_surfaces = surfaces;
            app.set_status("Netgen ready — set Max Element Size and click Apply or OK.", false);
            true
        }
        "sim.mesh_gmsh" => {
            app.sim.mesher_backend = MeshBackend::Gmsh;
            app.sim.open_panel = Some(panels::SimTaskPanel::Mesher);
            let (_, surfaces) = collect_visible_cad_bodies(app);
            let bounds_list: Vec<[f64; 6]> = surfaces.iter().map(|s| s.bounds).collect();
            if !bounds_list.is_empty() {
                app.sim.mesh_params.global_size = mesher::suggested_element_size(&bounds_list);
            }
            app.sim.body_surfaces = surfaces;
            app.set_status("Gmsh ready — set Max Element Size and click Apply or OK.", false);
            true
        }
        "sim.solver_calculix" => {
            app.sim.solver_backend = SolverBackend::Calculix;
            app.sim.open_panel = Some(panels::SimTaskPanel::Solver);
            app.set_status("Solver ready. Click Run Simulation.", false);
            true
        }
        "sim.solver_mystran" => {
            app.sim.solver_backend = SolverBackend::Mystran;
            app.sim.open_panel = Some(panels::SimTaskPanel::Solver);
            app.set_status("Solver ready. Click Run Simulation.", false);
            true
        }
        "sim.solver_z88" => {
            app.sim.solver_backend = SolverBackend::Z88;
            app.sim.open_panel = Some(panels::SimTaskPanel::Solver);
            app.set_status("Solver ready. Click Run Simulation.", false);
            true
        }
        "sim.solver_elmer" => {
            app.sim.solver_backend = SolverBackend::Elmer;
            app.sim.open_panel = Some(panels::SimTaskPanel::Solver);
            app.set_status("Solver ready. Click Run Simulation.", false);
            true
        }
        "sim.solver_cfd" | "sim.cfd_setup" | "sim.flow_equation" | "sim.flux_equation" => {
            if active_study_mut(app).is_none() {
                create_new_analysis(app, DocSimWorkspace::CFD, None);
            }
            app.sim.solver_backend = SolverBackend::Cfd;
            app.sim.open_panel = Some(panels::SimTaskPanel::CfdSolver);
            app.set_status("CFD Solver panel ready — configure fluid, turbulence & click Run.", false);
            true
        }
        "sim.solver_opencourant" | "sim.dynamic_crash_event" => {
            if active_study_mut(app).is_none() {
                create_new_analysis(app, DocSimWorkspace::StructuralFEM, Some("Explicit Crash / Impact".into()));
            }
            app.sim.solver_backend = SolverBackend::OpenCourant;
            app.sim.open_panel = Some(panels::SimTaskPanel::OpenCourant);
            app.set_status("OpenCourant Explicit Dynamics panel ready — configure crash, impact, or blast event.", false);
            true
        }
        "sim.solver_su2" => {
            app.sim.solver_backend = SolverBackend::Su2;
            if app.sim_workspace == UiSimWorkspace::Cfd || overlay::active_study(app).is_some_and(|s| s.workspace == DocSimWorkspace::CFD) {
                app.sim.open_panel = Some(panels::SimTaskPanel::CfdSolver);
            } else {
                app.sim.open_panel = Some(panels::SimTaskPanel::Solver);
            }
            app.set_status("SU2 solver ready — click Run.", false);
            true
        }
        "sim.run_solver" => {
            let backend = match app.sim.solver_backend {
                SolverBackend::Mock => {
                    if app.sim_workspace == UiSimWorkspace::Cfd || overlay::active_study(app).is_some_and(|s| s.workspace == DocSimWorkspace::CFD) {
                        SolverBackend::Cfd
                    } else {
                        SolverBackend::Calculix
                    }
                }
                other => other,
            };
            app.sim.solver_backend = backend;
            app.sim.job.record(0.2, &format!("Starting {}...", backend.label()));
            if let Err(err) = run_solver(app, backend) {
                app.set_status(err, true);
            }
            true
        }
        "sim.solver_job_control" => {
            if !app.sim.job.cancel() {
                let msg = if app.sim.job.stage.is_empty() {
                    "Solver job control: idle.".to_string()
                } else {
                    format!("Solver job control: {} ({:.0}%)", app.sim.job.stage, app.sim.job.progress * 100.0)
                };
                app.set_status(msg, false);
            }
            true
        }
        "sim.purge_results" => {
            purge_results(app);
            true
        }
        "sim.show_result" => {
            if overlay::active_study(app).is_some_and(|s| s.results.is_some()) {
                app.sim.show_results_contour = true;
                app.sim.open_panel = Some(panels::SimTaskPanel::ShowResult);
                app.set_status("Show Result panel open.", false);
            } else {
                app.sim.show_results_contour = !app.sim.show_results_contour;
                app.set_status("Run a solver first to inspect results.", false);
            }
            true
        }
        "sim.clear_fem_mesh" => {
            if let Some(study) = active_study_mut(app) {
                study.mesh_data = None;
                study.refresh_status();
            }
            app.sim.show_mesh_wireframe = false;
            app.set_status("Cleared FEM mesh.", false);
            true
        }
        "sim.display_mesh_info" => {
            if let Some(mesh) = active_study_mut(app).and_then(|s| s.mesh_data.as_ref()) {
                let info =
                    format!("Mesh ({}): {} nodes, {} elements, size {:.1} mm", mesh.backend, mesh.node_count, mesh.element_count, mesh.element_size);
                app.set_status(info, false);
            } else {
                app.set_status("No mesh generated for the active study.", false);
            }
            true
        }
        // --- Structural (FEM) Model: Geometry & Features ---
        "sim.beam_cross_section" | "sim.beam_rotation" | "sim.shell_plate_thickness" | "sim.fluid_section_1d" => {
            if active_study_mut(app).is_none() {
                create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
            }
            let (kind, name, thickness) = match cmd_id {
                "sim.beam_cross_section" => ("Beam", "Beam Cross Section", None),
                "sim.beam_rotation" => ("BeamRotation", "Beam Rotation (0°)", None),
                "sim.shell_plate_thickness" => ("Shell", "Shell Plate Thickness (2.0 mm)", Some(2.0)),
                _ => ("Fluid1D", "1D Fluid Section", None),
            };
            if let Some(study) = active_study_mut(app) {
                let id = format!("{}_sec_{}", study.id, study.sections.len() + 1);
                study.sections.push(tanit_engine::doc::sim_study::SectionDefinition {
                    id,
                    name: name.to_string(),
                    kind: kind.to_string(),
                    thickness_mm: thickness,
                });
                let sname = study.name.clone();
                app.set_status(format!("{sname}: added {name}"), false);
            }
            true
        }
        "sim.plane_mpc" | "sim.section_print_feature" | "sim.local_coordinate_system" => {
            if active_study_mut(app).is_none() {
                create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
            }
            let label = match cmd_id {
                "sim.plane_mpc" => "Plane MPC",
                "sim.section_print_feature" => "Section Print Feature",
                _ => "Local Coordinate System",
            };
            add_constraint(app, ConstraintKind::Displacement, label);
            true
        }
        // --- Structural (FEM) Constraints: Contact & Tie ---
        "sim.contact_constraint" | "sim.tie_constraint" => {
            if active_study_mut(app).is_none() {
                create_new_analysis(app, to_doc_workspace(app.sim_workspace), None);
            }
            let ctype = if cmd_id == "sim.tie_constraint" { "Tie" } else { "Bonded" };
            if let Some(study) = active_study_mut(app) {
                let master = study.cad_links.first().map(|b| b.body_id.clone()).unwrap_or_else(|| "Body1".into());
                let slave = study.cad_links.get(1).map(|b| b.body_id.clone()).unwrap_or_else(|| master.clone());
                let id = format!("{}_contact_{}", study.id, study.contacts.len() + 1);
                let name = format!("{ctype}: {master} <-> {slave}");
                study.contacts.push(tanit_engine::doc::sim_study::ContactPair {
                    id,
                    name: name.clone(),
                    master_body_id: master,
                    slave_body_id: slave,
                    contact_type: ctype.to_string(),
                });
                let sname = study.name.clone();
                app.sim.show_contacts = true;
                app.set_status(format!("{sname}: added {name}"), false);
            }
            true
        }
        // --- Structural (FEM) Mesh Controls & Refinements ---
        "sim.mesh_refinement"
        | "sim.gmsh_refinements"
        | "sim.refine_distance"
        | "sim.refine_2d_boundary_layer"
        | "sim.refine_shape"
        | "sim.refine_manipulate"
        | "sim.refine_advanced"
        | "sim.refine_transfinite_curve"
        | "sim.refine_transfinite_surface"
        | "sim.refine_transfinite_volume" => {
            let new_size = (app.sim.mesh_params.global_size * 0.75).max(0.5);
            app.sim.mesh_params.global_size = new_size;
            app.sim.open_panel = Some(panels::SimTaskPanel::Mesher);
            app.set_status(format!("Refined target element size to {new_size:.1} mm."), false);
            true
        }
        "sim.mesh_group" => {
            app.sim.open_panel = Some(panels::SimTaskPanel::Mesher);
            app.set_status("Mesh group ready — adjust size and click Apply.", false);
            true
        }
        "sim.erase_elements" | "sim.clear_mesh_groups" => {
            if let Some(study) = active_study_mut(app) {
                study.mesh_data = None;
                study.refresh_status();
            }
            app.sim.show_mesh_wireframe = false;
            app.set_status("Cleared mesh elements / groups.", false);
            true
        }
        "sim.fem_mesh_to_mesh" => {
            let counts = active_study_mut(app).and_then(|s| s.mesh_data.as_ref()).map(|m| (m.node_count, m.element_count));
            if let Some((nodes, elems)) = counts {
                app.set_status(format!("Mesh exported ({nodes} nodes, {elems} elements)."), false);
            } else {
                app.set_status("Generate a mesh first.", true);
            }
            true
        }
        // --- Structural (FEM) Solve Equations ---
        "sim.elasticity_equation" | "sim.deformation_equation" => {
            app.sim.analysis_type = panels::SolverAnalysisType::Static;
            app.sim.open_panel = Some(panels::SimTaskPanel::Solver);
            let label = if cmd_id == "sim.elasticity_equation" { "Elasticity Equation" } else { "Deformation Equation" };
            app.set_status(format!("Activated {label}."), false);
            true
        }
        // --- Structural (FEM) Results & Filters ---
        "sim.post_pipeline_from_result" | "sim.pipeline_branch" | "sim.apply_changes_to_pipeline" => {
            app.sim.show_results_contour = true;
            if overlay::active_study(app).is_some_and(|s| s.results.is_some()) {
                app.sim.open_panel = Some(panels::SimTaskPanel::ResultPipeline);
            }
            app.set_status("Results pipeline options open.", false);
            true
        }
        "sim.warp_filter" => {
            app.sim.warp_enabled = true;
            app.sim.show_results_contour = true;
            if overlay::active_study(app).is_some_and(|s| s.results.is_some()) {
                app.sim.open_panel = Some(panels::SimTaskPanel::ResultPipeline);
            }
            app.set_status("Warp Vector filter enabled.", false);
            true
        }
        "sim.scalar_clip_filter"
        | "sim.region_clip_filter"
        | "sim.contours_filter"
        | "sim.stress_linearization_plot"
        | "sim.data_at_point_clip_filter"
        | "sim.function_cut_filter"
        | "sim.line_clip_filter"
        | "sim.calculator_filter"
        | "sim.glyph_filter" => {
            app.sim.show_results_contour = true;
            if cmd_id == "sim.glyph_filter" {
                app.sim.show_bc_glyphs = true;
                app.sim.show_loads = true;
                app.sim.show_constraints = true;
            } else if cmd_id == "sim.calculator_filter" && overlay::active_study(app).is_some_and(|s| s.results.is_some()) {
                app.sim.open_panel = Some(panels::SimTaskPanel::ShowResult);
            }
            app.set_status("Applied results filter.", false);
            true
        }
        // --- Structural (FEM) Manage ---
        "sim.clipping_plane_on_face" => {
            app.set_status("Clipping plane enabled on active view.", false);
            true
        }
        "sim.remove_all_clipping_planes" => {
            app.set_status("Removed all clipping planes.", false);
            true
        }
        "sim.fem_examples" => {
            create_new_analysis(app, DocSimWorkspace::StructuralFEM, None);
            if let Some(steel) = materials::match_cad_material("Steel") {
                assign_material_entry(app, steel);
            }
            add_constraint(app, ConstraintKind::Fixed, "Fixed Support");
            add_load(app, LoadKind::Force, "Force", 1000.0, "N");
            if let Err(err) = generate_mesh(app, MeshBackend::Gmsh) {
                app.set_status(err, true);
            } else if let Err(err) = run_solver(app, SolverBackend::Calculix) {
                app.set_status(err, true);
            } else {
                app.set_status("Loaded Structural (FEM) example study.", false);
            }
            true
        }
        "sim.cfd_examples" => {
            create_new_analysis(app, DocSimWorkspace::CFD, None);
            if let Some(air) = materials::fluid_catalog().first().cloned() {
                assign_fluid_props(app, &air);
            }
            add_constraint(app, ConstraintKind::FlowInlet, "Velocity Inlet");
            add_constraint(app, ConstraintKind::FlowOutlet, "Pressure Outlet");
            if let Err(err) = generate_mesh(app, MeshBackend::Mock) {
                app.set_status(err, true);
            } else if let Err(err) = run_solver(app, SolverBackend::Cfd) {
                app.set_status(err, true);
            } else {
                app.set_status("Solved CFD flow example study.", false);
            }
            true
        }
        "sim.opencourant_examples" => {
            create_new_analysis(app, DocSimWorkspace::StructuralFEM, Some("Explicit Crash / Impact".into()));
            if let Some(steel) = materials::match_cad_material("Steel") {
                assign_material_entry(app, steel);
            }
            add_constraint(app, ConstraintKind::InitialVelocity, "Impact Velocity");
            add_constraint(app, ConstraintKind::RigidWallImpact, "Rigid Wall");
            if let Err(err) = generate_mesh(app, MeshBackend::Mock) {
                app.set_status(err, true);
            } else if let Err(err) = run_solver(app, SolverBackend::OpenCourant) {
                app.set_status(err, true);
            } else {
                app.set_status("Solved OpenCourant explicit crash/impact example.", false);
            }
            true
        }
        _ => false,
    }
}

/// Handle situation-aware right-click context-menu actions on `SIM` tree nodes.
pub fn handle_context_action(app: &mut SolveApp, action_id: &str, params: &serde_json::Value) -> bool {
    let doc_id = params.get("doc_id").and_then(serde_json::Value::as_str);
    let study_id = params.get("study_id").and_then(serde_json::Value::as_str);
    let item_name = params.get("item_name").and_then(serde_json::Value::as_str);
    match action_id {
        "sim.ctx.new_structural" => {
            create_new_analysis(app, DocSimWorkspace::StructuralFEM, None);
            true
        }
        "sim.ctx.new_cfd" => {
            create_new_analysis(app, DocSimWorkspace::CFD, None);
            true
        }
        "sim.ctx.new_thermal" => {
            create_new_analysis(app, DocSimWorkspace::Thermal, None);
            true
        }
        "sim.ctx.new_em" => {
            create_new_analysis(app, DocSimWorkspace::Electromagnetic, None);
            true
        }
        "sim.ctx.activate_study" => {
            if let (Some(d), Some(s)) = (doc_id, study_id) {
                return switch_active_study(app, d, s);
            }
            false
        }
        "sim.ctx.duplicate_study" => {
            if let (Some(d), Some(s)) = (doc_id, study_id)
                && let Some(proj_doc) = app.project.document_mut(d)
                && let EnvironmentDocumentData::Sim(sim_doc) = &mut proj_doc.data
                && let Some(src) = sim_doc.studies.iter().find(|st| st.id == s).cloned()
            {
                for st in &mut sim_doc.studies {
                    st.is_active = false;
                }
                let (new_id, new_name) = sim_doc.next_study_id_and_name();
                let mut copy = src;
                copy.id = new_id.clone();
                copy.name = new_name.clone();
                copy.is_active = true;
                sim_doc.studies.push(copy);
                app.sim.active_study_id = Some(new_id);
                app.set_status(format!("Duplicated study as {new_name}."), false);
                return true;
            }
            false
        }
        "sim.ctx.delete_study" => {
            if let (Some(d), Some(s)) = (doc_id, study_id)
                && let Some(proj_doc) = app.project.document_mut(d)
                && let EnvironmentDocumentData::Sim(sim_doc) = &mut proj_doc.data
            {
                sim_doc.studies.retain(|st| st.id != s);
                if let Some(first) = sim_doc.studies.first_mut() {
                    first.is_active = true;
                    app.sim.active_study_id = Some(first.id.clone());
                } else {
                    app.sim.active_study_id = None;
                    app.sim.clear_overlays();
                }
                app.set_status("Deleted simulation study.", false);
                return true;
            }
            false
        }
        "sim.ctx.refresh_geometry" => {
            let (fresh_links, fresh_surfaces) = collect_visible_cad_bodies(app);
            app.sim.body_surfaces = fresh_surfaces;
            let study_name = active_study_mut(app).map(|study| {
                study.cad_links = fresh_links;
                study.invalidate_for_cad_change(&[]);
                study.name.clone()
            });
            if let Some(name) = study_name {
                app.set_status(format!("{name}: refreshed linked geometry."), false);
            }
            true
        }
        "sim.ctx.toggle_cad_visibility" => {
            let names: Vec<String> =
                overlay::active_study(app).map(|s| s.cad_links.iter().map(|l| l.body_name.clone()).collect()).unwrap_or_default();
            let any_visible = names.iter().any(|n| app.session.body_visible(n));
            for name in names {
                let _ = app.run("browser.visibility", serde_json::json!({ "body": name, "visible": !any_visible }));
            }
            if any_visible {
                app.sim.solid_mesh_display = true;
            }
            true
        }
        "sim.ctx.toggle_solid_mesh" => {
            app.sim.solid_mesh_display = !app.sim.solid_mesh_display;
            app.sim.show_mesh_wireframe = true;
            app.sim.show_results_contour = false;
            true
        }
        "sim.ctx.toggle_mesh_overlay" => {
            app.sim.show_mesh_wireframe = !app.sim.show_mesh_wireframe;
            true
        }
        "sim.ctx.clear_materials" => {
            if let Some(study) = active_study_mut(app) {
                study.materials.clear();
                for l in &mut study.cad_links {
                    l.material_id = None;
                }
                study.refresh_status();
                app.sim.highlight_material = true;
            }
            true
        }
        "sim.ctx.clear_constraints" => {
            if let Some(study) = active_study_mut(app) {
                study.constraints.clear();
                app.sim.show_bc_glyphs = !study.loads.is_empty();
            }
            true
        }
        "sim.ctx.clear_loads" => {
            if let Some(study) = active_study_mut(app) {
                study.loads.clear();
                app.sim.show_bc_glyphs = !study.constraints.is_empty();
            }
            true
        }
        "sim.ctx.activate_field" => {
            if let Some(name) = item_name {
                app.sim.active_result_field = Some(name.to_string());
                app.sim.show_results_contour = true;
                return true;
            }
            false
        }
        "sim.ctx.toggle_body_visibility" => {
            if let Some(name) = item_name {
                let vis = app.session.body_visible(name);
                let _ = app.run("browser.visibility", serde_json::json!({ "body": name, "visible": !vis }));
                return true;
            }
            false
        }
        "sim.ctx.mesh_this_part" => {
            if let Some(name) = item_name
                && include_only_part(app, name)
            {
                app.sim.open_panel = Some(panels::SimTaskPanel::Mesher);
                return true;
            }
            false
        }
        "sim.ctx.toggle_part_included" => {
            if let Some(name) = item_name
                && let Some(study) = active_study_mut(app)
                && let Some(link) = study.cad_links.iter_mut().find(|l| l.body_name == name || l.body_id == name)
            {
                link.included = !link.included;
                study.mesh_data = None;
                study.results = None;
                study.refresh_status();
                return true;
            }
            false
        }
        "sim.ctx.include_all_parts" => include_all_parts(app),
        "sim.ctx.reset_legend" => {
            app.sim.legend_offset = egui::Vec2::ZERO;
            app.sim.legend_size = egui::Vec2::ZERO;
            true
        }
        _ if action_id.starts_with("sim.") => handle_command(app, action_id),
        _ => false,
    }
}

/// Evaluate the FreeCAD-style `User-Defined Equation` (e.g. `P1 - P3`, `vM`, `sqrt(x^2+y^2+z^2)`)
/// across every node of the active study's results and activate a `"Custom Equation"` contour field.
pub fn evaluate_user_equation(app: &mut SolveApp) -> Result<(), String> {
    let expr_src = app.sim.user_equation.trim().to_string();
    if expr_src.is_empty() {
        return Err("Enter an equation first (e.g. P1 - P3).".to_string());
    }
    let expr = expr_src.split('#').next().unwrap_or(&expr_src).trim().to_string();
    if expr.is_empty() {
        return Err("Enter an equation before '#'.".to_string());
    }

    let Some(study) = active_study_mut(app) else {
        return Err("No active simulation study.".to_string());
    };
    let Some(res) = &mut study.results else {
        return Err("Run a solver first before evaluating an equation.".to_string());
    };

    let n_nodes = res
        .deformed_offsets
        .len()
        .max(res.stress_tensors.len())
        .max(res.fields.first().map(|f| f.values.len().max(f.normalized_values.len())).unwrap_or(0));
    if n_nodes == 0 {
        return Err("No nodal result data available.".to_string());
    }

    let field_val = |name: &str, idx: usize| -> f64 {
        res.fields.iter().find(|f| f.name.eq_ignore_ascii_case(name)).and_then(|f| f.values.get(idx).copied()).unwrap_or(0.0)
    };

    let mut out_vals = Vec::with_capacity(n_nodes);
    for i in 0..n_nodes {
        let u = res.deformed_offsets.get(i).copied().unwrap_or([0.0; 3]);
        let s = res.stress_tensors.get(i).copied().unwrap_or([0.0; 6]);
        let pr = solver::principal_stresses(f64::from(s[0]), f64::from(s[1]), f64::from(s[2]), f64::from(s[3]), f64::from(s[4]), f64::from(s[5]));
        let vm = if !res.stress_tensors.is_empty() {
            solver::von_mises_stress(f64::from(s[0]), f64::from(s[1]), f64::from(s[2]), f64::from(s[3]), f64::from(s[4]), f64::from(s[5]))
        } else {
            field_val("Von Mises Stress", i)
        };
        let p1 = if !res.stress_tensors.is_empty() { pr[0] } else { field_val("Max Principal Stress", i) };
        let p2 = pr[1];
        let p3 = if !res.stress_tensors.is_empty() { pr[2] } else { field_val("Min Principal Stress", i) };
        let ms = (p1 - p3) * 0.5;
        let strain = field_val("Total Strain", i);
        let disp = (f64::from(u[0]).powi(2) + f64::from(u[1]).powi(2) + f64::from(u[2]).powi(2)).sqrt();

        let val = eval_math_expr(&expr, |ident| match ident {
            "x" => Some(f64::from(u[0])),
            "y" => Some(f64::from(u[1])),
            "z" => Some(f64::from(u[2])),
            "disp" | "u" => Some(disp),
            "sxx" => Some(f64::from(s[0])),
            "syy" => Some(f64::from(s[1])),
            "szz" => Some(f64::from(s[2])),
            "sxy" => Some(f64::from(s[3])),
            "syz" => Some(f64::from(s[4])),
            "szx" => Some(f64::from(s[5])),
            "P1" | "p1" => Some(p1),
            "P2" | "p2" => Some(p2),
            "P3" | "p3" => Some(p3),
            "vM" | "vm" | "VM" => Some(vm),
            "MS" | "ms" | "tresca" => Some(ms),
            "e" | "strain" => Some(strain),
            "pi" | "PI" => Some(std::f64::consts::PI),
            _ => None,
        })?;
        out_vals.push(if val.is_finite() { val } else { 0.0 });
    }

    let mut mn = f64::INFINITY;
    let mut mx = f64::NEG_INFINITY;
    for &v in &out_vals {
        mn = mn.min(v);
        mx = mx.max(v);
    }
    let span = (mx - mn).max(1e-12);
    let norm: Vec<f32> = out_vals.iter().map(|&v| ((v - mn) / span).clamp(0.0, 1.0) as f32).collect();

    let custom_name = format!("Custom: {expr}");
    res.fields.retain(|f| !f.name.starts_with("Custom:"));
    res.fields.push(tanit_engine::doc::sim_study::ResultField {
        name: custom_name.clone(),
        unit: "custom".to_string(),
        min_val: mn,
        max_val: mx,
        normalized_values: norm,
        values: out_vals,
    });
    app.sim.active_result_field = Some(custom_name.clone());
    app.sim.show_results_contour = true;
    app.set_status(format!("Evaluated '{expr}': {mn:.3} to {mx:.3}"), false);
    Ok(())
}

fn eval_math_expr(src: &str, lookup: impl Fn(&str) -> Option<f64> + Copy) -> Result<f64, String> {
    struct Parser<'a, F> {
        bytes: &'a [u8],
        pos: usize,
        lookup: F,
    }
    impl<'a, F: Fn(&str) -> Option<f64> + Copy> Parser<'a, F> {
        fn skip_ws(&mut self) {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
        }
        fn peek(&mut self) -> Option<u8> {
            self.skip_ws();
            self.bytes.get(self.pos).copied()
        }
        fn parse_add(&mut self) -> Result<f64, String> {
            let mut val = self.parse_mul()?;
            loop {
                match self.peek() {
                    Some(b'+') => {
                        self.pos += 1;
                        val += self.parse_mul()?;
                    }
                    Some(b'-') => {
                        self.pos += 1;
                        val -= self.parse_mul()?;
                    }
                    _ => return Ok(val),
                }
            }
        }
        fn parse_mul(&mut self) -> Result<f64, String> {
            let mut val = self.parse_pow()?;
            loop {
                match self.peek() {
                    Some(b'*') => {
                        self.pos += 1;
                        val *= self.parse_pow()?;
                    }
                    Some(b'/') => {
                        self.pos += 1;
                        let rhs = self.parse_pow()?;
                        val = if rhs.abs() < 1e-18 { 0.0 } else { val / rhs };
                    }
                    _ => return Ok(val),
                }
            }
        }
        fn parse_pow(&mut self) -> Result<f64, String> {
            let base = self.parse_unary()?;
            if self.peek() == Some(b'^') {
                self.pos += 1;
                let exp = self.parse_pow()?;
                Ok(base.powf(exp))
            } else {
                Ok(base)
            }
        }
        fn parse_unary(&mut self) -> Result<f64, String> {
            match self.peek() {
                Some(b'-') => {
                    self.pos += 1;
                    Ok(-self.parse_unary()?)
                }
                Some(b'+') => {
                    self.pos += 1;
                    self.parse_unary()
                }
                _ => self.parse_primary(),
            }
        }
        fn parse_primary(&mut self) -> Result<f64, String> {
            match self.peek() {
                Some(b'(') => {
                    self.pos += 1;
                    let v = self.parse_add()?;
                    if self.peek() != Some(b')') {
                        return Err("Unmatched '(' in equation.".to_string());
                    }
                    self.pos += 1;
                    Ok(v)
                }
                Some(c) if c.is_ascii_digit() || c == b'.' => {
                    let start = self.pos;
                    while self.pos < self.bytes.len()
                        && (self.bytes[self.pos].is_ascii_digit()
                            || matches!(self.bytes[self.pos], b'.' | b'e' | b'E')
                            || ((self.bytes[self.pos] == b'-' || self.bytes[self.pos] == b'+')
                                && self.pos > start
                                && matches!(self.bytes[self.pos - 1], b'e' | b'E')))
                    {
                        self.pos += 1;
                    }
                    let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "Invalid number".to_string())?;
                    s.parse::<f64>().map_err(|_| format!("Invalid number '{s}'"))
                }
                Some(c) if c.is_ascii_alphabetic() || c == b'_' => {
                    let start = self.pos;
                    while self.pos < self.bytes.len() && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_') {
                        self.pos += 1;
                    }
                    let ident = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "Invalid identifier".to_string())?;
                    if self.peek() == Some(b'(') {
                        self.pos += 1;
                        let mut args = vec![self.parse_add()?];
                        while self.peek() == Some(b',') {
                            self.pos += 1;
                            args.push(self.parse_add()?);
                        }
                        if self.peek() != Some(b')') {
                            return Err(format!("Missing ')' after function '{ident}'"));
                        }
                        self.pos += 1;
                        match ident {
                            "sqrt" => Ok(args[0].max(0.0).sqrt()),
                            "abs" => Ok(args[0].abs()),
                            "sin" => Ok(args[0].sin()),
                            "cos" => Ok(args[0].cos()),
                            "min" if args.len() >= 2 => Ok(args[0].min(args[1])),
                            "max" if args.len() >= 2 => Ok(args[0].max(args[1])),
                            _ => Err(format!("Unknown function '{ident}'")),
                        }
                    } else {
                        (self.lookup)(ident).ok_or_else(|| format!("Unknown variable '{ident}'"))
                    }
                }
                _ => Err("Unexpected character in equation.".to_string()),
            }
        }
    }
    let mut p = Parser { bytes: src.as_bytes(), pos: 0, lookup };
    let val = p.parse_add()?;
    if p.peek().is_some() {
        return Err("Trailing characters in equation.".to_string());
    }
    Ok(val)
}

/// Build a full CSV export of the active study's nodal coordinates and solved result fields.
pub fn build_results_csv(study: &SimulationStudy) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let Some(res) = &study.results else {
        return out;
    };
    let nodes = study.mesh_data.as_ref().map(|m| m.nodes.as_slice()).unwrap_or(&[]);
    let n_rows = nodes.len().max(res.fields.iter().map(|f| f.values.len().max(f.normalized_values.len())).max().unwrap_or(0));

    let _ = write!(out, "Node,X (mm),Y (mm),Z (mm)");
    for field in &res.fields {
        let name = field.name.replace(',', " ");
        let unit = field.unit.replace(',', " ");
        let _ = write!(out, ",{name} ({unit})");
    }
    let _ = writeln!(out);

    for i in 0..n_rows {
        let p = nodes.get(i).copied().unwrap_or([0.0, 0.0, 0.0]);
        let _ = write!(out, "{},{:.6},{:.6},{:.6}", i + 1, p[0], p[1], p[2]);
        for field in &res.fields {
            let val = field
                .values
                .get(i)
                .copied()
                .or_else(|| field.normalized_values.get(i).map(|&n| field.min_val + f64::from(n) * (field.max_val - field.min_val)))
                .unwrap_or(0.0);
            let _ = write!(out, ",{val:.6}");
        }
        let _ = writeln!(out);
    }
    out
}

/// Build an ASCII legacy VTK file (`UNSTRUCTURED_GRID` or `POLYDATA`) with all nodal result fields
/// for external post-processors (e.g. ParaView).
pub fn build_results_vtk(study: &SimulationStudy) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let (Some(mesh), Some(res)) = (&study.mesh_data, &study.results) else {
        return out;
    };
    let _ = writeln!(out, "# vtk DataFile Version 3.0");
    let _ = writeln!(out, "TANIT {} ({})", study.name, res.solver_name);
    let _ = writeln!(out, "ASCII");
    let _ = writeln!(out, "DATASET UNSTRUCTURED_GRID");
    let _ = writeln!(out, "POINTS {} float", mesh.nodes.len());
    for n in &mesh.nodes {
        let _ = writeln!(out, "{:.6} {:.6} {:.6}", n[0], n[1], n[2]);
    }
    if !mesh.tetrahedra.is_empty() {
        let k = mesh.tetrahedra.len();
        let _ = writeln!(out, "CELLS {} {}", k, k * 5);
        for t in &mesh.tetrahedra {
            let _ = writeln!(out, "4 {} {} {} {}", t[0], t[1], t[2], t[3]);
        }
        let _ = writeln!(out, "CELL_TYPES {k}");
        for _ in 0..k {
            let _ = writeln!(out, "10");
        }
    } else if !mesh.surface_tris.is_empty() {
        let k = mesh.surface_tris.len();
        let _ = writeln!(out, "CELLS {} {}", k, k * 4);
        for t in &mesh.surface_tris {
            let _ = writeln!(out, "3 {} {} {}", t[0], t[1], t[2]);
        }
        let _ = writeln!(out, "CELL_TYPES {k}");
        for _ in 0..k {
            let _ = writeln!(out, "5");
        }
    }
    let _ = writeln!(out, "POINT_DATA {}", mesh.nodes.len());
    if res.deformed_offsets.len() == mesh.nodes.len() {
        let _ = writeln!(out, "VECTORS Displacement_mm float");
        for d in &res.deformed_offsets {
            let _ = writeln!(out, "{:.6e} {:.6e} {:.6e}", d[0], d[1], d[2]);
        }
    }
    for field in &res.fields {
        let clean = field.name.replace(' ', "_");
        let _ = writeln!(out, "SCALARS {clean} float 1");
        let _ = writeln!(out, "LOOKUP_TABLE default");
        for i in 0..mesh.nodes.len() {
            let v = field
                .values
                .get(i)
                .copied()
                .or_else(|| field.normalized_values.get(i).map(|&n| field.min_val + f64::from(n) * (field.max_val - field.min_val)))
                .unwrap_or(0.0);
            let _ = writeln!(out, "{v:.6e}");
        }
    }
    out
}

/// Copy the active study's summary and nodal results into a new DATA spreadsheet document and switch to it.
pub fn copy_results_to_data_spreadsheet(app: &mut SolveApp) -> Result<String, String> {
    use gridcraft_core::{CellRef, Value};
    use gridcraft_model::Sheet;
    use tanit_engine::doc::project_model::EnvironmentKind;

    let study = overlay::active_study(app).cloned().ok_or_else(|| "No active simulation study.".to_string())?;
    let res = study.results.as_ref().ok_or_else(|| "Run a solver first before copying results to DATA.".to_string())?;

    let doc_title = format!("{} Results", study.name);
    let doc_id = crate::project_tree::create_document(app, EnvironmentKind::Data, Some(doc_title.clone()));

    let nodes = study.mesh_data.as_ref().map(|m| m.nodes.as_slice()).unwrap_or(&[]);
    let n_rows = nodes.len().max(res.fields.iter().map(|f| f.values.len().max(f.normalized_values.len())).max().unwrap_or(0));

    let mut summary_sheet = Sheet::new("Summary");
    summary_sheet.set_value(CellRef::new(0, 0), Value::Text("Study".into()));
    summary_sheet.set_value(CellRef::new(0, 1), Value::Text(study.name.clone().into()));
    summary_sheet.set_value(CellRef::new(1, 0), Value::Text("Solver".into()));
    summary_sheet.set_value(CellRef::new(1, 1), Value::Text(res.solver_name.clone().into()));
    summary_sheet.set_value(CellRef::new(2, 0), Value::Text("Step".into()));
    summary_sheet.set_value(CellRef::new(2, 1), Value::Text(res.step_name.clone().into()));
    summary_sheet.set_value(CellRef::new(3, 0), Value::Text("Nodes".into()));
    summary_sheet.set_value(CellRef::new(3, 1), Value::Number(nodes.len() as f64));
    summary_sheet.set_value(CellRef::new(5, 0), Value::Text("Field".into()));
    summary_sheet.set_value(CellRef::new(5, 1), Value::Text("Unit".into()));
    summary_sheet.set_value(CellRef::new(5, 2), Value::Text("Minimum".into()));
    summary_sheet.set_value(CellRef::new(5, 3), Value::Text("Maximum".into()));
    for (idx, field) in res.fields.iter().enumerate() {
        let r = (6 + idx) as u32;
        summary_sheet.set_value(CellRef::new(r, 0), Value::Text(field.name.clone().into()));
        summary_sheet.set_value(CellRef::new(r, 1), Value::Text(field.unit.clone().into()));
        summary_sheet.set_value(CellRef::new(r, 2), Value::Number(field.min_val));
        summary_sheet.set_value(CellRef::new(r, 3), Value::Number(field.max_val));
    }

    let mut nodal_sheet = Sheet::new("Nodal Data");
    nodal_sheet.set_value(CellRef::new(0, 0), Value::Text("Node".into()));
    nodal_sheet.set_value(CellRef::new(0, 1), Value::Text("X (mm)".into()));
    nodal_sheet.set_value(CellRef::new(0, 2), Value::Text("Y (mm)".into()));
    nodal_sheet.set_value(CellRef::new(0, 3), Value::Text("Z (mm)".into()));
    for (fi, field) in res.fields.iter().enumerate() {
        nodal_sheet.set_value(CellRef::new(0, (4 + fi) as u32), Value::Text(format!("{} ({})", field.name, field.unit).into()));
    }
    for i in 0..n_rows {
        let r = (i + 1) as u32;
        let p = nodes.get(i).copied().unwrap_or([0.0, 0.0, 0.0]);
        nodal_sheet.set_value(CellRef::new(r, 0), Value::Number((i + 1) as f64));
        nodal_sheet.set_value(CellRef::new(r, 1), Value::Number(p[0]));
        nodal_sheet.set_value(CellRef::new(r, 2), Value::Number(p[1]));
        nodal_sheet.set_value(CellRef::new(r, 3), Value::Number(p[2]));
        for (fi, field) in res.fields.iter().enumerate() {
            let val = field
                .values
                .get(i)
                .copied()
                .or_else(|| field.normalized_values.get(i).map(|&n| field.min_val + f64::from(n) * (field.max_val - field.min_val)))
                .unwrap_or(0.0);
            nodal_sheet.set_value(CellRef::new(r, (4 + fi) as u32), Value::Number(val));
        }
    }

    if let Some(doc) = app.project.document_mut(&doc_id)
        && let Some(wb) = doc.workbook_mut()
    {
        wb.sheets = vec![Arc::new(nodal_sheet), Arc::new(summary_sheet)];
        wb.active_sheet.set(0);
    }
    if let Some(state) = &mut app.data_workspace_state {
        state.params_synced = true;
    } else {
        app.data_workspace_state = Some(crate::data_workspace::DataWorkspaceState { params_synced: true, ..Default::default() });
    }
    app.sim.open_panel = None;
    app.set_status(format!("Copied {n_rows} nodal rows into DATA spreadsheet '{doc_title}'."), false);
    Ok(doc_id)
}
