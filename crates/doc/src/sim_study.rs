//! Dynamic simulation study schema and Browser tree builder.
//!
//! Replaces the legacy static `SIM1` mockup folders with a state-driven
//! [`SimulationStudy`] model supporting all six physics workspaces.

use serde::{Deserialize, Serialize};

use crate::project_model::{ProjectNodeKind, ProjectTreeNode};

/// Physics workspace for a [`SimulationStudy`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimWorkspace {
    #[default]
    StructuralFEM,
    CFD,
    Thermal,
    Electromagnetic,
    Multiphysics,
    PostProcessing,
}

impl SimWorkspace {
    /// Stable string key matching `ui-egui::workspace::SimWorkspace`.
    pub fn key(self) -> &'static str {
        match self {
            Self::StructuralFEM => "structural",
            Self::CFD => "cfd",
            Self::Thermal => "thermal",
            Self::Electromagnetic => "em",
            Self::Multiphysics => "multiphysics",
            Self::PostProcessing => "post",
        }
    }

    /// Parse a workspace key.
    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "structural" | "structural_fem" | "fem" => Some(Self::StructuralFEM),
            "cfd" | "fluid" => Some(Self::CFD),
            "thermal" => Some(Self::Thermal),
            "em" | "electromagnetic" => Some(Self::Electromagnetic),
            "multiphysics" | "coupled" => Some(Self::Multiphysics),
            "post" | "post_processing" => Some(Self::PostProcessing),
            _ => None,
        }
    }

    /// Human-readable workspace label.
    pub fn label(self) -> &'static str {
        match self {
            Self::StructuralFEM => "Structural (FEM)",
            Self::CFD => "CFD (Fluid)",
            Self::Thermal => "Thermal",
            Self::Electromagnetic => "EM (Electromagnetic)",
            Self::Multiphysics => "Multiphysics / Coupled",
            Self::PostProcessing => "Post / Results & Mesh Utilities",
        }
    }

    /// Default sub-type label for this workspace.
    pub fn default_sub_type(self) -> Option<&'static str> {
        match self {
            Self::StructuralFEM => Some(StructuralSubType::StaticStress.label()),
            Self::CFD => Some("Incompressible Flow"),
            Self::Thermal => Some("Steady Heat Transfer"),
            Self::Electromagnetic => Some("Electrostatic"),
            Self::Multiphysics => Some("Coupled"),
            Self::PostProcessing => None,
        }
    }
}

/// Structural FEM analysis sub-types.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructuralSubType {
    #[default]
    StaticStress,
    ModalFrequency,
    LinearBuckling,
    NonlinearStatic,
    ExplicitCrashImpact,
    ExplosionBlast,
    DynamicImpactDrop,
}

impl StructuralSubType {
    pub const ALL: [Self; 7] = [
        Self::StaticStress,
        Self::ModalFrequency,
        Self::LinearBuckling,
        Self::NonlinearStatic,
        Self::ExplicitCrashImpact,
        Self::ExplosionBlast,
        Self::DynamicImpactDrop,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::StaticStress => "Static",
            Self::ModalFrequency => "Modal Frequency",
            Self::LinearBuckling => "Linear Buckling",
            Self::NonlinearStatic => "Nonlinear Static",
            Self::ExplicitCrashImpact => "Explicit Crash / Impact",
            Self::ExplosionBlast => "Explosion / Blast",
            Self::DynamicImpactDrop => "Dynamic Drop / Transient",
        }
    }

    pub fn step_label(self) -> &'static str {
        match self {
            Self::StaticStress => "Step 1: Static",
            Self::ModalFrequency => "Step 1: Modal",
            Self::LinearBuckling => "Step 1: Buckling",
            Self::NonlinearStatic => "Step 1: Nonlinear Static",
            Self::ExplicitCrashImpact => "Step 1: Explicit Crash/Impact",
            Self::ExplosionBlast => "Step 1: Explosion/Blast",
            Self::DynamicImpactDrop => "Step 1: Dynamic Transient",
        }
    }
}

/// CFD flow regime selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CfdFlowRegime {
    #[default]
    SteadyIncompressible,
    TransientIncompressible,
    Compressible,
    ThermalConvection,
}

impl CfdFlowRegime {
    pub const ALL: [Self; 4] = [Self::SteadyIncompressible, Self::TransientIncompressible, Self::Compressible, Self::ThermalConvection];

    pub fn label(self) -> &'static str {
        match self {
            Self::SteadyIncompressible => "Steady Incompressible (SIMPLE)",
            Self::TransientIncompressible => "Transient Incompressible (PIMPLE)",
            Self::Compressible => "Compressible Flow",
            Self::ThermalConvection => "Thermal Buoyant Flow",
        }
    }

    pub fn openfoam_solver(self) -> &'static str {
        match self {
            Self::SteadyIncompressible => "simpleFoam",
            Self::TransientIncompressible => "pimpleFoam",
            Self::Compressible => "rhoCentralFoam",
            Self::ThermalConvection => "buoyantSimpleFoam",
        }
    }
}

/// Turbulence model for CFD studies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CfdTurbulenceModel {
    Laminar,
    #[default]
    KEpsilon,
    KOmegaSst,
    SpalartAllmaras,
    LesSmagorinsky,
}

impl CfdTurbulenceModel {
    pub const ALL: [Self; 5] = [Self::Laminar, Self::KEpsilon, Self::KOmegaSst, Self::SpalartAllmaras, Self::LesSmagorinsky];

    pub fn label(self) -> &'static str {
        match self {
            Self::Laminar => "Laminar",
            Self::KEpsilon => "k-ε (RANS)",
            Self::KOmegaSst => "k-ω SST (RANS)",
            Self::SpalartAllmaras => "Spalart-Allmaras",
            Self::LesSmagorinsky => "LES (Smagorinsky)",
        }
    }

    pub fn openfoam_name(self) -> &'static str {
        match self {
            Self::Laminar => "laminar",
            Self::KEpsilon => "kEpsilon",
            Self::KOmegaSst => "kOmegaSST",
            Self::SpalartAllmaras => "SpalartAllmaras",
            Self::LesSmagorinsky => "Smagorinsky",
        }
    }
}

/// Physical properties of the working fluid in a CFD study.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FluidMaterialProps {
    pub id: String,
    pub name: String,
    pub density_kg_m3: f64,
    pub dynamic_viscosity_pa_s: f64,
    pub specific_heat_j_kgk: f64,
    pub thermal_conductivity_w_mk: f64,
    pub reference_pressure_pa: f64,
    pub reference_temperature_k: f64,
}

impl Default for FluidMaterialProps {
    fn default() -> Self {
        Self {
            id: "fluid_air_20c".into(),
            name: "Air (20 °C, 1 atm)".into(),
            density_kg_m3: 1.204,
            dynamic_viscosity_pa_s: 1.825e-5,
            specific_heat_j_kgk: 1007.0,
            thermal_conductivity_w_mk: 0.0257,
            reference_pressure_pa: 101_325.0,
            reference_temperature_k: 293.15,
        }
    }
}

