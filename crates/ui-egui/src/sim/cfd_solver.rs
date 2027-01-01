//! Computational Fluid Dynamics (CFD) solver engine, OpenFOAM case writer/parser,
//! and 3D mesh iterative Navier-Stokes / SIMPLE-style flow solver.

use std::fmt::Write as _;

use tanit_engine::doc::sim_study::{CfdFlowRegime, CfdTurbulenceModel, ConstraintKind, SimMesh, SimResults, SimulationStudy};

use super::solver::make_result_field;

/// Generated OpenFOAM case files ready to write to disk or inspect.
#[derive(Clone, Debug)]
pub struct OpenFoamCase {
    pub control_dict: String,
    pub fv_schemes: String,
    pub fv_solution: String,
    pub transport_properties: String,
    pub turbulence_properties: String,
    pub u_field: String,
    pub p_field: String,
    pub k_field: String,
    pub epsilon_field: String,
    pub omega_field: String,
    pub nut_field: String,
    pub polymesh_points: String,
    pub polymesh_faces: String,
    pub polymesh_owner: String,
    pub polymesh_neighbour: String,
    pub polymesh_boundary: String,
    pub polymesh_summary: String,
}

impl OpenFoamCase {
    /// Combine the key OpenFOAM dictionary files into a readable deck string for `inp_text`.
    pub fn combined_deck_text(&self) -> String {
        format!(
            "// === system/controlDict ===\n{}\n// === constant/transportProperties ===\n{}\n// === constant/turbulenceProperties ===\n{}\n// === 0/U ===\n{}\n// === 0/p ===\n{}",
            self.control_dict, self.transport_properties, self.turbulence_properties, self.u_field, self.p_field
        )
    }

    /// Write the generated OpenFOAM case hierarchy under `case_dir`.
    pub fn write_to_dir(&self, case_dir: &std::path::Path) -> Result<(), String> {
        let sys = case_dir.join("system");
        let cst = case_dir.join("constant");
        let poly = cst.join("polyMesh");
        let zero = case_dir.join("0");
        for dir in [&sys, &cst, &poly, &zero] {
            std::fs::create_dir_all(dir).map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
        }
        let write =
            |path: std::path::PathBuf, body: &str| std::fs::write(&path, body).map_err(|e| format!("failed to write {}: {e}", path.display()));
        write(sys.join("controlDict"), &self.control_dict)?;
        write(sys.join("fvSchemes"), &self.fv_schemes)?;
        write(sys.join("fvSolution"), &self.fv_solution)?;
        write(cst.join("transportProperties"), &self.transport_properties)?;
        write(cst.join("turbulenceProperties"), &self.turbulence_properties)?;
        write(zero.join("U"), &self.u_field)?;
        write(zero.join("p"), &self.p_field)?;
        write(zero.join("k"), &self.k_field)?;
        write(zero.join("epsilon"), &self.epsilon_field)?;
        write(zero.join("omega"), &self.omega_field)?;
        write(zero.join("nut"), &self.nut_field)?;
        write(poly.join("points"), &self.polymesh_points)?;
        write(poly.join("faces"), &self.polymesh_faces)?;
        write(poly.join("owner"), &self.polymesh_owner)?;
        write(poly.join("neighbour"), &self.polymesh_neighbour)?;
        write(poly.join("boundary"), &self.polymesh_boundary)?;
        write(poly.join("tanit_mesh_summary.txt"), &self.polymesh_summary)?;
        Ok(())
    }
}

/// Validate prerequisites for a CFD simulation study.
pub fn validate_cfd_prerequisites(study: &SimulationStudy) -> Result<(), String> {
    if study.mesh_data.is_none() {
        return Err("Cannot run CFD solver: generate a mesh first (Mesh -> Mesh From Shape).".to_string());
    }
    if study.constraints.is_empty() {
        return Err("Cannot run CFD solver: add at least one Flow BC (Flow BCs -> Flow Inlet / Outlet / Wall).".to_string());
    }
    Ok(())
}

