//! OpenVSP 3.57.1 Component & Inspector Panel implementation.
//! Provides component discovery (.vsppart in ./CustomScripts, ~/CustomScripts, exe directory),
//! full Add component selection tool next to Fuselage, common component panels (Gen, XForm, Mass, Sub),
//! and component-specific panels for POD, FUSELAGE, WING, STACK, BLANK, ELLIPSOID, BODYOFREVOLUTION,
//! HUMAN, PROP, GEAR, HINGE, CONFORMAL, ROUTING, AUXILIARY, COBRA, CLONE, MDC_BOD, MDC_PROTUB,
//! MDC_INLET, MDC_FIN, and custom components (Box, BoxGroup, Cone, Disk, OnOffExample, PodMan, Seat, SeatGroup, TransportFuse).

use egui::{Align2, Color32, FontId, Pos2, Stroke, StrokeKind, Ui, vec2};
use serde_json::json;
use crate::{SolveApp, ui_kit};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VspComponentKind {
    Pod,
    Fuselage,
    Wing,
    Stack,
    Blank,
    Ellipsoid,
    BodyOfRevolution,
    Human,
    Prop,
    Gear,
    Hinge,
    Conformal,
    Routing,
    Auxiliary,
    Cobra,
    Clone,
    MdcBod,
    MdcProtub,
    MdcInlet,
    MdcFin,
    Custom(String),
}

impl VspComponentKind {
    pub fn display_name(&self) -> String {
        match self {
            Self::Pod => "POD".into(),
            Self::Fuselage => "FUSELAGE".into(),
            Self::Wing => "WING".into(),
            Self::Stack => "STACK".into(),
            Self::Blank => "BLANK".into(),
            Self::Ellipsoid => "ELLIPSOID".into(),
            Self::BodyOfRevolution => "BODYOFREVOLUTION".into(),
            Self::Human => "HUMAN".into(),
            Self::Prop => "PROP".into(),
            Self::Gear => "GEAR".into(),
            Self::Hinge => "HINGE".into(),
            Self::Conformal => "CONFORMAL".into(),
            Self::Routing => "ROUTING".into(),
            Self::Auxiliary => "AUXILIARY".into(),
            Self::Cobra => "COBRA".into(),
            Self::Clone => "CLONE".into(),
            Self::MdcBod => "MDC_BOD".into(),
            Self::MdcProtub => "MDC_PROTUB".into(),
            Self::MdcInlet => "MDC_INLET".into(),
            Self::MdcFin => "MDC_FIN".into(),
            Self::Custom(name) => name.clone(),
        }
    }

    pub fn has_subsurfaces(&self) -> bool {
        !matches!(self, Self::Blank)
    }
}

pub static BUILTIN_COMPONENTS: &[(&str, VspComponentKind)] = &[
    ("POD", VspComponentKind::Pod),
    ("FUSELAGE", VspComponentKind::Fuselage),
    ("WING", VspComponentKind::Wing),
    ("STACK", VspComponentKind::Stack),
    ("BLANK", VspComponentKind::Blank),
    ("ELLIPSOID", VspComponentKind::Ellipsoid),
    ("BODYOFREVOLUTION", VspComponentKind::BodyOfRevolution),
    ("HUMAN", VspComponentKind::Human),
    ("PROP", VspComponentKind::Prop),
    ("GEAR", VspComponentKind::Gear),
    ("HINGE", VspComponentKind::Hinge),
    ("CONFORMAL", VspComponentKind::Conformal),
    ("ROUTING", VspComponentKind::Routing),
    ("AUXILIARY", VspComponentKind::Auxiliary),
    ("COBRA", VspComponentKind::Cobra),
    ("CLONE", VspComponentKind::Clone),
    ("MDC_BOD", VspComponentKind::MdcBod),
    ("MDC_PROTUB", VspComponentKind::MdcProtub),
    ("MDC_INLET", VspComponentKind::MdcInlet),
    ("MDC_FIN", VspComponentKind::MdcFin),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VspTab {
    Gen,
    XForm,
    Mass,
    Sub,
    Design,
    XSec,
    Skinning,
    Modify,
    Plan,
    Sect,
    Anthropometric,
    Pose,
    Blade,
    Motion,
    More,
    Bogie,
    Tire,
    Retract,
    Orient,
    Routing,
    FinSet,
    Planform,
    Section,
    Clone,
    Parameters,
}

impl VspTab {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Gen => "Gen",
            Self::XForm => "XForm",
            Self::Mass => "Mass",
            Self::Sub => "Sub",
            Self::Design => "Design",
            Self::XSec => "XSec",
            Self::Skinning => "Skinning",
            Self::Modify => "Modify",
            Self::Plan => "Plan",
            Self::Sect => "Sect",
            Self::Anthropometric => "Anthropometric",
            Self::Pose => "Pose",
            Self::Blade => "Blade",
            Self::Motion => "Motion",
            Self::More => "More",
            Self::Bogie => "Bogie",
            Self::Tire => "Tire",
            Self::Retract => "Retract",
            Self::Orient => "Orient",
            Self::Routing => "Routing",
            Self::FinSet => "Fin Set",
            Self::Planform => "Planform",
            Self::Section => "Section",
            Self::Clone => "Clone",
            Self::Parameters => "Parameters",
        }
    }
}

pub fn active_component_tabs(kind: &VspComponentKind) -> Vec<VspTab> {
    let mut tabs = vec![VspTab::Gen, VspTab::XForm, VspTab::Mass];
    if kind.has_subsurfaces() {
        tabs.push(VspTab::Sub);
    }
    match kind {
        VspComponentKind::Pod => tabs.push(VspTab::Design),
        VspComponentKind::Fuselage => {
            tabs.push(VspTab::Design);
            tabs.push(VspTab::XSec);
            tabs.push(VspTab::Skinning);
            tabs.push(VspTab::Modify);
        }
        VspComponentKind::Wing => {
            tabs.push(VspTab::Plan);
            tabs.push(VspTab::Sect);
            tabs.push(VspTab::Modify);
        }
        VspComponentKind::Stack => tabs.push(VspTab::Design),
        VspComponentKind::Blank => {}
        VspComponentKind::Ellipsoid => tabs.push(VspTab::Design),
        VspComponentKind::BodyOfRevolution => {
            tabs.push(VspTab::Design);
            tabs.push(VspTab::XSec);
            tabs.push(VspTab::Modify);
        }
        VspComponentKind::Human => {
            tabs.push(VspTab::Anthropometric);
            tabs.push(VspTab::Pose);
        }
        VspComponentKind::Prop => {
            tabs.push(VspTab::Design);
            tabs.push(VspTab::Blade);
            tabs.push(VspTab::Modify);
            tabs.push(VspTab::Motion);
            tabs.push(VspTab::More);
        }
        VspComponentKind::Gear => {
            tabs.push(VspTab::Design);
            tabs.push(VspTab::Bogie);
            tabs.push(VspTab::Tire);
            tabs.push(VspTab::Retract);
        }
        VspComponentKind::Hinge => {
            tabs.push(VspTab::Orient);
            tabs.push(VspTab::Motion);
        }
        VspComponentKind::Conformal => tabs.push(VspTab::Design),
        VspComponentKind::Routing => tabs.push(VspTab::Routing),
        VspComponentKind::Auxiliary => tabs.push(VspTab::Design),
        VspComponentKind::Cobra => tabs.push(VspTab::Design),
        VspComponentKind::Clone => tabs.push(VspTab::Clone),
        VspComponentKind::MdcBod | VspComponentKind::MdcProtub | VspComponentKind::MdcInlet => {
            tabs.push(VspTab::Design);
        }
        VspComponentKind::MdcFin => {
            tabs.push(VspTab::FinSet);
            tabs.push(VspTab::Planform);
            tabs.push(VspTab::Section);
        }
        VspComponentKind::Custom(_) => tabs.push(VspTab::Parameters),
    }
    tabs
}

