//! OpenCourant explicit dynamic FEA deck exporter, Courant CFL estimator, and external CLI parser.

use std::fmt::Write as _;

use tanit_engine::doc::sim_study::{BlastEquationModel, DynamicEventKind, SimResults, SimulationStudy, TimeHistorySample};

use super::solver::make_result_field;

/// Live Courant-Friedrichs-Lewy (CFL) time-step and cycle-count estimate for a study.
#[derive(Clone, Copy, Debug, Default)]
pub struct CourantEstimate {
    pub wave_speed_ms: f64,
    pub min_elem_size_mm: f64,
    pub critical_dt_us: f64,
    pub effective_dt_us: f64,
    pub estimated_cycles: u64,
}

/// Compute dilatational wave speed and Courant critical time step from the active material & mesh.
pub fn courant_stability_estimate(study: &SimulationStudy) -> CourantEstimate {
    let mat = study.materials.first();
    let e_pa = mat.map(|m| m.youngs_modulus_mpa.max(1.0) * 1.0e6).unwrap_or(210.0e9);
    let nu = mat.map(|m| m.poissons_ratio.clamp(0.0, 0.49)).unwrap_or(0.30);
    let rho = mat.map(|m| m.density_kg_m3.max(1.0)).unwrap_or(7_850.0);

    // Dilatational (P-wave) speed: c = sqrt(E*(1-nu) / (rho*(1+nu)*(1-2*nu)))
    let denom = (rho * (1.0 + nu) * (1.0 - 2.0 * nu)).max(1.0);
    let wave_speed_ms = ((e_pa * (1.0 - nu)) / denom).sqrt().max(100.0);

    let mut min_edge_mm = study.mesh_data.as_ref().map(|m| m.element_size.max(0.1)).unwrap_or(5.0);
    if let Some(mesh) = &study.mesh_data {
        let mut shortest_sq = f64::INFINITY;
        for &[a, b, c, d] in mesh.tetrahedra.iter().take(4096) {
            let pts = [a, b, c, d];
            for i in 0..4 {
                for j in (i + 1)..4 {
                    if let (Some(&pa), Some(&pb)) = (mesh.nodes.get(pts[i]), mesh.nodes.get(pts[j])) {
                        let d2 = (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) + (pa[2] - pb[2]).powi(2);
                        if d2 > 1e-8 {
                            shortest_sq = shortest_sq.min(d2);
                        }
                    }
                }
            }
        }
        if !shortest_sq.is_finite() {
            for &[a, b, c] in mesh.surface_tris.iter().take(4096) {
                let pts = [a, b, c];
                for i in 0..3 {
                    let j = (i + 1) % 3;
                    if let (Some(&pa), Some(&pb)) = (mesh.nodes.get(pts[i]), mesh.nodes.get(pts[j])) {
                        let d2 = (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) + (pa[2] - pb[2]).powi(2);
                        if d2 > 1e-8 {
                            shortest_sq = shortest_sq.min(d2);
                        }
                    }
                }
            }
        }
        if shortest_sq.is_finite() {
            min_edge_mm = shortest_sq.sqrt().max(0.05);
        }
    }

    let cfg = &study.explicit_settings;
    let cfl = cfg.cfl_safety_factor.clamp(0.1, 0.99);
    let min_elem_m = min_edge_mm * 0.001;
    let critical_dt_us = cfl * (min_elem_m / wave_speed_ms) * 1.0e6;
    let effective_dt_us = if cfg.mass_scaling_enabled { critical_dt_us.max(cfg.min_time_step_us.max(0.01)) } else { critical_dt_us.max(1e-4) };
    let estimated_cycles = ((cfg.end_time_ms.max(0.01) * 1000.0) / effective_dt_us).ceil().max(1.0) as u64;

    CourantEstimate { wave_speed_ms, min_elem_size_mm: min_edge_mm, critical_dt_us, effective_dt_us, estimated_cycles }
}

/// Validate prerequisites for an OpenCourant explicit dynamic run.
pub fn validate_opencourant_prerequisites(study: &SimulationStudy) -> Result<(), String> {
    if study.materials.is_empty() {
        return Err("Cannot run OpenCourant: assign at least one material (Model -> Solid Material).".to_string());
    }
    if study.mesh_data.is_none() {
        return Err("Cannot run OpenCourant: generate a mesh first (Mesh -> Mesh From Shape).".to_string());
    }
    Ok(())
}

