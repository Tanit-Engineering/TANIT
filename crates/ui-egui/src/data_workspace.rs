//! The DATA workspace: GridCraft, embedded, over the active DATA document's workbook (or the CAD
//! design's embedded spreadsheet). Its ribbon card goes in TANIT's ribbon under TANIT's DATA tabs,
//! its formula bar, grid, sheet tabs, panes and dialogs below, and the CAD parameter table stays
//! in step with the design.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use egui::{Rect, Sense, Stroke, pos2, vec2};
use gridcraft_core::{CellRef, Value};
use gridcraft_model::{Sheet, Workbook};
use gridcraft_ui_egui::embed::{HostBooks, HostButton, HostRequest, TableEdit, is_name_table, name_table_edits};
use gridcraft_ui_egui::{Inbox, Services, SheetApp};
use serde_json::json;
use tanit_engine::doc::project_model::{EnvironmentDocumentData, EnvironmentKind};
use tanit_theme::Tokens;
use tanit_views::ViewKind;

use crate::SolveApp;
use crate::ui_kit::BackingTooltipExt as _;

/// The sheet headed "Parameter", "Expression" is the CAD parameter table.
const PARAM_HEADERS: [&str; 5] = ["Parameter", "Expression", "Value", "Unit", "Description"];

/// The DATA ribbon tabs: TANIT's name and GridCraft's.
const TABS: [(&str, &str); 12] = [
    ("HOME", "Home"),
    ("INSERT", "Insert"),
    ("DRAW", "Draw"),
    ("PAGE LAYOUT", "Page Layout"),
    ("FORMULAS", "Formulas"),
    ("DATA", "Data"),
    ("REVIEW", "Review"),
    ("VIEW", "View"),
    ("AUTOMATE", "Automate"),
    ("TABLE DESIGN", "Table Design"),
    ("CHART DESIGN", "Chart Design"),
    ("HEADER & FOOTER", "Header & Footer"),
];

const SYNC_CAD: &str = "cad.sync";
const LIVE_LINK: &str = "cad.liveLink";

fn tanit_tab(grid: &str) -> Option<&'static str> {
    TABS.iter().find(|(_, g)| *g == grid).map(|(t, _)| *t)
}

fn grid_tab(tanit: &str) -> Option<&'static str> {
    TABS.iter().find(|(t, _)| *t == tanit).map(|(_, g)| *g)
}

/// Whether a DATA tab belongs to a selected object (a table, a chart, a header).
pub(crate) fn is_contextual(tab: &str) -> bool {
    matches!(tab, "TABLE DESIGN" | "CHART DESIGN" | "HEADER & FOOTER")
}

/// Which workbook GridCraft shows.
#[derive(Clone, Debug, PartialEq, Eq)]
enum BookKey {
    /// A DATA document of the project.
    Document(String),
    /// The spreadsheet inside a CAD design.
    Design(String),
}

/// A file dialog GridCraft asked for, answered with TANIT's pickers.
enum Ask {
    Open,
    Picture(Inbox),
    Save { name: String, bytes: Vec<u8> },
}

struct Grid {
    app: SheetApp,
    books: HostBooks<BookKey>,
    /// TANIT's ribbon tab as last passed to or taken from GridCraft.
    tab: String,
    asks: Rc<RefCell<Vec<Ask>>>,
    /// Files TANIT's Open dialog read, for GridCraft to open.
    opened: Inbox,
}

impl Grid {
    fn new(ctx: &egui::Context) -> Grid {
        let asks = Rc::new(RefCell::new(Vec::new()));
        let opened = Inbox::default();
        let app = SheetApp::embedded(gridcraft_engine::Session::new(), services(ctx, &asks, &opened));
        Grid { app, books: HostBooks::default(), tab: String::new(), asks, opened }
    }
}

pub struct DataWorkspaceState {
    grid: Option<Box<Grid>>,
    pub show_browser: bool,
    /// Edits to the parameter table update the CAD design.
    pub live_link: bool,
}

impl Default for DataWorkspaceState {
    fn default() -> Self {
        Self { grid: None, show_browser: true, live_link: true }
    }
}

impl DataWorkspaceState {
    /// GridCraft's contextual tabs for the current selection, by TANIT's names.
    pub(crate) fn contextual_tabs(&self) -> Vec<&'static str> {
        self.grid
            .as_ref()
            .map(|g| g.app.embed_tabs().into_iter().filter(|(_, contextual)| *contextual).filter_map(|(t, _)| tanit_tab(t)).collect())
            .unwrap_or_default()
    }
}

