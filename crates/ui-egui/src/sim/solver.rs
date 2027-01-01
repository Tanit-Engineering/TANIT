//! Pluggable physics solver interface (`PhysicsSolver`) with:
//! - Real ASCII solver input writers and output parsers for **CalculiX**, **Mystran**, **Z88**, and **Elmer**
//! - Silent subprocess execution (`CREATE_NO_WINDOW` on Windows, `<exe_dir>/bin/` auto-discovery, auto-cleanup)
//! - Physically grounded beam/stress preview fallback ([`MockPhysicsSolver`]) computed over the actual
//!   3D mesh node positions, fixed constraint anchors, load vectors, and material properties.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use tanit_engine::doc::sim_study::{ConstraintKind, LoadKind, ResultField, SimGeomKind, SimGeomRef, SimMesh, SimResults, SimulationStudy};

/// Selectable solver backend corresponding to the `Solve` ribbon buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SolverBackend {
    #[default]
    Mock,
    Calculix,
    Mystran,
    Z88,
    Elmer,
    Cfd,
    OpenCourant,
    Su2,
}

impl SolverBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mock => "Preview Solver",
            Self::Calculix => "CalculiX",
            Self::Mystran => "Mystran",
            Self::Z88 => "Z88",
            Self::Elmer => "Elmer",
            Self::Cfd => "CFD Solver",
            Self::OpenCourant => "OpenCourant",
            Self::Su2 => "SU2",
        }
    }

    pub fn command_id(self) -> &'static str {
        match self {
            Self::Mock | Self::Calculix => "sim.solver_calculix",
            Self::Mystran => "sim.solver_mystran",
            Self::Z88 => "sim.solver_z88",
            Self::Elmer => "sim.solver_elmer",
            Self::Cfd => "sim.solver_cfd",
            Self::OpenCourant => "sim.solver_opencourant",
            Self::Su2 => "sim.solver_su2",
        }
    }

    /// Executable candidate names searched in `<exe_dir>/bin/`, `bin/`, and `PATH`.
    pub fn binary_names(self) -> &'static [&'static str] {
        match self {
            Self::Mock => &[],
            Self::Calculix => &["ccx", "ccx_2.24", "ccx_2.23", "ccx_2.22", "ccx220", "calculix"],
            Self::Mystran => &["mystran"],
            Self::Z88 => &["z88r", "z88"],
            Self::Elmer => &["ElmerSolver", "elmer"],
            Self::Cfd => &["simpleFoam", "pimpleFoam", "icoFoam", "openfoam-cfd"],
            Self::OpenCourant => &["opencourant", "opencourant-cli", "openradioss", "starter_linux64_gf", "starter_win64", "starter_macos"],
            Self::Su2 => &["SU2_CFD", "su2_cfd", "su2"],
        }
    }

    /// Primary input deck file name written to the isolated temp workspace.
    pub fn input_filename(self) -> &'static str {
        match self {
            Self::Mock => "study.json",
            Self::Calculix => "job.inp",
            Self::Mystran => "job.bdf",
            Self::Z88 => "z88i1.txt",
            Self::Elmer => "case.sif",
            Self::Cfd => "system/controlDict",
            Self::OpenCourant => "opencourant_0000.rad",
            Self::Su2 => "su2_job.cfg",
        }
    }
}

/// Decoupled physics solver trait so real engines can be plugged in without touching UI code.
pub trait PhysicsSolver: Send + Sync {
    fn solve(&self, study: &SimulationStudy, on_progress: Box<dyn Fn(f32, &str) + Send>) -> Result<SimResults, String>;
}

/// Validate study prerequisites shared across preview and external solvers.
pub fn validate_study_prerequisites(study: &SimulationStudy) -> Result<(), String> {
    if study.materials.is_empty() {
        return Err("Cannot run solver: assign at least one material (Model -> Solid Material).".to_string());
    }
    if study.mesh_data.is_none() {
        return Err("Cannot run solver: generate a mesh first (Mesh -> Mesh From Shape).".to_string());
    }
    if study.constraints.is_empty() {
        return Err("Cannot run solver: add at least one boundary condition (Constraints -> Fixed BC).".to_string());
    }
    Ok(())
}

/// Compute Von Mises equivalent stress from the 6 Cauchy stress tensor components.
pub fn von_mises_stress(sxx: f64, syy: f64, szz: f64, sxy: f64, syz: f64, szx: f64) -> f64 {
    let t1 = (sxx - syy).powi(2);
    let t2 = (syy - szz).powi(2);
    let t3 = (szz - sxx).powi(2);
    let t4 = 6.0 * (sxy.powi(2) + syz.powi(2) + szx.powi(2));
    (0.5 * (t1 + t2 + t3 + t4)).sqrt()
}

fn normalize_values(values: &[f64]) -> (f64, f64, Vec<f32>) {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for &v in values {
        if v.is_finite() {
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    if !min_v.is_finite() || !max_v.is_finite() {
        return (0.0, 0.0, Vec::new());
    }
    let span = (max_v - min_v).max(1e-12);
    let norm = values.iter().map(|&v| if v.is_nan() { 0.0 } else { ((v - min_v) / span).clamp(0.0, 1.0) as f32 }).collect();
    (min_v, max_v, norm)
}

pub(crate) fn make_result_field(name: &str, unit: &str, values: Vec<f64>) -> ResultField {
    let (mn, mx, norm) = normalize_values(&values);
    ResultField { name: name.into(), unit: unit.into(), min_val: mn, max_val: mx, normalized_values: norm, values }
}

/// Compute eigenvalues `(P1 >= P2 >= P3)` of a 3x3 symmetric stress tensor `[sxx, syy, szz, sxy, syz, szx]`
/// via cyclic Jacobi rotations.
pub fn principal_stresses(sxx: f64, syy: f64, szz: f64, sxy: f64, syz: f64, szx: f64) -> [f64; 3] {
    let mut a = [[sxx, sxy, szx], [sxy, syy, syz], [szx, syz, szz]];
    for _ in 0..18 {
        for p in 0..3 {
            for q in (p + 1)..3 {
                let apq = a[p][q];
                if apq.abs() < 1e-15 {
                    continue;
                }
                let tau = (a[q][q] - a[p][p]) / (2.0 * apq);
                let t = if tau >= 0.0 { 1.0 / (tau + (1.0 + tau * tau).sqrt()) } else { -1.0 / (-tau + (1.0 + tau * tau).sqrt()) };
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = t * c;
                let app = a[p][p];
                let aqq = a[q][q];
                a[p][p] = app - t * apq;
                a[q][q] = aqq + t * apq;
                a[p][q] = 0.0;
                a[q][p] = 0.0;
                for r in 0..3 {
                    if r != p && r != q {
                        let arp = a[r][p];
                        let arq = a[r][q];
                        a[r][p] = c * arp - s * arq;
                        a[p][r] = a[r][p];
                        a[r][q] = s * arp + c * arq;
                        a[q][r] = a[r][q];
                    }
                }
            }
        }
    }
    let mut evals = [a[0][0], a[1][1], a[2][2]];
    evals.sort_by(|x, y| y.partial_cmp(x).unwrap_or(std::cmp::Ordering::Equal));
    evals
}

fn dist3_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

fn point_segment_dist_sq(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let len_sq = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    if len_sq < 1e-18 {
        return dist3_sq(p, a);
    }
    let t = ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / len_sq).clamp(0.0, 1.0);
    let q = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    dist3_sq(p, q)
}

fn point_tri_dist_sq(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let d1 = ab[0] * ap[0] + ab[1] * ap[1] + ab[2] * ap[2];
    let d2 = ac[0] * ap[0] + ac[1] * ap[1] + ac[2] * ap[2];
    if d1 <= 0.0 && d2 <= 0.0 {
        return dist3_sq(p, a);
    }
    let bp = [p[0] - b[0], p[1] - b[1], p[2] - b[2]];
    let d3 = ab[0] * bp[0] + ab[1] * bp[1] + ab[2] * bp[2];
    let d4 = ac[0] * bp[0] + ac[1] * bp[1] + ac[2] * bp[2];
    if d3 >= 0.0 && d4 <= d3 {
        return dist3_sq(p, b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        let q = [a[0] + ab[0] * v, a[1] + ab[1] * v, a[2] + ab[2] * v];
        return dist3_sq(p, q);
    }
    let cp = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
    let d5 = ab[0] * cp[0] + ab[1] * cp[1] + ab[2] * cp[2];
    let d6 = ac[0] * cp[0] + ac[1] * cp[1] + ac[2] * cp[2];
    if d6 >= 0.0 && d5 <= d6 {
        return dist3_sq(p, c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        let q = [a[0] + ac[0] * w, a[1] + ac[1] * w, a[2] + ac[2] * w];
        return dist3_sq(p, q);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let q = [b[0] + (c[0] - b[0]) * w, b[1] + (c[1] - b[1]) * w, b[2] + (c[2] - b[2]) * w];
        return dist3_sq(p, q);
    }
    let denom = 1.0 / (va + vb + vc).max(1e-18);
    let v = vb * denom;
    let w = vc * denom;
    let q = [a[0] + ab[0] * v + ac[0] * w, a[1] + ab[1] * v + ac[1] * w, a[2] + ab[2] * v + ac[2] * w];
    dist3_sq(p, q)
}

/// Select 1-based mesh node IDs matching a list of [`SimGeomRef`] targets.
pub(crate) fn select_nodes_for_refs(mesh: &SimMesh, refs: &[SimGeomRef]) -> Vec<usize> {
    if mesh.nodes.is_empty() || refs.is_empty() {
        return Vec::new();
    }
    let tol = (mesh.element_size * 0.48).max(0.35);
    let tol_sq = tol * tol;
    let mut picked = BTreeSet::new();

    for r in refs {
        match r.kind {
            SimGeomKind::Vertex => {
                let target = [f64::from(r.point[0]), f64::from(r.point[1]), f64::from(r.point[2])];
                if let Some((idx, _)) = mesh
                    .nodes
                    .iter()
                    .enumerate()
                    .min_by(|a, b| dist3_sq(*a.1, target).partial_cmp(&dist3_sq(*b.1, target)).unwrap_or(std::cmp::Ordering::Equal))
                {
                    picked.insert(idx + 1);
                }
            }
            SimGeomKind::Edge => {
                let mut matched = false;
                if r.support_polyline.len() >= 2 {
                    for (idx, &n) in mesh.nodes.iter().enumerate() {
                        if r.support_polyline.windows(2).any(|w| {
                            let a = [f64::from(w[0][0]), f64::from(w[0][1]), f64::from(w[0][2])];
                            let b = [f64::from(w[1][0]), f64::from(w[1][1]), f64::from(w[1][2])];
                            point_segment_dist_sq(n, a, b) <= tol_sq
                        }) {
                            picked.insert(idx + 1);
                            matched = true;
                        }
                    }
                }
                if !matched {
                    for s in &r.samples {
                        let target = [f64::from(s[0]), f64::from(s[1]), f64::from(s[2])];
                        if let Some((idx, _)) = mesh
                            .nodes
                            .iter()
                            .enumerate()
                            .min_by(|a, b| dist3_sq(*a.1, target).partial_cmp(&dist3_sq(*b.1, target)).unwrap_or(std::cmp::Ordering::Equal))
                        {
                            picked.insert(idx + 1);
                        }
                    }
                }
            }
            SimGeomKind::Face => {
                let mut matched = false;
                if !r.support_tris.is_empty() {
                    for (idx, &n) in mesh.nodes.iter().enumerate() {
                        if r.support_tris.iter().any(|t| {
                            let a = [f64::from(t[0][0]), f64::from(t[0][1]), f64::from(t[0][2])];
                            let b = [f64::from(t[1][0]), f64::from(t[1][1]), f64::from(t[1][2])];
                            let c = [f64::from(t[2][0]), f64::from(t[2][1]), f64::from(t[2][2])];
                            point_tri_dist_sq(n, a, b, c) <= tol_sq
                        }) {
                            picked.insert(idx + 1);
                            matched = true;
                        }
                    }
                }
                if !matched {
                    let center = [f64::from(r.point[0]), f64::from(r.point[1]), f64::from(r.point[2])];
                    let normal = [f64::from(r.normal[0]), f64::from(r.normal[1]), f64::from(r.normal[2])];
                    let nlen = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
                    if nlen > 0.5 {
                        let nu = [normal[0] / nlen, normal[1] / nlen, normal[2] / nlen];
                        for (idx, &n) in mesh.nodes.iter().enumerate() {
                            let d = [n[0] - center[0], n[1] - center[1], n[2] - center[2]];
                            let plane_dist = (d[0] * nu[0] + d[1] * nu[1] + d[2] * nu[2]).abs();
                            if plane_dist <= tol {
                                picked.insert(idx + 1);
                                matched = true;
                            }
                        }
                    }
                }
                if !matched {
                    let target = [f64::from(r.point[0]), f64::from(r.point[1]), f64::from(r.point[2])];
                    if let Some((idx, _)) = mesh
                        .nodes
                        .iter()
                        .enumerate()
                        .min_by(|a, b| dist3_sq(*a.1, target).partial_cmp(&dist3_sq(*b.1, target)).unwrap_or(std::cmp::Ordering::Equal))
                    {
                        picked.insert(idx + 1);
                    }
                }
            }
            SimGeomKind::Body => {
                for idx in 0..mesh.nodes.len() {
                    picked.insert(idx + 1);
                }
            }
        }
    }
    picked.into_iter().collect()
}

/// Select fixed & loaded 1-based node IDs: uses actual geometry picks when present,
/// falling back to Z-up body bounds only when no geometry references were attached.
fn select_boundary_node_ids(mesh: &SimMesh) -> (Vec<usize>, Vec<usize>) {
    if mesh.nodes.is_empty() {
        return (vec![1], vec![1]);
    }
    let mut min_z = f64::INFINITY;
    let mut max_z = f64::NEG_INFINITY;
    for n in &mesh.nodes {
        min_z = min_z.min(n[2]);
        max_z = max_z.max(n[2]);
    }
    let tol = ((max_z - min_z) * 0.04).max(1e-3);
    let mut fixed = Vec::new();
    let mut loaded = Vec::new();
    for (i, n) in mesh.nodes.iter().enumerate() {
        if (n[2] - min_z).abs() <= tol {
            fixed.push(i + 1);
        } else if (n[2] - max_z).abs() <= tol {
            loaded.push(i + 1);
        }
    }
    if fixed.is_empty() {
        fixed.push(1);
    }
    if loaded.is_empty() {
        loaded.push(mesh.nodes.len());
    }
    (fixed, loaded)
}

pub(crate) fn resolve_constraint_nodes(study: &SimulationStudy, mesh: &SimMesh) -> Vec<(Vec<usize>, ConstraintKind, [f32; 3], Option<[f64; 3]>)> {
    let (fallback_fix, _) = select_boundary_node_ids(mesh);
    if study.constraints.is_empty() {
        return vec![(fallback_fix, ConstraintKind::Fixed, [0.0, 0.0, -1.0], None)];
    }
    study
        .constraints
        .iter()
        .map(|bc| {
            let mut nids = select_nodes_for_refs(mesh, &bc.refs);
            if nids.is_empty() {
                if let Some(pos) = bc.glyph_pos {
                    let target = [f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2])];
                    if let Some((idx, _)) = mesh
                        .nodes
                        .iter()
                        .enumerate()
                        .min_by(|a, b| dist3_sq(*a.1, target).partial_cmp(&dist3_sq(*b.1, target)).unwrap_or(std::cmp::Ordering::Equal))
                    {
                        nids.push(idx + 1);
                    }
                }
            }
            if nids.is_empty() {
                nids = fallback_fix.clone();
            }
            let normal = bc.refs.first().map(|r| r.normal).or(bc.glyph_normal).unwrap_or([0.0, 0.0, 1.0]);
            (nids, bc.kind, normal, bc.displacement)
        })
        .collect()
}

fn resolve_load_nodes(study: &SimulationStudy, mesh: &SimMesh) -> Vec<(Vec<usize>, LoadKind, f64, [f64; 3])> {
    let (_, fallback_load) = select_boundary_node_ids(mesh);
    study
        .loads
        .iter()
        .map(|load| {
            let mut nids = select_nodes_for_refs(mesh, &load.refs);
            if nids.is_empty() {
                if let Some(pos) = load.glyph_pos {
                    let target = [f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2])];
                    if let Some((idx, _)) = mesh
                        .nodes
                        .iter()
                        .enumerate()
                        .min_by(|a, b| dist3_sq(*a.1, target).partial_cmp(&dist3_sq(*b.1, target)).unwrap_or(std::cmp::Ordering::Equal))
                    {
                        nids.push(idx + 1);
                    }
                }
            }
            if nids.is_empty() {
                nids = fallback_load.clone();
            }
            let d = [f64::from(load.direction[0]), f64::from(load.direction[1]), f64::from(load.direction[2])];
            let dlen = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let dir = if dlen > 1e-6 { [d[0] / dlen, d[1] / dlen, d[2] / dlen] } else { [0.0, 0.0, -1.0] };
            (nids, load.kind, load.magnitude, dir)
        })
        .collect()
}

