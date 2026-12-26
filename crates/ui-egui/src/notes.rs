//! Quick Notes popover & Home floating action button.
//!
//! Two scopes:
//! - **TANIT** (global app notes): persisted to `<data_dir>/tanit-notes.md` across sessions and
//!   projects.
//! - **Document Note**: bound to the active document's [`tanit_doc::Document::app_note`] field so
//!   each `*.tn` document keeps its own independent note.
//!
//! Features:
//! - True rich text (per-character bold/italic/underline/strikethrough spans with no visible
//!   markdown markup).
//! - Bullet lists (`•`), interactive checklists, auto-incrementing numbered lists, and deletable
//!   monospace code blocks.
//! - Pin / keep-open button so users can navigate the viewport, browser, and timeline while
//!   writing notes.
//! - Interactive `@` mentions in Document Note (dropdown **or** direct viewport/browser/timeline
//!   selection), rendered as single non-redundant pill chips with automatic rename tracking and
//!   click-to-highlight + Look At / fit.

use std::path::PathBuf;

use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{Align2, Color32, CursorIcon, Event, FontId, Id, Key, Margin, Order, Rect, Sense, Stroke, StrokeKind, TextEdit, pos2, vec2};
use serde_json::json;
use tanit_engine::Sel;
use tanit_theme::Tokens;
use tanit_ui_kit::BackingTooltipExt as _;
use web_time::{Duration, Instant};

use crate::SolveApp;
use crate::ui_kit::{Container, Surface};

const SAVE_DEBOUNCE: Duration = Duration::from_millis(400);
const PANEL_WIDTH: f32 = 396.0;
const PANEL_HEIGHT: f32 = 450.0;
const FAB_SIZE: f32 = 40.0;
const FAB_MARGIN: f32 = 18.0;

/// Bitmask for inline character styles (stored per character alongside plain `text`).
pub const STYLE_BOLD: u8 = 1 << 0;
pub const STYLE_ITALIC: u8 = 1 << 1;
pub const STYLE_UNDERLINE: u8 = 1 << 2;
pub const STYLE_STRIKE: u8 = 1 << 3;

/// Default starter note shown on first launch when no global note file exists yet.
const DEFAULT_GLOBAL_NOTE: &str = "\
**Welcome to TANIT Notes**
Try **bold**, *italic*, <u>underline</u>, and ~~strikethrough~~ with the toolbar or shortcuts.
- Bullet item with hanging indent
- [x] Click checkboxes to track tasks
- [ ] Type `- [ ] ` to add a new task
1. Numbered lists auto-increment on Enter
2. Keep holding Backspace to delete lines continuously
```
// Triple backticks insert a code block
let radius = 12.5;
```
Open a design & switch to Document Note to use @ mentions.";

/// Active tab in the Notes popover header.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoteTab {
    #[default]
    Global,
    Document,
}

/// Which button opened the Notes popover (controls its anchor).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    #[default]
    StatusBar,
    HomeFab,
}

/// A single interactive entity mention chip attached to a Document Note block.
#[derive(Clone, Debug, PartialEq)]
pub struct MentionRef {
    /// Display name (updated automatically when a feature is renamed).
    pub tag: String,
    /// `"Feature"`, `"Body"`, `"Face"`, or `"Edge"`.
    pub kind_label: String,
    /// Stable feature ID for rename tracking.
    pub feature_id: Option<u64>,
    /// Selection target for click-to-highlight and Look At / fit.
    pub sel: Option<Sel>,
    /// Fallback body/index metadata when loaded from disk before world sync.
    pub body_name: Option<String>,
    pub sub_index: Option<usize>,
}

/// A single editable block in the rich-text note editor.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteBlock {
    pub id: u64,
    pub kind: BlockKind,
    /// Plain display text (no visible markdown markers).
    pub text: String,
    /// Per-character style bitmask (`STYLE_BOLD`, `STYLE_ITALIC`, `STYLE_UNDERLINE`, `STYLE_STRIKE`).
    pub styles: Vec<u8>,
    /// Clickable entity mention chips shown cleanly for this block (no duplicate raw `@tag` text).
    pub mentions: Vec<MentionRef>,
}

impl NoteBlock {
    pub fn plain(id: u64, kind: BlockKind, text: String) -> Self {
        let len = text.chars().count();
        Self { id, kind, text, styles: vec![0; len], mentions: Vec::new() }
    }

    pub fn sync_styles(&mut self) {
        let len = self.text.chars().count();
        if self.styles.len() != len {
            self.styles.resize(len, 0);
        }
    }

    fn apply_text_diff(&mut self, old_text: &str, insert_style: u8) {
        let old_chars: Vec<char> = old_text.chars().collect();
        let new_chars: Vec<char> = self.text.chars().collect();
        if self.styles.len() != old_chars.len() {
            self.styles.resize(old_chars.len(), 0);
        }
        let mut prefix = 0usize;
        let max_prefix = old_chars.len().min(new_chars.len());
        while prefix < max_prefix && old_chars[prefix] == new_chars[prefix] {
            prefix += 1;
        }
        let mut suffix = 0usize;
        let max_suffix = (old_chars.len() - prefix).min(new_chars.len() - prefix);
        while suffix < max_suffix && old_chars[old_chars.len() - 1 - suffix] == new_chars[new_chars.len() - 1 - suffix] {
            suffix += 1;
        }
        let inserted = new_chars.len().saturating_sub(prefix + suffix);
        let remove_end = old_chars.len().saturating_sub(suffix);
        self.styles.splice(prefix..remove_end, std::iter::repeat_n(insert_style, inserted));
        debug_assert_eq!(self.styles.len(), new_chars.len());
    }
}

/// Block semantics supported by the Notes editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    BulletItem,
    CheckItem { checked: bool },
    NumberedItem,
    CodeBlock,
}

/// A mentionable entity from the active document.
#[derive(Clone, Debug)]
struct MentionCandidate {
    tag: String,
    kind_label: &'static str,
    feature_id: Option<u64>,
    body_name: Option<String>,
    sub_index: Option<usize>,
    sel: Sel,
}

impl MentionCandidate {
    fn to_ref(&self) -> MentionRef {
        MentionRef {
            tag: self.tag.clone(),
            kind_label: self.kind_label.to_owned(),
            feature_id: self.feature_id,
            sel: Some(self.sel.clone()),
            body_name: self.body_name.clone(),
            sub_index: self.sub_index,
        }
    }
}

/// Runtime state for the Notes feature on [`SolveApp`].
pub struct NotesState {
    pub open: bool,
    /// When true, clicking outside in the viewport/browser/timeline will NOT close the popover.
    pub pinned: bool,
    pub tab: NoteTab,
    pub anchor: Anchor,
    global_loaded: bool,
    pub global_blocks: Vec<NoteBlock>,
    global_dirty_since: Option<Instant>,
    global_saved_at: Option<Instant>,
    global_path_override: Option<PathBuf>,
    doc_blocks: Vec<NoteBlock>,
    doc_key: Option<(usize, String, Option<String>)>,
    doc_dirty_since: Option<Instant>,
    doc_saved_at: Option<Instant>,
    focused_block: Option<u64>,
    pending_focus: Option<(u64, Option<usize>)>,
    pending_selection: Option<(u64, usize, usize)>,
    typing_style: u8,
    /// Active `@` mention query: `(block_id, start_char_index_of_at, query)`.
    mention_query: Option<(u64, usize, String)>,
    /// Selection snapshot taken when `@` mentioning started, so a new pick from viewport/browser/timeline
    /// inserts that entity as a mention chip automatically.
    mention_selection_snapshot: Option<Vec<Sel>>,
    /// Bodies kept at 100% opacity while a mention is temporarily focused (others drawn at 20%).
    pub(crate) mention_focus_bodies: Option<std::collections::HashSet<String>>,
    /// Prevents clearing `mention_focus_bodies` on the same frame the mention chip was clicked.
    mention_dim_set_this_frame: bool,
    next_id: u64,
    opened_this_frame: bool,
    last_rendered_pass: Option<u64>,
}

impl Default for NotesState {
    fn default() -> Self {
        Self {
            open: false,
            pinned: false,
            tab: NoteTab::Global,
            anchor: Anchor::StatusBar,
            global_loaded: false,
            global_blocks: vec![NoteBlock::plain(1, BlockKind::Paragraph, String::new())],
            global_dirty_since: None,
            global_saved_at: None,
            global_path_override: None,
            doc_blocks: vec![NoteBlock::plain(1, BlockKind::Paragraph, String::new())],
            doc_key: None,
            doc_dirty_since: None,
            doc_saved_at: None,
            focused_block: None,
            pending_focus: None,
            pending_selection: None,
            typing_style: 0,
            mention_query: None,
            mention_selection_snapshot: None,
            mention_focus_bodies: None,
            mention_dim_set_this_frame: false,
            next_id: 2,
            opened_this_frame: false,
            last_rendered_pass: None,
        }
    }
}

impl NotesState {
    fn global_path(&self) -> Option<PathBuf> {
        if let Some(p) = &self.global_path_override {
            return Some(p.clone());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            tanit_engine::recovery::data_dir().map(|d| d.join("tanit-notes.md"))
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }

    fn ensure_global_loaded(&mut self) {
        if self.global_loaded {
            return;
        }
        self.global_loaded = true;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = self.global_path()
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            self.global_blocks = parse_markdown(&text, &mut self.next_id);
            return;
        }
        self.global_blocks = parse_markdown(DEFAULT_GLOBAL_NOTE, &mut self.next_id);
    }

    pub fn flush_global(&mut self) {
        if self.global_dirty_since.is_none() {
            return;
        }
        let text = serialize_markdown(&self.global_blocks);
        self.global_dirty_since = None;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = self.global_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let tmp = path.with_extension("md.tmp");
            if std::fs::write(&tmp, text.as_bytes()).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            } else {
                let _ = std::fs::write(&path, text.as_bytes());
            }
        }
        self.global_saved_at = Some(Instant::now());
    }

    pub fn global_markdown(&self) -> String {
        serialize_markdown(&self.global_blocks)
    }

    #[cfg(test)]
    pub fn set_global_path_for_test(&mut self, path: PathBuf) {
        self.global_path_override = Some(path);
        self.global_loaded = false;
    }

    fn sync_document(&mut self, doc_key: (usize, String, Option<String>), doc_note: &str) {
        if self.doc_key.as_ref() != Some(&doc_key) {
            self.doc_blocks = parse_markdown(doc_note, &mut self.next_id);
            self.doc_key = Some(doc_key);
            self.doc_dirty_since = None;
            self.doc_saved_at = None;
            self.mention_query = None;
            self.mention_selection_snapshot = None;
            if self.tab == NoteTab::Document {
                self.focused_block = self.doc_blocks.first().map(|b| b.id);
            }
        }
    }
}

fn active_doc_key(app: &SolveApp) -> (usize, String, Option<String>) {
    (app.docs.active, app.session.doc.name.clone(), app.session.path.clone())
}

/// Toggle the Notes popover from an entry point.
pub fn toggle(app: &mut SolveApp, anchor: Anchor) {
    if app.notes.open && app.notes.anchor == anchor {
        close(app);
    } else {
        app.notes.ensure_global_loaded();
        app.notes.anchor = anchor;
        if app.home.open {
            app.notes.tab = NoteTab::Global;
        }
        app.notes.open = true;
        app.notes.opened_this_frame = true;
    }
}

/// Close the Notes popover and flush any pending edits.
pub fn close(app: &mut SolveApp) {
    flush(app);
    app.notes.open = false;
    app.notes.focused_block = None;
    app.notes.pending_focus = None;
    app.notes.mention_query = None;
    app.notes.mention_selection_snapshot = None;
}

/// Flush pending global and document note changes immediately.
pub fn flush(app: &mut SolveApp) {
    app.notes.flush_global();
    if app.notes.doc_dirty_since.is_some() && !app.home.open {
        let key = active_doc_key(app);
        if app.notes.doc_key.as_ref() == Some(&key) {
            let text = serialize_markdown(&app.notes.doc_blocks);
            if app.session.doc.app_note != text {
                app.session.doc_mut().app_note = text;
                app.session.mark_unsaved();
            }
        }
        app.notes.doc_dirty_since = None;
        app.notes.doc_saved_at = Some(Instant::now());
    }
}