/// The DATA view below the ribbon: the model browser and GridCraft.
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    if app.docs.views.active().kind != ViewKind::Data {
        return;
    }
    let full = ui.max_rect();
    let cards = crate::toolbar::shell_cards(app, full);
    let top = cards.bottom.max(full.min.y);
    let bottom = if crate::status_bar::shown(app) {
        let zoom = ui.ctx().zoom_factor();
        let scale = zoom.min(0.75) / zoom;
        full.max.y - (crate::status_bar::height(app) * scale).min(full.height().max(0.0))
    } else {
        full.max.y
    };
    let rect = Rect::from_min_max(pos2(full.min.x, top), pos2(full.max.x, bottom));
    ui.allocate_rect(rect, Sense::hover());
    let grid_rect = browser_pane(app, ui, rect);
    with_grid(app, ui, |grid, ui| grid.app.embed_body(ui, grid_rect));
}

/// GridCraft's ribbon card for the selected DATA tab, in `rect` of TANIT's ribbon.
pub(crate) fn ribbon(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect) {
    let tab = app.ui.tab.clone();
    let mut switched = None;
    with_grid(app, ui, |grid, ui| {
        // A click on TANIT's tab row.
        if grid.tab != tab {
            if let Some(name) = grid_tab(&tab) {
                grid.app.set_ribbon_tab(name);
            }
            grid.tab = tab.clone();
        }
        grid.app.embed_ribbon(ui, rect);
        // GridCraft switches tabs itself: key tips, a new chart, Header & Footer.
        if let Some(now) = tanit_tab(grid.app.ribbon_tab())
            && now != grid.tab
        {
            grid.tab = now.to_owned();
            switched = Some(now);
        }
    });
    if let Some(tab) = switched {
        app.ui.tab = tab.to_owned();
        ui.ctx().request_repaint();
    }
}

/// Brings GridCraft up to date with TANIT's workbook, draws with `draw`, and hands back to TANIT
/// what GridCraft did.
fn with_grid(app: &mut SolveApp, ui: &mut egui::Ui, draw: impl FnOnce(&mut Grid, &mut egui::Ui)) {
    let mut state = app.data_workspace_state.take().unwrap_or_default();
    let mut grid = state.grid.take().unwrap_or_else(|| Box::new(Grid::new(ui.ctx())));
    sync_in(app, &mut grid);
    grid.app.set_host_buttons(cad_buttons(state.live_link));
    draw(&mut grid, ui);
    sync_out(app, &mut grid, state.live_link);
    let requests = grid.app.take_host_requests();
    let asks: Vec<Ask> = grid.asks.borrow_mut().drain(..).collect();
    let opened = grid.opened.clone();
    state.grid = Some(grid);
    app.data_workspace_state = Some(state);
    for request in requests {
        handle_request(app, ui.ctx(), request);
    }
    for ask in asks {
        answer(app, &opened, ask);
    }
}

fn cad_buttons(live: bool) -> Vec<HostButton> {
    let sync = "Write the CAD design's parameters into the parameter table";
    let link = "Edits to the parameter table update the CAD design";
    vec![
        HostButton { tab: "Home", id: SYNC_CAD, label: "Sync CAD\nParams", tip: sync, on: false },
        HostButton { tab: "Data", id: SYNC_CAD, label: "Sync CAD\nParameters", tip: sync, on: false },
        HostButton { tab: "Data", id: LIVE_LINK, label: "Live CAD\nLink", tip: link, on: live },
    ]
}

/// The workbook the DATA view shows: the active DATA document's, or the CAD design's.
fn current_book(app: &mut SolveApp) -> (BookKey, Arc<Workbook>, String) {
    if let Some(doc) = app.project.active_document_mut()
        && doc.environment == EnvironmentKind::Data
    {
        if doc.workbook().is_some_and(|wb| wb.sheets.is_empty())
            && let Some(wb) = doc.workbook_mut()
        {
            wb.sheets.push(Arc::new(Sheet::new("Sheet1")));
        }
        if let Some(wb) = doc.workbook() {
            return (BookKey::Document(doc.id.clone()), wb.clone(), doc.name.clone());
        }
    }
    if app.session.doc.spreadsheet.as_ref().is_none_or(|wb| wb.sheets.is_empty()) {
        let wb = Arc::make_mut(&mut app.session.doc).ensure_spreadsheet();
        if wb.sheets.is_empty() {
            wb.sheets.push(Arc::new(Sheet::new("Sheet1")));
        }
    }
    let wb = app.session.doc.spreadsheet.clone().unwrap_or_default();
    (BookKey::Design(app.session.document_id.clone()), wb, app.session.doc.name.clone())
}

