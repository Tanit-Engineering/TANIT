# 26. Source Code Reference Index

This document provides a comprehensive index of primary structs, traits, enums, functions, and source file locations across the SolidCraft workspace.

---

## 1. Core Data Structures & File Locations

| Symbol Name | Symbol Kind | Defined In File | Description |
|---|---|---|---|
| `Document` | `struct` | `crates/doc/src/document.rs` | Central CAD document model holding features, parameters, bodies, and occurrences. |
| `Feature` | `struct` | `crates/doc/src/document.rs` | Parametric feature definition in the timeline. |
| `FeatureKind` | `enum` | `crates/doc/src/document.rs` | Enum of all parametric feature kinds (Sketch, Extrude, Revolve, Fillet, Hole, Sheet Metal). |
| `Body` | `struct` | `crates/doc/src/document.rs` | Manages ownership of solid bodies, sheet bodies, or mesh bodies. |
| `Occurrence` | `struct` | `crates/doc/src/assembly.rs` | Assembly component tree instance with rigid affine transform matrix. |
| `Sketch` | `struct` | `crates/sketch/src/model.rs` | 2D sketch entity holding points, curves, constraints, and solver state. |
| `SPoint` | `struct` | `crates/sketch/src/model.rs` | 2D point entity in sketch space. |
| `Curve` | `struct` | `crates/sketch/src/model.rs` | 2D curve primitive (Line, Arc, Circle, Ellipse, Spline). |
| `Constraint` | `struct` | `crates/sketch/src/model.rs` | Geometric or dimensional 2D sketch constraint. |
| `ConstraintKind` | `enum` | `crates/sketch/src/model.rs` | Constraint types (Coincident, Parallel, Tangent, Equal, Distance, Angle). |
| `SolveReport` | `struct` | `crates/sketch/src/solver.rs` | Output report from Levenberg-Marquardt solver (status, residual norm, iterations, DOF). |
| `Backend` | `trait` | `crates/kernel-api/src/lib.rs` | Core contract trait implemented by all CAD kernel adapters. |
| `OpKind` | `enum` | `crates/kernel-api/src/lib.rs` | Enum of all kernel operation kinds (Extrude, Boolean, Fillet, Sweep, Loft, etc.). |
| `BackendError` | `enum` | `crates/kernel-api/src/lib.rs` | Typed error classification for kernel operation failures. |
| `Brep` | `struct` | `solidcore/crates/solidcore-record/src/brep/brep.rs` | Exact B-Rep solid/surface geometry representation. |
| `History` | `struct` | `solidcore/crates/solidcore-record/src/brep/history.rs` | Topological provenance and lineage tracking history. |
| `SolveApp` | `struct` | `crates/ui-egui/src/lib.rs` | Central egui immediate-mode GUI state container. |
| `Session` | `struct` | `crates/engine/src/lib.rs` | Engine session tracking open documents, command registry, and undo history. |
| `CommandSpec` | `struct` | `crates/engine/src/lib.rs` | Command schema definition and parameter handler. |
| `ViewportState` | `struct` | `crates/viewport/src/lib.rs` | 3D Viewport controller state (camera, picking, selection, gizmos). |
| `Film` | `struct` | `crates/render/src/film.rs` | Radiance accumulation buffer for offscreen PBR path tracer. |

---

## 2. Core Functions & Entry Points

| Function / API Name | Location | Description |
|---|---|---|
| `solidcraft_kernel::which()` | `crates/kernel/src/lib.rs` | Kernel router function determining active backend (`Solidcore` or `Stub`). |
| `solidcraft_kernel::extrude()` | `crates/kernel/src/lib.rs` | Router entry point for extruding 2D planar profiles. |
| `solidcraft_kernel::boolean()` | `crates/kernel/src/lib.rs` | Router entry point for solid CSG Booleans (Union, Cut, Intersect). |
| `solidcraft_kernel::fillet()` | `crates/kernel/src/lib.rs` | Router entry point for constant and variable edge fillets. |
| `solidcraft_sketch::solve()` | `crates/sketch/src/solver.rs` | Solves sketch constraints using Levenberg-Marquardt optimizer. |
| `solidcraft_sketch::find_profiles()`| `crates/sketch/src/profiles.rs` | Discovers closed profile loops from intersecting sketch curves. |
| `solidcraft_doc::eval_feature()` | `crates/doc/src/eval.rs` | Evaluates a single parametric feature against the B-Rep kernel. |
| `solidcraft_engine::Session::execute()`| `crates/engine/src/lib.rs` | Dispatches and executes an engine command by name. |