/// Returns true when the user is actively typing inside the Notes popover.
pub fn blocks_shortcuts(app: &SolveApp, ctx: &egui::Context) -> bool {
    app.notes.open && ctx.egui_wants_keyboard_input()
}

/// Collect mentionable features, bodies, faces, and edges from the active document.
fn collect_mentions(app: &SolveApp) -> Vec<MentionCandidate> {
    if app.home.open {
        return Vec::new();
    }
    let mut out = Vec::new();

    // Features
    for feat in &app.session.doc.features {
        let tag = sanitize_mention_tag(&feat.name);
        if !tag.is_empty() {
            out.push(MentionCandidate {
                tag,
                kind_label: "Feature",
                feature_id: Some(feat.id),
                body_name: None,
                sub_index: None,
                sel: Sel::Feature { id: feat.id },
            });
        }
    }

    // Bodies, Faces, Edges from still world
    let st = crate::open_meshing::still_world(app);
    for body in &st.bodies {
        let btag = sanitize_mention_tag(&body.name);
        if !btag.is_empty() {
            out.push(MentionCandidate {
                tag: btag.clone(),
                kind_label: "Body",
                feature_id: None,
                body_name: Some(body.name.clone()),
                sub_index: None,
                sel: Sel::Body { name: body.name.clone() },
            });
        }
        let m = body.mesh();
        let mut max_face: Option<u32> = None;
        for &f in &m.tri_face {
            max_face = Some(max_face.map_or(f, |cur| cur.max(f)));
        }
        let face_count = max_face.map_or(0, |f| (f as usize) + 1).min(64);
        for fi in 0..face_count {
            let tag = format!("{btag}.Face{}", fi + 1);
            let pt = face_sample_point(&m, fi as u32);
            out.push(MentionCandidate {
                tag,
                kind_label: "Face",
                feature_id: None,
                body_name: Some(body.name.clone()),
                sub_index: Some(fi),
                sel: Sel::Face { body: body.name.clone(), index: fi, point: pt },
            });
        }
        let edge_count = m.edges.len().min(64);
        for ei in 0..edge_count {
            if m.seams.get(ei).copied().unwrap_or(false) {
                continue;
            }
            let tag = format!("{btag}.Edge{}", ei + 1);
            let pt = edge_sample_point(&m, ei);
            out.push(MentionCandidate {
                tag,
                kind_label: "Edge",
                feature_id: None,
                body_name: Some(body.name.clone()),
                sub_index: Some(ei),
                sel: Sel::Edge { body: body.name.clone(), index: ei, point: pt },
            });
        }
    }

    out
}

/// Build a `MentionRef` from any viewport/browser/timeline `Sel`.
fn mention_from_sel(app: &SolveApp, sel: &Sel) -> Option<MentionRef> {
    match sel {
        Sel::Feature { id } => {
            let name = app.session.doc.features.iter().find(|f| f.id == *id)?.name.clone();
            Some(MentionRef {
                tag: sanitize_mention_tag(&name),
                kind_label: "Feature".to_owned(),
                feature_id: Some(*id),
                sel: Some(sel.clone()),
                body_name: None,
                sub_index: None,
            })
        }
        Sel::Body { name } => Some(MentionRef {
            tag: sanitize_mention_tag(name),
            kind_label: "Body".to_owned(),
            feature_id: None,
            sel: Some(sel.clone()),
            body_name: Some(name.clone()),
            sub_index: None,
        }),
        Sel::Face { body, index, .. } => Some(MentionRef {
            tag: format!("{}.Face{}", sanitize_mention_tag(body), index + 1),
            kind_label: "Face".to_owned(),
            feature_id: None,
            sel: Some(sel.clone()),
            body_name: Some(body.clone()),
            sub_index: Some(*index),
        }),
        Sel::Edge { body, index, .. } => Some(MentionRef {
            tag: format!("{}.Edge{}", sanitize_mention_tag(body), index + 1),
            kind_label: "Edge".to_owned(),
            feature_id: None,
            sel: Some(sel.clone()),
            body_name: Some(body.clone()),
            sub_index: Some(*index),
        }),
        _ => None,
    }
}

/// Sync mention display names if any referenced feature was renamed, and resolve `sel` from disk-loaded mentions.
fn sync_mention_names(blocks: &mut [NoteBlock], candidates: &[MentionCandidate]) -> bool {
    let mut updated = false;
    for b in blocks.iter_mut() {
        for m in b.mentions.iter_mut() {
            if let Some(fid) = m.feature_id
                && let Some(cand) = candidates.iter().find(|c| c.feature_id == Some(fid))
            {
                if m.tag != cand.tag {
                    m.tag = cand.tag.clone();
                    updated = true;
                }
                if m.sel.is_none() {
                    m.sel = Some(cand.sel.clone());
                }
            } else if m.sel.is_none()
                && let Some(cand) = candidates.iter().find(|c| c.tag.eq_ignore_ascii_case(&m.tag))
            {
                m.sel = Some(cand.sel.clone());
                m.feature_id = cand.feature_id;
                m.body_name = cand.body_name.clone();
                m.sub_index = cand.sub_index;
            }
        }
    }
    updated
}

fn face_sample_point(mesh: &tanit_engine::geom::Mesh, face_idx: u32) -> cad_values::Vec3 {
    for (ti, &f) in mesh.tri_face.iter().enumerate() {
        if f == face_idx
            && let Some(t) = mesh.triangles.get(ti)
        {
            let a = mesh.positions.get(t[0] as usize).copied().unwrap_or(cad_values::Vec3::ZERO);
            let b = mesh.positions.get(t[1] as usize).copied().unwrap_or(cad_values::Vec3::ZERO);
            let c = mesh.positions.get(t[2] as usize).copied().unwrap_or(cad_values::Vec3::ZERO);
            return cad_values::Vec3::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0, (a.z + b.z + c.z) / 3.0);
        }
    }
    cad_values::Vec3::ZERO
}

fn edge_sample_point(mesh: &tanit_engine::geom::Mesh, edge_idx: usize) -> cad_values::Vec3 {
    if let Some(pts) = mesh.edges.get(edge_idx)
        && !pts.is_empty()
    {
        return pts[pts.len() / 2];
    }
    cad_values::Vec3::ZERO
}

fn sanitize_mention_tag(name: &str) -> String {
    name.trim().replace(' ', "_")
}

/// Select, highlight, dim other bodies to 20%, and Look At / fit a mentioned entity in the viewport.
fn focus_mention(app: &mut SolveApp, sel: Sel) {
    let mut kept = std::collections::HashSet::new();
    match &sel {
        Sel::Body { name } => {
            kept.insert(name.clone());
        }
        Sel::Face { body, .. } | Sel::Edge { body, .. } => {
            kept.insert(body.clone());
        }
        Sel::Feature { id } => {
            let st = crate::open_meshing::still_world(app);
            for b in &st.bodies {
                if b.feature == *id {
                    kept.insert(b.name.clone());
                }
            }
        }
        _ => {}
    }
    if !kept.is_empty() {
        app.notes.mention_focus_bodies = Some(kept);
        app.notes.mention_dim_set_this_frame = true;
    }
    let needs_look_at = matches!(sel, Sel::Face { .. } | Sel::Edge { .. });
    app.session.selection = vec![sel];
    if needs_look_at {
        crate::viewport::look_at_selection(app);
    }
    let _ = app.run("view.fit", json!({}));
}

/// True when either the global TANIT note or the active document's note contains text or mentions.
pub fn has_content(app: &SolveApp) -> bool {
    let global_non_empty = app.notes.global_blocks.iter().any(|b| !b.text.trim().is_empty() || !b.mentions.is_empty());
    let doc_non_empty = app.notes.doc_blocks.iter().any(|b| !b.text.trim().is_empty() || !b.mentions.is_empty());
    let saved_doc_non_empty = !app.session.doc.app_note.trim().is_empty();
    global_non_empty || doc_non_empty || saved_doc_non_empty
}

/// Extract the active `@query` ending at `cursor_char` in `text`, returning `(at_char_idx, query)`.
fn detect_active_mention(text: &str, cursor_char: usize) -> Option<(usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let end = cursor_char.min(chars.len());
    let mut i = end;
    while i > 0 {
        let c = chars[i - 1];
        if c == '@' {
            let prev_ok = i == 1 || chars[i - 2].is_whitespace() || matches!(chars[i - 2], '(' | '[' | ',' | ':');
            if prev_ok {
                let query: String = chars[i..end].iter().collect();
                return Some((i - 1, query));
            }
            return None;
        }
        if c.is_whitespace() {
            return None;
        }
        i -= 1;
    }
    None
}

/// Replace the active `@query` with inline `@Tag ` so the mention stays on the same line
/// and typing continues smoothly right after it.
fn attach_mention_chip(block: &mut NoteBlock, at_char: usize, query_len: usize, mention: MentionRef) -> usize {
    let mut chars: Vec<char> = block.text.chars().collect();
    let mut st = block.styles.clone();
    st.resize(chars.len(), 0);
    let start = at_char.min(chars.len());
    let end = (at_char + 1 + query_len).min(chars.len());
    let inline = format!("@{} ", mention.tag);
    let inline_chars: Vec<char> = inline.chars().collect();
    let inline_len = inline_chars.len();
    chars.splice(start..end, inline_chars);
    st.splice(start..end, std::iter::repeat_n(0, inline_len));
    block.text = chars.into_iter().collect();
    block.styles = st;
    if !block.mentions.iter().any(|m| m.tag.eq_ignore_ascii_case(&mention.tag) && m.kind_label == mention.kind_label) {
        block.mentions.push(mention);
    }
    start + inline_len
}

/// Find the mention whose inline `@Tag` spans `cursor_char` in `text`, if any.
fn mention_at_cursor<'a>(text: &str, cursor_char: usize, mentions: &'a [MentionRef]) -> Option<&'a MentionRef> {
    let chars: Vec<char> = text.chars().collect();
    for m in mentions {
        let needle: Vec<char> = format!("@{}", m.tag).chars().collect();
        if needle.is_empty() || needle.len() > chars.len() {
            continue;
        }
        let mut i = 0;
        while i + needle.len() <= chars.len() {
            if chars[i..i + needle.len()] == needle[..] {
                let end = i + needle.len();
                let next_ok = end == chars.len() || chars[end].is_whitespace() || matches!(chars[end], ',' | '.' | ';' | ':' | ')' | ']');
                if next_ok && cursor_char >= i && cursor_char <= end {
                    return Some(m);
                }
                i = end;
            } else {
                i += 1;
            }
        }
    }
    None
}

/// Render the floating Notes button in the bottom-right corner of the Home page.
pub fn show_home_fab(app: &mut SolveApp, ui: &mut egui::Ui) {
    app.notes.ensure_global_loaded();
    let t = Tokens::get();
    let screen = ui.ctx().content_rect();
    let rect = Rect::from_min_size(pos2(screen.right() - FAB_MARGIN - FAB_SIZE, screen.bottom() - FAB_MARGIN - FAB_SIZE), vec2(FAB_SIZE, FAB_SIZE));

    Container::new(ui.ctx(), Surface::Popup)
        .area(Id::unique("home_notes_fab_area"))
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .constrain(true)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            let (btn_rect, resp) = ui.allocate_exact_size(vec2(FAB_SIZE, FAB_SIZE), Sense::click());
            let is_open = app.notes.open && app.notes.anchor == Anchor::HomeFab;
            let hovered = resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let bg = if is_open {
                t.accent_soft
            } else if hovered {
                t.hover
            } else {
                t.toolbar
            };
            let border = if is_open { t.accent } else { t.border };
            ui.painter().rect_filled(btn_rect, 12.0, bg);
            ui.painter().rect_stroke(btn_rect, 12.0, Stroke::new(1.0, border), StrokeKind::Inside);

            let icon_name = if is_open || hovered || has_content(app) { "notes_active" } else { "notes" };
            let icon_rect = Rect::from_center_size(btn_rect.center(), vec2(24.0, 24.0));
            crate::icons::paint_icon(ui.painter(), icon_rect, icon_name, 1.0);

            tanit_ui_registry::publish_target("home:notes_fab", btn_rect);
            let resp = resp.backing_on_hover_text(tr!(app, "notes.title"));
            if resp.clicked() {
                toggle(app, Anchor::HomeFab);
            }
        });
}

