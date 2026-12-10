# 00. Executive Overview

## 1. Project Mission & Identity

**SolidCraft** is a clean-room, open-source parametric 3D Computer-Aided Design (CAD) system written entirely in Rust. It provides a complete end-to-end engineering platform: from sketch solving and parametric feature history evaluation to exact Boundary Representation (B-Rep) geometry operations, interactive GPU viewports, technical drawings, and file exchange formats.

### Primary Design Pillars
1. **Clean-Room Engineering:** Developed without using or reading any copyleft (GPL/LGPL/AGPL) CAD software (such as OpenCASCADE, FreeCAD, SolveSpace, or CadQuery). All code, math, and data structures are original or derived from permissively licensed (MIT/Apache-2.0) sources.
2. **Pure Rust Architecture:** Zero C/C++ legacy bindings in core geometry or solver pathways. The entire application compiles down to native machine code or WASM (`wasm32-unknown-unknown`).
3. **Robustness & Panic Safety:** Operating under a strict "hostile input" paradigm. Invalid user parameters, corrupt design files, or numerical non-convergence must produce typed `Result::Err` returns without ever crashing (`unwrap()`, `expect()`, or `panic!`).
4. **Exact Geometry Decisions:** Topological operations, feature dependencies, and face/edge selections rely exclusively on exact analytical and B-Rep math. Discrete meshes are generated on demand solely for GPU rendering, display previews, or tessellated exports.
5. **Universal Portability:** Native support across Linux, macOS, and Windows, as well as zero-overhead WebAssembly deployments running directly in browser web clients.

---

## 2. Technology Stack Summary

| Subsystem Layer | Core Technologies & Libraries | Primary Crate Locations |
|---|---|---|
| **Language & Edition** | Rust 2024 Edition (MSRV 1.95), Cargo Workspace | Root Workspace (`Cargo.toml`) |
| **GUI & Windowing** | `egui 0.37`, `eframe 0.37`, `winit 0.30`, `rfd` | `crates/ui-egui`, `crates/ui-kit`, `vendor/egui` |
| **Graphics & Rendering** | `wgpu 30` (WebGPU/Vulkan/Metal/Dx12), WGSL Shaders, `naga` | `crates/render`, `crates/viewport-gpu`, `crates/gpu` |
| **Geometry Kernel** | Vendored `solidcore` (SMLib port), `solidcore-record`, `cad-values` | `solidcore/`, `crates/kernel`, `crates/kernel-api` |
| **Sketcher & Solver** | Custom LM Solver, Sparse Matrix Linalg, Constructive Seed | `crates/sketch` |
| **Document & Parametric Engine** | Custom History DAG Engine, Expression Parser (`Expr`), Topology Lineage | `crates/doc` |
| **Application & Commands** | Command Registry (`CommandSpec`), JSON-RPC Control Protocol | `crates/engine`, `crates/engine-app`, `crates/control` |
| **Embedded Scripting** | Sandboxed `Rhai 1.27` Runtime | `crates/script` |
| **Serialization & I/O** | `serde`, `serde_json`, `ciborium` (CBOR), `quick-xml`, `zip` | `crates/format`, `crates/doc`, `crates/io` |
| **File Formats & Codecs** | `solidcore-step`, `gltf`, `image`, `resvg`, `tiny-skia`, `cadmpeg` | `crates/io`, `crates/exchange`, `crates/cadmpeg` |
| **Math & Algorithms** | `robust`, `spade` (Delaunay), `rayon` (Parallel computation) | `crates/math`, `crates/geom` |

---

## 3. Strict Coding Standards & Enforcement Mechanisms

SolidCraft enforces its architectural constraints through Cargo xtasks and automated compiler diagnostics:

```toml
[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
dbg_macro = "warn"
todo = "warn"
print_stderr = "deny"
```

- **Forbidden Unsafe:** `#![forbid(unsafe_code)]` is active across all core application crates. Memory safety relies strictly on Rust's borrow checker.
- **Forbidden Panics:** `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]` ensures that any failure path is handled gracefully via `Result<T, KernelError>` or `DocError`.
- **Automated Verification Suite:** The project utilizes `cargo xtask ci` to run mandatory checks:
  - `cargo xtask licences --check`: Verifies that no copyleft or non-conforming licenses exist in dependencies.
  - `cargo xtask mesh-decisions`: Ensures model decisions do not leak mesh-based heuristics into B-Rep evaluations.
  - `cargo xtask layers`: Enforces layer boundary rules between app code, router, and kernel crates.
  - `cargo xtask lists`: Validates sorted order in message catalogs, mod statements, and attribution records.
