//! Docked right-side Task Panels for simulation materials, meshing, and solving.
//!
//! Uses TANIT's standard [`ui_kit::Panel`] and [`ToolHost`] container docked at `Side::Right`
//! under the View Cube so every simulation option window matches, behaves, moves, and docks
//! identically to native TANIT modeling dialogs.

use tanit_engine::doc::sim_study::{BlastEquationModel, CfdFlowRegime, CfdTurbulenceModel, ConstraintKind, DynamicEventKind, LoadKind};
use tanit_theme::Tokens;
use tanit_ui_kit::BackingTooltipExt as _;

use crate::SolveApp;
use crate::sim::materials;
use crate::sim::mesher::MeshBackend;
use crate::sim::param_help;
use crate::sim::solver::SolverBackend;
use crate::sim::{LoadDirMode, ResultComponent, ResultDisplayMode};
use crate::tool_form::host::{SecondaryAction, ToolActions, ToolHeader, ToolHost};
use crate::ui_kit;

/// Which simulation task panel is currently docked open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimTaskPanel {
    Material,
    MaterialEditor,
    Constraint,
    Load,
    Mesher,
    Solver,
    CfdSolver,
    OpenCourant,
    ShowResult,
    ResultPipeline,
    SolverData,
}

/// Selected analysis type shown in the Solver Task Panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SolverAnalysisType {
    #[default]
    Static,
    ModalFrequency,
    Thermal,
    ExplicitDynamic,
}

impl SolverAnalysisType {
    pub const ALL: [Self; 4] = [Self::Static, Self::ModalFrequency, Self::Thermal, Self::ExplicitDynamic];

    fn index(self) -> usize {
        match self {
            Self::Static => 0,
            Self::ModalFrequency => 1,
            Self::Thermal => 2,
            Self::ExplicitDynamic => 3,
        }
    }

    fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Self::Static)
    }
}

/// Draw the active simulation option window docked on the right side under the View Cube,
/// plus the floating Histogram, Solver Data table, and bottom-right Out-of-Date suggestion card.
pub fn draw(app: &mut SolveApp, ctx: &egui::Context) {
    crate::sim::poll_background_job(app, ctx);
    draw_stale_geometry_toast(app, ctx);
    if app.sim.show_histogram && app.dialog.is_none() {
        draw_histogram_window(app, ctx);
    }
    if app.sim.show_solver_data_window && app.dialog.is_none() {
        draw_solver_data_window(app, ctx);
    }
    let Some(panel) = app.sim.open_panel else {
        return;
    };
    if app.dialog.is_some() {
        return;
    }

    let vp = crate::agent_chat::tool_space(app, crate::shell::content_rect(app, app.viewport.rect.unwrap_or_else(|| ctx.content_rect())));
    if !vp.is_finite() || !vp.is_positive() {
        return;
    }
    let placement = crate::shell::editor_space(app, vp);
    let editor_width = (placement.width() * 0.78).clamp(720.0, 1050.0).min(placement.width() - 40.0);
    let editor_margin_x = ((placement.width() - editor_width) / 2.0).max(0.0);
    let side = if panel == SimTaskPanel::MaterialEditor { crate::frame::Side::Left } else { crate::frame::Side::Right };
    let top = crate::shell::panel_top(app, placement, placement.bottom(), side);
    let docked = if panel == SimTaskPanel::MaterialEditor {
        egui::pos2(placement.min.x + editor_margin_x, placement.min.y + 12.0)
    } else {
        egui::pos2(side.anchor_x(placement), top)
    };
    let card_key = match panel {
        SimTaskPanel::Material => "sc_sim_material_panel",
        SimTaskPanel::MaterialEditor => "sc_sim_material_editor_panel",
        SimTaskPanel::Constraint => "sc_sim_constraint_panel",
        SimTaskPanel::Load => "sc_sim_load_panel",
        SimTaskPanel::Mesher => "sc_sim_mesher_panel",
        SimTaskPanel::Solver => "sc_sim_solver_panel",
        SimTaskPanel::CfdSolver => "sc_sim_cfd_solver_panel",
        SimTaskPanel::OpenCourant => "sc_sim_opencourant_panel",
        SimTaskPanel::ShowResult => "sc_sim_show_result_panel",
        SimTaskPanel::ResultPipeline => "sc_sim_pipeline_panel",
        SimTaskPanel::SolverData => "sc_sim_solver_data_panel",
    };
    let drag_key = card_key;
    let moved = crate::frame::dock_offset(ctx, drag_key);
    let drag_bounds = crate::shell::tool_drag_rect(app, vp);
    let anchor = crate::frame::offset_anchor(docked, moved, drag_bounds, side);
    let frame = ui_kit::Panel::feature_frame(ctx, app.ui.layout, side);

    let (cmd_id, title) = match panel {
        SimTaskPanel::Material => (
            match app.sim.material_group {
                crate::sim::SimMaterialGroup::NonLinear => "sim.non_linear_mechanical_material",
                crate::sim::SimMaterialGroup::Reinforced => "sim.reinforced_material",
                crate::sim::SimMaterialGroup::Solid => "sim.solid_material",
            },
            match app.sim.material_group {
                crate::sim::SimMaterialGroup::NonLinear => "Non-Linear Mechanical Material",
                crate::sim::SimMaterialGroup::Reinforced => "Reinforced Material (Concrete)",
                crate::sim::SimMaterialGroup::Solid => "Solid Material",
            },
        ),
        SimTaskPanel::MaterialEditor => ("sim.material_editor", "Material Editor"),
        SimTaskPanel::Constraint => (
            match app.sim.constraint_draft.kind {
                ConstraintKind::Displacement => "sim.displacement_bc",
                ConstraintKind::RigidBody => "sim.rigid_body_constraint",
                ConstraintKind::Spring => "sim.spring_bc",
                ConstraintKind::FlowInlet | ConstraintKind::FlowVelocity => "sim.flow_inlet_bc",
                ConstraintKind::FlowOutlet => "sim.flow_outlet_bc",
                ConstraintKind::FlowWall => "sim.flow_wall_bc",
                ConstraintKind::InitialVelocity => "sim.dynamic_initial_velocity",
                ConstraintKind::RigidWallImpact => "sim.dynamic_rigid_wall",
                _ => "sim.fixed_bc",
            },
            if app.sim.constraint_draft.editing_id.is_some() { "Edit Constraint" } else { "Constraint" },
        ),
        SimTaskPanel::Load => (
            match app.sim.load_draft.kind {
                LoadKind::Pressure => "sim.pressure_load",
                LoadKind::Gravity => "sim.gravity_load",
                LoadKind::Centrifugal => "sim.centrifugal_load",
                LoadKind::HeatFlux => "sim.heat_flux_load",
                LoadKind::BodyHeatSource => "sim.body_heat_source",
                LoadKind::CurrentDensity => "sim.current_density_bc",
                LoadKind::BlastWave => "sim.dynamic_explosion_load",
                LoadKind::ImpactImpulse | LoadKind::DynamicAcceleration => "sim.dynamic_crash_event",
                LoadKind::Force => "sim.force_load",
            },
            if app.sim.load_draft.editing_id.is_some() { "Edit Load" } else { "Load" },
        ),
        SimTaskPanel::Mesher => (
            app.sim.mesher_backend.command_id(),
            match app.sim.mesher_backend {
                MeshBackend::Netgen => "Netgen Mesh Parameters",
                MeshBackend::Gmsh => "Gmsh Mesh Parameters",
                MeshBackend::Mock => "Mesh Parameters",
            },
        ),
        SimTaskPanel::Solver => (
            app.sim.solver_backend.command_id(),
            match app.sim.solver_backend {
                SolverBackend::Calculix => "CalculiX Solver",
                SolverBackend::Elmer => "Elmer Solver",
                SolverBackend::Mystran => "Mystran Solver",
                SolverBackend::Z88 => "Z88 Solver",
                SolverBackend::Cfd => "CFD Solver",
                SolverBackend::OpenCourant => "OpenCourant Explicit",
                SolverBackend::Su2 => "SU2 (CFD / FEM)",
                SolverBackend::Mock => "Simulation Solver",
            },
        ),
        SimTaskPanel::CfdSolver => ("sim.solver_cfd", "CFD Solver (Fluid Dynamics)"),
        SimTaskPanel::OpenCourant => ("sim.solver_opencourant", "OpenCourant Explicit Dynamics"),
        SimTaskPanel::ShowResult => ("sim.show_result", "Show Result"),
        SimTaskPanel::ResultPipeline => ("sim.post_pipeline_from_result", "Pipeline & Warp Options"),
        SimTaskPanel::SolverData => ("sim.display_mesh_info", "Solver Data (ccx_dat_file)"),
    };
    let spec = tanit_engine::find_command(cmd_id);
    let icon = spec.as_ref().map_or("sim", |s| s.icon);

    let job_panel = matches!(panel, SimTaskPanel::Mesher | SimTaskPanel::Solver | SimTaskPanel::CfdSolver | SimTaskPanel::OpenCourant);
    let job_running_here = job_panel && app.sim.job.running;

    let actions = if job_running_here {
        ToolActions { accept: Some("Kill Process"), cancel: "Cancel", secondary: None, valid: true, applying: false }
    } else {
        match panel {
            SimTaskPanel::Material => ToolActions {
                accept: Some("OK"),
                cancel: "Cancel",
                secondary: Some(SecondaryAction::ApplyAndContinue("Apply")),
                valid: !materials::catalog().is_empty(),
                applying: false,
            },
            SimTaskPanel::MaterialEditor => ToolActions {
                accept: Some("OK"),
                cancel: "Close",
                secondary: Some(SecondaryAction::ApplyAndContinue("Apply")),
                valid: true,
                applying: false,
            },
            SimTaskPanel::Constraint | SimTaskPanel::Load => ToolActions {
                accept: Some("OK"),
                cancel: "Cancel",
                secondary: Some(SecondaryAction::ApplyAndContinue("Apply")),
                valid: true,
                applying: false,
            },
            SimTaskPanel::Mesher => ToolActions {
                accept: Some("OK"),
                cancel: "Cancel",
                secondary: Some(SecondaryAction::ApplyAndContinue("Generate")),
                valid: true,
                applying: false,
            },
            SimTaskPanel::Solver => {
                let ready = crate::sim::overlay::active_study(app)
                    .is_some_and(|s| !s.materials.is_empty() && s.mesh_data.is_some() && !s.constraints.is_empty());
                ToolActions {
                    accept: Some("OK"),
                    cancel: "Cancel",
                    secondary: Some(SecondaryAction::ApplyAndContinue("Run")),
                    valid: ready,
                    applying: false,
                }
            }
            SimTaskPanel::CfdSolver => {
                let ready = crate::sim::overlay::active_study(app).is_some_and(|s| s.mesh_data.is_some() && !s.constraints.is_empty());
                ToolActions {
                    accept: Some("OK"),
                    cancel: "Cancel",
                    secondary: Some(SecondaryAction::ApplyAndContinue("Solve CFD")),
                    valid: ready,
                    applying: false,
                }
            }
            SimTaskPanel::OpenCourant => {
                let ready = crate::sim::overlay::active_study(app).is_some_and(|s| !s.materials.is_empty() && s.mesh_data.is_some());
                ToolActions {
                    accept: Some("OK"),
                    cancel: "Cancel",
                    secondary: Some(SecondaryAction::ApplyAndContinue("Solve Explicit")),
                    valid: ready,
                    applying: false,
                }
            }
            SimTaskPanel::ShowResult | SimTaskPanel::ResultPipeline => ToolActions {
                accept: Some("OK"),
                cancel: "Close",
                secondary: Some(SecondaryAction::ApplyAndContinue("Apply")),
                valid: true,
                applying: false,
            },
            SimTaskPanel::SolverData => ToolActions { accept: None, cancel: "Close", secondary: None, valid: true, applying: false },
        }
    };

    let default_w = match panel {
        SimTaskPanel::Material => 316.0,
        SimTaskPanel::MaterialEditor => 650.0,
        SimTaskPanel::Constraint | SimTaskPanel::Load => 306.0,
        SimTaskPanel::CfdSolver | SimTaskPanel::OpenCourant => 334.0,
        SimTaskPanel::ShowResult => 332.0,
        SimTaskPanel::ResultPipeline => 318.0,
        SimTaskPanel::SolverData => 380.0,
        SimTaskPanel::Mesher | SimTaskPanel::Solver => 320.0,
    };
    let max_w = if panel == SimTaskPanel::MaterialEditor { editor_width } else { (docked.x - drag_bounds.left()).max(crate::frame::DIALOG_MIN_W) };
    let desired_w = if panel == SimTaskPanel::MaterialEditor {
        editor_width
    } else if app.sim.panel_width > 0.0 {
        app.sim.panel_width
    } else {
        default_w
    };
    let width = if panel == SimTaskPanel::MaterialEditor { editor_width } else { crate::frame::DIALOG_MIN_W.max(desired_w).min(max_w) };
    let ui_panel = ui_kit::Panel::new(title, egui::Id::unique(card_key), anchor, drag_bounds, side, frame).width(width);
    let header = ToolHeader { icon, title };
    let host = ToolHost::new(ui_panel, header, actions, drag_key, moved, docked);

    let mut painted = false;
    let mut action = ui_kit::Action::None;
    let mut closed = false;
    let mut clear_mesh_clicked = false;
    let mut stop_clicked = false;

    let mut resize_dx = 0.0_f32;
    let mut resize_dy = 0.0_f32;

    let response = host.panel.window(ctx).show(ctx, |ui| {
        painted = ui.is_visible() && !ui.is_sizing_pass();
        let (did_close, did_action) = host.show(ui, None, |ui| {
            if job_running_here {
                draw_live_job_view(app, ui);
            } else {
                match panel {
                    SimTaskPanel::Material => draw_material_body(app, ui),
                    SimTaskPanel::MaterialEditor => crate::material_editor::draw_material_editor_body(app, ui),
                    SimTaskPanel::Constraint => draw_constraint_body(app, ui),
                    SimTaskPanel::Load => draw_load_body(app, ui),
                    SimTaskPanel::Mesher => {
                        clear_mesh_clicked = draw_mesher_body(app, ui);
                    }
                    SimTaskPanel::Solver => {
                        stop_clicked = draw_solver_body(app, ui);
                    }
                    SimTaskPanel::CfdSolver => {
                        stop_clicked = draw_cfd_solver_body(app, ui);
                    }
                    SimTaskPanel::OpenCourant => {
                        stop_clicked = draw_opencourant_body(app, ui);
                    }
                    SimTaskPanel::ShowResult => draw_show_result_body(app, ui),
                    SimTaskPanel::ResultPipeline => draw_pipeline_body(app, ui),
                    SimTaskPanel::SolverData => draw_solver_data_body(app, ui),
                }
            }
            ui_kit::ComputeStatus { text: None, busy: job_running_here, applying: false }
        });
        closed = did_close;
        action = did_action;

        // Edge resize handles (left edge adjusts width, bottom edge adjusts live log/panel height).
        let outer = ui.max_rect();
        let left_grip =
            egui::Rect::from_min_max(egui::pos2(outer.left() - 6.0, outer.top() + 8.0), egui::pos2(outer.left() + 4.0, outer.bottom() - 8.0));
        let left_resp = ui
            .interact(left_grip, egui::Id::unique(("sim_panel_resize_w", card_key)), egui::Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if left_resp.dragged() {
            resize_dx = left_resp.drag_delta().x;
        }
        let bottom_grip =
            egui::Rect::from_min_max(egui::pos2(outer.left() + 8.0, outer.bottom() - 4.0), egui::pos2(outer.right() - 8.0, outer.bottom() + 6.0));
        let bottom_resp = ui
            .interact(bottom_grip, egui::Id::unique(("sim_panel_resize_h", card_key)), egui::Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        if bottom_resp.dragged() {
            resize_dy = bottom_resp.drag_delta().y;
        }
    });

    if resize_dx != 0.0 {
        let base_w = if app.sim.panel_width > 0.0 { app.sim.panel_width } else { width };
        app.sim.panel_width = (base_w - resize_dx).clamp(crate::frame::DIALOG_MIN_W, max_w);
    }
    if resize_dy != 0.0 {
        let max_log_h = (drag_bounds.height() - 180.0).max(160.0);
        app.sim.panel_log_height = (app.sim.panel_log_height + resize_dy).clamp(120.0, max_log_h);
    }

    app.viewport.dialog_rect = response.filter(|_| painted).map(|r| r.response.rect);
    if let Some(r) = app.viewport.dialog_rect {
        crate::scenario::publish_rect("dialog:outer", r);
        crate::scenario::publish_target("dialog:card", r);
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.esc_handled = true;
        closed = true;
    }

    if clear_mesh_clicked {
        let _ = crate::sim::handle_command(app, "sim.clear_fem_mesh");
    }
    if stop_clicked {
        let _ = app.sim.job.cancel();
        app.set_status("Simulation cancelled.", false);
    }

    if job_running_here {
        if action == ui_kit::Action::Cancel {
            let _ = app.sim.job.cancel();
            app.set_status("Simulation cancelled.", false);
            return;
        }
        if action == ui_kit::Action::Ok {
            let _ = app.sim.job.force_kill();
            app.set_status("Process killed.", false);
            return;
        }
        if closed {
            // Header X / Esc only hides the panel; the background job keeps running.
            app.sim.open_panel = None;
            app.viewport.dialog_rect = None;
        }
        return;
    }

    if closed || action == ui_kit::Action::Cancel {
        app.sim.open_panel = None;
        app.viewport.dialog_rect = None;
        return;
    }

    if action != ui_kit::Action::None {
        let _ = apply_task_panel_action(app, panel, action);
    }
}

fn format_duration(secs: f32) -> String {
    let total = secs.max(0.0).round() as u64;
    if total >= 60 { format!("{}m {:02}s", total / 60, total % 60) } else { format!("{:.1}s", secs.max(0.0)) }
}

fn draw_live_job_view(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let job = &app.sim.job;
    let action_title = match job.kind {
        Some(crate::sim::SimJobKind::Mesh) => format!("Generating {} mesh…", job.label),
        Some(crate::sim::SimJobKind::Solve) => format!("Solving with {}…", job.label),
        None => format!("Running {}…", job.label),
    };
    ui_kit::text(ui, &action_title, ui_kit::Text::Heading("sim_live_job_title"));
    ui.add_space(t.space_4);

    let bar_text = match job.eta_secs {
        Some(eta) => format!("{:.0}% · ETA ~{}", job.progress * 100.0, format_duration(eta)),
        None => format!("{:.0}% · ETA estimating…", job.progress * 100.0),
    };
    ui.add(egui::ProgressBar::new(job.progress).text(bar_text).animate(true));
    ui_kit::value_row(ui, "Elapsed", &format_duration(job.elapsed_secs));
    ui_kit::value_row(ui, "ETA", &job.eta_secs.map(|e| format!("~{}", format_duration(e))).unwrap_or_else(|| "Estimating…".to_string()));
    ui.add_space(t.space_4);

    ui_kit::text(ui, "Live Log", ui_kit::Text::Heading("sim_live_job_log_hdr"));
    let log_h = app.sim.panel_log_height.max(120.0);
    egui::ScrollArea::vertical().id_salt("sim_live_job_log_scroll").min_scrolled_height(log_h).max_height(log_h).stick_to_bottom(true).show(
        ui,
        |ui| {
            ui.set_min_width(ui.available_width());
            for line in &app.sim.job.console_log {
                ui.add(egui::Label::new(egui::RichText::new(line).monospace().size(10.5)).wrap());
            }
        },
    );

    // Subtle inline vertical resize bar right under the log area as well.
    let (grip_rect, grip_resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.0), egui::Sense::drag());
    if grip_resp.hovered() || grip_resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        let stroke_col = if grip_resp.dragged() { t.mesh_accent } else { t.border };
        ui.painter().line_segment(
            [egui::pos2(grip_rect.center().x - 24.0, grip_rect.center().y), egui::pos2(grip_rect.center().x + 24.0, grip_rect.center().y)],
            egui::Stroke::new(2.0, stroke_col),
        );
    } else {
        ui.painter().line_segment(
            [egui::pos2(grip_rect.center().x - 16.0, grip_rect.center().y), egui::pos2(grip_rect.center().x + 16.0, grip_rect.center().y)],
            egui::Stroke::new(1.5, t.border),
        );
    }
    if grip_resp.dragged() {
        app.sim.panel_log_height = (app.sim.panel_log_height + grip_resp.drag_delta().y).clamp(120.0, 900.0);
    }
}

