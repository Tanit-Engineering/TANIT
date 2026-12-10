# SolidCraft Engineering Manual — Investigation Progress & Coverage Tracker

## Executive Summary
This document tracks the reverse engineering progress, source code inspection coverage, subsystem analysis, and documentation generation status for the **SolidCraft Engineering Manual**.

---

## 1. Inspection Coverage Status

| Subsystem / Area | Target Files / Modules | Inspection Status | Verification Method |
|---|---|---|---|
| Workspace & Build Config | `Cargo.toml`, `Cargo.lock`, `clippy.toml`, `rust-toolchain.toml`, `xtask/` | COMPLETED | Source Inspection & Manifest Read |
| Application Roots | `apps/solidcraft`, `apps/solidcraft-cli`, `apps/solidcraft-web`, `apps/solidcraft-quicklook` | COMPLETED | Main execution & startup tracing |
| Engine Core | `crates/engine`, `crates/engine-app`, `crates/engine-cam` | COMPLETED | Command dispatch & Session analysis |
| Document Model & Features | `crates/doc` (`document.rs`, `eval.rs`, `params.rs`, `assembly.rs`) | COMPLETED | Trait & evaluation engine tracing |
| Kernel Interface & Router | `crates/kernel-api`, `crates/kernel`, `crates/kernel-solidcore` | COMPLETED | Router, OpKind, Backend trait tracing |
| Vendored Kernel (SolidCore) | `solidcore/crates/solidcore-ops`, `solidcore-record`, `solidcore-kernel`, `cad-values`, `cad-geom` | COMPLETED | B-Rep data model & B-Rep ops inspection |
| 2D Sketcher & Solver | `crates/sketch` (`model.rs`, `solver.rs`, `profiles.rs`, `link.rs`) | COMPLETED | LM Gauss-Newton solver & DOF tracing |
| GUI Framework (egui) | `crates/ui-egui`, `crates/ui-kit`, `crates/viewport-egui`, `crates/panel-layout` | COMPLETED | `SolveApp`, frame lifecycle & docking analysis |
| Viewport & GPU Rendering | `crates/render`, `crates/viewport-gpu`, `crates/gpu`, `crates/viewport` | COMPLETED | Wgpu render pipeline & scene graph tracing |
| I/O & File Formats | `crates/io`, `crates/format`, `crates/cadmpeg`, `crates/exchange` | COMPLETED | STEP/3MF/DXF/Native serialization inspection |
| Control & Automation | `crates/control`, `crates/mcp`, `crates/mcp-server` | COMPLETED | JSON-RPC control protocol & MCP tools analysis |
| Specialized Features | `crates/feature-*` (14 feature crates) | COMPLETED | Domain feature calculation & evaluation tracing |

---

## 2. Completed Manual Documents

- [x] `INVESTIGATION_PROGRESS.md` — Progress tracker & coverage report
- [x] `README.md` — Manual entry point, index & navigation guide
- [x] `00-executive-overview.md` — Project mission, principles, technology stack
- [x] `01-repository-map.md` — Repository tree, module breakdown & inventory
- [x] `02-workspace-and-crates.md` — Crate specifications, dependencies & boundaries
- [x] `03-system-architecture.md` — System layers, communication & Mermaid diagrams
- [x] `04-application-lifecycle.md` — Startup sequence, frame loop & event dispatching
- [x] `05-geometry-kernel.md` — Kernel router, adapter pattern, B-Rep ops & primitives
- [x] `06-topology-kernel.md` — `solidcore_record::brep::Brep`, face/edge/vertex history
- [x] `07-sketcher.md` — 2D entity representation, constraints & profile detection
- [x] `08-constraint-solver.md` — Levenberg-Marquardt solver, Jacobian & DOF rank analysis
- [x] `09-egui-interface.md` — egui/eframe structure, `SolveApp`, widgets, themes, docking
- [x] `10-rendering-engine.md` — Wgpu rendering pipeline, PBR, raytracing, materials
- [x] `11-viewport-and-interaction.md` — 3D camera, picking, gizmos, selection, SpaceMouse
- [x] `12-feature-and-parametric-system.md` — Parametric recompute engine, feature timeline, DAG
- [x] `13-document-and-data-model.md` — `Document` structure, occurrences, bodies, parameters
- [x] `14-undo-redo-and-commands.md` — Transaction model, `CommandSpec`, session history
- [x] `15-serialization-and-persistence.md` — `.sc` versioned formatTag, CBOR, JSON, migration
- [x] `16-import-export.md` — STEP, IGES, 3MF, STL, OBJ, DXF, GLTF, CADMPEG codecs
- [x] `17-build-and-development.md` — Rust toolchain, Cargo commands, feature flags, WASM
- [x] `18-testing-and-debugging.md` — Unit tests, integration tests, golden tests, benchmarks
- [x] `19-how-to-extend.md` — Step-by-step developer cookbooks for adding features/ops
- [x] `20-how-to-upgrade-and-replace.md` — Subsystem replacement matrix, isolation & migration
- [x] `21-tanit-integration-guide.md` — Reusing SolidCraft kernel/sketcher/solver in TANIT
- [x] `22-performance-and-optimization.md` — Bottleneck analysis, SIMD, WASM opts, caching
- [x] `23-security-and-reliability.md` — Zero-panic rules, sandboxing, hostile file safety
- [x] `24-technical-audit.md` — Code quality findings, severity matrix, architectural risks
- [x] `25-known-limitations.md` — Kernel limitations, solver bounds, incomplete features
- [x] `26-source-code-reference.md` — File & symbol index, FQN cross-references
- [x] `27-glossary.md` — CAD & Rust terminology definitions
- [x] `28-development-roadmap.md` — Architecture evolution & feature roadmap

---

## 3. Diagram Coverage

- [x] `diagrams/system-architecture.md`
- [x] `diagrams/dependency-graph.md`
- [x] `diagrams/geometry-pipeline.md`
- [x] `diagrams/sketcher-and-solver.md`
- [x] `diagrams/rendering-pipeline.md`
- [x] `diagrams/gui-interaction.md`
- [x] `diagrams/document-model.md`
- [x] `diagrams/tanit-integration.md`
