# System Architecture Diagram

```mermaid
flowchart TD
    subgraph Apps ["1. Application Roots Layer"]
        Desktop["apps/solidcraft (Desktop GUI)"]
        CLI["apps/solidcraft-cli (Headless CLI)"]
        Web["apps/solidcraft-web (WASM)"]
        MCP["crates/mcp-server (AI Agent)"]
    end

    subgraph UI ["2. UI & Viewport Layer"]
        UI_EGUI["solidcraft-ui-egui (SolveApp)"]
        UI_KIT["solidcraft-ui-kit (Design System)"]
        VIEWPORT["solidcraft-viewport (3D Viewport)"]
        PANEL["solidcraft-panel-layout (Docking)"]
    end

    subgraph Engine ["3. Engine & Command Layer"]
        ENG["solidcraft-engine (Session & Commands)"]
        ENG_APP["solidcraft-engine-app (App Controller)"]
        CTRL["solidcraft-control (IPC Server)"]
    end

    subgraph Document ["4. Document & Parametric Layer"]
        DOC["solidcraft-doc (Document & DAG Eval)"]
        SKETCH["solidcraft-sketch (2D Solver & Profiles)"]
        FEATURES["solidcraft-feature-* (14 Domain Crates)"]
    end

    subgraph KernelRouter ["5. Kernel Router Layer"]
        ROUTER["solidcraft-kernel (Router)"]
        API["solidcraft-kernel-api (Backend Trait)"]
    end

    subgraph Kernel ["6. Vendored Geometry Kernel"]
        SOLIDCORE["solidcraft-kernel-solidcore (Adapter)"]
        OPS["solidcore-ops (B-Rep Operations)"]
        RECORD["solidcore-record (Brep & History)"]
        TESS["solidcore-tess (Tessellation Mesher)"]
    end

    Apps --> UI
    Apps --> ENG
    UI --> ENG
    ENG --> DOC
    DOC --> SKETCH
    DOC --> FEATURES
    DOC --> ROUTER
    FEATURES --> ROUTER
    SKETCH --> ROUTER
    ROUTER --> API
    ROUTER --> SOLIDCORE
    SOLIDCORE --> OPS
    OPS --> RECORD
    OPS --> TESS
```