/// Render the Notes editor popover if open (guarded to run at most once per pass).
pub fn show(app: &mut SolveApp, ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    if app.notes.last_rendered_pass == Some(pass) {
        return;
    }
    app.notes.last_rendered_pass = Some(pass);

    // Flush debounced auto-saves.
    if let Some(since) = app.notes.global_dirty_since
        && since.elapsed() >= SAVE_DEBOUNCE
    {
        app.notes.flush_global();
    }
    if let Some(since) = app.notes.doc_dirty_since
        && since.elapsed() >= SAVE_DEBOUNCE
    {
        if !app.home.open {
            let key = active_doc_key(app);
            if app.notes.doc_key.as_ref() == Some(&key) {
                let text = serialize_markdown(&app.notes.doc_blocks);
                if app.session.doc.app_note != text {
                    app.session.doc_mut().app_note = text;
                    app.session.mark_unsaved();
                }
            }
        }
        app.notes.doc_dirty_since = None;
        app.notes.doc_saved_at = Some(Instant::now());
    }

    if !app.notes.open {
        return;
    }

    if app.notes.global_dirty_since.is_some() || app.notes.doc_dirty_since.is_some() {
        ctx.request_repaint_after(Duration::from_millis(120));
    }

    app.notes.ensure_global_loaded();
    if app.home.open {
        app.notes.tab = NoteTab::Global;
        app.notes.mention_query = None;
        app.notes.mention_selection_snapshot = None;
    } else {
        let key = active_doc_key(app);
        let doc_note = app.session.doc.app_note.clone();
        app.notes.sync_document(key, &doc_note);
    }

    let t = Tokens::get();
    let screen = ctx.content_rect();
    let anchor_handle = match app.notes.anchor {
        Anchor::StatusBar => "status:notes",
        Anchor::HomeFab => "home:notes_fab",
    };
    let anchor_rect = tanit_ui_registry::rect_of(anchor_handle);
    let pos = match anchor_rect {
        Some(r) => pos2(r.right().min(screen.right() - 12.0), (r.top() - 8.0).max(PANEL_HEIGHT + 12.0)),
        None => pos2(screen.right() - 18.0, screen.bottom() - 48.0),
    };

    let panel_w = PANEL_WIDTH.min((screen.width() - 24.0).max(260.0));
    let panel_h = PANEL_HEIGHT.min((screen.height() - 80.0).max(240.0));

    let placeholder_txt = tr!(app, "notes.placeholder");
    let exit_code_tip = tr!(app, "notes.exit_code_tip");
    let bold_tip = tr!(app, "notes.bold_tip");
    let italic_tip = tr!(app, "notes.italic_tip");
    let underline_tip = tr!(app, "notes.underline_tip");
    let strike_tip = tr!(app, "notes.strike_tip");
    let checklist_tip = tr!(app, "notes.checklist_tip");
    let numbered_tip = tr!(app, "notes.numbered_tip");
    let code_tip = tr!(app, "notes.code_tip");
    let global_label = tr!(app, "notes.tab_global");
    let doc_label = tr!(app, "notes.tab_document");
    let close_tip = tr!(app, "ui.close");
    let saving_txt = tr!(app, "notes.saving");
    let saved_txt = tr!(app, "notes.saved");

    let active_tab = app.notes.tab;
    let is_doc_tab = active_tab == NoteTab::Document && !app.home.open;
    let mention_candidates = if is_doc_tab { collect_mentions(app) } else { Vec::new() };

    // Auto-update mention names whenever a feature is renamed.
    let mut renamed_any = false;
    if is_doc_tab {
        renamed_any = sync_mention_names(&mut app.notes.doc_blocks, &mention_candidates);
    }

    // If `@` mention mode is active and the user selects an entity from viewport/browser/timeline,
    // insert that entity as a mention chip automatically!
    let mut picked_from_scene: Option<MentionRef> = None;
    if is_doc_tab
        && app.notes.mention_query.is_some()
        && let Some(prev_sel) = app.notes.mention_selection_snapshot.as_ref()
        && &app.session.selection != prev_sel
        && let Some(last_sel) = app.session.selection.last()
    {
        picked_from_scene = mention_from_sel(app, last_sel);
    }

    let mut should_close = false;
    let mut tab_switched_to = None;
    let mut clicked_mention: Option<Sel> = None;
    let mut mention_popup_rect: Option<Rect> = None;

    let area = Container::new(ctx, Surface::Popup)
        .area(Id::unique("tanit_notes_popover"))
        .order(Order::Foreground)
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(pos)
        .constrain(true)
        .fade_in(false)
        .show(ctx, |ui| {
            let frame = Container::popup_frame(ui.style())
                .fill(t.overlay)
                .corner_radius(t.radius_lg)
                .inner_margin(Margin::ZERO)
                .stroke(Stroke::new(1.0, t.border));
            Container::show_backing(ui, frame, |ui| {
                ui.set_width(panel_w);
                ui.set_height(panel_h);

                // Absorb clicks inside the panel so nothing passes through to the viewport.
                let full_rect = ui.max_rect();
                let _ = ui.interact(full_rect, Id::unique("notes_backdrop_block"), Sense::click_and_drag());

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

                    // Header bar
                    let header_h = 38.0;
                    let (header_rect, _) = ui.allocate_exact_size(vec2(panel_w, header_h), Sense::hover());
                    ui.painter().rect_filled(header_rect, egui::CornerRadius { nw: t.radius_lg, ne: t.radius_lg, sw: 0, se: 0 }, t.toolbar);
                    ui.painter().hline(header_rect.x_range(), header_rect.bottom(), Stroke::new(1.0, t.border));

                    let mut header_ui = ui.new_child(egui::UiBuilder::new().max_rect(header_rect.shrink2(vec2(10.0, 0.0))));
                    header_ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        let icon_r = Rect::from_center_size(ui.cursor().left_center() + vec2(9.0, 0.0), vec2(16.0, 16.0));
                        crate::icons::paint_icon(ui.painter(), icon_r, "notes_active", 1.0);
                        ui.add_space(22.0);

                        let global_selected = active_tab == NoteTab::Global;
                        if draw_header_tab(ui, global_label, global_selected, &t) && !global_selected {
                            tab_switched_to = Some(NoteTab::Global);
                        }

                        if !app.home.open {
                            let doc_selected = active_tab == NoteTab::Document;
                            if draw_header_tab(ui, doc_label, doc_selected, &t) && !doc_selected {
                                tab_switched_to = Some(NoteTab::Document);
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            // Close (×) button
                            let (close_rect, close_resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                            if close_resp.hovered() {
                                ui.painter().rect_filled(close_rect, f32::from(t.control_radius), t.hover);
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let c = close_rect.center();
                            let d = 4.2;
                            let s = Stroke::new(1.5, if close_resp.hovered() { t.text } else { t.text_dim });
                            ui.painter().line_segment([c + vec2(-d, -d), c + vec2(d, d)], s);
                            ui.painter().line_segment([c + vec2(d, -d), c + vec2(-d, d)], s);
                            if close_resp.backing_on_hover_text(close_tip).clicked() {
                                should_close = true;
                            }

                            // Pin / keep-open button next to ×
                            let (pin_rect, pin_resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                            if app.notes.pinned {
                                ui.painter().rect_filled(pin_rect, f32::from(t.control_radius), t.accent_soft);
                            } else if pin_resp.hovered() {
                                ui.painter().rect_filled(pin_rect, f32::from(t.control_radius), t.hover);
                            }
                            if pin_resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            paint_pin_icon(
                                ui.painter(),
                                pin_rect.center(),
                                app.notes.pinned,
                                if app.notes.pinned {
                                    t.accent
                                } else if pin_resp.hovered() {
                                    t.text
                                } else {
                                    t.text_dim
                                },
                            );
                            let pin_tip = if app.notes.pinned { "Unpin (allow click-outside to close)" } else { "Keep open while navigating design" };
                            if pin_resp.backing_on_hover_text(pin_tip).clicked() {
                                app.notes.pinned = !app.notes.pinned;
                            }

                            ui.add_space(6.0);
                            let is_dirty = match active_tab {
                                NoteTab::Global => app.notes.global_dirty_since.is_some(),
                                NoteTab::Document => app.notes.doc_dirty_since.is_some(),
                            };
                            let status_text = if is_dirty { saving_txt } else { saved_txt };
                            let status_color = if is_dirty { t.warning } else { t.text_dim };
                            ui.label(egui::RichText::new(status_text).size(10.5).color(status_color));
                        });
                    });

                    // Body
                    let toolbar_h = 36.0;
                    let body_h = (panel_h - header_h - toolbar_h).max(80.0);
                    let (body_rect, _) = ui.allocate_exact_size(vec2(panel_w, body_h), Sense::hover());

                    let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));
                    let mut changed = renamed_any;

                    // Keyboard shortcuts for inline formatting
                    let mut shortcut_style: Option<u8> = None;
                    let mods = ui.input(|i| i.modifiers);
                    let cmd = mods.command || mods.ctrl;
                    if cmd && !mods.alt {
                        if ui.input_mut(|i| i.consume_key(mods, Key::B)) {
                            shortcut_style = Some(STYLE_BOLD);
                        } else if ui.input_mut(|i| i.consume_key(mods, Key::I)) {
                            shortcut_style = Some(STYLE_ITALIC);
                        } else if ui.input_mut(|i| i.consume_key(mods, Key::U)) {
                            shortcut_style = Some(STYLE_UNDERLINE);
                        } else if mods.shift && ui.input_mut(|i| i.consume_key(mods, Key::X)) {
                            shortcut_style = Some(STYLE_STRIKE);
                        }
                    }

                    // Detect Backspace/Delete pressed OR auto-repeated so holding deletes continuously across blocks.
                    let backspace_event = ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: Key::Backspace, pressed: true, .. })));
                    let delete_event = ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: Key::Delete, pressed: true, .. })));
                    let arrow_up = ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: Key::ArrowUp, pressed: true, .. })));
                    let arrow_down = ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: Key::ArrowDown, pressed: true, .. })));
                    let arrow_left = ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: Key::ArrowLeft, pressed: true, .. })));
                    let arrow_right = ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: Key::ArrowRight, pressed: true, .. })));

                    let mut next_id = app.notes.next_id;
                    let mut focused_block = app.notes.focused_block;
                    let mut pending_focus = app.notes.pending_focus.take();
                    let mut pending_selection = app.notes.pending_selection.take();
                    let mut typing_style = app.notes.typing_style;
                    let mut mention_query = app.notes.mention_query.clone();

                    let blocks = match active_tab {
                        NoteTab::Global => &mut app.notes.global_blocks,
                        NoteTab::Document => &mut app.notes.doc_blocks,
                    };

                    // If user picked an entity from viewport/browser/timeline while `@` was active, attach it!
                    if let Some(mref) = picked_from_scene.take()
                        && let Some((mbid, at_char, q)) = mention_query.take()
                        && let Some(b) = blocks.iter_mut().find(|b| b.id == mbid)
                    {
                        let new_cur = attach_mention_chip(b, at_char, q.chars().count(), mref);
                        pending_focus = Some((mbid, Some(new_cur)));
                        app.notes.mention_selection_snapshot = None;
                        changed = true;
                    }

                    if let Some(bit) = shortcut_style {
                        toggle_style_on_active_block(ui.ctx(), blocks, active_tab, focused_block, &mut typing_style, &mut pending_selection, bit);
                        changed = true;
                    }

                    let mut remove_mention: Option<(usize, usize)> = None;

                    egui::ScrollArea::vertical().id_salt(("notes_scroll", active_tab as u8)).auto_shrink([false, false]).show(&mut body_ui, |ui| {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.set_width((panel_w - 28.0).max(160.0));
                                ui.spacing_mut().item_spacing = vec2(0.0, 5.0);

                                let mut structural_op: Option<StructuralOp> = None;
                                let mut num_counter: usize = 0;

                                for idx in 0..blocks.len() {
                                    blocks[idx].sync_styles();
                                    let kind = blocks[idx].kind;
                                    match kind {
                                        BlockKind::NumberedItem => {
                                            num_counter = num_counter.saturating_add(1);
                                        }
                                        _ => {
                                            num_counter = 0;
                                        }
                                    }
                                    let display_number = num_counter;
                                    let block_id = blocks[idx].id;
                                    let egui_id = Id::unique(("notes_block", active_tab as u8, block_id));

                                    if let Some((fid, cursor_pos)) = pending_focus
                                        && fid == block_id
                                    {
                                        ui.ctx().memory_mut(|m| m.request_focus(egui_id));
                                        if let Some(pos) = cursor_pos
                                            && let Some(mut state) = TextEdit::load_state(ui.ctx(), egui_id)
                                        {
                                            state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(pos))));
                                            state.store(ui.ctx(), egui_id);
                                        }
                                        focused_block = Some(block_id);
                                        pending_focus = None;
                                    }

                                    if let Some((sid, start, end)) = pending_selection
                                        && sid == block_id
                                    {
                                        if let Some(mut state) = TextEdit::load_state(ui.ctx(), egui_id) {
                                            state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(start), CCursor::new(end))));
                                            state.store(ui.ctx(), egui_id);
                                        }
                                        ui.ctx().memory_mut(|m| m.request_focus(egui_id));
                                        pending_selection = None;
                                    }

                                    let styles_snapshot = blocks[idx].styles.clone();
                                    let mentions_snapshot = blocks[idx].mentions.clone();
                                    let has_chips =
                                        is_doc_tab && blocks[idx].mentions.iter().any(|m| !blocks[idx].text.contains(&format!("@{}", m.tag)));
                                    let is_focused = ui.memory(|m| m.has_focus(egui_id));
                                    let prev_cursor = TextEdit::load_state(ui.ctx(), egui_id).and_then(|s| s.cursor.char_range());
                                    let text_len = blocks[idx].text.chars().count();
                                    let cursor_at_start =
                                        prev_cursor.is_some_and(|r| usize::from(r.primary.index) == 0 && usize::from(r.secondary.index) == 0);
                                    let cursor_at_end = prev_cursor
                                        .is_some_and(|r| usize::from(r.primary.index) >= text_len && usize::from(r.secondary.index) >= text_len);
                                    let cursor_on_first_line = prev_cursor.is_some_and(|r| {
                                        let pos = usize::from(r.primary.index).min(text_len);
                                        !blocks[idx].text.chars().take(pos).any(|c| c == '\n')
                                    });
                                    let cursor_on_last_line = prev_cursor.is_some_and(|r| {
                                        let pos = usize::from(r.primary.index).min(text_len);
                                        !blocks[idx].text.chars().skip(pos).any(|c| c == '\n')
                                    });
                                    let hide_empty_text = false;

                                    let mut arrow_handled = false;
                                    if is_focused && mention_query.is_none() {
                                        if (arrow_up && cursor_on_first_line) || (arrow_left && cursor_at_start) {
                                            if idx > 0 {
                                                let prev_b = &blocks[idx - 1];
                                                pending_focus = Some((prev_b.id, Some(prev_b.text.chars().count())));
                                                arrow_handled = true;
                                            }
                                        } else if ((arrow_down && cursor_on_last_line) || (arrow_right && cursor_at_end)) && idx + 1 < blocks.len() {
                                            pending_focus = Some((blocks[idx + 1].id, Some(0)));
                                            arrow_handled = true;
                                        }
                                    }
                                    let delete_at_end = is_focused && !arrow_handled && delete_event && cursor_at_end && idx + 1 < blocks.len();
                                    let backspace_at_start = is_focused
                                        && !arrow_handled
                                        && backspace_event
                                        && idx > 0
                                        && (blocks[idx].text.is_empty() || cursor_at_start);

                                    if !hide_empty_text {
                                        match kind {
                                            BlockKind::Paragraph => {
                                                let old_text = blocks[idx].text.clone();
                                                let hint = if blocks.len() == 1 && blocks[0].text.is_empty() && blocks[0].mentions.is_empty() {
                                                    placeholder_txt
                                                } else {
                                                    ""
                                                };
                                                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                                    let job = build_styled_layout_job(
                                                        buf.as_str(),
                                                        &styles_snapshot,
                                                        &mentions_snapshot,
                                                        wrap_width,
                                                        &t,
                                                        false,
                                                    );
                                                    ui.fonts_mut(|f| f.layout_job(job))
                                                };
                                                let enter_pressed = is_focused && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
                                                let merge_or_delete = backspace_at_start;

                                                let desired_w = if has_chips { (panel_w - 140.0).clamp(60.0, 220.0) } else { f32::INFINITY };
                                                let out = TextEdit::multiline(&mut blocks[idx].text)
                                                    .id(egui_id)
                                                    .frame(egui::Frame::NONE)
                                                    .desired_width(desired_w)
                                                    .desired_rows(1)
                                                    .hint_text(hint)
                                                    .text_color(t.text)
                                                    .layouter(&mut layouter)
                                                    .show(ui);

                                                if out.response.gained_focus() || out.response.has_focus() {
                                                    focused_block = Some(block_id);
                                                }
                                                if out.response.changed() {
                                                    blocks[idx].apply_text_diff(&old_text, typing_style);
                                                    changed = true;
                                                    if let Some(trigger) = check_markdown_trigger(&blocks[idx].text) {
                                                        structural_op = Some(StructuralOp::Convert { idx, trigger });
                                                    } else if enter_pressed && !blocks[idx].text.is_empty() {
                                                        let split_at = out
                                                            .cursor_range
                                                            .map(|r| usize::from(r.primary.index).saturating_sub(1))
                                                            .unwrap_or(blocks[idx].text.chars().count());
                                                        structural_op = Some(StructuralOp::Split { idx, split_at, new_kind: BlockKind::Paragraph });
                                                    } else if enter_pressed {
                                                        blocks[idx].text.retain(|c| c != '\n');
                                                        blocks[idx].sync_styles();
                                                        structural_op = Some(StructuralOp::InsertAfter { idx, kind: BlockKind::Paragraph });
                                                    }
                                                } else if merge_or_delete {
                                                    structural_op = Some(StructuralOp::MergeIntoPrev { idx });
                                                } else if delete_at_end {
                                                    structural_op = Some(StructuralOp::MergeIntoPrev { idx: idx + 1 });
                                                }
                                                if out.response.has_focus()
                                                    && let Some((mid, _, _)) = &mention_query
                                                    && *mid != block_id
                                                {
                                                    mention_query = None;
                                                    app.notes.mention_selection_snapshot = None;
                                                }
                                                if is_doc_tab
                                                    && out.response.clicked()
                                                    && let Some(cur) = out.cursor_range.map(|r| usize::from(r.primary.index))
                                                    && let Some(m) = mention_at_cursor(&blocks[idx].text, cur, &blocks[idx].mentions)
                                                    && let Some(sel) = m.sel.clone()
                                                {
                                                    clicked_mention = Some(sel);
                                                }
                                                if is_doc_tab && (out.response.has_focus() || out.response.changed()) {
                                                    let cur = out
                                                        .cursor_range
                                                        .map(|r| usize::from(r.primary.index))
                                                        .unwrap_or(blocks[idx].text.chars().count());
                                                    let next_q = detect_active_mention(&blocks[idx].text, cur).map(|(at, q)| (block_id, at, q));
                                                    if next_q.is_some() && mention_query.is_none() {
                                                        app.notes.mention_selection_snapshot = Some(app.session.selection.clone());
                                                    }
                                                    mention_query = next_q;
                                                }
                                            }
                                            BlockKind::BulletItem => {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    ui.add_space(10.0); // Hanging tab space before bullet
                                                    let (dot_r, _) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
                                                    ui.painter().circle_filled(dot_r.center(), 2.6, t.accent);

                                                    let old_text = blocks[idx].text.clone();
                                                    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                                        let job = build_styled_layout_job(
                                                            buf.as_str(),
                                                            &styles_snapshot,
                                                            &mentions_snapshot,
                                                            wrap_width,
                                                            &t,
                                                            false,
                                                        );
                                                        ui.fonts_mut(|f| f.layout_job(job))
                                                    };
                                                    let enter_pressed = is_focused && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
                                                    let backspace_empty = is_focused && blocks[idx].text.is_empty() && backspace_event;

                                                    let out = TextEdit::multiline(&mut blocks[idx].text)
                                                        .id(egui_id)
                                                        .frame(egui::Frame::NONE)
                                                        .desired_width(f32::INFINITY)
                                                        .desired_rows(1)
                                                        .text_color(t.text)
                                                        .layouter(&mut layouter)
                                                        .show(ui);

                                                    if out.response.gained_focus() || out.response.has_focus() {
                                                        focused_block = Some(block_id);
                                                    }
                                                    if out.response.changed() {
                                                        blocks[idx].apply_text_diff(&old_text, typing_style);
                                                        changed = true;
                                                        if enter_pressed {
                                                            let split_at = out
                                                                .cursor_range
                                                                .map(|r| usize::from(r.primary.index).saturating_sub(1))
                                                                .unwrap_or(blocks[idx].text.chars().count());
                                                            structural_op =
                                                                Some(StructuralOp::Split { idx, split_at, new_kind: BlockKind::BulletItem });
                                                        }
                                                    } else if backspace_empty {
                                                        structural_op = Some(StructuralOp::ToParagraph { idx });
                                                    } else if backspace_at_start {
                                                        structural_op = Some(StructuralOp::MergeIntoPrev { idx });
                                                    } else if delete_at_end {
                                                        structural_op = Some(StructuralOp::MergeIntoPrev { idx: idx + 1 });
                                                    }
                                                    if out.response.has_focus()
                                                        && let Some((mid, _, _)) = &mention_query
                                                        && *mid != block_id
                                                    {
                                                        mention_query = None;
                                                        app.notes.mention_selection_snapshot = None;
                                                    }
                                                    if is_doc_tab
                                                        && out.response.clicked()
                                                        && let Some(cur) = out.cursor_range.map(|r| usize::from(r.primary.index))
                                                        && let Some(m) = mention_at_cursor(&blocks[idx].text, cur, &blocks[idx].mentions)
                                                        && let Some(sel) = m.sel.clone()
                                                    {
                                                        clicked_mention = Some(sel);
                                                    }
                                                    if is_doc_tab && (out.response.has_focus() || out.response.changed()) {
                                                        let cur = out
                                                            .cursor_range
                                                            .map(|r| usize::from(r.primary.index))
                                                            .unwrap_or(blocks[idx].text.chars().count());
                                                        let next_q = detect_active_mention(&blocks[idx].text, cur).map(|(at, q)| (block_id, at, q));
                                                        if next_q.is_some() && mention_query.is_none() {
                                                            app.notes.mention_selection_snapshot = Some(app.session.selection.clone());
                                                        }
                                                        mention_query = next_q;
                                                    }
                                                });
                                            }
                                            BlockKind::CheckItem { checked } => {
                                                let mut is_checked = checked;
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 7.0;
                                                    let (cb_rect, cb_resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
                                                    if cb_resp.hovered() {
                                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                    }
                                                    paint_checkbox(ui.painter(), cb_rect, is_checked, &t);
                                                    if cb_resp.clicked() {
                                                        is_checked = !is_checked;
                                                        blocks[idx].kind = BlockKind::CheckItem { checked: is_checked };
                                                        changed = true;
                                                    }

                                                    let old_text = blocks[idx].text.clone();
                                                    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                                        let job = build_styled_layout_job(
                                                            buf.as_str(),
                                                            &styles_snapshot,
                                                            &mentions_snapshot,
                                                            wrap_width,
                                                            &t,
                                                            is_checked,
                                                        );
                                                        ui.fonts_mut(|f| f.layout_job(job))
                                                    };
                                                    let enter_pressed = is_focused && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
                                                    let backspace_empty = is_focused && blocks[idx].text.is_empty() && backspace_event;

                                                    let out = TextEdit::multiline(&mut blocks[idx].text)
                                                        .id(egui_id)
                                                        .frame(egui::Frame::NONE)
                                                        .desired_width(f32::INFINITY)
                                                        .desired_rows(1)
                                                        .text_color(if is_checked { t.text_dim } else { t.text })
                                                        .layouter(&mut layouter)
                                                        .show(ui);

                                                    if out.response.gained_focus() || out.response.has_focus() {
                                                        focused_block = Some(block_id);
                                                    }
                                                    if out.response.changed() {
                                                        blocks[idx].apply_text_diff(&old_text, typing_style);
                                                        changed = true;
                                                        if enter_pressed {
                                                            let split_at = out
                                                                .cursor_range
                                                                .map(|r| usize::from(r.primary.index).saturating_sub(1))
                                                                .unwrap_or(blocks[idx].text.chars().count());
                                                            structural_op = Some(StructuralOp::Split {
                                                                idx,
                                                                split_at,
                                                                new_kind: BlockKind::CheckItem { checked: false },
                                                            });
                                                        }
                                                    } else if backspace_empty {
                                                        structural_op = Some(StructuralOp::ToParagraph { idx });
                                                    } else if backspace_at_start {
                                                        structural_op = Some(StructuralOp::MergeIntoPrev { idx });
                                                    } else if delete_at_end {
                                                        structural_op = Some(StructuralOp::MergeIntoPrev { idx: idx + 1 });
                                                    }
                                                    if out.response.has_focus()
                                                        && let Some((mid, _, _)) = &mention_query
                                                        && *mid != block_id
                                                    {
                                                        mention_query = None;
                                                        app.notes.mention_selection_snapshot = None;
                                                    }
                                                    if is_doc_tab
                                                        && out.response.clicked()
                                                        && let Some(cur) = out.cursor_range.map(|r| usize::from(r.primary.index))
                                                        && let Some(m) = mention_at_cursor(&blocks[idx].text, cur, &blocks[idx].mentions)
                                                        && let Some(sel) = m.sel.clone()
                                                    {
                                                        clicked_mention = Some(sel);
                                                    }
                                                    if is_doc_tab && (out.response.has_focus() || out.response.changed()) {
                                                        let cur = out
                                                            .cursor_range
                                                            .map(|r| usize::from(r.primary.index))
                                                            .unwrap_or(blocks[idx].text.chars().count());
                                                        let next_q = detect_active_mention(&blocks[idx].text, cur).map(|(at, q)| (block_id, at, q));
                                                        if next_q.is_some() && mention_query.is_none() {
                                                            app.notes.mention_selection_snapshot = Some(app.session.selection.clone());
                                                        }
                                                        mention_query = next_q;
                                                    }
                                                });
                                            }
                                            BlockKind::NumberedItem => {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    ui.allocate_ui(vec2(20.0, 18.0), |ui| {
                                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                            ui.label(egui::RichText::new(format!("{display_number}.")).size(12.5).color(t.accent));
                                                        });
                                                    });

                                                    let old_text = blocks[idx].text.clone();
                                                    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                                        let job = build_styled_layout_job(
                                                            buf.as_str(),
                                                            &styles_snapshot,
                                                            &mentions_snapshot,
                                                            wrap_width,
                                                            &t,
                                                            false,
                                                        );
                                                        ui.fonts_mut(|f| f.layout_job(job))
                                                    };
                                                    let enter_pressed = is_focused && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
                                                    let backspace_empty = is_focused && blocks[idx].text.is_empty() && backspace_event;

                                                    let out = TextEdit::multiline(&mut blocks[idx].text)
                                                        .id(egui_id)
                                                        .frame(egui::Frame::NONE)
                                                        .desired_width(f32::INFINITY)
                                                        .desired_rows(1)
                                                        .text_color(t.text)
                                                        .layouter(&mut layouter)
                                                        .show(ui);

                                                    if out.response.gained_focus() || out.response.has_focus() {
                                                        focused_block = Some(block_id);
                                                    }
                                                    if out.response.changed() {
                                                        blocks[idx].apply_text_diff(&old_text, typing_style);
                                                        changed = true;
                                                        if enter_pressed {
                                                            let split_at = out
                                                                .cursor_range
                                                                .map(|r| usize::from(r.primary.index).saturating_sub(1))
                                                                .unwrap_or(blocks[idx].text.chars().count());
                                                            structural_op =
                                                                Some(StructuralOp::Split { idx, split_at, new_kind: BlockKind::NumberedItem });
                                                        }
                                                    } else if backspace_empty {
                                                        structural_op = Some(StructuralOp::ToParagraph { idx });
                                                    } else if backspace_at_start {
                                                        structural_op = Some(StructuralOp::MergeIntoPrev { idx });
                                                    } else if delete_at_end {
                                                        structural_op = Some(StructuralOp::MergeIntoPrev { idx: idx + 1 });
                                                    }
                                                    if out.response.has_focus()
                                                        && let Some((mid, _, _)) = &mention_query
                                                        && *mid != block_id
                                                    {
                                                        mention_query = None;
                                                        app.notes.mention_selection_snapshot = None;
                                                    }
                                                    if is_doc_tab
                                                        && out.response.clicked()
                                                        && let Some(cur) = out.cursor_range.map(|r| usize::from(r.primary.index))
                                                        && let Some(m) = mention_at_cursor(&blocks[idx].text, cur, &blocks[idx].mentions)
                                                        && let Some(sel) = m.sel.clone()
                                                    {
                                                        clicked_mention = Some(sel);
                                                    }
                                                    if is_doc_tab && (out.response.has_focus() || out.response.changed()) {
                                                        let cur = out
                                                            .cursor_range
                                                            .map(|r| usize::from(r.primary.index))
                                                            .unwrap_or(blocks[idx].text.chars().count());
                                                        let next_q = detect_active_mention(&blocks[idx].text, cur).map(|(at, q)| (block_id, at, q));
                                                        if next_q.is_some() && mention_query.is_none() {
                                                            app.notes.mention_selection_snapshot = Some(app.session.selection.clone());
                                                        }
                                                        mention_query = next_q;
                                                    }
                                                });
                                            }
                                            BlockKind::CodeBlock => {
                                                let code_bg = darken(t.toolbar, 0.28);
                                                let frame = egui::Frame::NONE
                                                    .fill(code_bg)
                                                    .stroke(Stroke::new(1.0, t.border))
                                                    .corner_radius(6.0)
                                                    .inner_margin(Margin::symmetric(8, 6));
                                                frame.show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.label(egui::RichText::new("code").monospace().size(10.0).color(t.text_dim));
                                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                            let del_resp = ui
                                                                .add(
                                                                    egui::Button::new(egui::RichText::new("×").size(12.5).color(t.text_dim))
                                                                        .frame(false),
                                                                )
                                                                .backing_on_hover_text("Delete code block");
                                                            if del_resp.hovered() {
                                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                            }
                                                            if del_resp.clicked() {
                                                                if blocks.len() > 1 {
                                                                    structural_op = Some(StructuralOp::Delete { idx });
                                                                } else {
                                                                    structural_op = Some(StructuralOp::ToParagraph { idx });
                                                                }
                                                            }
                                                            ui.add_space(6.0);
                                                            let exit_resp = ui
                                                                .add(
                                                                    egui::Button::new(egui::RichText::new("Exit ↓").size(10.0).color(t.text_dim))
                                                                        .frame(false),
                                                                )
                                                                .backing_on_hover_text(exit_code_tip);
                                                            if exit_resp.hovered() {
                                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                            }
                                                            if exit_resp.clicked() {
                                                                structural_op = Some(StructuralOp::InsertAfter { idx, kind: BlockKind::Paragraph });
                                                            }
                                                        });
                                                    });
                                                    ui.add_space(2.0);
                                                    let ctrl_enter = is_focused
                                                        && ui.input(|i| i.key_pressed(Key::Enter) && (i.modifiers.ctrl || i.modifiers.command));
                                                    let backspace_empty = is_focused && blocks[idx].text.is_empty() && backspace_event;

                                                    let out = TextEdit::multiline(&mut blocks[idx].text)
                                                        .id(egui_id)
                                                        .font(FontId::monospace(11.5))
                                                        .frame(egui::Frame::NONE)
                                                        .desired_width(f32::INFINITY)
                                                        .desired_rows(2)
                                                        .text_color(t.text)
                                                        .hint_text("// code...")
                                                        .show(ui);
                                                    if out.response.gained_focus() || out.response.has_focus() {
                                                        focused_block = Some(block_id);
                                                    }
                                                    if out.response.changed() {
                                                        blocks[idx].sync_styles();
                                                        changed = true;
                                                        if blocks[idx].text.ends_with("\n```") || blocks[idx].text.ends_with("\n```\n") {
                                                            let trimmed = blocks[idx]
                                                                .text
                                                                .trim_end_matches('\n')
                                                                .strip_suffix("```")
                                                                .unwrap_or(&blocks[idx].text)
                                                                .trim_end_matches('\n')
                                                                .to_string();
                                                            blocks[idx].text = trimmed;
                                                            blocks[idx].sync_styles();
                                                            structural_op = Some(StructuralOp::InsertAfter { idx, kind: BlockKind::Paragraph });
                                                        }
                                                    } else if backspace_empty {
                                                        if blocks.len() > 1 {
                                                            structural_op = Some(StructuralOp::Delete { idx });
                                                        } else {
                                                            structural_op = Some(StructuralOp::ToParagraph { idx });
                                                        }
                                                    } else if backspace_at_start {
                                                        structural_op = Some(StructuralOp::MergeIntoPrev { idx });
                                                    } else if delete_at_end {
                                                        structural_op = Some(StructuralOp::MergeIntoPrev { idx: idx + 1 });
                                                    }
                                                    if ctrl_enter {
                                                        structural_op = Some(StructuralOp::InsertAfter { idx, kind: BlockKind::Paragraph });
                                                    }
                                                });
                                            }
                                        }
                                    }

                                    // Legacy/orphan @mention chips (mentions not already written inline as @Tag)
                                    if has_chips {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
                                            for (mi, m) in blocks[idx].mentions.iter().enumerate() {
                                                if blocks[idx].text.contains(&format!("@{}", m.tag)) {
                                                    continue;
                                                }
                                                let chip_label = format!("@{} · {}", m.tag, m.kind_label);
                                                let chip_frame = egui::Frame::NONE
                                                    .fill(t.accent_soft)
                                                    .stroke(Stroke::new(0.8, t.accent.gamma_multiply(0.5)))
                                                    .corner_radius(4.0)
                                                    .inner_margin(Margin::symmetric(6, 2));
                                                chip_frame.show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 4.0;
                                                        let lbl_resp = ui
                                                            .add(
                                                                egui::Label::new(egui::RichText::new(chip_label).size(10.5).color(t.accent))
                                                                    .sense(Sense::click()),
                                                            )
                                                            .backing_on_hover_text("Click to highlight & Look At in viewport");
                                                        if lbl_resp.hovered() {
                                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                        }
                                                        if lbl_resp.clicked()
                                                            && let Some(sel) = m.sel.clone()
                                                        {
                                                            clicked_mention = Some(sel);
                                                        }
                                                        let rm_resp = ui
                                                            .add(
                                                                egui::Label::new(egui::RichText::new("×").size(10.5).color(t.text_dim))
                                                                    .sense(Sense::click()),
                                                            )
                                                            .backing_on_hover_text("Remove mention");
                                                        if rm_resp.hovered() {
                                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                        }
                                                        if rm_resp.clicked() {
                                                            remove_mention = Some((idx, mi));
                                                        }
                                                    });
                                                });
                                            }
                                        });
                                    }
                                }

                                if let Some((bidx, midx)) = remove_mention
                                    && let Some(b) = blocks.get_mut(bidx)
                                    && midx < b.mentions.len()
                                {
                                    b.mentions.remove(midx);
                                    changed = true;
                                }

                                if let Some(op) = structural_op {
                                    apply_structural_op(blocks, &mut next_id, &mut pending_focus, op);
                                    changed = true;
                                }

                                // Empty space below last block focuses it or adds a paragraph if last is a code block/chip.
                                let spare_h = (body_h - 80.0).max(24.0);
                                let (_, spare_resp) = ui.allocate_exact_size(vec2(panel_w - 28.0, spare_h), Sense::click());
                                if spare_resp.clicked() {
                                    if let Some(last) = blocks.last() {
                                        if matches!(last.kind, BlockKind::CodeBlock) || !last.mentions.is_empty() {
                                            let id = next_id;
                                            next_id = next_id.saturating_add(1);
                                            blocks.push(NoteBlock::plain(id, BlockKind::Paragraph, String::new()));
                                            pending_focus = Some((id, Some(0)));
                                            changed = true;
                                        } else {
                                            pending_focus = Some((last.id, Some(last.text.chars().count())));
                                        }
                                    } else {
                                        let id = next_id;
                                        next_id = next_id.saturating_add(1);
                                        blocks.push(NoteBlock::plain(id, BlockKind::Paragraph, String::new()));
                                        pending_focus = Some((id, Some(0)));
                                        changed = true;
                                    }
                                }
                            });
                            ui.add_space(12.0);
                        });
                        ui.add_space(10.0);
                    });

                    // Bottom inline formatting toolbar
                    let (tb_rect, _) = ui.allocate_exact_size(vec2(panel_w, toolbar_h), Sense::hover());
                    ui.painter().rect_filled(tb_rect, egui::CornerRadius { nw: 0, ne: 0, sw: t.radius_lg, se: t.radius_lg }, t.toolbar);
                    ui.painter().hline(tb_rect.x_range(), tb_rect.top(), Stroke::new(1.0, t.border));

                    let mut tb_ui = ui.new_child(egui::UiBuilder::new().max_rect(tb_rect.shrink2(vec2(10.0, 0.0))));
                    tb_ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;

                        if toolbar_style_btn(ui, "B", STYLE_BOLD, (typing_style & STYLE_BOLD) != 0, bold_tip, &t) {
                            toggle_style_on_active_block(
                                ui.ctx(),
                                blocks,
                                active_tab,
                                focused_block,
                                &mut typing_style,
                                &mut pending_selection,
                                STYLE_BOLD,
                            );
                            changed = true;
                        }
                        if toolbar_style_btn(ui, "I", STYLE_ITALIC, (typing_style & STYLE_ITALIC) != 0, italic_tip, &t) {
                            toggle_style_on_active_block(
                                ui.ctx(),
                                blocks,
                                active_tab,
                                focused_block,
                                &mut typing_style,
                                &mut pending_selection,
                                STYLE_ITALIC,
                            );
                            changed = true;
                        }
                        if toolbar_style_btn(ui, "U", STYLE_UNDERLINE, (typing_style & STYLE_UNDERLINE) != 0, underline_tip, &t) {
                            toggle_style_on_active_block(
                                ui.ctx(),
                                blocks,
                                active_tab,
                                focused_block,
                                &mut typing_style,
                                &mut pending_selection,
                                STYLE_UNDERLINE,
                            );
                            changed = true;
                        }
                        if toolbar_style_btn(ui, "S", STYLE_STRIKE, (typing_style & STYLE_STRIKE) != 0, strike_tip, &t) {
                            toggle_style_on_active_block(
                                ui.ctx(),
                                blocks,
                                active_tab,
                                focused_block,
                                &mut typing_style,
                                &mut pending_selection,
                                STYLE_STRIKE,
                            );
                            changed = true;
                        }

                        ui.add_space(4.0);
                        let sep_x = ui.cursor().left();
                        ui.painter().vline(sep_x, (tb_rect.top() + 8.0)..=(tb_rect.bottom() - 8.0), Stroke::new(1.0, t.border));
                        ui.add_space(6.0);

                        let active_kind = focused_block.and_then(|fid| blocks.iter().find(|b| b.id == fid).map(|b| b.kind));
                        let bullet_active = matches!(active_kind, Some(BlockKind::BulletItem));
                        let check_active = matches!(active_kind, Some(BlockKind::CheckItem { .. }));
                        let num_active = matches!(active_kind, Some(BlockKind::NumberedItem));
                        let code_active = matches!(active_kind, Some(BlockKind::CodeBlock));

                        // Bullet list button (•) placed right next to the checklist icon.
                        if toolbar_bullet_btn(ui, bullet_active, "Bullet list (- )", &t) {
                            toggle_block_kind(blocks, &mut focused_block, &mut pending_focus, &mut next_id, BlockKind::BulletItem);
                            changed = true;
                        }
                        if toolbar_checkbox_btn(ui, check_active, checklist_tip, &t) {
                            toggle_block_kind(blocks, &mut focused_block, &mut pending_focus, &mut next_id, BlockKind::CheckItem { checked: false });
                            changed = true;
                        }
                        if toolbar_toggle_btn(ui, "1.", num_active, numbered_tip, &t) {
                            toggle_block_kind(blocks, &mut focused_block, &mut pending_focus, &mut next_id, BlockKind::NumberedItem);
                            changed = true;
                        }
                        if toolbar_toggle_btn(ui, "</>", code_active, code_tip, &t) {
                            toggle_block_kind(blocks, &mut focused_block, &mut pending_focus, &mut next_id, BlockKind::CodeBlock);
                            changed = true;
                        }

                        if is_doc_tab {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let hint = if mention_query.is_some() { "Pick in view or list" } else { "@ mention" };
                                let col = if mention_query.is_some() { t.accent } else { t.text_dim };
                                ui.label(egui::RichText::new(hint).size(10.0).color(col));
                            });
                        }
                    });

                    // Scrollable @ mention suggestion popup in Document Note
                    if is_doc_tab && let Some((mbid, at_char, ref q)) = mention_query.clone() {
                        let ql = q.to_ascii_lowercase();
                        let filtered: Vec<&MentionCandidate> = mention_candidates
                            .iter()
                            .filter(|c| ql.is_empty() || c.tag.to_ascii_lowercase().contains(&ql) || c.kind_label.to_ascii_lowercase().contains(&ql))
                            .collect();
                        if !filtered.is_empty() {
                            let popup_pos = pos2(full_rect.left() + 12.0, full_rect.bottom() - toolbar_h - 6.0);
                            let mut picked_cand: Option<MentionRef> = None;
                            let mp = Container::new(ctx, Surface::Popup)
                                .area(Id::unique("notes_mention_popup"))
                                .order(Order::Tooltip)
                                .pivot(Align2::LEFT_BOTTOM)
                                .fixed_pos(popup_pos)
                                .constrain(true)
                                .fade_in(false)
                                .show(ctx, |ui| {
                                    let frame = Container::popup_frame(ui.style())
                                        .fill(t.toolbar)
                                        .corner_radius(6.0)
                                        .inner_margin(Margin::symmetric(4, 4))
                                        .stroke(Stroke::new(1.0, t.border));
                                    frame.show(ui, |ui| {
                                        ui.set_width((panel_w - 28.0).max(180.0));
                                        egui::ScrollArea::vertical().id_salt("notes_mention_scroll").max_height(180.0).show(ui, |ui| {
                                            for cand in &filtered {
                                                let row_label = format!("@{}", cand.tag);
                                                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                                                if resp.hovered() {
                                                    ui.painter().rect_filled(r, 4.0, t.hover);
                                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                }
                                                ui.painter().text(
                                                    pos2(r.left() + 6.0, r.center().y),
                                                    Align2::LEFT_CENTER,
                                                    &row_label,
                                                    FontId::proportional(11.5),
                                                    t.text,
                                                );
                                                ui.painter().text(
                                                    pos2(r.right() - 6.0, r.center().y),
                                                    Align2::RIGHT_CENTER,
                                                    cand.kind_label,
                                                    FontId::proportional(10.0),
                                                    t.text_dim,
                                                );
                                                if resp.clicked() {
                                                    picked_cand = Some(cand.to_ref());
                                                }
                                            }
                                        });
                                    });
                                });
                            mention_popup_rect = Some(mp.response.rect);
                            if let Some(mref) = picked_cand
                                && let Some(b) = blocks.iter_mut().find(|b| b.id == mbid)
                            {
                                let new_cursor = attach_mention_chip(b, at_char, q.chars().count(), mref);
                                pending_focus = Some((mbid, Some(new_cursor)));
                                mention_query = None;
                                app.notes.mention_selection_snapshot = None;
                                changed = true;
                            }
                        }
                    }

                    app.notes.next_id = next_id;
                    app.notes.focused_block = focused_block;
                    app.notes.pending_focus = pending_focus;
                    app.notes.pending_selection = pending_selection;
                    app.notes.typing_style = typing_style;
                    app.notes.mention_query = mention_query;

                    if changed {
                        let now = Instant::now();
                        match active_tab {
                            NoteTab::Global => app.notes.global_dirty_since = Some(now),
                            NoteTab::Document => {
                                app.notes.doc_dirty_since = Some(now);
                                let text = serialize_markdown(&app.notes.doc_blocks);
                                if app.session.doc.app_note != text {
                                    app.session.doc_mut().app_note = text;
                                    app.session.mark_unsaved();
                                }
                            }
                        }
                    }
                });
            });
        });

    tanit_ui_registry::publish_target("notes:panel", area.response.rect);

    if app.notes.mention_focus_bodies.is_some() && !app.notes.mention_dim_set_this_frame {
        let user_acted = ctx.input(|i| i.pointer.any_pressed() || i.events.iter().any(|e| matches!(e, Event::Key { pressed: true, .. })));
        if user_acted {
            app.notes.mention_focus_bodies = None;
        }
    }
    app.notes.mention_dim_set_this_frame = false;

    if let Some(sel) = clicked_mention {
        focus_mention(app, sel);
    }

    if let Some(new_tab) = tab_switched_to {
        flush(app);
        app.notes.tab = new_tab;
        app.notes.focused_block = None;
        app.notes.mention_query = None;
        app.notes.mention_selection_snapshot = None;
    }

    let esc = ctx.input(|i| i.key_pressed(Key::Escape));
    if esc && app.notes.mention_query.is_some() {
        app.notes.mention_query = None;
        app.notes.mention_selection_snapshot = None;
        return;
    }
    // Never close on outside click when pinned or actively picking an @ mention from viewport/browser/timeline.
    let outside_click = if app.notes.opened_this_frame || app.notes.pinned || app.notes.mention_query.is_some() {
        false
    } else {
        ctx.input(|i| {
            if !i.pointer.any_pressed() {
                return false;
            }
            i.pointer.interact_pos().is_some_and(|p| {
                let in_panel = area.response.rect.contains(p);
                let in_anchor = anchor_rect.is_some_and(|r| r.contains(p));
                let in_mention = mention_popup_rect.is_some_and(|r| r.contains(p));
                !in_panel && !in_anchor && !in_mention
            })
        })
    };
    app.notes.opened_this_frame = false;

    if should_close || (esc && !app.notes.pinned) || outside_click {
        close(app);
    }
}