impl FluidMaterialProps {
    /// Kinematic viscosity ν = μ / ρ in m²/s.
    pub fn kinematic_viscosity(&self) -> f64 {
        self.dynamic_viscosity_pa_s / self.density_kg_m3.max(1e-9)
    }
}

/// Configuration for the dedicated CFD solver panel and study state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CfdStudySettings {
    #[serde(default)]
    pub flow_regime: CfdFlowRegime,
    #[serde(default)]
    pub turbulence_model: CfdTurbulenceModel,
    #[serde(default)]
    pub fluid: FluidMaterialProps,
    #[serde(default = "default_cfd_max_iter")]
    pub max_iterations: u32,
    #[serde(default = "default_cfd_end_time")]
    pub end_time_s: f64,
    #[serde(default = "default_cfd_dt")]
    pub time_step_s: f64,
    #[serde(default = "default_cfd_cfl")]
    pub cfl_limit: f64,
    #[serde(default = "default_cfd_tol")]
    pub convergence_tol: f64,
    #[serde(default = "default_cfd_relax_p")]
    pub relax_pressure: f64,
    #[serde(default = "default_cfd_relax_u")]
    pub relax_velocity: f64,
    #[serde(default = "default_cfd_gravity")]
    pub gravity: [f64; 3],
    #[serde(default = "default_cfd_ref_vel")]
    pub reference_velocity_ms: [f64; 3],
    #[serde(default)]
    pub compressibility_mach: f64,
}

fn default_cfd_max_iter() -> u32 {
    500
}
fn default_cfd_end_time() -> f64 {
    1.0
}
fn default_cfd_dt() -> f64 {
    0.005
}
fn default_cfd_cfl() -> f64 {
    0.8
}
fn default_cfd_tol() -> f64 {
    1.0e-5
}
fn default_cfd_relax_p() -> f64 {
    0.3
}
fn default_cfd_relax_u() -> f64 {
    0.7
}
fn default_cfd_gravity() -> [f64; 3] {
    [0.0, 0.0, -9.81]
}
fn default_cfd_ref_vel() -> [f64; 3] {
    [10.0, 0.0, 0.0]
}

impl Default for CfdStudySettings {
    fn default() -> Self {
        Self {
            flow_regime: CfdFlowRegime::default(),
            turbulence_model: CfdTurbulenceModel::default(),
            fluid: FluidMaterialProps::default(),
            max_iterations: default_cfd_max_iter(),
            end_time_s: default_cfd_end_time(),
            time_step_s: default_cfd_dt(),
            cfl_limit: default_cfd_cfl(),
            convergence_tol: default_cfd_tol(),
            relax_pressure: default_cfd_relax_p(),
            relax_velocity: default_cfd_relax_u(),
            gravity: default_cfd_gravity(),
            reference_velocity_ms: default_cfd_ref_vel(),
            compressibility_mach: 0.03,
        }
    }
}

/// Dynamic event category for the OpenCourant explicit solver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DynamicEventKind {
    #[default]
    CrashImpact,
    ProjectileImpact,
    ExplosionBlast,
    ShockBlastImpulse,
    CrushBuckling,
}

impl DynamicEventKind {
    pub const ALL: [Self; 5] = [Self::CrashImpact, Self::ProjectileImpact, Self::ExplosionBlast, Self::ShockBlastImpulse, Self::CrushBuckling];

    pub fn label(self) -> &'static str {
        match self {
            Self::CrashImpact => "Vehicle / Structural Crash",
            Self::ProjectileImpact => "High-Velocity Impact / Drop",
            Self::ExplosionBlast => "Explosion / Blast Wave",
            Self::ShockBlastImpulse => "Shock / Blast Impulse",
            Self::CrushBuckling => "Dynamic Crush / Buckling",
        }
    }
}

/// Explosion / blast loading formulation for OpenCourant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlastEquationModel {
    #[default]
    ConwepAirBlast,
    JwlDetonation,
    LoadCurvePulse,
}

impl BlastEquationModel {
    pub const ALL: [Self; 3] = [Self::ConwepAirBlast, Self::JwlDetonation, Self::LoadCurvePulse];

    pub fn label(self) -> &'static str {
        match self {
            Self::ConwepAirBlast => "CONWEP Air Blast (Kingery-Bulmash)",
            Self::JwlDetonation => "JWL Detonation EOS",
            Self::LoadCurvePulse => "Triangular / Half-Sine Pulse",
        }
    }
}

/// Configuration for the OpenCourant explicit dynamic FEA solver (crash, impact, explosion).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpenCourantSettings {
    #[serde(default)]
    pub event_kind: DynamicEventKind,
    #[serde(default)]
    pub blast_model: BlastEquationModel,
    #[serde(default = "default_oc_end_time_ms")]
    pub end_time_ms: f64,
    #[serde(default = "default_oc_cfl")]
    pub cfl_safety_factor: f64,
    #[serde(default = "default_oc_frames")]
    pub output_frames: u32,
    #[serde(default)]
    pub mass_scaling_enabled: bool,
    #[serde(default = "default_oc_min_dt_us")]
    pub min_time_step_us: f64,
    #[serde(default = "default_oc_bv_lin")]
    pub bulk_viscosity_linear: f64,
    #[serde(default = "default_oc_bv_quad")]
    pub bulk_viscosity_quadratic: f64,
    #[serde(default = "default_oc_erosion")]
    pub erosion_strain_limit: f64,
    #[serde(default = "default_oc_friction")]
    pub contact_friction: f64,
    #[serde(default = "default_true")]
    pub self_contact: bool,
    #[serde(default = "default_oc_init_vel")]
    pub initial_velocity_ms: [f64; 3],
    #[serde(default = "default_oc_blast_origin")]
    pub blast_origin_mm: [f32; 3],
    #[serde(default = "default_oc_tnt_kg")]
    pub blast_tnt_kg: f64,
    #[serde(default = "default_up_normal")]
    pub rigid_wall_normal: [f32; 3],
    #[serde(default)]
    pub rigid_wall_offset_mm: f64,
    #[serde(default = "default_oc_damping")]
    pub damping_ratio: f64,
    #[serde(default)]
    pub single_precision: bool,
    #[serde(default)]
    pub starter_only: bool,
    #[serde(default = "default_oc_threads")]
    pub num_threads: u32,
    #[serde(default = "default_oc_threads")]
    pub num_domains: u32,
    #[serde(default)]
    pub disable_error_trapping: bool,
    #[serde(default)]
    pub no_restart_files: bool,
    #[serde(default)]
    pub anim_to_vtk: bool,
    #[serde(default)]
    pub th_to_csv: bool,
    #[serde(default)]
    pub random_noise: f64,
    #[serde(default)]
    pub random_seed: f64,
}

