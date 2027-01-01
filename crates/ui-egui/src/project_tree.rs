//! Project tree orchestration: synchronizes [`tanit_engine::doc::project_model::Project`]
//! with the active tab's CAD session, DATA workbooks, and engineering environments (`PCB`, `SIM`,
//! `CAM`).
//!
//! Each top-level application tab owns a completely independent [`Project`] (stored on `SolveApp`
//! for the active tab and on `DocSlot` for background tabs). Operations in one tab never leak
//! into or mutate another tab's project.

use std::sync::Arc;

use tanit_engine::Session;
use tanit_engine::doc::project_model::{EnvironmentDocumentData, EnvironmentKind, Project, TreePresentationMode};
use tanit_views::ViewKind;

use crate::SolveApp;
use crate::documents;

/// Build the initial [`Project`] for a freshly created or opened tab's `Session`.
pub(crate) fn project_for_session(session: &Session) -> Project {
    if let Some(proj) = session.doc.project.as_ref() {
        let mut restored = (**proj).clone();
        if let Some(cad_env) = restored.environments.iter_mut().find(|e| e.kind == EnvironmentKind::Cad) {
            let idx = cad_env.documents.iter().position(|d| d.id == session.document_id).unwrap_or(0);
            if let Some(active_doc) = cad_env.documents.get_mut(idx) {
                active_doc.data = EnvironmentDocumentData::Cad { document: None };
            }
        }
        return restored;
    }
    let is_blank = session.path.is_none()
        && session.doc.features.is_empty()
        && session.doc.params.is_empty()
        && session.doc.components.is_empty()
        && session.doc.spreadsheet.is_none();
    if is_blank {
        return Project::default();
    }
    let mut proj = Project::from_legacy_document(&session.doc);
    // Align the CAD ProjectDocument ID with this Session's live document_id.
    if let Some(cad_env) = proj.environments.iter_mut().find(|e| e.kind == EnvironmentKind::Cad)
        && let Some(cad_doc) = cad_env.documents.first_mut()
    {
        let old_id = std::mem::replace(&mut cad_doc.id, session.document_id.clone());
        if proj.active_document_id.as_deref() == Some(old_id.as_str()) {
            proj.active_document_id = Some(session.document_id.clone());
        }
    }
    proj
}

/// Synchronize the active tab's `app.project` with `app.session` (never touching other tabs).
pub(crate) fn sync_from_sessions(app: &mut SolveApp) {
    // On a fresh launch before the user creates or opens anything, keep the project empty until
    // they leave the home page or modify the blank document.
    if app.project.total_documents() == 0 && app.home.open && documents::active_is_blank(app) {
        return;
    }

    let id = app.session.document_id.clone();
    let dirty = app.session.is_dirty();
    let raw_name = app.session.doc.name.trim().to_string();
    let name = if raw_name.is_empty() {
        if let Some(existing) = app.project.document(&id) {
            existing.name.clone()
        } else {
            let generated = app.project.next_document_name(EnvironmentKind::Cad);
            Arc::make_mut(&mut app.session.doc).name = generated.clone();
            generated
        }
    } else {
        raw_name
    };

    let doc = app.project.register_cad_document(id.clone(), name.clone());
    if doc.name != name {
        doc.name = name;
    }
    doc.modified = dirty;

    let active_valid = app.project.active_document_id.as_deref().is_some_and(|aid| app.project.document(aid).is_some());
    if !active_valid {
        app.project.active_document_id = Some(id);
    }
}

/// Park the current live `app.session.doc` inside `app.project` before switching to another CAD
/// document within the same project.
fn park_active_cad_document(app: &mut SolveApp) {
    let active_id = app.session.document_id.clone();
    let mut snapshot = (*app.session.doc).clone();
    snapshot.project = None;
    let dirty = app.session.is_dirty();
    if let Some(proj_doc) = app.project.document_mut(&active_id)
        && proj_doc.environment == EnvironmentKind::Cad
    {
        proj_doc.name = snapshot.name.clone();
        proj_doc.modified = dirty;
        proj_doc.data = EnvironmentDocumentData::Cad { document: Some(Box::new(snapshot)) };
    }
}

/// Switch to an existing document in `env` if present, or create a new document in `env`.
pub(crate) fn switch_or_create_environment(app: &mut SolveApp, env: EnvironmentKind) {
    if let Some(doc_id) = app.project.environment(env).and_then(|e| e.documents.first()).map(|d| d.id.clone()) {
        activate_document(app, &doc_id);
    } else {
        create_document(app, env, None);
    }
}