fn paint_pin_icon(painter: &egui::Painter, center: egui::Pos2, pinned: bool, color: Color32) {
    let s = Stroke::new(1.4, color);
    if pinned {
        painter.circle_filled(center + vec2(0.0, -3.2), 3.6, color);
        painter.line_segment([center + vec2(0.0, 0.2), center + vec2(0.0, 5.5)], Stroke::new(1.7, color));
    } else {
        // Angled unpinned pushpin
        painter.circle_stroke(center + vec2(2.0, -2.5), 3.0, s);
        painter.line_segment([center + vec2(-0.2, -0.3), center + vec2(-4.2, 4.2)], s);
    }
}

fn paint_checkbox(painter: &egui::Painter, rect: Rect, checked: bool, t: &Tokens) {
    let bg = if checked { t.accent } else { Color32::TRANSPARENT };
    let stroke = if checked { t.accent } else { t.text_dim };
    painter.rect_filled(rect, 4.0, bg);
    painter.rect_stroke(rect, 4.0, Stroke::new(1.3, stroke), StrokeKind::Inside);
    if checked {
        let p1 = rect.min + vec2(3.8, 8.2);
        let p2 = rect.min + vec2(6.8, 11.2);
        let p3 = rect.min + vec2(12.2, 4.8);
        let cs = Stroke::new(1.8, t.on_accent);
        painter.line_segment([p1, p2], cs);
        painter.line_segment([p2, p3], cs);
    }
}

