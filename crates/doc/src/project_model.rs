//! Multi-environment project model and dynamic hierarchy presentation.
//!
//! A [`Project`] is the single source of truth for all open engineering documents across
//! environments (`CAD`, `DATA`, `PCB`, `SIM`, `CAM`). The displayed tree
//! presentation is derived from the actual project contents:
//! - Single document in a single environment -> the document is shown directly as the root.
//! - Multiple documents in one environment, or multiple populated environments -> the tree
//!   automatically transitions to `Project -> Environment -> Documents`.

use std::collections::BTreeMap;
use std::sync::Arc;

use gridcraft_model::{Sheet, Workbook};
use serde::{Deserialize, Serialize};

use crate::{DocError, Document, Result, ids};

/// Current version of the serialized [`Project`] schema.
pub const PROJECT_FORMAT_VERSION: u32 = 1;

/// Engineering environments supported by TANIT's dynamic project tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentKind {
    Cad,
    Data,
    Pcb,
    Sim,
    Cam,
}

impl EnvironmentKind {
    /// All known environments in canonical display order.
    pub const ALL: [EnvironmentKind; 5] =
        [EnvironmentKind::Cad, EnvironmentKind::Data, EnvironmentKind::Pcb, EnvironmentKind::Sim, EnvironmentKind::Cam];

    /// Stable machine key for keys, serialization, and commands.
    pub fn key(self) -> &'static str {
        match self {
            EnvironmentKind::Cad => "cad",
            EnvironmentKind::Data => "data",
            EnvironmentKind::Pcb => "pcb",
            EnvironmentKind::Sim => "sim",
            EnvironmentKind::Cam => "cam",
        }
    }

    /// Parse an environment key (case-insensitive).
    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "cad" => Some(EnvironmentKind::Cad),
            "data" => Some(EnvironmentKind::Data),
            "pcb" => Some(EnvironmentKind::Pcb),
            "sim" => Some(EnvironmentKind::Sim),
            "cam" => Some(EnvironmentKind::Cam),
            _ => None,
        }
    }

    /// User-facing environment label.
    pub fn label(self) -> &'static str {
        match self {
            EnvironmentKind::Cad => "CAD",
            EnvironmentKind::Data => "DATA",
            EnvironmentKind::Pcb => "PCB",
            EnvironmentKind::Sim => "SIM",
            EnvironmentKind::Cam => "CAM",
        }
    }

    /// Exact module icon name matching TANIT's homepage / module dropdown.
    pub fn icon(self) -> &'static str {
        match self {
            EnvironmentKind::Cad => "cad",
            EnvironmentKind::Data => "data",
            EnvironmentKind::Pcb => "pcb",
            EnvironmentKind::Sim => "sim",
            EnvironmentKind::Cam => "cam",
        }
    }

    /// Default document name prefix when creating a new document in this environment.
    pub fn default_doc_prefix(self) -> &'static str {
        match self {
            EnvironmentKind::Cad => "Model",
            EnvironmentKind::Data => "Spreadsheet",
            EnvironmentKind::Pcb => "PCB",
            EnvironmentKind::Sim => "SIM",
            EnvironmentKind::Cam => "CAM",
        }
    }
}

/// Native schematic sheet inside a [`PcbDocument`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcbSchematicSheet {
    pub name: String,
    #[serde(default)]
    pub symbols: Vec<String>,
    #[serde(default)]
    pub nets: Vec<String>,
}

/// Native schematic container inside a [`PcbDocument`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcbSchematic {
    pub sheets: Vec<PcbSchematicSheet>,
}

impl Default for PcbSchematic {
    fn default() -> Self {
        Self { sheets: vec![PcbSchematicSheet { name: "Main".into(), symbols: Vec::new(), nets: Vec::new() }] }
    }
}

/// Native board container inside a [`PcbDocument`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcbBoard {
    #[serde(default)]
    pub nets: Vec<String>,
    #[serde(default)]
    pub board_layers: Vec<String>,
    #[serde(default)]
    pub footprints: Vec<String>,
}

/// Native PCB document hierarchy (no demonstration objects).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcbDocument {
    #[serde(default)]
    pub schematic: PcbSchematic,
    #[serde(default)]
    pub board: PcbBoard,
}

/// Native Simulation document container holding dynamic [`crate::sim_study::SimulationStudy`] items.
/// Empty by default until a user creates an analysis via **New Analysis**.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SimDocument {
    #[serde(default)]
    pub studies: Vec<crate::sim_study::SimulationStudy>,
    #[serde(default)]
    pub next_study_seq: u32,
}

