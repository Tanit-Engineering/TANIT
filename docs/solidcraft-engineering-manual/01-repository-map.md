# 01. Repository Map & Inventory

## 1. Directory Tree Layout

The SolidCraft repository is structured as a modular Cargo workspace containing core libraries, application roots, a vendored kernel, assets, documentation, and automated xtask tooling.

```text
solidcraft-2-TANIT/
├── apps/                        # Application binary targets & roots
│   ├── solidcraft/              # Main desktop GUI application (eframe/winit)
│   ├── solidcraft-cli/          # Command-line interface tool
│   ├── solidcraft-web/          # WebAssembly browser deployment target
│   ├── solidcraft-quicklook/    # Lightweight OS thumbnail & preview generator
│   └── ui-kit-gallery/          # Component gallery for UI kit widgets
├── crates/                      # Main SolidCraft engine, UI, & feature libraries (60+ crates)
│   ├── doc/                     # Document model, feature timeline, DAG evaluation engine
│   ├── engine/                  # Session state, command execution, action dispatch
│   ├── engine-app/              # High-level application controller orchestration
│   ├── engine-cam/              # CAM toolpath generation engine
│   ├── sketch/                  # 2D Sketcher, constraints, LM solver, profile finder
│   ├── kernel/                  # B-Rep kernel router (solidcore / stub switch)
│   ├── kernel-api/              # Kernel trait contract (`Backend`, `OpKind`, `KernelError`)
│   ├── kernel-solidcore/        # solidcore kernel adapter implementation
│   ├── kernel-probe/            # Seam testing kernel adapter
│   ├── render/                  # wgpu rendering engine, PBR shaders, offscreen film
│   ├── viewport/                # 3D Viewport controller, camera, gizmos, picking
│   ├── viewport-egui/           # egui integration for 3D viewport canvas
│   ├── viewport-gpu/            # wgpu GPU pipeline integration for viewport
│   ├── ui-egui/                 # Immediate-mode UI layout (`SolveApp`), panels, dialogs
│   ├── ui-kit/                  # Reusable egui design system widgets
│   ├── ui-intent/               # High-level user interaction intent mapper
│   ├── ui-registry/             # Dynamic UI widget & dialog registry
│   ├── ui-text/                 # Internationalization & localized text manager
│   ├── panel-layout/            # Docking, panel placement, and window state persistence
│   ├── io/                      # File importers & exporters (STEP, 3MF, STL, DXF)
│   ├── format/                  # Versioned file format registry (.sc format tag)
│   ├── cadmpeg/                 # Codec infrastructure for external CAD formats
│   ├── exchange/                # STEP/IGES exchange adapters
│   ├── mcp/                     # Model Context Protocol core structures
│   ├── mcp-server/              # MCP Server binary for LLM agent integration
│   ├── control/                 # Local JSON-RPC IPC control server
│   ├── control-egui/            # Control server status & settings egui UI
│   ├── math/                    # Precision linear algebra & numerical math helpers
│   ├── geom/                    # Geometric primitives, bounding boxes, robust math
│   ├── smlib/                   # B-Rep curve/surface evaluation helper library
│   ├── profile/                 # Profile selection & boundary evaluation helpers
│   ├── dynamics/                # Physics & rigid body joint dynamics engine
│   ├── gpu/                     # Low-level wgpu compute & buffer allocation
│   ├── look/                    # Visual style & presentation settings
│   ├── theme/                   # Color tokens, styling, & dark/light palettes
│   ├── views/                   # View orientation, camera views, & named views
│   ├── window-gpu/              # Native OS window GPU surface handling
│   ├── space-mouse/             # 6-DOF 3D Connexion SpaceMouse driver integration
│   ├── craft-plugin/            # Plugin architecture runtime interface
│   ├── craft-plugin-wasm/       # WASM plugin execution sandbox
│   ├── feature-*/               # 14 specialized parametric feature crates
│   │   ├── feature-sheet-metal/ # Sheet metal folds, bends, & flat patterns
│   │   ├── feature-drawing/     # Technical 2D drawing sheet generation
│   │   ├── feature-holes/       # Hole wizard (countersink, counterbore, threads)
│   │   ├── feature-frames/      # Structural frame members & copes
│   │   ├── feature-route/       # Piping & electrical routing
│   │   ├── feature-cell-grid/   # Grid & lattice pattern generation
│   │   ├── feature-mesh-fit/    # Mesh surface fitting & reverse engineering
│   │   ├── feature-fabrication/ # CNC/laser fabrication export preparation
│   │   ├── feature-shaft-spline/# Shafts, keyways, & involute splines
│   │   ├── feature-weld/        # Weldment beads, fillets, & symbols
│   │   ├── feature-plastic/     # Plastic part design (bosses, ribs, snap fits)
│   │   ├── feature-cam/         # CNC machining toolpaths & G-code
│   │   ├── feature-forms/       # Complex freeform surface modeling
│   │   └── feature-contact/     # Body contact set analysis & interference
│   └── testkit/                 # Test helpers, golden generators, & assertions
├── solidcore/                   # Vendored clean-room B-Rep geometry kernel
│   └── crates/                  # Internal kernel crates (pure Rust B-Rep engine)
│       ├── solidcore/           # Main facade crate for solidcore
│       ├── solidcore-kernel/    # Low-level topology, NURBS, & surface intersection
│       ├── solidcore-ops/       # B-Rep operations (Booleans, sweeps, lofts, fillets)
│       ├── solidcore-record/    # `Brep` data model, history tracking, & file format
│       ├── solidcore-tess/      # Tessellation engine & Level-of-Detail mesher
│       ├── solidcore-step/      # ISO 10303-21 STEP parser & exporter
│       ├── solidcore-cadir/     # CAD Intermediate Representation converter
│       ├── cad-values/          # Neutral geometric types (Vec3, Plane, Loop2)
│       ├── cad-geom/            # Placement & coordinate transformation math
│       ├── cad-mesh/            # Display mesh types (`Mesh`, `TessPlan`, `DisplayPlan`)
│       ├── cad-refusals/        # Typed geometric refusal structures
│       ├── solidcore-nurbs/     # B-spline & NURBS basis math
│       ├── solidcore-blend/     # Fillet & chamfer blend surface engine
│       ├── solidcore-sweep/     # Profile sweep & lofting geometry engine
│       └── solidcore-offset/    # Face/surface offset engine
├── xtask/                       # Cargo build automation, validation, & verification
│   ├── src/                     # Maintenance scripts (ci, layers, licences, WASM)
│   ├── mesh-decisions/          # Mesh decision baseline verification
│   └── goldens/                 # Reference test image & model goldens
├── vendor/                      # Vendored third-party dependencies with custom patches
│   ├── egui/                    # Modified egui/eframe GUI toolkit (v0.37)
│   └── winit/                   # Modified winit windowing library (Wayland fixes)
├── assets/                      # Application assets, icons, themes, & localization
│   ├── locales/                 # Sorted translation catalogs (`en-GB.json`, etc.)
│   ├── icons/                   # SVG icon definitions & theme resources
│   └── fonts/                   # UI typography & sketch text fonts
├── docs/                        # Architectural documentation, RFCs, & design specs
├── scripts/                     # Shell scripts for testing & environment validation
└── Cargo.toml                   # Root workspace manifest definition
```