fn draw_header_tab(ui: &mut egui::Ui, label: &str, selected: bool, t: &Tokens) -> bool {
    let font = FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), t.text);
    let w = galley.size().x + 16.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if selected {
        t.accent_soft
    } else if resp.hovered() {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 5.0, bg);
    }
    let color = if selected {
        t.accent
    } else if resp.hovered() {
        t.text
    } else {
        t.text_dim
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, font, color);
    if selected {
        ui.painter().hline((rect.left() + 5.0)..=(rect.right() - 5.0), rect.bottom() - 1.0, Stroke::new(1.5, t.accent));
    }
    resp.clicked()
}

fn toolbar_style_btn(ui: &mut egui::Ui, label: &str, style_bit: u8, active: bool, tooltip: &str, t: &Tokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if active {
        t.accent_soft
    } else if resp.hovered() {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 4.0, bg);
    }
    let color = if active {
        t.accent
    } else if resp.hovered() {
        t.text
    } else {
        t.text_dim
    };
    let font_id = if style_bit == STYLE_BOLD { crate::ui_kit::type_face::bold(13.0) } else { FontId::proportional(13.0) };
    let mut fmt = TextFormat::simple(font_id, color);
    fmt.italics = style_bit == STYLE_ITALIC;
    fmt.underline = if style_bit == STYLE_UNDERLINE { Stroke::new(1.0, color) } else { Stroke::NONE };
    fmt.strikethrough = if style_bit == STYLE_STRIKE { Stroke::new(1.0, color) } else { Stroke::NONE };
    let mut job = LayoutJob::default();
    job.append(label, 0.0, fmt);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(rect.center() - galley.size() * 0.5, galley, color);
    resp.backing_on_hover_text(tooltip).clicked()
}

