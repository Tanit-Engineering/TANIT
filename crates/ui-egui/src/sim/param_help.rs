//! Centralized amateur-friendly parameter help catalog for all TANIT simulation and meshing panels.

pub fn get_param_help(engine: &str, key: &str) -> &'static str {
    match (engine, key) {
        // --- OpenCourant (Explicit Dynamics) ---
        ("opencourant", "event_kind") => {
            "Picks the type of crash or blast scenario so TANIT sets up gravity and impact physics automatically.\n\n• When to change: Use 'High Velocity Impact / Drop' for drops and crashes."
        }
        ("opencourant", "initial_velocity") => {
            "How fast your object is moving right before it hits the ground, in X, Y, and Z directions.\n\n• Rule of thumb: Negative Z means falling downward."
        }
        ("opencourant", "wall_friction") => {
            "How rough or grippy the ground is.\n\n• Rule of thumb: 0 = slippery ice, 0.3 = concrete/asphalt, 0.8 = rubber."
        }
        ("opencourant", "self_contact") => {
            "Stops parts of your model from passing through each other when it crushes or folds.\n\n• Rule of thumb: Turn off for quick test runs to save time."
        }
        ("opencourant", "duration") => {
            "How much real-world crash time to simulate (in milliseconds).\n\n• Rule of thumb: Most impacts finish bending in 10–25 ms."
        }
        ("opencourant", "cfl_factor") => {
            "Safety margin for the simulation speed (0.90 default).\n\n• Rule of thumb: Lower it to 0.70 if the solver crashes or explodes mid-run."
        }
        ("opencourant", "output_frames") => {
            "How many snapshots to save for your result animation.\n\n• Rule of thumb: More frames = smoother video, slightly larger file."
        }
        ("opencourant", "mass_scaling") => {
            "Speeds up slow simulations by slightly thickening tiny mesh triangles so they don't slow down the whole run."
        }
        ("opencourant", "target_min_dt") => {
            "The smallest time step allowed when Mass Scaling is on.\n\n• Rule of thumb: Higher = much faster solve, but keep added mass low so weight stays realistic."
        }
        ("opencourant", "erosion_strain") => {
            "Controls when stretched/crushed elements break and disappear (simulating tearing or snapping).\n\n• Rule of thumb: Lower = breaks easily, Higher = stretches like tough metal."
        }
        ("opencourant", "bulk_viscosity") => {
            "Adds tiny numerical damping to stop shockwaves from making the mesh jitter or blow up.\n\n• Rule of thumb: Leave at 1.00 / 1.20 default."
        }
        ("opencourant", "damping_ratio") => {
            "Slowly settles vibrations so the part stops ringing like a bell after impact.\n\n• Rule of thumb: Keep very small, like 0.01–0.05."
        }
        ("opencourant", "num_threads") => "How many CPU cores to use at once.\n\n• Rule of thumb: More cores = faster solve.",
        ("opencourant", "single_precision") => "Uses faster math to run ~2× quicker.\n\n• Rule of thumb: Recommended for almost all crash tests.",
        ("opencourant", "starter_only") => "Quickly checks your setup for errors without actually running the full simulation.",
        ("opencourant", "disable_error_trapping") => {
            "Prevents the solver from stopping early on minor warnings.\n\n• Rule of thumb: Only use if a run stops unnecessarily."
        }
        ("opencourant", "no_restart_files") => "Skips saving heavy backup files during the solve to save disk space and run faster.",
        ("opencourant", "wall_offset") => {
            "Moves the invisible ground floor up or down.\n\n• Rule of thumb: Place it just 1–2 mm below your part's lowest point."
        }
        ("opencourant", "wall_normal") => "Which direction the ground faces.\n\n• Rule of thumb: Z = 1.00 means a flat horizontal floor.",
        ("opencourant", "random_noise") => "Adds tiny surface imperfections so flat parts buckle naturally instead of staying artificially straight.",
        ("opencourant", "random_seed") => "Random number generator seed used when surface imperfections are added.",
        ("opencourant", "blast_model") => "Defines the mathematical model used to simulate shock waves and explosions.",
        ("opencourant", "tnt_charge") => "Equivalent mass of TNT explosive used to generate the blast wave pressure.",
        ("opencourant", "detonation_origin") => "Coordinates (X, Y, Z) in mm where the explosion or blast wave originates.",

        // --- Gmsh & Netgen (Meshers) ---
        ("gmsh" | "netgen", "max_element_size") => {
            "The largest triangle/tetrahedron size allowed.\n\n• Rule of thumb: Smaller = smoother curves and better accuracy, but slower to solve."
        }
        ("gmsh" | "netgen", "min_element_size") => {
            "The smallest element size allowed around tight corners and holes.\n\n• Rule of thumb: Too small makes crash simulations very slow."
        }
        ("gmsh" | "netgen", "element_order") => {
            "Element polynomial order.\n\n• Rule of thumb: 1st Order is fast and great for crash tests; 2nd Order bends smoothly and is much better for static stress."
        }
        ("gmsh" | "netgen", "mesh_grading") => "Controls how quickly small elements around holes grow into larger elements on flat areas.",
        ("gmsh" | "netgen", "optimize_mesh") => {
            "Smooths out stretched or squished triangles so the solver doesn't get math errors.\n\n• Rule of thumb: Always keep enabled."
        }
        ("gmsh", "algo_3d") => "Selects the 3D volume meshing algorithm (e.g. Delaunay, HXT, Frontal) for tetrahedra generation.",
        ("gmsh", "algo_2d") => "Selects the surface triangle generation algorithm (e.g. MeshAdapt, Frontal, Delaunay).",
        ("gmsh", "dimension") => "Specifies whether to generate 1D, 2D surface, or 3D volumetric mesh elements.",
        ("gmsh", "format") => "File format used when exporting or passing mesh data to external solver tools.",
        ("gmsh", "size_factor") => "Global multiplier scaling all target element sizes up or down.",
        ("gmsh", "curvature") => "Refines mesh automatically around tight radii and curved surfaces.",
        ("gmsh", "segments_per_edge") => "Minimum number of mesh segments forced along each CAD edge.",
        ("gmsh", "surface_opt_steps") => "Number of optimization passes run to improve surface triangle quality.",
        ("gmsh", "volume_opt_steps") => "Number of optimization passes run to improve 3D tetrahedral element quality.",
        ("gmsh", "quad_surface") => "Attempts to generate quadrilateral elements on surface boundaries instead of triangles.",
        ("gmsh", "hybrid_hex") => "Combines hexahedral elements in core regions with tetrahedra near boundaries.",
        ("gmsh", "uniform_refine") => "Subdivides all mesh elements uniformly across the entire model.",
        ("gmsh", "smoothing_steps") => "Number of nodal relocation sweeps performed to smooth out distorted elements.",
        ("gmsh", "partitions") => "Splits the mesh into multiple domains for parallel distributed solvers.",
        ("netgen", "first_step") => "Selects the initial meshing stage to execute during the Netgen pipeline.",
        ("netgen", "last_step") => "Selects the final meshing stage to execute during the Netgen pipeline.",
        ("netgen", "print_msg") => "Controls the verbosity level of log messages printed during meshing.",
        ("netgen", "separate_thread") => "Runs the meshing process on a background thread so the user interface remains responsive.",
        ("netgen", "second_order") => "Generates curved quadratic elements for higher simulation accuracy.",
        ("netgen", "quad_dominated") => "Attempts to produce quadrilateral elements on surfaces where possible.",

        // --- CalculiX, Mystran, Z88 (Structural FEA) ---
        ("calculix" | "mystran" | "z88", "analysis_type") => {
            "Type of structural analysis.\n\n• Rule of thumb: Static checks bending; Frequency finds vibration resonance; Buckling checks sudden collapse."
        }
        ("calculix" | "mystran" | "z88", "nonlinear_geometry") => {
            "Accounts for large bending where the shape changes noticeably.\n\n• Rule of thumb: Turn on if your part bends a lot."
        }
        ("calculix" | "mystran" | "z88", "max_iterations") => "How many tries the solver gets to find a balanced answer before giving up.",
        ("calculix" | "mystran" | "z88", "convergence_tolerance") => {
            "How exact the final math answer needs to be.\n\n• Rule of thumb: Leave at default unless a tough contact problem won't finish."
        }
        ("calculix" | "mystran" | "z88", "number_modes") => "How many vibration frequencies to calculate, starting from the lowest wobble first.",
        ("calculix" | "mystran" | "z88", "contact_stiffness") => {
            "Controls how hard two touching parts push back against each other so they don't overlap."
        }

        // --- OpenFOAM & SU2 (Fluid & CFD) ---
        ("openfoam" | "su2", "inlet_velocity") => "How fast air or liquid enters the tunnel (in m/s).",
        ("openfoam" | "su2", "flow_regime") => "Working fluid regime: Incompressible for low speed, Compressible for high speed or shock waves.",
        ("openfoam" | "su2", "turbulence_model") => {
            "Picks how swirling, chaotic air is estimated.\n\n• Rule of thumb: k-omega SST is the best all-around choice for wings, drones, and cars."
        }
        ("openfoam" | "su2", "mach_number") => {
            "Speed compared to the speed of sound.\n\n• Rule of thumb: < 0.3 = normal slow airflow; > 0.8 = near supersonic."
        }
        ("openfoam" | "su2", "angle_of_attack") => "Tilts the airflow up or down relative to your wing or drone without rotating the 3D model.",
        ("openfoam" | "su2", "max_iterations") => "How many calculation rounds to run until airflow settles into a steady pattern.",
        ("openfoam" | "su2", "time_step") => "Time increment between simulation snapshots.",
        ("openfoam" | "su2", "relaxation_factor") => {
            "Controls how aggressively the solver updates each step.\n\n• Rule of thumb: Lower them if the airflow calculation goes unstable."
        }
        ("openfoam" | "su2", "cfl_limit") => {
            "How far fluid can move in one step.\n\n• Rule of thumb: Keep below 1.0 for unsteady flow so the math stays stable."
        }
        ("openfoam" | "su2", "density") => "Mass per unit volume of the fluid (kg/m³).",
        ("openfoam" | "su2", "viscosity") => "Fluid resistance to flow or shear deformation (Pa·s).",

        // --- Elmer (Multiphysics) ---
        ("elmer", "transient") => {
            "Simulation time mode.\n\n• Rule of thumb: Steady State shows the final settled result; Transient shows changes second-by-second."
        }
        ("elmer", "coupled_physics") => {
            "Lets two effects talk to each other—such as electrical current heating up a wire, which then bends from thermal expansion."
        }
        ("elmer", "time_step_size") => "How much time passes in each snapshot of a Transient simulation.",
        ("elmer", "linear_tolerance") => "How closely linear matrix equations must converge during each solver iteration.",
        ("elmer", "nonlinear_tolerance") => "How closely the coupled physics must agree before moving to the next step.",

        // Fallback
        _ => "Parameter Help: Controls solver or meshing configuration. Leave at default unless specific behavior is required.",
    }
}