/// Apply an `Apply` or `OK` action for `panel`.
///
/// For Constraint and Load panels, `Apply` commits/adds the item while `OK` closes without adding.
pub(crate) fn apply_task_panel_action(app: &mut SolveApp, panel: SimTaskPanel, action: ui_kit::Action) -> bool {
    if !matches!(action, ui_kit::Action::Apply | ui_kit::Action::Ok) {
        return false;
    }
    let mut ok_succeeded = true;
    match panel {
        SimTaskPanel::Material => {
            if let Some(entry) = resolve_selected_material(app) {
                crate::sim::assign_material_entry(app, entry);
            }
        }
        SimTaskPanel::MaterialEditor => {
            // Apply or save material editor state
        }
        SimTaskPanel::Constraint => {
            if action == ui_kit::Action::Apply {
                ok_succeeded = crate::sim::commit_constraint_draft(app);
            }
        }
        SimTaskPanel::Load => {
            if action == ui_kit::Action::Apply {
                ok_succeeded = crate::sim::commit_load_draft(app);
            }
        }
        SimTaskPanel::Mesher => {
            let backend = match app.sim.mesher_backend {
                MeshBackend::Mock => MeshBackend::Gmsh,
                other => other,
            };
            app.sim.mesher_backend = backend;
            if let Err(err) = crate::sim::start_mesh_job(app, backend) {
                app.set_status(err, true);
                ok_succeeded = false;
            } else {
                // Keep the panel open so it turns into the live streaming log view.
                return true;
            }
        }
        SimTaskPanel::Solver => {
            let backend = match app.sim.solver_backend {
                SolverBackend::Mock => SolverBackend::Calculix,
                other => other,
            };
            app.sim.solver_backend = backend;
            if let Err(err) = crate::sim::start_solver_job(app, backend) {
                app.set_status(err, true);
                ok_succeeded = false;
            } else {
                return true;
            }
        }
        SimTaskPanel::CfdSolver => {
            let backend = if app.sim.solver_backend == SolverBackend::Su2 { SolverBackend::Su2 } else { SolverBackend::Cfd };
            app.sim.solver_backend = backend;
            if let Err(err) = crate::sim::start_solver_job(app, backend) {
                app.set_status(err, true);
                ok_succeeded = false;
            } else {
                return true;
            }
        }
        SimTaskPanel::OpenCourant => {
            app.sim.solver_backend = SolverBackend::OpenCourant;
            if let Err(err) = crate::sim::start_solver_job(app, SolverBackend::OpenCourant) {
                app.set_status(err, true);
                ok_succeeded = false;
            } else {
                return true;
            }
        }
        SimTaskPanel::ShowResult | SimTaskPanel::ResultPipeline | SimTaskPanel::SolverData => {
            app.sim.show_results_contour = true;
        }
    }
    if action == ui_kit::Action::Ok && ok_succeeded {
        app.sim.open_panel = None;
        app.viewport.dialog_rect = None;
    }
    ok_succeeded
}

fn resolve_selected_material(app: &SolveApp) -> Option<&'static materials::SimMaterialEntry> {
    if app.sim.material_use_cad {
        let cad_mats = crate::sim::cad_assigned_materials(app);
        if let Some((_, mat_name)) = cad_mats.get(app.sim.material_cad_selected_idx)
            && let Some(matched) = materials::match_cad_material(mat_name)
        {
            return Some(matched);
        }
    }
    materials::catalog().iter().find(|m| m.id == app.sim.material_selected_id).or_else(|| materials::catalog().first())
}

fn draw_material_body(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let cad_mats = crate::sim::cad_assigned_materials(app);
    let has_cad = !cad_mats.is_empty();
    let total_mats = materials::catalog().len();

    if has_cad {
        let mut src_idx = usize::from(!app.sim.material_use_cad);
        let src_label = format!("SIM Library ({total_mats})");
        ui_kit::choice_row(ui, "Source", "sim_mat_source", &mut src_idx, &["CAD Model", &src_label]);
        app.sim.material_use_cad = src_idx == 0;
    } else {
        app.sim.material_use_cad = false;
        ui_kit::value_row(ui, "Source", &format!("SIM Library ({total_mats})"));
    }

    if app.sim.material_use_cad && has_cad {
        let labels: Vec<String> = cad_mats.iter().map(|(b, m)| format!("{b}: {m}")).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        if app.sim.material_cad_selected_idx >= refs.len() {
            app.sim.material_cad_selected_idx = 0;
        }
        ui_kit::choice_row(ui, "CAD Material", "sim_mat_cad_pick", &mut app.sim.material_cad_selected_idx, &refs);
    } else {
        ui_kit::text_row(ui, "Search", &mut app.sim.material_search, "e.g. Aluminum, Steel, PEEK");

        let cats = materials::categories();
        let mut cat_labels: Vec<&str> = Vec::with_capacity(cats.len() + 1);
        cat_labels.push("All Categories");
        cat_labels.extend(cats.iter().copied());
        if app.sim.material_category_idx >= cat_labels.len() {
            app.sim.material_category_idx = 0;
        }
        ui_kit::choice_row(ui, "Category", "sim_mat_category", &mut app.sim.material_category_idx, &cat_labels);

        let group_matches = |m: &materials::SimMaterialEntry| -> bool {
            let cat = &m.category;
            match app.sim.material_group {
                crate::sim::SimMaterialGroup::Solid => cat.contains("Metals") || cat.contains("Natural") || cat.contains("Semiconductors"),
                crate::sim::SimMaterialGroup::NonLinear => cat.contains("Polymers") || m.johnson_cook.is_some(),
                crate::sim::SimMaterialGroup::Reinforced => cat.contains("Composites") || cat.contains("Civil") || cat.contains("Ceramics"),
            }
        };

        let selected_cat = (app.sim.material_category_idx > 0).then(|| cat_labels[app.sim.material_category_idx]);
        let query = app.sim.material_search.trim().to_ascii_lowercase();
        let filtered: Vec<&materials::SimMaterialEntry> = materials::catalog()
            .iter()
            .filter(|m| group_matches(m))
            .filter(|m| selected_cat.is_none_or(|c| m.category == c))
            .filter(|m| query.is_empty() || m.name.to_ascii_lowercase().contains(&query) || m.category.to_ascii_lowercase().contains(&query))
            .collect();

        if !filtered.is_empty() {
            let mut mat_idx = filtered.iter().position(|m| m.id == app.sim.material_selected_id).unwrap_or(0);
            let mat_names: Vec<&str> = filtered.iter().map(|m| m.name.as_str()).collect();
            ui_kit::choice_row(ui, "Material", "sim_mat_pick", &mut mat_idx, &mat_names);
            if let Some(chosen) = filtered.get(mat_idx) {
                app.sim.material_selected_id = chosen.id.clone();
            }
        } else {
            ui_kit::value_row(ui, "Material", "No matching material");
        }
    }

    if let Some(entry) = resolve_selected_material(app) {
        ui.add_space(t.space_4);
        ui_kit::text(ui, "Mechanical Properties", ui_kit::Text::Heading("sim_mat_mech"));
        ui_kit::value_row(ui, "Density", &format!("{:.1} kg/m³", entry.density_kg_m3));
        ui_kit::value_row(ui, "Young's Modulus", &format!("{:.3} GPa", entry.mechanical.youngs_modulus_gpa));
        ui_kit::value_row(ui, "Poisson Ratio", &format!("{:.3}", entry.mechanical.poissons_ratio));
        if entry.mechanical.shear_modulus_gpa > 0.0 {
            ui_kit::value_row(ui, "Shear Modulus", &format!("{:.2} GPa", entry.mechanical.shear_modulus_gpa));
        }
        if entry.mechanical.yield_strength_mpa > 0.0 {
            ui_kit::value_row(ui, "Yield Strength", &format!("{:.1} MPa", entry.mechanical.yield_strength_mpa));
        }
        if entry.mechanical.ultimate_tensile_strength_mpa > 0.0 {
            ui_kit::value_row(ui, "UTS", &format!("{:.1} MPa", entry.mechanical.ultimate_tensile_strength_mpa));
        }

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Thermal Properties", ui_kit::Text::Heading("sim_mat_therm"));
        ui_kit::value_row(ui, "Conductivity", &format!("{:.3} W/m·K", entry.thermal.thermal_conductivity_w_mk));
        ui_kit::value_row(ui, "Expansion Coeff.", &format!("{:.2} µm/m·K", entry.thermal.expansion_coefficient_um_mk));
        ui_kit::value_row(ui, "Ref. Temperature", &format!("{:.2} K", entry.thermal.reference_temperature_k));
        ui_kit::value_row(ui, "Specific Heat", &format!("{:.1} J/kg·K", entry.thermal.specific_heat_capacity_j_kgk));
    }
}

fn p_row<R>(ui: &mut egui::Ui, label: &str, engine: &str, key: &str, control: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui_kit::settings_row_help(ui, label, param_help::get_param_help(engine, key), control)
}

fn p_check(ui: &mut egui::Ui, label: &str, engine: &str, key: &str, value: &mut bool) -> egui::Response {
    ui_kit::settings_row_help(ui, label, param_help::get_param_help(engine, key), |ui| ui.checkbox(value, ""))
}

fn draw_mesher_body(app: &mut SolveApp, ui: &mut egui::Ui) -> bool {
    let t = Tokens::get();
    let mut clear_clicked = false;

    let mut engine_idx = match app.sim.mesher_backend {
        MeshBackend::Netgen => 0,
        MeshBackend::Gmsh | MeshBackend::Mock => 1,
    };
    let engine_opts = ["Netgen", "Gmsh"];
    p_row(ui, "Mesher", "netgen", "element_order", |ui| ui_kit::dropdown(ui, "sim_mesh_backend", &mut engine_idx, &engine_opts));
    app.sim.mesher_backend = if engine_idx == 0 { MeshBackend::Netgen } else { MeshBackend::Gmsh };

    p_row(ui, "Max Element Size", "netgen", "max_element_size", |ui| {
        ui.add(egui::DragValue::new(&mut app.sim.mesh_params.global_size).range(0.1..=500.0).speed(0.5).fixed_decimals(1).suffix(" mm"))
    });

    match app.sim.mesher_backend {
        MeshBackend::Netgen => draw_netgen_options(app, ui),
        MeshBackend::Gmsh | MeshBackend::Mock => draw_gmsh_options(app, ui),
    }

    let (part_list, included_count, mesh_summary, has_mesh) = match crate::sim::overlay::active_study(app) {
        Some(study) => {
            let summary = match &study.mesh_data {
                Some(m) => format!("{} nodes · {} elems", m.node_count, m.element_count),
                None => "Not generated".to_string(),
            };
            let parts: Vec<(String, bool)> = study.cad_links.iter().map(|l| (l.body_name.clone(), l.included)).collect();
            let inc = parts.iter().filter(|(_, on)| *on).count();
            (parts, inc, summary, study.mesh_data.is_some())
        }
        None => (Vec::new(), 0, "No active study".to_string(), false),
    };

    #[cfg(not(target_arch = "wasm32"))]
    {
        let exe_override = match app.sim.mesher_backend {
            MeshBackend::Gmsh => app.preferences.sim_gmsh_path.as_str(),
            MeshBackend::Netgen => app.preferences.sim_netgen_path.as_str(),
            MeshBackend::Mock => "",
        };
        let found = crate::sim::mesher::CliMeshEngine::find_binary_configured(app.sim.mesher_backend, &app.preferences.sim_meshers_dir, exe_override);
        let label = match found {
            Some(p) => format!("Ready ({})", p.file_name().and_then(|n| n.to_str()).unwrap_or("binary")),
            None => "Not found (Settings → Tools)".to_string(),
        };
        ui_kit::value_row(ui, "Engine", &label);
    }

    ui_kit::value_row(ui, "Mesh Scope", &format!("{included_count} / {} parts", part_list.len()));
    if part_list.len() > 1 {
        ui.add_space(t.space_4);
        ui.horizontal(|ui| {
            if ui_kit::button(ui, "All Parts", ui_kit::Button::Small).clicked() {
                crate::sim::include_all_parts(app);
            }
            if ui_kit::button(ui, "Selected Part Only", ui_kit::Button::Small).clicked() {
                crate::sim::include_parts_from_viewport_selection(app);
            }
        });
        let mut toggled_idx: Option<usize> = None;
        let mut isolate_name: Option<String> = None;
        for (idx, (name, included)) in part_list.iter().enumerate() {
            let mut on = *included;
            ui.horizontal(|ui| {
                if ui.checkbox(&mut on, name).changed() {
                    toggled_idx = Some(idx);
                }
                if ui_kit::button(ui, "Only", ui_kit::Button::Small).clicked() {
                    isolate_name = Some(name.clone());
                }
            });
        }
        if let Some(target) = isolate_name {
            crate::sim::include_only_part(app, &target);
        } else if let Some(idx) = toggled_idx
            && let Some(study) = crate::sim::active_study_mut(app)
            && let Some(link) = study.cad_links.get_mut(idx)
        {
            link.included = !link.included;
            study.mesh_data = None;
            study.results = None;
            study.refresh_status();
        }
    }
    ui_kit::value_row(ui, "Status", &mesh_summary);

    if has_mesh {
        ui.add_space(t.space_4);
        clear_clicked = ui_kit::action_row(ui, "sim_clear_mesh", "Clear Mesh");
    }

    clear_clicked
}