/// Kingery-Bulmash / CONWEP free-air spherical incident + reflected blast peak overpressure (kPa)
/// as a function of scaled distance `Z = R / W^(1/3)` in m/kg^(1/3).
fn conwep_overpressure_kpa(standoff_m: f64, tnt_kg: f64, model: BlastEquationModel) -> f64 {
    let w_cbrt = tnt_kg.max(1e-4).cbrt();
    let z = (standoff_m.max(0.05) / w_cbrt).clamp(0.15, 40.0);
    // Standard scaled-distance blast correlation (Kinney & Graham / Kingery-Bulmash curve fit).
    let p_inc_kpa = 101.325 * (808.0 * (1.0 + (z / 4.5).powi(2)))
        / ((1.0 + (z / 0.048).powi(2)).sqrt() * (1.0 + (z / 0.32).powi(2)).sqrt() * (1.0 + (z / 1.35).powi(2)).sqrt());
    // Reflected shock amplification factor for normal impingement.
    let refl = 2.0 + (6.0 * p_inc_kpa) / (p_inc_kpa + 709.0);
    let base_kpa = p_inc_kpa * refl;
    match model {
        BlastEquationModel::ConwepAirBlast => base_kpa,
        BlastEquationModel::JwlDetonation => base_kpa * 1.35,
        BlastEquationModel::LoadCurvePulse => base_kpa * 0.85,
    }
}

/// Write an OpenCourant explicit dynamic starter + engine ASCII input deck (`opencourant_0000.rad`).
pub fn write_opencourant_deck(study: &SimulationStudy) -> String {
    write_openradioss_starter_deck(study)
}