impl SimDocument {
    /// Allocate the next auto-incremented study ID and display name (`("sim_1", "SIM1")`, ...).
    pub fn next_study_id_and_name(&mut self) -> (String, String) {
        let mut seq = self.next_study_seq;
        loop {
            seq = seq.saturating_add(1);
            let id = format!("sim_{seq}");
            let name = format!("SIM{seq}");
            if !self.studies.iter().any(|s| s.id == id || s.name == name) {
                self.next_study_seq = seq;
                return (id, name);
            }
        }
    }

    /// Return the currently active study, if any.
    pub fn active_study(&self) -> Option<&crate::sim_study::SimulationStudy> {
        self.studies.iter().find(|s| s.is_active)
    }

    /// Mutably return the currently active study, if any.
    pub fn active_study_mut(&mut self) -> Option<&mut crate::sim_study::SimulationStudy> {
        self.studies.iter_mut().find(|s| s.is_active)
    }

    /// Mark `study_id` as the active study and deactivate all others.
    pub fn set_active_study(&mut self, study_id: &str) -> bool {
        if !self.studies.iter().any(|s| s.id == study_id) {
            return false;
        }
        for s in &mut self.studies {
            s.is_active = s.id == study_id;
        }
        true
    }
}

/// Native CAM document hierarchy (no demonstration objects).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CamDocument {
    #[serde(default)]
    pub setups: Vec<String>,
    #[serde(default)]
    pub operations: Vec<String>,
    #[serde(default)]
    pub toolpaths: Vec<String>,
    #[serde(default)]
    pub tools: Vec<String>,
}

/// Environment-specific document payload.
///
/// Uses an externally tagged enum (`#[serde(rename_all = "snake_case")]`) rather than
/// `#[serde(tag = "...")]` so `serde` never buffers nested `Document`s into `Content`
/// (which would break `&serde_json::value::RawValue` streaming deserialization).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentDocumentData {
    /// CAD document: live sessions are held in `SolveApp` / `Documents` by `ProjectDocument::id`,
    /// while `document` is populated when serializing a full multi-document project snapshot.
    Cad {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        document: Option<Box<Document>>,
    },
    /// DATA spreadsheet document backed by an independent GridCraft [`Workbook`].
    Data { workbook: Arc<Workbook> },
    /// PCB document with native Schematic and Board hierarchy.
    Pcb(PcbDocument),
    /// SIM document with native Simulation hierarchy.
    Sim(SimDocument),
    /// CAM document with native Manufacturing hierarchy.
    Cam(CamDocument),
}

impl EnvironmentDocumentData {
    /// Create empty native data for `env`.
    pub fn default_for(env: EnvironmentKind) -> Self {
        match env {
            EnvironmentKind::Cad => EnvironmentDocumentData::Cad { document: None },
            EnvironmentKind::Data => {
                let mut wb = Workbook::default();
                if wb.sheets.is_empty() {
                    wb.sheets.push(Arc::new(Sheet::new("Sheet1")));
                }
                EnvironmentDocumentData::Data { workbook: Arc::new(wb) }
            }
            EnvironmentKind::Pcb => EnvironmentDocumentData::Pcb(PcbDocument::default()),
            EnvironmentKind::Sim => EnvironmentDocumentData::Sim(SimDocument::default()),
            EnvironmentKind::Cam => EnvironmentDocumentData::Cam(CamDocument::default()),
        }
    }

    /// Return the environment kind of this payload.
    pub fn environment(&self) -> EnvironmentKind {
        match self {
            EnvironmentDocumentData::Cad { .. } => EnvironmentKind::Cad,
            EnvironmentDocumentData::Data { .. } => EnvironmentKind::Data,
            EnvironmentDocumentData::Pcb(_) => EnvironmentKind::Pcb,
            EnvironmentDocumentData::Sim(_) => EnvironmentKind::Sim,
            EnvironmentDocumentData::Cam(_) => EnvironmentKind::Cam,
        }
    }
}

/// A single engineering document inside a [`ProjectEnvironment`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectDocument {
    pub id: String,
    pub name: String,
    pub environment: EnvironmentKind,
    #[serde(default)]
    pub modified: bool,
    pub data: EnvironmentDocumentData,
}

impl ProjectDocument {
    /// Access the GridCraft workbook if this is a DATA document.
    pub fn workbook(&self) -> Option<&Arc<Workbook>> {
        match &self.data {
            EnvironmentDocumentData::Data { workbook } => Some(workbook),
            _ => None,
        }
    }

    /// Mutably access the GridCraft workbook if this is a DATA document.
    pub fn workbook_mut(&mut self) -> Option<&mut Workbook> {
        match &mut self.data {
            EnvironmentDocumentData::Data { workbook } => Some(Arc::make_mut(workbook)),
            _ => None,
        }
    }
}