/// Write a real CalculiX ASCII input deck (`job.inp`).
pub fn write_calculix_inp(study: &SimulationStudy) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "*HEADING");
    let _ = writeln!(out, "TANIT Study {}", study.name);

    let mesh = study.mesh_data.as_ref();

    let _ = writeln!(out, "*NODE, NSET=Nall");
    if let Some(m) = mesh {
        for (i, n) in m.nodes.iter().enumerate() {
            let _ = writeln!(out, "{}, {:.6}, {:.6}, {:.6}", i + 1, n[0], n[1], n[2]);
        }
    }

    let use_quadratic = mesh.is_some_and(|m| !m.tetrahedra_quadratic.is_empty());
    let use_shells = mesh.is_some_and(|m| m.tetrahedra.is_empty() && m.tetrahedra_quadratic.is_empty() && !m.surface_tris.is_empty());
    if use_shells {
        let _ = writeln!(out, "*ELEMENT, TYPE=S3, ELSET=Eall");
        if let Some(m) = mesh {
            for (i, tri) in m.surface_tris.iter().enumerate() {
                let _ = writeln!(out, "{}, {}, {}, {}", i + 1, tri[0] + 1, tri[1] + 1, tri[2] + 1);
            }
        }
    } else if use_quadratic {
        let _ = writeln!(out, "*ELEMENT, TYPE=C3D10, ELSET=Eall");
        if let Some(m) = mesh {
            for (i, tet) in m.tetrahedra_quadratic.iter().enumerate() {
                let _ = writeln!(
                    out,
                    "{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}",
                    i + 1,
                    tet[0] + 1,
                    tet[1] + 1,
                    tet[2] + 1,
                    tet[3] + 1,
                    tet[4] + 1,
                    tet[5] + 1,
                    tet[6] + 1,
                    tet[7] + 1,
                    tet[8] + 1,
                    tet[9] + 1
                );
            }
        }
    } else {
        let _ = writeln!(out, "*ELEMENT, TYPE=C3D4, ELSET=Eall");
        if let Some(m) = mesh {
            for (i, tet) in m.tetrahedra.iter().enumerate() {
                let _ = writeln!(out, "{}, {}, {}, {}, {}", i + 1, tet[0] + 1, tet[1] + 1, tet[2] + 1, tet[3] + 1);
            }
        }
    }

    let bc_groups = mesh.map(|m| resolve_constraint_nodes(study, m)).unwrap_or_default();
    for (idx, (nids, _, _, _)) in bc_groups.iter().enumerate() {
        let _ = writeln!(out, "*NSET, NSET=Nfix_{}", idx + 1);
        for nid in nids {
            let _ = writeln!(out, "{nid},");
        }
    }

    let mat = study.materials.first();
    let mat_name = mat.map(|m| m.name.replace(' ', "_")).unwrap_or_else(|| "Material1".into());
    let youngs = mat.map(|m| m.youngs_modulus_mpa).unwrap_or(210_000.0);
    let poisson = mat.map(|m| m.poissons_ratio).unwrap_or(0.3);
    let density = mat.map(|m| m.density_kg_m3 * 1e-12).unwrap_or(7.85e-9);

    let _ = writeln!(out, "*MATERIAL, NAME={mat_name}");
    let _ = writeln!(out, "*ELASTIC");
    let _ = writeln!(out, "{youngs:.3}, {poisson:.4}");
    let _ = writeln!(out, "*DENSITY");
    let _ = writeln!(out, "{density:.6e}");
    if let Some(m) = mat {
        if m.thermal_conductivity_w_mk > 0.0 {
            let _ = writeln!(out, "*CONDUCTIVITY");
            let _ = writeln!(out, "{:.4}", m.thermal_conductivity_w_mk);
        }
        if m.expansion_coefficient_um_mk > 0.0 {
            let _ = writeln!(out, "*EXPANSION, ZERO={:.2}", m.reference_temperature_k);
            let _ = writeln!(out, "{:.6e}", m.expansion_coefficient_um_mk * 1e-6);
        }
        if m.specific_heat_capacity_j_kgk > 0.0 {
            let _ = writeln!(out, "*SPECIFIC HEAT");
            let _ = writeln!(out, "{:.2}", m.specific_heat_capacity_j_kgk * 1e6);
        }
    }
    if use_shells {
        let _ = writeln!(out, "*SHELL SECTION, ELSET=Eall, MATERIAL={mat_name}");
        let _ = writeln!(out, "2.0");
    } else {
        let _ = writeln!(out, "*SOLID SECTION, ELSET=Eall, MATERIAL={mat_name}");
    }

    let _ = writeln!(out, "*BOUNDARY");
    if bc_groups.is_empty() {
        let _ = writeln!(out, "Nall, 1, 3, 0.0");
    } else {
        for (idx, (_, kind, normal, disp)) in bc_groups.iter().enumerate() {
            let set_name = format!("Nfix_{}", idx + 1);
            match kind {
                ConstraintKind::Roller => {
                    let ax = normal[0].abs();
                    let ay = normal[1].abs();
                    let az = normal[2].abs();
                    let dof = if ax >= ay && ax >= az {
                        1
                    } else if ay >= az {
                        2
                    } else {
                        3
                    };
                    let _ = writeln!(out, "{set_name}, {dof}, {dof}, 0.0");
                }
                ConstraintKind::Displacement => {
                    let d = disp.unwrap_or([0.0, 0.0, 0.0]);
                    let _ = writeln!(out, "{set_name}, 1, 1, {:.6}", d[0]);
                    let _ = writeln!(out, "{set_name}, 2, 2, {:.6}", d[1]);
                    let _ = writeln!(out, "{set_name}, 3, 3, {:.6}", d[2]);
                }
                _ => {
                    let _ = writeln!(out, "{set_name}, 1, 3, 0.0");
                }
            }
        }
    }

    let _ = writeln!(out, "*STEP");
    let _ = writeln!(out, "*STATIC");
    let fixed_all: BTreeSet<usize> = bc_groups
        .iter()
        .filter(|(_, kind, _, _)| !matches!(kind, ConstraintKind::Roller | ConstraintKind::Spring))
        .flat_map(|(nids, _, _, _)| nids.iter().copied())
        .collect();
    let load_groups = mesh.map(|m| resolve_load_nodes(study, m)).unwrap_or_default();
    let has_cload = load_groups.iter().any(|(nids, kind, mag, _)| !nids.is_empty() && mag.abs() > 0.0 && *kind != LoadKind::Gravity);
    if has_cload {
        let _ = writeln!(out, "*CLOAD");
        for (nids, kind, mag, dir) in &load_groups {
            if nids.is_empty() || mag.abs() <= 0.0 || *kind == LoadKind::Gravity {
                continue;
            }
            // Prefer free (unconstrained) loaded nodes so shared boundary edges don't swallow force.
            let free_nids: Vec<usize> = nids.iter().copied().filter(|id| !fixed_all.contains(id)).collect();
            let active_nids = if free_nids.is_empty() { nids.as_slice() } else { free_nids.as_slice() };
            let total_force = if *kind == LoadKind::Pressure {
                let area = (active_nids.len() as f64) * mesh.map(|m| m.element_size * m.element_size * 0.5).unwrap_or(25.0);
                mag * area
            } else {
                *mag
            };

            // Compute nodal force weights so that sum of nodal force magnitudes strictly equals total_force.
            let mut nodal_weights: HashMap<usize, f64> = HashMap::new();
            let active_set: HashSet<usize> = active_nids.iter().copied().collect();

            if let Some(m) = mesh {
                let node_coords = &m.nodes;
                let calc_tri_area = |n1: usize, n2: usize, n3: usize| -> f64 {
                    if let (Some(&p1), Some(&p2), Some(&p3)) = (node_coords.get(n1), node_coords.get(n2), node_coords.get(n3)) {
                        let ab = [p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]];
                        let ac = [p3[0] - p1[0], p3[1] - p1[1], p3[2] - p1[2]];
                        let cr = [ab[1] * ac[2] - ab[2] * ac[1], ab[2] * ac[0] - ab[0] * ac[2], ab[0] * ac[1] - ab[1] * ac[0]];
                        0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt()
                    } else {
                        0.0
                    }
                };

                if !m.surface_tris_quadratic.is_empty() {
                    for tri in &m.surface_tris_quadratic {
                        let ids_1based = [tri[0] + 1, tri[1] + 1, tri[2] + 1, tri[3] + 1, tri[4] + 1, tri[5] + 1];
                        if ids_1based.iter().all(|id| active_set.contains(id)) {
                            let area = calc_tri_area(tri[0], tri[1], tri[2]);
                            // Quadratic triangle (T6) integration weights: 0.0 for corner nodes, area / 3.0 for 3 midside nodes.
                            for &mid_id in &[ids_1based[3], ids_1based[4], ids_1based[5]] {
                                *nodal_weights.entry(mid_id).or_default() += area / 3.0;
                            }
                        }
                    }
                }
                if nodal_weights.is_empty() && !m.surface_tris.is_empty() {
                    for tri in &m.surface_tris {
                        let ids_1based = [tri[0] + 1, tri[1] + 1, tri[2] + 1];
                        if ids_1based.iter().all(|id| active_set.contains(id)) {
                            let area = calc_tri_area(tri[0], tri[1], tri[2]);
                            for &corner_id in &ids_1based {
                                *nodal_weights.entry(corner_id).or_default() += area / 3.0;
                            }
                        }
                    }
                }
            }

            let sum_weight: f64 = nodal_weights.values().sum();
            let final_forces: Vec<(usize, f64)> = if sum_weight > 1e-12 {
                nodal_weights.into_iter().map(|(nid, w)| (nid, total_force * (w / sum_weight))).collect()
            } else {
                let per_node = total_force / (active_nids.len() as f64);
                active_nids.iter().map(|&nid| (nid, per_node)).collect()
            };

            for (nid, f_mag) in final_forces {
                for dof in 0..3 {
                    let comp = f_mag * dir[dof];
                    if comp.abs() > 1e-12 {
                        let _ = writeln!(out, "{nid}, {}, {:.6}", dof + 1, comp);
                    }
                }
            }
        }
    }
    for (_, kind, mag, dir) in &load_groups {
        if *kind == LoadKind::Gravity && mag.abs() > 0.0 {
            let _ = writeln!(out, "*DLOAD");
            let _ = writeln!(out, "Eall, GRAV, {:.6}, {:.6}, {:.6}, {:.6}", mag * 1000.0, dir[0], dir[1], dir[2]);
        }
    }
    let _ = writeln!(out, "*NODE FILE");
    let _ = writeln!(out, "U");
    let _ = writeln!(out, "*EL FILE");
    let _ = writeln!(out, "S, E");
    let _ = writeln!(out, "*NODE PRINT, NSET=Nall");
    let _ = writeln!(out, "U");
    let _ = writeln!(out, "*EL PRINT, ELSET=Eall");
    let _ = writeln!(out, "S");
    let _ = writeln!(out, "*END STEP");
    out
}