/// Create a new document in `env` inside the current tab's `Project`.
pub(crate) fn create_document(app: &mut SolveApp, env: EnvironmentKind, name: Option<String>) -> String {
    sync_from_sessions(app);
    match env {
        EnvironmentKind::Cad => {
            let doc_name = name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| app.project.next_document_name(EnvironmentKind::Cad));
            if app.project.total_documents() == 0 && documents::active_is_blank(app) {
                app.home.open = false;
                crate::prefs::apply_new_design(app);
                Arc::make_mut(&mut app.session.doc).name = doc_name.clone();
                let id = app.session.document_id.clone();
                app.project.register_cad_document(id.clone(), doc_name);
                app.project.activate_document(&id);
                if app.docs.views.active().kind == ViewKind::Data {
                    documents::view_open(app, ViewKind::Model, None, true);
                }
                id
            } else {
                app.home.open = false;
                // Park the currently live CAD document into this tab's Project, then replace
                // `app.session` in-place with the new CAD document (staying in the same tab).
                park_active_cad_document(app);
                let mut next = Session::default();
                Arc::make_mut(&mut next.doc).name = doc_name.clone();
                let id = next.document_id.clone();
                app.session.replace_design(next);
                crate::prefs::apply_new_design(app);
                app.project.register_cad_document(id.clone(), doc_name);
                app.project.activate_document(&id);
                if app.docs.views.active().kind == ViewKind::Data {
                    documents::view_open(app, ViewKind::Model, None, true);
                }
                id
            }
        }
        EnvironmentKind::Data => {
            app.home.open = false;
            let doc_id = app.project.create_document(EnvironmentKind::Data, name, None).id.clone();
            app.project.activate_document(&doc_id);
            app.data_workspace_state = None;
            documents::view_open(app, ViewKind::Data, None, true);
            doc_id
        }
        EnvironmentKind::Pcb | EnvironmentKind::Sim | EnvironmentKind::Cam => {
            app.home.open = false;
            let doc = app.project.create_document(env, name, None);
            let doc_id = doc.id.clone();
            let doc_name = doc.name.clone();
            app.project.activate_document(&doc_id);
            app.set_status(format!("Created {} document: {doc_name}", env.label()), false);
            doc_id
        }
    }
}

/// Activate a document by its ID within the current tab's `Project`.
pub(crate) fn activate_document(app: &mut SolveApp, doc_id: &str) -> bool {
    sync_from_sessions(app);
    let was_sim = app.project.active_document().is_some_and(|d| d.environment == EnvironmentKind::Sim);
    let Some(env) = app.project.document(doc_id).map(|d| d.environment) else {
        return false;
    };
    if let Some(reason) = crate::plugin_workspaces::leave_best_effort(app) {
        app.messages.push(&reason, true, crate::now_ms());
    }
    if env != EnvironmentKind::Sim {
        app.sim.open_panel = None;
        if was_sim {
            app.sim.stale_notice_dismissed = true;
        }
    }
    match env {
        EnvironmentKind::Cad => {
            if app.session.document_id != doc_id {
                let target_doc = app.project.document_mut(doc_id).and_then(|d| match &mut d.data {
                    EnvironmentDocumentData::Cad { document } => document.take().map(|b| *b),
                    _ => None,
                });
                let Some(mut target_doc) = target_doc else {
                    return false;
                };
                target_doc.project = None;
                park_active_cad_document(app);
                let mut next = Session::new(target_doc);
                next.document_id = doc_id.to_string();
                app.session.replace_design(next);
            }
            app.project.activate_document(doc_id);
            if app.docs.views.active().kind == ViewKind::Data {
                documents::view_open(app, ViewKind::Model, None, true);
            }
            if app.ui.tab.starts_with("SIM ") || crate::workspace::DATA_TABS.contains(&app.ui.tab.as_str()) || app.ui.tab.is_empty() {
                app.ui.tab = "MODEL".into();
            }
            true
        }
        EnvironmentKind::Data => {
            if crate::render_workspace::active(app) {
                let _ = crate::render_workspace::enter(app, false);
            }
            if crate::drawing_workspace::active(app) {
                let _ = crate::drawing_workspace::enter(app, false);
            }
            app.model_workspace = crate::workspace::ModelWorkspace::Design;
            let already_active = app.project.active_document_id.as_deref() == Some(doc_id);
            app.project.activate_document(doc_id);
            if !already_active {
                app.data_workspace_state = None;
            }
            documents::view_open(app, ViewKind::Data, None, true);
            true
        }
        EnvironmentKind::Pcb | EnvironmentKind::Sim | EnvironmentKind::Cam => {
            if crate::render_workspace::active(app) {
                let _ = crate::render_workspace::enter(app, false);
            }
            if crate::drawing_workspace::active(app) {
                let _ = crate::drawing_workspace::enter(app, false);
            }
            app.model_workspace = crate::workspace::ModelWorkspace::Design;
            app.project.activate_document(doc_id);
            if app.docs.views.active().kind != ViewKind::Model {
                documents::view_open(app, ViewKind::Model, None, true);
            }
            if env == EnvironmentKind::Sim && !app.sim_workspace.tabs().contains(&app.ui.tab.as_str()) {
                app.ui.tab = app.sim_workspace.default_tab().into();
            }
            true
        }
    }
}