fn default_oc_end_time_ms() -> f64 {
    20.0
}
fn default_oc_cfl() -> f64 {
    0.90
}
fn default_oc_frames() -> u32 {
    40
}
fn default_oc_min_dt_us() -> f64 {
    0.25
}
fn default_oc_bv_lin() -> f64 {
    0.06
}
fn default_oc_bv_quad() -> f64 {
    1.20
}
fn default_oc_erosion() -> f64 {
    0.45
}
fn default_oc_friction() -> f64 {
    0.25
}
fn default_true() -> bool {
    true
}
fn default_oc_init_vel() -> [f64; 3] {
    [0.0, 0.0, -15.0]
}
fn default_oc_blast_origin() -> [f32; 3] {
    [0.0, 0.0, 150.0]
}
fn default_oc_tnt_kg() -> f64 {
    2.5
}
fn default_oc_damping() -> f64 {
    0.02
}
fn default_oc_threads() -> u32 {
    1
}

impl Default for OpenCourantSettings {
    fn default() -> Self {
        Self {
            event_kind: DynamicEventKind::default(),
            blast_model: BlastEquationModel::default(),
            end_time_ms: default_oc_end_time_ms(),
            cfl_safety_factor: default_oc_cfl(),
            output_frames: default_oc_frames(),
            mass_scaling_enabled: false,
            min_time_step_us: default_oc_min_dt_us(),
            bulk_viscosity_linear: default_oc_bv_lin(),
            bulk_viscosity_quadratic: default_oc_bv_quad(),
            erosion_strain_limit: default_oc_erosion(),
            contact_friction: default_oc_friction(),
            self_contact: true,
            initial_velocity_ms: default_oc_init_vel(),
            blast_origin_mm: default_oc_blast_origin(),
            blast_tnt_kg: default_oc_tnt_kg(),
            rigid_wall_normal: default_up_normal(),
            rigid_wall_offset_mm: 0.0,
            damping_ratio: default_oc_damping(),
            single_precision: false,
            starter_only: false,
            num_threads: default_oc_threads(),
            num_domains: default_oc_threads(),
            disable_error_trapping: false,
            no_restart_files: false,
            anim_to_vtk: false,
            th_to_csv: false,
            random_noise: 0.0,
            random_seed: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeaStudySettings {
    #[serde(default)]
    pub nonlinear_geometry: bool,
    #[serde(default = "default_fea_max_iter")]
    pub max_iterations: u32,
    #[serde(default = "default_fea_tol")]
    pub convergence_tol: f64,
    #[serde(default = "default_fea_modes")]
    pub number_modes: u32,
    #[serde(default = "default_fea_contact_stiff")]
    pub contact_stiffness: f64,
}

fn default_fea_max_iter() -> u32 {
    100
}
fn default_fea_tol() -> f64 {
    1.0e-4
}
fn default_fea_modes() -> u32 {
    6
}
fn default_fea_contact_stiff() -> f64 {
    1.0e6
}

impl Default for FeaStudySettings {
    fn default() -> Self {
        Self {
            nonlinear_geometry: false,
            max_iterations: default_fea_max_iter(),
            convergence_tol: default_fea_tol(),
            number_modes: default_fea_modes(),
            contact_stiffness: default_fea_contact_stiff(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElmerStudySettings {
    #[serde(default)]
    pub transient: bool,
    #[serde(default)]
    pub coupled_physics: bool,
    #[serde(default = "default_elmer_dt")]
    pub time_step_s: f64,
    #[serde(default = "default_elmer_lin_tol")]
    pub linear_tol: f64,
    #[serde(default = "default_elmer_nonlin_tol")]
    pub nonlinear_tol: f64,
}

fn default_elmer_dt() -> f64 {
    0.1
}
fn default_elmer_lin_tol() -> f64 {
    1.0e-6
}
fn default_elmer_nonlin_tol() -> f64 {
    1.0e-5
}

impl Default for ElmerStudySettings {
    fn default() -> Self {
        Self {
            transient: false,
            coupled_physics: false,
            time_step_s: default_elmer_dt(),
            linear_tol: default_elmer_lin_tol(),
            nonlinear_tol: default_elmer_nonlin_tol(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Su2StudySettings {
    #[serde(default = "default_su2_mach")]
    pub mach_number: f64,
    #[serde(default)]
    pub angle_of_attack_deg: f64,
    #[serde(default = "default_su2_cfl")]
    pub cfl_limit: f64,
    #[serde(default = "default_su2_max_iter")]
    pub max_iterations: u32,
    #[serde(default = "default_su2_relax")]
    pub relaxation_factor: f64,
}

fn default_su2_mach() -> f64 {
    0.2
}
fn default_su2_cfl() -> f64 {
    1.0
}
fn default_su2_max_iter() -> u32 {
    500
}
fn default_su2_relax() -> f64 {
    0.5
}

impl Default for Su2StudySettings {
    fn default() -> Self {
        Self {
            mach_number: default_su2_mach(),
            angle_of_attack_deg: 0.0,
            cfl_limit: default_su2_cfl(),
            max_iterations: default_su2_max_iter(),
            relaxation_factor: default_su2_relax(),
        }
    }
}

/// Time-history or iterative convergence sample stored in [`SimResults`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TimeHistorySample {
    pub step_or_time: f64,
    pub label: String,
    pub peak_stress_mpa: f64,
    pub peak_disp_mm: f64,
    pub max_velocity_ms: f64,
    pub peak_pressure_kpa: f64,
    pub kinetic_energy_j: f64,
    pub internal_energy_j: f64,
    pub courant_dt_us: f64,
    pub residual: f64,
}

/// Lifecycle status of a [`SimulationStudy`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudyStatus {
    #[default]
    Draft,
    ReadyToMesh,
    Meshed,
    Solving,
    Solved,
    DirtyGeometry,
}

impl StudyStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::ReadyToMesh => "Ready to Mesh",
            Self::Meshed => "Meshed",
            Self::Solving => "Solving",
            Self::Solved => "Solved",
            Self::DirtyGeometry => "Out of Date",
        }
    }
}

/// Reference to a visible CAD body without duplicating its B-Rep geometry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CadBodyLink {
    pub body_id: String,
    pub body_name: String,
    #[serde(default)]
    pub material_id: Option<String>,
    #[serde(default)]
    pub is_dirty: bool,
    /// Optional world-space bounding box `[min_x, min_y, min_z, max_x, max_y, max_z]` for
    /// lightweight mesh wireframe generation and viewport overlays.
    #[serde(default)]
    pub bounds: Option<[f64; 6]>,
    /// Whether this body participates in meshing, constraints, and loads (`true` by default).
    #[serde(default = "default_true")]
    pub included: bool,
    /// Deterministic world-space geometry fingerprint used to detect actual CAD model changes.
    #[serde(default)]
    pub geometry_hash: u64,
}

/// Material assignment stored inside a study.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MaterialAssignment {
    pub id: String,
    pub name: String,
    /// Young's modulus in MPa (structural).
    #[serde(default = "default_youngs_modulus_mpa")]
    pub youngs_modulus_mpa: f64,
    /// Poisson's ratio.
    #[serde(default = "default_poissons_ratio")]
    pub poissons_ratio: f64,
    /// Density in kg/m³.
    #[serde(default = "default_density_kg_m3")]
    pub density_kg_m3: f64,
    /// Yield strength in MPa.
    #[serde(default)]
    pub yield_strength_mpa: f64,
    /// Thermal conductivity in W/m·K.
    #[serde(default)]
    pub thermal_conductivity_w_mk: f64,
    /// Thermal expansion coefficient in µm/m·K.
    #[serde(default)]
    pub expansion_coefficient_um_mk: f64,
    /// Reference temperature in K.
    #[serde(default = "default_ref_temp_k")]
    pub reference_temperature_k: f64,
    /// Specific heat capacity in J/kg·K.
    #[serde(default)]
    pub specific_heat_capacity_j_kgk: f64,
    /// Linked CAD body IDs using this material.
    #[serde(default)]
    pub target_body_ids: Vec<String>,
}

fn default_ref_temp_k() -> f64 {
    293.15
}

fn default_youngs_modulus_mpa() -> f64 {
    210_000.0
}

fn default_poissons_ratio() -> f64 {
    0.3
}

fn default_density_kg_m3() -> f64 {
    7_850.0
}

/// Beam/shell/1D fluid section definition (hidden in tree unless non-empty).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionDefinition {
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub thickness_mm: Option<f64>,
}

/// Local mesh refinement rule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalRefinement {
    pub target: String,
    pub size_mm: f64,
}

/// Generated finite element mesh metadata, topology, and wireframe overlay buffer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SimMesh {
    pub node_count: usize,
    pub element_count: usize,
    #[serde(default = "default_element_size")]
    pub element_size: f64,
    #[serde(default)]
    pub backend: String,
    /// 3D node coordinates `[x, y, z]` (0-based; solver writers emit 1-based IDs).
    #[serde(default)]
    pub nodes: Vec<[f64; 3]>,
    /// Linear tetrahedral element connectivity (0-based node indices `[n0, n1, n2, n3]`).
    #[serde(default)]
    pub tetrahedra: Vec<[usize; 4]>,
    /// Surface triangle connectivity (0-based node indices `[n0, n1, n2]`).
    #[serde(default)]
    pub surface_tris: Vec<[usize; 3]>,
    /// Wireframe edge segments `[x0, y0, z0, x1, y1, z1]` for viewport overlay rendering.
    #[serde(default)]
    pub wireframe_segments: Vec<[f32; 6]>,
    #[serde(default)]
    pub is_dirty: bool,
    /// Quadratic (10-node) tetrahedral element connectivity (0-based node indices `[n0..n9]`).
    #[serde(default)]
    pub tetrahedra_quadratic: Vec<[usize; 10]>,
    /// Quadratic (6-node) surface triangle connectivity (0-based node indices `[n0..n5]`).
    #[serde(default)]
    pub surface_tris_quadratic: Vec<[usize; 6]>,
}

fn default_element_size() -> f64 {
    5.0
}

/// Boundary condition kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintKind {
    #[default]
    Fixed,
    Pin,
    Roller,
    Displacement,
    RigidBody,
    Spring,
    FlowVelocity,
    FlowInlet,
    FlowOutlet,
    FlowWall,
    FlowSymmetry,
    Temperature,
    Electromagnetic,
    InitialVelocity,
    RigidWallImpact,
}