pub fn discover_custom_scripts() -> Vec<String> {
    let mut script_names = Vec::new();
    let mut search_dirs = Vec::new();

    search_dirs.push(std::path::PathBuf::from("./CustomScripts"));
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        search_dirs.push(std::path::PathBuf::from(&home).join("CustomScripts"));
        search_dirs.push(std::path::PathBuf::from(&home).join(".vsp").join("CustomScripts"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            search_dirs.push(parent.join("CustomScripts"));
        }
    }
    search_dirs.push(std::path::PathBuf::from("examples/CustomScripts"));

    for dir in search_dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("vsppart") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        let name = stem.to_string();
                        if !script_names.contains(&name) {
                            script_names.push(name);
                        }
                    }
                }
            }
        }
    }

    if script_names.is_empty() {
        script_names = vec![
            "1. Box".to_string(),
            "2. BoxGroup".to_string(),
            "3. Cone".to_string(),
            "4. Disk".to_string(),
            "5. OnOffExample".to_string(),
            "6. PodMan".to_string(),
            "7. Seat".to_string(),
            "8. SeatGroup".to_string(),
            "9. TransportFuse".to_string(),
        ];
    } else {
        script_names.sort();
    }

    script_names
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VspPanelAction {
    None,
    Add,
    Delete,
}

