# 05. Geometry Kernel Architecture

## 1. Kernel Router & Adapter Pattern

SolidCraft decouples the application engine from the underlying geometry kernel using a router-adapter architecture (described in `docs/design/kernel-layer.md`).

- **Kernel Interface (`solidcraft-kernel-api`):** Defines the neutral contract (`Backend` trait, `OpKind` enum, typed inputs, and `BackendError`).
- **Kernel Router (`solidcraft-kernel`):** Central entry point called by feature modules and document evaluators. Functions like `solidcraft_kernel::fillet()` or `solidcraft_kernel::extrude()` call `which(op)` to dispatch execution to the active backend.
- **SolidCore Adapter (`solidcraft-kernel-solidcore`):** Implements `Backend` for SolidCraft's vendored B-Rep kernel (`solidcore`).
- **Kernel Stub (`solidcraft-kernel::stub`):** A zero-dependency mock kernel used in stub builds (`cargo xtask kernel-stub`) to verify that application logic compiles and functions without geometry dependencies.

```text
+--------------------------------------------------------------------+
|                         APPLICATION & FEATURES                     |
|           (calls solidcraft_kernel::extrude(), fillet(), etc.)     |
+--------------------------------------------------------------------+
                                   |
                                   v
+--------------------------------------------------------------------+
|               KERNEL ROUTER (crates/kernel/src/lib.rs)             |
|   `which(op: OpKind)` -> Returns Which::Solidcore or Which::Stub   |
+--------------------------------------------------------------------+
                   /                                   \
                  v                                     v
+------------------------------------+   +---------------------------+
| SOLIDCORE ADAPTER                  |   | STUB KERNEL               |
| (crates/kernel-solidcore)          |   | (crates/kernel/src/stub)  |
| Implements `Backend` for solidcore |   | Returns refused errors    |
+------------------------------------+   +---------------------------+
                  |
                  v
+------------------------------------+
| VENDORED SOLIDCORE KERNEL          |
| (solidcore/crates/solidcore-ops)   |
+------------------------------------+
```

---

## 2. Core Kernel Contracts (`solidcraft-kernel-api`)

### 2.1 The `Backend` Trait

Every CAD kernel adapter must implement the `Backend` trait defined in `crates/kernel-api/src/lib.rs`:

```rust
pub trait Backend: Send + Sync + 'static {
    type Form: Send + Sync + 'static;
    type Error: std::error::Error + Into<BackendError>;

    const ID: BackendId;

    fn version(&self) -> &'static str;
    fn supports(&self, op: OpKind) -> Support;

    fn import(&self, record: &Brep) -> Result<Self::Form, Self::Error>;
    fn export(&self, form: &Self::Form) -> Result<Exported, Self::Error>;

    fn takes_exact(&self) -> bool { false }
    fn import_exact(&self, _body: &ExactBody) -> Option<Result<Self::Form, Self::Error>> { None }
    fn export_exact(&self, _form: &Self::Form) -> Option<Result<ExactExported, Self::Error>> { None }
}
```

### 2.2 Operation Kinds (`OpKind`)

All kernel operations are categorized by `OpKind`:

| `OpKind` Enum Variant | Operation Description | Primary API Calls |
|---|---|---|
| `Box`, `Cylinder`, `Sphere`, `Torus`, `Wedge` | Analytical Geometric Primitives | `box_solid()`, `cylinder()`, `sphere()`, `torus()`, `wedge()` |
| `Extrude` | Extrude 2D planar regions along normal or vector | `extrude()`, `extrude_tapered()`, `extrude_planar_regions()` |
| `Revolve` | Revolve 2D planar regions around an axis | `revolve()`, `revolve_joining_arcs()`, `revolve_whole()` |
| `Boolean` | Solid CSG Booleans (Union, Cut, Intersect) | `boolean(body_a, body_b, BoolOp)` |
| `Fillet`, `Chamfer` | Constant/Variable radius edge blends & chamfers | `fillet()`, `fillet_variable()`, `chamfer()`, `chamfer_sides()` |
| `Shell`, `Thicken` | Hollowing solids and thickening sheets | `shell(body, faces, thickness)`, `thicken(sheet, thickness)` |
| `OffsetFaces`, `TransformFace` | Direct face operations & face offsets | `offset_faces()`, `transform_face()` |
| `Draft` | Mold draft angle application to faces | `draft(body, neutral_plane, pull_dir, angle)` |
| `Split` | Split body/faces by plane, surface, or sketch | `split_body()`, `split_faces()`, `trim_keep()` |
| `Sweep`, `Loft` | Profile sweeping along paths & section lofting | `sweep()`, `sweep_helix()`, `loft()`, `loft_with_rails()` |
| `MeshFit` | Triangular mesh solid fitting & repair | `fit_mesh_solid()`, `repair_damaged_mesh()` |

---

## 3. Typed Kernel Error & Refusal Architecture

SolidCraft prohibits panics during geometric failures. All kernel errors are categorized into structured `BackendError` variants:

```rust
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum BackendError {
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("not supported yet: {0}")]
    Unsupported(String),
    #[error("{why}")]
    TooLarge { why: String, largest: Option<f64> },
    #[error("{why}")]
    NoRoom { why: String, largest: Option<f64> },
    #[error("{0}")]
    Numerical(String),
    #[error("{0}")]
    InvalidResult(String),
    #[error("{0}")]
    Failed(String),
    #[error("{0} cancelled")]
    Cancelled(String),
    #[error("{0}")]
    Internal(String),
    #[error("{0}")]
    Exchange(String),
}
```

When a geometric operation cannot complete (e.g., a fillet radius is too large for adjacent geometry), the kernel returns `BackendError::TooLarge` or `BackendError::NoRoom` with the `largest` valid parameter value. The UI uses this information to suggest maximum valid parameters to the user automatically.
