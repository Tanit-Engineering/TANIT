//! Design-owned physical materials and standalone Material Editor panel.
//! Drafts never mutate the document; Save is one ordinary material command.

use serde_json::{Value, json};
use tanit_engine::doc::physical_material::{Conditions, Elasticity, Family, MaterialAxes, MaterialCard, Property, PropertyData, Source, SourceKind};
use tanit_engine::doc::{Document, UserMaterial, appearance::Look};

use crate::SolveApp;
use crate::tool_form::{Accessory, CatalogItem, Content, Field, Report, render};
use tanit_ui_intent::form::CardDelete;
use tanit_ui_text::tr_by_id;

const KINDS: [&str; 9] = [
    "density",
    "elasticity",
    "tensile_strength",
    "compressive_strength",
    "yield_strength",
    "shear_strength",
    "thermal_conductivity",
    "thermal_expansion",
    "specific_heat",
];
const FAMILIES: [Family; 5] = [Family::Other, Family::Metal, Family::Polymer, Family::Wood, Family::Glass];
const SOURCE_KINDS: [SourceKind; 4] = [SourceKind::UserSupplied, SourceKind::Measurement, SourceKind::PublicReference, SourceKind::Illustrative];

#[derive(Clone, Debug, Default)]
pub struct Editor {
    pub(crate) draft: Option<Draft>,
    error: Option<String>,
    refused: Option<(u64, Option<(&'static str, Value)>)>,
    note: Option<String>,
    chosen_material: Option<String>,
    observed_index: Option<usize>,
    mixed_materials: bool,
}

impl Editor {
    pub(crate) fn sync_selection(&mut self, doc: &Document, bodies: &[String], index: &mut usize) {
        if self.editing() {
            return;
        }
        let names = doc.material_names();
        if self.observed_index.is_some_and(|previous| previous != *index) {
            self.chosen_material = names.get(*index).cloned();
        }
        let materials: Vec<_> = bodies
            .iter()
            .map(|body| {
                let assigned = doc.resolved_body_material(body).unwrap_or(tanit_engine::doc::DEFAULT_MATERIAL);
                doc.material_name(assigned).filter(|name| doc.material_density(name).is_some())
            })
            .collect();
        self.mixed_materials = materials.first().is_some_and(|first| materials.iter().any(|material| material != first));
        let common = materials.first().and_then(Option::as_ref).filter(|first| materials.iter().all(|material| material.as_ref() == Some(*first)));
        let selected = self.chosen_material.as_ref().or(common);
        *index = selected.and_then(|name| names.iter().position(|candidate| candidate == name)).unwrap_or(usize::MAX);
        self.observed_index = Some(*index);
    }

    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }

    #[cfg(test)]
    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn refuse(&mut self, error: String, revision: u64, doc: &Document) {
        self.refused = Some((revision, self.draft.as_ref().and_then(|d| d.command(doc).ok().flatten())));
        self.error = Some(error);
    }

    pub(crate) fn begin(&mut self, doc: &Document, source: Option<&str>, duplicate: bool) {
        self.draft = Some(Draft::new(doc, source, duplicate));
        self.error = None;
        self.refused = None;
        self.note = None;
    }

    pub(crate) fn save(&mut self, app: &mut SolveApp, index: &mut usize) -> Result<(), String> {
        let draft = self.draft.as_ref().ok_or_else(|| tr!("material.editor.no_draft").to_string())?;
        let name = draft.name.trim().to_string();
        if let Some((command, params)) = draft.command(&app.session.doc)? {
            app.run(command, params)?;
        }
        *index = app.session.doc.material_names().iter().position(|n| n == &name).unwrap_or(*index);
        self.chosen_material = Some(name);
        self.observed_index = Some(*index);
        self.draft = None;
        self.error = None;
        self.refused = None;
        self.note = Some(tr!("material.editor.saved").to_string());
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Draft {
    original: Option<UserMaterial>,
    copied_appearance: Option<Look>,
    pub(crate) name: String,
    pub(crate) density: String,
    pub(crate) card_enabled: bool,
    pub(crate) card: CardDraft,
}

impl Draft {
    fn new(doc: &Document, source: Option<&str>, duplicate: bool) -> Self {
        let user = source.and_then(|name| doc.user_material(name)).cloned();
        let original = (!duplicate).then(|| user.clone()).flatten();
        let name = match source {
            Some(name) if duplicate => tr!("material.editor.copy_name", name = name),
            Some(name) => name.to_string(),
            None => String::new(),
        };
        let saved = user.as_ref().and_then(|m| m.physical_card.as_ref()).map(|card| card.card());
        Self {
            original,
            copied_appearance: source.and_then(|name| doc.material_look(name)),
            density: source.and_then(|name| doc.material_density(name)).map(|n| n.to_string()).unwrap_or_default(),
            card_enabled: saved.is_some(),
            card: saved.map(CardDraft::from_card).unwrap_or_else(|| CardDraft::empty(&name)),
            name,
        }
    }

    pub(crate) fn command(&self, doc: &Document) -> Result<Option<(&'static str, Value)>, String> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 128 {
            return Err(tr!("material.editor.name_required").to_string());
        }
        let density = number(&self.density, "density_g_cm3")?;
        if !tanit_engine::doc::valid_density(density) {
            return Err(tr!("material.editor.density_range").to_string());
        }
        let card = if self.card_enabled { Some(self.card.build()?) } else { None };
        if let Some(original) = &self.original {
            if doc.user_material(&original.name) != Some(original) {
                return Err(tr!("material.editor.stale").to_string());
            }
            let mut params = json!({"material": original.name});
            if name != original.name {
                params["name"] = json!(name);
            }
            if density != original.density {
                params["density_g_cm3"] = json!(density);
            }
            if card.as_ref() != original.physical_card.as_ref().map(|c| c.card()) {
                params["physical_card"] = json!(card);
            }
            if params.as_object().is_some_and(|p| p.len() == 1) {
                return Ok(None);
            }
            Ok(Some(("material.edit", params)))
        } else {
            let mut params = json!({"name":name,"density_g_cm3":density});
            if let Some(card) = card {
                params["physical_card"] = json!(card);
            }
            if let Some(look) = &self.copied_appearance {
                params["color"] = json!(look.color);
                params["opacity"] = json!(look.opacity);
                if let Some(pbr) = look.pbr {
                    params["pbr"] = json!(pbr);
                }
            }
            Ok(Some(("material.create", params)))
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CardDraft {
    pub(crate) designation: String,
    pub(crate) family: Family,
    pub(crate) sources: Vec<Source>,
    pub(crate) properties: Vec<PropertyDraft>,
    add_kind: usize,
}

impl CardDraft {
    fn empty(name: &str) -> Self {
        Self { designation: name.into(), family: Family::Other, sources: Vec::new(), properties: Vec::new(), add_kind: 0 }
    }
    fn from_card(card: &MaterialCard) -> Self {
        Self {
            designation: card.designation.clone(),
            family: card.family,
            sources: card.sources.clone(),
            properties: card.properties.iter().map(PropertyDraft::from_property).collect(),
            add_kind: 0,
        }
    }
    pub(crate) fn add_property(&mut self, kind: &'static str, density_g_cm3: &str) {
        if self.properties.iter().any(|p| p.kind == kind) {
            return;
        }
        if self.sources.is_empty() {
            self.sources.push(Source {
                id: "source-1".into(),
                title: tr!("material.editor.user_supplied").to_string(),
                kind: SourceKind::UserSupplied,
                license: None,
                reference: None,
            });
        }
        let mut property = PropertyDraft::empty(kind, self.sources.first().map(|s| s.id.clone()).unwrap_or_default());
        if kind == "density"
            && let Ok(g_cm3) = number(density_g_cm3, "density_g_cm3")
            && tanit_engine::doc::valid_density(g_cm3)
            && let Some(value) = property.values.first_mut()
        {
            let kg_m3 = g_cm3 * 1000.0;
            let rounded = (kg_m3 * 1e6).round() / 1e6;
            *value = if rounded > 0.0 { rounded } else { kg_m3 }.to_string();
        }
        self.properties.push(property);
    }
    pub(crate) fn build(&self) -> Result<MaterialCard, String> {
        let card = MaterialCard {
            schema_version: 1,
            designation: self.designation.clone(),
            family: self.family,
            sources: self.sources.clone(),
            properties: self.properties.iter().map(PropertyDraft::build).collect::<Result<_, _>>()?,
        };
        card.validate().map_err(|e| e.to_string())?;
        Ok(card)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PropertyDraft {
    pub(crate) kind: &'static str,
    pub(crate) values: Vec<String>,
    pub(crate) orthotropic: bool,
    other_elasticity_values: Vec<String>,
    pub(crate) axes: MaterialAxes,
    pub(crate) source_id: String,
    pub(crate) conditions: [String; 4],
}

impl PropertyDraft {
    pub(crate) fn empty(kind: &'static str, source_id: String) -> Self {
        let count = match kind {
            "elasticity" => 2,
            "thermal_conductivity" | "thermal_expansion" => 3,
            _ => 1,
        };
        Self {
            kind,
            values: vec![String::new(); count],
            orthotropic: false,
            other_elasticity_values: Vec::new(),
            axes: MaterialAxes::Material123,
            source_id,
            conditions: Default::default(),
        }
    }
    pub(crate) fn set_elasticity_model(&mut self, orthotropic: bool) {
        if self.kind == "elasticity" && self.orthotropic != orthotropic {
            self.orthotropic = orthotropic;
            std::mem::swap(&mut self.values, &mut self.other_elasticity_values);
            self.values.resize(if orthotropic { 9 } else { 2 }, String::new());
        }
    }

    fn from_property(property: &Property) -> Self {
        let (values, orthotropic, axes) = match &property.data {
            PropertyData::Density { kg_m3 } => (vec![*kg_m3], false, MaterialAxes::Material123),
            PropertyData::Elasticity { model: Elasticity::Isotropic { young_modulus_pa, poisson_ratio } } => {
                (vec![*young_modulus_pa, *poisson_ratio], false, MaterialAxes::Material123)
            }
            PropertyData::Elasticity { model: Elasticity::Orthotropic { axes, young_moduli_pa, shear_moduli_pa, poisson_ratios } } => {
                (young_moduli_pa.iter().chain(shear_moduli_pa).chain(poisson_ratios).copied().collect(), true, *axes)
            }
            PropertyData::TensileStrength { pa }
            | PropertyData::CompressiveStrength { pa }
            | PropertyData::YieldStrength { pa }
            | PropertyData::ShearStrength { pa } => (vec![*pa], false, MaterialAxes::Material123),
            PropertyData::ThermalConductivity { w_m_k, axes } => (w_m_k.to_vec(), false, *axes),
            PropertyData::ThermalExpansion { per_k, axes } => (per_k.to_vec(), false, *axes),
            PropertyData::SpecificHeat { j_kg_k } => (vec![*j_kg_k], false, MaterialAxes::Material123),
        };
        let c = &property.conditions;
        Self {
            kind: property.data.kind(),
            values: values.iter().map(|v| v.to_string()).collect(),
            orthotropic,
            other_elasticity_values: Vec::new(),
            axes,
            source_id: property.source_id.clone(),
            conditions: [
                c.temperature_k.map(|v| v.to_string()).unwrap_or_default(),
                c.moisture_dry_basis_kg_kg.map(|v| v.to_string()).unwrap_or_default(),
                c.strain_rate_per_s.map(|v| v.to_string()).unwrap_or_default(),
                c.state.clone().unwrap_or_default(),
            ],
        }
    }
    fn build(&self) -> Result<Property, String> {
        let n = |i: usize| number(self.values.get(i).map(String::as_str).unwrap_or(""), self.kind);
        let vector = |offset| Ok::<_, String>([n(offset)?, n(offset + 1)?, n(offset + 2)?]);
        let data = match self.kind {
            "density" => PropertyData::Density { kg_m3: n(0)? },
            "elasticity" if self.orthotropic => PropertyData::Elasticity {
                model: Elasticity::Orthotropic {
                    axes: self.axes,
                    young_moduli_pa: vector(0)?,
                    shear_moduli_pa: vector(3)?,
                    poisson_ratios: vector(6)?,
                },
            },
            "elasticity" => PropertyData::Elasticity { model: Elasticity::Isotropic { young_modulus_pa: n(0)?, poisson_ratio: n(1)? } },
            "tensile_strength" => PropertyData::TensileStrength { pa: n(0)? },
            "compressive_strength" => PropertyData::CompressiveStrength { pa: n(0)? },
            "yield_strength" => PropertyData::YieldStrength { pa: n(0)? },
            "shear_strength" => PropertyData::ShearStrength { pa: n(0)? },
            "thermal_conductivity" => PropertyData::ThermalConductivity { w_m_k: vector(0)?, axes: self.axes },
            "thermal_expansion" => PropertyData::ThermalExpansion { per_k: vector(0)?, axes: self.axes },
            "specific_heat" => PropertyData::SpecificHeat { j_kg_k: n(0)? },
            _ => return Err(tr!("material.editor.invalid_property").to_string()),
        };
        let optional = |i: usize| -> Result<Option<f64>, String> {
            let text = self.conditions.get(i).map(String::as_str).unwrap_or("");
            if text.trim().is_empty() { Ok(None) } else { number(text, "conditions").map(Some) }
        };
        Ok(Property {
            data,
            source_id: self.source_id.clone(),
            conditions: Conditions {
                temperature_k: optional(0)?,
                moisture_dry_basis_kg_kg: optional(1)?,
                strain_rate_per_s: optional(2)?,
                state: self.conditions.get(3).filter(|s| !s.is_empty()).cloned(),
            },
        })
    }
}

fn number(value: &str, field: &str) -> Result<f64, String> {
    crate::ui_kit::parse_number(value).ok_or_else(|| format!("{field}: {}", tr!("material.editor.number_required")))
}

fn label_with_unit(label: &str, unit: &str) -> String {
    if unit.is_empty() { label.to_owned() } else { format!("{label} ({unit})") }
}

fn material_text<'a>(id: &'a str, label: &'a str, value: &'a mut String) -> Field<'a> {
    Field::text(id, label, value, tr!("ui.material_review.unknown")).target(id)
}

fn update_optional_text(value: &mut Option<String>, text: String) {
    if text != value.as_deref().unwrap_or_default() {
        *value = (!text.is_empty()).then_some(text);
    }
}

fn property_rows(ui: &mut egui::Ui, property: &mut PropertyDraft, sources: &[Source]) -> bool {
    let kind = property.kind;
    let mut model = usize::from(property.orthotropic);
    let mut axes = usize::from(property.axes == MaterialAxes::WoodLrt);
    let show_axes = property.orthotropic || matches!(kind, "thermal_conductivity" | "thermal_expansion");
    let mut remove = false;
    let value_fields: Vec<_> = (0..property.values.len())
        .map(|i| {
            let (label, unit): (String, &str) = match kind {
                "density" => ("ρ".into(), "kg/m³"),
                "elasticity" if property.orthotropic => {
                    let labels = ["E1", "E2", "E3", "G12", "G23", "G31", "ν12", "ν23", "ν31"];
                    (labels.get(i).copied().unwrap_or("").into(), if i < 6 { "Pa" } else { "1" })
                }
                "elasticity" => (if i == 0 { "E" } else { "ν" }.into(), if i == 0 { "Pa" } else { "1" }),
                "thermal_conductivity" => (format!("k{}", i + 1), "W/(m·K)"),
                "thermal_expansion" => (format!("α{}", i + 1), "K⁻¹"),
                "specific_heat" => ("c".into(), "J/(kg·K)"),
                _ => ("σ".into(), "Pa"),
            };
            (format!("{kind}:{label}"), format!("material:field:{kind}:value:{i}"), label_with_unit(&label, unit))
        })
        .collect();
    let condition_labels = ["material.editor.temperature", "material.editor.moisture", "material.editor.strain_rate", "material.editor.state"];
    let condition_units = ["K", "kg/kg", "s⁻¹", ""];
    let condition_fields: Vec<_> = (0..property.conditions.len())
        .map(|i| {
            let label = tr_by_id(condition_labels.get(i).copied().unwrap_or(""));
            let unit = condition_units.get(i).copied().unwrap_or("");
            (format!("material:field:{kind}:condition:{i}"), label_with_unit(label, unit))
        })
        .collect();
    let mut selected = sources.iter().position(|s| s.id == property.source_id).map_or(0, |i| i + 1);
    let labels: Vec<_> = std::iter::once(tr!("ui.material_review.unknown")).chain(sources.iter().map(|s| s.id.as_str())).collect();
    let before = selected;
    let source_id = format!("{kind}:source");
    let conditions_id = format!("{kind}:conditions");
    let axes_labels = [tr!("material.editor.axes_numeric"), tr!("material.editor.axes_wood")];
    let models = [tr!("material.editor.isotropic"), tr!("material.editor.orthotropic")];
    let mut fields = Vec::new();
    if kind == "elasticity" {
        fields.push(Field::choice("symmetry", tr!("material.editor.symmetry"), &mut model, &models));
    }
    if show_axes {
        fields.push(Field::choice("axes", tr!("material.editor.axes"), &mut axes, &axes_labels));
    }
    fields.extend(property.values.iter_mut().zip(&value_fields).map(|(value, (id, target, label))| material_text(id, label, value).target(target)));
    let conditions = property.conditions.iter_mut().zip(&condition_fields).map(|(value, (id, label))| material_text(id, label, value)).collect();
    fields.extend([
        Field::choice(&source_id, tr!("ui.material_review.source"), &mut selected, &labels),
        Field::section(&conditions_id, tr!("ui.material_review.conditions"), false, conditions),
    ]);
    let id = format!("physical:property:{kind}");
    let target = format!("{id}:remove");
    render(
        ui,
        [Field::reference_card(&id, tr_by_id(&format!("ui.material_review.{kind}")), "material", false, fields).with_card_delete(CardDelete {
            tooltip: tr!("material.editor.remove"),
            target: &target,
            clicked: &mut remove,
        })],
    );
    if show_axes {
        property.axes = if axes == 1 { MaterialAxes::WoodLrt } else { MaterialAxes::Material123 };
    }
    property.set_elasticity_model(model == 1);
    if selected != before {
        property.source_id = selected.checked_sub(1).and_then(|i| sources.get(i)).map(|s| s.id.clone()).unwrap_or_default();
    }
    remove
}

fn source_rows(ui: &mut egui::Ui, card: &mut CardDraft) {
    struct SourceRow {
        id: String,
        label: String,
        target: [String; 3],
        kind: usize,
        license: String,
        reference: String,
        remove_target: String,
        remove: bool,
    }

    let names = ["material.editor.user_supplied", "material.editor.measurement", "material.editor.public_reference", "material.editor.illustrative"]
        .map(tr_by_id);
    let mut rows = card
        .sources
        .iter()
        .enumerate()
        .map(|(i, s)| SourceRow {
            id: format!("physical:source:{}", s.id),
            label: format!("{} {}", tr!("ui.material_review.source"), i + 1),
            target: ["title", "license", "reference"].map(|slot| format!("material:field:source:{i}:{slot}")),
            kind: SOURCE_KINDS.iter().position(|k| k == &s.kind).unwrap_or(0),
            license: s.license.clone().unwrap_or_default(),
            reference: s.reference.clone().unwrap_or_default(),
            remove_target: format!("physical:source:{}:remove", s.id),
            remove: false,
        })
        .collect::<Vec<_>>();
    let count = rows.len();
    let mut add = false;
    let mut fields = card
        .sources
        .iter_mut()
        .zip(&mut rows)
        .map(|(source, row)| {
            let used = card.properties.iter().any(|p| p.source_id == source.id);
            let [title, license, reference] = &row.target;
            let field = Field::reference_card(
                &row.id,
                &row.label,
                "material",
                true,
                vec![
                    Field::value("source:id", tr!("material.editor.source_id"), &source.id),
                    material_text("title", tr!("material.editor.source_title"), &mut source.title).target(title),
                    Field::choice("kind", tr!("material.editor.source_kind"), &mut row.kind, &names),
                    material_text("license", tr!("ui.design_properties.license"), &mut row.license).target(license),
                    material_text("reference", tr!("material.editor.reference"), &mut row.reference).target(reference),
                ],
            );
            if used {
                field
            } else {
                field.with_card_delete(CardDelete { tooltip: tr!("material.editor.remove"), target: &row.remove_target, clicked: &mut row.remove })
            }
        })
        .collect::<Vec<_>>();
    fields.push(Field::action("physical:add_source", tr!("material.editor.add_source"), count < 32, &mut add));
    render(
        ui,
        [Field::accessory(
            "physical:sources",
            Accessory::CountedSection { label: tr!("material.editor.sources"), expanded: false, count, children: fields },
        )],
    );
    let mut remove = None;
    for (i, (source, row)) in card.sources.iter_mut().zip(rows).enumerate() {
        source.kind = SOURCE_KINDS.get(row.kind).copied().unwrap_or(SourceKind::UserSupplied);
        update_optional_text(&mut source.license, row.license);
        update_optional_text(&mut source.reference, row.reference);
        if row.remove {
            remove = Some(i);
        }
    }
    if let Some(i) = remove {
        card.sources.remove(i);
    }
    if add {
        let id = (1..=33).map(|i| format!("source-{i}")).find(|id| card.sources.iter().all(|s| &s.id != id)).unwrap_or_default();
        card.sources.push(Source { id, title: String::new(), kind: SourceKind::UserSupplied, license: None, reference: None });
    }
}

fn card_rows(ui: &mut egui::Ui, card: &mut CardDraft, density_g_cm3: &str) {
    let mut family = FAMILIES.iter().position(|v| v == &card.family).unwrap_or(0);
    let labels =
        ["material.editor.other", "material.editor.metal", "material.editor.polymer", "material.editor.wood", "material.editor.glass"].map(tr_by_id);
    render(
        ui,
        [
            material_text("material:field:designation", tr!("material.editor.designation"), &mut card.designation),
            Field::choice("physical:family", tr!("material.editor.family"), &mut family, &labels),
        ],
    );
    card.family = FAMILIES.get(family).copied().unwrap_or(Family::Other);
    source_rows(ui, card);
    let mut remove = None;
    for (i, property) in card.properties.iter_mut().enumerate() {
        if property_rows(ui, property, &card.sources) {
            remove = Some(i);
        }
    }
    if let Some(i) = remove {
        card.properties.remove(i);
    }
    let labels: Vec<_> = KINDS.iter().map(|kind| tr_by_id(&format!("ui.material_review.{kind}")).to_string()).collect();
    let refs: Vec<_> = labels.iter().map(String::as_str).collect();
    render(ui, [Field::choice("physical:add_kind", tr!("material.editor.add_property"), &mut card.add_kind, &refs)]);
    let kind = KINDS.get(card.add_kind).copied().unwrap_or("density");
    let mut add_property = false;
    render(ui, [Field::action("physical:add_property", tr!("Add"), card.properties.iter().all(|p| p.kind != kind), &mut add_property)]);
    if add_property {
        card.add_property(kind, density_g_cm3);
    }
}

pub(crate) fn rows(app: &mut SolveApp, ui: &mut egui::Ui, index: &mut usize, editor: &mut Editor) {
    let names = app.session.doc.material_names();
    if editor.draft.is_none() {
        let placeholder = if editor.mixed_materials { "material.selection.mixed" } else { "material.selection.choose" };
        let current = names.get(*index).map_or("", String::as_str);
        let items = names
            .iter()
            .map(|name| CatalogItem {
                key: name.clone(),
                label: name.clone(),
                tip: String::new(),
                removable: false,
                image: None,
                color: None,
                target: format!("dialog:Material:{name}"),
            })
            .collect();
        let mut chosen = None;
        render(
            ui,
            [Field::accessory(
                "mat",
                Accessory::Catalog {
                    label: "Material",
                    current,
                    placeholder: tr_by_id(placeholder),
                    items,
                    selected: &mut chosen,
                    removed: &mut None,
                    open: &mut false,
                },
            )],
        );
        if let Some(name) = chosen
            && let Some(i) = names.iter().position(|candidate| candidate == &name)
        {
            *index = i;
            editor.chosen_material = Some(name);
            editor.observed_index = Some(i);
        }
        let selected = names.get(*index).map(String::as_str);
        let mut new = false;
        let mut duplicate = false;
        let mut edit = false;
        let can_edit = selected.and_then(|name| app.session.doc.user_material(name)).is_some();
        render(
            ui,
            [
                Field::action("material:new", tr!("New"), true, &mut new).target("material:new"),
                Field::action("material:duplicate", tr!("material.editor.duplicate"), selected.is_some(), &mut duplicate)
                    .target("material:duplicate"),
                Field::action("material:edit", tr!("Edit"), can_edit, &mut edit).target("material:edit"),
            ],
        );
        if new {
            editor.begin(&app.session.doc, None, false);
        }
        if duplicate {
            editor.begin(&app.session.doc, selected, true);
        }
        if edit {
            editor.begin(&app.session.doc, selected, false);
        }
        if editor.draft.is_none()
            && let Some(name) = selected
        {
            crate::material_card_review::show_saved_material(ui, &app.session.doc, name);
        }
    }
    let mut save = false;
    let mut discard = false;
    if let Some(draft) = &mut editor.draft {
        let density_label = label_with_unit(tr!("material.editor.assigned_density"), "g/cm³");
        let appearance = draft
            .copied_appearance
            .as_ref()
            .map(|look| [Report::Note("physical_appearance".into(), format!("{}: {}", tr!("material.editor.preserved_appearance"), look.name))]);
        let card_was_enabled = draft.card_enabled;
        let mut fields = vec![
            Field::hint("physical_edit", tr!("material.editor.scope")),
            material_text("material:field:name", tr!("Name"), &mut draft.name),
            material_text("material:field:density", &density_label, &mut draft.density),
        ];
        if let Some(report) = &appearance {
            fields.push(Field::content("physical_appearance", Content::Report(report)));
        }
        fields.push(Field::toggle("physical:engineering_card", tr!("material.editor.engineering_card"), &mut draft.card_enabled));
        render(ui, fields);
        if !card_was_enabled && draft.card_enabled && draft.card.designation.is_empty() {
            draft.card.designation = draft.name.clone();
        }
        let (note_id, note) = if draft.card_enabled {
            card_rows(ui, &mut draft.card, &draft.density);
            ("physical_claims", tr!("ui.material_review.claims"))
        } else {
            ("unknown_card", tr!("material.editor.unknown_card"))
        };
        let report = [Report::Note(note_id.into(), note.into())];
        render(ui, [Field::content(note_id, Content::Report(&report))]);
        let validation = draft.command(&app.session.doc);
        if editor
            .refused
            .as_ref()
            .is_some_and(|(revision, was)| (*revision, was.as_ref()) != (app.session.revision, validation.as_ref().ok().and_then(|c| c.as_ref())))
        {
            editor.error = None;
            editor.refused = None;
        }
        let validation_report = validation.as_ref().err().map(|error| [Report::Error(error.clone())]);
        let mut fields = Vec::new();
        if let Some(report) = &validation_report {
            fields.push(Field::content("physical_validation", Content::Report(report)));
        }
        fields.extend([
            Field::action("material:save", tr!("ui.save"), validation.is_ok(), &mut save).target("material:save"),
            Field::action("material:discard", tr!("Discard"), true, &mut discard).target("material:discard"),
        ]);
        render(ui, fields);
    }
    if discard {
        editor.draft = None;
        editor.error = None;
        editor.refused = None;
    }
    if save && let Err(error) = editor.save(app, index) {
        editor.refuse(error, app.session.revision, &app.session.doc);
    }
    let error = editor.error.as_ref().map(|error| [Report::Error(error.clone())]);
    let note = editor.note.as_ref().map(|note| [Report::line("physical_saved", note.clone())]);
    let mut fields = Vec::new();
    if let Some(report) = &error {
        fields.push(Field::content("physical_save_error", Content::Report(report)));
    }
    if let Some(report) = &note {
        fields.push(Field::content("physical_saved", Content::Report(report)));
    }
    render(ui, fields);
}

/// Standalone Material Editor Panel body rendered inside central viewport region.
pub(crate) fn draw_material_editor_body(app: &mut SolveApp, ui: &mut egui::Ui) {
    let cat_entries = crate::sim::materials::catalog();
    let doc_materials = app.session.doc.material_names();

    let mut mat_names: Vec<String> = cat_entries.iter().map(|m| m.name.clone()).collect();
    for name in &doc_materials {
        if !mat_names.contains(name) {
            mat_names.push(name.clone());
        }
    }
    if mat_names.is_empty() {
        mat_names.push("Aluminum 6061-T6".into());
    }

    if app.sim.material_selected_id.is_empty() {
        if let Some(first) = mat_names.first() {
            app.sim.material_selected_id = first.clone();
        }
    }

    let mut selected_idx = mat_names.iter().position(|n| n == &app.sim.material_selected_id).unwrap_or(0);
    let name_refs: Vec<&str> = mat_names.iter().map(String::as_str).collect();

    let mut restore_clicked = false;
    let mut import_clicked = false;
    let mut template_export_clicked = false;
    let mut export_clicked = false;
    let mut new_clicked = false;

    render(
        ui,
        vec![
            Field::choice("sim_mat_select", "Select Material", &mut selected_idx, &name_refs),
            Field::action("mat_restore_default", tr!("material.editor.restore_default"), true, &mut restore_clicked),
            Field::action("mat_import_json", tr!("material.editor.import_json"), true, &mut import_clicked),
            Field::action("mat_export_template", tr!("material.editor.export_template_json"), true, &mut template_export_clicked),
            Field::action("mat_export_json", tr!("material.editor.export_json"), true, &mut export_clicked),
            Field::action("mat_new", tr!("New"), true, &mut new_clicked),
        ],
    );

    if let Some(picked) = mat_names.get(selected_idx) {
        app.sim.material_selected_id = picked.clone();
    }

    let current_name = app.sim.material_selected_id.clone();
    let cat_match = cat_entries.iter().find(|m| m.name == current_name || m.id == current_name);

    if restore_clicked {
        if let Some(entry) = cat_match {
            let g_cm3 = entry.density_kg_m3 / 1000.0;
            let _ = app.run(
                "material.create",
                json!({
                    "name": entry.name.clone(),
                    "density_g_cm3": g_cm3
                }),
            );
            app.set_status(tr!("material.editor.restored_note"), false);
        } else {
            app.set_status("Selected material properties restored.", false);
        }
    }

    if import_clicked {
        app.pick_file(tr!("material.editor.import_json"), &["json"], move |app, path| {
            let Some(path) = path else { return };
            if let Ok(contents) = std::fs::read_to_string(&path) {
                if let Ok(file_val) = serde_json::from_str::<Value>(&contents) {
                    let mut count = 0;
                    let items = file_val.get("materials").and_then(Value::as_array).or_else(|| file_val.as_array());
                    if let Some(arr) = items {
                        for mat in arr {
                            if let Some(name) = mat.get("name").and_then(Value::as_str) {
                                let density = mat
                                    .get("density_g_cm3")
                                    .and_then(Value::as_f64)
                                    .or_else(|| mat.get("density_kg_m3").and_then(Value::as_f64).map(|d| d / 1000.0))
                                    .unwrap_or(2.7);
                                let _ = app.run(
                                    "material.create",
                                    json!({
                                        "name": name,
                                        "density_g_cm3": density
                                    }),
                                );
                                count += 1;
                            }
                        }
                    }
                    let count_str = count.to_string();
                    app.set_status(tr!("material.editor.imported_note", count = &count_str), false);
                }
            }
        });
    }

    if template_export_clicked {
        app.pick_save("material-template.json", &["json"], move |app, path| {
            let Some(path) = path else { return };
            let sample_json = json!({
                "library_name": "TANIT SIM Engineering Material Template",
                "version": "1.0.0",
                "default_reference_temperature_k": 293.15,
                "materials": [
                    {
                        "id": "al_6061_t6",
                        "name": "Aluminum 6061-T6",
                        "category": "Metals - Aluminum Alloys",
                        "density_kg_m3": 2700.0,
                        "density_g_cm3": 2.7,
                        "mechanical": {
                            "youngs_modulus_gpa": 68.9,
                            "poissons_ratio": 0.33,
                            "shear_modulus_gpa": 26.0,
                            "yield_strength_mpa": 276.0,
                            "ultimate_tensile_strength_mpa": 310.0
                        },
                        "thermal": {
                            "thermal_conductivity_w_mk": 167.0,
                            "expansion_coefficient_um_mk": 23.6,
                            "reference_temperature_k": 293.15,
                            "specific_heat_capacity_j_kgk": 896.0
                        },
                        "electromagnetic": {
                            "relative_permittivity": 1.0,
                            "electrical_conductivity_s_m": 35000000.0,
                            "relative_permeability": 1.0
                        },
                        "johnson_cook": {
                            "a_mpa": 324.0,
                            "b_mpa": 114.0,
                            "n": 0.42,
                            "c": 0.002,
                            "m": 1.34,
                            "melting_temperature_k": 925.0
                        }
                    },
                    {
                        "id": "steel_structural_a36",
                        "name": "Structural Steel (ASTM A36)",
                        "category": "Metals - Steels",
                        "density_kg_m3": 7850.0,
                        "density_g_cm3": 7.85,
                        "mechanical": {
                            "youngs_modulus_gpa": 200.0,
                            "poissons_ratio": 0.26,
                            "shear_modulus_gpa": 79.3,
                            "yield_strength_mpa": 250.0,
                            "ultimate_tensile_strength_mpa": 400.0
                        },
                        "thermal": {
                            "thermal_conductivity_w_mk": 51.9,
                            "expansion_coefficient_um_mk": 11.7,
                            "reference_temperature_k": 293.15,
                            "specific_heat_capacity_j_kgk": 486.0
                        },
                        "electromagnetic": {
                            "relative_permittivity": 1.0,
                            "electrical_conductivity_s_m": 6000000.0,
                            "relative_permeability": 100.0
                        },
                        "johnson_cook": {
                            "a_mpa": 792.0,
                            "b_mpa": 510.0,
                            "n": 0.26,
                            "c": 0.014,
                            "m": 1.03,
                            "melting_temperature_k": 1793.0
                        }
                    }
                ]
            });
            if let Ok(formatted) = serde_json::to_string_pretty(&sample_json) {
                let _ = std::fs::write(&path, formatted);
                app.set_status(tr!("material.editor.template_exported_note"), false);
            }
        });
    }

    if export_clicked {
        app.pick_save("materials-export.json", &["json"], move |app, path| {
            let Some(path) = path else { return };
            let export_data = json!({
                "library_name": "TANIT User Exported Materials",
                "version": "1.0.0",
                "materials": crate::sim::materials::catalog()
            });
            if let Ok(formatted) = serde_json::to_string_pretty(&export_data) {
                let _ = std::fs::write(&path, formatted);
                let count_str = crate::sim::materials::catalog().len().to_string();
                app.set_status(tr!("material.editor.exported_note", count = &count_str), false);
            }
        });
    }

    if new_clicked {
        let name = format!("Custom Material {}", app.session.doc.user_materials.len() + 1);
        let _ = app.run("material.create", json!({"name": name, "density_g_cm3": 2.7}));
        app.sim.material_selected_id = name;
    }

    ui.separator();

    let mut mat_name = current_name.clone();
    let mut category = cat_match.map_or("Custom".into(), |m| m.category.clone());
    let mut density_g_cm3 = cat_match.map_or("2.7".into(), |m| (m.density_kg_m3 / 1000.0).to_string());

    let mut youngs = cat_match.map_or("68.9".into(), |m| m.mechanical.youngs_modulus_gpa.to_string());
    let mut poissons = cat_match.map_or("0.33".into(), |m| m.mechanical.poissons_ratio.to_string());
    let mut shear = cat_match.map_or("26.0".into(), |m| m.mechanical.shear_modulus_gpa.to_string());
    let mut yield_str = cat_match.map_or("276.0".into(), |m| m.mechanical.yield_strength_mpa.to_string());
    let mut ut_str = cat_match.map_or("310.0".into(), |m| m.mechanical.ultimate_tensile_strength_mpa.to_string());

    let mut k_cond = cat_match.map_or("167.0".into(), |m| m.thermal.thermal_conductivity_w_mk.to_string());
    let mut alpha_exp = cat_match.map_or("23.6".into(), |m| m.thermal.expansion_coefficient_um_mk.to_string());
    let mut ref_temp = cat_match.map_or("293.15".into(), |m| m.thermal.reference_temperature_k.to_string());
    let mut spec_heat = cat_match.map_or("896.0".into(), |m| m.thermal.specific_heat_capacity_j_kgk.to_string());

    let mut em_eps_r = cat_match.and_then(|m| m.electromagnetic.as_ref()).map_or("1.0".into(), |e| e.relative_permittivity.to_string());
    let mut em_sigma = cat_match.and_then(|m| m.electromagnetic.as_ref()).map_or("3.5e7".into(), |e| e.electrical_conductivity_s_m.to_string());
    let mut em_mu_r = cat_match.and_then(|m| m.electromagnetic.as_ref()).map_or("1.0".into(), |e| e.relative_permeability.to_string());

    let mut jc_a = cat_match.and_then(|m| m.johnson_cook.as_ref()).map_or("324.0".into(), |j| j.a_mpa.to_string());
    let mut jc_b = cat_match.and_then(|m| m.johnson_cook.as_ref()).map_or("114.0".into(), |j| j.b_mpa.to_string());
    let mut jc_n = cat_match.and_then(|m| m.johnson_cook.as_ref()).map_or("0.42".into(), |j| j.n.to_string());
    let mut jc_c = cat_match.and_then(|m| m.johnson_cook.as_ref()).map_or("0.002".into(), |j| j.c.to_string());
    let mut jc_m = cat_match.and_then(|m| m.johnson_cook.as_ref()).map_or("1.34".into(), |j| j.m.to_string());
    let mut jc_tm = cat_match.and_then(|m| m.johnson_cook.as_ref()).map_or("925.0".into(), |j| j.melting_temperature_k.to_string());

    render(
        ui,
        vec![
            material_text("sim_mat_name", tr!("Name"), &mut mat_name),
            material_text("sim_mat_category", tr!("material.editor.family"), &mut category),
            material_text("sim_mat_density", &label_with_unit(tr!("Density"), "g/cm³"), &mut density_g_cm3),
            Field::section(
                "sim_mat_mech",
                tr!("material.editor.mechanical_properties"),
                true,
                vec![
                    material_text("sim_mech_youngs", &label_with_unit(tr!("material.editor.youngs_modulus"), "GPa"), &mut youngs),
                    material_text("sim_mech_poisson", tr!("material.editor.poissons_ratio"), &mut poissons),
                    material_text("sim_mech_shear", &label_with_unit(tr!("material.editor.shear_modulus"), "GPa"), &mut shear),
                    material_text("sim_mech_yield", &label_with_unit(tr!("material.editor.yield_strength"), "MPa"), &mut yield_str),
                    material_text("sim_mech_uts", &label_with_unit(tr!("material.editor.ultimate_tensile_strength"), "MPa"), &mut ut_str),
                ],
            ),
            Field::section(
                "sim_mat_thermal",
                tr!("material.editor.thermal_properties"),
                true,
                vec![
                    material_text("sim_thermal_k", &label_with_unit(tr!("material.editor.thermal_conductivity"), "W/(m·K)"), &mut k_cond),
                    material_text("sim_thermal_alpha", &label_with_unit(tr!("material.editor.expansion_coefficient"), "µm/(m·K)"), &mut alpha_exp),
                    material_text("sim_thermal_ref_temp", &label_with_unit(tr!("material.editor.reference_temperature"), "K"), &mut ref_temp),
                    material_text(
                        "sim_thermal_spec_heat",
                        &label_with_unit(tr!("material.editor.specific_heat_capacity"), "J/(kg·K)"),
                        &mut spec_heat,
                    ),
                ],
            ),
            Field::section(
                "sim_mat_em",
                "Electromagnetic Properties (Elmer EM)",
                false,
                vec![
                    material_text("sim_em_eps_r", tr!("material.editor.permittivity_r"), &mut em_eps_r),
                    material_text("sim_em_sigma", tr!("material.editor.sigma_s_m"), &mut em_sigma),
                    material_text("sim_em_mu_r", tr!("material.editor.perm_r"), &mut em_mu_r),
                ],
            ),
            Field::section(
                "sim_mat_jc",
                tr!("material.editor.johnson_cook"),
                false,
                vec![
                    material_text("sim_jc_a", tr!("material.editor.johnson_cook.a"), &mut jc_a),
                    material_text("sim_jc_b", tr!("material.editor.johnson_cook.b"), &mut jc_b),
                    material_text("sim_jc_n", tr!("material.editor.johnson_cook.n"), &mut jc_n),
                    material_text("sim_jc_c", tr!("material.editor.johnson_cook.c"), &mut jc_c),
                    material_text("sim_jc_m", tr!("material.editor.johnson_cook.m"), &mut jc_m),
                    material_text("sim_jc_tm", tr!("material.editor.johnson_cook.melting_temp"), &mut jc_tm),
                ],
            ),
        ],
    );

    let idx = doc_materials.iter().position(|n| n == &current_name).unwrap_or(usize::MAX);
    let mut editor = Editor::default();
    rows(app, ui, &mut (idx.min(doc_materials.len().saturating_sub(1))), &mut editor);
}