impl ConstraintKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fixed => "Fixed",
            Self::Pin => "Pin",
            Self::Roller => "Roller",
            Self::Displacement => "Displacement",
            Self::RigidBody => "Rigid Body",
            Self::Spring => "Spring",
            Self::FlowVelocity => "Flow Velocity BC",
            Self::FlowInlet => "Flow Inlet (Velocity)",
            Self::FlowOutlet => "Flow Outlet (Pressure)",
            Self::FlowWall => "Wall (No-Slip / Slip)",
            Self::FlowSymmetry => "Symmetry Plane",
            Self::Temperature => "Temperature BC",
            Self::Electromagnetic => "EM BC",
            Self::InitialVelocity => "Initial Velocity (Crash/Impact)",
            Self::RigidWallImpact => "Rigid Impact Wall",
        }
    }
}

/// Topology kind for a simulation geometry reference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimGeomKind {
    Vertex,
    Edge,
    #[default]
    Face,
    Body,
}

impl SimGeomKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Vertex => "Vertex",
            Self::Edge => "Edge",
            Self::Face => "Face",
            Self::Body => "Body",
        }
    }
}

/// Geometry reference (vertex, edge, face, or body) attached to a constraint or load,
/// with sampled world-space anchor points and outward normal for distributed 3D glyph rendering.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimGeomRef {
    pub kind: SimGeomKind,
    pub body_name: String,
    #[serde(default)]
    pub index: usize,
    pub label: String,
    #[serde(default)]
    pub point: [f32; 3],
    #[serde(default = "default_up_normal")]
    pub normal: [f32; 3],
    /// Distributed anchor points across the vertex/edge/face for multi-symbol rendering.
    #[serde(default)]
    pub samples: Vec<[f32; 3]>,
    /// Exact face triangles in world space for accurate mesh node matching in solver decks.
    #[serde(default)]
    pub support_tris: Vec<[[f32; 3]; 3]>,
    /// Exact edge polyline points in world space for accurate mesh node matching in solver decks.
    #[serde(default)]
    pub support_polyline: Vec<[f32; 3]>,
}

fn default_up_normal() -> [f32; 3] {
    [0.0, 0.0, 1.0]
}

/// Boundary condition assigned to one or more target vertices/edges/faces/bodies.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BoundaryCondition {
    pub id: String,
    pub name: String,
    pub kind: ConstraintKind,
    #[serde(default)]
    pub target_ref: Option<String>,
    /// Selected geometry references (vertices, edges, faces, bodies).
    #[serde(default)]
    pub refs: Vec<SimGeomRef>,
    /// Optional anchor point in world coordinates for viewport glyph rendering.
    #[serde(default)]
    pub glyph_pos: Option<[f32; 3]>,
    /// Optional outward normal direction for orienting constraint symbols.
    #[serde(default)]
    pub glyph_normal: Option<[f32; 3]>,
    /// Optional prescribed displacement `[dx, dy, dz]` in mm (for `Displacement`).
    #[serde(default)]
    pub displacement: Option<[f64; 3]>,
    /// Optional spring stiffness in N/mm (for `Spring`).
    #[serde(default)]
    pub stiffness: Option<f64>,
    /// Optional CFD velocity vector `[vx, vy, vz]` in m/s (for `FlowInlet` / `FlowVelocity`).
    #[serde(default)]
    pub flow_velocity: Option<[f64; 3]>,
    /// Optional CFD static pressure in Pa (for `FlowOutlet`).
    #[serde(default)]
    pub pressure_pa: Option<f64>,
    /// Optional turbulence intensity in % (for CFD `FlowInlet`).
    #[serde(default)]
    pub turbulence_intensity: Option<f64>,
    /// Optional slip wall flag (for CFD `FlowWall`).
    #[serde(default)]
    pub wall_slip: Option<bool>,
    /// Optional initial velocity `[vx, vy, vz]` in m/s (for OpenCourant `InitialVelocity`).
    #[serde(default)]
    pub initial_velocity: Option<[f64; 3]>,
}

