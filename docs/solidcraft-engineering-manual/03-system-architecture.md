# 03. System Architecture

## 1. High-Level Architectural Layers

SolidCraft is designed as a strictly layered CAD application system. Lower layers have zero dependency on upper layers, allowing headless execution, command-line control, and agent automation without UI bindings.

```text
+-----------------------------------------------------------------------+
|                       APPLICATION & AGENT ROOTS                       |
|   apps/solidcraft (GUI)   |   apps/solidcraft-cli   |   mcp-server    |
+-----------------------------------------------------------------------+
                                    |
                                    v
+-----------------------------------------------------------------------+
|                      USER INTERFACE & VIEWPORT                        |
|  solidcraft-ui-egui  |  solidcraft-ui-kit  |  solidcraft-viewport    |
+-----------------------------------------------------------------------+
                                    |
                                    v
+-----------------------------------------------------------------------+
|                     ENGINE & COMMAND DISPATCH                         |
|      solidcraft-engine   |   solidcraft-engine-app  |  control        |
+-----------------------------------------------------------------------+
                                    |
                                    v
+-----------------------------------------------------------------------+
|                  DOCUMENT MODEL & FEATURE GRAPH                       |
|  solidcraft-doc (Document, Feature, DAG Eval) | solidcraft-sketch     |
+-----------------------------------------------------------------------+
                                    |
                                    v
+-----------------------------------------------------------------------+
|                       KERNEL ROUTER & API                             |
|  solidcraft-kernel-api (Backend Trait) | solidcraft-kernel (Router)   |
+-----------------------------------------------------------------------+
                                    |
                                    v
+-----------------------------------------------------------------------+
|                    VENDORED B-REP GEOMETRY KERNEL                     |
|  solidcore-ops  |  solidcore-record  |  solidcore-tess  | cad-values   |
+-----------------------------------------------------------------------+
```

---

## 2. Layer Responsibilities & Isolation Rules

### 1. Application & Agent Layer
- Entry points: `apps/solidcraft`, `apps/solidcraft-cli`, `crates/mcp-server`.
- Orchestrates window creation (`eframe`), command-line argument parsing, and JSON-RPC control protocol initialization.
- Contains no domain modeling logic.

### 2. User Interface & Viewport Layer
- Crates: `solidcraft-ui-egui`, `solidcraft-ui-kit`, `solidcraft-viewport`, `solidcraft-viewport-gpu`.
- Implements immediate-mode UI layout via egui.
- Intercepts user mouse/keyboard gestures, renders 3D viewport canvas via wgpu, and translates interactions into engine commands.
- Never mutates document state directly; dispatches commands through `solidcraft-engine`.

### 3. Engine & Command Layer
- Crates: `solidcraft-engine`, `solidcraft-engine-app`, `solidcraft-control`.
- Holds session state (`Session`), active open documents, undo/redo stacks, and transaction buffers.
- Implements `CommandSpec` for parameter validation and command execution.

### 4. Document Model & Parametric Feature Layer
- Crates: `solidcraft-doc`, `solidcraft-sketch`, `solidcraft-feature-*`.
- Manages parametric dependency DAG (`eval.rs`).
- Holds feature definitions (Extrude, Revolve, Fillet, Hole, Sheet Metal), parameters (`Expr`), and bodies.
- Evaluates 2D sketches via `solidcraft-sketch` solver.

### 5. Kernel Router & Interface Layer
- Crates: `solidcraft-kernel-api`, `solidcraft-kernel`, `solidcraft-kernel-solidcore`.
- Defines neutral `Backend` trait, `OpKind` enum, and typed `KernelError`.
- `solidcraft-kernel` routes operations to `solidcore` or fallback stubs based on features.

### 6. Geometry Kernel Layer
- Vendored `solidcore/` subtree (`solidcore-ops`, `solidcore-record`, `solidcore-tess`).
- Computes exact B-Rep operations (Booleans, lofts, sweeps, fillets).
- Maintains `Brep` topological structures and generates display tessellation meshes (`Mesh`).

---

## 3. Strict Boundary Rules

1. **No Circular Crate Dependencies:** Higher-level crates import lower-level crates. Lower-level crates never depend on higher-level crates.
2. **Kernel Abstraction:** Application code and features only interact with `solidcraft-kernel` router and `solidcraft-kernel-api`. They never import `solidcore` directly.
3. **No UI Imports in Backend:** `solidcraft-doc`, `solidcraft-sketch`, `solidcraft-kernel`, and `solidcore` must have ZERO dependency on `egui`, `eframe`, `wgpu`, or `winit`.
4. **Command Decoupling:** All user actions that modify design state MUST be executed via `solidcraft-engine` commands to guarantee undo/redo tracking, transaction journal logging, and script/MCP automation reproducibility.
