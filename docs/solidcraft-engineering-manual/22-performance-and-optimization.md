# 22. Performance & Optimization Architecture

## 1. Performance Measurement & Profiling (`docs/perf.md`)

SolidCraft incorporates dedicated profiling tooling and configuration profiles:

- **Profiling Profile (`profile.profiling`):**
  ```toml
  [profile.profiling]
  inherits = "release"
  lto = false
  incremental = true
  ```
  Disables thin LTO during local performance iteration, reducing edit-recompile-test cycles from 2 minutes down to 3–10 seconds while maintaining 95%+ of release execution speed.
- **Startup Profiling (`SOLIDCRAFT_PROFILE_STARTUP=1`):** Logs microsecond-level timing timestamps for window setup, GPU pipeline compilation, preferences loading, and initial 3D scene presented.

---

## 2. Core Optimization Strategies

### 2.1 Incremental Evaluation Caching (`eval.rs`)
- The feature evaluation DAG caches intermediate B-Rep solids in `EvalCache`.
- When a user edits a parameter in Feature 10 of a 50-feature document, Features 1–9 are NOT recomputed; evaluation resumes directly from the cached result of Feature 9.

### 2.2 Multi-Threaded Parallel Execution (`rayon`)
- **Sketch Solving (`decompose.rs`):** Independent sketch constraint clusters are solved in parallel using `rayon`.
- **Pattern Features (`eval_pattern_members.rs`):** Array pattern copies (linear/circular patterns) evaluate B-Rep feature instances in parallel across available CPU worker threads.
- **Tessellation (`solidcore-tess`):** Face triangulation for complex bodies is multi-threaded across faces.

### 2.3 Level-of-Detail (LOD) Mesh Allocation (`mesh_lod.rs`)
- Viewing large assemblies dynamically adjusts rendering tessellation tolerance (`MeshTolerance`).
- Distant or small component occurrences use coarse LOD meshes, reducing vertex GPU memory bandwidth and maintaining 60+ FPS viewport interaction.

### 2.4 WebAssembly Size & Speed Optimizations (`profile.web-release`)
- Native crates compile for size (`opt-level = "s"`), while core math and kernel crates (`solidcore-kernel`, `solidcraft-sketch`, `egui`) build at `opt-level = 3`.
- WASM binary payload is kept minimal (~12–15 MB compressed) while geometry solving retains 100% native CPU algorithm speed.
