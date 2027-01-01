//! SIM (Simulation) command specifications for the six physics workspaces.

use crate::cmd::CommandSpec;
use serde_json::{Value, json};

fn run_sim_placeholder(_s: &mut crate::Session, p: &Value) -> Result<Value, crate::EngineError> {
    Ok(json!({
        "status": "placeholder",
        "params": p,
    }))
}

macro_rules! sim_cmd {
    ($id:expr, $label:expr, $icon:expr, $tab:expr, $panel:expr) => {
        CommandSpec::new($id, $label, run_sim_placeholder).at($tab, $panel).icon($icon)
    };
}

pub static COMMANDS: &[CommandSpec] = &[
    // Structural & Model
    sim_cmd!("sim.new_analysis", "New Analysis", "new-analysis", "SIM MODEL", "ANALYSIS"),
    sim_cmd!("sim.cfd_setup", "CFD Flow Setup", "solver-cfd", "SIM MODEL", "ANALYSIS"),
    sim_cmd!("sim.solid_material", "Solid Material", "solid-material", "SIM MODEL", "MATERIALS"),
    sim_cmd!("sim.non_linear_mechanical_material", "Non-Linear Mechanical Material", "non-linear-mechanical-material", "SIM MODEL", "MATERIALS"),
    sim_cmd!("sim.reinforced_material", "Reinforced Material (Concrete)", "reinforced-material", "SIM MODEL", "MATERIALS"),
    sim_cmd!("sim.material_editor", "Material Editor", "material-editor", "SIM MODEL", "MATERIALS"),
    sim_cmd!("sim.fluid_material", "Fluid Material", "fluid-material", "SIM MODEL", "MATERIALS"),
    sim_cmd!("sim.beam_cross_section", "Beam Cross Section", "beam-cross-section", "SIM MODEL", "GEOMETRY"),
    sim_cmd!("sim.beam_rotation", "Beam Rotation", "beam-rotation", "SIM MODEL", "GEOMETRY"),
    sim_cmd!("sim.shell_plate_thickness", "Shell Plate Thickness", "shell-plate-thickness", "SIM MODEL", "GEOMETRY"),
    sim_cmd!("sim.fluid_section_1d", "Fluid Section for 1D Flow", "fluid-section-for-1d-flow", "SIM MODEL", "GEOMETRY"),
    sim_cmd!("sim.plane_mpc", "Plane Multi-Point Constraint", "plane-multi-point-constraint", "SIM MODEL", "FEATURES"),
    sim_cmd!("sim.section_print_feature", "Section Print Feature", "section-print-feature", "SIM MODEL", "FEATURES"),
    sim_cmd!("sim.local_coordinate_system", "Local Coordinate System", "local-coordinate-system", "SIM MODEL", "FEATURES"),
    // Constraints & BCs
    sim_cmd!("sim.fixed_bc", "Fixed BC", "fixed-bc", "SIM CONSTRAINTS", "SUPPORT"),
    sim_cmd!("sim.displacement_bc", "Displacement BC", "displacement-bc", "SIM CONSTRAINTS", "SUPPORT"),
    sim_cmd!("sim.rigid_body_constraint", "Rigid Body Constraint", "rigid-body-constraint", "SIM CONSTRAINTS", "SUPPORT"),
    sim_cmd!("sim.contact_constraint", "Contact Constraint", "contact-constraint", "SIM CONSTRAINTS", "CONTACT"),
    sim_cmd!("sim.tie_constraint", "Tie Constraint", "tie-constraint", "SIM CONSTRAINTS", "CONTACT"),
    sim_cmd!("sim.spring_bc", "Spring BC", "spring-bc", "SIM CONSTRAINTS", "CONTACT"),
    sim_cmd!("sim.dynamic_initial_velocity", "Initial Velocity (Impact)", "force-load", "SIM CONSTRAINTS", "DYNAMIC"),
    sim_cmd!("sim.dynamic_rigid_wall", "Rigid Impact Wall", "fixed-bc", "SIM CONSTRAINTS", "DYNAMIC"),
    // Flow BCs
    sim_cmd!("sim.initial_flow_velocity", "Initial Flow Velocity Condition", "initial-flow-velocity-condition", "SIM FLOW BCS", "INITIAL"),
    sim_cmd!("sim.initial_pressure", "Initial Pressure Condition", "initial-pressure-condition", "SIM FLOW BCS", "INITIAL"),
    sim_cmd!("sim.flow_velocity_bc", "Flow Velocity Boundary Condition", "flow-velocity-boundary-condition", "SIM FLOW BCS", "BOUNDARY"),
    sim_cmd!("sim.flow_inlet_bc", "Flow Inlet BC", "flow-velocity-boundary-condition", "SIM FLOW BCS", "BOUNDARY"),
    sim_cmd!("sim.flow_outlet_bc", "Flow Outlet BC", "initial-pressure-condition", "SIM FLOW BCS", "BOUNDARY"),
    sim_cmd!("sim.flow_wall_bc", "Flow Wall BC", "fixed-bc", "SIM FLOW BCS", "BOUNDARY"),
    // Thermal BCs
    sim_cmd!("sim.initial_temperature", "Initial Temperature", "initial-temperature", "SIM THERMAL BCS", "INITIAL"),
    sim_cmd!("sim.temperature_bc", "Temperature Boundary Condition", "temperature-boundary-condition", "SIM THERMAL BCS", "BOUNDARY"),
    sim_cmd!("sim.heat_flux_load", "Heat Flux Load", "heat-flux-load", "SIM THERMAL BCS", "BOUNDARY"),
    sim_cmd!("sim.body_heat_source", "Body Heat Source", "body-heat-source", "SIM THERMAL BCS", "SOURCE"),
    // EM BCs
    sim_cmd!("sim.em_bc", "Electromagnetic Boundary Condition", "electromagnetic-boundary-condition", "SIM EM BCS", "FIELD"),
    sim_cmd!("sim.magnetization_bc", "Magnetization Boundary Condition", "magnetization-boundary-condition", "SIM EM BCS", "FIELD"),
    sim_cmd!("sim.current_density_bc", "Current Density Boundary Condition", "current-density-boundary-condition", "SIM EM BCS", "CURRENT"),
    sim_cmd!("sim.electric_charge_density", "Electric Charge Density", "electric-charge-density", "SIM EM BCS", "CURRENT"),
    // Constants
    sim_cmd!("sim.constant_vacuum_permittivity", "Constant Vacuum Permittivity", "constant-vacuum-permittivity", "SIM CONSTANTS", "OVERWRITE"),
    // Loads
    sim_cmd!("sim.force_load", "Force Load", "force-load", "SIM LOADS", "FORCE"),
    sim_cmd!("sim.pressure_load", "Pressure Load", "pressure-load", "SIM LOADS", "FORCE"),
    sim_cmd!("sim.centrifugal_load", "Centrifugal Load", "centrifugal-load", "SIM LOADS", "BODY"),
    sim_cmd!("sim.gravity_load", "Gravity Load", "gravity-load", "SIM LOADS", "BODY"),
    sim_cmd!("sim.dynamic_crash_event", "Crash / Impact Setup", "solver-opencourant", "SIM LOADS", "DYNAMIC"),
    sim_cmd!("sim.dynamic_explosion_load", "Explosion / Blast Wave", "pressure-load", "SIM LOADS", "DYNAMIC"),
    // Mesh
    sim_cmd!("sim.mesh_netgen", "Mesh From Shape by Netgen", "mesh-from-shape-by-netgen", "SIM MESH", "GENERATE"),
    sim_cmd!("sim.mesh_gmsh", "Mesh From Shape by Gmsh", "mesh-from-shape-by-gmsh", "SIM MESH", "GENERATE"),
    sim_cmd!("sim.mesh_refinement", "Mesh Refinement", "mesh-refinement", "SIM MESH", "CONTROL"),
    sim_cmd!("sim.mesh_group", "Mesh Group", "mesh-group", "SIM MESH", "CONTROL"),
    sim_cmd!("sim.gmsh_refinements", "GMSH Refinements", "gmsh-refinements", "SIM MESH", "CONTROL"),
    sim_cmd!("sim.refine_distance", "Distance-Based Refinement", "distance-based-refinement", "SIM MESH", "REFINE"),
    sim_cmd!("sim.refine_2d_boundary_layer", "2D Boundary Layer", "2d-boundary-layer", "SIM MESH", "REFINE"),
    sim_cmd!("sim.refine_shape", "Shape-Based Refinement", "shape-based-refinement", "SIM MESH", "REFINE"),
    sim_cmd!("sim.refine_manipulate", "Manipulate Refinement", "manipulate-refinement", "SIM MESH", "REFINE"),
    sim_cmd!("sim.refine_advanced", "Advanced Refinement Types", "advanced-refinement-types", "SIM MESH", "REFINE"),
    sim_cmd!("sim.refine_transfinite_curve", "Structured Transfinite Curve", "structured-transfinite-curve", "SIM MESH", "REFINE"),
    sim_cmd!("sim.refine_transfinite_surface", "Structured Transfinite Surface", "structured-transfinite-surface", "SIM MESH", "REFINE"),
    sim_cmd!("sim.refine_transfinite_volume", "Structured Transfinite Volume", "structured-transfinite-volume", "SIM MESH", "REFINE"),
    sim_cmd!("sim.erase_elements", "Erase Elements", "erase-elements", "SIM MESH", "EDIT"),
    sim_cmd!("sim.fem_mesh_to_mesh", "FEM Mesh to Mesh", "fem-mesh-to-mesh", "SIM MESH", "EDIT"),
    // Solve & Equations
    sim_cmd!("sim.elasticity_equation", "Elasticity Equation", "elasticity-equation", "SIM SOLVE", "EQUATIONS"),
    sim_cmd!("sim.deformation_equation", "Deformation Equation", "deformation-equation", "SIM SOLVE", "EQUATIONS"),
    sim_cmd!("sim.flow_equation", "Flow Equation", "flow-equation", "SIM SOLVE", "EQUATIONS"),
    sim_cmd!("sim.flux_equation", "Flux Equation", "flux-equation", "SIM SOLVE", "EQUATIONS"),
    sim_cmd!("sim.heat_equation", "Heat Equation", "heat-equation", "SIM SOLVE", "EQUATIONS"),
    sim_cmd!("sim.electrostatic_equation", "Electrostatic Equation", "electrostatic-equation", "SIM SOLVE", "EQUATIONS"),
    sim_cmd!("sim.electricforce_equation", "Electricforce Equation", "electricforce-equation", "SIM SOLVE", "EQUATIONS"),
    sim_cmd!("sim.magnetodynamic_equation", "Magnetodynamic Equation", "magnetodynamic-equation", "SIM SOLVE", "EQUATIONS"),
    sim_cmd!("sim.magnetodynamic_2d_equation", "Magnetodynamic 2D Equation", "magnetodynamic-2d-equation", "SIM SOLVE", "EQUATIONS"),
    sim_cmd!("sim.static_current_equation", "Static Current Equation", "static-current-equation", "SIM SOLVE", "EQUATIONS"),
    sim_cmd!("sim.solver_calculix", "Solver CalculiX", "solver-calculix", "SIM SOLVE", "SOLVERS"),
    sim_cmd!("sim.solver_mystran", "Solver Mystran", "solver-mystran", "SIM SOLVE", "SOLVERS"),
    sim_cmd!("sim.solver_z88", "Solver Z88", "solver-z88", "SIM SOLVE", "SOLVERS"),
    sim_cmd!("sim.solver_elmer", "Solver Elmer", "solver-elmer", "SIM SOLVE", "SOLVERS"),
    sim_cmd!("sim.solver_cfd", "CFD Solver", "solver-cfd", "SIM SOLVE", "SOLVERS"),
    sim_cmd!("sim.solver_su2", "Solver SU2", "solver-cfd", "SIM SOLVE", "SOLVERS"),
    sim_cmd!("sim.solver_opencourant", "Solver OpenCourant", "solver-opencourant", "SIM SOLVE", "SOLVERS"),
    sim_cmd!("sim.solver_job_control", "Solver Job Control", "solver-job-control", "SIM SOLVE", "RUN"),
    sim_cmd!("sim.run_solver", "Run Solver", "run-solver", "SIM SOLVE", "RUN"),
    // Results & Pipeline
    sim_cmd!("sim.purge_results", "Purge Results", "purge-results", "SIM RESULTS", "PIPELINE"),
    sim_cmd!("sim.show_result", "Show Result", "show-result", "SIM RESULTS", "PIPELINE"),
    sim_cmd!("sim.post_pipeline_from_result", "Post Pipeline From Result", "post-pipeline-from-result", "SIM RESULTS", "PIPELINE"),
    sim_cmd!("sim.pipeline_branch", "Pipeline Branch", "pipeline-branch", "SIM RESULTS", "PIPELINE"),
    sim_cmd!("sim.apply_changes_to_pipeline", "Apply Changes to Pipeline", "apply-changes-to-pipeline", "SIM PIPELINE", "MANAGE"),
    sim_cmd!("sim.warp_filter", "Warp Filter", "warp-filter", "SIM RESULTS", "FILTERS"),
    sim_cmd!("sim.scalar_clip_filter", "Scalar Clip Filter", "scalar-clip-filter", "SIM RESULTS", "FILTERS"),
    sim_cmd!("sim.region_clip_filter", "Region Clip Filter", "region-clip-filter", "SIM RESULTS", "FILTERS"),
    sim_cmd!("sim.contours_filter", "Contours Filter", "contours-filter", "SIM RESULTS", "FILTERS"),
    sim_cmd!("sim.stress_linearization_plot", "Stress Linearization Plot", "stress-linearization-plot", "SIM RESULTS", "FILTERS"),
    sim_cmd!("sim.data_at_point_clip_filter", "Data at Point Clip Filter", "data-at-point-clip-filter", "SIM RESULTS", "FILTERS"),
    sim_cmd!("sim.function_cut_filter", "Function Cut Filter", "function-cut-filter", "SIM RESULTS", "FILTERS"),
    sim_cmd!("sim.line_clip_filter", "Line Clip Filter", "line-clip-filter", "SIM RESULTS", "FILTERS"),
    sim_cmd!("sim.calculator_filter", "Calculator Filter", "calculator-filter", "SIM RESULTS", "FILTERS"),
    sim_cmd!("sim.glyph_filter", "Glyph Filter", "glyph-filter", "SIM RESULTS", "FILTERS"),
    sim_cmd!("sim.func_plane", "Plane", "plane", "SIM FILTERS", "FUNCTIONS"),
    sim_cmd!("sim.func_sphere", "Sphere", "sphere", "SIM FILTERS", "FUNCTIONS"),
    sim_cmd!("sim.func_cylinder", "Cylinder", "cylinder", "SIM FILTERS", "FUNCTIONS"),
    sim_cmd!("sim.func_box", "Box", "box", "SIM FILTERS", "FUNCTIONS"),
    // Visualize & Manage
    sim_cmd!("sim.create_lineplot", "Create Lineplot", "create-lineplot", "SIM VISUALIZE", "CHARTS"),
    sim_cmd!("sim.create_histogram", "Create Histogram", "create-histogram", "SIM VISUALIZE", "CHARTS"),
    sim_cmd!("sim.create_table", "Create Table", "create-table", "SIM VISUALIZE", "CHARTS"),
    sim_cmd!("sim.clipping_plane_on_face", "Clipping Plane on Face", "clipping-plane-on-face", "SIM MANAGE", "VIEW"),
    sim_cmd!("sim.remove_all_clipping_planes", "Remove All Clipping Planes", "remove-all-clipping-planes", "SIM MANAGE", "VIEW"),
    sim_cmd!("sim.clear_fem_mesh", "Clear FEM Mesh", "clear-fem-mesh", "SIM MANAGE", "MESH INFO"),
    sim_cmd!("sim.clear_mesh_groups", "Clear Mesh Groups", "clear-mesh-groups", "SIM MANAGE", "MESH INFO"),
    sim_cmd!("sim.display_mesh_info", "Display Mesh Info", "display-mesh-info", "SIM MANAGE", "MESH INFO"),
    sim_cmd!("sim.fem_examples", "FEM Examples", "fem-examples", "SIM MANAGE", "EXAMPLES"),
    sim_cmd!("sim.cfd_examples", "CFD Flow Examples", "solver-cfd", "SIM MANAGE", "EXAMPLES"),
    sim_cmd!("sim.opencourant_examples", "OpenCourant Crash/Blast Example", "solver-opencourant", "SIM MANAGE", "EXAMPLES"),
];
