//! Pluggable mesh generator interface (`MeshEngine`) with:
//! - Real body-conforming surface mesh refinement ([`generate_body_conforming_mesh`]) using the
//!   exact world-space CAD tessellation from `ModelBody::mesh_in_place()`
//! - Real Gmsh ASCII `.msh` (v2.2 / v4.1) and Netgen ASCII `.vol` topology parsers
//! - Silent external CLI subprocess runner ([`CliMeshEngine`]) for bundled `gmsh` / `netgen`
//!   executables discovered from `<exe_dir>/bin/`, `bin/`, or `PATH`
//!
//! External binaries/libraries are NEVER vendored into the repo (respecting TANIT's clean-room
//! and licence rules).

use std::collections::{HashMap, HashSet};

use tanit_engine::doc::sim_study::{CadBodyLink, LocalRefinement, SimMesh};

/// World-space triangle surface mesh extracted from a visible evaluated CAD body.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodySurfaceMesh {
    pub body_id: String,
    pub body_name: String,
    pub bounds: [f64; 6],
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[usize; 3]>,
}

/// Netgen meshing granularity preset (matches Netgen's `Mesh granularity` dropdown).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetgenGranularity {
    VeryCoarse,
    Coarse,
    #[default]
    Moderate,
    Fine,
    VeryFine,
    UserDefined,
}

impl NetgenGranularity {
    pub const ALL: [Self; 6] = [Self::VeryCoarse, Self::Coarse, Self::Moderate, Self::Fine, Self::VeryFine, Self::UserDefined];
    pub const LABELS: [&'static str; 6] = ["Very Coarse", "Coarse", "Moderate", "Fine", "Very Fine", "User Defined"];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&g| g == self).unwrap_or(2)
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL.get(i).copied().unwrap_or(Self::Moderate)
    }

    /// Typical Netgen grading preset (`{0.7, 0.5, 0.3, 0.2, 0.1}`).
    pub fn grading(self) -> Option<f64> {
        match self {
            Self::VeryCoarse => Some(0.7),
            Self::Coarse => Some(0.5),
            Self::Moderate => Some(0.3),
            Self::Fine => Some(0.2),
            Self::VeryFine => Some(0.1),
            Self::UserDefined => None,
        }
    }
}

/// Netgen meshing pipeline step (for First Step / Last Step).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetgenStep {
    AnalyzeGeometry,
    MeshEdges,
    MeshSurface,
    OptimizeSurface,
    MeshVolume,
    #[default]
    OptimizeVolume,
}

impl NetgenStep {
    pub const ALL: [Self; 6] =
        [Self::AnalyzeGeometry, Self::MeshEdges, Self::MeshSurface, Self::OptimizeSurface, Self::MeshVolume, Self::OptimizeVolume];
    pub const LABELS: [&'static str; 6] = ["Analyze Geometry", "Mesh Edges", "Mesh Surface", "Optimize Surface", "Mesh Volume", "Optimize Volume"];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL.get(i).copied().unwrap_or(Self::AnalyzeGeometry)
    }
}

/// Netgen-specific meshing options (General, Additional, Optimization, Bad elements, Debugger).
#[derive(Clone, Debug, PartialEq)]
pub struct NetgenOptions {
    // General meshing options
    pub granularity: NetgenGranularity,
    pub first_step: NetgenStep,
    pub last_step: NetgenStep,
    /// `0` = None, `1` = Little, `2` = Moderate, `3` = Much, `4` = More, `5` = Very much.
    pub print_msg: u8,
    // Additional meshing options
    pub separate_thread: bool,
    pub second_order: bool,
    pub quad_dominated: bool,
    pub invert_volume_elements: bool,
    pub invert_surface_elements: bool,
    pub auto_z_refinement: bool,
    pub element_order: u8,
    pub parallel_meshing: bool,
    pub num_threads: u32,
    pub min_mesh_size: f64,
    pub grading: f64,
    pub mesh_size_file: String,
    pub use_local_h: bool,
    pub delaunay_3d: bool,
    pub check_overlap: bool,
    pub check_overlapping_boundary: bool,
    pub check_chart_boundary: bool,
    pub curvature_safety: f64,
    pub segments_per_edge: f64,
    pub try_hexes: bool,
    // Optimization settings
    pub surface_opt_steps: u32,
    pub volume_opt_steps: u32,
    pub element_size_weight: f64,
    pub worst_element_measure: u32,
    // Bad elements
    pub bad_element_criterion: f64,
    // Debugger options
    pub debug_slow_checks: bool,
    pub debug_output: bool,
    pub debug_halt_existing_line: bool,
    pub debug_halt_overlap: bool,
    pub debug_halt_success: bool,
    pub debug_halt_no_success: bool,
    pub debug_halt_large_qual_class: bool,
    pub debug_halt_segment: bool,
    pub debug_halt_segment_p1: u32,
    pub debug_halt_segment_p2: u32,
    pub debug_halt_node: bool,
    pub debug_halt_face: bool,
    pub debug_halt_face_nr: u32,
}

impl Default for NetgenOptions {
    fn default() -> Self {
        Self {
            granularity: NetgenGranularity::Moderate,
            first_step: NetgenStep::AnalyzeGeometry,
            last_step: NetgenStep::OptimizeVolume,
            print_msg: 1,
            separate_thread: true,
            second_order: false,
            quad_dominated: false,
            invert_volume_elements: false,
            invert_surface_elements: false,
            auto_z_refinement: false,
            element_order: 1,
            parallel_meshing: true,
            num_threads: 4,
            min_mesh_size: 0.0,
            grading: 0.3,
            mesh_size_file: String::new(),
            use_local_h: true,
            delaunay_3d: true,
            check_overlap: true,
            check_overlapping_boundary: false,
            check_chart_boundary: true,
            curvature_safety: 2.0,
            segments_per_edge: 1.0,
            try_hexes: false,
            surface_opt_steps: 3,
            volume_opt_steps: 5,
            element_size_weight: 0.2,
            worst_element_measure: 2,
            bad_element_criterion: 175.0,
            debug_slow_checks: false,
            debug_output: false,
            debug_halt_existing_line: false,
            debug_halt_overlap: false,
            debug_halt_success: false,
            debug_halt_no_success: false,
            debug_halt_large_qual_class: false,
            debug_halt_segment: false,
            debug_halt_segment_p1: 0,
            debug_halt_segment_p2: 0,
            debug_halt_node: false,
            debug_halt_face: false,
            debug_halt_face_nr: 0,
        }
    }
}