fn draw_netgen_options(app: &mut SolveApp, ui: &mut egui::Ui) {
    use crate::sim::mesher::{NetgenGranularity, NetgenStep};
    let t = Tokens::get();
    let ng = &mut app.sim.mesh_params.netgen;

    let mut gran_idx = ng.granularity.index();
    let prev_gran = gran_idx;
    p_row(ui, "Mesh Granularity", "netgen", "first_step", |ui| ui_kit::dropdown(ui, "sim_ng_granularity", &mut gran_idx, &NetgenGranularity::LABELS));
    if gran_idx != prev_gran {
        ng.granularity = NetgenGranularity::from_index(gran_idx);
        if let Some(g) = ng.granularity.grading() {
            ng.grading = g;
        }
    }

    let mut order_val = app.sim.mesh_params.element_order.max(ng.element_order).clamp(1, 20);
    p_row(ui, "Element Order", "netgen", "element_order", |ui| ui.add(egui::DragValue::new(&mut order_val).range(1..=20).speed(1)));
    app.sim.mesh_params.element_order = order_val;
    ng.element_order = order_val;
    if order_val >= 2 {
        ng.second_order = true;
    }

    ui.add_space(t.space_4);
    egui::CollapsingHeader::new("Advanced (Netgen)").id_salt("sim_ng_advanced").default_open(false).show(ui, |ui| {
        ui_kit::text(ui, "General Meshing Options", ui_kit::Text::Heading("sim_ng_gen"));
        let mut first_idx = ng.first_step.index();
        p_row(ui, "First Step", "netgen", "first_step", |ui| ui_kit::dropdown(ui, "sim_ng_first_step", &mut first_idx, &NetgenStep::LABELS));
        ng.first_step = NetgenStep::from_index(first_idx);

        let mut last_idx = ng.last_step.index();
        p_row(ui, "Last Step", "netgen", "last_step", |ui| ui_kit::dropdown(ui, "sim_ng_last_step", &mut last_idx, &NetgenStep::LABELS));
        ng.last_step = NetgenStep::from_index(last_idx);

        let msg_opts = ["None", "Little", "Moderate", "Much", "More", "Very Much"];
        let mut msg_idx = usize::from(ng.print_msg.min(5));
        p_row(ui, "Print Messages", "netgen", "print_msg", |ui| ui_kit::dropdown(ui, "sim_ng_print_msg", &mut msg_idx, &msg_opts));
        ng.print_msg = msg_idx as u8;

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Additional Meshing Options", ui_kit::Text::Heading("sim_ng_add"));
        p_check(ui, "Separate meshing thread", "netgen", "separate_thread", &mut ng.separate_thread);
        p_check(ui, "Second order elements", "netgen", "element_order", &mut ng.second_order);
        p_check(ui, "Quad dominated", "netgen", "element_order", &mut ng.quad_dominated);
        p_check(ui, "Invert volume elements", "netgen", "optimize_mesh", &mut ng.invert_volume_elements);
        p_check(ui, "Invert surface elements", "netgen", "optimize_mesh", &mut ng.invert_surface_elements);
        p_check(ui, "Automatic Z-refinement", "netgen", "max_element_size", &mut ng.auto_z_refinement);
        p_check(ui, "Try hexes", "netgen", "element_order", &mut ng.try_hexes);
        p_check(ui, "Parallel meshing", "netgen", "separate_thread", &mut ng.parallel_meshing);
        if ng.parallel_meshing {
            p_row(ui, "Number of threads", "netgen", "separate_thread", |ui| {
                ui.add(egui::DragValue::new(&mut ng.num_threads).range(1..=128).speed(1))
            });
        }
        p_row(ui, "Min mesh-size", "netgen", "min_element_size", |ui| {
            ui.add(egui::DragValue::new(&mut ng.min_mesh_size).range(0.0..=500.0).speed(0.1).fixed_decimals(2).suffix(" mm"))
        });
        p_row(ui, "Mesh-size grading", "netgen", "mesh_grading", |ui| {
            ui.add(egui::DragValue::new(&mut ng.grading).range(0.1..=1.0).speed(0.05).fixed_decimals(2))
        });
        p_row(ui, "Curvature safety", "netgen", "curvature", |ui| {
            ui.add(egui::DragValue::new(&mut ng.curvature_safety).range(0.1..=10.0).speed(0.1).fixed_decimals(2))
        });
        p_row(ui, "Segments per edge", "netgen", "curvature", |ui| {
            ui.add(egui::DragValue::new(&mut ng.segments_per_edge).range(0.1..=20.0).speed(0.1).fixed_decimals(2))
        });
        p_check(ui, "Use local mesh-size", "netgen", "min_element_size", &mut ng.use_local_h);
        p_check(ui, "Delaunay 3D meshing", "netgen", "max_element_size", &mut ng.delaunay_3d);
        p_check(ui, "Check overlap", "netgen", "optimize_mesh", &mut ng.check_overlap);
        p_check(ui, "Check overlapping boundary", "netgen", "optimize_mesh", &mut ng.check_overlapping_boundary);
        p_check(ui, "Check chart boundary", "netgen", "optimize_mesh", &mut ng.check_chart_boundary);
        p_row(ui, "Mesh-size file", "netgen", "max_element_size", |ui| ui_kit::text_field(ui, &mut ng.mesh_size_file, "optional path"));

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Optimization Settings", ui_kit::Text::Heading("sim_ng_opt"));
        p_row(ui, "Surface opt steps", "netgen", "optimize_mesh", |ui| {
            ui.add(egui::DragValue::new(&mut ng.surface_opt_steps).range(0..=50).speed(1))
        });
        p_row(ui, "Volume opt steps", "netgen", "optimize_mesh", |ui| ui.add(egui::DragValue::new(&mut ng.volume_opt_steps).range(0..=50).speed(1)));
        p_row(ui, "Elementsize weight", "netgen", "max_element_size", |ui| {
            ui.add(egui::DragValue::new(&mut ng.element_size_weight).range(0.0..=1.0).speed(0.05).fixed_decimals(2))
        });
        p_row(ui, "Worst element measure", "netgen", "optimize_mesh", |ui| {
            ui.add(egui::DragValue::new(&mut ng.worst_element_measure).range(1..=20).speed(1))
        });

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Bad Elements", ui_kit::Text::Heading("sim_ng_bad"));
        p_row(ui, "Bad element criterion", "netgen", "optimize_mesh", |ui| {
            ui.add(egui::DragValue::new(&mut ng.bad_element_criterion).range(150.0..=180.0).speed(0.5).fixed_decimals(1).suffix("°"))
        });

        ui.add_space(t.space_4);
        egui::CollapsingHeader::new("Debugger").id_salt("sim_ng_debug").default_open(false).show(ui, |ui| {
            p_check(ui, "Slow checks", "netgen", "optimize_mesh", &mut ng.debug_slow_checks);
            p_check(ui, "Debugging output", "netgen", "optimize_mesh", &mut ng.debug_output);
            p_check(ui, "Halt on existing line", "netgen", "optimize_mesh", &mut ng.debug_halt_existing_line);
            p_check(ui, "Halt on overlap", "netgen", "optimize_mesh", &mut ng.debug_halt_overlap);
            p_check(ui, "Halt on success", "netgen", "optimize_mesh", &mut ng.debug_halt_success);
            p_check(ui, "Halt on no success", "netgen", "optimize_mesh", &mut ng.debug_halt_no_success);
            p_check(ui, "Halt on large quality class", "netgen", "optimize_mesh", &mut ng.debug_halt_large_qual_class);
            p_check(ui, "Halt on segment", "netgen", "optimize_mesh", &mut ng.debug_halt_segment);
            if ng.debug_halt_segment {
                p_row(ui, "Segment P1 / P2", "netgen", "optimize_mesh", |ui| {
                    ui.add(egui::DragValue::new(&mut ng.debug_halt_segment_p1).prefix("P1 "));
                    ui.add(egui::DragValue::new(&mut ng.debug_halt_segment_p2).prefix("P2 "));
                });
            }
            p_check(ui, "Halt on node", "netgen", "optimize_mesh", &mut ng.debug_halt_node);
            p_check(ui, "Halt on face", "netgen", "optimize_mesh", &mut ng.debug_halt_face);
            if ng.debug_halt_face {
                p_row(ui, "Face number", "netgen", "optimize_mesh", |ui| {
                    ui.add(egui::DragValue::new(&mut ng.debug_halt_face_nr).range(0..=1_000_000))
                });
            }
        });
    });
}

fn draw_gmsh_options(app: &mut SolveApp, ui: &mut egui::Ui) {
    use crate::sim::mesher::GmshOptions;
    let t = Tokens::get();
    let gm = &mut app.sim.mesh_params.gmsh;

    let mut order_idx = if app.sim.mesh_params.element_order >= 2 { 1 } else { 0 };
    let order_opts = ["1st Order - Linear", "2nd Order - Quadratic"];
    p_row(ui, "Element Order", "gmsh", "element_order", |ui| ui_kit::dropdown(ui, "sim_mesh_order", &mut order_idx, &order_opts));
    app.sim.mesh_params.element_order = if order_idx == 1 { 2 } else { 1 };

    let mut algo3d_idx = GmshOptions::ALGO_3D.iter().position(|&a| a == gm.algo_3d).unwrap_or(1);
    p_row(ui, "3D Algorithm", "gmsh", "algo_3d", |ui| ui_kit::dropdown(ui, "sim_gmsh_algo3d", &mut algo3d_idx, &GmshOptions::ALGO_3D));
    if let Some(&a) = GmshOptions::ALGO_3D.get(algo3d_idx) {
        gm.algo_3d = a.to_string();
    }

    ui.add_space(t.space_4);
    egui::CollapsingHeader::new("Advanced (Gmsh)").id_salt("sim_gmsh_advanced").default_open(false).show(ui, |ui| {
        ui_kit::text(ui, "General", ui_kit::Text::Heading("sim_gmsh_gen"));
        let dim_opts = ["1D (-1)", "2D (-2)", "3D (-3)"];
        let mut dim_idx = usize::from(gm.dimension.clamp(1, 3) - 1);
        p_row(ui, "Dimension", "gmsh", "dimension", |ui| ui_kit::dropdown(ui, "sim_gmsh_dim", &mut dim_idx, &dim_opts));
        gm.dimension = (dim_idx + 1) as u8;

        let mut fmt_idx = GmshOptions::FORMATS.iter().position(|&f| f == gm.format).unwrap_or(0);
        p_row(ui, "Output Format", "gmsh", "format", |ui| ui_kit::dropdown(ui, "sim_gmsh_format", &mut fmt_idx, &GmshOptions::FORMATS));
        if let Some(&f) = GmshOptions::FORMATS.get(fmt_idx) {
            gm.format = f.to_string();
        }

        let mut algo2d_idx = GmshOptions::ALGO_2D.iter().position(|&a| a == gm.algo_2d).unwrap_or(0);
        p_row(ui, "2D Algorithm", "gmsh", "algo_2d", |ui| ui_kit::dropdown(ui, "sim_gmsh_algo2d", &mut algo2d_idx, &GmshOptions::ALGO_2D));
        if let Some(&a) = GmshOptions::ALGO_2D.get(algo2d_idx) {
            gm.algo_2d = a.to_string();
        }

        p_row(ui, "Order (1-5)", "gmsh", "element_order", |ui| {
            ui.add(egui::DragValue::new(&mut app.sim.mesh_params.element_order).range(1..=5).speed(1))
        });

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Element Size", ui_kit::Text::Heading("sim_gmsh_size"));
        p_row(ui, "Min Size (-clmin)", "gmsh", "min_element_size", |ui| {
            ui.add(egui::DragValue::new(&mut gm.min_mesh_size).range(0.0..=500.0).speed(0.1).fixed_decimals(2).suffix(" mm"))
        });
        p_row(ui, "Size Factor (-clscale)", "gmsh", "size_factor", |ui| {
            ui.add(egui::DragValue::new(&mut gm.size_factor).range(0.05..=20.0).speed(0.05).fixed_decimals(2))
        });
        p_check(ui, "Extend from boundary", "gmsh", "min_element_size", &mut gm.extend_from_boundary);
        p_row(ui, "Curvature (-clcurv)", "gmsh", "curvature", |ui| {
            ui.add(egui::DragValue::new(&mut gm.curvature_elements).range(0.0..=100.0).speed(1.0).fixed_decimals(1))
        });

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Recombination & Refinement", ui_kit::Text::Heading("sim_gmsh_recomb"));
        p_check(ui, "Quad surface (-quad)", "gmsh", "min_element_size", &mut gm.quad_surface);
        p_check(ui, "Hybrid hex (-hybrid)", "gmsh", "min_element_size", &mut gm.hybrid_hex);
        p_check(ui, "Uniform refine (-refine)", "gmsh", "uniform_refine", &mut gm.refine_uniform);
        p_check(ui, "Barycentric refine", "gmsh", "uniform_refine", &mut gm.barycentric_refine);

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Smoothing & Optimization", ui_kit::Text::Heading("sim_gmsh_opt"));
        p_row(ui, "Smoothing steps", "gmsh", "smoothing_steps", |ui| ui.add(egui::DragValue::new(&mut gm.smoothing_steps).range(0..=50).speed(1)));
        p_check(ui, "Optimize tets (-optimize)", "gmsh", "optimize_mesh", &mut gm.optimize);
        if gm.optimize {
            p_row(ui, "Optimize threshold", "gmsh", "optimize_mesh", |ui| {
                ui.add(egui::DragValue::new(&mut gm.optimize_threshold).range(0.0..=1.0).speed(0.05).fixed_decimals(2))
            });
        }
        p_check(ui, "Optimize Netgen", "gmsh", "optimize_mesh", &mut gm.optimize_netgen);
        p_check(ui, "High-order optimize", "gmsh", "optimize_mesh", &mut gm.optimize_high_order);

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Quality & Partitioning", ui_kit::Text::Heading("sim_gmsh_qual"));
        p_row(ui, "Swap angle (°)", "gmsh", "optimize_mesh", |ui| {
            ui.add(egui::DragValue::new(&mut gm.swap_angle_deg).range(0.0..=180.0).speed(1.0).fixed_decimals(1))
        });
        p_row(ui, "Random factor", "gmsh", "optimize_mesh", |ui| ui.add(egui::DragValue::new(&mut gm.random_factor).range(0.0..=1e-3).speed(1e-9)));
        p_row(ui, "1D precision (-epslc1d)", "gmsh", "min_element_size", |ui| {
            ui.add(egui::DragValue::new(&mut gm.eps_lc_1d).range(1e-9..=1e-1).speed(1e-6))
        });
        p_row(ui, "Smooth ratio (bamg)", "gmsh", "smoothing_steps", |ui| {
            ui.add(egui::DragValue::new(&mut gm.smooth_ratio).range(1.0..=10.0).speed(0.1).fixed_decimals(2))
        });
        p_row(ui, "Partitions (-part)", "gmsh", "partitions", |ui| ui.add(egui::DragValue::new(&mut gm.num_partitions).range(0..=256).speed(1)));
        if gm.num_partitions > 0 {
            p_row(ui, "Overlap layers", "gmsh", "partitions", |ui| ui.add(egui::DragValue::new(&mut gm.overlap_layers).range(0..=10).speed(1)));
        }
        p_row(ui, "Background mesh", "gmsh", "size_factor", |ui| ui_kit::text_field(ui, &mut gm.background_mesh, "optional -bgm file"));

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Export Flags", ui_kit::Text::Heading("sim_gmsh_export"));
        p_check(ui, "Save all (-save_all)", "gmsh", "format", &mut gm.save_all);
        p_check(ui, "Save parametric", "gmsh", "format", &mut gm.save_parametric);
        p_check(ui, "Save topology", "gmsh", "format", &mut gm.save_topology);
        p_check(ui, "Save views", "gmsh", "format", &mut gm.save_views);
        p_check(ui, "Preserve MSH2 numbering", "gmsh", "format", &mut gm.preserve_numbering_msh2);
        p_check(ui, "Ignore periodicity", "gmsh", "format", &mut gm.ignore_periodicity);
        p_check(ui, "Consistency check (-check)", "gmsh", "format", &mut gm.consistency_check);
    });
}