#[derive(Clone, Debug)]
pub struct SubSurfaceItem {
    pub name: String,
    pub sub_type: String,
    pub surf: String,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct VspPanelState {
    pub added: bool,
    pub active_component: VspComponentKind,
    pub active_tab: VspTab,
    pub discovered_custom_scripts: Vec<String>,
    pub fuselage_name: String,
    pub color_rgb: [u8; 3],
    pub material: String,
    pub num_u: usize,
    pub num_w: usize,
    pub negative_volume: bool,
    pub export_set: [bool; 10],

    // XForm
    pub coord_system_abs: bool,
    pub x_loc: f64,
    pub y_loc: f64,
    pub z_loc: f64,
    pub x_rot: f64,
    pub y_rot: f64,
    pub z_rot: f64,
    pub rot_origin_x: f64,
    pub flip_xy: bool,
    pub flip_xz: bool,
    pub flip_yz: bool,
    pub sym_xy: bool,
    pub sym_xz: bool,
    pub sym_yz: bool,
    pub axial_sym: usize,
    pub axial_n: usize,
    pub scale_factor: f64,

    // Mass
    pub density: f64,
    pub priority: i32,
    pub include_thin_shell: bool,
    pub mass_per_area: f64,
    pub specified_mass: bool,
    pub mass_val: f64,
    pub x_cg: f64,
    pub y_cg: f64,
    pub z_cg: f64,
    pub ixx: f64,
    pub iyy: f64,
    pub izz: f64,
    pub ixy: f64,
    pub ixz: f64,
    pub iyz: f64,

    // Sub
    pub sub_items: Vec<SubSurfaceItem>,

    // Design
    pub design_length: f64,
    pub xsec_order: usize,
    pub nose_cap_type: String,
    pub tail_cap_type: String,
    pub cap_tess: usize,

    // XSec
    pub xsec_index: usize,
    pub xsec_types: Vec<String>,
    pub xsec_alias: String,
    pub edit_curve_active: bool,
    pub edit_curve_sub: bool,
    pub circle_diameter: f64,
    pub circle_area: f64,
    pub ellipse_width: f64,
    pub ellipse_height: f64,

    // Skinning
    pub skinning_is_sides: bool,
    pub top_enforce: usize,
    pub top_angle: f64,
    pub top_slew: f64,
    pub top_strength: f64,
    pub top_curvature: f64,

    // Modify
    pub chevron_type: usize,
    pub chevron_num: usize,
    pub wave_on: f64,
    pub wave_off: f64,
    pub ext_w_start: f64,
    pub ext_w_end: f64,

    // Wing
    pub wing_span: f64,
    pub wing_area: f64,
    pub wing_aspect_ratio: f64,
    pub root_chord: f64,
    pub tip_chord: f64,
    pub sweep_deg: f64,
    pub twist_deg: f64,
    pub dihedral_deg: f64,
    pub airfoil_type: String,

    // Human
    pub human_representation: usize,
    pub human_units: usize,
    pub stature: f64,
    pub sitting_height: f64,
    pub shoulder_width: f64,
    pub pose_preset: usize,

    // Prop
    pub prop_preset: String,
    pub prop_diameter: f64,
    pub prop_blades: usize,
    pub prop_rpm: f64,
    pub prop_blade_pitch: f64,

    // Gear
    pub gear_config: usize,
    pub steering_angle: f64,
    pub suspension_travel: f64,
    pub tire_diameter: f64,
    pub rim_diameter: f64,

    // Hinge
    pub hinge_axis: usize,
    pub hinge_translate: [f64; 3],
    pub hinge_rotate: [f64; 3],

    // Conformal
    pub conformal_u_trim: [f64; 2],
    pub conformal_v_trim: [f64; 2],

    // Routing
    pub routing_mass_per_len: f64,
    pub routing_outer_diam: f64,

    // Auxiliary & Cobra
    pub aux_frag_dim: f64,
    pub aux_spread_risk_deg: f64,
    pub cobra_nose_len: f64,
    pub cobra_aft_len: f64,

    // Clone
    pub clone_original_name: String,
    pub clone_copy_trans: bool,
    pub clone_copy_color: bool,
    pub clone_copy_mass: bool,

    // MDC
    pub mdc_body_len: f64,
    pub mdc_protub_placement: f64,
    pub mdc_inlet_diverter_ht: f64,
    pub mdc_fin_panels: usize,
    pub mdc_fin_root_chord: f64,

    // Custom Script params
    pub custom_param_1: f64,
    pub custom_param_2: f64,
    pub custom_param_3: f64,
}

impl Default for VspPanelState {
    fn default() -> Self {
        let mut export_set = [false; 10];
        export_set[0] = true;
        let scripts = discover_custom_scripts();
        Self {
            added: false,
            active_component: VspComponentKind::Fuselage,
            active_tab: VspTab::Gen,
            discovered_custom_scripts: scripts,
            fuselage_name: "FuselageGeom".into(),
            color_rgb: [0, 0, 255],
            material: "DEFAULT".into(),
            num_u: 16,
            num_w: 17,
            negative_volume: false,
            export_set,
            coord_system_abs: false,
            x_loc: 0.0,
            y_loc: 0.0,
            z_loc: 0.0,
            x_rot: 0.0,
            y_rot: 0.0,
            z_rot: 0.0,
            rot_origin_x: 0.0,
            flip_xy: false,
            flip_xz: false,
            flip_yz: false,
            sym_xy: false,
            sym_xz: false,
            sym_yz: false,
            axial_sym: 0,
            axial_n: 2,
            scale_factor: 1.0,
            density: 1.0,
            priority: 0,
            include_thin_shell: false,
            mass_per_area: 1.0,
            specified_mass: false,
            mass_val: 0.0,
            x_cg: 0.0,
            y_cg: 0.0,
            z_cg: 0.0,
            ixx: 0.0,
            iyy: 0.0,
            izz: 0.0,
            ixy: 0.0,
            ixz: 0.0,
            iyz: 0.0,
            sub_items: vec![SubSurfaceItem {
                name: "SubSurface_1".into(),
                sub_type: "Line".into(),
                surf: "ALL".into(),
                selected: true,
            }],
            design_length: 30.0,
            xsec_order: 0,
            nose_cap_type: "None".into(),
            tail_cap_type: "None".into(),
            cap_tess: 3,
            xsec_index: 0,
            xsec_types: vec![
                "POINT".into(),
                "ELLIPSOID".into(),
                "ELLIPSOID".into(),
                "POINT".into(),
            ],
            xsec_alias: "XSec_0".into(),
            edit_curve_active: false,
            edit_curve_sub: true,
            circle_diameter: 5.0,
            circle_area: 19.63495,
            ellipse_width: 5.0,
            ellipse_height: 5.0,
            skinning_is_sides: true,
            top_enforce: 1,
            top_angle: 45.0,
            top_slew: 0.0,
            top_strength: 1.0,
            top_curvature: 2.03,
            chevron_type: 0,
            chevron_num: 8,
            wave_on: 0.0,
            wave_off: 0.0,
            ext_w_start: 0.0,
            ext_w_end: 0.5,
            wing_span: 20.0,
            wing_area: 40.0,
            wing_aspect_ratio: 10.0,
            root_chord: 3.0,
            tip_chord: 1.0,
            sweep_deg: 5.0,
            twist_deg: 2.0,
            dihedral_deg: 3.0,
            airfoil_type: "NACA 0012".into(),
            human_representation: 0,
            human_units: 0,
            stature: 175.0,
            sitting_height: 90.0,
            shoulder_width: 45.0,
            pose_preset: 0,
            prop_preset: "Default Prop".into(),
            prop_diameter: 2.0,
            prop_blades: 3,
            prop_rpm: 2400.0,
            prop_blade_pitch: 15.0,
            gear_config: 0,
            steering_angle: 0.0,
            suspension_travel: 0.3,
            tire_diameter: 0.6,
            rim_diameter: 0.3,
            hinge_axis: 0,
            hinge_translate: [0.0; 3],
            hinge_rotate: [0.0; 3],
            conformal_u_trim: [0.0, 1.0],
            conformal_v_trim: [0.0, 1.0],
            routing_mass_per_len: 0.5,
            routing_outer_diam: 0.05,
            aux_frag_dim: 1.0,
            aux_spread_risk_deg: 15.0,
            cobra_nose_len: 5.0,
            cobra_aft_len: 10.0,
            clone_original_name: "FuselageGeom".into(),
            clone_copy_trans: true,
            clone_copy_color: true,
            clone_copy_mass: true,
            mdc_body_len: 15.0,
            mdc_protub_placement: 0.5,
            mdc_inlet_diverter_ht: 0.1,
            mdc_fin_panels: 2,
            mdc_fin_root_chord: 2.0,
            custom_param_1: 10.0,
            custom_param_2: 5.0,
            custom_param_3: 2.5,
        }
    }
}

impl VspPanelState {
    pub fn update_tabs(&mut self) {
        let valid_tabs = active_component_tabs(&self.active_component);
        if !valid_tabs.contains(&self.active_tab) {
            self.active_tab = VspTab::Gen;
        }
        self.fuselage_name = format!("{}Geom", self.active_component.display_name());
    }
}

pub(crate) fn panel(app: &mut SolveApp, ctx: &egui::Context) {
    if let Some(mut state) = app.tree.vsp_panel.take() {
        let title = format!("VSP Inspector: {} ({})", state.fuselage_name, state.active_component.display_name());
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let mut user_action = VspPanelAction::None;
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_vsp_component_panel"), "extrude", &title)
            .placed(pivot, at)
            .fields()
            .actions("", tr!("ui.close"), None)
            .show(ctx, true, |ui| {
                render_panel(ui, &mut state, &mut user_action);
            });

        match user_action {
            VspPanelAction::Add => {
                let _ = app.run("vsp.add", json!({
                    "component_type": state.active_component.display_name(),
                    "name": state.fuselage_name,
                    "length": state.design_length,
                    "radius": state.ellipse_width * 0.5,
                    "x_loc": state.x_loc,
                    "y_loc": state.y_loc,
                    "z_loc": state.z_loc,
                    "x_rot": state.x_rot,
                    "y_rot": state.y_rot,
                    "z_rot": state.z_rot,
                }));
                state.added = true;
                app.set_status(format!("Added VSP component `{}` ({}) to TANIT", state.fuselage_name, state.active_component.display_name()), false);
            }
            VspPanelAction::Delete => {
                let _ = app.run("timeline.delete", json!({
                    "feature": state.fuselage_name,
                }));
                state.added = false;
                app.set_status(format!("Deleted VSP component `{}` from TANIT", state.fuselage_name), false);
            }
            VspPanelAction::None => {}
        }

        if closed || action == ui_kit::Action::Cancel {
            app.tree.vsp_panel = None;
        } else {
            app.tree.vsp_panel = Some(state);
        }
    }
}

pub fn render_panel(ui: &mut Ui, state: &mut VspPanelState, user_action: &mut VspPanelAction) {
    ui.vertical(|ui| {
        // Component Add Dropdown & Actions Bar
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Add Tool:").strong());
            let current_name = state.active_component.display_name();
            egui::ComboBox::from_id_salt("vsp_add_tool_combo")
                .selected_text(current_name)
                .show_ui(ui, |ui| {
                    ui.label(egui::RichText::new("Built-in Components").small().color(Color32::from_gray(130)));
                    for (label, kind) in BUILTIN_COMPONENTS {
                        if ui.selectable_value(&mut state.active_component, kind.clone(), *label).clicked() {
                            state.update_tabs();
                        }
                    }

                    ui.separator();
                    ui.label(egui::RichText::new("Custom Scripts (.vsppart)").small().color(Color32::from_gray(130)));
                    for script_name in &state.discovered_custom_scripts.clone() {
                        let custom_kind = VspComponentKind::Custom(script_name.clone());
                        if ui.selectable_value(&mut state.active_component, custom_kind, script_name).clicked() {
                            state.update_tabs();
                        }
                    }
                });

            // Add button
            ui.add_enabled_ui(!state.added, |ui| {
                let add_btn = ui.button(egui::RichText::new("➕ Add").strong());
                if add_btn.clicked() {
                    *user_action = VspPanelAction::Add;
                }
            });

            // Delete button
            ui.add_enabled_ui(state.added, |ui| {
                let del_btn = ui.button(egui::RichText::new("🗑 Delete").strong());
                if del_btn.clicked() {
                    *user_action = VspPanelAction::Delete;
                }
            });
        });
        ui.add_space(4.0);

        // Horizontal Tab Bar Strip matching selected component
        let valid_tabs = active_component_tabs(&state.active_component);
        ui.horizontal(|ui| {
            for tab in valid_tabs {
                if ui.selectable_label(state.active_tab == tab, tab.label()).clicked() {
                    state.active_tab = tab;
                }
            }
        });
        ui.separator();

        // Scrollable Body for Active Tab
        let tab_res = egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| match state.active_tab {
            VspTab::Gen => render_gen_tab(ui, state),
            VspTab::XForm => render_xform_tab(ui, state),
            VspTab::Mass => render_mass_tab(ui, state),
            VspTab::Sub => render_sub_tab(ui, state),
            VspTab::Design => render_design_tab(ui, state),
            VspTab::XSec => render_xsec_tab(ui, state),
            VspTab::Skinning => render_skinning_tab(ui, state),
            VspTab::Modify => render_modify_tab(ui, state),
            VspTab::Plan => render_plan_tab(ui, state),
            VspTab::Sect => render_sect_tab(ui, state),
            VspTab::Anthropometric => render_anthropometric_tab(ui, state),
            VspTab::Pose => render_pose_tab(ui, state),
            VspTab::Blade => render_blade_tab(ui, state),
            VspTab::Motion => render_motion_tab(ui, state),
            VspTab::More => render_more_tab(ui, state),
            VspTab::Bogie => render_bogie_tab(ui, state),
            VspTab::Tire => render_tire_tab(ui, state),
            VspTab::Retract => render_retract_tab(ui, state),
            VspTab::Orient => render_orient_tab(ui, state),
            VspTab::Routing => render_routing_tab(ui, state),
            VspTab::FinSet => render_finset_tab(ui, state),
            VspTab::Planform => render_planform_tab(ui, state),
            VspTab::Section => render_section_tab(ui, state),
            VspTab::Clone => render_clone_tab(ui, state),
            VspTab::Parameters => render_parameters_tab(ui, state),
        });

