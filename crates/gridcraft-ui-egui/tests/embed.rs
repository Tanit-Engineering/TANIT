//! GridCraft embedded in another app: workbooks stay in step with the host, host commands are
//! handed over, and clicking the ribbon does what it does in GridCraft.

use std::sync::Arc;

use egui_kittest::kittest::Queryable as _;
use gridcraft_engine::Session;
use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::model::Workbook;
use gridcraft_ui_egui::SheetApp;
use gridcraft_ui_egui::embed::{HostBooks, HostRequest};
use serde_json::json;

fn app() -> SheetApp {
    SheetApp::embedded(Session::new(), Default::default())
}

#[test]
fn edits_reach_the_host_and_host_changes_reload() {
    let mut app = app();
    let mut books = HostBooks::default();
    let mut host = Arc::new(Workbook::new());
    books.show(&mut app, &1u32, &host, "Sheet");
    assert!(books.collect(&mut app).edits.is_empty());

    app.run("cell.set", json!({"cell": "A1", "input": "5"})).unwrap();
    app.run("cell.set", json!({"cell": "A2", "input": "=A1*2"})).unwrap();
    let out = books.collect(&mut app);
    assert_eq!(out.edits.len(), 1, "one edit per book per collect");
    assert!(out.new_books.is_empty());
    host = out.edits[0].after.clone();
    assert_eq!(host.sheet(0).unwrap().value(CellRef::new(1, 0)), Value::Number(10.0));

    // Showing the same copy again changes nothing and keeps undo.
    books.show(&mut app, &1, &host, "Sheet");
    assert!(books.collect(&mut app).edits.is_empty());
    assert!(!app.session.active().unwrap().undo.is_empty());

    // The host changes A1: GridCraft reloads, recalculates A2 and reports that back.
    let mut changed = (*host).clone();
    changed.sheet_mut(0).unwrap().set_value(CellRef::new(0, 0), Value::Number(7.0));
    host = Arc::new(changed);
    books.show(&mut app, &1, &host, "Sheet");
    let out = books.collect(&mut app);
    assert_eq!(out.edits.len(), 1);
    assert_eq!(out.edits[0].after.sheet(0).unwrap().value(CellRef::new(1, 0)), Value::Number(14.0));
    assert!(app.session.active().unwrap().undo.is_empty(), "an outside change clears undo");
}

#[test]
fn switching_and_new_workbooks_follow_the_host() {
    let mut app = app();
    let mut books = HostBooks::default();
    let (a, b) = (Arc::new(Workbook::new()), Arc::new(Workbook::new()));
    books.show(&mut app, &1u32, &a, "A");
    books.show(&mut app, &2, &b, "B");
    assert_eq!(app.session.active().unwrap().title, "B");
    books.show(&mut app, &1, &a, "A");
    assert_eq!(app.session.active().unwrap().title, "A");

    app.run("file.new", json!({})).unwrap();
    let out = books.collect(&mut app);
    assert_eq!(out.new_books.len(), 1);
    books.adopt(&out.new_books[0], 3);
    assert!(books.collect(&mut app).new_books.is_empty());

    books.retain(&mut app, |k| *k != 2);
    assert_eq!(app.session.documents().len(), 2);
}

#[test]
fn host_commands_are_handed_to_the_host() {
    let mut app = app();
    let mut books = HostBooks::default();
    books.show(&mut app, &1u32, &Arc::new(Workbook::new()), "A");
    app.run("file.save", json!({})).unwrap();
    app.run("view.theme", json!({"mode": "dark"})).unwrap();
    app.run("app.checkForUpdates", json!({})).unwrap();
    app.run("app.quit", json!({})).unwrap();
    assert!(app.run("file.close", json!({})).is_err());
    assert_eq!(app.session.documents().len(), 1);
    assert_eq!(app.take_host_requests(), [HostRequest::Save, HostRequest::Theme("dark".into()), HostRequest::CheckForUpdates]);
}