/// A populated engineering environment container inside a [`Project`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectEnvironment {
    pub id: String,
    pub kind: EnvironmentKind,
    pub documents: Vec<ProjectDocument>,
}

/// Presentation mode derived from the actual contents of a [`Project`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreePresentationMode {
    /// No documents exist in the project yet.
    Empty,
    /// Exactly one document in one environment: display the document directly as root.
    SingleDocument { environment: EnvironmentKind, document_id: String },
    /// Two or more documents in one environment, or two or more populated environments:
    /// display `Project -> Environment -> Documents`.
    ProjectHierarchy,
}

/// Typed node in the derived project tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectNodeKind {
    ProjectRoot { project_id: String },
    Environment { env_id: String, kind: EnvironmentKind, document_count: usize },
    Document { doc_id: String, environment: EnvironmentKind, active: bool, modified: bool },
    Category { doc_id: String, environment: EnvironmentKind, category_key: String },
    Sheet { doc_id: String, sheet_index: usize, active: bool },
    Item { doc_id: String, environment: EnvironmentKind, category_key: String, item_name: String },
    SimStudy { doc_id: String, study_id: String, workspace: crate::sim_study::SimWorkspace, active: bool, status: crate::sim_study::StudyStatus },
    SimFolder { doc_id: String, study_id: String, folder_key: String, badge: Option<String>, locked: bool, dirty: bool },
    SimItem { doc_id: String, study_id: String, folder_key: String, item_name: String, badge: Option<String> },
}

/// A rendered tree node derived from [`Project`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectTreeNode {
    pub key: String,
    pub label: String,
    pub icon: &'static str,
    pub depth: usize,
    pub count: Option<usize>,
    pub kind: ProjectNodeKind,
    pub children: Vec<ProjectTreeNode>,
}

/// Underlying multi-environment project model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    #[serde(default = "default_format_version")]
    pub format_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub environments: Vec<ProjectEnvironment>,
    #[serde(default)]
    pub active_document_id: Option<String>,
    #[serde(default)]
    pub next_doc_seq: BTreeMap<EnvironmentKind, u64>,
}

fn default_format_version() -> u32 {
    PROJECT_FORMAT_VERSION
}

impl Default for Project {
    fn default() -> Self {
        Self::new("Project")
    }
}

