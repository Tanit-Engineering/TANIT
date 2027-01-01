//! GridCraft inside another egui app.
//!
//! The host keeps its own window, theme and fonts and decides where GridCraft draws: the ribbon
//! card with [`SheetApp::embed_ribbon`] and everything below it with [`SheetApp::embed_body`]. The
//! host owns the workbooks; [`HostBooks`] keeps GridCraft's session in step with them.

use std::sync::Arc;

use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::model::{Sheet, Workbook};
use gridcraft_engine::{DocState, Session, Trust};
use serde_json::Value as Json;

use crate::{Services, SheetApp};

/// Something only the embedding app can do, queued by a GridCraft command or shortcut.
#[derive(Clone, Debug, PartialEq)]
pub enum HostRequest {
    /// Save (Ctrl+S): save the host's project.
    Save,
    /// The ribbon's Display theme list: "system", "light" or "dark".
    Theme(String),
    /// The ribbon's Interface size list, in percent.
    InterfaceScale(u32),
    CheckForUpdates,
    /// A [`HostButton`] was clicked; carries its id.
    Button(&'static str),
}

/// A button of the host's on a GridCraft ribbon tab, after the tab's own groups.
#[derive(Clone, Copy, Debug)]
pub struct HostButton {
    /// GridCraft's tab name, such as "Home" or "Data".
    pub tab: &'static str,
    pub id: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
    /// Drawn pressed, for a setting that is on.
    pub on: bool,
}

pub(crate) fn host_buttons(app: &mut SheetApp, ui: &mut egui::Ui, tab: &str) {
    let buttons: Vec<HostButton> = app.host_buttons.iter().filter(|b| b.tab == tab).copied().collect();
    if buttons.is_empty() {
        return;
    }
    crate::ribbon::controls::sep(ui);
    for b in buttons {
        let r = crate::widgets::big_button(ui, crate::icons::Icon::Calc, b.label, b.tip, false);
        if b.on {
            let accent = crate::theme::Tokens::get(ui.ctx()).accent;
            ui.painter().rect_stroke(r.rect, 5.0, egui::Stroke::new(2.0, accent), egui::StrokeKind::Inside);
        }
        if r.clicked() {
            app.host_requests.push(HostRequest::Button(b.id));
        }
    }
}

impl SheetApp {
    /// GridCraft for a host that embeds it: no title bar, File tab, window title, updates or
    /// agents, and no workbook until the host shows one.
    pub fn embedded(session: Session, services: Services) -> SheetApp {
        let mut app = SheetApp::new(session, services);
        while !app.session.documents().is_empty() {
            app.session.close_document(0);
        }
        app.embedded = true;
        app.chrome.title_bar = false;
        app.chrome.file_tab = false;
        crate::fonts::start_scan();
        app
    }

    pub fn take_host_requests(&mut self) -> Vec<HostRequest> {
        std::mem::take(&mut self.host_requests)
    }

    /// The commands a host owns. `None` lets GridCraft run the command.
    pub(crate) fn host_command(&mut self, id: &str, params: &Json) -> Option<Result<Json, String>> {
        let request = match id {
            "file.save" => HostRequest::Save,
            "view.theme" => {
                let mode = params.get("mode").and_then(Json::as_str).unwrap_or("system");
                self.ui.system_theme = mode == "system";
                HostRequest::Theme(mode.to_owned())
            }
            "view.interfaceScale" => {
                let percent = params.get("percent").and_then(Json::as_u64).unwrap_or(100).clamp(50, 300) as u16;
                self.ui.interface_scale = percent;
                HostRequest::InterfaceScale(u32::from(percent))
            }
            "app.checkForUpdates" => HostRequest::CheckForUpdates,
            // The window and its workbooks belong to the host.
            "app.quit" => return Some(Ok(Json::Null)),
            "file.close" => return Some(Err("Close this workbook from the project tree.".into())),
            _ => return None,
        };
        self.host_requests.push(request);
        Some(Ok(Json::Null))
    }