/// Load condition kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadKind {
    #[default]
    Force,
    Pressure,
    Gravity,
    Centrifugal,
    HeatFlux,
    BodyHeatSource,
    CurrentDensity,
    ImpactImpulse,
    BlastWave,
    DynamicAcceleration,
}

impl LoadKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Force => "Force",
            Self::Pressure => "Pressure",
            Self::Gravity => "Gravity",
            Self::Centrifugal => "Centrifugal",
            Self::HeatFlux => "Heat Flux",
            Self::BodyHeatSource => "Body Heat Source",
            Self::CurrentDensity => "Current Density",
            Self::ImpactImpulse => "Impact / Impulse",
            Self::BlastWave => "Explosion / Blast Wave",
            Self::DynamicAcceleration => "Crash / Shock Pulse",
        }
    }
}

/// Load applied to one or more target vertices/edges/faces/bodies.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LoadCondition {
    pub id: String,
    pub name: String,
    pub kind: LoadKind,
    pub magnitude: f64,
    pub unit: String,
    #[serde(default)]
    pub target_ref: Option<String>,
    /// Selected geometry references (vertices, edges, faces, bodies).
    #[serde(default)]
    pub refs: Vec<SimGeomRef>,
    #[serde(default)]
    pub direction: [f32; 3],
    #[serde(default)]
    pub reversed: bool,
    #[serde(default)]
    pub glyph_pos: Option<[f32; 3]>,
    /// Optional dynamic pulse duration in ms (for OpenCourant impact/blast loads).
    #[serde(default)]
    pub duration_ms: Option<f64>,
    /// Optional detonation origin `[x, y, z]` in mm (for `BlastWave`).
    #[serde(default)]
    pub detonation_point: Option<[f32; 3]>,
    /// Optional equivalent TNT charge mass in kg (for `BlastWave`).
    #[serde(default)]
    pub tnt_mass_kg: Option<f64>,
}

/// Contact pair between two linked CAD bodies (shown when `cad_links.len() > 1` or non-empty).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContactPair {
    pub id: String,
    pub name: String,
    pub master_body_id: String,
    pub slave_body_id: String,
    pub contact_type: String,
}

/// Solver analysis step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnalysisStep {
    pub id: String,
    pub name: String,
    pub step_type: String,
}

/// Scalar nodal result field stored in [`SimResults`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResultField {
    pub name: String,
    pub unit: String,
    pub min_val: f64,
    pub max_val: f64,
    /// Optional normalized nodal values `[0.0..=1.0]` for vertex-color contour rendering.
    #[serde(default)]
    pub normalized_values: Vec<f32>,
    /// Raw un-normalized nodal values for histograms, readouts, and user-defined equations.
    #[serde(default)]
    pub values: Vec<f64>,
}

/// Single transient time-step frame for multi-frame dynamic results (e.g. OpenCourant explicit).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SimTransientFrame {
    pub time_ms: f64,
    pub fields: Vec<ResultField>,
    #[serde(default)]
    pub deformed_offsets: Vec<[f32; 3]>,
    #[serde(default)]
    pub velocity_vectors: Vec<[f32; 3]>,
}

/// Solved simulation results for a study.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SimResults {
    pub step_name: String,
    #[serde(default)]
    pub solver_name: String,
    pub fields: Vec<ResultField>,
    pub min_val: f64,
    pub max_val: f64,
    pub unit: String,
    /// Nodal displacement vectors `[ux, uy, uz]` in mm for warped mesh display & animation.
    #[serde(default)]
    pub deformed_offsets: Vec<[f32; 3]>,
    /// Nodal Cauchy stress tensors `[sxx, syy, szz, sxy, syz, szx]` in MPa for custom equations.
    #[serde(default)]
    pub stress_tensors: Vec<[f32; 6]>,
    /// Nodal velocity vectors `[vx, vy, vz]` in m/s (for CFD and OpenCourant explicit dynamics).
    #[serde(default)]
    pub velocity_vectors: Vec<[f32; 3]>,
    /// Transient time-history or iterative convergence samples.
    #[serde(default)]
    pub time_history: Vec<TimeHistorySample>,
    /// Multi-frame transient result time steps (e.g. OpenCourant explicit output frames A001..A040).
    #[serde(default)]
    pub frames: Vec<SimTransientFrame>,
    /// Solver input deck text (`.inp`, `.bdf`, OpenFOAM case, or OpenCourant `.rad`) for inspection.
    #[serde(default)]
    pub inp_text: String,
    /// Solver `.dat` report / console output text for inspection.
    #[serde(default)]
    pub dat_text: String,
    #[serde(default)]
    pub is_dirty: bool,
}

/// Complete state of a single simulation study (`SIM1`, `SIM2`, ...).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimulationStudy {
    pub id: String,
    pub name: String,
    pub workspace: SimWorkspace,
    #[serde(default)]
    pub sub_type: Option<String>,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub status: StudyStatus,
    #[serde(default)]
    pub cad_links: Vec<CadBodyLink>,
    #[serde(default)]
    pub materials: Vec<MaterialAssignment>,
    #[serde(default)]
    pub sections: Vec<SectionDefinition>,
    #[serde(default)]
    pub mesh_data: Option<SimMesh>,
    #[serde(default)]
    pub constraints: Vec<BoundaryCondition>,
    #[serde(default)]
    pub loads: Vec<LoadCondition>,
    #[serde(default)]
    pub contacts: Vec<ContactPair>,
    #[serde(default)]
    pub steps: Vec<AnalysisStep>,
    #[serde(default)]
    pub cfd_settings: CfdStudySettings,
    #[serde(default)]
    pub explicit_settings: OpenCourantSettings,
    #[serde(default)]
    pub fea_settings: FeaStudySettings,
    #[serde(default)]
    pub elmer_settings: ElmerStudySettings,
    #[serde(default)]
    pub su2_settings: Su2StudySettings,
    #[serde(default)]
    pub results: Option<SimResults>,
}