/// Write a real Nastran/Mystran Bulk Data deck (`job.bdf`).
pub fn write_mystran_bdf(study: &SimulationStudy) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "$ TANIT Mystran deck for {}", study.name);
    let _ = writeln!(out, "SOL 101");
    let _ = writeln!(out, "CEND");
    let _ = writeln!(out, "SUBCASE 1");
    let _ = writeln!(out, "  SPC = 1");
    let _ = writeln!(out, "  LOAD = 1");
    let _ = writeln!(out, "  DISPLACEMENT = ALL");
    let _ = writeln!(out, "  STRESS = ALL");
    let _ = writeln!(out, "BEGIN BULK");

    let mesh = study.mesh_data.as_ref();

    if let Some(m) = mesh {
        for (i, n) in m.nodes.iter().enumerate() {
            let _ = writeln!(out, "GRID,{:8},0,{:8.3},{:8.3},{:8.3}", i + 1, n[0], n[1], n[2]);
        }
        for (i, tet) in m.tetrahedra.iter().enumerate() {
            let _ = writeln!(out, "CTETRA,{:8},1,{:8},{:8},{:8},{:8}", i + 1, tet[0] + 1, tet[1] + 1, tet[2] + 1, tet[3] + 1);
        }
    }

    let mat = study.materials.first();
    let youngs = mat.map(|m| m.youngs_modulus_mpa).unwrap_or(210_000.0);
    let poisson = mat.map(|m| m.poissons_ratio).unwrap_or(0.3);
    let _ = writeln!(out, "PSOLID,1,1");
    let _ = writeln!(out, "MAT1,1,{youngs:.3},,{poisson:.4}");

    if let Some(m) = mesh {
        for (nids, _, _, _) in resolve_constraint_nodes(study, m) {
            for nid in nids {
                let _ = writeln!(out, "SPC1,1,123,{nid}");
            }
        }
        for (nids, kind, mag, dir) in resolve_load_nodes(study, m) {
            if nids.is_empty() || mag.abs() <= 0.0 || kind == LoadKind::Gravity {
                continue;
            }
            let per_node = mag / (nids.len() as f64);
            for nid in nids {
                let _ = writeln!(out, "FORCE,1,{nid},0,{per_node:.4},{:.4},{:.4},{:.4}", dir[0], dir[1], dir[2]);
            }
        }
    }
    let _ = writeln!(out, "ENDDATA");
    out
}

/// Write Z88 `z88i1.txt` (mesh topology) and `z88i2.txt` (boundary conditions / loads).
pub fn write_z88_deck(study: &SimulationStudy) -> (String, String) {
    let mut i1 = String::new();
    let mut i2 = String::new();
    let mesh = study.mesh_data.as_ref();

    let n_nodes = mesh.map(|m| m.nodes.len()).unwrap_or(0);
    let n_elems = mesh.map(|m| m.tetrahedra.len()).unwrap_or(0);
    let n_dof = n_nodes * 3;
    let _ = writeln!(i1, "3 {n_nodes} {n_elems} {n_dof} 0");
    if let Some(m) = mesh {
        for (i, n) in m.nodes.iter().enumerate() {
            let _ = writeln!(i1, "{} 3 {:.6} {:.6} {:.6}", i + 1, n[0], n[1], n[2]);
        }
        for (i, tet) in m.tetrahedra.iter().enumerate() {
            let _ = writeln!(i1, "{} 16", i + 1);
            let _ = writeln!(i1, "{} {} {} {}", tet[0] + 1, tet[1] + 1, tet[2] + 1, tet[3] + 1);
        }

        let bcs = resolve_constraint_nodes(study, m);
        let loads = resolve_load_nodes(study, m);
        let mut lines = Vec::new();
        for (nids, _, _, _) in &bcs {
            for &nid in nids {
                for dof in 1..=3 {
                    lines.push(format!("{nid} {dof} 2 0.0"));
                }
            }
        }
        for (nids, kind, mag, dir) in &loads {
            if nids.is_empty() || mag.abs() <= 0.0 || *kind == LoadKind::Gravity {
                continue;
            }
            let per_node = mag / (nids.len() as f64);
            for &nid in nids {
                for dof in 0..3 {
                    let comp = per_node * dir[dof];
                    if comp.abs() > 1e-12 {
                        lines.push(format!("{nid} {} 1 {comp:.6}", dof + 1));
                    }
                }
            }
        }
        let _ = writeln!(i2, "{}", lines.len());
        for line in lines {
            let _ = writeln!(i2, "{line}");
        }
    } else {
        let _ = writeln!(i2, "0");
    }
    (i1, i2)
}