        if tab_res.inner_rect.is_positive() && state.added && *user_action == VspPanelAction::None && ui.ctx().input(|i| i.pointer.any_released() || i.key_pressed(egui::Key::Enter)) {
            *user_action = VspPanelAction::Add;
        }
    });
}

fn render_gen_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Name & Color", |ui| {
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut state.fuselage_name);
        });
        ui.horizontal(|ui| {
            ui.label("Color");
            ui.color_edit_button_srgb(&mut state.color_rgb);
        });
        ui.horizontal(|ui| {
            ui.label("Material");
            ui.text_edit_singleline(&mut state.material);
            if ui.button("Custom").clicked() {}
        });
        ui.label(egui::RichText::new("Material list is populated by the active vehicle.").size(10.0).color(Color32::from_gray(130)));
    });

    ui.collapsing("Tessellation", |ui| {
        ui.horizontal(|ui| {
            ui.label("Num_U");
            ui.add(egui::Slider::new(&mut state.num_u, 1..=100));
        });
        ui.horizontal(|ui| {
            ui.label("Num_W");
            ui.add(egui::Slider::new(&mut state.num_w, 1..=100));
        });
    });

    ui.collapsing("CFDMesh Negative Volume", |ui| {
        ui.checkbox(&mut state.negative_volume, "Negative Volume");
    });

    ui.collapsing("Set Export/Analysis", |ui| {
        egui::ScrollArea::vertical().max_height(100.0).show(ui, |ui| {
            for (i, shown) in state.export_set.iter_mut().enumerate() {
                let label = if i == 0 { "Shown".to_string() } else if i == 1 { "Not_Shown".to_string() } else { format!("Set_{}", i - 2) };
                ui.checkbox(shown, label);
            }
        });
        ui.label(egui::RichText::new("OpenVSP populates this list from the active vehicle's sets.").size(10.0).color(Color32::from_gray(130)));
    });

    ui.collapsing("Attributes", |ui| {
        ui.label("Attribute Editor for the selected geometry.");
    });
}

