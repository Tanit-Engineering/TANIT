# 09. egui User Interface Architecture

## 1. `SolveApp` & UI State Core

The primary user interface of SolidCraft is built on immediate-mode GUI framework `egui` (v0.37) and `eframe` (v0.37). The central application state structure is `SolveApp` defined in `crates/ui-egui/src/lib.rs`:

```rust
pub struct SolveApp {
    pub session: Session,
    pub preferences: Preferences,
    pub viewport: ViewportState,
    pub panel_layout: PanelLayout,
    pub active_tool: Option<ToolState>,
    pub dialogs: DialogRegistry,
    // ... theme, localization, notification state
}
```

---

## 2. Panel Layout & Docking Engine (`panel-layout`)

SolidCraft provides a customizable, multi-window panel layout system managed by `crates/panel-layout`:

```text
+--------------------------------------------------------------------+
|                         MAIN TITLE BAR / MENU                      |
+--------------------------------------------------------------------+
| TOOLBAR (Extrude, Revolve, Fillet, Hole, Sheet Metal, Sketch, CAM)|
+-------------------+--------------------------------+---------------+
| TIMELINE & BROWSER|                                | PROPERTIES    |
| - Feature DAG     |         3D VIEWPORT            | - Param Editor|
| - Body Tree       |      (wgpu Render Canvas)      | - Tool Dialog |
| - Occurrence Tree |                                | - Materials   |
+-------------------+--------------------------------+---------------+
|                         STATUS BAR / PROMPTS                       |
+--------------------------------------------------------------------+
```

- **Panel Docking:** Panels (Feature Timeline, Model Tree, Properties Inspector, Status Bar, Viewport Canvas) can be docked to any edge, collapsed, or detached into floating OS windows.
- **Persistence (`app.ron`):** Panel positions, floating window bounds, and visibility toggles are automatically serialized into `app.ron` in the user preferences folder.

---

## 3. Tool Dialogs & Property Inspectors

When a modeling tool (e.g., Extrude, Fillet, or Hole Wizard) is selected:
1. **Dialog Mounting:** `SolveApp` mounts the corresponding tool form dialog (e.g., `dialogs_hole.rs` or `dialogs_sheet.rs`).
2. **Live Preview Generation:** As the user adjusts parameters in the egui dialog, the form dispatches a preview command (`move_preview.rs`), evaluating a temporary feature result in `eval.rs`.
3. **Command Commit:** Clicking "OK" (or pressing Enter) dispatches the committed command to `solidcraft-engine`, appending the feature permanently to the document timeline and recording an undo transaction.

---

## 4. Theme & Styling System (`crates/theme`)

UI styling relies on design tokens managed by `solidcraft-theme` and `solidcraft-color`:

- **Theme Tokens:** Standardized spacing, border radii, header heights, and font hierarchies.
- **Palette Modes:** Built-in Dark Mode and Light Mode, with custom color overrides for selected faces, active gizmo handles, highlighted edges, and sketch constraint status.
- **Text Localization (`crates/ui-text`):** All user-facing UI text strings are resolved dynamically through `tr_by_id()` from localized JSON catalogs in `assets/locales/` (`en-GB.json`, etc.).