impl NetgenOptions {
    /// Serialize all Netgen meshing and debug options into Netgen's `ng.opt` format.
    pub fn write_ng_opt(&self, max_mesh_size: f64, order_override: u8) -> String {
        use std::fmt::Write as _;
        let b = |v: bool| if v { 1 } else { 0 };
        let effective_order = self.element_order.max(order_override).clamp(1, 20);
        let second_order = self.second_order || effective_order >= 2;
        let mut out = String::new();
        let _ = writeln!(out, "options.meshsize {}", max_mesh_size.max(1e-6));
        let _ = writeln!(out, "options.minmeshsize {}", self.min_mesh_size.max(0.0));
        let _ = writeln!(out, "options.grading {}", self.grading.clamp(0.1, 1.0));
        let _ = writeln!(out, "options.localh {}", b(self.use_local_h));
        let _ = writeln!(out, "options.delaunay {}", b(self.delaunay_3d));
        let _ = writeln!(out, "options.checkoverlap {}", b(self.check_overlap));
        let _ = writeln!(out, "options.checkoverlappingboundary {}", b(self.check_overlapping_boundary));
        let _ = writeln!(out, "options.checkchartboundary {}", b(self.check_chart_boundary));
        let _ = writeln!(out, "options.curvaturesafety {}", self.curvature_safety.max(0.1));
        let _ = writeln!(out, "options.segmentsperedge {}", self.segments_per_edge.max(0.1));
        let _ = writeln!(out, "options.parthread {}", b(self.separate_thread));
        let _ = writeln!(out, "options.secondorder {}", b(second_order));
        let _ = writeln!(out, "options.elementorder {}", effective_order);
        let _ = writeln!(out, "options.quad {}", b(self.quad_dominated));
        let _ = writeln!(out, "options.try_hexes {}", b(self.try_hexes));
        let _ = writeln!(out, "options.inverttets {}", b(self.invert_volume_elements));
        let _ = writeln!(out, "options.inverttrigs {}", b(self.invert_surface_elements));
        let _ = writeln!(out, "options.autozrefine {}", b(self.auto_z_refinement));
        let _ = writeln!(out, "options.parallel_meshing {}", b(self.parallel_meshing));
        let _ = writeln!(out, "options.nthreads {}", self.num_threads.clamp(1, 128));
        let _ = writeln!(out, "options.optsteps2d {}", self.surface_opt_steps);
        let _ = writeln!(out, "options.optsteps3d {}", self.volume_opt_steps);
        let _ = writeln!(out, "options.elsizeweight {}", self.element_size_weight.max(0.0));
        let _ = writeln!(out, "options.opterrpow {}", self.worst_element_measure.clamp(1, 20));
        let _ = writeln!(out, "options.badellimit {}", self.bad_element_criterion.clamp(150.0, 180.0));
        let _ = writeln!(out, "options.printmsg {}", self.print_msg.min(5));
        if !self.mesh_size_file.trim().is_empty() {
            let _ = writeln!(out, "options.meshsizefilename {}", self.mesh_size_file.trim());
        }
        let _ = writeln!(out, "debug.slowchecks {}", b(self.debug_slow_checks));
        let _ = writeln!(out, "debug.debugoutput {}", b(self.debug_output));
        let _ = writeln!(out, "debug.haltexistingline {}", b(self.debug_halt_existing_line));
        let _ = writeln!(out, "debug.haltoverlap {}", b(self.debug_halt_overlap));
        let _ = writeln!(out, "debug.haltsuccess {}", b(self.debug_halt_success));
        let _ = writeln!(out, "debug.haltnosuccess {}", b(self.debug_halt_no_success));
        let _ = writeln!(out, "debug.haltlargequalclass {}", b(self.debug_halt_large_qual_class));
        let _ = writeln!(out, "debug.haltsegment {}", b(self.debug_halt_segment));
        let _ = writeln!(out, "debug.haltsegmentp1 {}", self.debug_halt_segment_p1);
        let _ = writeln!(out, "debug.haltsegmentp2 {}", self.debug_halt_segment_p2);
        let _ = writeln!(out, "debug.haltnode {}", b(self.debug_halt_node));
        let _ = writeln!(out, "debug.haltface {}", b(self.debug_halt_face));
        let _ = writeln!(out, "debug.haltfacenr {}", self.debug_halt_face_nr);
        out
    }
}

/// Gmsh-specific CLI meshing options (mirrors `gmsh --help`).
#[derive(Clone, Debug, PartialEq)]
pub struct GmshOptions {
    /// `1` = 1D, `2` = 2D, `3` = 3D.
    pub dimension: u8,
    pub format: String,
    pub algo_2d: String,
    pub algo_3d: String,
    pub min_mesh_size: f64,
    pub size_factor: f64,
    pub extend_from_boundary: bool,
    pub curvature_elements: f64,
    pub smoothing_steps: u32,
    pub optimize: bool,
    pub optimize_netgen: bool,
    pub optimize_threshold: f64,
    pub optimize_high_order: bool,
    pub quad_surface: bool,
    pub hybrid_hex: bool,
    pub refine_uniform: bool,
    pub barycentric_refine: bool,
    pub save_all: bool,
    pub save_parametric: bool,
    pub save_topology: bool,
    pub save_views: bool,
    pub preserve_numbering_msh2: bool,
    pub ignore_periodicity: bool,
    pub consistency_check: bool,
    pub swap_angle_deg: f64,
    pub random_factor: f64,
    pub eps_lc_1d: f64,
    pub aniso_max: f64,
    pub smooth_ratio: f64,
    pub num_partitions: u32,
    pub overlap_layers: u32,
    pub background_mesh: String,
    pub binary_output: bool,
}

impl Default for GmshOptions {
    fn default() -> Self {
        Self {
            dimension: 3,
            format: "msh2".to_string(),
            algo_2d: "auto".to_string(),
            algo_3d: "del3d".to_string(),
            min_mesh_size: 0.0,
            size_factor: 1.0,
            extend_from_boundary: true,
            curvature_elements: 0.0,
            smoothing_steps: 1,
            optimize: false,
            optimize_netgen: false,
            optimize_threshold: 0.3,
            optimize_high_order: false,
            quad_surface: false,
            hybrid_hex: false,
            refine_uniform: false,
            barycentric_refine: false,
            save_all: false,
            save_parametric: false,
            save_topology: false,
            save_views: false,
            preserve_numbering_msh2: false,
            ignore_periodicity: false,
            consistency_check: false,
            swap_angle_deg: 10.0,
            random_factor: 1e-9,
            eps_lc_1d: 1e-5,
            aniso_max: 1e33,
            smooth_ratio: 1.8,
            num_partitions: 0,
            overlap_layers: 0,
            background_mesh: String::new(),
            binary_output: false,
        }
    }
}

