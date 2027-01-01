//! Embedded TANIT SIM engineering material library loaded from `tanit_sim_materials.json`.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use tanit_engine::doc::sim_study::{FluidMaterialProps, MaterialAssignment};

const MATERIALS_JSON: &str = include_str!("tanit_sim_materials.json");

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MechanicalProps {
    pub youngs_modulus_gpa: f64,
    pub poissons_ratio: f64,
    #[serde(default)]
    pub shear_modulus_gpa: f64,
    #[serde(default)]
    pub yield_strength_mpa: f64,
    #[serde(default)]
    pub ultimate_tensile_strength_mpa: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ThermalProps {
    pub thermal_conductivity_w_mk: f64,
    pub expansion_coefficient_um_mk: f64,
    pub reference_temperature_k: f64,
    pub specific_heat_capacity_j_kgk: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ElectromagneticProps {
    pub relative_permittivity: f64,
    pub electrical_conductivity_s_m: f64,
    #[serde(default = "default_one")]
    pub relative_permeability: f64,
}

fn default_one() -> f64 {
    1.0
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct JohnsonCookProps {
    pub a_mpa: f64,
    pub b_mpa: f64,
    pub n: f64,
    pub c: f64,
    pub m: f64,
    pub melting_temperature_k: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SimMaterialEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub density_kg_m3: f64,
    pub mechanical: MechanicalProps,
    pub thermal: ThermalProps,
    #[serde(default)]
    pub electromagnetic: Option<ElectromagneticProps>,
    #[serde(default)]
    pub johnson_cook: Option<JohnsonCookProps>,
}

impl SimMaterialEntry {
    /// Convert this catalog entry into a [`MaterialAssignment`] for the active study.
    pub fn to_assignment(&self, target_body_ids: Vec<String>) -> MaterialAssignment {
        MaterialAssignment {
            id: self.id.clone(),
            name: self.name.clone(),
            youngs_modulus_mpa: self.mechanical.youngs_modulus_gpa * 1000.0,
            poissons_ratio: self.mechanical.poissons_ratio,
            density_kg_m3: self.density_kg_m3,
            yield_strength_mpa: self.mechanical.yield_strength_mpa,
            thermal_conductivity_w_mk: self.thermal.thermal_conductivity_w_mk,
            expansion_coefficient_um_mk: self.thermal.expansion_coefficient_um_mk,
            reference_temperature_k: self.thermal.reference_temperature_k,
            specific_heat_capacity_j_kgk: self.thermal.specific_heat_capacity_j_kgk,
            target_body_ids,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
struct MaterialLibraryFile {
    materials: Vec<SimMaterialEntry>,
}

/// Return the embedded engineering material catalog (parsed once per process).
pub fn catalog() -> &'static [SimMaterialEntry] {
    static LIB: OnceLock<Vec<SimMaterialEntry>> = OnceLock::new();
    LIB.get_or_init(|| serde_json::from_str::<MaterialLibraryFile>(MATERIALS_JSON).map(|f| f.materials).unwrap_or_default())
}

/// Return distinct sorted material categories in catalog order.
pub fn categories() -> Vec<&'static str> {
    let mut cats = Vec::new();
    for m in catalog() {
        if !cats.contains(&m.category.as_str()) {
            cats.push(m.category.as_str());
        }
    }
    cats
}

/// Fuzzy-match a CAD material name (from `doc.materials`) to the closest entry in the SIM library.
pub fn match_cad_material(cad_name: &str) -> Option<&'static SimMaterialEntry> {
    let q = cad_name.trim().to_ascii_lowercase();
    if q.is_empty() {
        return None;
    }
    catalog()
        .iter()
        .find(|m| m.name.to_ascii_lowercase() == q || m.id.to_ascii_lowercase() == q)
        .or_else(|| catalog().iter().find(|m| m.name.to_ascii_lowercase().contains(&q) || q.contains(&m.name.to_ascii_lowercase())))
        .or_else(|| {
            // Common CAD shorthand matching (e.g. "Steel", "Aluminum", "Brass", "Copper", "Titanium").
            for token in q.split(|c: char| !c.is_alphanumeric()).filter(|t| t.len() >= 3) {
                if let Some(found) = catalog().iter().find(|m| m.name.to_ascii_lowercase().contains(token)) {
                    return Some(found);
                }
            }
            None
        })
}

/// Embedded engineering fluid catalog for CFD studies (Air, Water, Oils, Gases, Coolants).
pub fn fluid_catalog() -> &'static [FluidMaterialProps] {
    static FLUIDS: OnceLock<Vec<FluidMaterialProps>> = OnceLock::new();
    FLUIDS.get_or_init(|| {
        vec![
            FluidMaterialProps {
                id: "fluid_air_20c".into(),
                name: "Air (20 °C, 1 atm)".into(),
                density_kg_m3: 1.204,
                dynamic_viscosity_pa_s: 1.825e-5,
                specific_heat_j_kgk: 1007.0,
                thermal_conductivity_w_mk: 0.0257,
                reference_pressure_pa: 101_325.0,
                reference_temperature_k: 293.15,
            },
            FluidMaterialProps {
                id: "fluid_water_20c".into(),
                name: "Water (Liquid, 20 °C)".into(),
                density_kg_m3: 998.2,
                dynamic_viscosity_pa_s: 1.002e-3,
                specific_heat_j_kgk: 4182.0,
                thermal_conductivity_w_mk: 0.598,
                reference_pressure_pa: 101_325.0,
                reference_temperature_k: 293.15,
            },
            FluidMaterialProps {
                id: "fluid_oil_sae30".into(),
                name: "Engine Oil (SAE 30, 40 °C)".into(),
                density_kg_m3: 876.0,
                dynamic_viscosity_pa_s: 0.10,
                specific_heat_j_kgk: 1960.0,
                thermal_conductivity_w_mk: 0.145,
                reference_pressure_pa: 101_325.0,
                reference_temperature_k: 313.15,
            },
            FluidMaterialProps {
                id: "fluid_glycol_50".into(),
                name: "Ethylene Glycol / Water (50/50)".into(),
                density_kg_m3: 1068.0,
                dynamic_viscosity_pa_s: 3.20e-3,
                specific_heat_j_kgk: 3300.0,
                thermal_conductivity_w_mk: 0.40,
                reference_pressure_pa: 101_325.0,
                reference_temperature_k: 293.15,
            },
            FluidMaterialProps {
                id: "fluid_nitrogen".into(),
                name: "Nitrogen (N2, 20 °C)".into(),
                density_kg_m3: 1.165,
                dynamic_viscosity_pa_s: 1.76e-5,
                specific_heat_j_kgk: 1040.0,
                thermal_conductivity_w_mk: 0.0258,
                reference_pressure_pa: 101_325.0,
                reference_temperature_k: 293.15,
            },
            FluidMaterialProps {
                id: "fluid_co2".into(),
                name: "Carbon Dioxide (CO2, 20 °C)".into(),
                density_kg_m3: 1.842,
                dynamic_viscosity_pa_s: 1.47e-5,
                specific_heat_j_kgk: 846.0,
                thermal_conductivity_w_mk: 0.0162,
                reference_pressure_pa: 101_325.0,
                reference_temperature_k: 293.15,
            },
            FluidMaterialProps {
                id: "fluid_jeta".into(),
                name: "Jet-A / Kerosene Fuel".into(),
                density_kg_m3: 804.0,
                dynamic_viscosity_pa_s: 1.64e-3,
                specific_heat_j_kgk: 2010.0,
                thermal_conductivity_w_mk: 0.14,
                reference_pressure_pa: 101_325.0,
                reference_temperature_k: 293.15,
            },
            FluidMaterialProps {
                id: "fluid_helium".into(),
                name: "Helium (He, 20 °C)".into(),
                density_kg_m3: 0.166,
                dynamic_viscosity_pa_s: 1.96e-5,
                specific_heat_j_kgk: 5193.0,
                thermal_conductivity_w_mk: 0.151,
                reference_pressure_pa: 101_325.0,
                reference_temperature_k: 293.15,
            },
        ]
    })
}

/// Convert a [`FluidMaterialProps`] entry into a [`MaterialAssignment`] so the study's
/// `materials` list and Browser tree remain consistent for CFD studies.
pub fn fluid_to_assignment(fluid: &FluidMaterialProps, target_body_ids: Vec<String>) -> MaterialAssignment {
    MaterialAssignment {
        id: fluid.id.clone(),
        name: fluid.name.clone(),
        youngs_modulus_mpa: 0.0,
        poissons_ratio: 0.499,
        density_kg_m3: fluid.density_kg_m3,
        yield_strength_mpa: 0.0,
        thermal_conductivity_w_mk: fluid.thermal_conductivity_w_mk,
        expansion_coefficient_um_mk: 0.0,
        reference_temperature_k: fluid.reference_temperature_k,
        specific_heat_capacity_j_kgk: fluid.specific_heat_j_kgk,
        target_body_ids,
    }
}