impl Project {
    /// Create a new empty project with a stable project ID.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            format_version: PROJECT_FORMAT_VERSION,
            id: ids::new_document_id(),
            name: name.into(),
            environments: Vec::new(),
            active_document_id: None,
            next_doc_seq: BTreeMap::new(),
        }
    }

    /// Derive the tree presentation mode from the current project contents.
    pub fn presentation_mode(&self) -> TreePresentationMode {
        let mut populated = self.environments.iter().filter(|env| !env.documents.is_empty());
        let Some(first) = populated.next() else {
            return TreePresentationMode::Empty;
        };
        if populated.next().is_none() && first.documents.len() == 1 {
            TreePresentationMode::SingleDocument { environment: first.kind, document_id: first.documents[0].id.clone() }
        } else {
            TreePresentationMode::ProjectHierarchy
        }
    }

    /// Total number of documents across all environments.
    pub fn total_documents(&self) -> usize {
        self.environments.iter().map(|e| e.documents.len()).sum()
    }

    /// Iterate over environments that currently contain at least one document.
    pub fn populated_environments(&self) -> impl Iterator<Item = &ProjectEnvironment> {
        self.environments.iter().filter(|env| !env.documents.is_empty())
    }

    /// Look up an environment by kind.
    pub fn environment(&self, kind: EnvironmentKind) -> Option<&ProjectEnvironment> {
        self.environments.iter().find(|env| env.kind == kind)
    }

    /// Look up a document by ID across all environments.
    pub fn document(&self, doc_id: &str) -> Option<&ProjectDocument> {
        self.environments.iter().flat_map(|env| env.documents.iter()).find(|doc| doc.id == doc_id)
    }

    /// Mutably look up a document by ID across all environments.
    pub fn document_mut(&mut self, doc_id: &str) -> Option<&mut ProjectDocument> {
        self.environments.iter_mut().flat_map(|env| env.documents.iter_mut()).find(|doc| doc.id == doc_id)
    }

    /// Return the currently active document, if any.
    pub fn active_document(&self) -> Option<&ProjectDocument> {
        let id = self.active_document_id.as_deref()?;
        self.document(id)
    }

    /// Mutably return the currently active document, if any.
    pub fn active_document_mut(&mut self) -> Option<&mut ProjectDocument> {
        let id = self.active_document_id.clone()?;
        self.document_mut(&id)
    }

    /// Generate the next unique default document name for `env` (e.g. `Model1`, `Spreadsheet1`).
    pub fn next_document_name(&mut self, env: EnvironmentKind) -> String {
        let prefix = env.default_doc_prefix();
        let mut seq = self.next_doc_seq.get(&env).copied().unwrap_or(0);
        loop {
            seq = seq.saturating_add(1);
            let candidate = format!("{prefix}{seq}");
            let exists = self.environment(env).is_some_and(|e| e.documents.iter().any(|d| d.name == candidate));
            if !exists {
                self.next_doc_seq.insert(env, seq);
                return candidate;
            }
        }
    }

    fn ensure_environment_mut(&mut self, kind: EnvironmentKind) -> &mut ProjectEnvironment {
        if let Some(idx) = self.environments.iter().position(|e| e.kind == kind) {
            return &mut self.environments[idx];
        }
        let env = ProjectEnvironment { id: ids::new_document_id(), kind, documents: Vec::new() };
        self.environments.push(env);
        let idx = self.environments.len().saturating_sub(1);
        &mut self.environments[idx]
    }

    /// Create a new document in `env`, automatically creating the environment container if needed,
    /// and activate it.
    pub fn create_document(&mut self, env: EnvironmentKind, name: Option<String>, id: Option<String>) -> &mut ProjectDocument {
        let doc_name = name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| self.next_document_name(env));
        let doc_id = id.filter(|s| !s.is_empty()).unwrap_or_else(ids::new_document_id);
        let doc = ProjectDocument {
            id: doc_id.clone(),
            name: doc_name,
            environment: env,
            modified: false,
            data: EnvironmentDocumentData::default_for(env),
        };
        self.active_document_id = Some(doc_id);
        let env_ref = self.ensure_environment_mut(env);
        env_ref.documents.push(doc);
        let idx = env_ref.documents.len().saturating_sub(1);
        &mut env_ref.documents[idx]
    }

    /// Register an existing CAD document (from a `Session`) into the `CAD` environment if not
    /// already present, or return the existing entry.
    pub fn register_cad_document(&mut self, id: String, name: String) -> &mut ProjectDocument {
        let exists = self.environment(EnvironmentKind::Cad).is_some_and(|env| env.documents.iter().any(|d| d.id == id));
        if !exists {
            let resolved_name = if name.trim().is_empty() { self.next_document_name(EnvironmentKind::Cad) } else { name };
            let doc = ProjectDocument {
                id: id.clone(),
                name: resolved_name,
                environment: EnvironmentKind::Cad,
                modified: false,
                data: EnvironmentDocumentData::Cad { document: None },
            };
            let env_ref = self.ensure_environment_mut(EnvironmentKind::Cad);
            env_ref.documents.push(doc);
        }
        if self.active_document_id.is_none() {
            self.active_document_id = Some(id.clone());
        }
        let env_ref = self.ensure_environment_mut(EnvironmentKind::Cad);
        let idx = env_ref.documents.iter().position(|d| d.id == id).unwrap_or(0);
        &mut env_ref.documents[idx]
    }

    /// Activate the document with `doc_id`. Returns `false` if not found.
    pub fn activate_document(&mut self, doc_id: &str) -> bool {
        if self.document(doc_id).is_some() {
            self.active_document_id = Some(doc_id.to_string());
            true
        } else {
            false
        }
    }

    /// Rename a document. Returns `false` if the document does not exist or `new_name` is empty.
    pub fn rename_document(&mut self, doc_id: &str, new_name: String) -> bool {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return false;
        }
        if let Some(doc) = self.document_mut(doc_id) {
            doc.name = trimmed.to_string();
            doc.modified = true;
            true
        } else {
            false
        }
    }

    /// Remove a document by ID. Automatically prunes its environment node if that was the last
    /// document in the environment, and updates `active_document_id` if needed.
    pub fn remove_document(&mut self, doc_id: &str) -> Option<ProjectDocument> {
        let mut removed = None;
        for env in &mut self.environments {
            if let Some(pos) = env.documents.iter().position(|d| d.id == doc_id) {
                removed = Some(env.documents.remove(pos));
                break;
            }
        }
        self.environments.retain(|env| !env.documents.is_empty());
        if self.active_document_id.as_deref() == Some(doc_id) {
            self.active_document_id = self.environments.iter().flat_map(|e| e.documents.iter()).next().map(|d| d.id.clone());
        }
        removed
    }

    /// Duplicate a document (for environments that support cloning: DATA, PCB, SIM, CAM).
    /// Returns the new document's ID if duplicated.
    pub fn duplicate_document(&mut self, doc_id: &str) -> Option<String> {
        let source = self.document(doc_id)?.clone();
        let new_id = ids::new_document_id();
        let new_name = format!("{} Copy", source.name);
        let copy = ProjectDocument { id: new_id.clone(), name: new_name, environment: source.environment, modified: true, data: source.data };
        let env_ref = self.ensure_environment_mut(source.environment);
        env_ref.documents.push(copy);
        self.active_document_id = Some(new_id.clone());
        Some(new_id)
    }

    /// Build the typed tree nodes for the current project state.
    pub fn build_tree_nodes(&self) -> Vec<ProjectTreeNode> {
        match self.presentation_mode() {
            TreePresentationMode::Empty => Vec::new(),
            TreePresentationMode::SingleDocument { environment, document_id } => {
                let Some(doc) = self.environment(environment).and_then(|e| e.documents.iter().find(|d| d.id == document_id)) else {
                    return Vec::new();
                };
                vec![self.build_document_node(doc, 0)]
            }
            TreePresentationMode::ProjectHierarchy => {
                let mut env_nodes = Vec::new();
                for env in self.populated_environments() {
                    let doc_nodes = env.documents.iter().map(|doc| self.build_document_node(doc, 2)).collect();
                    env_nodes.push(ProjectTreeNode {
                        key: format!("proj:env:{}", env.kind.key()),
                        label: env.kind.label().to_string(),
                        icon: env.kind.icon(),
                        depth: 1,
                        count: Some(env.documents.len()),
                        kind: ProjectNodeKind::Environment { env_id: env.id.clone(), kind: env.kind, document_count: env.documents.len() },
                        children: doc_nodes,
                    });
                }
                vec![ProjectTreeNode {
                    key: format!("proj:root:{}", self.id),
                    label: self.name.clone(),
                    icon: "folder",
                    depth: 0,
                    count: None,
                    kind: ProjectNodeKind::ProjectRoot { project_id: self.id.clone() },
                    children: env_nodes,
                }]
            }
        }
    }

    fn build_document_node(&self, doc: &ProjectDocument, depth: usize) -> ProjectTreeNode {
        let active = self.active_document_id.as_deref() == Some(doc.id.as_str());
        let children = match &doc.data {
            EnvironmentDocumentData::Cad { .. } => Vec::new(),
            EnvironmentDocumentData::Data { workbook } => workbook
                .sheets
                .iter()
                .enumerate()
                .map(|(idx, sheet)| {
                    let is_active_sheet = idx == workbook.active_sheet.get();
                    ProjectTreeNode {
                        key: format!("proj:doc:{}:sheet:{idx}", doc.id),
                        label: sheet.name.clone(),
                        icon: "data",
                        depth: depth + 1,
                        count: None,
                        kind: ProjectNodeKind::Sheet { doc_id: doc.id.clone(), sheet_index: idx, active: is_active_sheet },
                        children: Vec::new(),
                    }
                })
                .collect(),
            EnvironmentDocumentData::Pcb(pcb) => build_pcb_children(&doc.id, pcb, depth + 1),
            EnvironmentDocumentData::Sim(sim) => build_sim_children(&doc.id, sim, depth + 1),
            EnvironmentDocumentData::Cam(cam) => build_cam_children(&doc.id, cam, depth + 1),
        };
        ProjectTreeNode {
            key: format!("proj:doc:{}", doc.id),
            label: doc.name.clone(),
            icon: doc.environment.icon(),
            depth,
            count: None,
            kind: ProjectNodeKind::Document { doc_id: doc.id.clone(), environment: doc.environment, active, modified: doc.modified },
            children,
        }
    }

    /// Serialize the project to versioned JSON bytes.
    pub fn to_json_bytes(&self) -> Result<Vec<u8>> {
        serde_json::to_vec_pretty(self).map_err(|e| DocError::Invalid(format!("project serialize error: {e}")))
    }

    /// Deserialize a project from JSON bytes, applying any needed version migrations.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self> {
        let mut value: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| DocError::Invalid(format!("project parse error: {e}")))?;
        migrate_project_json(&mut value)?;
        serde_json::from_value(value).map_err(|e| DocError::Invalid(format!("project decode error: {e}")))
    }

    /// Create a [`Project`] from a legacy single [`Document`] (backward compatibility).
    /// If the legacy document also contains an embedded `spreadsheet`, it is preserved as a
    /// DATA document alongside the CAD document.
    pub fn from_legacy_document(doc: &Document) -> Self {
        let mut project = Self::new("Project");
        let doc_id = ids::new_document_id();
        let cad_name = if doc.name.trim().is_empty() { project.next_document_name(EnvironmentKind::Cad) } else { doc.name.clone() };
        project.register_cad_document(doc_id.clone(), cad_name);
        if let Some(wb) = &doc.spreadsheet {
            let data_doc = project.create_document(EnvironmentKind::Data, None, None);
            data_doc.data = EnvironmentDocumentData::Data { workbook: wb.clone() };
        }
        project.active_document_id = Some(doc_id);
        project
    }
}

