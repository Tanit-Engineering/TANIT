# SolidCraft Repository Engineering Manual

> **Version:** 0.59.0  
> **Target Rust Edition:** 2024 (MSRV 1.95)  
> **Domain:** Clean-Room Parametric 3D CAD System (Rust, B-Rep Kernel, Sketch Solver, egui/wgpu)

---

## 1. Executive Summary

**SolidCraft** is an open-source, clean-room, parametric 3D Computer-Aided Design (CAD) system written entirely in Rust. It provides a full parametric modeling stack—including a custom B-Rep geometry kernel (`solidcore`), an analytical 2D sketcher with a Levenberg-Marquardt constraint solver (`solidcraft-sketch`), an incremental feature recomputation graph (`solidcraft-doc`), an egui-based user interface (`solidcraft-ui-egui`), and a wgpu rendering engine (`solidcraft-render`).

This manual serves as an exhaustive, source-code-grounded technical reference manual and reverse-engineering guide. It is designed for senior Rust software architects, computational geometry engineers, and CAD developers who need to understand, maintain, extend, upgrade, or extract components from SolidCraft.

---

## 2. Table of Contents & Chapter Directory

### Core Architecture & Inventory
- [00. Executive Overview](00-executive-overview.md) — Mission, architectural pillars, zero-panic rules, and technology stack.
- [01. Repository Map](01-repository-map.md) — Complete directory tree, workspace structure, and file inventory.
- [02. Workspace and Crates](02-workspace-and-crates.md) — Workspace package specifications, dependencies, features, and crate roles.
- [03. System Architecture](03-system-architecture.md) — Layered architecture, crate dependencies, boundary rules, and interaction graphs.
- [04. Application Lifecycle](04-application-lifecycle.md) — Startup sequence, main execution loop (`eframe`/`winit`), event dispatch, and shutdown.

### Core CAD & Computational Subsystems
- [05. Geometry Kernel](05-geometry-kernel.md) — `solidcraft-kernel` router, `solidcraft-kernel-api` trait contract, adapter architecture, and primitive/Boolean operations.
- [06. Topology Kernel & SolidCore](06-topology-kernel.md) — `solidcore_record::brep::Brep`, topological entities (Shell, Face, Wire, Edge, Vertex), half-edges, and operation histories.
- [07. 2D Sketcher](07-sketcher.md) — Sketch model (`Sketch`), 2D entities (SPoint, Curve), geometric/dimensional constraints, and closed profile detection (`profiles.rs`).
- [08. Constraint Solver](08-constraint-solver.md) — Damped Gauss-Newton Levenberg-Marquardt solver (`solver.rs`), residual functions, local finite-difference Jacobians, and DOF rank analysis.

### User Interface & Rendering
- [09. egui Interface Architecture](09-egui-interface.md) — `SolveApp` structure, immediate-mode GUI integration, layout docking (`panel-layout`), custom widgets, and theme tokens.
- [10. Rendering & GPU Engine](10-rendering-engine.md) — `solidcraft-render`, wgpu pipeline, shader architecture (WGSL), PBR materials, lighting, and offscreen film rendering.
- [11. Viewport & Interaction Systems](11-viewport-and-interaction.md) — 3D camera control, mouse gesture navigation, object picking, raycasting, gizmos, and SpaceMouse support.

### Modeling Engine & Data Representation
- [12. Feature & Parametric System](12-feature-and-parametric-system.md) — Incremental evaluation graph (`eval.rs`), feature history DAG, parametric recomputation, and error propagation.
- [13. Document & Data Model](13-document-and-data-model.md) — `Document` structure, occurrences tree, body ownership, parameters (`Expr`), and metadata.
- [14. Commands & Undo/Redo](14-undo-redo-and-commands.md) — Command engine (`solidcraft-engine`), `CommandSpec`, session history, and transaction management.
- [15. Serialization & Persistence](15-serialization-and-persistence.md) — Versioned `.sc` design containers, format tags (`solidcraft-format`), CBOR encoding, and migration rules.
- [16. Import & Export Formats](16-import-export.md) — STEP (Part 21), IGES, 3MF, STL, OBJ, DXF, GLTF, and `cadmpeg` codec integration.