fn toolbar_bullet_btn(ui: &mut egui::Ui, active: bool, tooltip: &str, t: &Tokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if active {
        t.accent_soft
    } else if resp.hovered() {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 4.0, bg);
    }
    let color = if active {
        t.accent
    } else if resp.hovered() {
        t.text
    } else {
        t.text_dim
    };
    ui.painter().circle_filled(rect.center(), 3.0, color);
    resp.backing_on_hover_text(tooltip).clicked()
}

fn toolbar_checkbox_btn(ui: &mut egui::Ui, active: bool, tooltip: &str, t: &Tokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if active {
        t.accent_soft
    } else if resp.hovered() {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 4.0, bg);
    }
    let box_rect = Rect::from_center_size(rect.center(), vec2(14.0, 14.0));
    paint_checkbox(ui.painter(), box_rect, active, t);
    if !active {
        let p1 = box_rect.min + vec2(3.2, 7.2);
        let p2 = box_rect.min + vec2(5.9, 9.8);
        let p3 = box_rect.min + vec2(10.8, 4.2);
        let cs = Stroke::new(1.4, if resp.hovered() { t.text } else { t.text_dim });
        ui.painter().line_segment([p1, p2], cs);
        ui.painter().line_segment([p2, p3], cs);
    }
    resp.backing_on_hover_text(tooltip).clicked()
}