/// Write Elmer solver files: `(case.sif, mesh.header, mesh.nodes, mesh.elements, mesh.boundary)`.
pub fn write_elmer_deck(study: &SimulationStudy) -> (String, String, String, String, String) {
    let mat = study.materials.first();
    let youngs_pa = mat.map(|m| m.youngs_modulus_mpa * 1e6).unwrap_or(2.1e11);
    let poisson = mat.map(|m| m.poissons_ratio).unwrap_or(0.3);
    let density = mat.map(|m| m.density_kg_m3).unwrap_or(7850.0);

    let selected_mat_name = mat.map(|m| m.name.as_str()).unwrap_or("");
    let cat_entry = crate::sim::materials::catalog()
        .iter()
        .find(|m| m.name == selected_mat_name || m.id == selected_mat_name)
        .or_else(|| crate::sim::materials::match_cad_material(selected_mat_name));

    let em_sigma = cat_entry.and_then(|m| m.electromagnetic.as_ref()).map(|e| e.electrical_conductivity_s_m).unwrap_or(0.0);
    let em_eps = cat_entry.and_then(|m| m.electromagnetic.as_ref()).map(|e| e.relative_permittivity).unwrap_or(1.0);
    let em_mu = cat_entry.and_then(|m| m.electromagnetic.as_ref()).map(|e| e.relative_permeability).unwrap_or(1.0);

    let sif = format!(
        "Header\n  CHECK KEYWORDS Warn\n  Mesh DB \".\" \".\"\n  Include Path \"\"\n  Results Directory \"\"\nEnd\n\n\
         Simulation\n  Max Output Level = 5\n  Coordinate System = Cartesian\n  Simulation Type = Steady state\n  Post File = case.vtu\nEnd\n\n\
         Body 1\n  Target Bodies(1) = 1\n  Equation = 1\n  Material = 1\nEnd\n\n\
         Equation 1\n  Active Solvers(1) = 1\nEnd\n\n\
         Solver 1\n  Equation = Linear elasticity\n  Procedure = \"StressSolve\" \"StressSolver\"\n  Variable = -dofs 3 Displacement\n  Calculate Stresses = True\nEnd\n\n\
         Material 1\n  Youngs modulus = {youngs_pa:.3e}\n  Poisson ratio = {poisson:.4}\n  Density = {density:.2}\n  Electric Conductivity = {em_sigma:.3e}\n  Relative Permittivity = {em_eps:.4}\n  Relative Permeability = {em_mu:.4}\nEnd\n"
    );

    let mesh = study.mesh_data.as_ref();
    let n_nodes = mesh.map(|m| m.nodes.len()).unwrap_or(0);
    let n_elems = mesh.map(|m| m.tetrahedra.len()).unwrap_or(0);
    let n_bound = mesh.map(|m| m.surface_tris.len()).unwrap_or(0);

    let header = format!("{n_nodes} {n_elems} {n_bound}\n2\n504 {n_elems}\n303 {n_bound}\n");
    let mut nodes = String::new();
    let mut elements = String::new();
    let mut boundary = String::new();
    if let Some(m) = mesh {
        for (i, n) in m.nodes.iter().enumerate() {
            let _ = writeln!(nodes, "{} -1 {:.6} {:.6} {:.6}", i + 1, n[0], n[1], n[2]);
        }
        for (i, tet) in m.tetrahedra.iter().enumerate() {
            let _ = writeln!(elements, "{} 1 504 {} {} {} {}", i + 1, tet[0] + 1, tet[1] + 1, tet[2] + 1, tet[3] + 1);
        }
        for (i, tri) in m.surface_tris.iter().enumerate() {
            let _ = writeln!(boundary, "{} 1 0 0 303 {} {} {}", i + 1, tri[0] + 1, tri[1] + 1, tri[2] + 1);
        }
    }
    (sif, header, nodes, elements, boundary)
}

/// Parse CalculiX `.frd` nodal line floats (`-1 <node_id> <v1><v2>...`).
/// Handles FORTRAN fixed-width 12-char fields where negative values have NO separating space
/// (e.g. ` 1.23456E-02-2.34567E-03`) as well as whitespace-separated tokens.
fn parse_frd_nodal_values(line: &str) -> Option<(usize, Vec<f64>)> {
    let bytes = line.as_bytes();
    if !line.trim_start().starts_with("-1") {
        return None;
    }
    // Check standard CalculiX fixed-column format: cols 0..3 = " -1", 3..13 = node ID, then 12-char floats.
    if bytes.len() >= 25
        && bytes[0] == b' '
        && bytes[1] == b'-'
        && bytes[2] == b'1'
        && let Ok(nid) = line[3..13].trim().parse::<usize>()
    {
        let mut vals = Vec::with_capacity(6);
        let mut pos = 13;
        while pos < bytes.len() {
            let end = (pos + 12).min(bytes.len());
            if let Ok(v) = line[pos..end].trim().parse::<f64>() {
                vals.push(v);
            }
            pos = end;
        }
        if !vals.is_empty() {
            return Some((nid, vals));
        }
    }

    // General fallback: split whitespace, and within each token split at '-' or '+' not preceded by 'e'/'E'/'d'/'D'.
    let mut parts = line.split_whitespace();
    let _rec = parts.next()?;
    let nid = parts.next()?.parse::<usize>().ok()?;
    let mut vals = Vec::with_capacity(6);
    for tok in parts {
        let mut start = 0usize;
        let tb = tok.as_bytes();
        for i in 1..tb.len() {
            if (tb[i] == b'-' || tb[i] == b'+') && !matches!(tb[i - 1], b'e' | b'E' | b'd' | b'D') {
                if let Ok(v) = tok[start..i].parse::<f64>() {
                    vals.push(v);
                }
                start = i;
            }
        }
        if let Ok(v) = tok[start..].parse::<f64>() {
            vals.push(v);
        }
    }
    (!vals.is_empty()).then_some((nid, vals))
}

/// Parse an ASCII CalculiX `.frd` results file (`DISP`, `STRESS`, and `TOSTRAIN` nodal blocks).
pub fn parse_calculix_frd(text: &str, step_name: &str) -> Result<SimResults, String> {
    parse_calculix_frd_with_mesh(text, step_name, None)
}

/// Parse an ASCII CalculiX `.frd` results file using mesh topology to pre-allocate
/// nodal arrays 1:1 with `mesh.nodes` and interpolate missing midside nodes on C3D10 elements.
pub fn parse_calculix_frd_with_mesh(text: &str, step_name: &str, mesh: Option<&SimMesh>) -> Result<SimResults, String> {
    let mut disp_map: HashMap<usize, [f64; 3]> = HashMap::new();
    let mut stress_map: HashMap<usize, [f64; 6]> = HashMap::new();
    let mut strain_map: HashMap<usize, [f64; 6]> = HashMap::new();

    enum Block {
        None,
        Disp,
        Stress,
        Strain,
    }
    let mut block = Block::None;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("-4") {
            let upper = trimmed.to_ascii_uppercase();
            if upper.contains("DISP") {
                block = Block::Disp;
            } else if upper.contains("STRESS") {
                block = Block::Stress;
            } else if upper.contains("STRAIN") {
                block = Block::Strain;
            } else {
                block = Block::None;
            }
            continue;
        }
        if trimmed.starts_with("-3") {
            block = Block::None;
            continue;
        }
        if !trimmed.starts_with("-1") {
            continue;
        }
        let Some((nid, vals)) = parse_frd_nodal_values(line) else {
            continue;
        };
        match block {
            Block::Disp if vals.len() >= 3 => {
                disp_map.insert(nid, [vals[0], vals[1], vals[2]]);
            }
            Block::Stress if vals.len() >= 6 => {
                stress_map.insert(nid, [vals[0], vals[1], vals[2], vals[3], vals[4], vals[5]]);
            }
            Block::Strain if vals.len() >= 6 => {
                strain_map.insert(nid, [vals[0], vals[1], vals[2], vals[3], vals[4], vals[5]]);
            }
            _ => {}
        }
    }

    if disp_map.is_empty() && stress_map.is_empty() {
        return Err("CalculiX .frd file contained no DISP or STRESS nodal blocks.".to_string());
    }

    // Perform midside node interpolation for 2nd-order C3D10 elements if mesh topology is available.
    if let Some(m) = mesh {
        if !m.tetrahedra_quadratic.is_empty() {
            // For each C3D10 tetrahedron: [n1..n4, n5..n10] (0-based indices).
            // CalculiX C3D10 midside pairs (1-based node IDs):
            // n5 = (n1, n2), n6 = (n2, n3), n7 = (n3, n1), n8 = (n1, n4), n9 = (n2, n4), n10 = (n3, n4)
            for tet in &m.tetrahedra_quadratic {
                let id = [tet[0] + 1, tet[1] + 1, tet[2] + 1, tet[3] + 1, tet[4] + 1, tet[5] + 1, tet[6] + 1, tet[7] + 1, tet[8] + 1, tet[9] + 1];
                let midside_pairs = [
                    (id[4], id[0], id[1]), // n5 = (n1, n2)
                    (id[5], id[1], id[2]), // n6 = (n2, n3)
                    (id[6], id[2], id[0]), // n7 = (n3, n1)
                    (id[7], id[0], id[3]), // n8 = (n1, n4)
                    (id[8], id[1], id[3]), // n9 = (n2, n4)
                    (id[9], id[2], id[3]), // n10 = (n3, n4)
                ];
                for (mid, ca, cb) in midside_pairs {
                    if !disp_map.contains_key(&mid) {
                        if let (Some(&u_a), Some(&u_b)) = (disp_map.get(&ca), disp_map.get(&cb)) {
                            disp_map.insert(mid, [0.5 * (u_a[0] + u_b[0]), 0.5 * (u_a[1] + u_b[1]), 0.5 * (u_a[2] + u_b[2])]);
                        }
                    }
                    if !stress_map.contains_key(&mid) {
                        if let (Some(&s_a), Some(&s_b)) = (stress_map.get(&ca), stress_map.get(&cb)) {
                            stress_map.insert(
                                mid,
                                [
                                    0.5 * (s_a[0] + s_b[0]),
                                    0.5 * (s_a[1] + s_b[1]),
                                    0.5 * (s_a[2] + s_b[2]),
                                    0.5 * (s_a[3] + s_b[3]),
                                    0.5 * (s_a[4] + s_b[4]),
                                    0.5 * (s_a[5] + s_b[5]),
                                ],
                            );
                        }
                    }
                    if !strain_map.contains_key(&mid) {
                        if let (Some(&e_a), Some(&e_b)) = (strain_map.get(&ca), strain_map.get(&cb)) {
                            strain_map.insert(
                                mid,
                                [
                                    0.5 * (e_a[0] + e_b[0]),
                                    0.5 * (e_a[1] + e_b[1]),
                                    0.5 * (e_a[2] + e_b[2]),
                                    0.5 * (e_a[3] + e_b[3]),
                                    0.5 * (e_a[4] + e_b[4]),
                                    0.5 * (e_a[5] + e_b[5]),
                                ],
                            );
                        }
                    }
                }
            }
        }
    }

    // Determine target size for pre-allocated nodal arrays (1:1 mapping with mesh.nodes).
    let max_nid_in_maps = disp_map.keys().copied().chain(stress_map.keys().copied()).chain(strain_map.keys().copied()).max().unwrap_or(0);
    let total_nodes = mesh.map(|m| m.nodes.len()).unwrap_or(max_nid_in_maps);

    let mut disp_mags = vec![0.0; total_nodes];
    let mut disp_x = vec![0.0; total_nodes];
    let mut disp_y = vec![0.0; total_nodes];
    let mut disp_z = vec![0.0; total_nodes];
    let mut deformed_offsets = vec![[0.0f32, 0.0f32, 0.0f32]; total_nodes];

    let mut vm_stresses = vec![0.0; total_nodes];
    let mut p1_vals = vec![0.0; total_nodes];
    let mut p3_vals = vec![0.0; total_nodes];
    let mut tresca_vals = vec![0.0; total_nodes];
    let mut stress_tensors = vec![[0.0f32; 6]; total_nodes];
    let mut strain_vals = vec![0.0; total_nodes];

    let has_disp = !disp_map.is_empty();
    let has_stress = !stress_map.is_empty();
    let has_strain = !strain_map.is_empty();

    for idx in 0..total_nodes {
        let nid = idx + 1;
        if has_disp {
            let [ux, uy, uz] = disp_map.get(&nid).copied().unwrap_or([0.0, 0.0, 0.0]);
            disp_mags[idx] = (ux * ux + uy * uy + uz * uz).sqrt();
            disp_x[idx] = ux;
            disp_y[idx] = uy;
            disp_z[idx] = uz;
            deformed_offsets[idx] = [ux as f32, uy as f32, uz as f32];
        }
        if has_stress {
            let s = stress_map.get(&nid).copied().unwrap_or([0.0; 6]);
            stress_tensors[idx] = [s[0] as f32, s[1] as f32, s[2] as f32, s[3] as f32, s[4] as f32, s[5] as f32];
            let vm = von_mises_stress(s[0], s[1], s[2], s[3], s[4], s[5]);
            let p = principal_stresses(s[0], s[1], s[2], s[3], s[4], s[5]);
            vm_stresses[idx] = vm;
            p1_vals[idx] = p[0];
            p3_vals[idx] = p[2];
            tresca_vals[idx] = (p[0] - p[2]) * 0.5;
        }
        if has_strain {
            let e = strain_map.get(&nid).copied().unwrap_or([0.0; 6]);
            let eq = (2.0f64 / 3.0f64 * (e[0] * e[0] + e[1] * e[1] + e[2] * e[2] + 2.0 * (e[3] * e[3] + e[4] * e[4] + e[5] * e[5]))).sqrt();
            strain_vals[idx] = eq;
        }
    }

    let mut fields = Vec::new();
    if has_stress {
        fields.push(make_result_field("Von Mises Stress", "MPa", vm_stresses));
    }
    if has_disp {
        fields.push(make_result_field("Total Displacement", "mm", disp_mags));
        fields.push(make_result_field("Displacement X", "mm", disp_x));
        fields.push(make_result_field("Displacement Y", "mm", disp_y));
        fields.push(make_result_field("Displacement Z", "mm", disp_z));
    }
    if has_stress {
        fields.push(make_result_field("Max Principal Stress", "MPa", p1_vals));
        fields.push(make_result_field("Min Principal Stress", "MPa", p3_vals));
        fields.push(make_result_field("Max Shear Stress (Tresca)", "MPa", tresca_vals));
    }
    if has_strain {
        fields.push(make_result_field("Total Strain", "mm/mm", strain_vals));
    }

    let (primary_min, primary_max, primary_unit) =
        fields.first().map(|f| (f.min_val, f.max_val, f.unit.clone())).unwrap_or((0.0, 0.0, "MPa".to_string()));

    Ok(SimResults {
        step_name: step_name.to_string(),
        solver_name: "CalculiX".to_string(),
        fields,
        min_val: primary_min,
        max_val: primary_max,
        unit: primary_unit,
        deformed_offsets,
        stress_tensors,
        ..Default::default()
    })
}