### Development, Testing & Engineering Recipes
- [17. Build & Development Manual](17-build-and-development.md) — Toolchain setup, Cargo profile configurations, feature flags, WASM targets (`cargo xtask wasm`), and build scripts.
- [18. Testing & Debugging Infrastructure](18-testing-and-debugging.md) — Unit tests, integration tests, golden reference tests (`xtask/goldens`), mutation testing, and crash reporting.
- [19. How-To Extend Cookbook](19-how-to-extend.md) — Step-by-step developer guides for adding geometric primitives, sketch entities, constraints, features, panels, and shaders.
- [20. How-To Upgrade and Replace Subsystems](20-how-to-upgrade-and-replace.md) — Subsystem replacement matrix, isolation wrappers, kernel migration strategies, and GUI decoupling.
- [21. TANIT Integration Guide](21-tanit-integration-guide.md) — Architecture guide for embedding SolidCraft's B-Rep kernel, sketch solver, or document engine into the TANIT framework.

### Technical Performance, Safety & Audit
- [22. Performance & Optimization](22-performance-and-optimization.md) — CPU/GPU profiling, memory allocation strategies, SIMD optimization (`spade`, `tiny-skia`), and parallel evaluation.
- [23. Security & Reliability](23-security-and-reliability.md) — Zero-panic mandate (`clippy::unwrap_used` deny rules), sandboxed Rhai script execution, and hostile file validation.
- [24. Technical Audit & Code Quality](24-technical-audit.md) — Comprehensive code audit, architectural debt findings, coupling metrics, and severity matrix.
- [25. Known Limitations & Edge Cases](25-known-limitations.md) — Topological naming limitations, kernel precision boundaries, solver convergence edge cases, and incomplete features.
- [26. Source Code Reference Index](26-source-code-reference.md) — Master index of structs, traits, enums, functions, and file locations across all crates.
- [27. Glossary of CAD & Architecture Terms](27-glossary.md) — Definitions for B-Rep, NURBS, CSG, DOF, LM Solver, Half-edge, Occurrences, and SolidCraft terminology.
- [28. Development Roadmap & Architecture Evolution](28-development-roadmap.md) — Architectural evolution plan, planned subsystem refactorings, and milestone tracking.

---

## 3. Visual Architectural Diagrams

The `diagrams/` subdirectory contains dedicated Mermaid diagrams detailing every major aspect of the system:

1. [System Architecture Diagram](diagrams/system-architecture.md) — High-level overview of system layers.
2. [Crate Dependency Graph](diagrams/dependency-graph.md) — Full Cargo workspace dependency relationships.
3. [Geometry Pipeline Sequence](diagrams/geometry-pipeline.md) — Data flow from user input to B-Rep creation and tessellation.
4. [Sketcher & Solver Execution Flow](diagrams/sketcher-and-solver.md) — Constructive seeding, LM iteration, and profile extraction.
5. [Rendering Pipeline Architecture](diagrams/rendering-pipeline.md) — Viewport GPU buffers, pass pipeline, and shader organization.
6. [GUI Interaction & Event Dispatch](diagrams/gui-interaction.md) — `winit` event routing through `egui` to `solidcraft-engine`.
7. [Document Model & History ER Diagram](diagrams/document-model.md) — Entity relationships across Document, Feature, Body, and Occurrence.
8. [TANIT Integration Architecture](diagrams/tanit-integration.md) — Extraction pathways for embedding SolidCraft components.

---

## 4. Key Architectural Rules

When modifying or extending SolidCraft, the following hard architectural rules enforced in the codebase must be observed:

1. **Zero Unsafe & Zero Panic Mandate:** `#![forbid(unsafe_code)]` and `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` are active across all non-test application crates. All errors must be handled via `Result<T, E>`.
2. **Clean-Room License Compliance:** No GPL/LGPL/AGPL code (e.g., OpenCASCADE, FreeCAD, SolveSpace) may be copied or read. All geometry algorithms are pure MIT/Apache-2.0 Rust implementations.
3. **Exact Geometry Decisions:** All modeling decisions (body operations, face/edge picking, depth evaluation, proximity) MUST use exact B-Rep geometry. Meshes are strictly for display, export, and preview.
4. **Kernel Adapter Isolation:** All app crates communicate with the CAD kernel exclusively through `solidcraft-kernel` router and `solidcraft-kernel-api` trait interfaces. No app crate directly imports `solidcore` except `crates/kernel-solidcore`.
5. **Command-Centric Operation:** Everything in SolidCraft is a command. Programmatic backend calls never open dialogs directly; dialogs gather parameters and dispatch commands through `solidcraft-engine`.