fn migrate_project_json(value: &mut serde_json::Value) -> Result<()> {
    let Some(obj) = value.as_object_mut() else {
        return Err(DocError::Invalid("project JSON must be an object".into()));
    };
    let version = obj.get("format_version").and_then(serde_json::Value::as_u64).unwrap_or(0);
    if version > u64::from(PROJECT_FORMAT_VERSION) {
        return Err(DocError::Invalid(format!("unsupported project format version {version} (this build supports up to {PROJECT_FORMAT_VERSION})")));
    }
    if version == 0 {
        obj.insert("format_version".into(), serde_json::json!(PROJECT_FORMAT_VERSION));
        if !obj.contains_key("id") {
            obj.insert("id".into(), serde_json::json!(ids::new_document_id()));
        }
        if !obj.contains_key("name") {
            obj.insert("name".into(), serde_json::json!("Project"));
        }
    }
    Ok(())
}

fn category_node(doc_id: &str, env: EnvironmentKind, key: &str, label: &str, icon: &'static str, depth: usize, items: &[String]) -> ProjectTreeNode {
    let children = items
        .iter()
        .enumerate()
        .map(|(i, item)| ProjectTreeNode {
            key: format!("proj:doc:{doc_id}:cat:{key}:item:{i}"),
            label: item.clone(),
            icon,
            depth: depth + 1,
            count: None,
            kind: ProjectNodeKind::Item { doc_id: doc_id.to_string(), environment: env, category_key: key.to_string(), item_name: item.clone() },
            children: Vec::new(),
        })
        .collect::<Vec<_>>();
    ProjectTreeNode {
        key: format!("proj:doc:{doc_id}:cat:{key}"),
        label: label.to_string(),
        icon,
        depth,
        count: (!items.is_empty()).then_some(items.len()),
        kind: ProjectNodeKind::Category { doc_id: doc_id.to_string(), environment: env, category_key: key.to_string() },
        children,
    }
}

