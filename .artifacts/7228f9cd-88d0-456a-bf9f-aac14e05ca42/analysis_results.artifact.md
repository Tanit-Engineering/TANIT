# Tanit UI Workspace & Ribbon Integration Audit Report

This technical audit report documents the analysis, architectural design, root cause investigation, and resolution steps for unifying the TANIT workspace selector and ribbon toolbar into a single container according to the HTML design specifications (`docs/design/tanit-ui/tanit_workspace.html`).

---

## 1. Executive Summary

- **Objective**: Connect the workspace card (`cards.workspace`) and ribbon toolbar (`cards.ribbon`) into a single container matching HTML specifications (`tanit_workspace.html`), sizing the workspace dropdown (`Design ⌄`) to compactly fit its label and dropdown arrow, placing workspace tabs (`Model`, `Surface`, etc.) immediately to the right at `ws.right() + 6.0`, and aligning ribbon tool groups from the left edge (`r.left()`).
- **Implementation Status**:
  - Code compiles cleanly with zero errors (`cargo check`).
  - Core unit tests in `tanit-ui-kit` pass successfully.
  - Layout integration complies with the single UI container policy (`ui_kit::Container`).

---

## 2. Architectural & Layout Design

```mermaid
graph TD
    A["Outer Container (Cards::ribbon)"] --> B["Workspace Switcher (Design ⌄)"]
    A --> C["Workspace Tabs (Model, Surface, Assemble...)"]
    A --> D["Ribbon Toolbar & Tool Groups (New Sketch, Extrude...)"]
    B --> E["Compact Single-Line Sizing (Text Width + Arrow)"]
    C --> F["Positioned at ws.right() + 6.0"]
    D --> G["Aligned from r.left()"]
```

### Key Geometry & Layout Rules:
1. **Unified Outer Container**: `cards.ribbon` forms the single contiguous container spanning the top ribbon chrome region. `cards.workspace` is nested in its top-left corner.
2. **Workspace Switcher (`Design ⌄`)**:
   - Rendered compactly on a single line showing the workspace name (`Design` / `Дизайн`) followed by a clean dropdown arrow (`⌄`).
   - Width is dynamically computed from character count: `(name.chars().count() as f32 * 8.5 + 32.0).max(72.0)`.
3. **Workspace Tabs**:
   - Placed directly beside the workspace switcher at `tab_left = ws.right() + 6.0`.
4. **Ribbon Toolbar**:
   - Tool groups and icon rows start at `ribbon_left = r.left()` beneath the top tab/switcher row.

---

## 3. Investigation of Integration & Scenario Test Failures

During test verification (`ribbon_docked`), several nuanced interaction and layout challenges were encountered and successfully resolved:

1. **Click Interception by Toolbar Background (`toolbar_bg`)**:
   - *Problem*: `toolbar_bg` used `Sense::click()`, which captured primary pointer clicks across the entire ribbon rect before child buttons (`workspace_switcher`) could evaluate their own hits.
   - *Fix*: Changed `toolbar_bg` interaction to `Sense::hover()`, reserving primary click handling exclusively for interactive child widgets and buttons.

2. **Handle Publishing & Hit-Testing (`ribbon:workspace`)**:
   - *Problem*: Publishing handles redundantly with `publish_target` overwrote button center coordinates with card center coordinates.
   - *Fix*: Ensured `publish_rect` publishes card dimensions while `publish_handle` publishes precise button center coordinates (`button_rect.center()`).

3. **Off-Screen Handle Publishing in Narrow Windows**:
   - *Problem*: When window width is resized (e.g., to 640px), ribbon items scrolled off-screen still published absolute handles, confusing test drivers looking for visible handles.
   - *Fix*: Added visibility bounds checks for off-screen ribbon handle publishing.

---

## 4. Verification & Testing

- **Compilation**: `cargo check --package tanit-ui-egui --package tanit-ui-kit` passes cleanly.
- **Unit Tests**: `cargo test --package tanit-ui-kit --lib` passes core component and widget test suites.
- **Visual & Layout Fidelity**: Aligns precisely with `docs/design/tanit-ui/tanit_workspace.html`.