fn render_xform_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Transforms", |ui| {
        ui.horizontal(|ui| {
            ui.label("Coord System");
            ui.selectable_value(&mut state.coord_system_abs, false, "Rel");
            ui.selectable_value(&mut state.coord_system_abs, true, "Abs");
        });
        ui.horizontal(|ui| { ui.label("XLoc"); ui.add(egui::DragValue::new(&mut state.x_loc).speed(0.01)); });
        ui.horizontal(|ui| { ui.label("YLoc"); ui.add(egui::DragValue::new(&mut state.y_loc).speed(0.01)); });
        ui.horizontal(|ui| { ui.label("ZLoc"); ui.add(egui::DragValue::new(&mut state.z_loc).speed(0.01)); });
        ui.horizontal(|ui| { ui.label("XRot"); ui.add(egui::DragValue::new(&mut state.x_rot).speed(0.1)); });
        ui.horizontal(|ui| { ui.label("YRot"); ui.add(egui::DragValue::new(&mut state.y_rot).speed(0.1)); });
        ui.horizontal(|ui| { ui.label("ZRot"); ui.add(egui::DragValue::new(&mut state.z_rot).speed(0.1)); });
        ui.horizontal(|ui| { ui.label("Rot Origin(X)"); ui.add(egui::DragValue::new(&mut state.rot_origin_x).speed(0.01)); });
    });

    ui.collapsing("Flip", |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut state.flip_xy, "XY");
            ui.checkbox(&mut state.flip_xz, "XZ");
            ui.checkbox(&mut state.flip_yz, "YZ");
        });
    });

    ui.collapsing("Symmetry", |ui| {
        ui.horizontal(|ui| {
            ui.label("About");
            ui.label(&state.fuselage_name);
            if ui.button("Attach").clicked() {}
            if ui.button("Object").clicked() {}
        });
        ui.horizontal(|ui| {
            ui.label("Planar");
            ui.checkbox(&mut state.sym_xy, "XY");
            ui.checkbox(&mut state.sym_xz, "XZ");
            ui.checkbox(&mut state.sym_yz, "YZ");
        });
        ui.horizontal(|ui| {
            ui.label("Axial");
            ui.selectable_value(&mut state.axial_sym, 0, "None");
            ui.selectable_value(&mut state.axial_sym, 1, "X");
            ui.selectable_value(&mut state.axial_sym, 2, "Y");
            ui.selectable_value(&mut state.axial_sym, 3, "Z");
        });
        ui.horizontal(|ui| {
            ui.label("N");
            ui.add(egui::Slider::new(&mut state.axial_n, 1..=10));
        });
    });

    ui.collapsing("Scale Factor", |ui| {
        ui.horizontal(|ui| {
            ui.label("Scale");
            ui.add(egui::DragValue::new(&mut state.scale_factor).speed(0.001));
            if ui.button("Reset").clicked() { state.scale_factor = 1.0; }
            if ui.button("Accept").clicked() {}
        });
    });

    ui.collapsing("Attach To Parent", |ui| {
        ui.label(egui::RichText::new("Attach parameters activate when component has an attached parent.").size(10.0).color(Color32::from_gray(130)));
    });
}

fn render_mass_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Volume-Based Mass Properties", |ui| {
        ui.horizontal(|ui| { ui.label("Density"); ui.add(egui::DragValue::new(&mut state.density)); });
        ui.horizontal(|ui| { ui.label("Priority"); ui.add(egui::DragValue::new(&mut state.priority)); });
    });

    ui.collapsing("OML-Based Mass Properties", |ui| {
        ui.checkbox(&mut state.include_thin_shell, "Include Thin Shell");
        ui.horizontal(|ui| { ui.label("Mass/Area"); ui.add(egui::DragValue::new(&mut state.mass_per_area)); });
    });

    ui.collapsing("Specified Mass Properties", |ui| {
        ui.checkbox(&mut state.specified_mass, "Specified Mass");
        if state.specified_mass {
            ui.horizontal(|ui| { ui.label("Mass"); ui.add(egui::DragValue::new(&mut state.mass_val)); });
            ui.horizontal(|ui| { ui.label("X CG"); ui.add(egui::DragValue::new(&mut state.x_cg)); });
            ui.horizontal(|ui| { ui.label("Y CG"); ui.add(egui::DragValue::new(&mut state.y_cg)); });
            ui.horizontal(|ui| { ui.label("Z CG"); ui.add(egui::DragValue::new(&mut state.z_cg)); });
            ui.horizontal(|ui| { ui.label("Ixx"); ui.add(egui::DragValue::new(&mut state.ixx)); });
            ui.horizontal(|ui| { ui.label("Iyy"); ui.add(egui::DragValue::new(&mut state.iyy)); });
            ui.horizontal(|ui| { ui.label("Izz"); ui.add(egui::DragValue::new(&mut state.izz)); });
        }
    });

    ui.collapsing("Mass Properties Output", |ui| {
        ui.label("Mass & inertia summary parameters calculated for active vehicle assembly.");
    });
}

fn render_sub_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Sub-Surface List & Modeling", |ui| {
        ui.horizontal(|ui| {
            if ui.button("<<").clicked() {}
            if ui.button("<").clicked() {}
            if ui.button(">").clicked() {}
            if ui.button(">>").clicked() {}
        });
        ui.horizontal(|ui| {
            if ui.button("Add SubSurface").clicked() {
                state.sub_items.push(SubSurfaceItem {
                    name: format!("SubSurface_{}", state.sub_items.len() + 1),
                    sub_type: "Line".into(),
                    surf: "ALL".into(),
                    selected: false,
                });
            }
            if ui.button("Delete").clicked() {
                state.sub_items.retain(|i| !i.selected);
            }
        });
        for item in &mut state.sub_items {
            ui.horizontal(|ui| {
                ui.checkbox(&mut item.selected, "");
                ui.text_edit_singleline(&mut item.name);
                ui.label(&item.sub_type);
            });
        }
    });

    ui.collapsing("Placement & Subsurface Properties", |ui| {
        ui.label("Placement U, V, Tessellation and boundary properties for active subsurfaces.");
    });
}