fn sync_in(app: &mut SolveApp, grid: &mut Grid) {
    let (mut key, mut wb, mut title) = current_book(app);
    if !grid.books.has(&key) {
        auto_fill(app, &wb);
        (key, wb, title) = current_book(app);
    }
    grid.books.show(&mut grid.app, &key, &wb, &title);
    let project = &app.project;
    grid.books.retain(&mut grid.app, |k| match k {
        BookKey::Document(id) => project.document(id).is_some(),
        BookKey::Design(_) => true,
    });
}

fn sync_out(app: &mut SolveApp, grid: &mut Grid, live_link: bool) {
    let out = grid.books.collect(&mut grid.app);
    let mut refused = Vec::new();
    for edit in out.edits {
        if live_link {
            let params = name_table_edits(&edit.before, &edit.after, (PARAM_HEADERS[0], PARAM_HEADERS[1]));
            refused.extend(push_to_cad(app, &params));
        }
        store(app, &edit.key, edit.after);
    }
    // New, Open and Get Data make GridCraft workbooks: each becomes a DATA document.
    let mut front = None;
    for book in out.new_books {
        let taken = app.project.environment(EnvironmentKind::Data).is_some_and(|e| e.documents.iter().any(|d| d.name == book.title));
        let name = (!taken).then(|| book.title.clone());
        let doc = app.project.create_document(EnvironmentKind::Data, name, None);
        doc.data = EnvironmentDocumentData::Data { workbook: book.workbook.clone() };
        doc.modified = true;
        let id = doc.id.clone();
        if book.front {
            front = Some(id.clone());
        }
        grid.books.adopt(&book, BookKey::Document(id));
    }
    match (front, out.switched_to) {
        (Some(id), _) | (None, Some(BookKey::Document(id))) => {
            app.project.activate_document(&id);
        }
        (None, Some(BookKey::Design(id))) if id == app.session.document_id => {
            app.project.activate_document(&id);
        }
        _ => {}
    }
    if !refused.is_empty() {
        grid.app.host_message(format!("The CAD design did not take these edits:\n{}", refused.join("\n")));
    }
}

fn store(app: &mut SolveApp, key: &BookKey, wb: Arc<Workbook>) {
    match key {
        BookKey::Document(id) => {
            if let Some(doc) = app.project.document_mut(id) {
                doc.data = EnvironmentDocumentData::Data { workbook: wb };
                doc.modified = true;
            }
        }
        BookKey::Design(id) if *id == app.session.document_id => {
            Arc::make_mut(&mut app.session.doc).spreadsheet = Some(wb);
        }
        BookKey::Design(_) => {}
    }
}

/// Sets the edited parameters on the CAD design; returns what it refused, and why.
fn push_to_cad(app: &mut SolveApp, edits: &[TableEdit]) -> Vec<String> {
    if edits.is_empty() {
        return Vec::new();
    }
    let doc = Arc::make_mut(&mut app.session.doc);
    let refused = edits
        .iter()
        .filter_map(|e| doc.set_param(&e.name, &e.input, e.unit.as_deref(), e.comment.as_deref()).err().map(|why| format!("{}: {why}", e.name)))
        .collect();
    let rev = app.session.revision;
    app.session.invalidate_view(rev);
    refused
}

/// A workbook shown for the first time gets the CAD parameter table when it is empty, and a
/// table it already has is refreshed. Other content is left alone.
fn auto_fill(app: &mut SolveApp, wb: &Workbook) {
    let empty = wb.sheets.iter().all(|s| s.used_range().is_none());
    let has_table = wb.sheets.iter().any(|s| is_param_table(s));
    if empty || has_table {
        sync_cad_parameters_to_sheet(app);
    }
}

fn is_param_table(sheet: &Sheet) -> bool {
    is_name_table(sheet, (PARAM_HEADERS[0], PARAM_HEADERS[1]))
}