fn build_pcb_children(doc_id: &str, pcb: &PcbDocument, depth: usize) -> Vec<ProjectTreeNode> {
    let sheet_nodes = pcb
        .schematic
        .sheets
        .iter()
        .enumerate()
        .map(|(i, sheet)| {
            let symbols =
                category_node(doc_id, EnvironmentKind::Pcb, &format!("schematic.sheet.{i}.symbols"), "Symbols", "folder", depth + 3, &sheet.symbols);
            let nets = category_node(doc_id, EnvironmentKind::Pcb, &format!("schematic.sheet.{i}.nets"), "Nets", "folder", depth + 3, &sheet.nets);
            ProjectTreeNode {
                key: format!("proj:doc:{doc_id}:pcb:schematic:sheet:{i}"),
                label: sheet.name.clone(),
                icon: "pcb",
                depth: depth + 2,
                count: None,
                kind: ProjectNodeKind::Category {
                    doc_id: doc_id.to_string(),
                    environment: EnvironmentKind::Pcb,
                    category_key: format!("schematic.sheet.{i}"),
                },
                children: vec![symbols, nets],
            }
        })
        .collect();
    let sheets_folder = ProjectTreeNode {
        key: format!("proj:doc:{doc_id}:pcb:schematic:sheets"),
        label: "Sheets".into(),
        icon: "folder",
        depth: depth + 1,
        count: (!pcb.schematic.sheets.is_empty()).then_some(pcb.schematic.sheets.len()),
        kind: ProjectNodeKind::Category { doc_id: doc_id.to_string(), environment: EnvironmentKind::Pcb, category_key: "schematic.sheets".into() },
        children: sheet_nodes,
    };
    let schematic = ProjectTreeNode {
        key: format!("proj:doc:{doc_id}:pcb:schematic"),
        label: "Schematic".into(),
        icon: "folder",
        depth,
        count: None,
        kind: ProjectNodeKind::Category { doc_id: doc_id.to_string(), environment: EnvironmentKind::Pcb, category_key: "schematic".into() },
        children: vec![sheets_folder],
    };
    let board = ProjectTreeNode {
        key: format!("proj:doc:{doc_id}:pcb:board"),
        label: "Board".into(),
        icon: "pcb",
        depth,
        count: None,
        kind: ProjectNodeKind::Category { doc_id: doc_id.to_string(), environment: EnvironmentKind::Pcb, category_key: "board".into() },
        children: vec![
            category_node(doc_id, EnvironmentKind::Pcb, "board.nets", "Nets", "folder", depth + 1, &pcb.board.nets),
            category_node(doc_id, EnvironmentKind::Pcb, "board.layers", "Board Layers", "folder", depth + 1, &pcb.board.board_layers),
            category_node(doc_id, EnvironmentKind::Pcb, "board.footprints", "Footprints", "folder", depth + 1, &pcb.board.footprints),
        ],
    };
    vec![schematic, board]
}