/// Activate a specific sheet inside a DATA spreadsheet document.
pub(crate) fn activate_data_sheet(app: &mut SolveApp, doc_id: &str, sheet_index: usize) -> bool {
    if !activate_document(app, doc_id) {
        return false;
    }
    if let Some(doc) = app.project.document_mut(doc_id)
        && let Some(wb) = doc.workbook_mut()
        && sheet_index < wb.sheets.len()
    {
        wb.active_sheet.set(sheet_index);
        return true;
    }
    false
}

/// Rename a document in the current tab's project (and its underlying CAD `Document` if applicable).
pub(crate) fn rename_document(app: &mut SolveApp, doc_id: &str, new_name: String) -> bool {
    let trimmed = new_name.trim().to_string();
    if trimmed.is_empty() {
        return false;
    }
    if !app.project.rename_document(doc_id, trimmed.clone()) {
        return false;
    }
    if app.session.document_id == doc_id {
        Arc::make_mut(&mut app.session.doc).name = trimmed;
    } else if let Some(proj_doc) = app.project.document_mut(doc_id)
        && let EnvironmentDocumentData::Cad { document: Some(doc) } = &mut proj_doc.data
    {
        doc.name = trimmed;
    }
    true
}

/// Delete a document from the current tab's project, updating the hierarchy and active editor.
pub(crate) fn delete_document(app: &mut SolveApp, doc_id: &str) -> bool {
    sync_from_sessions(app);
    let Some(env) = app.project.document(doc_id).map(|d| d.environment) else {
        return false;
    };
    if env == EnvironmentKind::Cad {
        let was_live = app.session.document_id == doc_id;
        app.project.remove_document(doc_id);
        if was_live {
            let next_cad_id = app.project.environment(EnvironmentKind::Cad).and_then(|e| e.documents.first()).map(|d| d.id.clone());
            if let Some(next_id) = next_cad_id
                && let Some(target_doc) = app.project.document_mut(&next_id).and_then(|d| match &mut d.data {
                    EnvironmentDocumentData::Cad { document } => document.take().map(|b| *b),
                    _ => None,
                })
            {
                let mut next = Session::new(target_doc);
                next.document_id = next_id.clone();
                app.session.replace_design(next);
                app.project.activate_document(&next_id);
            }
        }
        return true;
    }
    let removed = app.project.remove_document(doc_id).is_some();
    if removed && env == EnvironmentKind::Data {
        let has_more_data = app.project.environment(EnvironmentKind::Data).is_some_and(|e| !e.documents.is_empty());
        if !has_more_data && app.docs.views.active().kind == ViewKind::Data {
            documents::view_open(app, ViewKind::Model, None, true);
        }
        app.data_workspace_state = None;
    }
    removed
}

/// Duplicate a non-CAD document in the current tab's project.
pub(crate) fn duplicate_document(app: &mut SolveApp, doc_id: &str) -> Option<String> {
    let new_id = app.project.duplicate_document(doc_id)?;
    let _ = activate_document(app, &new_id);
    Some(new_id)
}

/// Add a new sheet to a DATA spreadsheet document.
pub(crate) fn add_data_sheet(app: &mut SolveApp, doc_id: &str) -> bool {
    let Some(doc) = app.project.document_mut(doc_id) else {
        return false;
    };
    let Some(wb) = doc.workbook_mut() else {
        return false;
    };
    let mut n = wb.sheets.len() + 1;
    let name = loop {
        let candidate = format!("Sheet{n}");
        if !wb.sheets.iter().any(|s| s.name == candidate) {
            break candidate;
        }
        n += 1;
    };
    wb.sheets.push(Arc::new(gridcraft_model::Sheet::new(&name)));
    wb.active_sheet.set(wb.sheets.len().saturating_sub(1));
    doc.modified = true;
    true
}