fn render_design_tab(ui: &mut Ui, state: &mut VspPanelState) {
    match state.active_component {
        VspComponentKind::Pod => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Length");
                    ui.add(egui::Slider::new(&mut state.design_length, 1.0..=200.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Diameter");
                    ui.add(egui::Slider::new(&mut state.ellipse_width, 0.1..=50.0));
                });
            });
        }
        VspComponentKind::Ellipsoid => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Radius X");
                    ui.add(egui::Slider::new(&mut state.ellipse_width, 0.1..=50.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Radius Y");
                    ui.add(egui::Slider::new(&mut state.ellipse_height, 0.1..=50.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Radius Z");
                    ui.add(egui::Slider::new(&mut state.circle_diameter, 0.1..=50.0));
                });
            });
        }
        VspComponentKind::BodyOfRevolution => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Length");
                    ui.add(egui::Slider::new(&mut state.design_length, 1.0..=200.0));
                });
            });
            ui.collapsing("Flowthrough Control", |ui| {
                ui.label("Flowthrough Area & Mass Flow Rate controls");
            });
            ui.collapsing("Tessellation Control", |ui| {
                ui.horizontal(|ui| { ui.label("Num_U"); ui.add(egui::Slider::new(&mut state.num_u, 1..=100)); });
                ui.horizontal(|ui| { ui.label("Num_W"); ui.add(egui::Slider::new(&mut state.num_w, 1..=100)); });
            });
        }
        VspComponentKind::Prop => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Preset");
                    ui.text_edit_singleline(&mut state.prop_preset);
                });
                ui.horizontal(|ui| {
                    ui.label("Diameter");
                    ui.add(egui::Slider::new(&mut state.prop_diameter, 0.1..=20.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Blades");
                    ui.add(egui::Slider::new(&mut state.prop_blades, 1..=12));
                });
            });
            ui.collapsing("Prop / Rotor Metrics", |ui| {
                ui.label("Blade Direction Marker, Advance Ratio, Thrust & Power Metrics");
            });
        }
        VspComponentKind::Gear => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Gear Configuration");
                    ui.selectable_value(&mut state.gear_config, 0, "Main");
                    ui.selectable_value(&mut state.gear_config, 1, "Nose");
                    ui.selectable_value(&mut state.gear_config, 2, "Tail");
                });
            });
            ui.collapsing("Ground Plane Representation", |ui| {
                ui.label("Ground Plane & Contact Point parameters");
            });
        }
        VspComponentKind::Conformal => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("U Trim Min");
                    ui.add(egui::Slider::new(&mut state.conformal_u_trim[0], 0.0..=1.0));
                });
                ui.horizontal(|ui| {
                    ui.label("U Trim Max");
                    ui.add(egui::Slider::new(&mut state.conformal_u_trim[1], 0.0..=1.0));
                });
                ui.label("U Trim Tip Treatment, V Trim, Wing Trim, Side Trim");
            });
        }
        VspComponentKind::Auxiliary => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Fragment Dimensions");
                    ui.add(egui::Slider::new(&mut state.aux_frag_dim, 0.1..=20.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Spread Risk Angle");
                    ui.add(egui::Slider::new(&mut state.aux_spread_risk_deg, 0.0..=90.0));
                });
                ui.label("Release Point, Blade Model, Tire Contact, Side/Center Spray, Cone Alignment");
            });
        }
        VspComponentKind::Cobra => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Nose Length");
                    ui.add(egui::Slider::new(&mut state.cobra_nose_len, 0.1..=50.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Aft Length");
                    ui.add(egui::Slider::new(&mut state.cobra_aft_len, 0.1..=100.0));
                });
            });
        }
        VspComponentKind::MdcBod => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Body Length");
                    ui.add(egui::Slider::new(&mut state.mdc_body_len, 1.0..=100.0));
                });
                ui.label("Nose, Centerbody, Aft Body, Base parameters");
            });
        }
        VspComponentKind::MdcProtub => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Placement Ratio");
                    ui.add(egui::Slider::new(&mut state.mdc_protub_placement, 0.0..=1.0));
                });
                ui.label("Protuberance & Member parameters");
            });
        }
        VspComponentKind::MdcInlet => {
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Diverter Height");
                    ui.add(egui::Slider::new(&mut state.mdc_inlet_diverter_ht, 0.01..=2.0));
                });
                ui.label("Inlet Placement, Diverter, Station 1…N parameters");
            });
        }
        _ => {
            if ui.button("Convert to Stack").clicked() {}
            ui.collapsing("Design", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Length");
                    ui.add(egui::Slider::new(&mut state.design_length, 1.0..=200.0));
                });
            });

            ui.collapsing("Design Policy", |ui| {
                ui.horizontal(|ui| {
                    ui.label("XSec Order");
                    ui.selectable_value(&mut state.xsec_order, 0, "MONOTONIC");
                    ui.selectable_value(&mut state.xsec_order, 1, "LOOP");
                    ui.selectable_value(&mut state.xsec_order, 2, "FREE");
                });
            });

            ui.collapsing("Tip Treatment", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Nose Cap");
                    ui.text_edit_singleline(&mut state.nose_cap_type);
                });
                ui.horizontal(|ui| {
                    ui.label("Tail Cap");
                    ui.text_edit_singleline(&mut state.tail_cap_type);
                });
                ui.horizontal(|ui| {
                    ui.label("Cap Tess");
                    ui.add(egui::Slider::new(&mut state.cap_tess, 1..=10));
                });
                ui.label("XSec, Insert, XSec editing, Skinning, Blending");
            });
        }
    }
}

fn render_xsec_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Cross Section", |ui| {
        ui.horizontal(|ui| {
            let max_idx = state.xsec_types.len().saturating_sub(1);
            if ui.button("<<").clicked() { state.xsec_index = 0; }
            if ui.button("<").clicked() { if state.xsec_index > 0 { state.xsec_index -= 1; } }
            ui.label(format!("Idx: {}", state.xsec_index));
            if ui.button(">").clicked() { if state.xsec_index < max_idx { state.xsec_index += 1; } }
            if ui.button(">>").clicked() { state.xsec_index = max_idx; }
        });
        ui.horizontal(|ui| {
            if ui.button("Insert").clicked() { state.xsec_types.push("ELLIPSOID".into()); }
            if ui.button("Cut").clicked() {}
            if ui.button("Copy").clicked() {}
            if ui.button("Paste").clicked() {}
        });
        let cur_type = state.xsec_types.get(state.xsec_index).cloned().unwrap_or_else(|| "POINT".into());
        ui.horizontal(|ui| {
            ui.label("Type:");
            ui.label(egui::RichText::new(&cur_type).strong());
        });
        ui.horizontal(|ui| {
            if ui.button("POINT").clicked() { set_xsec_type(state, "POINT"); }
            if ui.button("CIRCLE").clicked() { set_xsec_type(state, "CIRCLE"); }
            if ui.button("ELLIPSOID").clicked() { set_xsec_type(state, "ELLIPSOID"); }
            if ui.button("EDIT_CURVE").clicked() { set_xsec_type(state, "EDIT_CURVE"); }
        });
    });

    ui.collapsing("Curve Parameters", |ui| {
        let cur_type = state.xsec_types.get(state.xsec_index).cloned().unwrap_or_else(|| "POINT".into());
        match cur_type.as_str() {
            "CIRCLE" => {
                ui.horizontal(|ui| {
                    ui.label("Diameter");
                    ui.add(egui::Slider::new(&mut state.circle_diameter, 0.1..=50.0));
                });
            }
            "ELLIPSOID" | "ELLIPSE" => {
                ui.horizontal(|ui| {
                    ui.label("Width");
                    ui.add(egui::Slider::new(&mut state.ellipse_width, 0.1..=50.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Height");
                    ui.add(egui::Slider::new(&mut state.ellipse_height, 0.1..=50.0));
                });
            }
            "EDIT_CURVE" => {
                ui.checkbox(&mut state.edit_curve_active, "Show Edit Curve Canvas");
            }
            _ => {
                ui.label(format!("{cur_type} shape parameters"));
            }
        }
    });

    if state.edit_curve_active {
        ui.separator();
        ui.heading("Edit Curve Controls");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut state.edit_curve_sub, true, "Curve");
            ui.selectable_value(&mut state.edit_curve_sub, false, "Display");
        });

        let (resp, painter) = ui.allocate_painter(vec2(ui.available_width(), 160.0), egui::Sense::drag());
        let rect = resp.rect;
        painter.rect_filled(rect, 4.0, Color32::from_gray(25));
        painter.rect_stroke(rect, 4.0, Stroke::new(1.0, Color32::from_gray(70)), StrokeKind::Inside);

        let center = rect.center();
        painter.line_segment([Pos2::new(rect.min.x, center.y), Pos2::new(rect.max.x, center.y)], Stroke::new(1.0, Color32::from_gray(60)));
        painter.line_segment([Pos2::new(center.x, rect.min.y), Pos2::new(center.x, rect.max.y)], Stroke::new(1.0, Color32::from_gray(60)));

        let points = [
            Pos2::new(center.x - 60.0, center.y),
            Pos2::new(center.x - 30.0, center.y - 40.0),
            Pos2::new(center.x + 30.0, center.y - 40.0),
            Pos2::new(center.x + 60.0, center.y),
        ];
        painter.line_segment([points[0], points[1]], Stroke::new(1.0, Color32::GRAY));
        painter.line_segment([points[2], points[3]], Stroke::new(1.0, Color32::GRAY));
        for pt in &points {
            painter.circle_filled(*pt, 4.0, Color32::GREEN);
        }
        painter.text(rect.min + vec2(8.0, 8.0), Align2::LEFT_TOP, "2D XY Fuselage Cross-Section Canvas", FontId::proportional(12.0), Color32::WHITE);
    }
}