/// Write a strict OpenRadioss Starter deck (`opencourant_0000.rad`) compatible with OpenRadioss
/// `starter` binaries (separate from engine cards in `opencourant_0001.rad`).
pub fn write_openradioss_starter_deck(study: &SimulationStudy) -> String {
    let mut out = String::new();
    let cfg = &study.explicit_settings;
    let mat = study.materials.first();
    let selected_mat_name = mat.map(|m| m.name.as_str()).unwrap_or("");
    let cat_entry = crate::sim::materials::catalog()
        .iter()
        .find(|m| m.name == selected_mat_name || m.id == selected_mat_name)
        .or_else(|| crate::sim::materials::match_cad_material(selected_mat_name));

    let rho_kg_mm3 = mat.map(|m| m.density_kg_m3 * 1.0e-9).unwrap_or(7.85e-6);
    let e_gpa = mat.map(|m| m.youngs_modulus_mpa * 1.0e-3).unwrap_or(210.0);
    let nu = mat.map(|m| m.poissons_ratio).unwrap_or(0.3);
    let sig_y_gpa = mat.map(|m| if m.yield_strength_mpa > 0.0 { m.yield_strength_mpa * 1.0e-3 } else { 0.25 }).unwrap_or(0.25);

    let jc_a_gpa = cat_entry.and_then(|m| m.johnson_cook.as_ref()).map(|jc| jc.a_mpa * 1.0e-3).unwrap_or(sig_y_gpa);
    let jc_b_gpa = cat_entry.and_then(|m| m.johnson_cook.as_ref()).map(|jc| jc.b_mpa * 1.0e-3).unwrap_or(sig_y_gpa * 0.45);
    let jc_n = cat_entry.and_then(|m| m.johnson_cook.as_ref()).map(|jc| jc.n).unwrap_or(1.0);
    let jc_c = cat_entry.and_then(|m| m.johnson_cook.as_ref()).map(|jc| jc.c).unwrap_or(0.002);
    let jc_m = cat_entry.and_then(|m| m.johnson_cook.as_ref()).map(|jc| jc.m).unwrap_or(1.0);
    let jc_tm = cat_entry.and_then(|m| m.johnson_cook.as_ref()).map(|jc| jc.melting_temperature_k).unwrap_or(1793.0);

    let _ = writeln!(out, "#RADIOSS STARTER");
    let _ = writeln!(out, "/BEGIN");
    let _ = writeln!(out, "opencourant");
    let _ = writeln!(out, "      2021         0");
    let _ = writeln!(out, "                  kg                  mm                  ms");
    let _ = writeln!(out, "                  kg                  mm                  ms");
    let _ = writeln!(out, "/PROP/SOLID/1\nSolidProp\n{:10}{:10}\n{:10}{:10}{:10}", 1, 0, 0, 0, 0);
    let _ = writeln!(out, "/MAT/PLAS_JOHNS/1\n{}", mat.map(|m| m.name.as_str()).unwrap_or("Structural_Steel"));
    let _ = writeln!(out, "{:20.6e}", rho_kg_mm3);
    let _ = writeln!(out, "{:20.6e}{:20.6e}", e_gpa, nu);
    let _ = writeln!(out, "{:20.6e}{:20.6e}{:20.6e}{:20.6e}{:20.6e}", jc_a_gpa, jc_b_gpa, jc_n, cfg.erosion_strain_limit, 1.0e20);
    let _ = writeln!(out, "{:20.6e}{:20.6e}{:20.6e}{:20.6e}{:20.6e}", jc_c, 1.0, jc_tm, jc_m, 0.0);
    let _ = writeln!(out, "{:20.6e}\n", 293.15);
    let _ = writeln!(out, "/PART/1\nMainPart\n         1         1");

    if let Some(m) = &study.mesh_data {
        let _ = writeln!(out, "/NODE");
        for (i, n) in m.nodes.iter().enumerate() {
            let _ = writeln!(out, "{:10}{:20.6}{:20.6}{:20.6}", i + 1, n[0], n[1], n[2]);
        }
        if !m.tetrahedra.is_empty() {
            let _ = writeln!(out, "/TETRA4/1");
            for (i, t) in m.tetrahedra.iter().enumerate() {
                let _ = writeln!(out, "{:10}{:10}{:10}{:10}{:10}", i + 1, t[0] + 1, t[1] + 1, t[2] + 1, t[3] + 1);
            }
        } else if !m.surface_tris.is_empty() {
            let _ = writeln!(out, "/SH3N/1");
            for (i, t) in m.surface_tris.iter().enumerate() {
                let _ = writeln!(out, "{:10}{:10}{:10}{:10}", i + 1, t[0] + 1, t[1] + 1, t[2] + 1);
            }
        }

        // 1. Emit node group 1 (/GRNOD/NODE/1) for all mesh nodes (ALL_NODES).
        if !m.nodes.is_empty() {
            let _ = writeln!(out, "/GRNOD/NODE/1\nALL_NODES");
            let mut col = 0usize;
            for i in 0..m.nodes.len() {
                let _ = write!(out, "{:10}", i + 1);
                col += 1;
                if col == 10 {
                    let _ = writeln!(out);
                    col = 0;
                }
            }
            if col > 0 {
                let _ = writeln!(out);
            }
        }

        // 2. Emit surface group 1 (/SURF/PART/EXT/1 or /SURF/SEG/1) for part exterior.
        if !m.tetrahedra.is_empty() {
            let _ = writeln!(out, "/SURF/PART/EXT/1\nEXT_SURFACE\n{:10}", 1);
        } else if !m.surface_tris.is_empty() {
            let _ = writeln!(out, "/SURF/SEG/1\nEXT_SURFACE");
            for tri in &m.surface_tris {
                let _ = writeln!(out, "{:10}{:10}{:10}", tri[0] + 1, tri[1] + 1, tri[2] + 1);
            }
        }

        // 3. Apply initial velocity to all mesh nodes for velocity-based event types.
        let v = cfg.initial_velocity_ms;
        let v_mag_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        let needs_inivel = matches!(
            cfg.event_kind,
            DynamicEventKind::CrashImpact
                | DynamicEventKind::ProjectileImpact
                | DynamicEventKind::ShockBlastImpulse
                | DynamicEventKind::CrushBuckling
        ) && (v_mag_sq > 1e-8 || matches!(cfg.event_kind, DynamicEventKind::CrashImpact | DynamicEventKind::ProjectileImpact));

        if needs_inivel && !m.nodes.is_empty() {
            // /INIVEL/TRA format: vx(20.6e) vy(20.6e) vz(20.6e) grnod_id(10) skew_id(10) (1 m/s = 1.0 mm/ms)
            let _ = writeln!(out, "/INIVEL/TRA/1\nImpactVel");
            let _ = writeln!(out, "{:20.6e}{:20.6e}{:20.6e}{:10}{:10}", v[0], v[1], v[2], 1, 0);
        }

        // 4. Add rigid wall impact plane for crash/impact/crush events.
        if matches!(cfg.event_kind, DynamicEventKind::CrashImpact | DynamicEventKind::ProjectileImpact | DynamicEventKind::CrushBuckling) {
            let mut nx = f64::from(cfg.rigid_wall_normal[0]);
            let mut ny = f64::from(cfg.rigid_wall_normal[1]);
            let mut nz = f64::from(cfg.rigid_wall_normal[2]);
            let nlen = (nx * nx + ny * ny + nz * nz).sqrt();
            if nlen > 1e-6 {
                nx /= nlen;
                ny /= nlen;
                nz /= nlen;
            } else {
                nx = 0.0;
                ny = 0.0;
                nz = 1.0;
            }
            let off = cfg.rigid_wall_offset_mm;
            let m_pt = [nx * off, ny * off, nz * off];
            let m1_pt = [m_pt[0] + nx, m_pt[1] + ny, m_pt[2] + nz];

            let _ = writeln!(out, "/RWALL/PLANE/1\nRigidWall");
            // Line 2: node_ID(10) Slide(10) grnod_ID1(10)
            let _ = writeln!(out, "{:10}{:10}{:10}", 0, 0, 1);
            // Line 3: M base point (M = wall_normal * wall_offset)
            let _ = writeln!(out, "{:20.6e}{:20.6e}{:20.6e}", m_pt[0], m_pt[1], m_pt[2]);
            // Line 4: M1 point (M1 = M + wall_normal)
            let _ = writeln!(out, "{:20.6e}{:20.6e}{:20.6e}", m1_pt[0], m1_pt[1], m1_pt[2]);
        }

        // 5. Add Blast / Pressure load cards for Explosion/Blast & Shock Impulse events.
        if matches!(cfg.event_kind, DynamicEventKind::ExplosionBlast | DynamicEventKind::ShockBlastImpulse) {
            let standoff_m = ((cfg.blast_origin_mm[0] * cfg.blast_origin_mm[0]
                + cfg.blast_origin_mm[1] * cfg.blast_origin_mm[1]
                + cfg.blast_origin_mm[2] * cfg.blast_origin_mm[2])
                .sqrt()
                * 0.001)
                .max(0.25);
            let peak_kpa = conwep_overpressure_kpa(f64::from(standoff_m), cfg.blast_tnt_kg, cfg.blast_model);
            let peak_gpa = peak_kpa * 1.0e-6; // GPa in kg-mm-ms system

            let _ = writeln!(out, "# CONWEP Blast Peak Overpressure: {:.2} kPa ({:.6e} GPa)", peak_kpa, peak_gpa);
            let _ = writeln!(out, "/FUNCT/1\nBlastPulseCurve\n                 0.0                 1.0\n                 1.0                 0.0");
            let _ = writeln!(out, "/PLOAD/1\nBlastPressure\n{:10}{:10}{:20.6e}", 1, 1, peak_gpa);
        }

        // 5b. Add Gravity load cards if present in study.loads (acceleration in mm/ms^2 = m/s^2 * 1e-3).
        let grav_loads: Vec<&tanit_engine::doc::sim_study::LoadCondition> =
            study.loads.iter().filter(|l| l.kind == tanit_engine::doc::sim_study::LoadKind::Gravity && l.magnitude.abs() > 0.0).collect();
        if !grav_loads.is_empty() && !m.nodes.is_empty() {
            let mut grav_id = 10usize;
            for l in &grav_loads {
                let mag_mm_ms2 = l.magnitude * 1.0e-3; // 9.81 m/s² -> 0.00981 mm/ms²
                let dir = [f64::from(l.direction[0]), f64::from(l.direction[1]), f64::from(l.direction[2])];
                let dlen = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-6);
                let gx = (dir[0] / dlen) * mag_mm_ms2;
                let gy = (dir[1] / dlen) * mag_mm_ms2;
                let gz = (dir[2] / dlen) * mag_mm_ms2;
                let _ = writeln!(out, "/FUNCT/{}", grav_id);
                let _ = writeln!(out, "GravityCurve");
                let _ = writeln!(out, "                 0.0                 1.0");
                let _ = writeln!(out, "              1000.0                 1.0");
                let _ = writeln!(out, "/GRAV/{}", grav_id);
                let _ = writeln!(out, "GravityLoad");
                let _ = writeln!(out, "{:10}{:10}", grav_id, 1);
                let _ = writeln!(out, "{:20.6e}{:20.6e}{:20.6e}", gx, gy, gz);
                grav_id += 1;
            }
        }

        // 6. Add Fixed boundary conditions (/BCS/1) if explicit fixed constraints exist in study.constraints.
        if !study.constraints.is_empty() {
            let bc_groups = crate::sim::solver::resolve_constraint_nodes(study, m);
            let mut fixed_nodes = std::collections::BTreeSet::new();
            for (nids, kind, _, _) in &bc_groups {
                if matches!(
                    kind,
                    tanit_engine::doc::sim_study::ConstraintKind::Fixed
                        | tanit_engine::doc::sim_study::ConstraintKind::Pin
                        | tanit_engine::doc::sim_study::ConstraintKind::Displacement
                ) {
                    for &nid in nids {
                        fixed_nodes.insert(nid);
                    }
                }
            }
            if !fixed_nodes.is_empty() {
                let _ = writeln!(out, "/GRNOD/NODE/2\nFIXED_NODES");
                let mut col = 0usize;
                for nid in &fixed_nodes {
                    let _ = write!(out, "{:10}", nid);
                    col += 1;
                    if col == 10 {
                        let _ = writeln!(out);
                        col = 0;
                    }
                }
                if col > 0 {
                    let _ = writeln!(out);
                }
                let _ = writeln!(out, "/BCS/1\nFixedBC\n{:10}{:10}{:10}", 111111, 0, 2);
            }
        }

        // 7. Add self-contact interface (/INTER/TYPE7/1) when enabled.
        if (cfg.self_contact || matches!(cfg.event_kind, DynamicEventKind::CrashImpact | DynamicEventKind::CrushBuckling))
            && (!m.surface_tris.is_empty() || !m.tetrahedra.is_empty())
        {
            let _ = writeln!(out, "/INTER/TYPE7/1\nSelfContact");
            let _ = writeln!(out, "{:10}{:10}{:10}{:10}{:10}{:10}{:10}{:10}", 1, 1, 2, 2, 0, 0, 0, 0);
            let _ = writeln!(out, "{:20.6e}{:20.6e}{:20.6e}\n", 1.0, cfg.contact_friction, 0.5);
        }
    }
    let _ = writeln!(out, "/END");
    out
}