fn draw_solver_body(app: &mut SolveApp, ui: &mut egui::Ui) -> bool {
    let t = Tokens::get();
    let mut stop_clicked = false;

    let mut solver_idx = match app.sim.solver_backend {
        SolverBackend::Calculix | SolverBackend::Mock => 0,
        SolverBackend::Elmer => 1,
        SolverBackend::Mystran => 2,
        SolverBackend::Z88 => 3,
        SolverBackend::OpenCourant => 4,
        SolverBackend::Cfd => 5,
        SolverBackend::Su2 => 6,
    };
    let solver_opts = ["CalculiX", "Elmer", "Mystran", "Z88", "OpenCourant (Explicit)", "CFD (Fluid)", "SU2 (CFD / FEM)"];
    p_row(ui, "Solver", "calculix", "analysis_type", |ui| ui_kit::dropdown(ui, "sim_solver_backend", &mut solver_idx, &solver_opts));
    app.sim.solver_backend = match solver_idx {
        1 => SolverBackend::Elmer,
        2 => SolverBackend::Mystran,
        3 => SolverBackend::Z88,
        4 => SolverBackend::OpenCourant,
        5 => SolverBackend::Cfd,
        6 => SolverBackend::Su2,
        _ => SolverBackend::Calculix,
    };
    if app.sim.solver_backend == SolverBackend::OpenCourant {
        if ui_kit::action_row(ui, "sim_open_oc_panel", "Open Dedicated OpenCourant Panel →") {
            app.sim.open_panel = Some(SimTaskPanel::OpenCourant);
        }
    } else if app.sim.solver_backend == SolverBackend::Cfd && ui_kit::action_row(ui, "sim_open_cfd_panel", "Open Dedicated CFD Solver Panel →") {
        app.sim.open_panel = Some(SimTaskPanel::CfdSolver);
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let exe_override = match app.sim.solver_backend {
            SolverBackend::Calculix => app.preferences.sim_calculix_path.as_str(),
            SolverBackend::Elmer => app.preferences.sim_elmer_path.as_str(),
            SolverBackend::Mystran => app.preferences.sim_mystran_path.as_str(),
            SolverBackend::Z88 => app.preferences.sim_z88_path.as_str(),
            SolverBackend::Cfd => app.preferences.sim_cfd_path.as_str(),
            SolverBackend::OpenCourant => app.preferences.sim_opencourant_path.as_str(),
            SolverBackend::Su2 => app.preferences.sim_su2_path.as_str(),
            SolverBackend::Mock => "",
        };
        let found =
            crate::sim::solver::CliPhysicsSolver::find_binary_configured(app.sim.solver_backend, &app.preferences.sim_solvers_dir, exe_override);
        let label = match found {
            Some(p) => format!("Ready ({})", p.file_name().and_then(|n| n.to_str()).unwrap_or("binary")),
            None => "Not found (Settings → Tools)".to_string(),
        };
        ui_kit::value_row(ui, "Engine", &label);
    }

    let mut type_idx = app.sim.analysis_type.index();
    let type_opts = ["Static", "Modal / Frequency", "Thermal", "Explicit Dynamic (OpenCourant)"];
    p_row(ui, "Analysis Type", "calculix", "analysis_type", |ui| ui_kit::dropdown(ui, "sim_analysis_type", &mut type_idx, &type_opts));
    app.sim.analysis_type = SolverAnalysisType::from_index(type_idx);

    let solver_backend = app.sim.solver_backend;
    if let Some(study) = crate::sim::active_study_mut(app) {
        let mat_ok = !study.materials.is_empty();
        let mesh_ok = study.mesh_data.is_some();
        let bc_ok = !study.constraints.is_empty();
        let load_ok = !study.loads.is_empty();

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Prerequisites", ui_kit::Text::Heading("sim_prereqs"));
        ui_kit::value_row(ui, "Material", if mat_ok { "Ready" } else { "Missing" });
        ui_kit::value_row(ui, "Mesh", if mesh_ok { "Ready" } else { "Not Generated" });
        ui_kit::value_row(ui, "Constraints", if bc_ok { "Ready" } else { "Missing" });
        ui_kit::value_row(ui, "Loads", if load_ok { "Ready" } else { "Optional" });

        ui.add_space(t.space_4);
        match solver_backend {
            SolverBackend::Calculix | SolverBackend::Mystran | SolverBackend::Z88 | SolverBackend::Mock => {
                ui_kit::text(ui, "FEA Options", ui_kit::Text::Heading("sim_fea_opts"));
                let fea = &mut study.fea_settings;
                p_check(ui, "Nonlinear Geometry", "calculix", "nonlinear_geometry", &mut fea.nonlinear_geometry);
                p_row(ui, "Max Iterations", "calculix", "max_iterations", |ui| {
                    ui.add(egui::DragValue::new(&mut fea.max_iterations).range(1..=1000).speed(1))
                });
                p_row(ui, "Convergence Tolerance", "calculix", "convergence_tolerance", |ui| {
                    ui.add(egui::DragValue::new(&mut fea.convergence_tol).range(1e-7..=1e-1).speed(1e-5).fixed_decimals(6))
                });
                p_row(ui, "Number of Modes", "calculix", "number_modes", |ui| {
                    ui.add(egui::DragValue::new(&mut fea.number_modes).range(1..=50).speed(1))
                });
                p_row(ui, "Contact Stiffness", "calculix", "contact_stiffness", |ui| {
                    ui.add(egui::DragValue::new(&mut fea.contact_stiffness).range(1e3..=1e10).speed(1e4))
                });
            }
            SolverBackend::Elmer => {
                ui_kit::text(ui, "Elmer Options", ui_kit::Text::Heading("sim_elmer_opts"));
                let elm = &mut study.elmer_settings;
                p_check(ui, "Transient Mode", "elmer", "transient", &mut elm.transient);
                p_check(ui, "Coupled Physics", "elmer", "coupled_physics", &mut elm.coupled_physics);
                if elm.transient {
                    p_row(ui, "Time Step Size", "elmer", "time_step_size", |ui| {
                        ui.add(egui::DragValue::new(&mut elm.time_step_s).range(0.001..=100.0).speed(0.01).suffix(" s"))
                    });
                }
                p_row(ui, "Linear Tolerance", "elmer", "linear_tolerance", |ui| {
                    ui.add(egui::DragValue::new(&mut elm.linear_tol).range(1e-8..=1e-2).speed(1e-6).fixed_decimals(7))
                });
                p_row(ui, "Nonlinear Tolerance", "elmer", "nonlinear_tolerance", |ui| {
                    ui.add(egui::DragValue::new(&mut elm.nonlinear_tol).range(1e-7..=1e-2).speed(1e-5).fixed_decimals(6))
                });
            }
            SolverBackend::Su2 => {
                ui_kit::text(ui, "SU2 Options", ui_kit::Text::Heading("sim_su2_opts"));
                let su2 = &mut study.su2_settings;
                p_row(ui, "Mach Number", "su2", "mach_number", |ui| {
                    ui.add(egui::DragValue::new(&mut su2.mach_number).range(0.0..=5.0).speed(0.05).fixed_decimals(2))
                });
                p_row(ui, "Angle of Attack (°)", "su2", "angle_of_attack", |ui| {
                    ui.add(egui::DragValue::new(&mut su2.angle_of_attack_deg).range(-90.0..=90.0).speed(0.5).fixed_decimals(1))
                });
                p_row(ui, "CFL Limit", "su2", "cfl_limit", |ui| {
                    ui.add(egui::DragValue::new(&mut su2.cfl_limit).range(0.05..=10.0).speed(0.05).fixed_decimals(2))
                });
                p_row(ui, "Max Iterations", "su2", "max_iterations", |ui| {
                    ui.add(egui::DragValue::new(&mut su2.max_iterations).range(25..=10_000).speed(10))
                });
            }
            _ => {}
        }
    }

    if app.sim.job.running {
        ui.add_space(t.space_4);
        ui.add(egui::ProgressBar::new(app.sim.job.progress).text(app.sim.job.stage.as_str()));
        stop_clicked = ui_kit::action_row(ui, "sim_stop_solver", "Stop");
    }

    stop_clicked
}

fn draw_cfd_solver_body(app: &mut SolveApp, ui: &mut egui::Ui) -> bool {
    let t = Tokens::get();
    let mut stop_clicked = false;
    if crate::sim::active_study_mut(app).is_none() {
        crate::sim::create_new_analysis(app, tanit_engine::doc::sim_study::SimWorkspace::CFD, None);
    }

    let mut cfd_engine_idx = usize::from(app.sim.solver_backend == SolverBackend::Su2);
    p_row(ui, "CFD Engine", "openfoam", "flow_regime", |ui| {
        ui_kit::dropdown(ui, "sim_cfd_engine", &mut cfd_engine_idx, &["OpenFOAM", "SU2 (SU2_CFD)"])
    });
    app.sim.solver_backend = if cfd_engine_idx == 1 { SolverBackend::Su2 } else { SolverBackend::Cfd };

    #[cfg(not(target_arch = "wasm32"))]
    {
        let (backend, exe_override, fallback_name, label_name) = if app.sim.solver_backend == SolverBackend::Su2 {
            (SolverBackend::Su2, app.preferences.sim_su2_path.as_str(), "SU2_CFD", "SU2 CLI")
        } else {
            (SolverBackend::Cfd, app.preferences.sim_cfd_path.as_str(), "openfoam", "OpenFOAM CLI")
        };
        let found = crate::sim::solver::CliPhysicsSolver::find_binary_configured(backend, &app.preferences.sim_solvers_dir, exe_override);
        let label = match found {
            Some(p) => format!("Ready ({})", p.file_name().and_then(|n| n.to_str()).unwrap_or(fallback_name)),
            None => "Not found (Settings → Tools)".to_string(),
        };
        ui_kit::value_row(ui, label_name, &label);
    }

    let fluids = materials::fluid_catalog();
    if !fluids.is_empty() {
        if app.sim.cfd_fluid_idx >= fluids.len() {
            app.sim.cfd_fluid_idx = 0;
        }
        let fluid_names: Vec<&str> = fluids.iter().map(|f| f.name.as_str()).collect();
        let prev_idx = app.sim.cfd_fluid_idx;
        p_row(ui, "Working Fluid", "openfoam", "density", |ui| ui_kit::dropdown(ui, "sim_cfd_fluid", &mut app.sim.cfd_fluid_idx, &fluid_names));
        if app.sim.cfd_fluid_idx != prev_idx
            && let Some(chosen) = fluids.get(app.sim.cfd_fluid_idx).cloned()
        {
            crate::sim::assign_fluid_props(app, &chosen);
        }
    }

    let mut export_case_clicked = false;
    if let Some(study) = crate::sim::active_study_mut(app) {
        let cfg = &mut study.cfd_settings;

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Flow Physics", ui_kit::Text::Heading("sim_cfd_physics"));

        let mut reg_idx = CfdFlowRegime::ALL.iter().position(|&r| r == cfg.flow_regime).unwrap_or(0);
        let reg_labels: Vec<&str> = CfdFlowRegime::ALL.iter().map(|r| r.label()).collect();
        p_row(ui, "Flow Regime", "openfoam", "flow_regime", |ui| ui_kit::dropdown(ui, "sim_cfd_regime", &mut reg_idx, &reg_labels));
        if let Some(&r) = CfdFlowRegime::ALL.get(reg_idx) {
            cfg.flow_regime = r;
        }

        let mut turb_idx = CfdTurbulenceModel::ALL.iter().position(|&m| m == cfg.turbulence_model).unwrap_or(1);
        let turb_labels: Vec<&str> = CfdTurbulenceModel::ALL.iter().map(|m| m.label()).collect();
        p_row(ui, "Turbulence", "openfoam", "turbulence_model", |ui| ui_kit::dropdown(ui, "sim_cfd_turb", &mut turb_idx, &turb_labels));
        if let Some(&m) = CfdTurbulenceModel::ALL.get(turb_idx) {
            cfg.turbulence_model = m;
        }

        p_row(ui, "Density", "openfoam", "density", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.fluid.density_kg_m3).range(0.01..=25_000.0).speed(0.5).suffix(" kg/m³"))
        });
        p_row(ui, "Viscosity", "openfoam", "viscosity", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.fluid.dynamic_viscosity_pa_s).range(1e-7..=100.0).speed(1e-5).fixed_decimals(6).suffix(" Pa·s"))
        });
        if cfg.flow_regime == CfdFlowRegime::Compressible {
            p_row(ui, "Mach Number", "openfoam", "mach_number", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.compressibility_mach).range(0.0..=5.0).speed(0.05).fixed_decimals(2))
            });
        }

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Reference Velocity (m/s)", ui_kit::Text::Heading("sim_cfd_refvel"));
        p_row(ui, "Ux / Uy / Uz", "openfoam", "inlet_velocity", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.reference_velocity_ms[0]).speed(0.5).prefix("X "));
            ui.add(egui::DragValue::new(&mut cfg.reference_velocity_ms[1]).speed(0.5).prefix("Y "));
            ui.add(egui::DragValue::new(&mut cfg.reference_velocity_ms[2]).speed(0.5).prefix("Z "));
        });

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Solver Controls", ui_kit::Text::Heading("sim_cfd_ctrl"));
        p_row(ui, "Max Iterations", "openfoam", "max_iterations", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.max_iterations).range(25..=10_000).speed(10))
        });
        if matches!(cfg.flow_regime, CfdFlowRegime::TransientIncompressible | CfdFlowRegime::Compressible) {
            p_row(ui, "End Time", "openfoam", "time_step", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.end_time_s).range(0.001..=1000.0).speed(0.05).suffix(" s"))
            });
            p_row(ui, "Time Step", "openfoam", "time_step", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.time_step_s).range(1e-6..=10.0).speed(0.001).fixed_decimals(4).suffix(" s"))
            });
        }
        p_row(ui, "CFL Limit", "openfoam", "cfl_limit", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.cfl_limit).range(0.05..=5.0).speed(0.05).fixed_decimals(2))
        });
        p_row(ui, "Relax (p / U)", "openfoam", "relaxation_factor", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.relax_pressure).range(0.05..=0.95).speed(0.02).fixed_decimals(2).prefix("p "));
            ui.add(egui::DragValue::new(&mut cfg.relax_velocity).range(0.05..=0.95).speed(0.02).fixed_decimals(2).prefix("U "));
        });

        let mesh_ok = study.mesh_data.is_some();
        let bc_ok = !study.constraints.is_empty();
        ui.add_space(t.space_4);
        ui_kit::text(ui, "Prerequisites", ui_kit::Text::Heading("sim_cfd_prereqs"));
        ui_kit::value_row(ui, "Fluid", &cfg.fluid.name);
        ui_kit::value_row(ui, "Mesh", if mesh_ok { "Ready" } else { "Missing (Mesh first)" });
        ui_kit::value_row(ui, "Flow BCs", if bc_ok { "Ready" } else { "Missing (add Inlet/Outlet)" });
    }

    ui.add_space(t.space_4);
    ui.horizontal(|ui| {
        if ui_kit::button(ui, "+ Inlet BC", ui_kit::Button::Small).clicked() {
            crate::sim::open_constraint_panel(app, ConstraintKind::FlowInlet);
            return;
        }
        if ui_kit::button(ui, "+ Outlet BC", ui_kit::Button::Small).clicked() {
            crate::sim::open_constraint_panel(app, ConstraintKind::FlowOutlet);
            return;
        }
        if ui_kit::button(ui, "Export OpenFOAM…", ui_kit::Button::Small).clicked() {
            export_case_clicked = true;
        }
    });

    if export_case_clicked && let Some(study) = crate::sim::overlay::active_study(app).cloned() {
        let case = crate::sim::cfd_solver::write_openfoam_case(&study);
        let deck = case.combined_deck_text();
        let default_name = format!("{}_openfoam_case.txt", study.name.to_ascii_lowercase());
        app.pick_save(&default_name, &["txt"], move |app, path| {
            let Some(path) = path else { return };
            match std::fs::write(&path, deck) {
                Ok(()) => app.set_status(format!("Exported OpenFOAM dictionaries to {path}"), false),
                Err(e) => app.set_status(format!("Failed to write OpenFOAM case: {e}"), true),
            }
        });
    }

    if app.sim.job.running {
        ui.add_space(t.space_4);
        ui.add(egui::ProgressBar::new(app.sim.job.progress).text(app.sim.job.stage.as_str()));
        stop_clicked = ui_kit::action_row(ui, "sim_cfd_stop", "Stop");
    }

    stop_clicked
}