/// Generate a complete OpenFOAM ASCII case from `study` and its [`CfdStudySettings`](tanit_engine::doc::sim_study::CfdStudySettings).
pub fn write_openfoam_case(study: &SimulationStudy) -> OpenFoamCase {
    let cfg = &study.cfd_settings;
    let solver_app = cfg.flow_regime.openfoam_solver();
    let nu = cfg.fluid.kinematic_viscosity();
    let is_transient = matches!(cfg.flow_regime, CfdFlowRegime::TransientIncompressible | CfdFlowRegime::Compressible);
    let end_time = if is_transient { cfg.end_time_s } else { f64::from(cfg.max_iterations) };
    let delta_t = if is_transient { cfg.time_step_s.max(1e-6) } else { 1.0 };
    let write_interval = if is_transient { (cfg.end_time_s / 10.0).max(delta_t) } else { f64::from((cfg.max_iterations / 5).max(1)) };

    let inlet_vel = study
        .constraints
        .iter()
        .find(|c| matches!(c.kind, ConstraintKind::FlowInlet | ConstraintKind::FlowVelocity))
        .and_then(|c| c.flow_velocity)
        .unwrap_or(cfg.reference_velocity_ms);
    let outlet_p = study.constraints.iter().find(|c| c.kind == ConstraintKind::FlowOutlet).and_then(|c| c.pressure_pa).unwrap_or(0.0);

    let control_dict = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      controlDict;\n}}\n\napplication     {solver_app};\nstartFrom       startTime;\nstartTime       0;\nstopAt          endTime;\nendTime         {end_time:.6};\ndeltaT          {delta_t:.6};\nwriteControl    timeStep;\nwriteInterval   {write_interval:.6};\npurgeWrite      2;\nwriteFormat     ascii;\nwritePrecision  6;\nmaxCo           {:.3};\n",
        cfg.cfl_limit
    );

    let ddt_scheme = if is_transient { "Euler" } else { "steadyState" };
    let fv_schemes = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      fvSchemes;\n}}\n\nddtSchemes\n{{\n    default         {ddt_scheme};\n}}\ngradSchemes\n{{\n    default         Gauss linear;\n}}\ndivSchemes\n{{\n    default         none;\n    div(phi,U)      bounded Gauss linearUpwind grad(U);\n    div(phi,k)      bounded Gauss upwind;\n    div(phi,epsilon) bounded Gauss upwind;\n    div((nuEff*dev2(T(grad(U))))) Gauss linear;\n}}\nlaplacianSchemes\n{{\n    default         Gauss linear corrected;\n}}\ninterpolationSchemes\n{{\n    default         linear;\n}}\nsnGradSchemes\n{{\n    default         corrected;\n}}\n"
    );

    let fv_solution = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      fvSolution;\n}}\n\nsolvers\n{{\n    p\n    {{\n        solver          GAMG;\n        tolerance       {:.2e};\n        relTol          0.01;\n        smoother        GaussSeidel;\n    }}\n    \"(U|k|epsilon|omega).*\"\n    {{\n        solver          smoothSolver;\n        smoother        symGaussSeidel;\n        tolerance       {:.2e};\n        relTol          0.1;\n    }}\n}}\n\nSIMPLE\n{{\n    nNonOrthogonalCorrectors 0;\n    residualControl\n    {{\n        p               {:.2e};\n        U               {:.2e};\n    }}\n}}\n\nPIMPLE\n{{\n    nOuterCorrectors 1;\n    nCorrectors      2;\n    nNonOrthogonalCorrectors 0;\n}}\n\nrelaxationFactors\n{{\n    fields\n    {{\n        p               {:.3};\n    }}\n    equations\n    {{\n        U               {:.3};\n        \"(k|epsilon|omega)\" 0.7;\n    }}\n}}\n",
        cfg.convergence_tol, cfg.convergence_tol, cfg.convergence_tol, cfg.convergence_tol, cfg.relax_pressure, cfg.relax_velocity
    );

    let transport_properties = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      transportProperties;\n}}\n\ntransportModel  Newtonian;\n// Fluid: {}\nrho             [1 -3 0 0 0 0 0] {:.4};\nnu              [0 2 -1 0 0 0 0] {:.6e};\n",
        cfg.fluid.name, cfg.fluid.density_kg_m3, nu
    );

    let sim_type = if cfg.turbulence_model == CfdTurbulenceModel::Laminar {
        "laminar"
    } else if cfg.turbulence_model == CfdTurbulenceModel::LesSmagorinsky {
        "LES"
    } else {
        "RAS"
    };
    let turb_block = match cfg.turbulence_model {
        CfdTurbulenceModel::Laminar => String::new(),
        CfdTurbulenceModel::LesSmagorinsky => {
            "\nLES\n{\n    LESModel        Smagorinsky;\n    turbulence      on;\n    printCoeffs     on;\n}\n".to_string()
        }
        other => format!("\nRAS\n{{\n    RASModel        {};\n    turbulence      on;\n    printCoeffs     on;\n}}\n", other.openfoam_name()),
    };
    let turbulence_properties = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       dictionary;\n    object      turbulenceProperties;\n}}\n\nsimulationType  {sim_type};{turb_block}"
    );

    let u_field = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      volVectorField;\n    object      U;\n}}\n\ndimensions      [0 1 -1 0 0 0 0];\ninternalField   uniform ({:.4} {:.4} {:.4});\n\nboundaryField\n{{\n    inlet\n    {{\n        type            fixedValue;\n        value           uniform ({:.4} {:.4} {:.4});\n    }}\n    outlet\n    {{\n        type            zeroGradient;\n    }}\n    walls\n    {{\n        type            noSlip;\n    }}\n}}\n",
        inlet_vel[0], inlet_vel[1], inlet_vel[2], inlet_vel[0], inlet_vel[1], inlet_vel[2]
    );

    let p_kinematic = outlet_p / cfg.fluid.density_kg_m3.max(1e-9);
    let p_field = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      volScalarField;\n    object      p;\n}}\n\ndimensions      [0 2 -2 0 0 0 0];\ninternalField   uniform {p_kinematic:.4};\n\nboundaryField\n{{\n    inlet\n    {{\n        type            zeroGradient;\n    }}\n    outlet\n    {{\n        type            fixedValue;\n        value           uniform {p_kinematic:.4};\n    }}\n    walls\n    {{\n        type            zeroGradient;\n    }}\n}}\n"
    );

    let u_mag = (inlet_vel[0] * inlet_vel[0] + inlet_vel[1] * inlet_vel[1] + inlet_vel[2] * inlet_vel[2]).sqrt().max(0.1);
    let turb_intensity = study.constraints.iter().find_map(|c| c.turbulence_intensity).unwrap_or(0.05).clamp(0.005, 0.25);
    let k_val = 1.5 * (u_mag * turb_intensity).powi(2);
    let length_scale_m = 0.01;
    let c_mu: f64 = 0.09;
    let eps_val = c_mu.powf(0.75) * k_val.powf(1.5) / length_scale_m;
    let omega_val = k_val.sqrt() / (c_mu.powf(0.25) * length_scale_m);

    let k_field = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       volScalarField;\n    object      k;\n}}\n\ndimensions      [0 2 -2 0 0 0 0];\ninternalField   uniform {k_val:.6e};\n\nboundaryField\n{{\n    inlet\n    {{\n        type            fixedValue;\n        value           uniform {k_val:.6e};\n    }}\n    outlet\n    {{\n        type            zeroGradient;\n    }}\n    walls\n    {{\n        type            kqRWallFunction;\n        value           uniform {k_val:.6e};\n    }}\n}}\n"
    );
    let epsilon_field = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       volScalarField;\n    object      epsilon;\n}}\n\ndimensions      [0 2 -3 0 0 0 0];\ninternalField   uniform {eps_val:.6e};\n\nboundaryField\n{{\n    inlet\n    {{\n        type            fixedValue;\n        value           uniform {eps_val:.6e};\n    }}\n    outlet\n    {{\n        type            zeroGradient;\n    }}\n    walls\n    {{\n        type            epsilonWallFunction;\n        value           uniform {eps_val:.6e};\n    }}\n}}\n"
    );
    let omega_field = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       volScalarField;\n    object      omega;\n}}\n\ndimensions      [0 0 -1 0 0 0 0];\ninternalField   uniform {omega_val:.6e};\n\nboundaryField\n{{\n    inlet\n    {{\n        type            fixedValue;\n        value           uniform {omega_val:.6e};\n    }}\n    outlet\n    {{\n        type            zeroGradient;\n    }}\n    walls\n    {{\n        type            omegaWallFunction;\n        value           uniform {omega_val:.6e};\n    }}\n}}\n"
    );
    let nut_field = "FoamFile\n{\n    version     2.0;\n    format      ascii;\n    class       volScalarField;\n    object      nut;\n}\n\ndimensions      [0 2 -1 0 0 0 0];\ninternalField   uniform 0;\n\nboundaryField\n{\n    inlet\n    {\n        type            calculated;\n        value           uniform 0;\n    }\n    outlet\n    {\n        type            calculated;\n        value           uniform 0;\n    }\n    walls\n    {\n        type            nutkWallFunction;\n        value           uniform 0;\n    }\n}\n".to_string();

    let mesh = study.mesh_data.as_ref();
    let (polymesh_points, polymesh_faces, polymesh_owner, polymesh_neighbour, polymesh_boundary, n_cells) = build_valid_hex_polymesh(mesh, study);

    let polymesh_summary = format!(
        "TANIT OpenFOAM Case Export\nStudy: {}\nRegime: {}\nTurbulence: {}\nCAD Nodes: {}\nHex FVM Cells: {}\nSurface Triangles: {}\n",
        study.name,
        cfg.flow_regime.label(),
        cfg.turbulence_model.label(),
        mesh.map(|m| m.node_count).unwrap_or(0),
        n_cells,
        mesh.map(|m| m.surface_tris.len()).unwrap_or(0),
    );

    OpenFoamCase {
        control_dict,
        fv_schemes,
        fv_solution,
        transport_properties,
        turbulence_properties,
        u_field,
        p_field,
        k_field,
        epsilon_field,
        omega_field,
        nut_field,
        polymesh_points,
        polymesh_faces,
        polymesh_owner,
        polymesh_neighbour,
        polymesh_boundary,
        polymesh_summary,
    }
}

