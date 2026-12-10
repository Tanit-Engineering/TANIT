# 20. Component Upgrade & Subsystem Replacement Matrix

## 1. Subsystem Replacement Matrix

This section analyzes the engineering difficulty, coupling, and migration requirements for replacing major internal subsystems in SolidCraft.

| Subsystem Component | Current Implementation | Interfaces & Traits | Coupling Level | Replacement Difficulty | Migration Strategy |
|---|---|---|---|---|---|
| **Geometry Kernel** | Vendored `solidcore` (`solidcore-ops`) | `solidcraft-kernel-api::Backend` trait, `OpKind` | LOW (Isolated by router) | **MEDIUM** | Implement `Backend` for target kernel (e.g. Truck, OCCT, CGAL) in a new `kernel-<target>` adapter crate. |
| **2D Constraint Solver** | Custom LM Solver (`crates/sketch/src/solver.rs`) | `sketch::solve()`, `Analysis`, `DrivingValues` | MEDIUM | **MEDIUM** | Wrap new solver engine behind `sketch::solve()` API signature. Preserve `construct.rs` seed step. |
| **GUI Framework** | `egui` 0.37 / `eframe` 0.37 | `eframe::App`, `SolveApp`, `panel-layout` | HIGH | **HIGH** | `SolveApp` is coupled to egui. Upgrading egui version requires updating `vendor/egui` patches. |
| **Rendering Backend** | `wgpu` 30 WGSL Shaders | `ViewportState`, `TessPlan`, `DisplayPlan` | MEDIUM | **MEDIUM** | Isolated by `viewport-gpu`. Can replace wgpu pipelines with custom Vulkan/Metal backend wrappers. |
| **Document Format** | Versioned `.sc` ZIP container | `solidcraft-format::registry` | LOW | **LOW** | Add new schema migration rule to `crates/doc/src/format/pending/`. |

---

## 2. Kernel Replacement Architecture

Because SolidCraft isolates geometry operations behind `solidcraft-kernel-api`, replacing or adding a new geometry kernel does NOT require modifying application UI, feature evaluation DAG, or document structures:

```text
+--------------------------------------------------------------------+
|                SolidCraft Engine & Feature Evaluator                |
|                    (crates/doc/src/eval.rs)                        |
+--------------------------------------------------------------------+
                                   |
                                   v
+--------------------------------------------------------------------+
|               `solidcraft-kernel-api` (`Backend` Trait)            |
+--------------------------------------------------------------------+
              /                    |                    \
             v                     v                     v
+-----------------------+ +-----------------------+ +-----------------------+
|  solidcore Adapter    | |  OpenCASCADE Adapter  | |    Truck Adapter      |
| (crates/kernel-solid) | | (feature-backend-occt)| | (crates/kernel-truck) |
+-----------------------+ +-----------------------+ +-----------------------+
```

### Steps to Integrate a New Geometry Kernel:
1. Create a new adapter crate: `crates/kernel-<new_kernel>`.
2. Implement `Backend` trait for `<NewKernelAdapter>`:
   - Map `OpKind::Extrude`, `OpKind::Boolean`, `OpKind::Fillet`, etc.
   - Implement `import()` to convert `Brep` into target kernel's internal form.
   - Implement `export()` to convert target kernel output back to `Brep` + `History`.
3. Add a feature flag in `crates/kernel/Cargo.toml` (e.g., `backend-newkernel`).
4. Update `solidcraft-kernel::which()` router to select the new backend when enabled.