fn draw_opencourant_body(app: &mut SolveApp, ui: &mut egui::Ui) -> bool {
    let t = Tokens::get();
    let mut stop_clicked = false;
    if crate::sim::active_study_mut(app).is_none() {
        crate::sim::create_new_analysis(app, tanit_engine::doc::sim_study::SimWorkspace::StructuralFEM, Some("Explicit Crash / Impact".into()));
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let found = crate::sim::solver::CliPhysicsSolver::find_binary_configured(
            SolverBackend::OpenCourant,
            &app.preferences.sim_solvers_dir,
            &app.preferences.sim_opencourant_path,
        );
        let label = match found {
            Some(p) => format!("Ready ({})", p.file_name().and_then(|n| n.to_str()).unwrap_or("opencourant")),
            None => "Not found (Settings → Tools)".to_string(),
        };
        ui_kit::value_row(ui, "OpenCourant CLI", &label);
    }

    let mut export_deck_clicked = false;
    if let Some(study) = crate::sim::active_study_mut(app) {
        let cfg = &mut study.explicit_settings;

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Dynamic Event", ui_kit::Text::Heading("sim_oc_event"));
        let mut ev_idx = DynamicEventKind::ALL.iter().position(|&e| e == cfg.event_kind).unwrap_or(0);
        let ev_labels: Vec<&str> = DynamicEventKind::ALL.iter().map(|e| e.label()).collect();
        p_row(ui, "Event Type", "opencourant", "event_kind", |ui| ui_kit::dropdown(ui, "sim_oc_event_kind", &mut ev_idx, &ev_labels));
        if let Some(&ev) = DynamicEventKind::ALL.get(ev_idx) {
            cfg.event_kind = ev;
        }

        let is_blast = matches!(cfg.event_kind, DynamicEventKind::ExplosionBlast | DynamicEventKind::ShockBlastImpulse);
        if is_blast {
            let mut bm_idx = BlastEquationModel::ALL.iter().position(|&b| b == cfg.blast_model).unwrap_or(0);
            let bm_labels: Vec<&str> = BlastEquationModel::ALL.iter().map(|b| b.label()).collect();
            p_row(ui, "Blast Model", "opencourant", "blast_model", |ui| ui_kit::dropdown(ui, "sim_oc_blast_model", &mut bm_idx, &bm_labels));
            if let Some(&bm) = BlastEquationModel::ALL.get(bm_idx) {
                cfg.blast_model = bm;
            }
            p_row(ui, "TNT Charge", "opencourant", "tnt_charge", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.blast_tnt_kg).range(0.01..=100_000.0).speed(0.25).suffix(" kg"))
            });
            p_row(ui, "Detonation (mm)", "opencourant", "detonation_origin", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.blast_origin_mm[0]).speed(5.0).prefix("X "));
                ui.add(egui::DragValue::new(&mut cfg.blast_origin_mm[1]).speed(5.0).prefix("Y "));
                ui.add(egui::DragValue::new(&mut cfg.blast_origin_mm[2]).speed(5.0).prefix("Z "));
            });
        } else {
            p_row(ui, "Impact Vel (m/s)", "opencourant", "initial_velocity", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.initial_velocity_ms[0]).speed(0.5).prefix("X "));
                ui.add(egui::DragValue::new(&mut cfg.initial_velocity_ms[1]).speed(0.5).prefix("Y "));
                ui.add(egui::DragValue::new(&mut cfg.initial_velocity_ms[2]).speed(0.5).prefix("Z "));
            });
            p_row(ui, "Wall Friction", "opencourant", "wall_friction", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.contact_friction).range(0.0..=1.5).speed(0.02).fixed_decimals(2))
            });
            p_check(ui, "Enable Self-Contact", "opencourant", "self_contact", &mut cfg.self_contact);
        }

        ui.add_space(t.space_4);
        ui_kit::text(ui, "Courant Stability & Integration", ui_kit::Text::Heading("sim_oc_cfl"));
        p_row(ui, "Duration", "opencourant", "duration", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.end_time_ms).range(0.05..=5000.0).speed(0.5).suffix(" ms"))
        });
        p_row(ui, "CFL Factor", "opencourant", "cfl_factor", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.cfl_safety_factor).range(0.1..=0.98).speed(0.02).fixed_decimals(2))
        });
        p_row(ui, "Output Frames", "opencourant", "output_frames", |ui| ui.add(egui::DragValue::new(&mut cfg.output_frames).range(4..=200).speed(1)));
        p_check(ui, "Mass Scaling (min Δt)", "opencourant", "mass_scaling", &mut cfg.mass_scaling_enabled);
        if cfg.mass_scaling_enabled {
            p_row(ui, "Target Min Δt", "opencourant", "target_min_dt", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.min_time_step_us).range(0.01..=500.0).speed(0.05).fixed_decimals(2).suffix(" µs"))
            });
        }
        p_row(ui, "Erosion Strain", "opencourant", "erosion_strain", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.erosion_strain_limit).range(0.02..=5.0).speed(0.02).fixed_decimals(2))
        });
        p_row(ui, "Bulk Visc (Lin/Q)", "opencourant", "bulk_viscosity", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.bulk_viscosity_linear).range(0.0..=1.0).speed(0.01).fixed_decimals(2));
            ui.add(egui::DragValue::new(&mut cfg.bulk_viscosity_quadratic).range(0.0..=4.0).speed(0.05).fixed_decimals(2));
        });
        p_row(ui, "Damping Ratio", "opencourant", "damping_ratio", |ui| {
            ui.add(egui::DragValue::new(&mut cfg.damping_ratio).range(0.0..=1.0).speed(0.01).fixed_decimals(2))
        });

        ui.add_space(t.space_4);
        egui::CollapsingHeader::new("Advanced (OpenCourant)").id_salt("sim_oc_advanced").default_open(false).show(ui, |ui| {
            ui_kit::text(ui, "Execution & Precision", ui_kit::Text::Heading("sim_oc_exec"));
            p_row(ui, "SMP Threads (-nt)", "opencourant", "num_threads", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.num_threads).range(1..=128).speed(1))
            });
            p_row(ui, "SPMD Domains (-np)", "opencourant", "num_threads", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.num_domains).range(1..=256).speed(1))
            });
            p_check(ui, "Single Precision (_sp)", "opencourant", "single_precision", &mut cfg.single_precision);
            p_check(ui, "Run Starter Only (-check)", "opencourant", "starter_only", &mut cfg.starter_only);
            p_check(ui, "Disable Error Trapping (-notrap)", "opencourant", "disable_error_trapping", &mut cfg.disable_error_trapping);
            p_check(ui, "No Restart Files (-norst)", "opencourant", "no_restart_files", &mut cfg.no_restart_files);

            ui.add_space(t.space_4);
            ui_kit::text(ui, "Post-Processing Converters", ui_kit::Text::Heading("sim_oc_conv"));
            p_check(ui, "Convert Anim to VTK", "opencourant", "output_frames", &mut cfg.anim_to_vtk);
            p_check(ui, "Convert TH to CSV", "opencourant", "output_frames", &mut cfg.th_to_csv);

            ui.add_space(t.space_4);
            ui_kit::text(ui, "Rigid Wall & Noise", ui_kit::Text::Heading("sim_oc_rwall"));
            p_row(ui, "Wall Offset (mm)", "opencourant", "wall_offset", |ui| ui.add(egui::DragValue::new(&mut cfg.rigid_wall_offset_mm).speed(1.0)));
            p_row(ui, "Wall Normal", "opencourant", "wall_normal", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.rigid_wall_normal[0]).speed(0.1).prefix("X "));
                ui.add(egui::DragValue::new(&mut cfg.rigid_wall_normal[1]).speed(0.1).prefix("Y "));
                ui.add(egui::DragValue::new(&mut cfg.rigid_wall_normal[2]).speed(0.1).prefix("Z "));
            });
            p_row(ui, "Random Noise (-rxalea)", "opencourant", "random_noise", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.random_noise).range(0.0..=1.0).speed(1e-4).fixed_decimals(5))
            });
            if cfg.random_noise > 0.0 {
                p_row(ui, "Noise Seed (-rseed)", "opencourant", "random_seed", |ui| ui.add(egui::DragValue::new(&mut cfg.random_seed).speed(1.0)));
            }
        });

        let est = crate::sim::opencourant_solver::courant_stability_estimate(study);
        ui.add_space(t.space_4);
        ui_kit::text(ui, "Courant Criterion Readout", ui_kit::Text::Heading("sim_oc_readout"));
        ui_kit::value_row(ui, "Wave Speed (c)", &format!("{:.1} m/s", est.wave_speed_ms));
        ui_kit::value_row(ui, "Min Element L", &format!("{:.2} mm", est.min_elem_size_mm));
        ui_kit::value_row(ui, "Critical Δt", &format!("{:.4} µs", est.critical_dt_us));
        ui_kit::value_row(ui, "Estimated Cycles", &format!("{}", est.estimated_cycles));

        let mat_ok = !study.materials.is_empty();
        let mesh_ok = study.mesh_data.is_some();
        ui.add_space(t.space_4);
        ui_kit::value_row(ui, "Material", if mat_ok { "Ready" } else { "Missing" });
        ui_kit::value_row(ui, "Mesh", if mesh_ok { "Ready" } else { "Missing" });
    }

    ui.add_space(t.space_4);
    ui.horizontal(|ui| {
        if ui_kit::button(ui, "+ Blast Wave", ui_kit::Button::Small).clicked() {
            crate::sim::open_load_panel(app, LoadKind::BlastWave, 2.5, "kg TNT");
            return;
        }
        if ui_kit::button(ui, "+ Init Vel", ui_kit::Button::Small).clicked() {
            crate::sim::open_constraint_panel(app, ConstraintKind::InitialVelocity);
            return;
        }
        if ui_kit::button(ui, "Export .rad…", ui_kit::Button::Small).clicked() {
            export_deck_clicked = true;
        }
    });

    if export_deck_clicked && let Some(study) = crate::sim::overlay::active_study(app).cloned() {
        let deck = crate::sim::opencourant_solver::write_opencourant_deck(&study);
        let default_name = format!("{}_opencourant.rad", study.name.to_ascii_lowercase());
        app.pick_save(&default_name, &["rad"], move |app, path| {
            let Some(path) = path else { return };
            match std::fs::write(&path, deck) {
                Ok(()) => app.set_status(format!("Exported OpenCourant deck to {path}"), false),
                Err(e) => app.set_status(format!("Failed to write OpenCourant deck: {e}"), true),
            }
        });
    }

    if app.sim.job.running {
        ui.add_space(t.space_4);
        ui.add(egui::ProgressBar::new(app.sim.job.progress).text(app.sim.job.stage.as_str()));
        stop_clicked = ui_kit::action_row(ui, "sim_oc_stop", "Stop");
    }

    stop_clicked
}

const CONSTRAINT_KINDS: [ConstraintKind; 15] = [
    ConstraintKind::Fixed,
    ConstraintKind::Pin,
    ConstraintKind::Roller,
    ConstraintKind::Displacement,
    ConstraintKind::RigidBody,
    ConstraintKind::Spring,
    ConstraintKind::FlowInlet,
    ConstraintKind::FlowOutlet,
    ConstraintKind::FlowWall,
    ConstraintKind::FlowSymmetry,
    ConstraintKind::FlowVelocity,
    ConstraintKind::Temperature,
    ConstraintKind::Electromagnetic,
    ConstraintKind::InitialVelocity,
    ConstraintKind::RigidWallImpact,
];

const LOAD_KINDS: [LoadKind; 10] = [
    LoadKind::Force,
    LoadKind::Pressure,
    LoadKind::Gravity,
    LoadKind::Centrifugal,
    LoadKind::HeatFlux,
    LoadKind::BodyHeatSource,
    LoadKind::CurrentDensity,
    LoadKind::ImpactImpulse,
    LoadKind::BlastWave,
    LoadKind::DynamicAcceleration,
];

fn default_unit_for_load(kind: LoadKind) -> &'static str {
    match kind {
        LoadKind::Force => "N",
        LoadKind::Pressure => "MPa",
        LoadKind::Gravity => "m/s²",
        LoadKind::Centrifugal => "rpm",
        LoadKind::HeatFlux => "W/m²",
        LoadKind::BodyHeatSource => "W/m³",
        LoadKind::CurrentDensity => "A/mm²",
        LoadKind::ImpactImpulse => "N·s",
        LoadKind::BlastWave => "kg TNT",
        LoadKind::DynamicAcceleration => "g",
    }
}

fn draw_geom_refs_section(app: &mut SolveApp, ui: &mut egui::Ui, is_load: bool) {
    let t = Tokens::get();
    ui.add_space(t.space_4);
    ui_kit::text(ui, "Geometry References", ui_kit::Text::Heading("sim_refs_heading"));
    ui_kit::text(ui, "Pick vertices, edges, faces, or bodies in 3D", ui_kit::Text::Hint("sim_refs_hint"));

    let selection_changed = if is_load {
        app.session.selection != app.sim.load_draft.last_selection
    } else {
        app.session.selection != app.sim.constraint_draft.last_selection
    };
    let auto_pick = if is_load { app.sim.load_draft.auto_pick } else { app.sim.constraint_draft.auto_pick };
    if auto_pick && selection_changed && !app.session.selection.is_empty() {
        let mut refs_clone = if is_load { app.sim.load_draft.refs.clone() } else { app.sim.constraint_draft.refs.clone() };
        let _ = crate::sim::capture_selection_into_refs(app, &mut refs_clone);
        if is_load {
            app.sim.load_draft.refs = refs_clone;
        } else {
            app.sim.constraint_draft.refs = refs_clone;
        }
    }
    if selection_changed {
        let snap = app.session.selection.clone();
        if is_load {
            app.sim.load_draft.last_selection = snap;
        } else {
            app.sim.constraint_draft.last_selection = snap;
        }
    }

    let mut auto_flag = if is_load { app.sim.load_draft.auto_pick } else { app.sim.constraint_draft.auto_pick };
    ui_kit::checkbox(ui, "Auto-add viewport clicks", &mut auto_flag);
    if is_load {
        app.sim.load_draft.auto_pick = auto_flag;
    } else {
        app.sim.constraint_draft.auto_pick = auto_flag;
    }

    let mut add_clicked = false;
    let mut clear_clicked = false;
    ui.horizontal(|ui| {
        if ui_kit::button(ui, "Add Selection", ui_kit::Button::Small).clicked() {
            add_clicked = true;
        }
        if ui_kit::button(ui, "Clear", ui_kit::Button::Small).clicked() {
            clear_clicked = true;
        }
    });

    if add_clicked {
        let mut refs_clone = if is_load { app.sim.load_draft.refs.clone() } else { app.sim.constraint_draft.refs.clone() };
        let added = crate::sim::capture_selection_into_refs(app, &mut refs_clone);
        if is_load {
            app.sim.load_draft.refs = refs_clone;
        } else {
            app.sim.constraint_draft.refs = refs_clone;
        }
        if added == 0 {
            app.set_status("Select a vertex, edge, face, or body in the viewport first.", false);
        }
    }
    if clear_clicked {
        if is_load {
            app.sim.load_draft.refs.clear();
        } else {
            app.sim.constraint_draft.refs.clear();
        }
    }

    let mut remove_idx: Option<usize> = None;
    let refs = if is_load { &app.sim.load_draft.refs } else { &app.sim.constraint_draft.refs };
    if refs.is_empty() {
        ui_kit::value_row(ui, "Selected", "None (body default)");
    } else {
        for (i, r) in refs.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("[{}] {}", r.kind.label(), r.label)).small().color(t.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui_kit::button(ui, "×", ui_kit::Button::Small).clicked() {
                        remove_idx = Some(i);
                    }
                });
            });
        }
    }
    if let Some(i) = remove_idx {
        if is_load {
            if i < app.sim.load_draft.refs.len() {
                app.sim.load_draft.refs.remove(i);
            }
        } else if i < app.sim.constraint_draft.refs.len() {
            app.sim.constraint_draft.refs.remove(i);
        }
    }
}