/// Snapshot the active tab's full multi-environment project onto `app.session.doc.project` before saving.
pub(crate) fn prepare_project_for_save(app: &mut SolveApp) {
    sync_from_sessions(app);
    let mode = app.project.presentation_mode();
    let needs_project_snapshot = matches!(mode, TreePresentationMode::ProjectHierarchy)
        || matches!(mode, TreePresentationMode::SingleDocument { environment, .. } if environment != EnvironmentKind::Cad);
    if !needs_project_snapshot {
        if app.session.doc.project.is_some() {
            Arc::make_mut(&mut app.session.doc).project = None;
        }
        return;
    }
    let mut snapshot = app.project.clone();
    let live_id = app.session.document_id.clone();
    if let Some(proj_doc) = snapshot.document_mut(&live_id) {
        let mut inner = (*app.session.doc).clone();
        inner.project = None;
        proj_doc.data = EnvironmentDocumentData::Cad { document: Some(Box::new(inner)) };
    }
    Arc::make_mut(&mut app.session.doc).project = Some(Box::new(snapshot));
}

/// Restore `app.project` for the active tab after opening a design file (supporting both new
/// multi-environment `.tn` project snapshots and legacy `.sc` / `.tanit` single-document files).
pub(crate) fn restore_project_after_load(app: &mut SolveApp) {
    app.project = project_for_session(&app.session);
    app.data_workspace_state = None;
    sync_from_sessions(app);
    if app.project.active_document().is_some_and(|d| d.environment == EnvironmentKind::Data) {
        documents::view_open(app, ViewKind::Data, None, true);
    }
}