impl SimulationStudy {
    /// Instantiate a new study for `workspace` and optional `sub_type`, linking all provided CAD
    /// bodies with unassigned materials and initializing workspace-appropriate defaults.
    pub fn new_for_workspace(id: String, name: String, workspace: SimWorkspace, sub_type: Option<String>, cad_links: Vec<CadBodyLink>) -> Self {
        let resolved_sub_type = sub_type.or_else(|| workspace.default_sub_type().map(ToOwned::to_owned));
        let steps = match workspace {
            SimWorkspace::StructuralFEM => {
                let (step_name, step_type) = match resolved_sub_type.as_deref() {
                    Some("Modal Frequency") => (StructuralSubType::ModalFrequency.step_label(), "modal"),
                    Some("Linear Buckling") => (StructuralSubType::LinearBuckling.step_label(), "buckling"),
                    Some("Nonlinear Static") => (StructuralSubType::NonlinearStatic.step_label(), "nonlinear"),
                    Some("Explicit Crash / Impact") => (StructuralSubType::ExplicitCrashImpact.step_label(), "explicit_dynamic"),
                    Some("Explosion / Blast") => (StructuralSubType::ExplosionBlast.step_label(), "explicit_dynamic"),
                    Some("Dynamic Drop / Transient") => (StructuralSubType::DynamicImpactDrop.step_label(), "explicit_dynamic"),
                    _ => (StructuralSubType::StaticStress.step_label(), "static"),
                };
                vec![AnalysisStep { id: format!("{id}_step_1"), name: step_name.into(), step_type: step_type.into() }]
            }
            SimWorkspace::CFD => vec![AnalysisStep { id: format!("{id}_step_1"), name: "CFD Solver".into(), step_type: "cfd".into() }],
            SimWorkspace::Thermal => vec![AnalysisStep { id: format!("{id}_step_1"), name: "Solver".into(), step_type: "thermal".into() }],
            SimWorkspace::Electromagnetic => vec![AnalysisStep { id: format!("{id}_step_1"), name: "Solver".into(), step_type: "em".into() }],
            SimWorkspace::Multiphysics => vec![AnalysisStep { id: format!("{id}_step_1"), name: "Solver".into(), step_type: "coupled".into() }],
            SimWorkspace::PostProcessing => Vec::new(),
        };

        // Auto-populate a bonded contact placeholder when multiple CAD bodies are linked.
        let mut contacts = Vec::new();
        if cad_links.len() > 1
            && let (Some(first), Some(second)) = (cad_links.first(), cad_links.get(1))
        {
            contacts.push(ContactPair {
                id: format!("{id}_contact_1"),
                name: format!("Bonded: {} <-> {}", first.body_name, second.body_name),
                master_body_id: first.body_id.clone(),
                slave_body_id: second.body_id.clone(),
                contact_type: "Bonded".into(),
            });
        }

        Self {
            id,
            name,
            workspace,
            sub_type: resolved_sub_type,
            is_active: true,
            status: StudyStatus::Draft,
            cad_links,
            materials: Vec::new(),
            sections: Vec::new(),
            mesh_data: None,
            constraints: Vec::new(),
            loads: Vec::new(),
            contacts,
            steps,
            cfd_settings: CfdStudySettings::default(),
            explicit_settings: OpenCourantSettings::default(),
            fea_settings: FeaStudySettings::default(),
            elmer_settings: ElmerStudySettings::default(),
            su2_settings: Su2StudySettings::default(),
            results: None,
        }
    }

    /// Returns true if any included linked CAD body lacks a material assignment.
    pub fn has_unassigned_materials(&self) -> bool {
        self.cad_links.iter().any(|link| link.included && link.material_id.is_none())
    }

    /// Recompute `status` from the current study contents.
    pub fn refresh_status(&mut self) {
        let has_outputs = self.mesh_data.is_some() || self.results.is_some();
        let any_dirty_included = self.cad_links.iter().any(|l| l.included && l.is_dirty);
        if (has_outputs && any_dirty_included)
            || self.mesh_data.as_ref().is_some_and(|m| m.is_dirty)
            || self.results.as_ref().is_some_and(|r| r.is_dirty)
        {
            self.status = StudyStatus::DirtyGeometry;
        } else if self.results.is_some() {
            self.status = StudyStatus::Solved;
        } else if self.mesh_data.is_some() {
            self.status = StudyStatus::Meshed;
        } else if !self.materials.is_empty() && !self.cad_links.is_empty() {
            self.status = StudyStatus::ReadyToMesh;
        } else {
            self.status = StudyStatus::Draft;
        }
    }

    /// Assign a material to all currently included CAD bodies in this study.
    pub fn assign_material(&mut self, mat: MaterialAssignment) {
        let mat_id = mat.id.clone();
        for link in &mut self.cad_links {
            if link.included {
                link.material_id = Some(mat_id.clone());
            }
        }
        if !self.materials.iter().any(|m| m.id == mat_id) {
            self.materials.push(mat);
        }
        self.refresh_status();
    }

    /// Mark mesh and results out of date after an included linked CAD body is modified, while
    /// preserving materials, constraints, and loads intact. Studies without a mesh or results
    /// remain clean instead of spuriously flagging Out of Date before meshing.
    pub fn invalidate_for_cad_change(&mut self, changed_body_ids: &[String]) {
        let has_outputs = self.mesh_data.is_some() || self.results.is_some();
        if !has_outputs {
            self.refresh_status();
            return;
        }
        let affects_study = changed_body_ids.is_empty()
            || self.cad_links.is_empty()
            || self.cad_links.iter().any(|l| l.included && (changed_body_ids.contains(&l.body_id) || changed_body_ids.contains(&l.body_name)));
        if !affects_study {
            return;
        }
        for link in &mut self.cad_links {
            if link.included
                && (changed_body_ids.is_empty() || changed_body_ids.contains(&link.body_id) || changed_body_ids.contains(&link.body_name))
            {
                link.is_dirty = true;
            }
        }
        if let Some(mesh) = &mut self.mesh_data {
            mesh.is_dirty = true;
        }
        if let Some(results) = &mut self.results {
            results.is_dirty = true;
        }
        self.status = StudyStatus::DirtyGeometry;
    }

    /// Build the workspace-specific Browser tree child nodes under this study node.
    pub fn build_tree_children(&self, doc_id: &str, depth: usize) -> Vec<ProjectTreeNode> {
        let make_folder = |key: &str,
                           label: &str,
                           icon: &'static str,
                           count: Option<usize>,
                           children: Vec<ProjectTreeNode>,
                           badge: Option<String>,
                           locked: bool,
                           dirty: bool| {
            ProjectTreeNode {
                key: format!("proj:doc:{doc_id}:study:{}:folder:{key}", self.id),
                label: label.to_string(),
                icon,
                depth,
                count,
                kind: ProjectNodeKind::SimFolder {
                    doc_id: doc_id.to_string(),
                    study_id: self.id.clone(),
                    folder_key: key.to_string(),
                    badge,
                    locked,
                    dirty,
                },
                children,
            }
        };
        let make_item = |folder_key: &str, idx: usize, label: String, icon: &'static str, badge: Option<String>| ProjectTreeNode {
            key: format!("proj:doc:{doc_id}:study:{}:folder:{folder_key}:item:{idx}", self.id),
            label: label.clone(),
            icon,
            depth: depth + 1,
            count: None,
            kind: ProjectNodeKind::SimItem {
                doc_id: doc_id.to_string(),
                study_id: self.id.clone(),
                folder_key: folder_key.to_string(),
                item_name: label,
                badge,
            },
            children: Vec::new(),
        };