/// Write an OpenRadioss-compliant fixed-width engine deck (`opencourant_0001.rad`).
pub fn write_opencourant_engine_deck(study: &SimulationStudy) -> String {
    let cfg = &study.explicit_settings;
    let est = courant_stability_estimate(study);
    let anim_dt = (cfg.end_time_ms / f64::from(cfg.output_frames.max(1))).max(1e-4);
    let his_dt = (cfg.end_time_ms / 100.0).max(1e-4);
    let mut out = String::new();
    let _ = writeln!(out, "/RUN/opencourant/1/");
    let _ = writeln!(out, "{:20.6}", cfg.end_time_ms.max(0.01));
    let _ = writeln!(out, "/VERS/2021");
    let _ = writeln!(out, "/DT/NODA/CST/0");
    let _ = writeln!(out, "{:20.6}{:20.6e}", cfg.cfl_safety_factor, est.effective_dt_us * 1.0e-3);
    let _ = writeln!(out, "/ANIM/DT");
    let _ = writeln!(out, "{:20.6}{:20.6}", 0.0, anim_dt);
    let _ = writeln!(out, "/ANIM/VECT/VEL");
    let _ = writeln!(out, "/ANIM/VECT/DISP");
    let _ = writeln!(out, "/ANIM/ELEM/VONM");
    let _ = writeln!(out, "/ANIM/ELEM/EPSP");
    let _ = writeln!(out, "/TFILE/0");
    let _ = writeln!(out, "{:20.6}", his_dt);
    let _ = writeln!(out, "/END");
    out
}

