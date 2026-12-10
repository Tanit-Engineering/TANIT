# 02. Workspace and Crates Breakdown

## 1. Workspace Configuration

SolidCraft is organized as a Cargo workspace using Cargo edition 2024 (MSRV 1.95) and resolver 3:

```toml
[workspace]
resolver = "3"
members = ["crates/*", "crates/kernel/services", "apps/*", "xtask"]
exclude = ["solidcore", "vendor"]
```

Vendored components (`solidcore` kernel and `vendor/` UI crates) are excluded from direct linting of the outer workspace to isolate upstream/kernel-specific rules while maintaining build coupling via explicit path dependencies.

---

## 2. Core Workspace Crates Inventory

### 2.1 Core Application & Framework Crates

| Crate Name | Path | Description & Primary Responsibilities |
|---|---|---|
| `solidcraft-engine` | `crates/engine` | Command execution engine, session management, action dispatching, plugin host integration. |
| `solidcraft-engine-app` | `crates/engine-app` | Application-level session state controller, document lifecycle coordination. |
| `solidcraft-engine-cam` | `crates/engine-cam` | CAM toolpath generation and G-code execution controller. |
| `solidcraft-doc` | `crates/doc` | Core parametric CAD document model (`Document`), feature timeline, evaluation DAG, body ownership, parameters (`Expr`), and assembly tree. |
| `solidcraft-sketch` | `crates/sketch` | 2D sketch representation (`Sketch`), geometric/dimensional constraints, Levenberg-Marquardt solver, profile extraction (`profiles.rs`). |
| `solidcraft-format` | `crates/format` | Versioned design container format definitions (`.sc`), migration registry, format tag verification. |
| `solidcraft-io` | `crates/io` | Importers and exporters for 3MF, STEP, STL, OBJ, DXF, and glTF file formats. |

### 2.2 Kernel & Geometry Router Crates

| Crate Name | Path | Description & Primary Responsibilities |
|---|---|---|
| `solidcraft-kernel-api` | `crates/kernel-api` | Trait definition of the kernel contract (`Backend`), operation kinds (`OpKind`), and typed kernel errors (`KernelError`, `BackendError`). |
| `solidcraft-kernel` | `crates/kernel` | Central B-Rep kernel router. Routes `OpKind` calls to solidcore or fallback backends based on compile features. |
| `solidcraft-kernel-solidcore` | `crates/kernel-solidcore` | Adapter implementing `Backend` for the vendored `solidcore` geometry kernel. |
| `solidcraft-kernel-probe` | `crates/kernel-probe` | Mock/test kernel adapter used to verify seam boundary integrity without full geometry computation. |
| `solidcraft-math` | `crates/math` | Matrix math, linear solvers, interval arithmetic, and numerical stability algorithms. |
| `solidcraft-geom` | `crates/geom` | Geometric primitives, bounding boxes, transformation frames, and robust geometric predicates. |
| `solidcraft-smlib` | `crates/smlib` | High-level surface & curve evaluation routines adapting the SMLib core math. |

### 2.3 User Interface & Viewport Crates

| Crate Name | Path | Description & Primary Responsibilities |
|---|---|---|
| `solidcraft-ui-egui` | `crates/ui-egui` | Primary immediate-mode GUI crate. Implements `SolveApp`, tool panels, property inspectors, and dialogs. |
| `solidcraft-ui-kit` | `crates/ui-kit` | Standardized egui widget library (buttons, inputs, sliders, theme-consistent controls). |
| `solidcraft-ui-intent` | `crates/ui-intent` | Translates raw UI user interactions (drag, click, key combinations) into high-level modeling intents. |
| `solidcraft-ui-registry` | `crates/ui-registry` | Central registry for dynamically discovering UI dialogs and tool panels. |
| `solidcraft-ui-text` | `crates/ui-text` | Localized text lookup and translation manager (`assets/locales/`). |
| `solidcraft-ui-text-macros` | `crates/ui-text-macros` | Procedural macros for compile-time validation of localized text strings. |
| `solidcraft-panel-layout` | `crates/panel-layout` | Window docking, floating panel management, and layout persistence. |
| `solidcraft-viewport` | `crates/viewport` | 3D camera controller, projection matrices, object selection, picking, and gizmo state. |
| `solidcraft-viewport-egui` | `crates/viewport-egui` | egui canvas integration wrapper for embedding 3D viewport rendering. |
| `solidcraft-viewport-gpu` | `crates/viewport-gpu` | wgpu pipeline manager for rendering 3D scenes inside the viewport canvas. |
| `solidcraft-window-gpu` | `crates/window-gpu` | Platform-native window surface management for GPU acceleration. |