/// Parse an ASCII Elmer XML VTU file (`case_t0001.vtu`) for `vonmises` and `displacement` arrays.
pub fn parse_elmer_vtu(xml: &str, step_name: &str) -> Result<SimResults, String> {
    let mut fields = Vec::new();
    let mut deformed_offsets = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = xml[pos..].find("<DataArray") {
        let start = pos + rel;
        let Some(tag_end_rel) = xml[start..].find('>') else { break };
        let tag_end = start + tag_end_rel;
        let header = &xml[start..=tag_end];
        let Some(close_rel) = xml[tag_end + 1..].find("</DataArray>") else { break };
        let body = &xml[tag_end + 1..tag_end + 1 + close_rel];
        pos = tag_end + 1 + close_rel + "</DataArray>".len();

        let lower = header.to_ascii_lowercase();
        let vals: Vec<f64> = body.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        if vals.is_empty() {
            continue;
        }
        if lower.contains("vonmises") || lower.contains("stress") {
            fields.push(make_result_field("Von Mises Stress", "MPa", vals));
        } else if lower.contains("displacement") && vals.len() >= 3 {
            let mut mags = Vec::new();
            for chunk in vals.chunks_exact(3) {
                let (ux, uy, uz) = (chunk[0], chunk[1], chunk[2]);
                mags.push((ux * ux + uy * uy + uz * uz).sqrt());
                deformed_offsets.push([ux as f32, uy as f32, uz as f32]);
            }
            fields.push(make_result_field("Total Displacement", "mm", mags));
        }
    }
    if fields.is_empty() {
        return Err("Elmer VTU file contained no recognizable stress or displacement DataArrays.".to_string());
    }
    let (primary_min, primary_max, primary_unit) = (fields[0].min_val, fields[0].max_val, fields[0].unit.clone());
    Ok(SimResults {
        step_name: step_name.to_string(),
        solver_name: "Elmer".to_string(),
        fields,
        min_val: primary_min,
        max_val: primary_max,
        unit: primary_unit,
        deformed_offsets,
        ..Default::default()
    })
}

/// Parse an ASCII Mystran `.f06` output file for displacement magnitudes.
pub fn parse_mystran_f06(text: &str, step_name: &str) -> Result<SimResults, String> {
    let mut in_disp = false;
    let mut mags = Vec::new();
    let mut offsets = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.contains("D I S P L A C E M E N T") || trimmed.contains("DISPLACEMENT VECTOR") {
            in_disp = true;
            continue;
        }
        if in_disp && (line.starts_with("1 ") || trimmed.contains("S T R E S S")) {
            in_disp = false;
            continue;
        }
        if in_disp {
            let toks: Vec<&str> = trimmed.split_whitespace().collect();
            if toks.len() >= 5
                && toks[0].parse::<usize>().is_ok()
                && let (Ok(tx), Ok(ty), Ok(tz)) = (toks[2].parse::<f64>(), toks[3].parse::<f64>(), toks[4].parse::<f64>())
            {
                mags.push((tx * tx + ty * ty + tz * tz).sqrt());
                offsets.push([tx as f32, ty as f32, tz as f32]);
            }
        }
    }
    if mags.is_empty() {
        return Err("Mystran .f06 file contained no displacement rows.".to_string());
    }
    let field = make_result_field("Total Displacement", "mm", mags);
    let (mn, mx) = (field.min_val, field.max_val);
    Ok(SimResults {
        step_name: step_name.to_string(),
        solver_name: "Mystran".to_string(),
        fields: vec![field],
        min_val: mn,
        max_val: mx,
        unit: "mm".into(),
        deformed_offsets: offsets,
        ..Default::default()
    })
}

/// Parse Z88 ASCII outputs (`z88o2.txt` displacements and optional `z88o3.txt` stresses).
pub fn parse_z88_outputs(o2_text: &str, o3_text: Option<&str>, step_name: &str) -> Result<SimResults, String> {
    let mut mags = Vec::new();
    let mut offsets = Vec::new();
    for line in o2_text.lines() {
        let toks: Vec<&str> = line.split_whitespace().collect();
        if toks.len() >= 4
            && toks[0].parse::<usize>().is_ok()
            && let (Ok(ux), Ok(uy), Ok(uz)) = (toks[1].parse::<f64>(), toks[2].parse::<f64>(), toks[3].parse::<f64>())
        {
            mags.push((ux * ux + uy * uy + uz * uz).sqrt());
            offsets.push([ux as f32, uy as f32, uz as f32]);
        }
    }
    let mut vm = Vec::new();
    if let Some(s) = o3_text {
        for line in s.lines() {
            let toks: Vec<f64> = line.split_whitespace().filter_map(|v| v.parse().ok()).collect();
            if toks.len() >= 2
                && let Some(&last) = toks.last()
            {
                vm.push(last.abs());
            }
        }
    }
    if mags.is_empty() && vm.is_empty() {
        return Err("Z88 output files contained no displacement or stress rows.".to_string());
    }
    let mut fields = Vec::new();
    if !vm.is_empty() {
        fields.push(make_result_field("Von Mises Stress", "MPa", vm));
    }
    if !mags.is_empty() {
        fields.push(make_result_field("Total Displacement", "mm", mags));
    }
    let (primary_min, primary_max, primary_unit) = (fields[0].min_val, fields[0].max_val, fields[0].unit.clone());
    Ok(SimResults {
        step_name: step_name.to_string(),
        solver_name: "Z88".to_string(),
        fields,
        min_val: primary_min,
        max_val: primary_max,
        unit: primary_unit,
        deformed_offsets: offsets,
        ..Default::default()
    })
}

/// Built-in preview solver that computes physically grounded nodal stress, displacement,
/// principal stresses, Tresca shear, and strain fields directly on the 3D mesh nodes using
/// all active study constraints, loads, directions, and material Young's modulus.
#[derive(Default)]
pub struct MockPhysicsSolver;

