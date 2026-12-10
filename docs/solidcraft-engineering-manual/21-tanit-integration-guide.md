# 21. TANIT Integration Architecture Guide

## 1. Executive Summary & Reuse Assessment

This guide evaluates how internal engineering subsystems of SolidCraft can be extracted, reused, or integrated into the **TANIT** software framework.

SolidCraft's strict layering ensures that core geometry, computational math, sketch solving, and parametric features have zero UI dependencies, making them directly reusable as independent Rust libraries inside TANIT.

---

## 2. Component Reusability Matrix for TANIT

| SolidCraft Subsystem | Target Crate / Path | Reusability Grade | Extraction Effort | Dependencies Needed | Notes for TANIT Integration |
|---|---|---|---|---|---|
| **B-Rep Geometry Kernel** | `solidcore`, `solidcraft-kernel-api` | **Directly Reusable** | **Very Low** | `solidcore-ops`, `solidcore-record`, `cad-values` | Pure Rust B-Rep CAD kernel. Zero UI dependencies. Can be embedded directly as TANIT's geometric modeling engine. |
| **2D Sketcher & Solver** | `solidcraft-sketch` | **Directly Reusable** | **Very Low** | `cad-values`, `spade`, `robust` | Full analytical 2D solver + Levenberg-Marquardt optimizer. Input: 2D constraints; Output: Solved points & profiles. |
| **Parametric DAG Evaluator**| `solidcraft-doc` | **Reusable** | **Low** | `solidcraft-kernel`, `solidcraft-sketch` | Manages feature history DAG, expression evaluation (`Expr`), and body ownership. |
| **Command & Session Engine**| `solidcraft-engine` | **Reusable** | **Low** | `solidcraft-doc`, `schemars`, `serde` | Unified command dispatch, transaction undo/redo history, and parameter validation. |
| **Offscreen PBR Renderer** | `solidcraft-render` | **Reusable** | **Low** | `wgpu`, `cad-mesh`, `image` | Headless PBR rendering, raytracing, and image accumulation. Can generate renders inside TANIT services. |
| **3D GPU Viewport Canvas** | `solidcraft-viewport-gpu` | **Adapter Needed** | **Medium** | `wgpu`, `solidcraft-viewport` | Viewport rendering pipeline. Can be integrated into TANIT's native rendering viewport canvas. |
| **egui Desktop UI Shell** | `solidcraft-ui-egui` | **App-Specific** | **High** | `egui`, `eframe`, `panel-layout` | Embedded egui application shell. Reusable if TANIT uses egui; otherwise TANIT should bind to `solidcraft-engine`. |

---

## 3. Recommended TANIT Integration Architecture

To integrate SolidCraft components into TANIT cleanly without incurring UI coupling:

```text
+--------------------------------------------------------------------+
|                           TANIT FRAMEWORK                          |
|                  (Application Logic / Custom UI)                   |
+--------------------------------------------------------------------+
                                   |
                                   v
+--------------------------------------------------------------------+
|               TANIT / SOLIDCRAFT ADAPTER LAYER                      |
|       (Binds TANIT data structures to solidcraft-engine)           |
+--------------------------------------------------------------------+
                                   |
         +-------------------------+-------------------------+
         |                                                   |
         v                                                   v
+------------------------------------+   +------------------------------------+
| SOLIDCRAFT MODELING CORE           |   | SOLIDCRAFT SKETCH SOLVER           |
| - `solidcraft-doc` (Document DAG)  |   | - `solidcraft-sketch`              |
| - `solidcraft-kernel` (B-Rep Engine)|  |   (LM Solver & Profile Search)     |
+------------------------------------+   +------------------------------------+
```

### Integration Steps:
1. **Add Path Dependencies to TANIT `Cargo.toml`:**
   ```toml
   [dependencies]
   solidcraft-kernel-api = { path = "path/to/solidcraft/crates/kernel-api" }
   solidcraft-kernel = { path = "path/to/solidcraft/crates/kernel" }
   solidcraft-sketch = { path = "path/to/solidcraft/crates/sketch" }
   solidcraft-doc = { path = "path/to/solidcraft/crates/doc" }
   solidcraft-engine = { path = "path/to/solidcraft/crates/engine" }
   ```
2. **Headless Execution:** Instantiate `Session` or `Document` directly in TANIT background tasks.
3. **Command Protocol:** Control CAD operations by sending structured JSON/command invocations to `Session::execute()`.