impl GmshOptions {
    pub const ALGO_2D: [&'static str; 8] = ["auto", "meshadapt", "del2d", "front2d", "bamg", "delquad", "pack", "initial2d"];
    pub const ALGO_3D: [&'static str; 8] = ["auto", "del3d", "pdel3d", "front3d", "hxt", "mmg3d", "initial3d", "rtree3d"];
    pub const FORMATS: [&'static str; 6] = ["msh2", "msh22", "msh4", "msh40", "msh41", "msh42"];

    #[cfg(not(target_arch = "wasm32"))]
    pub fn append_cli_args(&self, cmd: &mut std::process::Command, max_size: f64, element_order: u8) {
        let dim_flag = match self.dimension {
            1 => "-1",
            2 => "-2",
            _ => "-3",
        };
        cmd.arg(dim_flag);
        if self.quad_surface {
            cmd.arg("-quad");
        }
        if self.hybrid_hex {
            cmd.arg("-hybrid");
        }
        if self.algo_2d != "auto" {
            cmd.arg("-algo").arg(&self.algo_2d);
        }
        if self.algo_3d != "auto" {
            cmd.arg("-algo").arg(&self.algo_3d);
        }
        cmd.arg("-clmax").arg(format!("{}", max_size.max(0.1)));
        cmd.arg("-clmin").arg(format!("{}", self.min_mesh_size.max(0.0)));
        if (self.size_factor - 1.0).abs() > 1e-6 {
            cmd.arg("-clscale").arg(format!("{}", self.size_factor.clamp(0.01, 100.0)));
        }
        if !self.extend_from_boundary {
            cmd.arg("-clextend").arg("0");
        }
        if self.curvature_elements > 0.0 {
            cmd.arg("-clcurv").arg(format!("{}", self.curvature_elements.max(1.0)));
        }
        cmd.arg("-order").arg(format!("{}", element_order.clamp(1, 5)));
        if self.smoothing_steps > 0 {
            cmd.arg("-smooth").arg(format!("{}", self.smoothing_steps));
        }
        if self.optimize {
            cmd.arg("-optimize");
            if self.optimize_threshold > 0.0 {
                cmd.arg("-optimize_threshold").arg(format!("{}", self.optimize_threshold.clamp(0.0, 1.0)));
            }
        }
        if self.optimize_netgen {
            cmd.arg("-optimize_netgen");
        }
        if self.optimize_high_order {
            cmd.arg("-optimize_ho");
        }
        if self.refine_uniform {
            cmd.arg("-refine");
        }
        if self.barycentric_refine {
            cmd.arg("-barycentric_refine");
        }
        if self.save_all {
            cmd.arg("-save_all");
        }
        if self.save_parametric {
            cmd.arg("-save_parametric");
        }
        if self.save_topology {
            cmd.arg("-save_topology");
        }
        if self.save_views {
            cmd.arg("-save_views");
        }
        if self.preserve_numbering_msh2 {
            cmd.arg("-preserve_numbering_msh2");
        }
        if self.ignore_periodicity {
            cmd.arg("-ignore_periocity");
        }
        if self.consistency_check {
            cmd.arg("-check");
        }
        if self.num_partitions > 0 {
            cmd.arg("-part").arg(format!("{}", self.num_partitions));
            if self.overlap_layers > 0 {
                cmd.arg("-overlap").arg(format!("{}", self.overlap_layers));
            }
        }
        if !self.background_mesh.trim().is_empty() {
            cmd.arg("-bgm").arg(self.background_mesh.trim());
        }
        if self.swap_angle_deg.is_finite() && (self.swap_angle_deg - 10.0).abs() > 1e-6 {
            cmd.arg("-swapangle").arg(format!("{}", self.swap_angle_deg.clamp(0.0, 180.0)));
        }
        if self.random_factor.is_finite() && self.random_factor > 0.0 && (self.random_factor - 1e-9).abs() > 1e-12 {
            cmd.arg("-rand").arg(format!("{}", self.random_factor));
        }
        if self.eps_lc_1d.is_finite() && self.eps_lc_1d > 0.0 && (self.eps_lc_1d - 1e-5).abs() > 1e-9 {
            cmd.arg("-epslc1d").arg(format!("{}", self.eps_lc_1d));
        }
        if self.aniso_max.is_finite() && self.aniso_max > 0.0 && self.aniso_max < 1e30 {
            cmd.arg("-aniso_max").arg(format!("{}", self.aniso_max));
        }
        if self.smooth_ratio.is_finite() && (self.smooth_ratio - 1.8).abs() > 1e-6 {
            cmd.arg("-smooth_ratio").arg(format!("{}", self.smooth_ratio.max(1.0)));
        }
        let fmt = if self.format.trim().is_empty() { "msh2" } else { self.format.trim() };
        cmd.arg("-format").arg(fmt);
    }
}

/// Parameters passed to a [`MeshEngine`].
#[derive(Clone, Debug, PartialEq)]
pub struct MeshParams {
    pub global_size: f64,
    /// `1` = linear elements, `2` = quadratic elements.
    pub element_order: u8,
    pub local_refinements: Vec<LocalRefinement>,
    pub netgen: NetgenOptions,
    pub gmsh: GmshOptions,
}

impl Default for MeshParams {
    fn default() -> Self {
        Self { global_size: 5.0, element_order: 1, local_refinements: Vec::new(), netgen: NetgenOptions::default(), gmsh: GmshOptions::default() }
    }
}

/// Selectable mesh backend corresponding to the `Mesh` ribbon buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeshBackend {
    #[default]
    Mock,
    Netgen,
    Gmsh,
}

impl MeshBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mock => "Body-Conforming",
            Self::Netgen => "Netgen",
            Self::Gmsh => "Gmsh",
        }
    }

    pub fn command_id(self) -> &'static str {
        match self {
            Self::Mock | Self::Gmsh => "sim.mesh_gmsh",
            Self::Netgen => "sim.mesh_netgen",
        }
    }

    /// Executable candidate names searched in `<exe_dir>/bin/`, `bin/`, and `PATH`.
    pub fn binary_names(self) -> &'static [&'static str] {
        match self {
            Self::Mock => &[],
            Self::Netgen => &["netgen", "netgen-mesher"],
            Self::Gmsh => &["gmsh"],
        }
    }
}

/// Decoupled mesh generator trait so real engines can be plugged in without touching UI code.
pub trait MeshEngine: Send + Sync {
    fn generate_mesh(&self, bodies: &[CadBodyLink], params: &MeshParams) -> Result<SimMesh, String>;
}

/// Compute a sensible default element size (`global_diagonal / 15.0`) clamped to `[0.5, 250.0]`.
pub fn suggested_element_size(bounds_list: &[[f64; 6]]) -> f64 {
    let Some(first) = bounds_list.first() else {
        return 5.0;
    };
    let mut min = [first[0], first[1], first[2]];
    let mut max = [first[3], first[4], first[5]];
    for b in bounds_list.iter().skip(1) {
        min[0] = min[0].min(b[0]);
        min[1] = min[1].min(b[1]);
        min[2] = min[2].min(b[2]);
        max[0] = max[0].max(b[3]);
        max[1] = max[1].max(b[4]);
        max[2] = max[2].max(b[5]);
    }
    let dx = max[0] - min[0];
    let dy = max[1] - min[1];
    let dz = max[2] - min[2];
    let diag = (dx * dx + dy * dy + dz * dz).sqrt();
    if !diag.is_finite() || diag <= 1e-6 {
        return 5.0;
    }
    let raw = diag / 15.0;
    ((raw * 2.0).round() / 2.0).clamp(0.5, 250.0)
}