### 2.4 Graphics & Rendering Crates

| Crate Name | Path | Description & Primary Responsibilities |
|---|---|---|
| `solidcraft-render` | `crates/render` | Physically-Based Rendering (PBR) engine, offscreen film accumulation, raytracing, and studio lighting. |
| `solidcraft-gpu` | `crates/gpu` | Low-level GPU memory buffer management, compute pipeline initialization, and shader loading. |
| `solidcraft-look` | `crates/look` | Visual appearance definitions, display modes (shaded, wireframe, hidden lines), and environment presets. |
| `solidcraft-theme` | `crates/theme` | Design tokens, color palettes, dark/light theme definitions, and UI style attributes. |
| `solidcraft-views` | `crates/views` | Named views, section views, camera position presets, and view cube orientation math. |

### 2.5 Specialized Domain Feature Crates (14 Crates)

Each specialized CAD domain is encapsulated in a dedicated crate:

1. `solidcraft-feature-sheet-metal`: Sheet metal flange creation, bend deduction, unbending, and flat pattern generation.
2. `solidcraft-feature-drawing`: 2D technical drawing views, projection, dimension paper annotations, and title block text.
3. `solidcraft-feature-holes`: Hole wizard logic, counterbore/countersink geometry, screw thread series selection.
4. `solidcraft-feature-frames`: Structural frame cross-sections, member placement, corner copes, and end plates.
5. `solidcraft-feature-route`: Piping, tubing, and electrical cable routing along 3D spatial paths.
6. `solidcraft-feature-cell-grid`: 2D/3D lattice, cell grid pattern generation, and infill structures.
7. `solidcraft-feature-mesh-fit`: Reverse engineering mesh fitting, surface reconstruction, and STL-to-BREP conversion.
8. `solidcraft-feature-fabrication`: Laser/waterjet cutting nesting, DXF layout export, and fabrication preparation.
9. `solidcraft-feature-shaft-spline`: Shaft generator, keyway slots, and involute gear/spline profiles.
10. `solidcraft-feature-weld`: Weldment bead evaluation, fillet welds, groove welds, and welding symbol annotations.
11. `solidcraft-feature-plastic`: Injection molding features (draft angles, mounting bosses, reinforcing ribs, snap fits).
12. `solidcraft-feature-cam`: 2.5D and 3D CNC milling toolpath generation, pocketing, profiling, and G-code export.
13. `solidcraft-feature-forms`: SubD/freeform surface sculpting, surface patch generation, and form cage control.
14. `solidcraft-feature-contact`: Physical body contact set analysis, collision detection, and clearance check.

---

## 3. Vendored Kernel Crates (`solidcore/`)

The `solidcore` directory contains the vendored pure-Rust B-Rep CAD kernel:

- `solidcore`: Facade re-exporting kernel operations.
- `solidcore-kernel`: Topological entity management, surface/curve intersection algorithms, math utilities.
- `solidcore-ops`: Core modeling operations (Boolean operations, extrude, revolve, sweep, loft, fillet, chamfer).
- `solidcore-record`: B-Rep data format (`Brep`), structural validation, and operation history graph (`History`).
- `solidcore-tess`: Adaptive tessellation engine converting exact B-Rep surfaces into display meshes (`Mesh`).
- `solidcore-step`: ISO 10303-21 STEP file parser and exporter.
- `cad-values`: Neutral geometric structures (`Vec3`, `Plane`, `Loop2`) used across boundaries without kernel lock-in.
- `cad-geom`: Coordinate transformations and rigid affine frame math.
- `cad-mesh`: Neutral display mesh types (`Mesh`, `TessPlan`, `DisplayPlan`).
- `cad-refusals`: Typed geometric failure and refusal structures.