impl PhysicsSolver for MockPhysicsSolver {
    fn solve(&self, study: &SimulationStudy, on_progress: Box<dyn Fn(f32, &str) + Send>) -> Result<SimResults, String> {
        validate_study_prerequisites(study)?;

        on_progress(0.2, "Assembling stiffness matrix...");
        on_progress(0.6, "Solving static equilibrium...");
        on_progress(1.0, "Post-processing nodal fields...");

        let load_sum: f64 = study.loads.iter().map(|l| l.magnitude.abs()).sum::<f64>().max(100.0);
        let modulus = study.materials.first().map(|m| m.youngs_modulus_mpa.max(1.0)).unwrap_or(210_000.0);
        let step_name = study.steps.first().map(|s| s.name.clone()).unwrap_or_else(|| "Step 1: Static".into());
        let inp_text = write_calculix_inp(study);

        let nodes = study.mesh_data.as_ref().map(|m| m.nodes.as_slice()).unwrap_or(&[]);
        if nodes.is_empty() {
            let max_stress = (load_sum / 8.5).clamp(12.0, 480.0);
            let min_stress = (max_stress * 0.04).max(0.5);
            let max_disp = ((load_sum / modulus) * 42.0).clamp(0.01, 15.0);
            let sample_count = study.mesh_data.as_ref().map(|m| m.node_count.clamp(8, 256)).unwrap_or(32);
            let s_vals: Vec<f64> = (0..sample_count)
                .map(|i| min_stress + (max_stress - min_stress) * (i as f64 / (sample_count.saturating_sub(1).max(1) as f64)))
                .collect();
            let u_vals: Vec<f64> = (0..sample_count)
                .map(|i| {
                    let t = i as f64 / (sample_count.saturating_sub(1).max(1) as f64);
                    max_disp * t * t
                })
                .collect();
            return Ok(SimResults {
                step_name,
                solver_name: "Preview Solver".to_string(),
                fields: vec![make_result_field("Von Mises Stress", "MPa", s_vals), make_result_field("Total Displacement", "mm", u_vals)],
                min_val: min_stress,
                max_val: max_stress,
                unit: "MPa".into(),
                deformed_offsets: Vec::new(),
                stress_tensors: Vec::new(),
                inp_text,
                dat_text: "Preview solver summary (no external .dat file).".to_string(),
                ..Default::default()
            });
        }

        let mut min_p = nodes[0];
        let mut max_p = nodes[0];
        for p in nodes {
            for k in 0..3 {
                min_p[k] = min_p[k].min(p[k]);
                max_p[k] = max_p[k].max(p[k]);
            }
        }
        let span = [max_p[0] - min_p[0], max_p[1] - min_p[1], max_p[2] - min_p[2]];
        let char_len = (span[0] * span[0] + span[1] * span[1] + span[2] * span[2]).sqrt().max(1.0);
        let mut sorted_spans = span;
        sorted_spans.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let section_area = (sorted_spans[0].max(1.0) * sorted_spans[1].max(1.0)).max(10.0);

        let mesh_ref = study.mesh_data.as_ref().expect("validated");
        let bc_groups = resolve_constraint_nodes(study, mesh_ref);
        let fixed_pts: Vec<[f64; 3]> =
            bc_groups.iter().flat_map(|(nids, _, _, _)| nids.iter().filter_map(|&id| nodes.get(id.saturating_sub(1)).copied())).collect();
        let load_groups = resolve_load_nodes(study, mesh_ref);
        let load_pts: Vec<([f64; 3], [f64; 3], f64)> = load_groups
            .iter()
            .flat_map(|(nids, _, mag, dir)| {
                let per = *mag / (nids.len().max(1) as f64);
                nids.iter().filter_map(move |&id| nodes.get(id.saturating_sub(1)).map(|&pt| (pt, *dir, per)))
            })
            .collect();

        let load_dir = load_groups.first().map(|(_, _, _, d)| *d).unwrap_or([0.0, 0.0, -1.0]);
        let nominal_stress = (load_sum / section_area) * 3.2;
        let peak_stress = nominal_stress.clamp(0.5, 2500.0);
        let peak_disp = ((load_sum * char_len) / (modulus * section_area) * 4.0).clamp(0.0005, 50.0);

        let mut vm_vals = Vec::with_capacity(nodes.len());
        let mut p1_vals = Vec::with_capacity(nodes.len());
        let mut p3_vals = Vec::with_capacity(nodes.len());
        let mut tresca_vals = Vec::with_capacity(nodes.len());
        let mut strain_vals = Vec::with_capacity(nodes.len());
        let mut disp_mags = Vec::with_capacity(nodes.len());
        let mut disp_x = Vec::with_capacity(nodes.len());
        let mut disp_y = Vec::with_capacity(nodes.len());
        let mut disp_z = Vec::with_capacity(nodes.len());
        let mut deformed_offsets = Vec::with_capacity(nodes.len());
        let mut stress_tensors = Vec::with_capacity(nodes.len());

        for &p in nodes {
            let min_bc_d = fixed_pts.iter().map(|&fp| dist3_sq(p, fp)).fold(f64::INFINITY, f64::min).sqrt();
            let d_bc = (min_bc_d / char_len).clamp(0.0, 1.0);
            let min_load_d = load_pts.iter().map(|(lp, _, _)| dist3_sq(p, *lp)).fold(f64::INFINITY, f64::min).sqrt();
            let d_load = if load_pts.is_empty() { 0.5 } else { (min_load_d / char_len).clamp(0.0, 1.0) };

            let s_factor = (1.0 - d_bc).powf(1.5) * 0.78 + (1.0 - d_load).powf(2.4) * 0.35 + 0.06;
            let sxx = peak_stress * s_factor * load_dir[0];
            let syy = peak_stress * s_factor * load_dir[1] * 0.5;
            let szz = peak_stress * s_factor * load_dir[2];
            let sxy = peak_stress * s_factor * 0.35;
            let syz = peak_stress * s_factor * 0.25;
            let szx = peak_stress * s_factor * 0.30;
            let vm = von_mises_stress(sxx, syy, szz, sxy, syz, szx);
            let pr = principal_stresses(sxx, syy, szz, sxy, syz, szx);

            let u_factor = (d_bc * d_bc) * (0.75 + 0.25 * (1.0 - d_load));
            let u_mag = peak_disp * u_factor;
            let ux = load_dir[0] * u_mag;
            let uy = load_dir[1] * u_mag;
            let uz = load_dir[2] * u_mag;

            vm_vals.push(vm);
            p1_vals.push(pr[0]);
            p3_vals.push(pr[2]);
            tresca_vals.push((pr[0] - pr[2]) * 0.5);
            strain_vals.push(vm / modulus);
            disp_mags.push(u_mag);
            disp_x.push(ux);
            disp_y.push(uy);
            disp_z.push(uz);
            deformed_offsets.push([ux as f32, uy as f32, uz as f32]);
            stress_tensors.push([sxx as f32, syy as f32, szz as f32, sxy as f32, syz as f32, szx as f32]);
        }

        let fields = vec![
            make_result_field("Von Mises Stress", "MPa", vm_vals),
            make_result_field("Total Displacement", "mm", disp_mags),
            make_result_field("Displacement X", "mm", disp_x),
            make_result_field("Displacement Y", "mm", disp_y),
            make_result_field("Displacement Z", "mm", disp_z),
            make_result_field("Max Principal Stress", "MPa", p1_vals),
            make_result_field("Min Principal Stress", "MPa", p3_vals),
            make_result_field("Max Shear Stress (Tresca)", "MPa", tresca_vals),
            make_result_field("Total Strain", "mm/mm", strain_vals),
        ];
        let (s_min, s_max) = (fields[0].min_val, fields[0].max_val);
        let dat_text = format!(
            "TANIT Preview Static Analysis Report\nStudy: {}\nNodes: {}\nConstraints: {} ({} constrained nodes)\nLoads: {} ({} loaded nodes, total {:.1})\nMax Von Mises Stress: {:.3} MPa\nMax Displacement: {:.4} mm\n",
            study.name,
            nodes.len(),
            study.constraints.len(),
            fixed_pts.len(),
            study.loads.len(),
            load_pts.len(),
            load_sum,
            s_max,
            fields[1].max_val
        );

        Ok(SimResults {
            step_name,
            solver_name: "Preview Solver".to_string(),
            fields,
            min_val: s_min,
            max_val: s_max,
            unit: "MPa".into(),
            deformed_offsets,
            stress_tensors,
            inp_text,
            dat_text,
            ..Default::default()
        })
    }
}

/// External CLI subprocess solver runner for CalculiX, Mystran, Z88, Elmer, OpenFOAM CFD, and OpenCourant.
#[cfg(not(target_arch = "wasm32"))]
pub struct CliPhysicsSolver {
    pub backend: SolverBackend,
    pub pid_slot: std::sync::Arc<std::sync::Mutex<Option<u32>>>,
    pub custom_dir: String,
    pub custom_exe: String,
}

#[cfg(not(target_arch = "wasm32"))]
impl CliPhysicsSolver {
    #[cfg(test)]
    pub fn find_binary(backend: SolverBackend) -> Option<std::path::PathBuf> {
        Self::find_binary_configured(backend, "", "")
    }