fn toolbar_toggle_btn(ui: &mut egui::Ui, label: &str, active: bool, tooltip: &str, t: &Tokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if active {
        t.accent_soft
    } else if resp.hovered() {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 4.0, bg);
    }
    let color = if active {
        t.accent
    } else if resp.hovered() {
        t.text
    } else {
        t.text_dim
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.0), color);
    resp.backing_on_hover_text(tooltip).clicked()
}

fn darken(c: Color32, amount: f32) -> Color32 {
    let f = (1.0 - amount).clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied((c.r() as f32 * f) as u8, (c.g() as f32 * f) as u8, (c.b() as f32 * f) as u8, c.a())
}

enum StructuralOp {
    InsertAfter { idx: usize, kind: BlockKind },
    Split { idx: usize, split_at: usize, new_kind: BlockKind },
    Convert { idx: usize, trigger: (BlockKind, usize) },
    ToParagraph { idx: usize },
    MergeIntoPrev { idx: usize },
    Delete { idx: usize },
}

fn apply_structural_op(blocks: &mut Vec<NoteBlock>, next_id: &mut u64, pending_focus: &mut Option<(u64, Option<usize>)>, op: StructuralOp) {
    match op {
        StructuralOp::InsertAfter { idx, kind } => {
            let new_id = *next_id;
            *next_id = next_id.saturating_add(1);
            let at = (idx + 1).min(blocks.len());
            blocks.insert(at, NoteBlock::plain(new_id, kind, String::new()));
            *pending_focus = Some((new_id, Some(0)));
        }
        StructuralOp::Split { idx, split_at, new_kind } => {
            if let Some(b) = blocks.get_mut(idx) {
                let mut chars: Vec<char> = b.text.chars().collect();
                let mut styles = b.styles.clone();
                styles.resize(chars.len(), 0);
                if split_at < chars.len() && chars[split_at] == '\n' {
                    chars.remove(split_at);
                    styles.remove(split_at);
                } else if let Some(nl) = chars.iter().position(|&c| c == '\n') {
                    chars.remove(nl);
                    styles.remove(nl);
                }
                let at = split_at.min(chars.len());
                let right_chars = chars.split_off(at);
                let right_styles = styles.split_off(at);
                b.text = chars.into_iter().collect();
                b.styles = styles;
                let new_id = *next_id;
                *next_id = next_id.saturating_add(1);
                blocks.insert(
                    idx + 1,
                    NoteBlock { id: new_id, kind: new_kind, text: right_chars.into_iter().collect(), styles: right_styles, mentions: Vec::new() },
                );
                *pending_focus = Some((new_id, Some(0)));
            }
        }
        StructuralOp::Convert { idx, trigger: (kind, strip_bytes) } => {
            if let Some(b) = blocks.get_mut(idx) {
                b.kind = kind;
                let rest = b.text.get(strip_bytes..).unwrap_or("").to_owned();
                let strip_chars = b.text.get(..strip_bytes).map(|s| s.chars().count()).unwrap_or(0);
                let new_styles = b.styles.get(strip_chars..).unwrap_or(&[]).to_vec();
                b.text = rest;
                b.styles = new_styles;
                b.sync_styles();
                *pending_focus = Some((b.id, Some(0)));
            }
        }
        StructuralOp::ToParagraph { idx } => {
            if let Some(b) = blocks.get_mut(idx) {
                b.kind = BlockKind::Paragraph;
                *pending_focus = Some((b.id, Some(0)));
            }
        }
        StructuralOp::MergeIntoPrev { idx } => {
            if idx > 0 && idx < blocks.len() {
                let removed = blocks.remove(idx);
                if let Some(prev) = blocks.get_mut(idx - 1) {
                    let prev_len = prev.text.chars().count();
                    prev.text.push_str(&removed.text);
                    prev.styles.extend(removed.styles);
                    prev.mentions.extend(removed.mentions);
                    prev.sync_styles();
                    *pending_focus = Some((prev.id, Some(prev_len)));
                }
            }
        }
        StructuralOp::Delete { idx } => {
            if blocks.len() > 1 && idx < blocks.len() {
                blocks.remove(idx);
                let prev = idx.saturating_sub(1);
                if let Some(b) = blocks.get(prev) {
                    *pending_focus = Some((b.id, Some(b.text.chars().count())));
                }
            }
        }
    }
}

fn toggle_style_on_active_block(
    ctx: &egui::Context,
    blocks: &mut [NoteBlock],
    active_tab: NoteTab,
    focused_block: Option<u64>,
    typing_style: &mut u8,
    pending_selection: &mut Option<(u64, usize, usize)>,
    bit: u8,
) {
    let Some(tid) = focused_block.or_else(|| blocks.last().map(|b| b.id)) else {
        *typing_style ^= bit;
        return;
    };
    let Some(idx) = blocks.iter().position(|b| b.id == tid) else {
        *typing_style ^= bit;
        return;
    };
    blocks[idx].sync_styles();

    let egui_id = Id::unique(("notes_block", active_tab as u8, tid));
    let range = TextEdit::load_state(ctx, egui_id).and_then(|s| s.cursor.char_range()).map(|r| {
        let a = usize::from(r.primary.index).min(usize::from(r.secondary.index));
        let b = usize::from(r.primary.index).max(usize::from(r.secondary.index));
        (a, b)
    });

    if let Some((start, end)) = range
        && end > start
    {
        let e = end.min(blocks[idx].styles.len());
        let s = start.min(e);
        let all_have = blocks[idx].styles[s..e].iter().all(|&st| (st & bit) != 0);
        for st in &mut blocks[idx].styles[s..e] {
            if all_have {
                *st &= !bit;
            } else {
                *st |= bit;
            }
        }
        *pending_selection = Some((tid, s, e));
    } else {
        *typing_style ^= bit;
    }
}

fn toggle_block_kind(
    blocks: &mut Vec<NoteBlock>,
    focused_block: &mut Option<u64>,
    pending_focus: &mut Option<(u64, Option<usize>)>,
    next_id: &mut u64,
    desired: BlockKind,
) {
    let target_id = focused_block.or_else(|| blocks.last().map(|b| b.id));
    let Some(tid) = target_id else { return };
    let Some(idx) = blocks.iter().position(|b| b.id == tid) else { return };

    let current = blocks[idx].kind;
    let same = matches!(
        (current, desired),
        (BlockKind::BulletItem, BlockKind::BulletItem)
            | (BlockKind::CheckItem { .. }, BlockKind::CheckItem { .. })
            | (BlockKind::NumberedItem, BlockKind::NumberedItem)
            | (BlockKind::CodeBlock, BlockKind::CodeBlock)
    );
    if same {
        blocks[idx].kind = BlockKind::Paragraph;
        *pending_focus = Some((tid, Some(blocks[idx].text.chars().count())));
    } else if blocks[idx].text.is_empty() || matches!(current, BlockKind::BulletItem | BlockKind::CheckItem { .. } | BlockKind::NumberedItem) {
        blocks[idx].kind = desired;
        *pending_focus = Some((tid, Some(blocks[idx].text.chars().count())));
    } else if matches!(desired, BlockKind::CodeBlock) {
        let new_id = *next_id;
        *next_id = next_id.saturating_add(1);
        blocks.insert(idx + 1, NoteBlock::plain(new_id, BlockKind::CodeBlock, String::new()));
        *pending_focus = Some((new_id, Some(0)));
        *focused_block = Some(new_id);
    } else {
        blocks[idx].kind = desired;
        *pending_focus = Some((tid, Some(blocks[idx].text.chars().count())));
    }
}

/// Detect markdown block triggers typed at the start of a paragraph.
pub fn check_markdown_trigger(text: &str) -> Option<(BlockKind, usize)> {
    if text.starts_with("- [ ] ") {
        Some((BlockKind::CheckItem { checked: false }, 6))
    } else if text.starts_with("- [x] ") || text.starts_with("- [X] ") {
        Some((BlockKind::CheckItem { checked: true }, 6))
    } else if text.starts_with("- ") || text.starts_with("* ") {
        Some((BlockKind::BulletItem, 2))
    } else if text.starts_with("```") {
        Some((BlockKind::CodeBlock, 3))
    } else {
        let digits = text.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 && text.get(digits..).is_some_and(|rest| rest.starts_with(". ")) { Some((BlockKind::NumberedItem, digits + 2)) } else { None }
    }
}