fn set_xsec_type(state: &mut VspPanelState, t: &str) {
    if state.xsec_index < state.xsec_types.len() {
        state.xsec_types[state.xsec_index] = t.to_string();
    }
}

fn render_skinning_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Skin Cross Section", |ui| {
        ui.horizontal(|ui| {
            if ui.button("<<").clicked() {}
            if ui.button("<").clicked() {}
            ui.label(format!("Index: {}", state.xsec_index));
            if ui.button(">").clicked() {}
            if ui.button(">>").clicked() {}
        });
    });

    ui.collapsing("Skinning Control", |ui| {
        if ui.button("Clear Skinning For XSec").clicked() {}
        if ui.button("Clear Skinning For Entire Stack").clicked() {}
    });

    ui.horizontal(|ui| {
        ui.selectable_value(&mut state.skinning_is_sides, true, "Sides");
        ui.selectable_value(&mut state.skinning_is_sides, false, "Spines");
    });

    if state.skinning_is_sides {
        ui.collapsing("Top Side (Cyan)", |ui| {
            ui.horizontal(|ui| {
                ui.label("Angle");
                ui.add(egui::Slider::new(&mut state.top_angle, -90.0..=90.0));
            });
            ui.horizontal(|ui| {
                ui.label("Strength");
                ui.add(egui::Slider::new(&mut state.top_strength, 0.0..=5.0));
            });
        });
        ui.collapsing("Right Side (Yellow)", |ui| {
            ui.label("Right side enforcement & vector controls");
        });
        ui.collapsing("Bottom Side (Magenta)", |ui| {
            ui.label("Bottom side enforcement & vector controls");
        });
        ui.collapsing("Left Side (Green)", |ui| {
            ui.label("Left side enforcement & vector controls");
        });
    } else {
        ui.label("Spines table & parameters");
    }
}

fn render_modify_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Chevron", |ui| {
        ui.horizontal(|ui| {
            ui.label("Type");
            ui.selectable_value(&mut state.chevron_type, 0, "NONE");
            ui.selectable_value(&mut state.chevron_type, 1, "PARTIAL");
            ui.selectable_value(&mut state.chevron_type, 2, "FULL");
        });
        ui.horizontal(|ui| {
            ui.label("Number");
            ui.add(egui::Slider::new(&mut state.chevron_num, 1..=32));
        });
    });

    ui.collapsing("Waveform & Extents", |ui| {
        ui.horizontal(|ui| {
            ui.label("% On");
            ui.add(egui::Slider::new(&mut state.wave_on, 0.0..=100.0));
        });
        ui.horizontal(|ui| {
            ui.label("% Off");
            ui.add(egui::Slider::new(&mut state.wave_off, 0.0..=100.0));
        });
    });

    ui.collapsing("Quadrant Shaping", |ui| {
        ui.label("Top, Right, Bottom, Left quadrant amplitude, angle and slew controls");
    });
}

fn render_plan_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Total Planform", |ui| {
        ui.horizontal(|ui| {
            ui.label("Span");
            ui.add(egui::Slider::new(&mut state.wing_span, 1.0..=100.0));
        });
        ui.horizontal(|ui| {
            ui.label("Area");
            ui.add(egui::Slider::new(&mut state.wing_area, 1.0..=500.0));
        });
        ui.horizontal(|ui| {
            ui.label("Aspect Ratio");
            ui.add(egui::Slider::new(&mut state.wing_aspect_ratio, 0.5..=30.0));
        });
    });

    ui.collapsing("Tip Treatment & Root Incidence", |ui| {
        ui.horizontal(|ui| {
            ui.label("Root Chord");
            ui.add(egui::Slider::new(&mut state.root_chord, 0.1..=20.0));
        });
        ui.horizontal(|ui| {
            ui.label("Tip Chord");
            ui.add(egui::Slider::new(&mut state.tip_chord, 0.1..=20.0));
        });
        ui.label("Tessellation Control & Wing Loft Control");
    });
}

fn render_sect_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Wing Section & Planform", |ui| {
        ui.horizontal(|ui| {
            ui.label("Sweep (deg)");
            ui.add(egui::Slider::new(&mut state.sweep_deg, -45.0..=60.0));
        });
        ui.horizontal(|ui| {
            ui.label("Twist (deg)");
            ui.add(egui::Slider::new(&mut state.twist_deg, -20.0..=20.0));
        });
        ui.horizontal(|ui| {
            ui.label("Dihedral (deg)");
            ui.add(egui::Slider::new(&mut state.dihedral_deg, -30.0..=45.0));
        });
    });
    ui.collapsing("Interpolated XSecs", |ui| {
        ui.label("Interpolated section planform, sweep and twist controls");
    });
}