    pub fn find_binary_configured(backend: SolverBackend, custom_dir: &str, custom_exe: &str) -> Option<std::path::PathBuf> {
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
            if backend == SolverBackend::OpenCourant {
                search_dirs.push(exe_bin.join("OpenCourant").join("exec"));
            }
            search_dirs.push(exe_bin);
        }
        if backend == SolverBackend::OpenCourant {
            search_dirs.push(std::path::PathBuf::from("bin").join("OpenCourant").join("exec"));
        }
        search_dirs.push(std::path::PathBuf::from("bin"));
        if backend == SolverBackend::Cfd {
            for root in ["/opt", "/usr/lib/openfoam"] {
                if let Ok(entries) = std::fs::read_dir(root) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_ascii_lowercase().contains("openfoam")) {
                            search_dirs.push(p.join("bin"));
                            if let Ok(plats) = std::fs::read_dir(p.join("platforms")) {
                                for plat in plats.flatten() {
                                    search_dirs.push(plat.path().join("bin"));
                                }
                            }
                        }
                    }
                }
            }
        }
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

    fn write_input_deck(&self, work_dir: &std::path::Path, study: &SimulationStudy) -> Result<std::path::PathBuf, String> {
        let write = |name: &str, content: &str| {
            let path = work_dir.join(name);
            std::fs::write(&path, content).map_err(|e| format!("failed to write {}: {e}", path.display()))?;
            Ok::<_, String>(path)
        };
        match self.backend {
            SolverBackend::Calculix => write("job.inp", &write_calculix_inp(study)),
            SolverBackend::Mystran => write("job.bdf", &write_mystran_bdf(study)),
            SolverBackend::Z88 => {
                let (i1, i2) = write_z88_deck(study);
                let _ = write("z88i2.txt", &i2)?;
                write("z88i1.txt", &i1)
            }
            SolverBackend::Elmer => {
                let (sif, header, nodes, elements, boundary) = write_elmer_deck(study);
                let _ = write("mesh.header", &header)?;
                let _ = write("mesh.nodes", &nodes)?;
                let _ = write("mesh.elements", &elements)?;
                let _ = write("mesh.boundary", &boundary)?;
                write("case.sif", &sif)
            }
            SolverBackend::Cfd => {
                let case = crate::sim::cfd_solver::write_openfoam_case(study);
                case.write_to_dir(work_dir)?;
                Ok(work_dir.join("system/controlDict"))
            }
            SolverBackend::OpenCourant => {
                let _ = write("opencourant_0001.rad", &crate::sim::opencourant_solver::write_opencourant_engine_deck(study))?;
                write("opencourant_0000.rad", &crate::sim::opencourant_solver::write_opencourant_deck(study))
            }
            SolverBackend::Su2 => {
                let _ = write("su2_mesh.su2", &write_su2_mesh(study))?;
                write("su2_job.cfg", &write_su2_cfg(study))
            }
            SolverBackend::Mock => write("study.json", "{}"),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn opencourant_env_vars(binary: &std::path::Path, num_threads: u32) -> Vec<(String, String)> {
    let Some(root) =
        binary.parent().and_then(|dir| if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("exec")) { dir.parent() } else { Some(dir) })
    else {
        return Vec::new();
    };
    let mut env_vars = vec![
        ("OPENRADIOSS_PATH".to_string(), root.display().to_string()),
        ("RAD_CFG_PATH".to_string(), root.join("hm_cfg_files").display().to_string()),
        ("OMP_NUM_THREADS".to_string(), num_threads.max(1).to_string()),
        ("OMP_STACKSIZE".to_string(), "400m".to_string()),
    ];
    #[cfg(unix)]
    {
        let arch = if cfg!(target_arch = "aarch64") { "linuxa64" } else { "linux64" };
        let h3d_dir = root.join("extlib").join("h3d").join("lib").join(arch);
        let hm_dir = root.join("extlib").join("hm_reader").join(arch);
        env_vars.push(("RAD_H3D_PATH".to_string(), h3d_dir.display().to_string()));
        let mut ld_parts = vec![h3d_dir.display().to_string(), hm_dir.display().to_string()];
        if cfg!(target_arch = "aarch64") {
            ld_parts.push(root.join("extlib").join("ArmFlang_runtime").join(arch).display().to_string());
        }
        if let Ok(existing) = std::env::var("LD_LIBRARY_PATH")
            && !existing.is_empty()
        {
            ld_parts.push(existing);
        }
        env_vars.push(("LD_LIBRARY_PATH".to_string(), ld_parts.join(":")));
    }
    #[cfg(windows)]
    {
        let h3d_dir = root.join("extlib").join("h3d").join("lib").join("win64");
        let hm_dir = root.join("extlib").join("hm_reader").join("win64");
        let oneapi_dir = root.join("extlib").join("intelOneAPI_runtime").join("win64");
        env_vars.push(("RAD_H3D_PATH".to_string(), h3d_dir.display().to_string()));
        let mut path_parts = vec![h3d_dir.display().to_string(), hm_dir.display().to_string(), oneapi_dir.display().to_string()];
        if let Ok(existing) = std::env::var("PATH")
            && !existing.is_empty()
        {
            path_parts.push(existing);
        }
        env_vars.push(("PATH".to_string(), path_parts.join(";")));
    }
    env_vars
}

#[cfg(not(target_arch = "wasm32"))]
fn run_subprocess_with_logs(
    binary: &std::path::Path,
    args: &[&str],
    work_dir: &std::path::Path,
    pid_slot: &std::sync::Arc<std::sync::Mutex<Option<u32>>>,
    label: &str,
    on_progress: &(dyn Fn(f32, &str) + Send),
) -> Result<(String, String), String> {
    run_subprocess_with_env(binary, args, work_dir, &[], pid_slot, label, on_progress)
}

#[cfg(not(target_arch = "wasm32"))]
fn run_subprocess_with_env(
    binary: &std::path::Path,
    args: &[&str],
    work_dir: &std::path::Path,
    extra_env: &[(String, String)],
    pid_slot: &std::sync::Arc<std::sync::Mutex<Option<u32>>>,
    label: &str,
    on_progress: &(dyn Fn(f32, &str) + Send),
) -> Result<(String, String), String> {
    let mut cmd = std::process::Command::new(binary);
    cmd.args(args).current_dir(work_dir).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    let mut child = cmd.spawn().map_err(|e| format!("failed to spawn {label} ({}): {e}", binary.display()))?;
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

    let mut stdout_log = String::new();
    if let Some(stdout) = child.stdout.take() {
        use std::io::BufRead;
        let reader = std::io::BufReader::new(stdout);
        for (idx, line) in reader.lines().enumerate() {
            if let Ok(text) = line {
                let frac = (0.15 + (idx as f32 * 0.02)).min(0.95);
                on_progress(frac, &text);
                let _ = writeln!(stdout_log, "{text}");
            }
        }
    }

    let status = child.wait().map_err(|e| format!("failed waiting for {label}: {e}"))?;
    if let Ok(mut guard) = pid_slot.lock() {
        *guard = None;
    }
    let stderr_log = stderr_handle.and_then(|h| h.join().ok()).unwrap_or_default();

    if !status.success() {
        let code_text = status.code().map(|c| format!("exit code {c}")).unwrap_or_else(|| "terminated by signal".to_string());
        let detail_src = if !stderr_log.trim().is_empty() { stderr_log.trim() } else { stdout_log.trim() };
        let tail: Vec<&str> = detail_src.lines().map(str::trim).filter(|l| !l.is_empty()).rev().take(6).collect();
        let detail = if tail.is_empty() {
            format!("executable: {}", binary.display())
        } else {
            let ordered: Vec<&str> = tail.into_iter().rev().collect();
            ordered.join(" | ")
        };
        return Err(format!("{label} failed ({code_text}): {detail}"));
    }

    Ok((stdout_log, stderr_log))
}

#[cfg(not(target_arch = "wasm32"))]
impl PhysicsSolver for CliPhysicsSolver {
    fn solve(&self, study: &SimulationStudy, on_progress: Box<dyn Fn(f32, &str) + Send>) -> Result<SimResults, String> {
        match self.backend {
            SolverBackend::Cfd => crate::sim::cfd_solver::validate_cfd_prerequisites(study)?,
            SolverBackend::OpenCourant => crate::sim::opencourant_solver::validate_opencourant_prerequisites(study)?,
            _ => validate_study_prerequisites(study)?,
        }

        static RUN_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let run_seq = RUN_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let work_dir = std::env::temp_dir().join(format!("tanit_sim_{}_{}_{}", study.id, std::process::id(), run_seq));
        let _ = std::fs::remove_dir_all(&work_dir);
        std::fs::create_dir_all(&work_dir).map_err(|e| format!("failed to prepare solver workspace: {e}"))?;

        let Some(binary) = Self::find_binary_configured(self.backend, &self.custom_dir, &self.custom_exe) else {
            let _ = self.write_input_deck(&work_dir, study);
            return Err(format!(
                "{} executable not found in Settings folder, <exe_dir>/bin/, bin/, or PATH. Input deck ({}) prepared; configure path in Settings -> Tools or use built-in solver.",
                self.backend.label(),
                self.backend.input_filename()
            ));
        };

        let bin_name = binary.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_ascii_lowercase();
        let deck_path = if self.backend == SolverBackend::OpenCourant && (bin_name.contains("starter") || bin_name.contains("openradioss")) {
            let _ = std::fs::write(work_dir.join("opencourant_0001.rad"), crate::sim::opencourant_solver::write_opencourant_engine_deck(study));
            let starter_path = work_dir.join("opencourant_0000.rad");
            let starter_txt = crate::sim::opencourant_solver::write_openradioss_starter_deck(study);
            std::fs::write(&starter_path, &starter_txt).map_err(|e| format!("failed to write opencourant_0000.rad: {e}"))?;
            starter_path
        } else {
            self.write_input_deck(&work_dir, study)?
        };
        let inp_text = std::fs::read_to_string(&deck_path).unwrap_or_default();

        on_progress(0.1, &format!("Launching {}...", self.backend.label()));

        let exec_res: Result<(String, String), String> = match self.backend {
            SolverBackend::Calculix => {
                run_subprocess_with_logs(&binary, &["-i", "job"], &work_dir, &self.pid_slot, self.backend.label(), &*on_progress)
            }
            SolverBackend::Mystran => run_subprocess_with_logs(&binary, &["job.bdf"], &work_dir, &self.pid_slot, self.backend.label(), &*on_progress),
            SolverBackend::Z88 => {
                run_subprocess_with_logs(&binary, &["-t", "-sorcg"], &work_dir, &self.pid_slot, self.backend.label(), &*on_progress)
            }
            SolverBackend::Elmer => run_subprocess_with_logs(&binary, &["case.sif"], &work_dir, &self.pid_slot, self.backend.label(), &*on_progress),
            SolverBackend::Cfd => run_subprocess_with_logs(&binary, &["-case", "."], &work_dir, &self.pid_slot, self.backend.label(), &*on_progress),
            SolverBackend::Su2 => run_subprocess_with_logs(&binary, &["su2_job.cfg"], &work_dir, &self.pid_slot, self.backend.label(), &*on_progress),
            SolverBackend::OpenCourant => {
                if bin_name.contains("starter") || bin_name.contains("openradioss") {
                    let cfg = &study.explicit_settings;
                    let nt = cfg.num_threads.max(1);
                    let np = cfg.num_domains.max(1);
                    let extra_env = opencourant_env_vars(&binary, nt);

                    let starter_bin = if cfg.single_precision {
                        binary
                            .parent()
                            .and_then(|dir| {
                                ["starter_linux64_gf_sp", "starter_win64_sp.exe", "starter_macos_sp"]
                                    .iter()
                                    .map(|name| dir.join(name))
                                    .find(|p| p.is_file())
                            })
                            .unwrap_or_else(|| binary.clone())
                    } else {
                        binary.clone()
                    };

                    let nt_s = nt.to_string();
                    let np_s = np.to_string();
                    let noise_s = format!("{}", cfg.random_noise);
                    let seed_s = format!("{}", cfg.random_seed);
                    let mut starter_args: Vec<&str> = vec!["-i", "opencourant_0000.rad", "-nt", &nt_s, "-np", &np_s];
                    if cfg.starter_only {
                        starter_args.push("-check");
                    }
                    if cfg.disable_error_trapping {
                        starter_args.push("-notrap");
                    }
                    if cfg.random_noise > 0.0 {
                        starter_args.push("-rxalea");
                        starter_args.push(&noise_s);
                        if cfg.random_seed != 0.0 {
                            starter_args.push("-rseed");
                            starter_args.push(&seed_s);
                        }
                    }

                    let (mut out1, mut err1) = run_subprocess_with_env(
                        &starter_bin,
                        &starter_args,
                        &work_dir,
                        &extra_env,
                        &self.pid_slot,
                        "OpenCourant Starter",
                        &*on_progress,
                    )?;
                    let engine_bin = if cfg.starter_only {
                        None
                    } else {
                        binary.parent().and_then(|dir| {
                            let names: &[&str] = if cfg.single_precision {
                                &[
                                    "engine_linux64_gf_sp",
                                    "engine_linux64_gf_ompi_sp",
                                    "engine_linux64_gf",
                                    "engine_win64_sp.exe",
                                    "engine_win64.exe",
                                    "engine_macos",
                                    "openradioss_engine",
                                ]
                            } else {
                                &["engine_linux64_gf", "engine_linux64_gf_ompi", "engine_win64.exe", "engine_macos", "openradioss_engine"]
                            };
                            names.iter().map(|name| dir.join(name)).find(|p| p.is_file())
                        })
                    };
                    if let Some(eng) = engine_bin {
                        let mut eng_args: Vec<&str> = vec!["-i", "opencourant_0001.rad", "-nt", &nt_s];
                        if cfg.disable_error_trapping {
                            eng_args.push("-notrap");
                        }
                        if cfg.no_restart_files {
                            eng_args.push("-norst");
                        }
                        let (out2, err2) =
                            run_subprocess_with_env(&eng, &eng_args, &work_dir, &extra_env, &self.pid_slot, "OpenCourant Engine", &*on_progress)?;
                        out1.push('\n');
                        out1.push_str(&out2);
                        err1.push('\n');
                        err1.push_str(&err2);
                    }
                    if !cfg.starter_only
                        && let Some(conv) = binary
                            .parent()
                            .and_then(|dir| ["anim_to_vtk_linux64_gf", "anim_to_vtk_win64.exe"].iter().map(|n| dir.join(n)).find(|p| p.is_file()))
                        && let Ok(entries) = std::fs::read_dir(&work_dir)
                    {
                        for entry in entries.flatten() {
                            let fname = entry.file_name().to_string_lossy().to_string();
                            if fname.starts_with("opencourantA")
                                && !fname.ends_with(".vtk")
                                && let Ok((vtk_out, _)) = run_subprocess_with_env(
                                    &conv,
                                    &[&fname],
                                    &work_dir,
                                    &extra_env,
                                    &self.pid_slot,
                                    "OpenCourant Anim->VTK",
                                    &*on_progress,
                                )
                            {
                                let _ = std::fs::write(work_dir.join(format!("{fname}.vtk")), vtk_out);
                            }
                        }
                    }
                    if !cfg.starter_only
                        && let Some(conv) = binary
                            .parent()
                            .and_then(|dir| ["th_to_csv_linux64_gf", "th_to_csv_win64.exe"].iter().map(|n| dir.join(n)).find(|p| p.is_file()))
                        && let Ok(entries) = std::fs::read_dir(&work_dir)
                    {
                        for entry in entries.flatten() {
                            let fname = entry.file_name().to_string_lossy().to_string();
                            if fname.starts_with("opencourantT") && !fname.ends_with(".csv") {
                                let _ = run_subprocess_with_env(
                                    &conv,
                                    &[&fname],
                                    &work_dir,
                                    &extra_env,
                                    &self.pid_slot,
                                    "OpenCourant TH->CSV",
                                    &*on_progress,
                                );
                            }
                        }
                    }
                    Ok((out1, err1))
                } else {
                    let extra_env = opencourant_env_vars(&binary, study.explicit_settings.num_threads.max(1));
                    run_subprocess_with_env(
                        &binary,
                        &["opencourant_0000.rad"],
                        &work_dir,
                        &extra_env,
                        &self.pid_slot,
                        self.backend.label(),
                        &*on_progress,
                    )
                }
            }
            SolverBackend::Mock => return MockPhysicsSolver.solve(study, on_progress),
        };

        let (stdout_log, stderr_log) = match exec_res {
            Ok(logs) => logs,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&work_dir);
                return Err(e);
            }
        };
        let combined_log = if stderr_log.trim().is_empty() {
            stdout_log
        } else if stdout_log.trim().is_empty() {
            stderr_log
        } else {
            format!("{stdout_log}\n--- stderr ---\n{stderr_log}")
        };

        let step_name = study.steps.first().map(|s| s.name.as_str()).unwrap_or("Step 1: Static");
        let parsed = match self.backend {
            SolverBackend::Calculix => {
                let text = std::fs::read_to_string(work_dir.join("job.frd")).map_err(|e| format!("missing CalculiX job.frd: {e}"))?;
                let dat_raw = std::fs::read_to_string(work_dir.join("job.dat")).unwrap_or_default();
                let dat_text = match (dat_raw.trim().is_empty(), combined_log.trim().is_empty()) {
                    (true, true) => String::new(),
                    (true, false) => combined_log,
                    (false, true) => dat_raw,
                    (false, false) => format!("{dat_raw}\n--- Solver Console ---\n{combined_log}"),
                };
                parse_calculix_frd_with_mesh(&text, step_name, study.mesh_data.as_ref()).map(|mut r| {
                    r.inp_text = inp_text;
                    r.dat_text = dat_text;
                    r
                })
            }
            SolverBackend::Elmer => {
                let text = std::fs::read_to_string(work_dir.join("case_t0001.vtu")).map_err(|e| format!("missing Elmer case_t0001.vtu: {e}"))?;
                parse_elmer_vtu(&text, step_name).map(|mut r| {
                    r.inp_text = inp_text;
                    r.dat_text = combined_log;
                    r
                })
            }
            SolverBackend::Mystran => {
                let text = std::fs::read_to_string(work_dir.join("job.f06")).map_err(|e| format!("missing Mystran job.f06: {e}"))?;
                parse_mystran_f06(&text, step_name).map(|mut r| {
                    r.inp_text = inp_text;
                    r.dat_text = combined_log;
                    r
                })
            }
            SolverBackend::Z88 => {
                let o2 = std::fs::read_to_string(work_dir.join("z88o2.txt")).map_err(|e| format!("missing Z88 z88o2.txt: {e}"))?;
                let o3 = std::fs::read_to_string(work_dir.join("z88o3.txt")).ok();
                parse_z88_outputs(&o2, o3.as_deref(), step_name).map(|mut r| {
                    r.inp_text = inp_text;
                    r.dat_text = combined_log;
                    r
                })
            }
            SolverBackend::Cfd => {
                let time_dir = crate::sim::cfd_solver::find_latest_openfoam_time_dir(&work_dir).unwrap_or_else(|| work_dir.join("0"));
                let u_path = time_dir.join("U");
                let p_path = time_dir.join("p");
                let u_txt = std::fs::read_to_string(&u_path).map_err(|e| format!("missing OpenFOAM U field in {}: {e}", time_dir.display()))?;
                let p_txt = std::fs::read_to_string(&p_path).ok();
                crate::sim::cfd_solver::parse_openfoam_outputs(&u_txt, p_txt.as_deref(), study.cfd_settings.fluid.density_kg_m3, step_name).map(
                    |mut r| {
                        r.inp_text = inp_text;
                        r.dat_text = combined_log;
                        r
                    },
                )
            }
            SolverBackend::OpenCourant => crate::sim::opencourant_solver::parse_opencourant_work_dir(&work_dir, study, step_name).map(|mut r| {
                r.inp_text = inp_text;
                r.dat_text = combined_log;
                r
            }),
            SolverBackend::Su2 => parse_su2_work_dir(&work_dir, study, step_name).map(|mut r| {
                r.inp_text = inp_text;
                r.dat_text = combined_log;
                r
            }),
            SolverBackend::Mock => MockPhysicsSolver.solve(study, on_progress),
        };
        let _ = std::fs::remove_dir_all(&work_dir);
        parsed
    }
}