/// Parse inline Markdown and embedded `[[kind:id|tag]]` mention tokens into pure display text,
/// per-character style bitmasks, and clean `MentionRef` chips.
fn parse_inline_content(raw: &str) -> (String, Vec<u8>, Vec<MentionRef>) {
    let mut text = String::with_capacity(raw.len());
    let mut styles = Vec::with_capacity(raw.len());
    let mut mentions = Vec::new();
    let mut flags: u8 = 0;
    let bytes = raw.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // Parse saved mention chip: [[feat:42|Crank_RearWeb]] or [[Body:Body1]]
        if bytes.get(i..i + 2) == Some(b"[[")
            && let Some(end_rel) = raw.get(i + 2..).and_then(|s| s.find("]]"))
        {
            let inner = &raw[i + 2..i + 2 + end_rel];
            if let Some(m) = parse_mention_token(inner) {
                mentions.push(m);
                i += 2 + end_rel + 2;
                continue;
            }
        }
        if bytes.get(i..i + 2) == Some(b"**") {
            flags ^= STYLE_BOLD;
            i += 2;
            continue;
        }
        if bytes.get(i..i + 2) == Some(b"~~") {
            flags ^= STYLE_STRIKE;
            i += 2;
            continue;
        }
        if bytes.get(i..i + 3) == Some(b"<u>") {
            flags |= STYLE_UNDERLINE;
            i += 3;
            continue;
        }
        if bytes.get(i..i + 4) == Some(b"</u>") {
            flags &= !STYLE_UNDERLINE;
            i += 4;
            continue;
        }
        if bytes[i] == b'*' {
            flags ^= STYLE_ITALIC;
            i += 1;
            continue;
        }
        if let Some(ch) = raw.get(i..).and_then(|s| s.chars().next()) {
            text.push(ch);
            styles.push(flags);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    (text, styles, mentions)
}

fn parse_mention_token(inner: &str) -> Option<MentionRef> {
    let mut parts = inner.split('|');
    let head = parts.next()?;
    let tag = parts.next()?.to_owned();
    let mut hparts = head.split(':');
    let kind_label = hparts.next()?.to_owned();
    let id_or_name = hparts.next().unwrap_or("");
    let feature_id = if kind_label == "Feature" { id_or_name.parse::<u64>().ok() } else { None };
    let body_name = if kind_label != "Feature" && !id_or_name.is_empty() { Some(id_or_name.to_owned()) } else { None };
    let sub_index = hparts.next().and_then(|s| s.parse::<usize>().ok());
    Some(MentionRef { tag, kind_label, feature_id, sel: None, body_name, sub_index })
}

fn serialize_mention_token(m: &MentionRef) -> String {
    let id_part = if let Some(fid) = m.feature_id {
        fid.to_string()
    } else if let Some(bn) = &m.body_name {
        if let Some(si) = m.sub_index { format!("{bn}:{si}") } else { bn.clone() }
    } else {
        String::new()
    };
    format!("[[{}:{}|{}]]", m.kind_label, id_part, m.tag)
}

fn serialize_inline_content(text: &str, styles: &[u8], mentions: &[MentionRef]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cur: u8 = 0;
    for (i, ch) in text.chars().enumerate() {
        let next = styles.get(i).copied().unwrap_or(0);
        if next != cur {
            if (cur & STYLE_STRIKE) != 0 && (next & STYLE_STRIKE) == 0 {
                out.push_str("~~");
            }
            if (cur & STYLE_UNDERLINE) != 0 && (next & STYLE_UNDERLINE) == 0 {
                out.push_str("</u>");
            }
            if (cur & STYLE_ITALIC) != 0 && (next & STYLE_ITALIC) == 0 {
                out.push('*');
            }
            if (cur & STYLE_BOLD) != 0 && (next & STYLE_BOLD) == 0 {
                out.push_str("**");
            }
            if (cur & STYLE_BOLD) == 0 && (next & STYLE_BOLD) != 0 {
                out.push_str("**");
            }
            if (cur & STYLE_ITALIC) == 0 && (next & STYLE_ITALIC) != 0 {
                out.push('*');
            }
            if (cur & STYLE_UNDERLINE) == 0 && (next & STYLE_UNDERLINE) != 0 {
                out.push_str("<u>");
            }
            if (cur & STYLE_STRIKE) == 0 && (next & STYLE_STRIKE) != 0 {
                out.push_str("~~");
            }
            cur = next;
        }
        out.push(ch);
    }
    if (cur & STYLE_STRIKE) != 0 {
        out.push_str("~~");
    }
    if (cur & STYLE_UNDERLINE) != 0 {
        out.push_str("</u>");
    }
    if (cur & STYLE_ITALIC) != 0 {
        out.push('*');
    }
    if (cur & STYLE_BOLD) != 0 {
        out.push_str("**");
    }
    for m in mentions {
        out.push_str(&serialize_mention_token(m));
    }
    out
}

/// Parse Markdown string into structured editable blocks with zero visible markup characters.
pub fn parse_markdown(input: &str, next_id: &mut u64) -> Vec<NoteBlock> {
    let mut blocks = Vec::new();
    let mut in_code = false;
    let mut code_buf = Vec::new();

    for line in input.lines() {
        if in_code {
            if line.trim_end() == "```" {
                let id = *next_id;
                *next_id = next_id.saturating_add(1);
                blocks.push(NoteBlock::plain(id, BlockKind::CodeBlock, code_buf.join("\n")));
                code_buf.clear();
                in_code = false;
            } else {
                code_buf.push(line);
            }
            continue;
        }

        if line.trim_start().starts_with("```") {
            in_code = true;
            code_buf.clear();
            continue;
        }

        let id = *next_id;
        *next_id = next_id.saturating_add(1);

        if let Some(rest) = line.strip_prefix("- [ ] ") {
            let (text, styles, mentions) = parse_inline_content(rest);
            blocks.push(NoteBlock { id, kind: BlockKind::CheckItem { checked: false }, text, styles, mentions });
        } else if let Some(rest) = line.strip_prefix("- [x] ").or_else(|| line.strip_prefix("- [X] ")) {
            let (text, styles, mentions) = parse_inline_content(rest);
            blocks.push(NoteBlock { id, kind: BlockKind::CheckItem { checked: true }, text, styles, mentions });
        } else if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            let (text, styles, mentions) = parse_inline_content(rest);
            blocks.push(NoteBlock { id, kind: BlockKind::BulletItem, text, styles, mentions });
        } else {
            let digits = line.bytes().take_while(|b| b.is_ascii_digit()).count();
            if digits > 0
                && let Some(rest) = line.get(digits + 2..)
                && line.get(digits..digits + 2) == Some(". ")
            {
                let (text, styles, mentions) = parse_inline_content(rest);
                blocks.push(NoteBlock { id, kind: BlockKind::NumberedItem, text, styles, mentions });
            } else {
                let (text, styles, mentions) = parse_inline_content(line);
                blocks.push(NoteBlock { id, kind: BlockKind::Paragraph, text, styles, mentions });
            }
        }
    }

    if in_code {
        let id = *next_id;
        *next_id = next_id.saturating_add(1);
        blocks.push(NoteBlock::plain(id, BlockKind::CodeBlock, code_buf.join("\n")));
    }

    if blocks.is_empty() {
        let id = *next_id;
        *next_id = next_id.saturating_add(1);
        blocks.push(NoteBlock::plain(id, BlockKind::Paragraph, String::new()));
    }

    blocks
}

/// Serialize structured blocks back to portable Markdown.
pub fn serialize_markdown(blocks: &[NoteBlock]) -> String {
    let mut lines = Vec::with_capacity(blocks.len());
    let mut num = 0usize;
    for b in blocks {
        match b.kind {
            BlockKind::NumberedItem => {
                num = num.saturating_add(1);
                lines.push(format!("{num}. {}", serialize_inline_content(&b.text, &b.styles, &b.mentions)));
            }
            BlockKind::BulletItem => {
                num = 0;
                lines.push(format!("- {}", serialize_inline_content(&b.text, &b.styles, &b.mentions)));
            }
            BlockKind::CheckItem { checked } => {
                num = 0;
                let mark = if checked { "x" } else { " " };
                lines.push(format!("- [{mark}] {}", serialize_inline_content(&b.text, &b.styles, &b.mentions)));
            }
            BlockKind::Paragraph => {
                num = 0;
                lines.push(serialize_inline_content(&b.text, &b.styles, &b.mentions));
            }
            BlockKind::CodeBlock => {
                num = 0;
                lines.push("```".to_owned());
                lines.push(b.text.clone());
                lines.push("```".to_owned());
            }
        }
    }
    lines.join("\n")
}

/// Build an egui [`LayoutJob`] from plain `text`, per-character `styles`, and inline `@Tag` mentions.
fn build_styled_layout_job(text: &str, styles: &[u8], mentions: &[MentionRef], wrap_width: f32, t: &Tokens, base_strike: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return job;
    }

    let mut is_mention = vec![false; chars.len()];
    for m in mentions {
        let needle: Vec<char> = format!("@{}", m.tag).chars().collect();
        if needle.is_empty() || needle.len() > chars.len() {
            continue;
        }
        let mut i = 0;
        while i + needle.len() <= chars.len() {
            if chars[i..i + needle.len()] == needle[..] {
                let end = i + needle.len();
                let next_ok = end == chars.len() || chars[end].is_whitespace() || matches!(chars[end], ',' | '.' | ';' | ':' | ')' | ']');
                if next_ok {
                    for flag in &mut is_mention[i..end] {
                        *flag = true;
                    }
                }
                i = end;
            } else {
                i += 1;
            }
        }
    }

    let make_fmt = |st: u8, mentioned: bool| -> TextFormat {
        let bold = (st & STYLE_BOLD) != 0;
        let italic = (st & STYLE_ITALIC) != 0;
        let underline = (st & STYLE_UNDERLINE) != 0;
        let strike = base_strike || (st & STYLE_STRIKE) != 0;
        let color = if mentioned {
            t.accent
        } else if base_strike {
            t.text_dim
        } else {
            t.text
        };
        let font_id = if bold || mentioned { crate::ui_kit::type_face::bold(12.5) } else { FontId::proportional(12.5) };
        let mut fmt = TextFormat::simple(font_id, color);
        if mentioned {
            fmt.background = t.accent_soft;
        }
        fmt.italics = italic;
        fmt.underline = if underline { Stroke::new(1.0, color) } else { Stroke::NONE };
        fmt.strikethrough = if strike { Stroke::new(1.0, color) } else { Stroke::NONE };
        fmt
    };

    let mut run_start = 0;
    let mut run_st = styles.first().copied().unwrap_or(0);
    let mut run_m = is_mention[0];

    for idx in 1..chars.len() {
        let st = styles.get(idx).copied().unwrap_or(0);
        let m = is_mention[idx];
        if st != run_st || m != run_m {
            let seg: String = chars[run_start..idx].iter().collect();
            job.append(&seg, 0.0, make_fmt(run_st, run_m));
            run_start = idx;
            run_st = st;
            run_m = m;
        }
    }
    let seg: String = chars[run_start..].iter().collect();
    job.append(&seg, 0.0, make_fmt(run_st, run_m));
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_roundtrip_strips_markers_and_keeps_mentions() {
        let src = "Hello **bold** *italic* <u>under</u> ~~old~~\n- Bullet\n- [ ] Task one\n- [x] Task two\n1. First\n2. Second\n```\nlet x = 1;\n```\n[[Feature:42|Crank_RearWeb]]";
        let mut next_id = 1;
        let blocks = parse_markdown(src, &mut next_id);
        assert_eq!(blocks.len(), 8);
        assert_eq!(blocks[0].text, "Hello bold italic under old");
        assert_eq!(blocks[1].kind, BlockKind::BulletItem);
        assert_eq!(blocks[7].text, "");
        assert_eq!(blocks[7].mentions.len(), 1);
        assert_eq!(blocks[7].mentions[0].tag, "Crank_RearWeb");
        assert_eq!(blocks[7].mentions[0].feature_id, Some(42));
        assert_eq!(serialize_markdown(&blocks), src);
    }

    #[test]
    fn markdown_triggers_detect_lists_and_code() {
        assert_eq!(check_markdown_trigger("- [ ] buy"), Some((BlockKind::CheckItem { checked: false }, 6)));
        assert_eq!(check_markdown_trigger("- [x] done"), Some((BlockKind::CheckItem { checked: true }, 6)));
        assert_eq!(check_markdown_trigger("- item"), Some((BlockKind::BulletItem, 2)));
        assert_eq!(check_markdown_trigger("1. item"), Some((BlockKind::NumberedItem, 3)));
        assert_eq!(check_markdown_trigger("```"), Some((BlockKind::CodeBlock, 3)));
        assert_eq!(check_markdown_trigger("plain text"), None);
    }

    #[test]
    fn mention_detection_handles_cursor_positions() {
        assert_eq!(detect_active_mention("Check @Ext", 10), Some((6, "Ext".into())));
        assert_eq!(detect_active_mention("@Body1", 6), Some((0, "Body1".into())));
        assert_eq!(detect_active_mention("email@test.com", 14), None);
        assert_eq!(detect_active_mention("hello world", 11), None);
    }

    #[test]
    fn global_notes_persist_across_reloads() {
        let dir = std::env::temp_dir().join(format!("tanit_notes_test_{}", std::process::id()));
        let path = dir.join("tanit-notes.md");
        let _ = std::fs::remove_dir_all(&dir);

        let mut state = NotesState::default();
        state.set_global_path_for_test(path.clone());
        state.ensure_global_loaded();
        assert!(state.global_markdown().contains("Welcome to TANIT Notes"));

        state.global_blocks = vec![NoteBlock::plain(1, BlockKind::Paragraph, "Global note".into())];
        state.global_dirty_since = Some(Instant::now());
        state.flush_global();

        let mut reloaded = NotesState::default();
        reloaded.set_global_path_for_test(path.clone());
        reloaded.ensure_global_loaded();
        assert_eq!(reloaded.global_markdown(), "Global note");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn document_note_tracks_active_doc_and_preserves_independently() {
        let mut h = crate::scenario::Harness::new();
        h.app.home.open = false;
        h.app.notes.tab = NoteTab::Document;
        h.app.notes.open = true;

        h.app.session.doc_mut().app_note = "First doc note".into();
        let key1 = active_doc_key(&h.app);
        h.app.notes.sync_document(key1, "First doc note");
        assert_eq!(serialize_markdown(&h.app.notes.doc_blocks), "First doc note");

        let key2 = (1, "SecondDoc".to_string(), None);
        h.app.notes.sync_document(key2, "Second doc note");
        assert_eq!(serialize_markdown(&h.app.notes.doc_blocks), "Second doc note");
    }
}