fn draw_constraint_body(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    ui_kit::text_row(ui, "Name", &mut app.sim.constraint_draft.name, "Fixed");

    let mut kind_idx = CONSTRAINT_KINDS.iter().position(|&k| k == app.sim.constraint_draft.kind).unwrap_or(0);
    let kind_labels: Vec<&str> = CONSTRAINT_KINDS.iter().map(|k| k.label()).collect();
    ui_kit::choice_row(ui, "Type", "sim_bc_kind", &mut kind_idx, &kind_labels);
    if let Some(&new_kind) = CONSTRAINT_KINDS.get(kind_idx)
        && new_kind != app.sim.constraint_draft.kind
    {
        app.sim.constraint_draft.kind = new_kind;
        if app.sim.constraint_draft.editing_id.is_none() {
            app.sim.constraint_draft.name = crate::sim::overlay::active_study(app)
                .map(|s| crate::sim::next_unique_name(s.constraints.iter().map(|c| c.name.as_str()), new_kind.label()))
                .unwrap_or_else(|| new_kind.label().to_string());
        }
    }

    match app.sim.constraint_draft.kind {
        ConstraintKind::Displacement => {
            ui_kit::row(ui, "DX", |ui| ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.displacement[0]).speed(0.1).suffix(" mm")));
            ui_kit::row(ui, "DY", |ui| ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.displacement[1]).speed(0.1).suffix(" mm")));
            ui_kit::row(ui, "DZ", |ui| ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.displacement[2]).speed(0.1).suffix(" mm")));
        }
        ConstraintKind::Spring => {
            ui_kit::row(ui, "Stiffness", |ui| {
                ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.stiffness).range(0.0..=1.0e9).speed(10.0).suffix(" N/mm"))
            });
        }
        ConstraintKind::FlowInlet | ConstraintKind::FlowVelocity => {
            ui_kit::row(ui, "Vx / Vy / Vz", |ui| {
                ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.flow_velocity[0]).speed(0.5).suffix(" m/s"));
                ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.flow_velocity[1]).speed(0.5).suffix(" m/s"));
                ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.flow_velocity[2]).speed(0.5).suffix(" m/s"));
            });
            ui_kit::row(ui, "Turb. Intensity", |ui| {
                ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.turbulence_intensity).range(0.1..=25.0).speed(0.2).suffix(" %"))
            });
        }
        ConstraintKind::FlowOutlet => {
            ui_kit::row(ui, "Gauge Pressure", |ui| {
                ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.pressure_pa).speed(100.0).suffix(" Pa"))
            });
        }
        ConstraintKind::FlowWall => {
            ui_kit::checkbox(ui, "Slip Wall (zero shear)", &mut app.sim.constraint_draft.wall_slip);
        }
        ConstraintKind::InitialVelocity => {
            ui_kit::row(ui, "Vx / Vy / Vz", |ui| {
                ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.initial_velocity[0]).speed(0.5).suffix(" m/s"));
                ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.initial_velocity[1]).speed(0.5).suffix(" m/s"));
                ui.add(egui::DragValue::new(&mut app.sim.constraint_draft.initial_velocity[2]).speed(0.5).suffix(" m/s"));
            });
        }
        _ => {}
    }

    draw_geom_refs_section(app, ui, false);

    // List existing constraints for multi-constraint editing / deletion.
    let existing: Vec<(String, String, String)> = crate::sim::overlay::active_study(app)
        .map(|s| s.constraints.iter().map(|c| (c.id.clone(), c.name.clone(), c.kind.label().to_string())).collect())
        .unwrap_or_default();
    if !existing.is_empty() {
        ui.add_space(t.space_4);
        ui_kit::text(ui, &format!("Study Constraints ({})", existing.len()), ui_kit::Text::Heading("sim_bc_list"));
        let mut to_edit: Option<String> = None;
        let mut to_delete: Option<String> = None;
        for (id, name, kind_label) in existing {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{name} · {kind_label}")).small().color(t.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui_kit::button(ui, "Del", ui_kit::Button::Small).clicked() {
                        to_delete = Some(id.clone());
                    }
                    if ui_kit::button(ui, "Edit", ui_kit::Button::Small).clicked() {
                        to_edit = Some(id);
                    }
                });
            });
        }
        if let Some(id) = to_delete {
            crate::sim::delete_constraint(app, &id);
        } else if let Some(id) = to_edit {
            crate::sim::edit_constraint(app, &id);
        }
    }
}

fn draw_load_body(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    ui_kit::text_row(ui, "Name", &mut app.sim.load_draft.name, "Force");

    let mut kind_idx = LOAD_KINDS.iter().position(|&k| k == app.sim.load_draft.kind).unwrap_or(0);
    let kind_labels: Vec<&str> = LOAD_KINDS.iter().map(|k| k.label()).collect();
    ui_kit::choice_row(ui, "Type", "sim_load_kind", &mut kind_idx, &kind_labels);
    if let Some(&new_kind) = LOAD_KINDS.get(kind_idx)
        && new_kind != app.sim.load_draft.kind
    {
        app.sim.load_draft.kind = new_kind;
        app.sim.load_draft.unit = default_unit_for_load(new_kind).to_string();
        if app.sim.load_draft.editing_id.is_none() {
            app.sim.load_draft.name = crate::sim::overlay::active_study(app)
                .map(|s| crate::sim::next_unique_name(s.loads.iter().map(|l| l.name.as_str()), new_kind.label()))
                .unwrap_or_else(|| new_kind.label().to_string());
        }
    }

    let unit_suffix = format!(" {}", app.sim.load_draft.unit);
    ui_kit::row(ui, "Value", |ui| {
        ui.add(egui::DragValue::new(&mut app.sim.load_draft.magnitude).range(0.0..=1.0e9).speed(10.0).fixed_decimals(1).suffix(unit_suffix))
    });

    if matches!(app.sim.load_draft.kind, LoadKind::ImpactImpulse | LoadKind::BlastWave | LoadKind::DynamicAcceleration) {
        ui_kit::row(ui, "Pulse Duration", |ui| {
            ui.add(egui::DragValue::new(&mut app.sim.load_draft.duration_ms).range(0.01..=5000.0).speed(0.25).suffix(" ms"))
        });
    }
    if app.sim.load_draft.kind == LoadKind::BlastWave {
        ui_kit::row(ui, "TNT Mass", |ui| {
            ui.add(egui::DragValue::new(&mut app.sim.load_draft.tnt_mass_kg).range(0.01..=100_000.0).speed(0.25).suffix(" kg"))
        });
        ui_kit::row(ui, "Detonation (mm)", |ui| {
            ui.add(egui::DragValue::new(&mut app.sim.load_draft.detonation_point[0]).speed(5.0).prefix("X "));
            ui.add(egui::DragValue::new(&mut app.sim.load_draft.detonation_point[1]).speed(5.0).prefix("Y "));
            ui.add(egui::DragValue::new(&mut app.sim.load_draft.detonation_point[2]).speed(5.0).prefix("Z "));
        });
    }

    let mut dir_idx = app.sim.load_draft.dir_mode.index();
    ui_kit::choice_row(ui, "Direction", "sim_load_dir", &mut dir_idx, &LoadDirMode::LABELS);
    app.sim.load_draft.dir_mode = LoadDirMode::from_index(dir_idx);

    if app.sim.load_draft.dir_mode == LoadDirMode::Custom {
        ui_kit::row(ui, "Dir X", |ui| ui.add(egui::DragValue::new(&mut app.sim.load_draft.custom_dir[0]).speed(0.05)));
        ui_kit::row(ui, "Dir Y", |ui| ui.add(egui::DragValue::new(&mut app.sim.load_draft.custom_dir[1]).speed(0.05)));
        ui_kit::row(ui, "Dir Z", |ui| ui.add(egui::DragValue::new(&mut app.sim.load_draft.custom_dir[2]).speed(0.05)));
    }

    let rev_label = if app.sim.load_draft.reversed { "⇄ Reverse Direction (Reversed)" } else { "⇄ Reverse Direction" };
    if ui_kit::action_row(ui, "sim_load_reverse", rev_label) {
        app.sim.load_draft.reversed = !app.sim.load_draft.reversed;
    }

    draw_geom_refs_section(app, ui, true);

    // List existing loads for multi-load editing / deletion.
    let existing: Vec<(String, String, f64, String)> = crate::sim::overlay::active_study(app)
        .map(|s| s.loads.iter().map(|l| (l.id.clone(), l.name.clone(), l.magnitude, l.unit.clone())).collect())
        .unwrap_or_default();
    if !existing.is_empty() {
        ui.add_space(t.space_4);
        ui_kit::text(ui, &format!("Study Loads ({})", existing.len()), ui_kit::Text::Heading("sim_load_list"));
        let mut to_edit: Option<String> = None;
        let mut to_delete: Option<String> = None;
        for (id, name, mag, unit) in existing {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{name} ({mag:.0} {unit})")).small().color(t.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui_kit::button(ui, "Del", ui_kit::Button::Small).clicked() {
                        to_delete = Some(id.clone());
                    }
                    if ui_kit::button(ui, "Edit", ui_kit::Button::Small).clicked() {
                        to_edit = Some(id);
                    }
                });
            });
        }
        if let Some(id) = to_delete {
            crate::sim::delete_load(app, &id);
        } else if let Some(id) = to_edit {
            crate::sim::edit_load(app, &id);
        }
    }
}

fn draw_show_result_body(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let Some(study) = crate::sim::overlay::active_study(app).cloned() else {
        ui_kit::value_row(ui, "Status", "No active study");
        return;
    };
    let Some(results) = &study.results else {
        ui_kit::value_row(ui, "Status", "Run a solver first");
        return;
    };

    ui_kit::text(ui, "Result Type", ui_kit::Text::Heading("sim_res_type"));
    let active_name = app.sim.active_result_field.clone().or_else(|| results.fields.first().map(|f| f.name.clone()));

    let mut none_selected = !app.sim.show_results_contour;
    if ui.radio(none_selected, "None").clicked() {
        app.sim.show_results_contour = false;
        none_selected = true;
    }

    let mut chosen_field: Option<String> = None;
    for field in &results.fields {
        let is_selected = !none_selected && active_name.as_deref() == Some(field.name.as_str());
        if ui.radio(is_selected, &field.name).clicked() {
            chosen_field = Some(field.name.clone());
        }
    }
    if let Some(name) = chosen_field {
        app.sim.active_result_field = Some(name);
        app.sim.show_results_contour = true;
    }

    let active_field =
        app.sim.active_result_field.as_deref().and_then(|n| results.fields.iter().find(|f| f.name == n)).or_else(|| results.fields.first());

    if let Some(field) = active_field {
        ui.add_space(t.space_4);
        let hist_style = if app.sim.show_histogram { ui_kit::Button::Primary } else { ui_kit::Button::Normal };
        if ui_kit::button(ui, "Histogram", hist_style).clicked() {
            app.sim.show_histogram = !app.sim.show_histogram;
        }
        ui_kit::value_row(ui, "Minimum", &format!("{:.4} {}", field.min_val, field.unit));
        ui_kit::value_row(ui, "Maximum", &format!("{:.4} {}", field.max_val, field.unit));
    }

    ui.add_space(t.space_6);
    ui_kit::text(ui, "Displacement Scaling", ui_kit::Text::Heading("sim_res_warp"));
    ui_kit::checkbox(ui, "Show", &mut app.sim.warp_enabled);
    let max_w = app.sim.warp_max.max(1.0);
    let min_w = app.sim.warp_min.min(max_w - 0.1);
    ui_kit::row(ui, "Scale", |ui| ui_kit::slider(ui, &mut app.sim.warp_factor, min_w..=max_w, ui_kit::Slider::default()));
    ui_kit::row(ui, "Factor", |ui| ui.add(egui::DragValue::new(&mut app.sim.warp_factor).range(0.0..=10_000.0).speed(0.5).fixed_decimals(2)));
    ui_kit::row(ui, "Slider maximum", |ui| ui.add(egui::DragValue::new(&mut app.sim.warp_max).range(1.0..=10_000.0).speed(1.0).fixed_decimals(1)));

    ui.add_space(t.space_6);
    ui_kit::text(ui, "Animation Control", ui_kit::Text::Heading("sim_res_anim"));
    ui_kit::row(ui, "Steps per cycle", |ui| ui.add(egui::DragValue::new(&mut app.sim.anim_steps).range(4..=120)));
    ui_kit::row(ui, "Number of cycles", |ui| ui.add(egui::DragValue::new(&mut app.sim.anim_cycles).range(1..=100)));
    ui_kit::row(ui, "Frame rate", |ui| ui.add(egui::DragValue::new(&mut app.sim.anim_fps).range(1.0..=60.0).suffix(" fps")));
    ui.horizontal(|ui| {
        if ui.radio(!app.sim.anim_half_cycle, "Full cycle").clicked() {
            app.sim.anim_half_cycle = false;
        }
        if ui.radio(app.sim.anim_half_cycle, "Half cycle").clicked() {
            app.sim.anim_half_cycle = true;
        }
    });
    ui_kit::checkbox(ui, "Dynamic contour colors", &mut app.sim.dynamic_contour_colors);
    if let Some(results) = study.results.as_ref() {
        if results.frames.len() > 1 {
            let max_idx = results.frames.len() - 1;
            app.sim.active_frame_idx = app.sim.active_frame_idx.min(max_idx);
            let time_ms = results.frames[app.sim.active_frame_idx].time_ms;
            ui_kit::row(ui, "Frame Scrubber", |ui| {
                ui.add(egui::Slider::new(&mut app.sim.active_frame_idx, 0..=max_idx).text(format!("t = {:.2} ms", time_ms)))
            });
        }
    }
    let anim_label = if app.sim.anim_playing { "Stop Animation" } else { "Start Animation" };
    if ui_kit::action_row(ui, "sim_anim_toggle", anim_label) {
        app.sim.anim_playing = !app.sim.anim_playing;
        if app.sim.anim_playing {
            app.sim.warp_enabled = true;
            app.sim.show_results_contour = true;
            app.sim.anim_elapsed = 0.0;
        }
    }

    ui.add_space(t.space_6);
    ui_kit::text(ui, "User-Defined Equation", ui_kit::Text::Heading("sim_res_eq"));
    ui_kit::text_row(ui, "Formula", &mut app.sim.user_equation, "P1 - P3");
    if ui_kit::action_row(ui, "sim_eq_calc", "Calculate") {
        if let Err(err) = crate::sim::evaluate_user_equation(app) {
            app.set_status(err, true);
        }
    }
    let hints_label = if app.sim.show_equation_hints { "▼ Hints User-Defined Equations" } else { "▶ Hints User-Defined Equations" };
    if ui_kit::button(ui, hints_label, ui_kit::Button::Ghost).clicked() {
        app.sim.show_equation_hints = !app.sim.show_equation_hints;
    }
    if app.sim.show_equation_hints {
        ui_kit::value_row(ui, "displacement", "x, y, z, disp");
        ui_kit::value_row(ui, "stress", "sxx, syy, szz, sxy, syz, szx");
        ui_kit::value_row(ui, "principal", "P1, P2, P3");
        ui_kit::value_row(ui, "von Mises / Tresca", "vM, MS");
        ui_kit::value_row(ui, "strain", "e");
    }
}