/// Handle a context-menu action on a project tree node (returns `true` if handled).
pub(crate) fn handle_context_action(app: &mut SolveApp, action_id: &str, params: &serde_json::Value) -> bool {
    let doc_id = params.get("doc_id").and_then(serde_json::Value::as_str);
    let env_key = params.get("env").and_then(serde_json::Value::as_str);
    match action_id {
        "proj.new_cad" => {
            create_document(app, EnvironmentKind::Cad, None);
            true
        }
        "proj.new_data" => {
            create_document(app, EnvironmentKind::Data, None);
            true
        }
        "proj.new_pcb" => {
            create_document(app, EnvironmentKind::Pcb, None);
            true
        }
        "proj.new_sim" => {
            create_document(app, EnvironmentKind::Sim, None);
            true
        }
        "proj.new_cam" => {
            create_document(app, EnvironmentKind::Cam, None);
            true
        }
        "proj.env.new_doc" => {
            if let Some(env) = env_key.and_then(EnvironmentKind::from_key) {
                create_document(app, env, None);
                return true;
            }
            false
        }
        "proj.doc.activate" => {
            if let Some(id) = doc_id {
                return activate_document(app, id);
            }
            false
        }
        "proj.doc.duplicate" => {
            if let Some(id) = doc_id {
                return duplicate_document(app, id).is_some();
            }
            false
        }
        "proj.doc.delete" => {
            if let Some(id) = doc_id {
                return delete_document(app, id);
            }
            false
        }
        "proj.data.add_sheet" => {
            if let Some(id) = doc_id {
                return add_data_sheet(app, id);
            }
            false
        }
        "proj.doc.rename" => {
            if let Some(id) = doc_id
                && let Some(new_name) = params.get("name").and_then(serde_json::Value::as_str)
            {
                return rename_document(app, id, new_name.to_string());
            }
            false
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tab_isolation_creating_part_in_tab2_never_modifies_tab1_project() {
        let mut h = crate::scenario::Harness::new();
        h.app.home.open = true;

        // Tab 1: New Part -> Model1
        crate::new_linked::new_part(&mut h.app);
        let tab1_project_id = h.app.project.id.clone();
        let tab1_doc_id = h.app.session.document_id.clone();
        h.app.run("solid.box", json!({"length": 10, "width": 10, "height": 10})).unwrap();
        assert_eq!(h.app.project.total_documents(), 1);

        // Tab 2: New Part -> opens new independent tab & project
        crate::new_linked::new_part(&mut h.app);
        let tab2_project_id = h.app.project.id.clone();
        let tab2_doc_id = h.app.session.document_id.clone();
        assert_ne!(tab1_project_id, tab2_project_id, "each tab must own a distinct project ID");
        assert_ne!(tab1_doc_id, tab2_doc_id);
        assert_eq!(h.app.project.total_documents(), 1);
        assert_eq!(h.app.session.doc.features.len(), 0);

        // Add DATA and PCB to Tab 2 only
        create_document(&mut h.app, EnvironmentKind::Data, Some("Tab2Sheet".into()));
        create_document(&mut h.app, EnvironmentKind::Pcb, Some("Tab2Board".into()));
        assert_eq!(h.app.project.total_documents(), 3);

        // Switch back to Tab 1: Tab 1 must still have ONLY its single CAD document
        documents::switch(&mut h.app, 0);
        assert_eq!(h.app.project.id, tab1_project_id);
        assert_eq!(h.app.project.total_documents(), 1);
        assert_eq!(h.app.session.doc.features.len(), 1);
        assert!(h.app.project.environment(EnvironmentKind::Data).is_none());
        assert!(h.app.project.environment(EnvironmentKind::Pcb).is_none());

        // Switch back to Tab 2: Tab 2's 3-document multi-env project is intact
        documents::switch(&mut h.app, 1);
        assert_eq!(h.app.project.id, tab2_project_id);
        assert_eq!(h.app.project.total_documents(), 3);
    }

    #[test]
    fn test_a_and_b_single_cad_then_second_part_in_same_project_transitions_to_project_cad() {
        let mut h = crate::scenario::Harness::new();
        h.app.home.open = true;

        // Test A: New Part -> Model1 displayed directly (no Project/CAD parent)
        crate::new_linked::new_part(&mut h.app);
        assert!(!h.app.home.open);
        assert_eq!(
            h.app.project.presentation_mode(),
            TreePresentationMode::SingleDocument { environment: EnvironmentKind::Cad, document_id: h.app.session.document_id.clone() }
        );
        let nodes = h.app.project.build_tree_nodes();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].label, "Model1");

        // Add a feature to Model1
        h.app.run("solid.box", json!({"length": 10, "width": 10, "height": 10})).unwrap();
        let model1_id = h.app.session.document_id.clone();

        // Test B: Create second part inside the same project -> Project -> CAD -> Model1 and Model2
        create_document(&mut h.app, EnvironmentKind::Cad, None);
        assert_eq!(h.app.project.presentation_mode(), TreePresentationMode::ProjectHierarchy);
        let nodes = h.app.project.build_tree_nodes();
        assert_eq!(nodes[0].label, "Project");
        assert_eq!(nodes[0].children.len(), 1);
        assert_eq!(nodes[0].children[0].label, "CAD");
        assert_eq!(nodes[0].children[0].icon, "cad");
        assert_eq!(nodes[0].children[0].children.len(), 2);
        assert_eq!(nodes[0].children[0].children[0].label, "Model1");
        assert_eq!(nodes[0].children[0].children[1].label, "Model2");

        // Model2 is independent of Model1
        let model2_id = h.app.session.document_id.clone();
        assert_ne!(model1_id, model2_id);
        assert_eq!(h.app.session.doc.features.len(), 0);
        assert!(activate_document(&mut h.app, &model1_id));
        assert_eq!(h.app.session.doc.features.len(), 1);
    }

    #[test]
    fn test_c_d_e_f_multi_environment_transitions_and_deletions() {
        let mut h = crate::scenario::Harness::new();
        crate::new_linked::new_part(&mut h.app);
        let cad_id = h.app.session.document_id.clone();

        // Test C: 1 CAD + 1 DATA -> Project -> CAD and DATA
        let data1_id = create_document(&mut h.app, EnvironmentKind::Data, None);
        assert_eq!(h.app.project.presentation_mode(), TreePresentationMode::ProjectHierarchy);
        assert_eq!(h.app.docs.views.active().kind, ViewKind::Data);

        // Test D: Add PCB and second DATA spreadsheet
        let pcb_id = create_document(&mut h.app, EnvironmentKind::Pcb, None);
        let data2_id = create_document(&mut h.app, EnvironmentKind::Data, None);
        assert_eq!(h.app.project.environment(EnvironmentKind::Data).unwrap().documents.len(), 2);
        assert_eq!(h.app.project.environment(EnvironmentKind::Pcb).unwrap().documents.len(), 1);

        // Test E: Add SIM, CAM
        let sim_id = create_document(&mut h.app, EnvironmentKind::Sim, None);
        let cam_id = create_document(&mut h.app, EnvironmentKind::Cam, None);
        assert_eq!(h.app.project.total_documents(), 6);

        // Test I: Module icons match homepage/dropdown
        let nodes = h.app.project.build_tree_nodes();
        let envs = &nodes[0].children;
        let icons: Vec<(&str, &str)> = envs.iter().map(|e| (e.label.as_str(), e.icon)).collect();
        assert!(icons.contains(&("CAD", "cad")));
        assert!(icons.contains(&("DATA", "data")));
        assert!(icons.contains(&("PCB", "pcb")));
        assert!(icons.contains(&("SIM", "sim")));
        assert!(icons.contains(&("CAM", "cam")));

        // Test F: Delete documents and verify pruning + return to SingleDocument
        assert!(delete_document(&mut h.app, &cam_id));
        assert!(delete_document(&mut h.app, &sim_id));
        assert!(delete_document(&mut h.app, &pcb_id));
        assert!(delete_document(&mut h.app, &data2_id));
        assert!(delete_document(&mut h.app, &data1_id));
        assert_eq!(
            h.app.project.presentation_mode(),
            TreePresentationMode::SingleDocument { environment: EnvironmentKind::Cad, document_id: cad_id }
        );
    }

    #[test]
    fn test_g_and_h_save_restore_and_legacy_migration() {
        let mut h = crate::scenario::Harness::new();
        crate::new_linked::new_part(&mut h.app);
        h.app.run("solid.box", json!({"length": 10, "width": 10, "height": 10})).unwrap();
        let data_id = create_document(&mut h.app, EnvironmentKind::Data, Some("BOM_RevA".into()));
        assert!(add_data_sheet(&mut h.app, &data_id));
        let pcb_id = create_document(&mut h.app, EnvironmentKind::Pcb, Some("MainBoard".into()));
        assert!(!pcb_id.is_empty());

        // Test G: Save as .tn and reopen
        prepare_project_for_save(&mut h.app);
        let bytes = tanit_engine::io::write_design_container(&h.app.session.doc).unwrap();
        let loaded_doc = tanit_engine::io::read_design(&bytes).unwrap();

        let mut h2 = crate::scenario::Harness::new();
        assert!(crate::documents::adopt(&mut h2.app, Session::new(loaded_doc)));
        assert_eq!(h2.app.project.presentation_mode(), TreePresentationMode::ProjectHierarchy);
        assert_eq!(h2.app.project.total_documents(), 3);
        let data_env = h2.app.project.environment(EnvironmentKind::Data).unwrap();
        assert_eq!(data_env.documents[0].name, "BOM_RevA");
        assert_eq!(data_env.documents[0].workbook().unwrap().sheets.len(), 2);

        // Test H: Legacy .sc project without `project` field
        let mut legacy = tanit_engine::doc::Document::new("LegacyPart");
        legacy.ensure_spreadsheet();
        let legacy_bytes = tanit_engine::io::write_design_container(&legacy).unwrap();
        let legacy_loaded = tanit_engine::io::read_design(&legacy_bytes).unwrap();
        let mut h3 = crate::scenario::Harness::new();
        assert!(crate::documents::adopt(&mut h3.app, Session::new(legacy_loaded)));
        assert_eq!(h3.app.project.total_documents(), 2);
        assert!(h3.app.project.environment(EnvironmentKind::Cad).is_some());
        assert!(h3.app.project.environment(EnvironmentKind::Data).is_some());
    }

    #[test]
    fn test_j_context_menus_and_viewport_sync() {
        let mut h = crate::scenario::Harness::new();
        crate::new_linked::new_part(&mut h.app);
        let cad_id = h.app.session.document_id.clone();
        let data_id = create_document(&mut h.app, EnvironmentKind::Data, None);

        // Viewport synced to DATA
        assert_eq!(h.app.docs.views.active().kind, ViewKind::Data);

        // Context menu on DATA document has DATA actions, never CAD actions
        let data_items =
            crate::context_menu::items(&h.app, &crate::context_menu::Target::ProjectDocument { doc_id: data_id.clone(), env: "data".into() });
        assert!(data_items.iter().any(|i| i.id == "proj.data.add_sheet"));
        assert!(!data_items.iter().any(|i| i.id == "solid.extrude"));

        // Activating CAD document switches viewport back to Model
        assert!(activate_document(&mut h.app, &cad_id));
        assert_eq!(h.app.docs.views.active().kind, ViewKind::Model);
    }
}