/// Build deduplicated wireframe line segments from a mesh's tetrahedral or surface triangle connectivity.
pub fn wireframe_from_topology(nodes: &[[f64; 3]], tetrahedra: &[[usize; 4]], surface_tris: &[[usize; 3]]) -> Vec<[f32; 6]> {
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut segs = Vec::new();
    let mut push_edge = |a: usize, b: usize| {
        let key = if a < b { (a, b) } else { (b, a) };
        if a == b || !seen.insert(key) {
            return;
        }
        if let (Some(p0), Some(p1)) = (nodes.get(a), nodes.get(b)) {
            segs.push([p0[0] as f32, p0[1] as f32, p0[2] as f32, p1[0] as f32, p1[1] as f32, p1[2] as f32]);
        }
    };
    if !surface_tris.is_empty() {
        for tri in surface_tris {
            push_edge(tri[0], tri[1]);
            push_edge(tri[1], tri[2]);
            push_edge(tri[2], tri[0]);
        }
    } else {
        for tet in tetrahedra {
            push_edge(tet[0], tet[1]);
            push_edge(tet[1], tet[2]);
            push_edge(tet[2], tet[0]);
            push_edge(tet[0], tet[3]);
            push_edge(tet[1], tet[3]);
            push_edge(tet[2], tet[3]);
        }
    }
    segs
}

fn quantize_point(p: [f64; 3], inv_tol: f64) -> (i64, i64, i64) {
    ((p[0] * inv_tol).round() as i64, (p[1] * inv_tol).round() as i64, (p[2] * inv_tol).round() as i64)
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dz = b[2] - a[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn midpoint(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]), 0.5 * (a[2] + b[2])]
}

/// Generate a real body-conforming surface mesh directly from the evaluated world-space CAD
/// body triangles, welding vertices and subdividing any triangle whose longest edge exceeds
/// `params.global_size`. Falls back to structured bounding-box meshing only when no body
/// surface triangles are available.
pub fn generate_body_conforming_mesh(
    surfaces: &[BodySurfaceMesh],
    bodies: &[CadBodyLink],
    params: &MeshParams,
    backend_label: &str,
) -> Result<SimMesh, String> {
    let active_surfaces: Vec<&BodySurfaceMesh> = if bodies.is_empty() {
        surfaces.iter().collect()
    } else {
        let matched: Vec<&BodySurfaceMesh> =
            surfaces.iter().filter(|s| bodies.iter().any(|b| b.included && (b.body_id == s.body_id || b.body_name == s.body_name))).collect();
        matched
    };
    let has_tris = active_surfaces.iter().any(|s| !s.positions.is_empty() && !s.triangles.is_empty());
    if !has_tris {
        let active_bodies: Vec<CadBodyLink> = bodies.iter().filter(|b| b.included).cloned().collect();
        let mesh_bodies = if active_bodies.is_empty() { bodies } else { &active_bodies };
        let mut mesh = MockMeshEngine.generate_mesh(mesh_bodies, params)?;
        mesh.backend = backend_label.to_string();
        return Ok(mesh);
    }

    let target_size = params.global_size.max(0.5);
    // Compute a welding tolerance scaled to the included bodies bounding box.
    let all_bounds: Vec<[f64; 6]> = active_surfaces.iter().map(|s| s.bounds).collect();
    let diag = suggested_element_size(&all_bounds) * 15.0;
    let weld_tol = (diag * 1e-5).clamp(1e-5, 1e-2);
    let inv_tol = 1.0 / weld_tol;

    let mut nodes: Vec<[f64; 3]> = Vec::new();
    let mut node_map: HashMap<(i64, i64, i64), usize> = HashMap::new();
    fn get_or_insert(nodes: &mut Vec<[f64; 3]>, node_map: &mut HashMap<(i64, i64, i64), usize>, inv_tol: f64, p: [f64; 3]) -> usize {
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
            return 0;
        }
        let key = quantize_point(p, inv_tol);
        if let Some(&idx) = node_map.get(&key) {
            return idx;
        }
        let idx = nodes.len();
        nodes.push(p);
        node_map.insert(key, idx);
        idx
    }

    let mut tris: Vec<[usize; 3]> = Vec::new();
    for surf in active_surfaces {
        for &[a, b, c] in &surf.triangles {
            let (Some(&pa), Some(&pb), Some(&pc)) = (surf.positions.get(a), surf.positions.get(b), surf.positions.get(c)) else {
                continue;
            };
            let ia = get_or_insert(&mut nodes, &mut node_map, inv_tol, pa);
            let ib = get_or_insert(&mut nodes, &mut node_map, inv_tol, pb);
            let ic = get_or_insert(&mut nodes, &mut node_map, inv_tol, pc);
            if ia != ib && ib != ic && ic != ia {
                tris.push([ia, ib, ic]);
            }
        }
    }

    if tris.is_empty() || nodes.is_empty() {
        let mut mesh = MockMeshEngine.generate_mesh(bodies, params)?;
        mesh.backend = backend_label.to_string();
        return Ok(mesh);
    }

    // Subdivide triangles into near-equilateral isotropic facets:
    // - Skinny triangles (aspect ratio > 1.35) bisect ONLY their longest edge (eliminates CAD fan slivers).
    // - Well-proportioned triangles split 1 -> 4 at midpoints.
    const MAX_TRIS: usize = 12_000;
    const MAX_PASSES: usize = 7;
    for _pass in 0..MAX_PASSES {
        if tris.len() >= MAX_TRIS {
            break;
        }
        let mut next_tris = Vec::with_capacity(tris.len());
        let mut split_any = false;
        for tri in tris {
            let (Some(&pa), Some(&pb), Some(&pc)) = (nodes.get(tri[0]), nodes.get(tri[1]), nodes.get(tri[2])) else {
                continue;
            };
            let ab = dist(pa, pb);
            let bc = dist(pb, pc);
            let ca = dist(pc, pa);
            let max_edge = ab.max(bc).max(ca);
            let min_edge = ab.min(bc).min(ca).max(1e-9);
            let skinny = max_edge / min_edge > 1.35;

            if max_edge > target_size * 1.15 && skinny && next_tris.len() + 2 <= MAX_TRIS {
                if ab >= bc && ab >= ca {
                    let m = get_or_insert(&mut nodes, &mut node_map, inv_tol, midpoint(pa, pb));
                    next_tris.push([tri[0], m, tri[2]]);
                    next_tris.push([m, tri[1], tri[2]]);
                } else if bc >= ca {
                    let m = get_or_insert(&mut nodes, &mut node_map, inv_tol, midpoint(pb, pc));
                    next_tris.push([tri[0], tri[1], m]);
                    next_tris.push([tri[0], m, tri[2]]);
                } else {
                    let m = get_or_insert(&mut nodes, &mut node_map, inv_tol, midpoint(pc, pa));
                    next_tris.push([tri[0], tri[1], m]);
                    next_tris.push([m, tri[1], tri[2]]);
                }
                split_any = true;
            } else if max_edge > target_size * 1.15 && next_tris.len() + 4 <= MAX_TRIS {
                let mab = get_or_insert(&mut nodes, &mut node_map, inv_tol, midpoint(pa, pb));
                let mbc = get_or_insert(&mut nodes, &mut node_map, inv_tol, midpoint(pb, pc));
                let mca = get_or_insert(&mut nodes, &mut node_map, inv_tol, midpoint(pc, pa));
                next_tris.push([tri[0], mab, mca]);
                next_tris.push([mab, tri[1], mbc]);
                next_tris.push([mca, mbc, tri[2]]);
                next_tris.push([mab, mbc, mca]);
                split_any = true;
            } else {
                next_tris.push(tri);
            }
        }
        tris = next_tris;
        if !split_any {
            break;
        }
    }

    let mut edge_set: HashSet<(usize, usize)> = HashSet::new();
    for &[a, b, c] in &tris {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            if u != v {
                edge_set.insert(if u < v { (u, v) } else { (v, u) });
            }
        }
    }
    let wireframe_segments = wireframe_from_topology(&nodes, &[], &tris);
    let node_count = if params.element_order >= 2 { nodes.len() + edge_set.len() } else { nodes.len() };
    let element_count = tris.len();

    Ok(SimMesh {
        node_count,
        element_count,
        element_size: params.global_size,
        backend: backend_label.to_string(),
        nodes,
        tetrahedra: Vec::new(),
        surface_tris: tris,
        wireframe_segments,
        is_dirty: false,
        tetrahedra_quadratic: Vec::new(),
        surface_tris_quadratic: Vec::new(),
    })
}