fn draw_pipeline_body(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let Some(study) = crate::sim::overlay::active_study(app).cloned() else {
        ui_kit::value_row(ui, "Status", "No active study");
        return;
    };
    let Some(results) = &study.results else {
        ui_kit::value_row(ui, "Status", "Run a solver first");
        return;
    };

    ui_kit::text(ui, "Warp Options", ui_kit::Text::Heading("sim_pipe_warp"));
    ui_kit::checkbox(ui, "Enable Warp Vector", &mut app.sim.warp_enabled);
    ui_kit::value_row(ui, "Vector", "Displacement");
    let max_w = app.sim.warp_max.max(1.0);
    let min_w = app.sim.warp_min.clamp(0.0, max_w - 0.1);
    ui_kit::row(ui, "Warp Scale", |ui| ui_kit::slider(ui, &mut app.sim.warp_factor, min_w..=max_w, ui_kit::Slider::default()));
    ui_kit::row(ui, "Minimum warp", |ui| ui.add(egui::DragValue::new(&mut app.sim.warp_min).range(0.0..=1000.0).speed(0.5)));
    ui_kit::row(ui, "Warp factor", |ui| ui.add(egui::DragValue::new(&mut app.sim.warp_factor).range(0.0..=10_000.0).speed(0.5)));
    ui_kit::row(ui, "Maximum warp", |ui| ui.add(egui::DragValue::new(&mut app.sim.warp_max).range(1.0..=10_000.0).speed(1.0)));

    ui.add_space(t.space_6);
    ui_kit::text(ui, "Result Display Options", ui_kit::Text::Heading("sim_pipe_disp"));
    let mut mode_idx = app.sim.result_display_mode.index();
    ui_kit::choice_row(ui, "Mode", "sim_pipe_mode", &mut mode_idx, &ResultDisplayMode::LABELS);
    app.sim.result_display_mode = ResultDisplayMode::from_index(mode_idx);

    let field_names: Vec<&str> = results.fields.iter().map(|f| f.name.as_str()).collect();
    if !field_names.is_empty() {
        let mut f_idx = app.sim.active_result_field.as_deref().and_then(|n| field_names.iter().position(|&fnm| fnm == n)).unwrap_or(0);
        ui_kit::choice_row(ui, "Field", "sim_pipe_field", &mut f_idx, &field_names);
        if let Some(&chosen) = field_names.get(f_idx) {
            app.sim.active_result_field = Some(chosen.to_string());
            app.sim.show_results_contour = true;
        }
    }

    let mut comp_idx = app.sim.result_component.index();
    ui_kit::choice_row(ui, "Component", "sim_pipe_comp", &mut comp_idx, &ResultComponent::LABELS);
    app.sim.result_component = ResultComponent::from_index(comp_idx);
    if matches!(app.sim.active_result_field.as_deref(), Some(n) if n.starts_with("Total Displacement") || n.starts_with("Displacement")) {
        let target = match app.sim.result_component {
            ResultComponent::Magnitude => "Total Displacement",
            ResultComponent::X => "Displacement X",
            ResultComponent::Y => "Displacement Y",
            ResultComponent::Z => "Displacement Z",
        };
        if results.fields.iter().any(|f| f.name == target) {
            app.sim.active_result_field = Some(target.to_string());
        }
    }

    ui_kit::row(ui, "Transparency", |ui| ui_kit::slider(ui, &mut app.sim.result_transparency, 0.0..=0.85, ui_kit::Slider::default()));

    ui.add_space(t.space_6);
    ui_kit::text(ui, "Data and Extractions", ui_kit::Text::Heading("sim_pipe_data"));
    ui_kit::value_row(ui, "Result Frame", &results.step_name);
    ui_kit::value_row(ui, "Solver", &results.solver_name);
    if let Some(m) = &study.mesh_data {
        ui_kit::value_row(ui, "Mesh", &format!("{} nodes · {} elems", m.node_count, m.element_count));
    }
    ui.add_space(t.space_4);
    ui.horizontal(|ui| {
        if ui_kit::button(ui, "Show Result...", ui_kit::Button::Small).clicked() {
            app.sim.open_panel = Some(SimTaskPanel::ShowResult);
        }
        if ui_kit::button(ui, "Histogram", ui_kit::Button::Small).clicked() {
            app.sim.show_histogram = !app.sim.show_histogram;
        }
    });
}

fn draw_solver_data_body(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let Some(study) = crate::sim::overlay::active_study(app).cloned() else {
        ui_kit::value_row(ui, "Status", "No active study");
        return;
    };
    let Some(results) = &study.results else {
        ui_kit::value_row(ui, "Status", "No solver output yet");
        return;
    };

    ui_kit::choice_row(
        ui,
        "View",
        "sim_dat_tab",
        &mut app.sim.solver_data_tab,
        &["Solver Output (.dat)", "Nodal Results Table", "Input Deck (.inp)"],
    );

    // Rich export actions: Open in DATA Spreadsheet (Primary green), Export CSV, Export VTK, Copy, Expand Table Window.
    let mut export_csv_clicked = false;
    let mut copy_csv_clicked = false;
    let mut open_data_clicked = false;
    let mut export_vtk_clicked = false;
    let mut save_raw_clicked = false;
    ui.add_space(t.space_4);
    ui.horizontal_wrapped(|ui| {
        if ui_kit::button(ui, "Open in DATA", ui_kit::Button::Primary).clicked() {
            open_data_clicked = true;
        }
        if ui_kit::button(ui, "Export CSV…", ui_kit::Button::Normal).clicked() {
            export_csv_clicked = true;
        }
        if ui_kit::button(ui, "Export VTK…", ui_kit::Button::Small).clicked() {
            export_vtk_clicked = true;
        }
        if ui_kit::button(ui, "Copy CSV", ui_kit::Button::Small).clicked() {
            copy_csv_clicked = true;
        }
        if draw_fit_expand_icon_button(ui, app.sim.show_solver_data_window, "Expand Solver Data Table in Window") {
            app.sim.show_solver_data_window = !app.sim.show_solver_data_window;
        }
    });

    if export_csv_clicked {
        let csv_text = crate::sim::build_results_csv(&study);
        let default_name = format!("{}_results.csv", study.name.to_ascii_lowercase());
        app.pick_save(&default_name, &["csv"], move |app, path| {
            let Some(path) = path else { return };
            match std::fs::write(&path, csv_text) {
                Ok(()) => app.set_status(format!("Exported CSV to {path}"), false),
                Err(e) => app.set_status(format!("Failed to write CSV: {e}"), true),
            }
        });
    }
    if copy_csv_clicked {
        let csv_text = crate::sim::build_results_csv(&study);
        ui.ctx().copy_text(csv_text);
        app.set_status("Copied nodal results CSV to clipboard.", false);
    }
    if export_vtk_clicked {
        let vtk_text = crate::sim::build_results_vtk(&study);
        let default_name = format!("{}_results.vtk", study.name.to_ascii_lowercase());
        app.pick_save(&default_name, &["vtk"], move |app, path| {
            let Some(path) = path else { return };
            match std::fs::write(&path, vtk_text) {
                Ok(()) => app.set_status(format!("Exported VTK to {path}"), false),
                Err(e) => app.set_status(format!("Failed to write VTK: {e}"), true),
            }
        });
    }
    if open_data_clicked {
        if let Err(err) = crate::sim::copy_results_to_data_spreadsheet(app) {
            app.set_status(err, true);
        }
        return;
    }

    ui.add_space(t.space_4);
    if app.sim.solver_data_tab == 1 {
        ui_kit::text(ui, "Field Summary", ui_kit::Text::Heading("sim_dat_summary"));
        for field in &results.fields {
            ui_kit::value_row(ui, &field.name, &format!("{:.3} .. {:.3} {}", field.min_val, field.max_val, field.unit));
        }
        ui.add_space(t.space_4);
        let total_nodes = study.mesh_data.as_ref().map(|m| m.nodes.len()).unwrap_or(0);
        let preview_cap = total_nodes.min(200);
        ui.horizontal(|ui| {
            ui_kit::text(ui, &format!("Nodal Table ({preview_cap} of {total_nodes})"), ui_kit::Text::Heading("sim_dat_preview"));
            if ui_kit::button(ui, "Full Table Window", ui_kit::Button::Small).clicked() {
                app.sim.show_solver_data_window = true;
                app.sim.solver_data_win_tab = 0;
            }
        });
        draw_solver_data_table_grid(app, ui, &study, results, "sc_sim_dat_inline_grid", 240.0, Some(200));
        return;
    }

    let (content, ext, raw_label) = if app.sim.solver_data_tab == 0 {
        let txt = if results.dat_text.trim().is_empty() { "Solver produced no .dat text output." } else { results.dat_text.as_str() };
        (txt, "dat", "Save .dat…")
    } else {
        let txt = if results.inp_text.trim().is_empty() { "No input deck recorded." } else { results.inp_text.as_str() };
        (txt, "inp", "Save .inp…")
    };

    ui.horizontal(|ui| {
        if ui_kit::button(ui, "Copy Text", ui_kit::Button::Small).clicked() {
            ui.ctx().copy_text(content.to_string());
            app.set_status("Copied solver file text to clipboard.", false);
        }
        if ui_kit::button(ui, raw_label, ui_kit::Button::Small).clicked() {
            save_raw_clicked = true;
        }
    });
    if save_raw_clicked {
        let owned = content.to_string();
        let default_name = format!("{}.{ext}", study.name.to_ascii_lowercase());
        app.pick_save(&default_name, &[ext], move |app, path| {
            let Some(path) = path else { return };
            match std::fs::write(&path, owned) {
                Ok(()) => app.set_status(format!("Saved {path}"), false),
                Err(e) => app.set_status(format!("Failed to save file: {e}"), true),
            }
        });
    }
    ui.add_space(t.space_4);
    egui::ScrollArea::both().max_height(320.0).show(ui, |ui| {
        ui.add(egui::Label::new(egui::RichText::new(content).monospace().size(11.0).color(t.text)).wrap_mode(egui::TextWrapMode::Extend));
    });
}

fn draw_histogram_window(app: &mut SolveApp, ctx: &egui::Context) {
    let Some(study) = crate::sim::overlay::active_study(app).cloned() else {
        app.sim.show_histogram = false;
        return;
    };
    let Some(results) = &study.results else {
        app.sim.show_histogram = false;
        return;
    };
    let field = app.sim.active_result_field.as_deref().and_then(|n| results.fields.iter().find(|f| f.name == n)).or_else(|| results.fields.first());
    let Some(field) = field else {
        return;
    };

    let t = Tokens::get();
    let title = format!("Histogram — {}", field.name);
    let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_sim_histogram_win"), "show-result", &title)
        .cards(2.8)
        .actions("", "Close", None)
        .show(ctx, true, |ui| {
            let vals: Vec<f64> = if !field.values.is_empty() {
                field.values.clone()
            } else {
                field.normalized_values.iter().map(|&n| field.min_val + f64::from(n) * (field.max_val - field.min_val)).collect()
            };
            if vals.is_empty() {
                ui_kit::value_row(ui, "Status", "No nodal values");
                return;
            }
            const BINS: usize = 24;
            let mut counts = [0usize; BINS];
            let mn = field.min_val;
            let mx = field.max_val;
            let span = (mx - mn).max(1e-12);
            let mut sum = 0.0_f64;
            for &v in &vals {
                sum += v;
                let frac = ((v - mn) / span).clamp(0.0, 0.999999);
                let bin = (frac * BINS as f64) as usize;
                counts[bin.min(BINS - 1)] += 1;
            }
            let mean = sum / (vals.len() as f64);
            let max_count = counts.iter().copied().max().unwrap_or(1).max(1);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("Nodes: {}", vals.len())).small().color(t.text_dim));
                ui.separator();
                ui.label(egui::RichText::new(format!("Min: {mn:.3} {}", field.unit)).small().color(t.text));
                ui.separator();
                ui.label(egui::RichText::new(format!("Mean: {mean:.3} {}", field.unit)).small().color(t.text));
                ui.separator();
                ui.label(egui::RichText::new(format!("Max: {mx:.3} {}", field.unit)).small().color(t.text));
            });
            ui.add_space(t.space_4);

            let desired = egui::vec2(ui.available_width().max(320.0), 220.0);
            let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, t.radius_sm, t.surface_fill);
            painter.rect_stroke(rect, t.radius_sm, egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);

            let plot = rect.shrink2(egui::vec2(44.0, 26.0));
            let grid_stroke = egui::Stroke::new(0.7, t.border.gamma_multiply(0.55));
            for g in 0..=4 {
                let frac = g as f32 / 4.0;
                let y = plot.bottom() - frac * plot.height();
                painter.line_segment([egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)], grid_stroke);
                let tick_val = ((max_count as f32) * frac).round() as usize;
                painter.text(
                    egui::pos2(plot.left() - 6.0, y),
                    egui::Align2::RIGHT_CENTER,
                    tick_val.to_string(),
                    egui::FontId::proportional(10.0),
                    t.text_dim,
                );
            }

            let bw = plot.width() / (BINS as f32);
            let hover_pos = resp.hover_pos();
            let mut hovered_bin: Option<(usize, usize, f64, f64)> = None;
            for (i, &c) in counts.iter().enumerate() {
                let h = (c as f32 / max_count as f32) * plot.height();
                let x0 = plot.left() + (i as f32) * bw + 1.0;
                let x1 = plot.left() + ((i + 1) as f32) * bw - 1.0;
                let bar = egui::Rect::from_min_max(egui::pos2(x0, plot.bottom() - h), egui::pos2(x1.max(x0 + 1.0), plot.bottom()));
                let t_norm = (i as f32 + 0.5) / (BINS as f32);
                let col = crate::sim::overlay::jet_color(t_norm);
                painter.rect_filled(bar, 1.0, col);
                if let Some(hp) = hover_pos
                    && hp.x >= x0
                    && hp.x <= x1
                    && plot.y_range().contains(hp.y)
                {
                    let lo = mn + span * (i as f64 / BINS as f64);
                    let hi = mn + span * ((i + 1) as f64 / BINS as f64);
                    hovered_bin = Some((i, c, lo, hi));
                    painter.rect_stroke(bar, 1.0, egui::Stroke::new(1.5, t.text), egui::StrokeKind::Outside);
                }
            }

            // X-axis min/mid/max labels.
            painter.text(
                egui::pos2(plot.left(), plot.bottom() + 6.0),
                egui::Align2::LEFT_TOP,
                format!("{mn:.2}"),
                egui::FontId::proportional(10.0),
                t.text_dim,
            );
            painter.text(
                egui::pos2(plot.center().x, plot.bottom() + 6.0),
                egui::Align2::CENTER_TOP,
                format!("{:.2} {}", (mn + mx) * 0.5, field.unit),
                egui::FontId::proportional(10.0),
                t.text_dim,
            );
            painter.text(
                egui::pos2(plot.right(), plot.bottom() + 6.0),
                egui::Align2::RIGHT_TOP,
                format!("{mx:.2}"),
                egui::FontId::proportional(10.0),
                t.text_dim,
            );

            if let Some((_, c, lo, hi)) = hovered_bin {
                painter.text(
                    egui::pos2(plot.right() - 4.0, plot.top() + 4.0),
                    egui::Align2::RIGHT_TOP,
                    format!("[{lo:.2}..{hi:.2}] {c} nodes"),
                    egui::FontId::proportional(10.5),
                    t.text,
                );
            }
        });

    if closed || action != ui_kit::Action::None {
        app.sim.show_histogram = false;
    }
}

fn draw_fit_expand_icon_button(ui: &mut egui::Ui, active: bool, tooltip: &str) -> bool {
    let t = Tokens::get();
    let size = egui::vec2(26.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = resp.hovered();
    let bg = if active {
        t.accent_soft
    } else if hovered {
        t.hover
    } else {
        t.control_fill
    };
    let border = if active {
        t.accent
    } else if hovered {
        t.text_dim
    } else {
        t.control_border
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, t.radius_sm, bg);
    painter.rect_stroke(rect, t.radius_sm, egui::Stroke::new(1.0, border), egui::StrokeKind::Inside);
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(15.0));
    let mode = if hovered || active { "fit_all_on" } else { "fit_all_off" };
    crate::icons::paint_icon(&painter, icon_rect, mode, 1.0);
    resp.backing_on_hover_text(tooltip).clicked()
}