    pub fn set_host_buttons(&mut self, buttons: Vec<HostButton>) {
        self.host_buttons = buttons;
    }

    /// Shows the host's message in GridCraft's message box.
    pub fn host_message(&mut self, message: String) {
        self.alert(message);
    }

    /// The ribbon tabs in order, with the contextual ones (Table Design, Chart Design, Header &
    /// Footer) while their object is selected; the flag marks those.
    pub fn embed_tabs(&self) -> Vec<(&'static str, bool)> {
        let mut tabs: Vec<(&'static str, bool)> = crate::ribbon::TABS.iter().map(|t| (*t, false)).collect();
        tabs.extend(crate::ribbon::contextual_tabs(self).into_iter().map(|t| (t, true)));
        tabs
    }

    pub fn ribbon_tab(&self) -> &str {
        &self.ui.ribbon_tab
    }

    pub fn set_ribbon_tab(&mut self, tab: &str) {
        if self.ui.ribbon_tab != tab {
            self.ui.ribbon_tab = tab.to_owned();
        }
        self.ui.ribbon_collapsed = false;
    }

    /// The name of the open GridCraft dialog.
    pub fn embed_dialog(&self) -> Option<&str> {
        self.dialog.as_ref().map(|d| d.name())
    }

    /// A tab's label in the interface language.
    pub fn tab_label(&self, tab: &str) -> String {
        self.ui.language.tr_tab(tab).to_string()
    }

    /// The ribbon card of the current tab, filling `rect`.
    pub fn embed_ribbon(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        if !self.embed_begin(ui.ctx()) {
            return;
        }
        let tab = self.ui.ribbon_tab.as_str();
        if crate::ribbon::CONTEXTUAL_TABS.contains(&tab) && !crate::ribbon::contextual_tabs(self).contains(&tab) {
            self.ui.ribbon_tab = "Home".to_owned();
        }
        self.with_style(ui, rect, "gridcraft_ribbon", |app, ui| crate::ribbon::draw_card(app, ui, rect));
    }

    /// Everything below the ribbon (notice bar, formula bar, status bar, sheet tabs, panes and
    /// grid) in `rect`, then the dialogs, messages and toasts.
    pub fn embed_body(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let ctx = ui.ctx().clone();
        if !self.embed_begin(&ctx) {
            return;
        }
        self.with_style(ui, rect, "gridcraft_body", |app, ui| {
            let t = crate::theme::Tokens::get(ui.ctx());
            crate::widgets::notice_bar(app, ui);
            if app.session.prefs.formula_bar || app.editor.as_ref().is_some_and(|e| e.python) {
                crate::formula_bar::show(app, ui);
            }
            if app.ui.status_bar {
                crate::tabs::status_bar(app, ui);
            }
            crate::tabs::sheet_tabs(app, ui);
            crate::pivot_pane::show(app, ui);
            crate::panes::show(app, ui);
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.grid_bg)).show(ui, |ui| crate::grid::show(app, ui));
            let ctx = ui.ctx().clone();
            let had_message = app.message.is_some();
            if had_message {
                crate::widgets::message_box(app, &ctx);
            }
            crate::dialogs::show(app, &ctx);
            crate::macro_ui::forget_closed_editor(app);
            crate::macro_ui::question_box(app, &ctx);
            if !had_message {
                crate::widgets::message_box(app, &ctx);
            }
            crate::widgets::toast(app, &ctx);
        });
        // GridCraft's window commands (full screen, close, …) are not the host window's.
        self.viewport_commands.clear();
    }