/// Parse a legacy ASCII `.vtk` file produced by `anim_to_vtk` into [`SimResults`].
///
/// Properly filters out rigid-wall dummy points (`NODE_ID == 0`), reorders nodal arrays by
/// 1-based `NODE_ID` so they align with TANIT's mesh node indices, skips metadata fields
/// (`NODE_ID`, `ELEMENT_ID`, `PART_ID`, `EROSION_STATUS`), and puts physical fields
/// (`Total Displacement`, `Velocity Magnitude`, `Von Mises Stress`, `Plastic Strain`) first.
pub fn parse_vtk_legacy_ascii(text: &str, step_name: &str) -> Result<SimResults, String> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let mut n_points: usize = 0;
    let mut n_cells: usize = 0;
    let mut in_point_data = false;
    let mut in_cell_data = false;
    let mut node_ids: Vec<usize> = Vec::new();
    let mut disp_raw: Vec<[f64; 3]> = Vec::new();
    let mut vel_raw: Vec<[f64; 3]> = Vec::new();
    let mut scalar_point_fields: Vec<(String, String, Vec<f64>)> = Vec::new();
    let mut elem_ids: Vec<usize> = Vec::new();
    let mut cell_vm: Vec<f64> = Vec::new();
    let mut cell_epsp: Vec<f64> = Vec::new();

    while let Some(line) = lines.next() {
        if let Some(rest) = line.strip_prefix("POINTS ") {
            n_points = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
            in_point_data = false;
            in_cell_data = false;
            continue;
        }
        if let Some(rest) = line.strip_prefix("CELLS ") {
            n_cells = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
            in_point_data = false;
            in_cell_data = false;
            continue;
        }
        if line.starts_with("POINT_DATA ") {
            in_point_data = true;
            in_cell_data = false;
            if let Some(n) = line.split_whitespace().nth(1).and_then(|s| s.parse::<usize>().ok()) {
                n_points = n;
            }
            continue;
        }
        if line.starts_with("CELL_DATA ") {
            in_point_data = false;
            in_cell_data = true;
            if let Some(n) = line.split_whitespace().nth(1).and_then(|s| s.parse::<usize>().ok()) {
                n_cells = n;
            }
            continue;
        }
        if !in_point_data && !in_cell_data {
            continue;
        }
        if let Some(rest) = line.strip_prefix("SCALARS ") {
            let name = rest.split_whitespace().next().unwrap_or("Scalar").to_string();
            let low = name.to_ascii_lowercase();
            let target_n = if in_point_data { n_points } else { n_cells };
            let mut vals: Vec<f64> = Vec::with_capacity(target_n);
            for l in lines.by_ref() {
                if l.starts_with("LOOKUP_TABLE") {
                    continue;
                }
                if l.starts_with("SCALARS ") || l.starts_with("VECTORS ") || l.starts_with("CELL_DATA ") || l.starts_with("POINT_DATA ") {
                    break;
                }
                for tok in l.split_whitespace() {
                    if let Ok(v) = tok.parse::<f64>() {
                        vals.push(v);
                    }
                }
                if target_n > 0 && vals.len() >= target_n {
                    break;
                }
            }
            if in_point_data {
                if low == "node_id" {
                    node_ids = vals.into_iter().map(|v| v.max(0.0).round() as usize).collect();
                } else if !vals.is_empty() {
                    let unit = if low.contains("stress") || low.contains("von") {
                        "MPa"
                    } else if low.contains("strain") || low.contains("epsp") {
                        "mm/mm"
                    } else {
                        "-"
                    };
                    scalar_point_fields.push((name.replace('_', " "), unit.to_string(), vals));
                }
            } else if in_cell_data {
                if low == "element_id" {
                    elem_ids = vals.into_iter().map(|v| v.max(0.0).round() as usize).collect();
                } else if low.contains("3delem_von_mises") || (cell_vm.is_empty() && low.contains("von_mises")) {
                    cell_vm = vals;
                } else if low.contains("3delem_plastic_strain") || (cell_epsp.is_empty() && low.contains("plastic_strain")) {
                    cell_epsp = vals;
                }
            }
        } else if let Some(rest) = line.strip_prefix("VECTORS ") {
            let name = rest.split_whitespace().next().unwrap_or("Vector").to_string();
            let low = name.to_ascii_lowercase();
            let mut flat: Vec<f64> = Vec::with_capacity(n_points * 3);
            for l in lines.by_ref() {
                for tok in l.split_whitespace() {
                    if let Ok(v) = tok.parse::<f64>() {
                        flat.push(v);
                    }
                }
                if n_points > 0 && flat.len() >= n_points * 3 {
                    break;
                }
            }
            if in_point_data {
                let vecs: Vec<[f64; 3]> = flat.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
                if low.contains("disp") {
                    disp_raw = vecs;
                } else if low.contains("vel") {
                    vel_raw = vecs;
                }
            }
        }
    }

    // Reorder nodal arrays by 1-based NODE_ID, excluding rigid-wall dummy points (NODE_ID == 0).
    let max_node_id = node_ids.iter().copied().max().unwrap_or(0);
    let mut fields: Vec<tanit_engine::doc::sim_study::ResultField> = Vec::new();
    let mut deformed_offsets: Vec<[f32; 3]> = Vec::new();
    let mut velocity_vectors: Vec<[f32; 3]> = Vec::new();

    if max_node_id > 0 && !node_ids.is_empty() {
        if !disp_raw.is_empty() {
            let mut ordered = vec![[0.0_f64; 3]; max_node_id];
            for (i, &nid) in node_ids.iter().enumerate() {
                if nid > 0
                    && nid <= max_node_id
                    && let Some(&v) = disp_raw.get(i)
                {
                    ordered[nid - 1] = v;
                }
            }
            let mags: Vec<f64> = ordered.iter().map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()).collect();
            deformed_offsets = ordered.iter().map(|v| [v[0] as f32, v[1] as f32, v[2] as f32]).collect();
            fields.push(make_result_field("Total Displacement", "mm", mags));
        }
        if !vel_raw.is_empty() {
            let mut ordered = vec![[0.0_f64; 3]; max_node_id];
            for (i, &nid) in node_ids.iter().enumerate() {
                if nid > 0
                    && nid <= max_node_id
                    && let Some(&v) = vel_raw.get(i)
                {
                    ordered[nid - 1] = v;
                }
            }
            let mags: Vec<f64> = ordered.iter().map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()).collect();
            velocity_vectors = ordered.iter().map(|v| [v[0] as f32, v[1] as f32, v[2] as f32]).collect();
            fields.push(make_result_field("Velocity Magnitude", "m/s", mags));
        }
        for (name, unit, raw) in scalar_point_fields {
            let mut ordered = vec![0.0_f64; max_node_id];
            for (i, &nid) in node_ids.iter().enumerate() {
                if nid > 0
                    && nid <= max_node_id
                    && let Some(&v) = raw.get(i)
                {
                    ordered[nid - 1] = v;
                }
            }
            fields.push(make_result_field(&name, &unit, ordered));
        }
    } else {
        if !disp_raw.is_empty() {
            let mags: Vec<f64> = disp_raw.iter().map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()).collect();
            deformed_offsets = disp_raw.iter().map(|v| [v[0] as f32, v[1] as f32, v[2] as f32]).collect();
            fields.push(make_result_field("Total Displacement", "mm", mags));
        }
        if !vel_raw.is_empty() {
            let mags: Vec<f64> = vel_raw.iter().map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()).collect();
            velocity_vectors = vel_raw.iter().map(|v| [v[0] as f32, v[1] as f32, v[2] as f32]).collect();
            fields.push(make_result_field("Velocity Magnitude", "m/s", mags));
        }
        for (name, unit, raw) in scalar_point_fields {
            fields.push(make_result_field(&name, &unit, raw));
        }
    }

    // Include cell-centered Von Mises stress & plastic strain (converting GPa -> MPa for kg/mm/ms).
    let filter_cell = |vals: &[f64], scale: f64| -> Vec<f64> {
        if elem_ids.len() == vals.len() {
            vals.iter().zip(elem_ids.iter()).filter(|&(_, &eid)| eid > 0).map(|(&v, _)| v * scale).collect()
        } else {
            vals.iter().map(|&v| v * scale).collect()
        }
    };
    if !cell_vm.is_empty() {
        let vm_mpa = filter_cell(&cell_vm, 1000.0);
        if !vm_mpa.is_empty() {
            fields.push(make_result_field("Von Mises Stress", "MPa", vm_mpa));
        }
    }
    if !cell_epsp.is_empty() {
        let epsp = filter_cell(&cell_epsp, 1.0);
        if !epsp.is_empty() {
            fields.push(make_result_field("Equivalent Plastic Strain", "mm/mm", epsp));
        }
    }

    if fields.is_empty() {
        return Err("OpenCourant VTK file contained no physical result fields.".to_string());
    }
    let (mn, mx, unit) = (fields[0].min_val, fields[0].max_val, fields[0].unit.clone());
    Ok(SimResults {
        step_name: step_name.to_string(),
        solver_name: "OpenCourant".to_string(),
        fields,
        min_val: mn,
        max_val: mx,
        unit,
        deformed_offsets,
        stress_tensors: Vec::new(),
        velocity_vectors,
        time_history: Vec::new(),
        frames: Vec::new(),
        inp_text: String::new(),
        dat_text: String::new(),
        is_dirty: false,
    })
}