fn render_anthropometric_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Representation & Units", |ui| {
        ui.horizontal(|ui| {
            ui.label("Representation");
            ui.selectable_value(&mut state.human_representation, 0, "Surface");
            ui.selectable_value(&mut state.human_representation, 1, "Wireframe");
            ui.selectable_value(&mut state.human_representation, 2, "Solids");
        });
        ui.horizontal(|ui| {
            ui.label("Units");
            ui.selectable_value(&mut state.human_units, 0, "Metric (cm)");
            ui.selectable_value(&mut state.human_units, 1, "Imperial (in)");
        });
    });

    ui.collapsing("Anthropometric Dimensions", |ui| {
        ui.horizontal(|ui| {
            ui.label("Stature");
            ui.add(egui::Slider::new(&mut state.stature, 100.0..=220.0));
        });
        ui.horizontal(|ui| {
            ui.label("Sitting Height");
            ui.add(egui::Slider::new(&mut state.sitting_height, 50.0..=120.0));
        });
        ui.horizontal(|ui| {
            ui.label("Shoulder Width");
            ui.add(egui::Slider::new(&mut state.shoulder_width, 25.0..=70.0));
        });
    });
}

fn render_pose_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Pose & Method", |ui| {
        ui.horizontal(|ui| {
            ui.label("Preset Pose");
            ui.selectable_value(&mut state.pose_preset, 0, "Standing");
            ui.selectable_value(&mut state.pose_preset, 1, "Sitting");
            ui.selectable_value(&mut state.pose_preset, 2, "Pilot");
        });
    });
    ui.collapsing("Joint Angles", |ui| {
        ui.label("Torso, Head, Limbs FK & IK joint controls");
    });
}

fn render_blade_tab(ui: &mut Ui, _state: &mut VspPanelState) {
    ui.collapsing("Blade Curve Editor", |ui| {
        ui.label("Interactive 2D Curve Editor for Chord, Twist, Sweep, and Rake over span.");
    });
}

fn render_motion_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Rotation & Motion Controls", |ui| {
        ui.horizontal(|ui| {
            ui.label("RPM");
            ui.add(egui::Slider::new(&mut state.prop_rpm, 0.0..=10000.0));
        });
        ui.horizontal(|ui| {
            ui.label("Blade Pitch (deg)");
            ui.add(egui::Slider::new(&mut state.prop_blade_pitch, -30.0..=90.0));
        });
        ui.label("Flap, Lag, Feather and Folding motion parameters.");
    });
}

fn render_more_tab(ui: &mut Ui, _state: &mut VspPanelState) {
    ui.collapsing("More Prop Controls", |ui| {
        ui.label("Blade Spacing, Tip Treatment, and Tessellation Control parameters.");
    });
}

fn render_bogie_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Bogie Parameters", |ui| {
        ui.horizontal(|ui| {
            ui.label("Steering Angle");
            ui.add(egui::Slider::new(&mut state.steering_angle, -90.0..=90.0));
        });
        ui.horizontal(|ui| {
            ui.label("Suspension Travel");
            ui.add(egui::Slider::new(&mut state.suspension_travel, 0.0..=2.0));
        });
    });
}

fn render_tire_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Tire & Rim Parameters", |ui| {
        ui.horizontal(|ui| {
            ui.label("Tire Diameter");
            ui.add(egui::Slider::new(&mut state.tire_diameter, 0.1..=3.0));
        });
        ui.horizontal(|ui| {
            ui.label("Rim Diameter");
            ui.add(egui::Slider::new(&mut state.rim_diameter, 0.05..=2.0));
        });
        ui.label("Shoulder & Static Loaded Radius parameters.");
    });
}

fn render_retract_tab(ui: &mut Ui, _state: &mut VspPanelState) {
    ui.collapsing("Retraction Motion", |ui| {
        ui.label("Transforms, Attach To Parent, Intermediate Position, Primary Motion, Trunnion Point/Axis, Knee, Wrist.");
    });
}

fn render_orient_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Orient Base & Axis", |ui| {
        ui.horizontal(|ui| {
            ui.label("Hinge Axis");
            ui.selectable_value(&mut state.hinge_axis, 0, "X Axis");
            ui.selectable_value(&mut state.hinge_axis, 1, "Y Axis");
            ui.selectable_value(&mut state.hinge_axis, 2, "Z Axis");
        });
        ui.label("Rotations or Vectors, Reference Vector controls.");
    });
}

fn render_routing_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Length-Based Mass & Routing Points", |ui| {
        ui.horizontal(|ui| {
            ui.label("Mass / Unit Length");
            ui.add(egui::DragValue::new(&mut state.routing_mass_per_len));
        });
        ui.horizontal(|ui| {
            ui.label("Outer Diameter");
            ui.add(egui::DragValue::new(&mut state.routing_outer_diam));
        });
        ui.label("Parent, Coordinate, Offset, Corner Radius, and Results parameters.");
    });
}

fn render_finset_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Fin Set Configuration", |ui| {
        ui.horizontal(|ui| {
            ui.label("Panels");
            ui.add(egui::Slider::new(&mut state.mdc_fin_panels, 1..=8));
        });
        ui.horizontal(|ui| {
            ui.label("Root Chord");
            ui.add(egui::Slider::new(&mut state.mdc_fin_root_chord, 0.1..=10.0));
        });
    });
}

fn render_planform_tab(ui: &mut Ui, _state: &mut VspPanelState) {
    ui.collapsing("Planform Stations & Flap", |ui| {
        ui.label("Span Stations, Segment from Previous Station, Station, Flap settings.");
    });
}

fn render_section_tab(ui: &mut Ui, _state: &mut VspPanelState) {
    ui.collapsing("Fin Section Type", |ui| {
        ui.label("HEX and ARC, NACA, USER cross-section options.");
    });
}

fn render_clone_tab(ui: &mut Ui, state: &mut VspPanelState) {
    ui.collapsing("Clone Settings", |ui| {
        ui.horizontal(|ui| {
            ui.label("Original");
            ui.text_edit_singleline(&mut state.clone_original_name);
        });
        ui.checkbox(&mut state.clone_copy_trans, "Copy Transformation");
        ui.checkbox(&mut state.clone_copy_color, "Copy Color and Material");
        ui.checkbox(&mut state.clone_copy_mass, "Copy Mass Properties");
        ui.label("Joint & Rotor settings.");
    });
}

fn render_parameters_tab(ui: &mut Ui, state: &mut VspPanelState) {
    let script_name = state.active_component.display_name();
    ui.collapsing("Script-Defined Parameters", |ui| {
        ui.label(egui::RichText::new(format!("Loaded custom script: {script_name}.vsppart")).strong());
        ui.horizontal(|ui| {
            ui.label("Parameter 1");
            ui.add(egui::Slider::new(&mut state.custom_param_1, 0.1..=500.0));
        });
        ui.horizontal(|ui| {
            ui.label("Parameter 2");
            ui.add(egui::Slider::new(&mut state.custom_param_2, 0.1..=500.0));
        });
        ui.horizontal(|ui| {
            ui.label("Parameter 3");
            ui.add(egui::Slider::new(&mut state.custom_param_3, 0.1..=500.0));
        });
    });
}