/// Lightweight structured box-grid mesher used only when no B-Rep surface mesh exists yet.
#[derive(Default)]
pub struct MockMeshEngine;

impl MeshEngine for MockMeshEngine {
    fn generate_mesh(&self, bodies: &[CadBodyLink], params: &MeshParams) -> Result<SimMesh, String> {
        let size = params.global_size.max(0.5);
        let default_bounds = [-25.0, -25.0, -25.0, 25.0, 25.0, 25.0];
        let body_bounds: Vec<[f64; 6]> =
            if bodies.is_empty() { vec![default_bounds] } else { bodies.iter().map(|b| b.bounds.unwrap_or(default_bounds)).collect() };

        let mut nodes: Vec<[f64; 3]> = Vec::new();
        let mut tetrahedra: Vec<[usize; 4]> = Vec::new();
        let mut surface_tris: Vec<[usize; 3]> = Vec::new();

        for b in body_bounds {
            let base = nodes.len();
            let [x0, y0, z0, x1, y1, z1] = b;
            let span = (x1 - x0).max(y1 - y0).max(z1 - z0).max(1.0);
            let divs = ((span / size).round() as usize).clamp(2, 6);
            let n = divs + 1;
            let idx = |ix: usize, iy: usize, iz: usize| base + (iz * n + iy) * n + ix;

            for iz in 0..n {
                let tz = iz as f64 / divs as f64;
                let z = z0 + (z1 - z0) * tz;
                for iy in 0..n {
                    let ty = iy as f64 / divs as f64;
                    let y = y0 + (y1 - y0) * ty;
                    for ix in 0..n {
                        let tx = ix as f64 / divs as f64;
                        let x = x0 + (x1 - x0) * tx;
                        nodes.push([x, y, z]);
                    }
                }
            }

            // Split each hexahedral cell into 5 linear tetrahedra (C3D4 / CTETRA).
            for iz in 0..divs {
                for iy in 0..divs {
                    for ix in 0..divs {
                        let n000 = idx(ix, iy, iz);
                        let n100 = idx(ix + 1, iy, iz);
                        let n110 = idx(ix + 1, iy + 1, iz);
                        let n010 = idx(ix, iy + 1, iz);
                        let n001 = idx(ix, iy, iz + 1);
                        let n101 = idx(ix + 1, iy, iz + 1);
                        let n111 = idx(ix + 1, iy + 1, iz + 1);
                        let n011 = idx(ix, iy + 1, iz + 1);
                        tetrahedra.push([n000, n100, n110, n111]);
                        tetrahedra.push([n000, n110, n010, n111]);
                        tetrahedra.push([n000, n010, n011, n111]);
                        tetrahedra.push([n000, n011, n001, n111]);
                        tetrahedra.push([n000, n001, n101, n111]);
                    }
                }
            }

            // All 6 exterior boundary faces.
            for iy in 0..divs {
                for ix in 0..divs {
                    surface_tris.push([idx(ix, iy, 0), idx(ix + 1, iy + 1, 0), idx(ix + 1, iy, 0)]);
                    surface_tris.push([idx(ix, iy, 0), idx(ix, iy + 1, 0), idx(ix + 1, iy + 1, 0)]);
                    surface_tris.push([idx(ix, iy, divs), idx(ix + 1, iy, divs), idx(ix + 1, iy + 1, divs)]);
                    surface_tris.push([idx(ix, iy, divs), idx(ix + 1, iy + 1, divs), idx(ix, iy + 1, divs)]);
                }
            }
            for iz in 0..divs {
                for ix in 0..divs {
                    surface_tris.push([idx(ix, 0, iz), idx(ix + 1, 0, iz), idx(ix + 1, 0, iz + 1)]);
                    surface_tris.push([idx(ix, 0, iz), idx(ix + 1, 0, iz + 1), idx(ix, 0, iz + 1)]);
                    surface_tris.push([idx(ix, divs, iz), idx(ix + 1, divs, iz + 1), idx(ix + 1, divs, iz)]);
                    surface_tris.push([idx(ix, divs, iz), idx(ix, divs, iz + 1), idx(ix + 1, divs, iz + 1)]);
                }
            }
            for iz in 0..divs {
                for iy in 0..divs {
                    surface_tris.push([idx(0, iy, iz), idx(0, iy, iz + 1), idx(0, iy + 1, iz + 1)]);
                    surface_tris.push([idx(0, iy, iz), idx(0, iy + 1, iz + 1), idx(0, iy + 1, iz)]);
                    surface_tris.push([idx(divs, iy, iz), idx(divs, iy + 1, iz + 1), idx(divs, iy, iz + 1)]);
                    surface_tris.push([idx(divs, iy, iz), idx(divs, iy + 1, iz), idx(divs, iy + 1, iz + 1)]);
                }
            }
        }

        let wireframe_segments = wireframe_from_topology(&nodes, &tetrahedra, &surface_tris);
        let order_factor = if params.element_order >= 2 { 2 } else { 1 };
        let node_count = nodes.len() * order_factor;
        let element_count = tetrahedra.len();

        Ok(SimMesh {
            node_count,
            element_count,
            element_size: params.global_size,
            backend: "Body-Conforming".to_string(),
            nodes,
            tetrahedra,
            surface_tris,
            wireframe_segments,
            is_dirty: false,
            tetrahedra_quadratic: Vec::new(),
            surface_tris_quadratic: Vec::new(),
        })
    }
}