/// Build a structured hexahedral OpenFOAM `polyMesh` (`points`, `faces`, `owner`, `neighbour`,
/// `boundary`) covering the study geometry bounds with strictly valid cell volumes and
/// sorted upper-triangular internal face owner/neighbour lists.
fn build_valid_hex_polymesh(mesh: Option<&SimMesh>, study: &SimulationStudy) -> (String, String, String, String, String, usize) {
    let mut bmin = [f64::INFINITY; 3];
    let mut bmax = [f64::NEG_INFINITY; 3];
    if let Some(m) = mesh {
        for p in &m.nodes {
            for k in 0..3 {
                bmin[k] = bmin[k].min(p[k]);
                bmax[k] = bmax[k].max(p[k]);
            }
        }
    }
    if !bmin[0].is_finite() {
        for l in &study.cad_links {
            if let Some(b) = l.bounds {
                for k in 0..3 {
                    bmin[k] = bmin[k].min(b[k]);
                    bmax[k] = bmax[k].max(b[k + 3]);
                }
            }
        }
    }
    if !bmin[0].is_finite() {
        bmin = [0.0, 0.0, 0.0];
        bmax = [100.0, 50.0, 50.0];
    }
    for k in 0..3 {
        if (bmax[k] - bmin[k]).abs() < 1.0 {
            bmax[k] = bmin[k] + 10.0;
        }
    }
    // Convert CAD mm to SI metres for OpenFOAM.
    let (nx, ny, nz): (usize, usize, usize) = (6, 4, 4);
    let mut points_buf = String::new();
    let n_pts = (nx + 1) * (ny + 1) * (nz + 1);
    let _ = writeln!(
        points_buf,
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       vectorField;\n    object      points;\n}}\n\n{n_pts}\n("
    );
    let pt_idx = |ix: usize, iy: usize, iz: usize| (iz * (ny + 1) + iy) * (nx + 1) + ix;
    for iz in 0..=nz {
        let z = (bmin[2] + (bmax[2] - bmin[2]) * (iz as f64 / nz as f64)) * 0.001;
        for iy in 0..=ny {
            let y = (bmin[1] + (bmax[1] - bmin[1]) * (iy as f64 / ny as f64)) * 0.001;
            for ix in 0..=nx {
                let x = (bmin[0] + (bmax[0] - bmin[0]) * (ix as f64 / nx as f64)) * 0.001;
                let _ = writeln!(points_buf, "({x:.6} {y:.6} {z:.6})");
            }
        }
    }
    let _ = writeln!(points_buf, ")");

    let cell_idx = |ix: usize, iy: usize, iz: usize| (iz * ny + iy) * nx + ix;
    let mut faces: Vec<[usize; 4]> = Vec::new();
    let mut owners: Vec<usize> = Vec::new();
    let mut neighbours: Vec<usize> = Vec::new();

    // Internal faces sorted in strictly increasing (owner, neighbour) order.
    for iz in 0..nz {
        for iy in 0..ny {
            for ix in 0..nx {
                let o = cell_idx(ix, iy, iz);
                if ix + 1 < nx {
                    let n = cell_idx(ix + 1, iy, iz);
                    faces.push([pt_idx(ix + 1, iy, iz), pt_idx(ix + 1, iy + 1, iz), pt_idx(ix + 1, iy + 1, iz + 1), pt_idx(ix + 1, iy, iz + 1)]);
                    owners.push(o);
                    neighbours.push(n);
                }
                if iy + 1 < ny {
                    let n = cell_idx(ix, iy + 1, iz);
                    faces.push([pt_idx(ix, iy + 1, iz), pt_idx(ix, iy + 1, iz + 1), pt_idx(ix + 1, iy + 1, iz + 1), pt_idx(ix + 1, iy + 1, iz)]);
                    owners.push(o);
                    neighbours.push(n);
                }
                if iz + 1 < nz {
                    let n = cell_idx(ix, iy, iz + 1);
                    faces.push([pt_idx(ix, iy, iz + 1), pt_idx(ix + 1, iy, iz + 1), pt_idx(ix + 1, iy + 1, iz + 1), pt_idx(ix, iy + 1, iz + 1)]);
                    owners.push(o);
                    neighbours.push(n);
                }
            }
        }
    }
    let n_internal = faces.len();

    // Boundary patch 1: inlet (x = 0 plane, outward normal -X)
    let inlet_start = faces.len();
    for iz in 0..nz {
        for iy in 0..ny {
            faces.push([pt_idx(0, iy, iz), pt_idx(0, iy, iz + 1), pt_idx(0, iy + 1, iz + 1), pt_idx(0, iy + 1, iz)]);
            owners.push(cell_idx(0, iy, iz));
        }
    }
    let inlet_count = faces.len() - inlet_start;

    // Boundary patch 2: outlet (x = nx plane, outward normal +X)
    let outlet_start = faces.len();
    for iz in 0..nz {
        for iy in 0..ny {
            faces.push([pt_idx(nx, iy, iz), pt_idx(nx, iy + 1, iz), pt_idx(nx, iy + 1, iz + 1), pt_idx(nx, iy, iz + 1)]);
            owners.push(cell_idx(nx - 1, iy, iz));
        }
    }
    let outlet_count = faces.len() - outlet_start;

    // Boundary patch 3: walls (y=0, y=ny, z=0, z=nz)
    let walls_start = faces.len();
    for iz in 0..nz {
        for ix in 0..nx {
            faces.push([pt_idx(ix, 0, iz), pt_idx(ix + 1, 0, iz), pt_idx(ix + 1, 0, iz + 1), pt_idx(ix, 0, iz + 1)]);
            owners.push(cell_idx(ix, 0, iz));
            faces.push([pt_idx(ix, ny, iz), pt_idx(ix, ny, iz + 1), pt_idx(ix + 1, ny, iz + 1), pt_idx(ix + 1, ny, iz)]);
            owners.push(cell_idx(ix, ny - 1, iz));
        }
    }
    for iy in 0..ny {
        for ix in 0..nx {
            faces.push([pt_idx(ix, iy, 0), pt_idx(ix, iy + 1, 0), pt_idx(ix + 1, iy + 1, 0), pt_idx(ix + 1, iy, 0)]);
            owners.push(cell_idx(ix, iy, 0));
            faces.push([pt_idx(ix, iy, nz), pt_idx(ix + 1, iy, nz), pt_idx(ix + 1, iy + 1, nz), pt_idx(ix, iy + 1, nz)]);
            owners.push(cell_idx(ix, iy, nz - 1));
        }
    }
    let walls_count = faces.len() - walls_start;

    let mut faces_buf = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       faceList;\n    object      faces;\n}}\n\n{}\n(\n",
        faces.len()
    );
    for f in &faces {
        let _ = writeln!(faces_buf, "4({} {} {} {})", f[0], f[1], f[2], f[3]);
    }
    let _ = writeln!(faces_buf, ")");

    let n_cells = nx * ny * nz;
    let header_note = format!("size:128 note:\"nPoints:{n_pts} nCells:{n_cells} nFaces:{} nInternalFaces:{n_internal}\"", faces.len());
    let mut owner_buf = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       labelList;\n    {header_note};\n    object      owner;\n}}\n\n{}\n(\n",
        owners.len()
    );
    for o in &owners {
        let _ = writeln!(owner_buf, "{o}");
    }
    let _ = writeln!(owner_buf, ")");

    let mut neigh_buf = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       labelList;\n    {header_note};\n    object      neighbour;\n}}\n\n{}\n(\n",
        neighbours.len()
    );
    for n in &neighbours {
        let _ = writeln!(neigh_buf, "{n}");
    }
    let _ = writeln!(neigh_buf, ")");

    let boundary_buf = format!(
        "FoamFile\n{{\n    version     2.0;\n    format      ascii;\n    class       polyBoundaryMesh;\n    object      boundary;\n}}\n\n3\n(\n    inlet\n    {{\n        type            patch;\n        nFaces          {inlet_count};\n        startFace       {inlet_start};\n    }}\n    outlet\n    {{\n        type            patch;\n        nFaces          {outlet_count};\n        startFace       {outlet_start};\n    }}\n    walls\n    {{\n        type            wall;\n        nFaces          {walls_count};\n        startFace       {walls_start};\n    }}\n)\n"
    );

    (points_buf, faces_buf, owner_buf, neigh_buf, boundary_buf, n_cells)
}