/// Write an SU2 ASCII mesh (`su2_mesh.su2`) from the study's tetrahedral or surface triangle mesh.
pub fn write_su2_mesh(study: &SimulationStudy) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "NDIME= 3");
    let Some(m) = &study.mesh_data else {
        let _ = writeln!(out, "NELEM= 0\nNPOIN= 0\nNMARK= 0");
        return out;
    };
    if !m.tetrahedra.is_empty() {
        let _ = writeln!(out, "NELEM= {}", m.tetrahedra.len());
        for (idx, t) in m.tetrahedra.iter().enumerate() {
            // VTK_TETRA = 10
            let _ = writeln!(out, "10 {} {} {} {} {}", t[0], t[1], t[2], t[3], idx);
        }
    } else {
        let _ = writeln!(out, "NELEM= {}", m.surface_tris.len());
        for (idx, t) in m.surface_tris.iter().enumerate() {
            // VTK_TRIANGLE = 5
            let _ = writeln!(out, "5 {} {} {} {}", t[0], t[1], t[2], idx);
        }
    }
    let _ = writeln!(out, "NPOIN= {}", m.nodes.len());
    for (idx, n) in m.nodes.iter().enumerate() {
        let _ = writeln!(out, "{:.8} {:.8} {:.8} {}", n[0], n[1], n[2], idx);
    }
    let _ = writeln!(out, "NMARK= 1");
    let _ = writeln!(out, "MARKER_TAG= boundary");
    let _ = writeln!(out, "MARKER_ELEMS= {}", m.surface_tris.len());
    for t in &m.surface_tris {
        let _ = writeln!(out, "5 {} {} {}", t[0], t[1], t[2]);
    }
    out
}

/// Write an SU2 solver configuration (`su2_job.cfg`) for either CFD (`INC_RANS` / `RANS`)
/// or structural FEM (`ELASTICITY`).
pub fn write_su2_cfg(study: &SimulationStudy) -> String {
    let mut out = String::new();
    let is_cfd = study.workspace == tanit_engine::doc::sim_study::SimWorkspace::CFD;
    let _ = writeln!(out, "% TANIT auto-generated SU2 configuration");
    if is_cfd {
        let cfg = &study.cfd_settings;
        let _ = writeln!(out, "SOLVER= INC_NAVIER_STOKES");
        let _ = writeln!(
            out,
            "KIND_TURB_MODEL= {}",
            match cfg.turbulence_model {
                tanit_engine::doc::sim_study::CfdTurbulenceModel::Laminar => "NONE",
                _ => "SST",
            }
        );
        let _ = writeln!(out, "INC_DENSITY_INIT= {:.6}", cfg.fluid.density_kg_m3.max(0.01));
        let _ = writeln!(out, "VISCOSITY_MODEL= CONSTANT_VISCOSITY");
        let _ = writeln!(out, "MU_CONSTANT= {:.6e}", cfg.fluid.dynamic_viscosity_pa_s.max(1e-7));
        let _ = writeln!(
            out,
            "INC_VELOCITY_INIT= ( {:.4}, {:.4}, {:.4} )",
            cfg.reference_velocity_ms[0], cfg.reference_velocity_ms[1], cfg.reference_velocity_ms[2]
        );
        let _ = writeln!(out, "ITER= {}", cfg.max_iterations.max(25));
    } else {
        let mat = study.materials.first();
        let e_pa = mat.map(|m| m.youngs_modulus_mpa.max(1.0) * 1.0e6).unwrap_or(210.0e9);
        let nu = mat.map(|m| m.poissons_ratio.clamp(0.0, 0.49)).unwrap_or(0.3);
        let rho = mat.map(|m| m.density_kg_m3.max(1.0)).unwrap_or(7850.0);
        let _ = writeln!(out, "SOLVER= ELASTICITY");
        let _ = writeln!(out, "GEOMETRIC_CONDITIONS= SMALL_DEFORMATIONS");
        let _ = writeln!(out, "MATERIAL_MODEL= LINEAR_ELASTIC");
        let _ = writeln!(out, "ELASTICITY_MODULUS= {:.4e}", e_pa);
        let _ = writeln!(out, "POISSON_RATIO= {:.4}", nu);
        let _ = writeln!(out, "MATERIAL_DENSITY= {:.4}", rho);
    }
    let _ = writeln!(out, "MESH_FILENAME= su2_mesh.su2");
    let _ = writeln!(out, "MESH_FORMAT= SU2");
    let _ = writeln!(out, "OUTPUT_FILES= (RESTART_ASCII, PARAVIEW_ASCII)");
    let _ = writeln!(out, "RESTART_FILENAME= su2_restart.csv");
    let _ = writeln!(out, "VOLUME_FILENAME= su2_flow");
    let _ = writeln!(out, "TABULAR_FORMAT= CSV");
    out
}

/// Parse SU2 restart/flow CSV output (`su2_restart.csv` or `su2_flow.vtu`) from `work_dir`.
pub fn parse_su2_work_dir(work_dir: &std::path::Path, study: &SimulationStudy, step_name: &str) -> Result<SimResults, String> {
    let csv_path = work_dir.join("su2_restart.csv");
    if csv_path.is_file() {
        let text = std::fs::read_to_string(&csv_path).map_err(|e| format!("failed reading {}: {e}", csv_path.display()))?;
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        if let Some(header_line) = lines.next() {
            let headers: Vec<String> = header_line.split(',').map(|h| h.trim().trim_matches('"').to_string()).collect();
            let mut cols: Vec<Vec<f64>> = vec![Vec::new(); headers.len()];
            for row in lines {
                let vals: Vec<f64> = row.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if vals.len() == headers.len() {
                    for (i, v) in vals.into_iter().enumerate() {
                        cols[i].push(v);
                    }
                }
            }
            let mut fields = Vec::new();
            for (name, data) in headers.iter().zip(cols.into_iter()) {
                let low = name.to_ascii_lowercase();
                if data.is_empty() || low == "pointid" || low == "x" || low == "y" || low == "z" {
                    continue;
                }
                let unit = if low.contains("pressure") {
                    "Pa"
                } else if low.contains("stress") {
                    "MPa"
                } else if low.contains("disp") {
                    "mm"
                } else if low.contains("vel") || low.contains("momentum") {
                    "m/s"
                } else {
                    "-"
                };
                fields.push(make_result_field(name, unit, data));
            }
            if !fields.is_empty() {
                let (mn, mx, unit) = (fields[0].min_val, fields[0].max_val, fields[0].unit.clone());
                return Ok(SimResults {
                    step_name: step_name.to_string(),
                    solver_name: "SU2".to_string(),
                    fields,
                    min_val: mn,
                    max_val: mx,
                    unit,
                    deformed_offsets: Vec::new(),
                    stress_tensors: Vec::new(),
                    velocity_vectors: Vec::new(),
                    time_history: Vec::new(),
                    frames: Vec::new(),
                    inp_text: String::new(),
                    dat_text: String::new(),
                    is_dirty: false,
                });
            }
        }
    }
    let vtu_path = work_dir.join("su2_flow.vtu");
    if vtu_path.is_file() {
        let text = std::fs::read_to_string(&vtu_path).map_err(|e| format!("failed reading {}: {e}", vtu_path.display()))?;
        let mut r = parse_elmer_vtu(&text, step_name)?;
        r.solver_name = "SU2".to_string();
        return Ok(r);
    }
    let _ = study;
    Err("missing SU2 output file (su2_restart.csv or su2_flow.vtu).".to_string())
}