/// Parse an ASCII Gmsh `.msh` file (supports v2.2 and v4.1) into a [`SimMesh`].
pub fn parse_gmsh_msh(text: &str, element_size: f64, backend_label: &str) -> Result<SimMesh, String> {
    let mut lines = text.lines().map(str::trim).peekable();
    let mut is_v4 = false;
    let mut node_id_to_idx: HashMap<usize, usize> = HashMap::new();
    let mut nodes: Vec<[f64; 3]> = Vec::new();
    let mut tetrahedra: Vec<[usize; 4]> = Vec::new();
    let mut surface_tris: Vec<[usize; 3]> = Vec::new();
    let mut tetrahedra_quadratic: Vec<[usize; 10]> = Vec::new();
    let mut surface_tris_quadratic: Vec<[usize; 6]> = Vec::new();

    while let Some(line) = lines.next() {
        match line {
            "$MeshFormat" => {
                if let Some(fmt) = lines.next()
                    && fmt.starts_with("4.")
                {
                    is_v4 = true;
                }
            }
            "$Nodes" => {
                let Some(header) = lines.next() else {
                    break;
                };
                let parts: Vec<&str> = header.split_whitespace().collect();
                if is_v4 && parts.len() >= 2 {
                    let num_blocks: usize = parts[0].parse().unwrap_or(0);
                    for _ in 0..num_blocks {
                        let Some(bh) = lines.next() else { break };
                        let bp: Vec<&str> = bh.split_whitespace().collect();
                        let count: usize = bp.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
                        let mut tags = Vec::with_capacity(count);
                        for _ in 0..count {
                            if let Some(t) = lines.next()
                                && let Ok(id) = t.parse::<usize>()
                            {
                                tags.push(id);
                            }
                        }
                        for id in tags {
                            if let Some(coord) = lines.next() {
                                let c: Vec<f64> = coord.split_whitespace().filter_map(|v| v.parse().ok()).collect();
                                if c.len() >= 3 {
                                    let idx = nodes.len();
                                    nodes.push([c[0], c[1], c[2]]);
                                    node_id_to_idx.insert(id, idx);
                                }
                            }
                        }
                    }
                } else if let Some(count_str) = parts.first() {
                    let count: usize = count_str.parse().unwrap_or(0);
                    for _ in 0..count {
                        let Some(row) = lines.next() else { break };
                        let vals: Vec<&str> = row.split_whitespace().collect();
                        if vals.len() >= 4
                            && let (Ok(id), Ok(x), Ok(y), Ok(z)) =
                                (vals[0].parse::<usize>(), vals[1].parse::<f64>(), vals[2].parse::<f64>(), vals[3].parse::<f64>())
                        {
                            let idx = nodes.len();
                            nodes.push([x, y, z]);
                            node_id_to_idx.insert(id, idx);
                        }
                    }
                }
            }
            "$Elements" => {
                let Some(header) = lines.next() else {
                    break;
                };
                let parts: Vec<&str> = header.split_whitespace().collect();
                if is_v4 && parts.len() >= 2 {
                    let num_blocks: usize = parts[0].parse().unwrap_or(0);
                    for _ in 0..num_blocks {
                        let Some(bh) = lines.next() else { break };
                        let bp: Vec<&str> = bh.split_whitespace().collect();
                        let elem_type: usize = bp.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
                        let count: usize = bp.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
                        for _ in 0..count {
                            let Some(row) = lines.next() else { break };
                            let vals: Vec<usize> = row.split_whitespace().filter_map(|v| v.parse().ok()).collect();
                            if elem_type == 11 && vals.len() >= 11 {
                                // 10-node C3D10 tetrahedron: Gmsh orders [n1..n4, n12, n23, n31, n14, n34, n24].
                                // Swap Gmsh indices 8 and 9 to match CalculiX C3D10: [n1..n4, n12, n23, n31, n14, n24, n34].
                                let mapped: Option<Vec<usize>> = (1..=10).map(|i| node_id_to_idx.get(&vals[i]).copied()).collect();
                                if let Some(m) = mapped {
                                    let tet10 = [m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[9], m[8]];
                                    tetrahedra_quadratic.push(tet10);
                                    tetrahedra.push([m[0], m[1], m[2], m[3]]);
                                }
                            } else if elem_type == 4 && vals.len() >= 5 {
                                if let (Some(&a), Some(&b), Some(&c), Some(&d)) = (
                                    node_id_to_idx.get(&vals[1]),
                                    node_id_to_idx.get(&vals[2]),
                                    node_id_to_idx.get(&vals[3]),
                                    node_id_to_idx.get(&vals[4]),
                                ) {
                                    tetrahedra.push([a, b, c, d]);
                                }
                            } else if elem_type == 9 && vals.len() >= 7 {
                                let mapped: Option<Vec<usize>> = (1..=6).map(|i| node_id_to_idx.get(&vals[i]).copied()).collect();
                                if let Some(m) = mapped {
                                    surface_tris_quadratic.push([m[0], m[1], m[2], m[3], m[4], m[5]]);
                                    surface_tris.push([m[0], m[1], m[2]]);
                                }
                            } else if elem_type == 2 && vals.len() >= 4 {
                                if let (Some(&a), Some(&b), Some(&c)) =
                                    (node_id_to_idx.get(&vals[1]), node_id_to_idx.get(&vals[2]), node_id_to_idx.get(&vals[3]))
                                {
                                    surface_tris.push([a, b, c]);
                                }
                            }
                        }
                    }
                } else if let Some(count_str) = parts.first() {
                    let count: usize = count_str.parse().unwrap_or(0);
                    for _ in 0..count {
                        let Some(row) = lines.next() else { break };
                        let vals: Vec<usize> = row.split_whitespace().filter_map(|v| v.parse().ok()).collect();
                        if vals.len() >= 3 {
                            let elem_type = vals[1];
                            let ntags = vals[2];
                            let node_start = 3 + ntags;
                            if elem_type == 11 && vals.len() >= node_start + 10 {
                                let mapped: Option<Vec<usize>> = (0..10).map(|i| node_id_to_idx.get(&vals[node_start + i]).copied()).collect();
                                if let Some(m) = mapped {
                                    let tet10 = [m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[9], m[8]];
                                    tetrahedra_quadratic.push(tet10);
                                    tetrahedra.push([m[0], m[1], m[2], m[3]]);
                                }
                            } else if elem_type == 4 && vals.len() >= node_start + 4 {
                                if let (Some(&a), Some(&b), Some(&c), Some(&d)) = (
                                    node_id_to_idx.get(&vals[node_start]),
                                    node_id_to_idx.get(&vals[node_start + 1]),
                                    node_id_to_idx.get(&vals[node_start + 2]),
                                    node_id_to_idx.get(&vals[node_start + 3]),
                                ) {
                                    tetrahedra.push([a, b, c, d]);
                                }
                            } else if elem_type == 9 && vals.len() >= node_start + 6 {
                                let mapped: Option<Vec<usize>> = (0..6).map(|i| node_id_to_idx.get(&vals[node_start + i]).copied()).collect();
                                if let Some(m) = mapped {
                                    surface_tris_quadratic.push([m[0], m[1], m[2], m[3], m[4], m[5]]);
                                    surface_tris.push([m[0], m[1], m[2]]);
                                }
                            } else if elem_type == 2 && vals.len() >= node_start + 3 {
                                if let (Some(&a), Some(&b), Some(&c)) = (
                                    node_id_to_idx.get(&vals[node_start]),
                                    node_id_to_idx.get(&vals[node_start + 1]),
                                    node_id_to_idx.get(&vals[node_start + 2]),
                                ) {
                                    surface_tris.push([a, b, c]);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if nodes.is_empty() {
        return Err("Gmsh .msh file contained no nodes.".to_string());
    }
    let wireframe_segments = wireframe_from_topology(&nodes, &tetrahedra, &surface_tris);
    Ok(SimMesh {
        node_count: nodes.len(),
        element_count: tetrahedra.len().max(surface_tris.len()),
        element_size,
        backend: backend_label.to_string(),
        nodes,
        tetrahedra,
        surface_tris,
        wireframe_segments,
        is_dirty: false,
        tetrahedra_quadratic,
        surface_tris_quadratic,
    })
}

/// Parse an ASCII Netgen `.vol` mesh file (`points`, `volumelements`, `surfaceelements`) into a [`SimMesh`].
pub fn parse_netgen_vol(text: &str, element_size: f64, backend_label: &str) -> Result<SimMesh, String> {
    let mut lines = text.lines().map(str::trim);
    let mut nodes: Vec<[f64; 3]> = Vec::new();
    let mut tetrahedra: Vec<[usize; 4]> = Vec::new();
    let mut surface_tris: Vec<[usize; 3]> = Vec::new();
    let mut tetrahedra_quadratic: Vec<[usize; 10]> = Vec::new();
    let mut surface_tris_quadratic: Vec<[usize; 6]> = Vec::new();

    while let Some(line) = lines.next() {
        match line {
            "points" => {
                let count: usize = lines.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                for _ in 0..count {
                    let Some(row) = lines.next() else { break };
                    let c: Vec<f64> = row.split_whitespace().filter_map(|v| v.parse().ok()).collect();
                    if c.len() >= 3 {
                        nodes.push([c[0], c[1], c[2]]);
                    }
                }
            }
            "volumeelements" | "volumelements" => {
                let count: usize = lines.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                for _ in 0..count {
                    let Some(row) = lines.next() else { break };
                    let v: Vec<usize> = row.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                    // Netgen format: mat_nr np n1 n2 n3 n4 [...]
                    if v.len() >= 12 && v[1] >= 10 {
                        let m: Vec<usize> = v[2..12].iter().map(|&idx| idx.saturating_sub(1)).collect();
                        let tet10 = [m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[9], m[8]];
                        tetrahedra_quadratic.push(tet10);
                        tetrahedra.push([m[0], m[1], m[2], m[3]]);
                    } else if v.len() >= 6 && v[1] >= 4 {
                        let a = v[2].saturating_sub(1);
                        let b = v[3].saturating_sub(1);
                        let c = v[4].saturating_sub(1);
                        let d = v[5].saturating_sub(1);
                        tetrahedra.push([a, b, c, d]);
                    }
                }
            }
            "surfaceelements" | "surfaceelementsuv" | "surfaceelementsgi" => {
                let count: usize = lines.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                for _ in 0..count {
                    let Some(row) = lines.next() else { break };
                    let v: Vec<usize> = row.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                    // Netgen format: surfnr bcnr domin domout np n1 n2 n3 [...]
                    if v.len() >= 11 && v[4] >= 6 {
                        let m: Vec<usize> = v[5..11].iter().map(|&idx| idx.saturating_sub(1)).collect();
                        surface_tris_quadratic.push([m[0], m[1], m[2], m[3], m[4], m[5]]);
                        surface_tris.push([m[0], m[1], m[2]]);
                    } else if v.len() >= 8 && v[4] >= 3 {
                        let a = v[5].saturating_sub(1);
                        let b = v[6].saturating_sub(1);
                        let c = v[7].saturating_sub(1);
                        surface_tris.push([a, b, c]);
                    }
                }
            }
            _ => {}
        }
    }

    if nodes.is_empty() {
        return Err("Netgen .vol file contained no nodes.".to_string());
    }
    let n_nodes = nodes.len();
    tetrahedra.retain(|&[a, b, c, d]| a < n_nodes && b < n_nodes && c < n_nodes && d < n_nodes);
    surface_tris.retain(|&[a, b, c]| a < n_nodes && b < n_nodes && c < n_nodes);
    let wireframe_segments = wireframe_from_topology(&nodes, &tetrahedra, &surface_tris);
    Ok(SimMesh {
        node_count: nodes.len(),
        element_count: tetrahedra.len().max(surface_tris.len()),
        element_size,
        backend: backend_label.to_string(),
        nodes,
        tetrahedra,
        surface_tris,
        wireframe_segments,
        is_dirty: false,
        tetrahedra_quadratic,
        surface_tris_quadratic,
    })
}

/// External CLI subprocess mesher for Netgen and Gmsh.
#[cfg(not(target_arch = "wasm32"))]
pub struct CliMeshEngine {
    pub backend: MeshBackend,
    pub study_id: String,
    pub custom_dir: String,
    pub custom_exe: String,
}

#[cfg(not(target_arch = "wasm32"))]
impl CliMeshEngine {
    #[cfg(test)]
    pub fn find_binary(backend: MeshBackend) -> Option<std::path::PathBuf> {
        Self::find_binary_configured(backend, "", "")
    }

    pub fn find_binary_configured(backend: MeshBackend, custom_dir: &str, custom_exe: &str) -> Option<std::path::PathBuf> {
        let mut search_dirs: Vec<std::path::PathBuf> = Vec::new();
        let exe_override = custom_exe.trim();
        if !exe_override.is_empty() {
            let p = std::path::PathBuf::from(exe_override);
            if p.is_file() {
                return Some(p);
            }
            if p.is_dir() {
                search_dirs.push(p);
            }
        }
        let dir_override = custom_dir.trim();
        if !dir_override.is_empty() {
            search_dirs.push(std::path::PathBuf::from(dir_override));
        }
        if let Some(exe_bin) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("bin"))) {
            search_dirs.push(exe_bin);
        }
        search_dirs.push(std::path::PathBuf::from("bin"));
        if let Ok(path_var) = std::env::var("PATH") {
            search_dirs.extend(std::env::split_paths(&path_var));
        }
        for name in backend.binary_names() {
            let candidates = [name.to_string(), format!("{name}.exe")];
            for dir in &search_dirs {
                for c in &candidates {
                    let p = dir.join(c);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn estimate_netgen_progress(line: &str, current: f32) -> f32 {
    let t = line.trim();
    if let Some(rest) = t.strip_prefix("Face ") {
        let mut parts = rest.split('/');
        if let (Some(a), Some(b)) = (parts.next(), parts.next())
            && let (Ok(idx), Ok(total)) = (a.trim().parse::<f32>(), b.split_whitespace().next().unwrap_or("").parse::<f32>())
            && total > 0.0
        {
            return current.max(0.10 + 0.45 * (idx / total).clamp(0.0, 1.0));
        }
    }
    let low = t.to_ascii_lowercase();
    if low.contains("load step") || low.contains("load iges") || low.contains("occ module") {
        current.max(0.08)
    } else if low.contains("delaunay meshing") {
        current.max(0.60)
    } else if low.contains("volume optimization") || low.contains("optimize") {
        current.max(0.75)
    } else if low.contains("curve elements") {
        current.max(0.85)
    } else if low.contains("save mesh") {
        current.max(0.92)
    } else if low.contains("meshing done") || low.contains("done!") {
        current.max(0.96)
    } else {
        (current + 0.005).min(0.94)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn estimate_gmsh_progress(line: &str, current: f32) -> f32 {
    let low = line.to_ascii_lowercase();
    if low.contains("meshing 1d") {
        current.max(0.15)
    } else if low.contains("meshing 2d") {
        current.max(0.35)
    } else if low.contains("meshing 3d") {
        current.max(0.60)
    } else if low.contains("optimizing") {
        current.max(0.80)
    } else if low.contains("done meshing") {
        current.max(0.90)
    } else if low.contains("writing") {
        current.max(0.95)
    } else {
        (current + 0.005).min(0.94)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl CliMeshEngine {
    pub fn generate_mesh_streaming(
        &self,
        bodies: &[CadBodyLink],
        params: &MeshParams,
        pid_slot: &std::sync::Arc<std::sync::Mutex<Option<u32>>>,
        cancel_flag: &std::sync::Arc<std::sync::atomic::AtomicBool>,
        on_progress: &(dyn Fn(f32, &str) + Send),
    ) -> Result<SimMesh, String> {
        let Some(binary) = Self::find_binary_configured(self.backend, &self.custom_dir, &self.custom_exe) else {
            return Err(format!(
                "{} executable not found in Settings folder, <exe_dir>/bin/, bin/, or PATH. Run scripts/bundle_sim_engines.sh or use the built-in body-conforming mesher.",
                self.backend.label()
            ));
        };

        let work_dir = std::env::temp_dir().join(format!("tanit_sim_{}", self.study_id));
        std::fs::create_dir_all(&work_dir).map_err(|e| format!("failed to prepare mesh workspace: {e}"))?;

        let input_step = work_dir.join("input.step");
        let output_msh = work_dir.join("mesh.msh");
        let output_vol = work_dir.join("mesh.vol");
        if !input_step.is_file() {
            return Err(format!("{} waiting for STEP export ({} linked bodies).", self.backend.label(), bodies.len()));
        }

        let mut cmd = std::process::Command::new(&binary);
        cmd.current_dir(&work_dir).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        match self.backend {
            MeshBackend::Gmsh => {
                let _runtime = super::ffi_gmsh::describe_gmsh_runtime(&input_step);
                cmd.arg(&input_step);
                params.gmsh.append_cli_args(&mut cmd, params.global_size, params.element_order);
                cmd.arg("-o").arg(&output_msh);
            }
            MeshBackend::Netgen => {
                let _runtime = super::ffi_gmsh::describe_nglib_runtime(&input_step);
                let ng_opt_path = work_dir.join("ng.opt");
                let ng_opt_text = params.netgen.write_ng_opt(params.global_size, params.element_order);
                let _ = std::fs::write(&ng_opt_path, ng_opt_text);
                cmd.arg(format!("-geofile={}", input_step.display())).arg(format!("-meshfile={}", output_vol.display())).arg("-batchmode");
            }
            MeshBackend::Mock => return MockMeshEngine.generate_mesh(bodies, params),
        }

        on_progress(0.05, &format!("Starting {} ({})...", self.backend.label(), binary.display()));
        let mut child = cmd.spawn().map_err(|e| format!("failed to run {}: {e}", self.backend.label()))?;
        if let Ok(mut guard) = pid_slot.lock() {
            *guard = Some(child.id());
        }

        let stderr_handle = child.stderr.take().map(|stderr| {
            std::thread::spawn(move || {
                use std::io::Read;
                let mut buf = String::new();
                let mut reader = std::io::BufReader::new(stderr);
                let _ = reader.read_to_string(&mut buf);
                buf
            })
        });

        let mut progress = 0.05_f32;
        if let Some(stdout) = child.stdout.take() {
            use std::io::BufRead;
            let reader = std::io::BufReader::new(stdout);
            for line in reader.lines() {
                if cancel_flag.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = child.kill();
                    break;
                }
                if let Ok(text) = line {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        progress = match self.backend {
                            MeshBackend::Netgen => estimate_netgen_progress(trimmed, progress),
                            MeshBackend::Gmsh => estimate_gmsh_progress(trimmed, progress),
                            MeshBackend::Mock => progress,
                        };
                        on_progress(progress, trimmed);
                    }
                }
            }
        }

        let status = child.wait().map_err(|e| format!("failed waiting for {}: {e}", self.backend.label()))?;
        if let Ok(mut guard) = pid_slot.lock() {
            *guard = None;
        }
        let stderr = stderr_handle.and_then(|h| h.join().ok()).unwrap_or_default();

        if cancel_flag.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = std::fs::remove_dir_all(&work_dir);
            return Err(format!("{} meshing cancelled by user.", self.backend.label()));
        }

        if !status.success() {
            let _ = std::fs::remove_dir_all(&work_dir);
            return Err(format!("{} exited with {}: {}", self.backend.label(), status, stderr.trim()));
        }

        on_progress(0.97, &format!("Parsing {} output...", self.backend.label()));
        let parsed = match self.backend {
            MeshBackend::Gmsh => std::fs::read_to_string(&output_msh)
                .map_err(|e| format!("missing mesh output: {e}"))
                .and_then(|t| parse_gmsh_msh(&t, params.global_size, self.backend.label())),
            MeshBackend::Netgen => std::fs::read_to_string(&output_vol)
                .map_err(|e| format!("missing mesh output: {e}"))
                .and_then(|t| parse_netgen_vol(&t, params.global_size, self.backend.label())),
            MeshBackend::Mock => MockMeshEngine.generate_mesh(bodies, params),
        };
        let _ = std::fs::remove_dir_all(&work_dir);
        parsed
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl MeshEngine for CliMeshEngine {
    fn generate_mesh(&self, bodies: &[CadBodyLink], params: &MeshParams) -> Result<SimMesh, String> {
        let pid_slot = std::sync::Arc::new(std::sync::Mutex::new(None));
        let cancel_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.generate_mesh_streaming(bodies, params, &pid_slot, &cancel_flag, &|_, _| {})
    }
}