/// The sheet for the parameter table: the one that has it (the active one first), else the active
/// sheet when empty, else a new "Parameters" sheet.
fn param_sheet(wb: &mut Workbook) -> usize {
    let active = wb.active_sheet.get().min(wb.sheets.len().saturating_sub(1));
    if wb.sheets.get(active).is_some_and(|s| is_param_table(s)) {
        return active;
    }
    if let Some(i) = wb.sheets.iter().position(|s| is_param_table(s)) {
        return i;
    }
    if wb.sheets.get(active).is_some_and(|s| s.used_range().is_none()) {
        return active;
    }
    let mut name = "Parameters".to_owned();
    let mut n = 2;
    while wb.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(&name)) {
        name = format!("Parameters {n}");
        n += 1;
    }
    wb.sheets.push(Arc::new(Sheet::new(name)));
    let i = wb.sheets.len() - 1;
    wb.active_sheet.set(i);
    i
}

/// Writes the CAD document's parameters into rows 1..N of the parameter table.
pub(crate) fn sync_cad_parameters_to_sheet(app: &mut SolveApp) {
    let (values, _) = app.session.doc.param_values();
    let params = app.session.doc.params.clone();
    let active_is_data = app.project.active_document().is_some_and(|d| d.environment == EnvironmentKind::Data);
    let wb = match app.project.active_document_mut() {
        Some(doc) if active_is_data => {
            doc.modified = true;
            let Some(wb) = doc.workbook_mut() else { return };
            wb
        }
        _ => Arc::make_mut(&mut app.session.doc).ensure_spreadsheet(),
    };
    if wb.sheets.is_empty() {
        wb.sheets.push(Arc::new(Sheet::new("Sheet1")));
    }
    let i = param_sheet(wb);
    let Some(sheet) = wb.sheets.get_mut(i).map(Arc::make_mut) else { return };
    for (col, header) in (0..).zip(PARAM_HEADERS) {
        sheet.set_value(CellRef::new(0, col), Value::Text(header.into()));
    }
    for (row, param) in (1..).zip(&params) {
        sheet.set_value(CellRef::new(row, 0), Value::Text(param.name.clone().into()));
        sheet.set_value(CellRef::new(row, 1), Value::Text(param.expr.clone().into()));
        sheet.set_value(CellRef::new(row, 2), values.get(&param.name).map_or(Value::Empty, |v| Value::Number(v.v)));
        sheet.set_value(CellRef::new(row, 3), Value::Text(param.unit.clone().into()));
        sheet.set_value(CellRef::new(row, 4), Value::Text(param.comment.clone().into()));
    }
}

fn handle_request(app: &mut SolveApp, ctx: &egui::Context, request: HostRequest) {
    match request {
        HostRequest::Save => crate::toolbar::save(app),
        HostRequest::Theme(mode) => {
            if let Err(e) = app.run("ui.prefs", json!({"theme": mode})) {
                app.set_status(e, true);
            }
        }
        HostRequest::InterfaceScale(percent) => app.preferences.ui_scale = (percent as f32 / 100.0).clamp(0.5, 2.5),
        HostRequest::CheckForUpdates => crate::update::check_now(app, ctx),
        HostRequest::Button(SYNC_CAD) => {
            sync_cad_parameters_to_sheet(app);
            ctx.request_repaint();
        }
        HostRequest::Button(LIVE_LINK) => {
            let state = app.data_workspace_state.get_or_insert_with(Default::default);
            state.live_link = !state.live_link;
            ctx.request_repaint();
        }
        HostRequest::Button(_) => {}
    }
}

fn answer(app: &mut SolveApp, opened: &Inbox, ask: Ask) {
    match ask {
        Ask::Open => {
            let inbox = opened.clone();
            app.pick_open_for(&["xlsx", "xlsm", "csv", "tsv", "txt", "json"], move |app, path| read_into(app, path, &inbox));
        }
        Ask::Picture(inbox) => app.pick_open_for(&["png", "jpg", "jpeg"], move |app, path| read_into(app, path, &inbox)),
        Ask::Save { name, bytes } => {
            let ext = Path::new(&name).extension().and_then(|e| e.to_str()).unwrap_or("xlsx").to_owned();
            app.pick_save(&name, &[ext.as_str()], move |app, path| {
                if let Some(path) = path
                    && let Err(e) = std::fs::write(&path, &bytes)
                {
                    app.set_status(format!("Couldn't write {path}: {e}"), true);
                }
            });
        }
    }
}