---

## 2. Main Entry Points Inventory

| Binary / Root Target | File Path | Responsibilities & Purpose |
|---|---|---|
| **Main Desktop App** | `apps/solidcraft/src/main.rs` | Main executable root. Initializes `winit` event loop, `eframe` context, GPU surfaces, SpaceMouse input, and launches `SolveApp`. |
| **CLI Application** | `apps/solidcraft-cli/src/main.rs` | Command-line tool. Runs headless operations, file conversions, script execution, and batch rendering without spawning a GUI. |
| **WASM Web Target** | `apps/solidcraft-web/src/lib.rs` | WebAssembly entry point. Exposes `wasm-bindgen` bindings to run SolidCraft inside a WebGL2/WebGPU browser canvas. |
| **QuickLook Preview** | `apps/solidcraft-quicklook/src/main.rs` | OS shell extension root. Generates fast thumbnail renders and design summaries for file managers. |
| **MCP Server Binary** | `crates/mcp-server/src/main.rs` | Model Context Protocol server binary. Enables AI agents to control SolidCraft via standard MCP JSON-RPC. |
| **UI Gallery** | `apps/ui-kit-gallery/src/main.rs` | Standalone widget previewer for `solidcraft-ui-kit` UI components. |

---

## 3. Configuration & Feature Flag Inventory

The repository behavior is controlled by several key Cargo feature flags:

| Feature Flag | Crate Target | Description / Effect |
|---|---|---|
| `solidcore` | `solidcraft-kernel`, `solidcraft-doc` | Enables the full vendored `solidcore` B-Rep CAD kernel (enabled by default). |
| `kernel-stub` | `solidcraft-kernel` | Compiles SolidCraft without any geometry kernel (used for testing application seam purity). |
| `parallel` | `solidcraft-doc`, `solidcraft-sketch` | Enables multi-threaded evaluation using `rayon`. |
| `plugins` | `solidcraft-engine`, `solidcraft-ui-egui` | Enables WASM/Rhai plugin extension runtime loading. |
| `solver-profiling` | `solidcraft-sketch` | Enables fine-grained execution timing for the Levenberg-Marquardt constraint solver. |
| `wasm` | `pgp`, `solidcraft-web` | Configures dependencies for `wasm32-unknown-unknown` compilation. |
