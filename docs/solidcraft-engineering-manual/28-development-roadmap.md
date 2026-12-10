# 28. Development Roadmap & Architecture Evolution

## 1. Architectural Refactoring & Near-Term Goals

### Phase 1: Modularization of `eval.rs` & `SolveApp`
- **Feature Evaluator Decomposition:** Split the monolithic `crates/doc/src/eval.rs` (33,000+ lines) into modular domain evaluators (`eval/extrude.rs`, `eval/revolve.rs`, `eval/fillet.rs`, `eval/sheet.rs`).
- **UI Presenter Decoupling:** Refactor `SolveApp` in `crates/ui-egui` into smaller, independent panel presenter structs to improve IDE navigation and maintainability.

### Phase 2: Kernel & Geometry Enhancements (`solidcore`)
- **G2 Curvature-Continuous Blends:** Expand `solidcore-blend` to support G2/G3 continuous fillets and variable-radius transition surfaces.
- **Advanced Loft Rail Fitting:** Enhance `solidcore-sweep` to support multi-rail non-planar guide curves with automatic inflection point smoothing.

---

## 2. Medium-Term Infrastructure Evolution

### Phase 3: WebAssembly & WebGPU Platform Parity
- **WASM Multi-Threading:** Enable WebAssembly SharedArrayBuffer multithreading (`rayon` on WASM) to bring desktop-class parallel feature evaluation to browser deployments.
- **WebGPU Shading Alignment:** Upgrade `viewport-gpu` pipelines to fully leverage native WebGPU features across all desktop and browser targets.

### Phase 4: TANIT Framework Integration & Extraction
- **Standalone Kernel Crates:** Package `solidcore` and `solidcraft-sketch` into independent, zero-dependency crates published for consumption by the TANIT engine.
- **C-API / FFI Bridge:** Expose optional C-compatible FFI bindings (`solidcraft-ffi`) to allow non-Rust hosts to invoke the B-Rep kernel and sketch solver.

---

## 3. Long-Term Vision

- **STEP AP242 & Semantic PMI:** Full support for 3D Product and Manufacturing Information (PMI), 3D annotations, and semantic GD&T tolerance export inside native STEP files.
- **Collaborative Real-Time Editing:** Multi-user operational transformation (OT/CRDT) engine allowing multiple engineers to edit the same parametric CAD document simultaneously over encrypted P2P or server connections.