fn field_node_value(field: &tanit_engine::doc::sim_study::ResultField, idx: usize) -> f64 {
    field
        .values
        .get(idx)
        .copied()
        .or_else(|| field.normalized_values.get(idx).map(|&n| field.min_val + f64::from(n) * (field.max_val - field.min_val)))
        .unwrap_or(0.0)
}

fn draw_solver_data_table_grid(
    app: &mut SolveApp,
    ui: &mut egui::Ui,
    study: &tanit_engine::doc::sim_study::SimulationStudy,
    results: &tanit_engine::doc::sim_study::SimResults,
    grid_id: &str,
    max_height: f32,
    row_cap: Option<usize>,
) {
    let t = Tokens::get();
    let nodes = study.mesh_data.as_ref().map(|m| m.nodes.as_slice()).unwrap_or(&[]);
    if nodes.is_empty() {
        ui_kit::value_row(ui, "Status", "No mesh nodes available");
        return;
    }

    let filter = app.sim.solver_data_search.trim().to_ascii_lowercase();
    let mut row_indices: Vec<usize> = (0..nodes.len())
        .filter(|&i| {
            if filter.is_empty() {
                return true;
            }
            let p = nodes[i];
            let node_str = (i + 1).to_string();
            node_str.contains(&filter) || format!("{:.2} {:.2} {:.2}", p[0], p[1], p[2]).contains(&filter)
        })
        .collect();

    if let Some(sort_col) = app.sim.solver_data_sort_col {
        let desc = app.sim.solver_data_sort_desc;
        row_indices.sort_by(|&a, &b| {
            let va = match sort_col {
                0 => (a + 1) as f64,
                1 => nodes[a][0],
                2 => nodes[a][1],
                3 => nodes[a][2],
                c => results.fields.get(c - 4).map(|f| field_node_value(f, a)).unwrap_or(0.0),
            };
            let vb = match sort_col {
                0 => (b + 1) as f64,
                1 => nodes[b][0],
                2 => nodes[b][1],
                3 => nodes[b][2],
                c => results.fields.get(c - 4).map(|f| field_node_value(f, b)).unwrap_or(0.0),
            };
            let ord = va.partial_cmp(&vb).unwrap_or(std::cmp::Ordering::Equal);
            if desc { ord.reverse() } else { ord }
        });
    }

    let total_matched = row_indices.len();
    if let Some(cap) = row_cap {
        row_indices.truncate(cap);
    }

    let col_headers: Vec<String> = {
        let mut h = vec!["Node".into(), "X (mm)".into(), "Y (mm)".into(), "Z (mm)".into()];
        for f in &results.fields {
            if f.unit.is_empty() {
                h.push(f.name.clone());
            } else {
                h.push(format!("{} ({})", f.name, f.unit));
            }
        }
        h
    };

    egui::ScrollArea::both().max_height(max_height).show(ui, |ui| {
        egui::Grid::new(grid_id).striped(true).spacing([12.0, 4.0]).min_col_width(64.0).show(ui, |ui| {
            for (ci, header) in col_headers.iter().enumerate() {
                let arrow = if app.sim.solver_data_sort_col == Some(ci) { if app.sim.solver_data_sort_desc { " ▼" } else { " ▲" } } else { "" };
                let btn_label = format!("{header}{arrow}");
                let resp = ui.add(egui::Button::new(egui::RichText::new(btn_label).strong().size(11.5).color(t.text)).frame(false));
                if resp.clicked() {
                    if app.sim.solver_data_sort_col == Some(ci) {
                        app.sim.solver_data_sort_desc = !app.sim.solver_data_sort_desc;
                    } else {
                        app.sim.solver_data_sort_col = Some(ci);
                        app.sim.solver_data_sort_desc = ci >= 4;
                    }
                }
            }
            ui.end_row();

            for &idx in &row_indices {
                let p = nodes[idx];
                ui.label(egui::RichText::new(format!("{}", idx + 1)).monospace().size(11.0).color(t.text));
                ui.label(egui::RichText::new(format!("{:.3}", p[0])).monospace().size(11.0).color(t.text_dim));
                ui.label(egui::RichText::new(format!("{:.3}", p[1])).monospace().size(11.0).color(t.text_dim));
                ui.label(egui::RichText::new(format!("{:.3}", p[2])).monospace().size(11.0).color(t.text_dim));
                for f in &results.fields {
                    let v = field_node_value(f, idx);
                    ui.label(egui::RichText::new(format!("{v:.4}")).monospace().size(11.0).color(t.text));
                }
                ui.end_row();
            }
        });
    });

    if row_indices.len() < total_matched {
        ui.add_space(t.space_2);
        ui.label(
            egui::RichText::new(format!("Showing {} of {} matching nodes (open Full Table Window for all rows).", row_indices.len(), total_matched))
                .small()
                .color(t.text_dim),
        );
    }
}

fn draw_solver_data_window(app: &mut SolveApp, ctx: &egui::Context) {
    let Some(study) = crate::sim::overlay::active_study(app).cloned() else {
        app.sim.show_solver_data_window = false;
        return;
    };
    let Some(results) = &study.results else {
        app.sim.show_solver_data_window = false;
        return;
    };

    let t = Tokens::get();
    let title = format!("Solver Data Table — {}", study.name);
    let mut open_data_clicked = false;
    let mut export_csv_clicked = false;
    let mut export_vtk_clicked = false;
    let mut copy_csv_clicked = false;
    let mut save_raw_clicked: Option<(&'static str, String)> = None;

    let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_sim_solver_data_win"), "display-mesh-info", &title)
        .cards(4.2)
        .actions("", "Close", None)
        .show(ctx, true, |ui| {
            ui_kit::choice_row(
                ui,
                "View",
                "sim_dat_win_tab",
                &mut app.sim.solver_data_win_tab,
                &["Nodal Results Table", "Field Summary", "Solver Output (.dat)", "Input Deck (.inp)"],
            );
            ui.add_space(t.space_4);

            ui.horizontal_wrapped(|ui| {
                if ui_kit::button(ui, "Open in DATA", ui_kit::Button::Primary).clicked() {
                    open_data_clicked = true;
                }
                if ui_kit::button(ui, "Export CSV…", ui_kit::Button::Normal).clicked() {
                    export_csv_clicked = true;
                }
                if ui_kit::button(ui, "Export VTK…", ui_kit::Button::Small).clicked() {
                    export_vtk_clicked = true;
                }
                if ui_kit::button(ui, "Copy CSV", ui_kit::Button::Small).clicked() {
                    copy_csv_clicked = true;
                }
                if app.sim.solver_data_win_tab == 0 {
                    ui.separator();
                    ui.label(egui::RichText::new("Filter:").small().color(t.text_dim));
                    ui.add(egui::TextEdit::singleline(&mut app.sim.solver_data_search).desired_width(140.0).hint_text("Node # or coord"));
                }
            });
            ui.add_space(t.space_4);

            match app.sim.solver_data_win_tab {
                0 => {
                    let node_count = study.mesh_data.as_ref().map(|m| m.nodes.len()).unwrap_or(0);
                    let elem_count = study.mesh_data.as_ref().map(|m| m.element_count).unwrap_or(0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("Solver: {}", results.solver_name)).small().color(t.text_dim));
                        ui.separator();
                        ui.label(egui::RichText::new(format!("Nodes: {node_count}")).small().color(t.text_dim));
                        ui.separator();
                        ui.label(egui::RichText::new(format!("Elements: {elem_count}")).small().color(t.text_dim));
                        ui.separator();
                        ui.label(egui::RichText::new("Click any column header to sort").small().color(t.accent));
                    });
                    ui.add_space(t.space_4);
                    draw_solver_data_table_grid(app, ui, &study, results, "sc_sim_dat_window_grid", 360.0, None);
                }
                1 => {
                    ui_kit::text(ui, "Result Field Statistics", ui_kit::Text::Heading("sim_dat_win_stats"));
                    egui::ScrollArea::both().max_height(340.0).show(ui, |ui| {
                        egui::Grid::new("sc_sim_dat_stats_grid").striped(true).spacing([16.0, 5.0]).show(ui, |ui| {
                            for h in ["Field", "Unit", "Min", "Mean", "Max", "Peak Node"] {
                                ui.label(egui::RichText::new(h).strong().size(12.0).color(t.text));
                            }
                            ui.end_row();
                            let n_nodes = study.mesh_data.as_ref().map(|m| m.nodes.len()).unwrap_or(0);
                            for field in &results.fields {
                                let mut sum = 0.0_f64;
                                let mut cnt = 0usize;
                                let mut peak_node = 1usize;
                                let mut peak_val = f64::NEG_INFINITY;
                                for i in 0..n_nodes {
                                    let v = field_node_value(field, i);
                                    sum += v;
                                    cnt += 1;
                                    if v > peak_val {
                                        peak_val = v;
                                        peak_node = i + 1;
                                    }
                                }
                                let mean = if cnt > 0 { sum / (cnt as f64) } else { 0.0 };
                                ui.label(egui::RichText::new(&field.name).size(11.5).color(t.text));
                                ui.label(egui::RichText::new(&field.unit).size(11.5).color(t.text_dim));
                                ui.label(egui::RichText::new(format!("{:.4}", field.min_val)).monospace().size(11.5).color(t.text));
                                ui.label(egui::RichText::new(format!("{mean:.4}")).monospace().size(11.5).color(t.text));
                                ui.label(egui::RichText::new(format!("{:.4}", field.max_val)).monospace().size(11.5).color(t.text));
                                ui.label(egui::RichText::new(format!("#{peak_node}")).monospace().size(11.5).color(t.accent));
                                ui.end_row();
                            }
                        });
                    });
                }
                tab => {
                    let (content, ext, save_label) = if tab == 2 {
                        let txt = if results.dat_text.trim().is_empty() { "Solver produced no .dat text output." } else { results.dat_text.as_str() };
                        (txt, "dat", "Save .dat…")
                    } else {
                        let txt = if results.inp_text.trim().is_empty() { "No input deck recorded." } else { results.inp_text.as_str() };
                        (txt, "inp", "Save .inp…")
                    };
                    ui.horizontal(|ui| {
                        if ui_kit::button(ui, "Copy Text", ui_kit::Button::Small).clicked() {
                            ui.ctx().copy_text(content.to_string());
                            app.set_status("Copied solver text to clipboard.", false);
                        }
                        if ui_kit::button(ui, save_label, ui_kit::Button::Small).clicked() {
                            save_raw_clicked = Some((ext, content.to_string()));
                        }
                    });
                    ui.add_space(t.space_4);
                    egui::ScrollArea::both().max_height(360.0).show(ui, |ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(content).monospace().size(11.0).color(t.text)).wrap_mode(egui::TextWrapMode::Extend),
                        );
                    });
                }
            }
        });

    if export_csv_clicked {
        let csv_text = crate::sim::build_results_csv(&study);
        let default_name = format!("{}_results.csv", study.name.to_ascii_lowercase());
        app.pick_save(&default_name, &["csv"], move |app, path| {
            let Some(path) = path else { return };
            match std::fs::write(&path, csv_text) {
                Ok(()) => app.set_status(format!("Exported CSV to {path}"), false),
                Err(e) => app.set_status(format!("Failed to write CSV: {e}"), true),
            }
        });
    }
    if copy_csv_clicked {
        let csv_text = crate::sim::build_results_csv(&study);
        ctx.copy_text(csv_text);
        app.set_status("Copied nodal results CSV to clipboard.", false);
    }
    if export_vtk_clicked {
        let vtk_text = crate::sim::build_results_vtk(&study);
        let default_name = format!("{}_results.vtk", study.name.to_ascii_lowercase());
        app.pick_save(&default_name, &["vtk"], move |app, path| {
            let Some(path) = path else { return };
            match std::fs::write(&path, vtk_text) {
                Ok(()) => app.set_status(format!("Exported VTK to {path}"), false),
                Err(e) => app.set_status(format!("Failed to write VTK: {e}"), true),
            }
        });
    }
    if let Some((ext, owned)) = save_raw_clicked {
        let default_name = format!("{}.{ext}", study.name.to_ascii_lowercase());
        app.pick_save(&default_name, &[ext], move |app, path| {
            let Some(path) = path else { return };
            match std::fs::write(&path, owned) {
                Ok(()) => app.set_status(format!("Saved {path}"), false),
                Err(e) => app.set_status(format!("Failed to save file: {e}"), true),
            }
        });
    }
    if open_data_clicked && let Err(err) = crate::sim::copy_results_to_data_spreadsheet(app) {
        app.set_status(err, true);
    }

    if closed || action != ui_kit::Action::None {
        app.sim.show_solver_data_window = false;
    }
}

/// Non-blocking floating suggestion card (toast) in the bottom-right corner above the status bar
/// shown when returning to SIM after editing CAD geometry in Design.
pub fn draw_stale_geometry_toast(app: &mut SolveApp, ctx: &egui::Context) {
    if !crate::sim::should_show_stale_toast(app) {
        crate::shell::register_panel(app, "sim:stale_toast", None);
        return;
    }
    let Some(study) = crate::sim::overlay::active_study(app).cloned() else {
        crate::shell::register_panel(app, "sim:stale_toast", None);
        return;
    };

    let t = Tokens::get();
    let vp = crate::agent_chat::tool_space(app, crate::shell::content_rect(app, app.viewport.rect.unwrap_or_else(|| ctx.content_rect())));
    if !vp.is_finite() || !vp.is_positive() {
        return;
    }
    let safe = crate::shell::bottom_readout_rect(app, vp);
    let mut right_x = safe.right() - 12.0;
    let bottom_y = safe.bottom() - 12.0;
    if let Some(drect) = app.viewport.dialog_rect
        && drect.is_finite()
        && drect.right() > safe.right() - 48.0
        && drect.bottom() > safe.bottom() - 180.0
    {
        right_x = (drect.left() - t.space_12).max(safe.left() + 280.0);
    }

    let mut dismiss_clicked = false;
    let mut update_clicked = false;
    let mut new_sim_clicked = false;

    let area_resp = ui_kit::Container::new(ctx, ui_kit::Surface::Toast)
        .area(egui::Id::unique("sc_sim_stale_geometry_toast"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(egui::pos2(right_x, bottom_y))
        .constrain(true)
        .show(ctx, |ui| {
            let frame = ui_kit::Container::completion_notice_frame(ctx).inner_margin(egui::Margin::same(12));
            ui_kit::Container::show_backing(ui, frame, |ui| {
                ui.set_max_width(304.0);
                ui.horizontal(|ui| {
                    let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                    crate::icons::paint_icon(ui.painter(), icon_rect, "refresh", 1.0);
                    ui.label(egui::RichText::new(format!("{} Out of Date", study.name)).strong().size(t.font_label).color(t.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let x_btn = ui.add(egui::Button::new(egui::RichText::new("×").size(14.0).color(t.text_dim)).frame(false));
                        if x_btn.backing_on_hover_text("Dismiss").clicked() {
                            dismiss_clicked = true;
                        }
                    });
                });
                ui.add_space(t.space_4);
                ui.label(egui::RichText::new("CAD geometry changed. Update this study or clone into a new study.").small().color(t.text_dim));
                ui.add_space(t.space_8);
                ui.horizontal(|ui| {
                    if ui_kit::button(ui, "Update SIM", ui_kit::Button::Primary)
                        .backing_on_hover_text("Re-map references onto updated CAD, remesh, and re-run solver on this study")
                        .clicked()
                    {
                        update_clicked = true;
                    }
                    if ui_kit::button(ui, "New SIM", ui_kit::Button::Normal)
                        .backing_on_hover_text("Clone setup into a new study, re-map references, remesh, and solve")
                        .clicked()
                    {
                        new_sim_clicked = true;
                    }
                });
            });
        });

    crate::shell::register_panel(app, "sim:stale_toast", Some(area_resp.response.rect));

    if dismiss_clicked {
        app.sim.stale_notice_dismissed = true;
    } else if update_clicked {
        if let Err(err) = crate::sim::update_active_study_from_cad(app) {
            app.set_status(err, true);
        }
    } else if new_sim_clicked && let Err(err) = crate::sim::clone_and_update_study_from_cad(app) {
        app.set_status(err, true);
    }
}