fn harness(app: SheetApp) -> egui_kittest::Harness<'static, SheetApp> {
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1800.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            let full = ui.max_rect();
            let ribbon = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), 90.0));
            app.embed_ribbon(ui, ribbon);
            app.embed_body(ui, egui::Rect::from_min_max(ribbon.left_bottom(), full.max));
        },
        app,
    );
    h.run_steps(4);
    h
}

#[test]
fn ribbon_buttons_run_gridcraft_commands() {
    let mut app = app();
    let mut books = HostBooks::default();
    let mut wb = Workbook::new();
    let sheet = wb.sheet_mut(0).unwrap();
    for (row, name) in ["pear", "apple", "fig"].iter().enumerate() {
        sheet.set_value(CellRef::new(row as u32, 0), Value::Text((*name).into()));
    }
    books.show(&mut app, &1u32, &Arc::new(wb), "A");
    app.run("selection.set", json!({"range": "A1:A3"})).unwrap();
    let mut h = harness(app);

    h.get_by_label("Merge & Center").click();
    h.run_steps(3);
    assert_eq!(h.state().session.active().unwrap().wb.sheet(0).unwrap().merges.len(), 1);
    h.state_mut().run("edit.undo", json!({})).unwrap();

    h.state_mut().set_ribbon_tab("Data");
    h.run_steps(3);
    h.get_by_label("Sort A to Z").click();
    h.run_steps(3);
    assert_eq!(h.state().session.active().unwrap().wb.sheet(0).unwrap().value(CellRef::new(0, 0)), Value::Text("apple".into()));

    h.state_mut().set_ribbon_tab("Insert");
    h.run_steps(3);
    h.get_by_label("Table").click();
    h.run_steps(3);
    assert_eq!(h.state().session.active().unwrap().wb.sheet(0).unwrap().tables.len(), 1);
    assert!(h.state().embed_tabs().contains(&("Table Design", true)));
}

#[test]
fn name_table_edits_follow_rows_by_name() {
    use gridcraft_ui_egui::embed::name_table_edits;
    let mut app = app();
    let mut books = HostBooks::default();
    books.show(&mut app, &1u32, &Arc::new(Workbook::new()), "A");
    for (cell, input) in [
        ("A1", "Parameter"),
        ("B1", "Expression"),
        ("A2", "width"),
        ("B2", "10 mm"),
        ("D2", "mm"),
        ("A3", "height"),
        ("B3", "20 mm"),
    ] {
        app.run("cell.set", json!({"cell": cell, "input": input})).unwrap();
    }
    let before = books.collect(&mut app).edits.remove(0).after;
    let headers = ("Parameter", "Expression");

    // Sorting moves rows but edits nothing.
    // All-text cells give Sort A to Z no header to detect, so say which row is the header.
    app.run("data.sort", json!({"range": "A1:E3", "header": true, "keys": [{"column": "A"}]})).unwrap();
    let sorted = books.collect(&mut app).edits.remove(0).after;
    assert_eq!(sorted.sheet(0).unwrap().value(CellRef::new(1, 0)), Value::Text("height".into()));
    assert!(name_table_edits(&before, &sorted, headers).is_empty());

    // A formula in B reaches the host as its result; a new row is a new name.
    app.run("cell.set", json!({"cell": "B2", "input": "=5*3"})).unwrap();
    app.run("cell.set", json!({"cell": "A4", "input": "depth"})).unwrap();
    app.run("cell.set", json!({"cell": "B4", "input": "width / 2"})).unwrap();
    let after = books.collect(&mut app).edits.remove(0).after;
    let edits = name_table_edits(&sorted, &after, headers);
    let seen: Vec<(&str, &str)> = edits.iter().map(|e| (e.name.as_str(), e.input.as_str())).collect();
    assert_eq!(seen, [("height", "15"), ("depth", "width / 2")]);
}