    /// What GridCraft's own `logic` and the top of `ui` do each frame, run once per pass before the
    /// first embedded draw. `false` while GridCraft's fonts are still loading.
    fn embed_begin(&mut self, ctx: &egui::Context) -> bool {
        let pass = ctx.cumulative_pass_nr();
        if self.embed_pass == Some(pass) {
            return self.fonts_ready;
        }
        self.embed_pass = Some(pass);
        self.ensure_text_width(ctx);
        self.ui.keytip_invoke = None;
        let open: Vec<u64> = self.session.documents().iter().map(|d| d.uid).collect();
        crate::floating_pictures::forget_closed(ctx, &open);
        self.chart_cache.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner).retain_docs(open.iter().copied());
        if !self.embed_fonts(ctx) {
            return false;
        }
        let dark = ctx.global_style().visuals.dark_mode;
        self.ui.dark = dark;
        self.effective_dark = dark;
        self.poll_printing(ctx);
        self.poll_async_opens();
        self.follow_active_window();
        self.ui.keytip_invoke = self.ui.keytip_invoke_next.take();
        crate::text_box::before_ui(self, ctx);
        if self.draft_elsewhere() {
            self.commit_edit(0, 0, false, false);
        }
        crate::i18n::set_current(ctx, self.ui.language);
        self.backstage = None;
        self.ribbon_keys(ctx);
        true
    }

    /// Loads GridCraft's fonts into the host's, again when the host replaces its fonts, the
    /// workbook uses another installed font or the language needs another face order.
    fn embed_fonts(&mut self, ctx: &egui::Context) -> bool {
        let loaded = ctx.fonts(|f| f.definitions().font_data.keys().any(|k| k.starts_with("gridcraft/")));
        let mut used = self.fonts_bound.clone();
        if crate::fonts::scan_done() {
            let key = self.fonts_key();
            if key != self.fonts_seen {
                self.fonts_seen = key;
                used = self.used_fonts();
            }
        }
        let han = Some(crate::theme::HanOrder::of(self.ui.language));
        if !loaded || used != self.fonts_bound || self.fonts_han != han {
            crate::framework::load_fonts(ctx, crate::theme::font_definitions_with(self.ui.language, &used));
            self.fonts_bound = used;
            self.fonts_han = han;
            self.chart_cache.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
            self.fonts_ready = false;
            ctx.request_repaint();
            return false;
        }
        self.fonts_ready = true;
        self.fonts_set = true;
        self.fonts_rebind = false;
        true
    }

    /// Runs `draw` in `rect` with GridCraft's spacing, text styles and colours as the global style,
    /// so its menus, popups and dialogs get them too; the host's style comes back afterwards.
    fn with_style(&mut self, ui: &mut egui::Ui, rect: egui::Rect, salt: &str, draw: impl FnOnce(&mut SheetApp, &mut egui::Ui)) {
        let ctx = ui.ctx().clone();
        let host = ctx.global_style();
        let mut style = (*host).clone();
        style.visuals = crate::theme::visuals(host.visuals.dark_mode);
        crate::theme::tune_style(&mut style);
        let style = Arc::new(style);
        ctx.set_global_style(style.clone());
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(salt).max_rect(rect));
        child.set_style(style);
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        draw(self, &mut child);
        ctx.set_global_style(host);
    }
}

/// The host's workbooks mirrored in GridCraft's session, one GridCraft workbook per host key. The
/// host calls [`HostBooks::show`] before drawing and [`HostBooks::collect`] after.
pub struct HostBooks<K> {
    books: Vec<Book<K>>,
    /// The host key last brought to the front.
    current: Option<K>,
}

struct Book<K> {
    key: K,
    uid: u64,
    /// The host's copy, as last seen.
    host: Arc<Workbook>,
    /// GridCraft's copy, as last reported to the host.
    ours: Arc<Workbook>,
}

/// An edit made in GridCraft to a host workbook.
pub struct BookEdit<K> {
    pub key: K,
    pub before: Arc<Workbook>,
    pub after: Arc<Workbook>,
}

/// A workbook GridCraft created or opened (New, Open, Get Data) that the host doesn't have yet.
pub struct NewBook {
    uid: u64,
    /// GridCraft shows this one.
    pub front: bool,
    pub title: String,
    pub workbook: Arc<Workbook>,
}