fn read_into(app: &mut SolveApp, path: Option<String>, inbox: &Inbox) {
    let Some(path) = path else { return };
    match std::fs::read(&path) {
        Ok(bytes) => {
            let name = Path::new(&path).file_name().map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
            inbox.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((name, bytes));
        }
        Err(e) => app.set_status(format!("Couldn't read {path}: {e}"), true),
    }
}

fn services(ctx: &egui::Context, asks: &Rc<RefCell<Vec<Ask>>>, opened: &Inbox) -> Services {
    let mut s = Services::default();
    let a = asks.clone();
    s.open_async = Some(Box::new(move || a.borrow_mut().push(Ask::Open)));
    s.inbox = Some(opened.clone());
    let a = asks.clone();
    s.pick_picture_async = Some(Box::new(move |inbox| a.borrow_mut().push(Ask::Picture(inbox))));
    let a = asks.clone();
    s.download = Some(Box::new(move |name: &str, bytes: &[u8]| {
        a.borrow_mut().push(Ask::Save { name: name.to_owned(), bytes: bytes.to_vec() });
    }));
    let a = asks.clone();
    s.print = Some(Box::new(move |bytes: &[u8]| a.borrow_mut().push(Ask::Save { name: "Sheet.pdf".to_owned(), bytes: bytes.to_vec() })));
    let c = ctx.clone();
    s.open_url = Some(Box::new(move |url: &str| c.open_url(egui::OpenUrl::new_tab(url))));
    #[cfg(not(target_arch = "wasm32"))]
    clipboard(&mut s);
    s
}

#[cfg(not(target_arch = "wasm32"))]
fn clipboard(s: &mut Services) {
    s.paste_text = Some(Box::new(|| arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok()));
    s.paste_html = Some(Box::new(|| arboard::Clipboard::new().and_then(|mut c| c.get().html()).ok()));
    s.paste_image = Some(Box::new(|| {
        let img = arboard::Clipboard::new().and_then(|mut c| c.get_image()).ok()?;
        image::RgbaImage::from_raw(u32::try_from(img.width).ok()?, u32::try_from(img.height).ok()?, img.bytes.into_owned())
    }));
    // The clipboard stays open: on X11 the copy is served by the program that made it.
    let mut held: Option<arboard::Clipboard> = None;
    s.copy_html = Some(Box::new(move |html: &str, text: &str| {
        if held.is_none() {
            held = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        let clipboard = held.as_mut().ok_or_else(|| "No clipboard".to_owned())?;
        clipboard.set().html(html, Some(text)).map_err(|e| e.to_string())
    }));
}

/// The model browser down the left side, or a strip to bring it back. Returns the rest of `rect`.
fn browser_pane(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect) -> Rect {
    let open = app.data_workspace_state.as_ref().is_none_or(|s| s.show_browser);
    let tk = Tokens::get();
    let width = if open { 260.0_f32.min(rect.width() * 0.3) } else { 20.0 };
    let pane = Rect::from_min_size(rect.min, vec2(width, rect.height()));
    let mut side = ui.new_child(egui::UiBuilder::new().id_salt("data_browser").max_rect(pane));
    side.set_clip_rect(pane);
    side.painter().rect_filled(pane, 0.0, tk.panel);
    side.painter().line_segment([pane.right_top(), pane.right_bottom()], Stroke::new(1.0, tk.border));
    let (arrow, tip) = if open { ("◀", "Hide the model browser") } else { ("▶", "Show the model browser") };
    let button = Rect::from_min_size(pos2(pane.right() - 19.0, pane.top() + 2.0), vec2(18.0, 20.0));
    if side.put(button, egui::Button::new(arrow).frame(false)).backing_on_hover_text(tip).clicked() {
        app.data_workspace_state.get_or_insert_with(Default::default).show_browser = !open;
    }
    if open {
        let body = Rect::from_min_max(pos2(pane.left(), pane.top() + 24.0), pane.max);
        let mut body_ui = side.new_child(egui::UiBuilder::new().max_rect(body));
        egui::ScrollArea::vertical().id_salt("data_browser_scroll").show(&mut body_ui, |ui| {
            ui.add_space(4.0);
            crate::browser::panel_contents(app, ui);
        });
    }
    Rect::from_min_max(pos2(pane.right(), rect.top()), rect.max)
}