/// Parse external OpenCourant / OpenRadioss output files from `work_dir` (no built-in fallback).
pub fn parse_opencourant_work_dir(work_dir: &std::path::Path, study: &SimulationStudy, step_name: &str) -> Result<SimResults, String> {
    let out_file = work_dir.join("opencourant_results.out");
    if out_file.is_file() {
        let text = std::fs::read_to_string(&out_file).map_err(|e| format!("failed reading {}: {e}", out_file.display()))?;
        return parse_opencourant_output(&text, step_name);
    }

    // Parse all converted VTK animation frames (A001..A040) written by `anim_to_vtk`.
    if let Ok(entries) = std::fs::read_dir(work_dir) {
        let mut vtk_files: Vec<std::path::PathBuf> =
            entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("vtk"))).collect();
        vtk_files.sort();
        if !vtk_files.is_empty() {
            let num_frames = vtk_files.len();
            let dt_frame = (study.explicit_settings.end_time_ms / (num_frames as f64).max(1.0)).max(1e-4);
            let mut frames = Vec::with_capacity(num_frames);

            for (i, vtk_path) in vtk_files.iter().enumerate() {
                if let Ok(text) = std::fs::read_to_string(vtk_path)
                    && let Ok(r) = parse_vtk_legacy_ascii(&text, step_name)
                {
                    let time_ms = (i as f64) * dt_frame;
                    frames.push(tanit_engine::doc::sim_study::SimTransientFrame {
                        time_ms,
                        fields: r.fields,
                        deformed_offsets: r.deformed_offsets,
                        velocity_vectors: r.velocity_vectors,
                    });
                }
            }

            if !frames.is_empty() {
                // Compute global min & max for each field across all transient frames 0..N
                // so the colorbar legend reflects the true peak impact stress across collision.
                if let Some(first_frame) = frames.first() {
                    let field_names: Vec<String> = first_frame.fields.iter().map(|f| f.name.clone()).collect();
                    for field_name in &field_names {
                        let mut global_min = f64::INFINITY;
                        let mut global_max = f64::NEG_INFINITY;
                        for fr in &frames {
                            if let Some(f) = fr.fields.iter().find(|f| f.name == *field_name) {
                                for &v in &f.values {
                                    if v.is_finite() {
                                        global_min = global_min.min(v);
                                        global_max = global_max.max(v);
                                    }
                                }
                            }
                        }
                        if global_min.is_finite() && global_max.is_finite() {
                            let span = (global_max - global_min).max(1e-12);
                            for fr in &mut frames {
                                if let Some(f) = fr.fields.iter_mut().find(|f| f.name == *field_name) {
                                    f.min_val = global_min;
                                    f.max_val = global_max;
                                    f.normalized_values = f
                                        .values
                                        .iter()
                                        .map(|&v| {
                                            let safe_v = if v.is_nan() { 0.0 } else { v };
                                            ((safe_v - global_min) / span).clamp(0.0, 1.0) as f32
                                        })
                                        .collect();
                                }
                            }
                        }
                    }

                    let last_idx = frames.len() - 1;
                    let main_fields = frames[last_idx].fields.clone();
                    let main_offsets = frames[last_idx].deformed_offsets.clone();
                    let main_vels = frames[last_idx].velocity_vectors.clone();
                    let primary_min = main_fields.first().map(|f| f.min_val).unwrap_or(0.0);
                    let primary_max = main_fields.first().map(|f| f.max_val).unwrap_or(0.0);
                    let primary_unit = main_fields.first().map(|f| f.unit.clone()).unwrap_or_else(|| "mm".into());

                    return Ok(SimResults {
                        step_name: step_name.to_string(),
                        solver_name: "OpenCourant".to_string(),
                        fields: main_fields,
                        min_val: primary_min,
                        max_val: primary_max,
                        unit: primary_unit,
                        deformed_offsets: main_offsets,
                        stress_tensors: Vec::new(),
                        velocity_vectors: main_vels,
                        time_history: Vec::new(),
                        frames,
                        inp_text: String::new(),
                        dat_text: String::new(),
                        is_dirty: false,
                    });
                }
            }
        }
    }

    let engine_out = ["opencourant_0001.out", "opencourant_0000.out"].iter().map(|name| work_dir.join(name)).find(|p| p.is_file());
    if let Some(log_path) = engine_out {
        let log_txt = std::fs::read_to_string(&log_path).unwrap_or_default();
        if log_txt.contains("ERROR") && !log_txt.contains("NORMAL TERMINATION") {
            let err_lines: Vec<&str> = log_txt.lines().filter(|l| l.contains("ERROR")).take(4).collect();
            return Err(format!("OpenCourant/Radioss reported error: {}", err_lines.join(" | ")));
        }
        // Starter-only / check run or engine run that finished without writing VTK fields:
        // still attach a valid summary result so it appears in the browser tree for inspection.
        let n_nodes = study.mesh_data.as_ref().map(|m| m.nodes.len()).unwrap_or(0);
        let zeros = vec![0.0_f64; n_nodes];
        let fields = vec![make_result_field("Total Displacement", "mm", zeros)];
        return Ok(SimResults {
            step_name: format!("{step_name} ({})", log_path.file_name().and_then(|n| n.to_str()).unwrap_or("log")),
            solver_name: "OpenCourant".to_string(),
            fields,
            min_val: 0.0,
            max_val: 0.0,
            unit: "mm".into(),
            deformed_offsets: Vec::new(),
            stress_tensors: Vec::new(),
            velocity_vectors: Vec::new(),
            time_history: Vec::new(),
            frames: Vec::new(),
            inp_text: String::new(),
            dat_text: log_txt,
            is_dirty: false,
        });
    }

    Err("missing OpenCourant output file (opencourant_results.out or .vtk).".to_string())
}