/// What GridCraft did in a frame.
pub struct Collected<K> {
    pub edits: Vec<BookEdit<K>>,
    pub new_books: Vec<NewBook>,
    /// The host workbook now in front, when GridCraft switched to another one.
    pub switched_to: Option<K>,
}

impl<K> Default for HostBooks<K> {
    fn default() -> Self {
        Self { books: Vec::new(), current: None }
    }
}

impl<K: Clone + PartialEq> HostBooks<K> {
    /// Shows the host's workbook `key` in GridCraft: opens it the first time, reloads it when the
    /// host changed it (which clears its undo history, as Undo would bring back the old copy), and
    /// brings it to the front when the host switched to it.
    pub fn show(&mut self, app: &mut SheetApp, key: &K, wb: &Arc<Workbook>, title: &str) {
        let found = self.books.iter().position(|b| b.key == *key && app.session.document_index(b.uid).is_some());
        let uid = match found {
            Some(i) => {
                self.reload(app, i, wb);
                self.books[i].uid
            }
            None => {
                self.books.retain(|b| b.key != *key);
                // The host's files are files: active content asks before it runs.
                let doc = DocState::from_saved((**wb).clone(), None, title.to_owned(), Trust::FromFile);
                let (uid, ours) = (doc.uid, doc.wb.clone());
                app.session.add_document(doc);
                self.books.push(Book { key: key.clone(), uid, host: wb.clone(), ours });
                self.current = None;
                uid
            }
        };
        if self.current.as_ref() != Some(key) {
            if let Some(i) = app.session.document_index(uid) {
                app.session.set_active(i);
            }
            self.current = Some(key.clone());
        }
    }

    fn reload(&mut self, app: &mut SheetApp, i: usize, wb: &Arc<Workbook>) {
        let Some(book) = self.books.get_mut(i) else { return };
        if Arc::ptr_eq(&book.host, wb) {
            return;
        }
        // The host may copy an unchanged workbook; only a real change reloads.
        if **wb != *book.host
            && let Some(d) = app.session.document_mut(book.uid)
        {
            // Recalculated, so formulas follow the host's change. `ours` stays the host's copy,
            // so `collect` reports what the recalculation changed.
            let mut fresh = (**wb).clone();
            d.calc.recalc_all(&mut fresh);
            d.wb = Arc::new(fresh);
            d.undo.clear();
            d.redo.clear();
            d.saved = d.wb.clone();
            d.revision += 1;
            book.ours = wb.clone();
        }
        book.host = wb.clone();
    }

    /// The edits, new workbooks and window switches since the last call.
    pub fn collect(&mut self, app: &mut SheetApp) -> Collected<K> {
        let mut out = Collected { edits: Vec::new(), new_books: Vec::new(), switched_to: None };
        for book in &mut self.books {
            let Some(d) = app.session.document_mut(book.uid) else { continue };
            if !Arc::ptr_eq(&d.wb, &book.ours) {
                if *d.wb != *book.ours {
                    out.edits.push(BookEdit { key: book.key.clone(), before: book.ours.clone(), after: d.wb.clone() });
                    book.host = d.wb.clone();
                }
                // The host saves its workbooks; GridCraft never asks to.
                d.saved = d.wb.clone();
                book.ours = d.wb.clone();
            }
        }
        self.books.retain(|b| app.session.document_index(b.uid).is_some());
        let front = app.session.active().map(|d| d.uid);
        for d in app.session.documents() {
            if !self.books.iter().any(|b| b.uid == d.uid) {
                out.new_books.push(NewBook { uid: d.uid, front: front == Some(d.uid), title: d.title.clone(), workbook: d.wb.clone() });
            }
        }
        if let Some(book) = self.books.iter().find(|b| Some(b.uid) == front)
            && self.current.as_ref() != Some(&book.key)
        {
            self.current = Some(book.key.clone());
            out.switched_to = Some(book.key.clone());
        }
        out
    }

    /// Ties a [`NewBook`] to the host's `key`, once the host has stored it.
    pub fn adopt(&mut self, book: &NewBook, key: K) {
        self.books.push(Book { key, uid: book.uid, host: book.workbook.clone(), ours: book.workbook.clone() });
    }