        let geom_children = self
            .cad_links
            .iter()
            .enumerate()
            .map(|(i, link)| {
                let badge = if !link.included {
                    Some("Excluded".to_string())
                } else if link.is_dirty {
                    Some("Out of Date".to_string())
                } else if link.material_id.is_none() {
                    Some("Unassigned".to_string())
                } else {
                    None
                };
                make_item("geometry", i, link.body_name.clone(), "body", badge)
            })
            .collect::<Vec<_>>();

        let mat_children =
            self.materials.iter().enumerate().map(|(i, mat)| make_item("materials", i, mat.name.clone(), "solid-material", None)).collect::<Vec<_>>();

        let (mesh_badge, mesh_dirty) = match &self.mesh_data {
            Some(m) if m.is_dirty => (Some(format!("Out of Date ({} nodes, {} elements)", m.node_count, m.element_count)), true),
            Some(m) => (Some(format!("Meshed ({} nodes, {} elements)", m.node_count, m.element_count)), false),
            None => (Some("Not Generated".to_string()), false),
        };

        let (results_children, results_badge, results_locked, results_dirty) = match &self.results {
            Some(res) => {
                let solver_tag = if res.solver_name.is_empty() { "SIM" } else { res.solver_name.as_str() };
                let prefix = match solver_tag {
                    "CalculiX" => "CCX",
                    "Elmer" => "Elmer",
                    "Mystran" => "Mystran",
                    "Z88" => "Z88",
                    "OpenCourant" => "OpenCourant",
                    "CFD" | "OpenFOAM" => "CFD",
                    _ => "SIM",
                };
                let dirty_badge = res.is_dirty.then(|| "Out of Date".to_string());

                let field_items: Vec<ProjectTreeNode> = res
                    .fields
                    .iter()
                    .enumerate()
                    .map(|(i, field)| {
                        let label = format!("{} ({:.2}–{:.2} {})", field.name, field.min_val, field.max_val, field.unit);
                        ProjectTreeNode {
                            key: format!("proj:doc:{doc_id}:study:{}:folder:results:item:{i}", self.id),
                            label,
                            icon: "show-result",
                            depth: depth + 2,
                            count: None,
                            kind: ProjectNodeKind::SimItem {
                                doc_id: doc_id.to_string(),
                                study_id: self.id.clone(),
                                folder_key: "results".to_string(),
                                item_name: field.name.clone(),
                                badge: dirty_badge.clone(),
                            },
                            children: Vec::new(),
                        }
                    })
                    .collect();

                let mut ccx_children = vec![ProjectTreeNode {
                    key: format!("proj:doc:{doc_id}:study:{}:folder:results:mesh", self.id),
                    label: format!("{prefix}_Results_Mesh"),
                    icon: "mesh-gmsh",
                    depth: depth + 2,
                    count: None,
                    kind: ProjectNodeKind::SimItem {
                        doc_id: doc_id.to_string(),
                        study_id: self.id.clone(),
                        folder_key: "results".to_string(),
                        item_name: "__result_mesh__".to_string(),
                        badge: None,
                    },
                    children: Vec::new(),
                }];
                ccx_children.extend(field_items);

                let items = vec![
                    ProjectTreeNode {
                        key: format!("proj:doc:{doc_id}:study:{}:folder:results:pipeline", self.id),
                        label: format!("Pipeline_{prefix}_Results"),
                        icon: "post-pipeline-from-result",
                        depth: depth + 1,
                        count: None,
                        kind: ProjectNodeKind::SimItem {
                            doc_id: doc_id.to_string(),
                            study_id: self.id.clone(),
                            folder_key: "results".to_string(),
                            item_name: "__pipeline__".to_string(),
                            badge: dirty_badge.clone(),
                        },
                        children: vec![ProjectTreeNode {
                            key: format!("proj:doc:{doc_id}:study:{}:folder:results:warp", self.id),
                            label: "WarpVector".to_string(),
                            icon: "warp-filter",
                            depth: depth + 2,
                            count: None,
                            kind: ProjectNodeKind::SimItem {
                                doc_id: doc_id.to_string(),
                                study_id: self.id.clone(),
                                folder_key: "results".to_string(),
                                item_name: "__warp__".to_string(),
                                badge: None,
                            },
                            children: Vec::new(),
                        }],
                    },
                    ProjectTreeNode {
                        key: format!("proj:doc:{doc_id}:study:{}:folder:results:ccx_results", self.id),
                        label: format!("{prefix}_Results"),
                        icon: "show-result",
                        depth: depth + 1,
                        count: Some(res.fields.len()),
                        kind: ProjectNodeKind::SimItem {
                            doc_id: doc_id.to_string(),
                            study_id: self.id.clone(),
                            folder_key: "results".to_string(),
                            item_name: "__show_result__".to_string(),
                            badge: dirty_badge.clone(),
                        },
                        children: ccx_children,
                    },
                    ProjectTreeNode {
                        key: format!("proj:doc:{doc_id}:study:{}:folder:results:dat_file", self.id),
                        label: format!("{}_dat_file", prefix.to_ascii_lowercase()),
                        icon: "display-mesh-info",
                        depth: depth + 1,
                        count: None,
                        kind: ProjectNodeKind::SimItem {
                            doc_id: doc_id.to_string(),
                            study_id: self.id.clone(),
                            folder_key: "results".to_string(),
                            item_name: "__dat_file__".to_string(),
                            badge: None,
                        },
                        children: Vec::new(),
                    },
                ];
                let badge = if res.is_dirty { Some("Out of Date".into()) } else { Some("Solved".into()) };
                (items, badge, false, res.is_dirty)
            }
            None => (Vec::new(), Some("Locked".into()), true, false),
        };

        let constraint_children = self
            .constraints
            .iter()
            .enumerate()
            .map(|(i, bc)| {
                let mut node = make_item("constraints", i, bc.name.clone(), "fixed-bc", None);
                if let ProjectNodeKind::SimItem { item_name, .. } = &mut node.kind {
                    *item_name = bc.id.clone();
                }
                node
            })
            .collect::<Vec<_>>();

        let load_children = self
            .loads
            .iter()
            .enumerate()
            .map(|(i, load)| {
                let label = format!("{} ({:.1} {})", load.name, load.magnitude, load.unit);
                let mut node = make_item("loads", i, label, "force-load", None);
                if let ProjectNodeKind::SimItem { item_name, .. } = &mut node.kind {
                    *item_name = load.id.clone();
                }
                node
            })
            .collect::<Vec<_>>();

        let step_label = self.steps.first().map(|s| s.name.as_str()).unwrap_or("Solver");