/// Parse OpenCourant ASCII results output (`NODE_RESULTS` and `TIME_HISTORY` blocks).
pub fn parse_opencourant_output(text: &str, step_name: &str) -> Result<SimResults, String> {
    let mut in_nodes = false;
    let mut in_hist = false;

    let mut vm_vals = Vec::new();
    let mut ep_vals = Vec::new();
    let mut disp_mags = Vec::new();
    let mut vel_mags = Vec::new();
    let mut accel_vals = Vec::new();
    let mut press_vals = Vec::new();
    let mut dmg_vals = Vec::new();
    let mut deformed_offsets = Vec::new();
    let mut time_history = Vec::new();

    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if t == "NODE_RESULTS" {
            in_nodes = true;
            in_hist = false;
            continue;
        }
        if t == "TIME_HISTORY" {
            in_nodes = false;
            in_hist = true;
            continue;
        }
        if t == "END" {
            in_nodes = false;
            in_hist = false;
            continue;
        }
        let toks: Vec<f64> = t.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        if in_nodes && toks.len() >= 9 {
            // node_id dx dy dz vm_stress plastic_strain vel_mag accel_g [pressure_kpa] [damage]
            let (dx, dy, dz) = (toks[1], toks[2], toks[3]);
            let vm = toks[4];
            let ep = toks[5];
            let vmag = toks[6];
            let acc = toks[7];
            let p_kpa = toks.get(8).copied().unwrap_or(0.0);
            let dmg = toks.get(9).copied().unwrap_or(0.0);
            disp_mags.push((dx * dx + dy * dy + dz * dz).sqrt());
            deformed_offsets.push([dx as f32, dy as f32, dz as f32]);
            vm_vals.push(vm);
            ep_vals.push(ep);
            vel_mags.push(vmag);
            accel_vals.push(acc);
            press_vals.push(p_kpa);
            dmg_vals.push(dmg);
        } else if in_hist && toks.len() >= 7 {
            time_history.push(TimeHistorySample {
                step_or_time: toks[0],
                label: format!("{:.2} ms", toks[0]),
                peak_stress_mpa: toks[1],
                peak_disp_mm: toks[2],
                max_velocity_ms: toks[3],
                kinetic_energy_j: toks[4],
                internal_energy_j: toks[5],
                courant_dt_us: toks[6],
                ..Default::default()
            });
        }
    }

    if vm_vals.is_empty() && disp_mags.is_empty() {
        return Err("OpenCourant output contained no NODE_RESULTS rows.".to_string());
    }

    let fields = vec![
        make_result_field("Von Mises Stress", "MPa", vm_vals),
        make_result_field("Equivalent Plastic Strain", "mm/mm", ep_vals),
        make_result_field("Total Displacement", "mm", disp_mags),
        make_result_field("Velocity Magnitude", "m/s", vel_mags),
        make_result_field("Peak Acceleration", "g", accel_vals),
        make_result_field("Blast Overpressure", "kPa", press_vals),
        make_result_field("Element Damage / Erosion", "-", dmg_vals),
    ];

    let (mn, mx) = (fields[0].min_val, fields[0].max_val);
    Ok(SimResults {
        step_name: step_name.to_string(),
        solver_name: "OpenCourant".to_string(),
        fields,
        min_val: mn,
        max_val: mx,
        unit: "MPa".into(),
        deformed_offsets,
        stress_tensors: Vec::new(),
        velocity_vectors: Vec::new(),
        time_history,
        frames: Vec::new(),
        inp_text: String::new(),
        dat_text: String::new(),
        is_dirty: false,
    })
}