    pub fn has(&self, key: &K) -> bool {
        self.books.iter().any(|b| b.key == *key)
    }

    /// Closes GridCraft's copies of the workbooks the host no longer has.
    pub fn retain(&mut self, app: &mut SheetApp, keep: impl Fn(&K) -> bool) {
        let mut i = 0;
        while i < self.books.len() {
            if self.books.get(i).is_some_and(|b| keep(&b.key)) {
                i += 1;
                continue;
            }
            let book = self.books.remove(i);
            if let Some(d) = app.session.document_index(book.uid) {
                app.session.close_document(d);
            }
            if self.current.as_ref() == Some(&book.key) {
                self.current = None;
            }
        }
    }
}

/// A row of a name table (names in column A) whose expression (column B) or value (column C) was
/// edited, on a sheet headed by `headers` in A1 and B1.
#[derive(Clone, Debug, PartialEq)]
pub struct TableEdit {
    pub name: String,
    /// What was typed into the edited cell; a formula's result for a formula cell.
    pub input: String,
    /// Column D, when it holds text.
    pub unit: Option<String>,
    /// Column E, when it holds text.
    pub comment: Option<String>,
}

pub fn is_name_table(sheet: &Sheet, headers: (&str, &str)) -> bool {
    text_at(sheet, 0, 0).as_deref() == Some(headers.0) && text_at(sheet, 0, 1).as_deref() == Some(headers.1)
}

/// The edits `after` makes to the name tables of `before`. A row is matched by its name, so
/// sorting the table or inserting rows is not an edit; renaming a row without touching B or C is
/// not one either.
pub fn name_table_edits(before: &Workbook, after: &Workbook, headers: (&str, &str)) -> Vec<TableEdit> {
    let mut edits = Vec::new();
    for sheet in after.sheets.iter().filter(|s| is_name_table(s, headers)) {
        let old = before.sheets.iter().find(|s| s.name == sheet.name);
        if old.is_some_and(|o| Arc::ptr_eq(o, sheet)) {
            continue;
        }
        let mut by_name = std::collections::HashMap::new();
        if let Some(old) = old {
            for row in 1..=last_row(old) {
                if let Some(name) = text_at(old, row, 0) {
                    by_name.entry(name).or_insert_with(|| [typed(old, row, 1), typed(old, row, 2)]);
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        for row in 1..=last_row(sheet) {
            let Some(name) = text_at(sheet, row, 0).filter(|n| !n.trim().is_empty()) else { continue };
            if !seen.insert(name.clone()) {
                continue;
            }
            let now = [typed(sheet, row, 1), typed(sheet, row, 2)];
            let was = by_name.get(&name).cloned().unwrap_or_else(|| old.map_or_else(Default::default, |o| [typed(o, row, 1), typed(o, row, 2)]));
            let Some(col) = (0..2).find(|&i| now[i] != was[i] && !now[i].is_empty()) else { continue };
            edits.push(TableEdit {
                name,
                input: now[col].clone(),
                unit: text_at(sheet, row, 3),
                comment: text_at(sheet, row, 4),
            });
        }
    }
    edits
}

fn last_row(sheet: &Sheet) -> u32 {
    sheet.used_range().map_or(0, |r| r.end.row)
}

fn text_at(sheet: &Sheet, row: u32, col: u32) -> Option<String> {
    match sheet.value(CellRef::new(row, col)) {
        Value::Text(t) => Some(t.to_string()),
        _ => None,
    }
}

/// A cell as typed, or the result of its formula.
fn typed(sheet: &Sheet, row: u32, col: u32) -> String {
    let at = CellRef::new(row, col);
    let input = sheet.input_text(at);
    if !input.starts_with('=') {
        return input;
    }
    match sheet.value(at) {
        Value::Number(n) => n.to_string(),
        Value::Text(t) => t.to_string(),
        _ => String::new(),
    }
}