fn build_sim_children(doc_id: &str, sim: &SimDocument, depth: usize) -> Vec<ProjectTreeNode> {
    sim.studies
        .iter()
        .map(|study| ProjectTreeNode {
            key: format!("proj:doc:{doc_id}:study:{}", study.id),
            label: study.name.clone(),
            icon: "sim",
            depth,
            count: None,
            kind: ProjectNodeKind::SimStudy {
                doc_id: doc_id.to_string(),
                study_id: study.id.clone(),
                workspace: study.workspace,
                active: study.is_active,
                status: study.status,
            },
            children: study.build_tree_children(doc_id, depth + 1),
        })
        .collect()
}

fn build_cam_children(doc_id: &str, cam: &CamDocument, depth: usize) -> Vec<ProjectTreeNode> {
    vec![
        category_node(doc_id, EnvironmentKind::Cam, "setups", "Setups", "folder", depth, &cam.setups),
        category_node(doc_id, EnvironmentKind::Cam, "operations", "Operations", "folder", depth, &cam.operations),
        category_node(doc_id, EnvironmentKind::Cam, "toolpaths", "Toolpaths", "folder", depth, &cam.toolpaths),
        category_node(doc_id, EnvironmentKind::Cam, "tools", "Tools", "folder", depth, &cam.tools),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_cad_document_presents_directly_without_project_or_cad_parent() {
        let mut proj = Project::new("Project");
        let doc = proj.create_document(EnvironmentKind::Cad, Some("Model1".into()), None);
        let id = doc.id.clone();

        assert_eq!(proj.presentation_mode(), TreePresentationMode::SingleDocument { environment: EnvironmentKind::Cad, document_id: id.clone() });
        let nodes = proj.build_tree_nodes();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].label, "Model1");
        assert!(matches!(nodes[0].kind, ProjectNodeKind::Document { environment: EnvironmentKind::Cad, .. }));
    }

    #[test]
    fn two_cad_documents_transition_to_project_cad_hierarchy() {
        let mut proj = Project::new("Project");
        proj.create_document(EnvironmentKind::Cad, Some("Model1".into()), None);
        proj.create_document(EnvironmentKind::Cad, Some("Model2".into()), None);

        assert_eq!(proj.presentation_mode(), TreePresentationMode::ProjectHierarchy);
        let nodes = proj.build_tree_nodes();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].label, "Project");
        assert_eq!(nodes[0].children.len(), 1);
        assert_eq!(nodes[0].children[0].label, "CAD");
        assert_eq!(nodes[0].children[0].icon, "cad");
        assert_eq!(nodes[0].children[0].children.len(), 2);
        assert_eq!(nodes[0].children[0].children[0].label, "Model1");
        assert_eq!(nodes[0].children[0].children[1].label, "Model2");
    }

    #[test]
    fn adding_second_environment_with_one_document_triggers_project_hierarchy() {
        let mut proj = Project::new("Project");
        proj.create_document(EnvironmentKind::Cad, Some("Model1".into()), None);
        proj.create_document(EnvironmentKind::Data, Some("Spreadsheet1".into()), None);

        assert_eq!(proj.presentation_mode(), TreePresentationMode::ProjectHierarchy);
        let nodes = proj.build_tree_nodes();
        assert_eq!(nodes[0].label, "Project");
        assert_eq!(nodes[0].children.len(), 2);
        assert_eq!(nodes[0].children[0].label, "CAD");
        assert_eq!(nodes[0].children[1].label, "DATA");
        assert_eq!(nodes[0].children[1].icon, "data");
    }

    #[test]
    fn removing_documents_updates_hierarchy_and_prunes_empty_environments() {
        let mut proj = Project::new("Project");
        let id1 = proj.create_document(EnvironmentKind::Cad, Some("Model1".into()), None).id.clone();
        let id2 = proj.create_document(EnvironmentKind::Data, Some("Spreadsheet1".into()), None).id.clone();
        assert_eq!(proj.presentation_mode(), TreePresentationMode::ProjectHierarchy);

        proj.remove_document(&id2);
        assert!(proj.environment(EnvironmentKind::Data).is_none());
        assert_eq!(proj.presentation_mode(), TreePresentationMode::SingleDocument { environment: EnvironmentKind::Cad, document_id: id1 });
    }

    #[test]
    fn project_roundtrip_serialization_and_v0_migration() {
        let mut proj = Project::new("Project");
        proj.create_document(EnvironmentKind::Cad, Some("Model1".into()), None);
        proj.create_document(EnvironmentKind::Data, Some("BOM".into()), None);
        proj.create_document(EnvironmentKind::Pcb, Some("PCB1".into()), None);
        proj.create_document(EnvironmentKind::Sim, Some("SIM1".into()), None);
        proj.create_document(EnvironmentKind::Cam, Some("CAM1".into()), None);

        let bytes = proj.to_json_bytes().expect("serialize");
        let restored = Project::from_json_bytes(&bytes).expect("deserialize");
        assert_eq!(restored.id, proj.id);
        assert_eq!(restored.total_documents(), 5);
        assert_eq!(restored.presentation_mode(), TreePresentationMode::ProjectHierarchy);

        // Legacy v0 migration (missing format_version)
        let mut v0: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        v0.as_object_mut().expect("obj").remove("format_version");
        let v0_bytes = serde_json::to_vec(&v0).expect("v0 bytes");
        let migrated = Project::from_json_bytes(&v0_bytes).expect("migrate");
        assert_eq!(migrated.format_version, PROJECT_FORMAT_VERSION);
        assert_eq!(migrated.total_documents(), 5);
    }

    #[test]
    fn legacy_document_with_spreadsheet_migrates_cleanly() {
        let mut doc = Document::new("Model1");
        let wb = doc.ensure_spreadsheet();
        wb.sheets[0] = Arc::new(Sheet::new("Components"));

        let proj = Project::from_legacy_document(&doc);
        assert_eq!(proj.total_documents(), 2);
        assert_eq!(proj.presentation_mode(), TreePresentationMode::ProjectHierarchy);
        assert!(proj.environment(EnvironmentKind::Cad).is_some());
        let data_env = proj.environment(EnvironmentKind::Data).expect("DATA env");
        assert_eq!(data_env.documents[0].workbook().expect("wb").sheets[0].name, "Components");
    }

    #[test]
    fn document_with_multi_env_project_roundtrips_through_document_from_json() {
        let mut proj = Project::new("Project");
        let mut inner_cad = Document::new("Model1");
        inner_cad.project = None;
        inner_cad.features.push(crate::Feature {
            id: 1,
            name: "Base".into(),
            suppressed: false,
            body_names: Vec::new(),
            requested_body_names: Vec::new(),
            param_names: Vec::new(),
            component: 0,
            started_component: 0,
            edge_refs: Vec::new(),
            edge_names: Vec::new(),
            face_names: Vec::new(),
            plain_face_names: false,
            participants: Vec::new(),
            shell_piece_order: false,
            kernel_piece_order: false,
            least_face_piece_order: false,
            section_face_order: false,
            plate_face_history: false,
            pattern_names_in_order: false,
            made_component: None,
            link_faces: Vec::new(),
            link_threads: Vec::new(),
            touching: Default::default(),
            keep_removed: false,
            kept_names: Vec::new(),
            requested_kept_names: Vec::new(),
            name_kept_by: None,
            split_names: Vec::new(),
            profile_frame: None,
            kind: crate::FeatureKind::Sketch { plane: crate::PlaneRef::Origin { name: "XY".into() }, sketch: Default::default() },
        });
        let cad_doc = proj.create_document(EnvironmentKind::Cad, Some("Model1".into()), None);
        cad_doc.data = EnvironmentDocumentData::Cad { document: Some(Box::new(inner_cad)) };
        proj.create_document(EnvironmentKind::Data, Some("Spreadsheet1".into()), None);
        proj.create_document(EnvironmentKind::Pcb, Some("PCB1".into()), None);
        proj.create_document(EnvironmentKind::Sim, Some("SIM1".into()), None);
        proj.create_document(EnvironmentKind::Cam, Some("CAM1".into()), None);

        let mut outer = Document::new("Model1");
        outer.project = Some(Box::new(proj));

        let json = outer.to_json_checked().expect("to_json_checked");
        let restored = Document::from_json(&json).expect("Document::from_json");
        assert!(restored.project.is_some());
        let restored_proj = restored.project.as_ref().unwrap();
        assert_eq!(restored_proj.total_documents(), 5);
        let cad_env = restored_proj.environment(EnvironmentKind::Cad).unwrap();
        match &cad_env.documents[0].data {
            EnvironmentDocumentData::Cad { document: Some(d) } => assert_eq!(d.features.len(), 1),
            other => panic!("expected Cad document, got {other:?}"),
        }
    }
}