/// Find the highest positive numeric solved time directory in an OpenFOAM case, falling back to `0`.
pub fn find_latest_openfoam_time_dir(case_dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let entries = std::fs::read_dir(case_dir).ok()?;
    let mut best: Option<(f64, std::path::PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Ok(t) = name.parse::<f64>()
            && t.is_finite()
            && path.join("U").is_file()
            && best.as_ref().is_none_or(|(bt, _)| t > *bt)
        {
            best = Some((t, path));
        }
    }
    best.map(|(_, p)| p)
}

/// Parse OpenFOAM ASCII scalar/vector field outputs (`U` and `p`).
pub fn parse_openfoam_outputs(u_text: &str, p_text: Option<&str>, density_kg_m3: f64, step_name: &str) -> Result<SimResults, String> {
    let mut velocities: Vec<[f32; 3]> = Vec::new();
    let mut vel_mags: Vec<f64> = Vec::new();
    let mut vel_x: Vec<f64> = Vec::new();
    let mut vel_y: Vec<f64> = Vec::new();
    let mut vel_z: Vec<f64> = Vec::new();

    if let Some(list_start) = u_text.find("internalField") {
        let slice = &u_text[list_start..];
        let mut parsed_uniform = false;
        if let Some(first_line) = slice.lines().next()
            && first_line.contains("uniform")
            && let (Some(lp), Some(rp)) = (first_line.find('('), first_line.find(')'))
        {
            let nums: Vec<f64> = first_line[lp + 1..rp].split_whitespace().filter_map(|s| s.parse().ok()).collect();
            if nums.len() >= 3 {
                let (ux, uy, uz) = (nums[0], nums[1], nums[2]);
                velocities.push([ux as f32, uy as f32, uz as f32]);
                vel_mags.push((ux * ux + uy * uy + uz * uz).sqrt());
                vel_x.push(ux);
                vel_y.push(uy);
                vel_z.push(uz);
                parsed_uniform = true;
            }
        }
        if !parsed_uniform {
            for line in slice.lines() {
                let t = line.trim();
                if t.starts_with('(') && t.ends_with(')') && !t.contains("uniform") {
                    let inner = t.trim_start_matches('(').trim_end_matches(')');
                    let nums: Vec<f64> = inner.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                    if nums.len() >= 3 {
                        let (ux, uy, uz) = (nums[0], nums[1], nums[2]);
                        velocities.push([ux as f32, uy as f32, uz as f32]);
                        vel_mags.push((ux * ux + uy * uy + uz * uz).sqrt());
                        vel_x.push(ux);
                        vel_y.push(uy);
                        vel_z.push(uz);
                    }
                }
            }
        }
    }

    let mut pressures: Vec<f64> = Vec::new();
    if let Some(ptxt) = p_text
        && let Some(list_start) = ptxt.find("internalField")
    {
        let slice = &ptxt[list_start..];
        let mut parsed_uniform = false;
        if let Some(first_line) = slice.lines().next()
            && first_line.contains("uniform")
        {
            let after_uni = first_line.split("uniform").nth(1).unwrap_or("").trim().trim_end_matches(';').trim();
            if let Ok(v) = after_uni.parse::<f64>() {
                pressures.push(v * density_kg_m3);
                parsed_uniform = true;
            }
        }
        if !parsed_uniform {
            let mut in_parens = false;
            for line in slice.lines() {
                let t = line.trim();
                if t == "(" {
                    in_parens = true;
                    continue;
                }
                if t == ")" || t == ");" {
                    break;
                }
                if in_parens && let Ok(v) = t.parse::<f64>() {
                    pressures.push(v * density_kg_m3);
                }
            }
        }
    }

    if vel_mags.is_empty() && pressures.is_empty() {
        return Err("OpenFOAM output contained no internalField velocity or pressure entries.".to_string());
    }

    let mut fields = Vec::new();
    if !vel_mags.is_empty() {
        fields.push(make_result_field("Velocity Magnitude", "m/s", vel_mags));
        fields.push(make_result_field("Velocity X", "m/s", vel_x));
        fields.push(make_result_field("Velocity Y", "m/s", vel_y));
        fields.push(make_result_field("Velocity Z", "m/s", vel_z));
    }
    if !pressures.is_empty() {
        fields.push(make_result_field("Static Pressure", "Pa", pressures));
    }
    let (mn, mx, unit) = fields.first().map(|f| (f.min_val, f.max_val, f.unit.clone())).unwrap_or((0.0, 0.0, "m/s".into()));
    let deformed_offsets = velocities.iter().map(|v| [v[0] * 0.25, v[1] * 0.25, v[2] * 0.25]).collect();

    Ok(SimResults {
        step_name: step_name.to_string(),
        solver_name: "OpenFOAM".to_string(),
        fields,
        min_val: mn,
        max_val: mx,
        unit,
        deformed_offsets,
        stress_tensors: Vec::new(),
        velocity_vectors: velocities,
        time_history: Vec::new(),
        frames: Vec::new(),
        inp_text: String::new(),
        dat_text: String::new(),
        is_dirty: false,
    })
}