        match self.workspace {
            SimWorkspace::StructuralFEM => {
                let mut nodes = vec![
                    make_folder(
                        "geometry",
                        "Geometry",
                        "folder",
                        (!geom_children.is_empty()).then_some(geom_children.len()),
                        geom_children,
                        None,
                        false,
                        false,
                    ),
                    make_folder(
                        "materials",
                        "Materials",
                        "folder",
                        (!mat_children.is_empty()).then_some(mat_children.len()),
                        mat_children,
                        None,
                        false,
                        false,
                    ),
                ];
                if !self.sections.is_empty() {
                    let sec_children =
                        self.sections.iter().enumerate().map(|(i, s)| make_item("sections", i, s.name.clone(), "folder", None)).collect::<Vec<_>>();
                    nodes.push(make_folder("sections", "Sections / Shells", "folder", Some(sec_children.len()), sec_children, None, false, false));
                }
                nodes.push(make_folder("mesh", "Mesh", "folder", None, Vec::new(), mesh_badge, false, mesh_dirty));
                nodes.push(make_folder(
                    "constraints",
                    "Constraints",
                    "folder",
                    (!constraint_children.is_empty()).then_some(constraint_children.len()),
                    constraint_children,
                    None,
                    false,
                    false,
                ));
                nodes.push(make_folder(
                    "loads",
                    "Loads",
                    "folder",
                    (!load_children.is_empty()).then_some(load_children.len()),
                    load_children,
                    None,
                    false,
                    false,
                ));
                if self.cad_links.len() > 1 || !self.contacts.is_empty() {
                    let contact_children = self
                        .contacts
                        .iter()
                        .enumerate()
                        .map(|(i, c)| make_item("contacts", i, c.name.clone(), "contact-constraint", None))
                        .collect::<Vec<_>>();
                    nodes.push(make_folder(
                        "contacts",
                        "Contacts",
                        "folder",
                        (!contact_children.is_empty()).then_some(contact_children.len()),
                        contact_children,
                        None,
                        false,
                        false,
                    ));
                }
                nodes.push(make_folder("steps", step_label, "folder", None, Vec::new(), None, false, false));
                nodes.push(make_folder(
                    "results",
                    "Results",
                    "folder",
                    (!results_children.is_empty()).then_some(results_children.len()),
                    results_children,
                    results_badge,
                    results_locked,
                    results_dirty,
                ));
                nodes
            }
            SimWorkspace::CFD => {
                let cfd_badge = Some(format!("{} · {}", self.cfd_settings.flow_regime.openfoam_solver(), self.cfd_settings.turbulence_model.label()));
                vec![
                    make_folder(
                        "fluid_domain",
                        "Fluid Domain",
                        "folder",
                        (!geom_children.is_empty()).then_some(geom_children.len()),
                        geom_children,
                        None,
                        false,
                        false,
                    ),
                    make_folder(
                        "materials",
                        "Fluid Properties",
                        "folder",
                        (!mat_children.is_empty()).then_some(mat_children.len()),
                        mat_children,
                        None,
                        false,
                        false,
                    ),
                    make_folder("mesh", "Mesh", "folder", None, Vec::new(), mesh_badge, false, mesh_dirty),
                    make_folder(
                        "constraints",
                        "Flow BCs",
                        "folder",
                        (!constraint_children.is_empty()).then_some(constraint_children.len()),
                        constraint_children,
                        None,
                        false,
                        false,
                    ),
                    make_folder("steps", "Solver", "folder", None, Vec::new(), cfd_badge, false, false),
                    make_folder(
                        "results",
                        "Results",
                        "folder",
                        (!results_children.is_empty()).then_some(results_children.len()),
                        results_children,
                        results_badge,
                        results_locked,
                        results_dirty,
                    ),
                ]
            }
            SimWorkspace::Thermal => vec![
                make_folder(
                    "geometry",
                    "Geometry",
                    "folder",
                    (!geom_children.is_empty()).then_some(geom_children.len()),
                    geom_children,
                    None,
                    false,
                    false,
                ),
                make_folder(
                    "materials",
                    "Thermal Materials",
                    "folder",
                    (!mat_children.is_empty()).then_some(mat_children.len()),
                    mat_children,
                    None,
                    false,
                    false,
                ),
                make_folder("mesh", "Mesh", "folder", None, Vec::new(), mesh_badge, false, mesh_dirty),
                make_folder(
                    "constraints",
                    "Thermal BCs",
                    "folder",
                    (!constraint_children.is_empty()).then_some(constraint_children.len()),
                    constraint_children,
                    None,
                    false,
                    false,
                ),
                make_folder("steps", "Solver", "folder", None, Vec::new(), None, false, false),
                make_folder(
                    "results",
                    "Results",
                    "folder",
                    (!results_children.is_empty()).then_some(results_children.len()),
                    results_children,
                    results_badge,
                    results_locked,
                    results_dirty,
                ),
            ],
            SimWorkspace::Electromagnetic => vec![
                make_folder(
                    "geometry",
                    "Geometry",
                    "folder",
                    (!geom_children.is_empty()).then_some(geom_children.len()),
                    geom_children,
                    None,
                    false,
                    false,
                ),
                make_folder(
                    "materials",
                    "Constants / Materials",
                    "folder",
                    (!mat_children.is_empty()).then_some(mat_children.len()),
                    mat_children,
                    None,
                    false,
                    false,
                ),
                make_folder("mesh", "Mesh", "folder", None, Vec::new(), mesh_badge, false, mesh_dirty),
                make_folder(
                    "constraints",
                    "EM BCs",
                    "folder",
                    (!constraint_children.is_empty()).then_some(constraint_children.len()),
                    constraint_children,
                    None,
                    false,
                    false,
                ),
                make_folder("steps", "Solver", "folder", None, Vec::new(), None, false, false),
                make_folder(
                    "results",
                    "Results",
                    "folder",
                    (!results_children.is_empty()).then_some(results_children.len()),
                    results_children,
                    results_badge,
                    results_locked,
                    results_dirty,
                ),
            ],
            SimWorkspace::Multiphysics => vec![
                make_folder(
                    "geometry",
                    "Geometry",
                    "folder",
                    (!geom_children.is_empty()).then_some(geom_children.len()),
                    geom_children,
                    None,
                    false,
                    false,
                ),
                make_folder("equations", "Equations", "folder", None, Vec::new(), None, false, false),
                make_folder("steps", "Solvers", "folder", None, Vec::new(), None, false, false),
                make_folder("mesh", "Mesh", "folder", None, Vec::new(), mesh_badge, false, mesh_dirty),
                make_folder(
                    "results",
                    "Results",
                    "folder",
                    (!results_children.is_empty()).then_some(results_children.len()),
                    results_children,
                    results_badge,
                    results_locked,
                    results_dirty,
                ),
            ],
            SimWorkspace::PostProcessing => vec![make_folder(
                "results",
                "Results",
                "folder",
                (!results_children.is_empty()).then_some(results_children.len()),
                results_children,
                results_badge,
                results_locked,
                results_dirty,
            )],
        }
    }
}
