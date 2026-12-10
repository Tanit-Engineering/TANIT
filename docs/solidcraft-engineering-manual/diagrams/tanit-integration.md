# TANIT Framework Integration Architecture

```mermaid
flowchart TD
    subgraph TANIT ["TANIT Core Framework"]
        TANIT_APP["TANIT Application Logic"]
        TANIT_UI["TANIT User Interface / Viewport Host"]
    end

    subgraph ADAPTER ["TANIT-SolidCraft Integration Layer"]
        FFI_BRIDGE["TANIT CAD Adapter / C-FFI Bridge"]
    end

    subgraph SOLIDCRAFT ["SolidCraft Extracted Libraries"]
        subgraph CAD_ENGINE ["Parametric Modeling Engine"]
            DOC_ENGINE["solidcraft-doc (Document DAG & Features)"]
            CMD_ENGINE["solidcraft-engine (Command Protocol)"]
        end

        subgraph SOLVER_ENGINE ["2D Sketch & Constraint Engine"]
            SKETCH_SOLVER["solidcraft-sketch (LM Solver & Profiles)"]
        end

        subgraph KERNEL_ENGINE ["B-Rep Geometry Engine"]
            ROUTER["solidcraft-kernel (Router & API)"]
            SOLIDCORE["solidcore-ops (Clean-Room B-Rep Kernel)"]
            RECORD["solidcore-record (Brep Data Format)"]
        end
    end

    TANIT_APP --> FFI_BRIDGE
    TANIT_UI --> FFI_BRIDGE
    FFI_BRIDGE --> CMD_ENGINE
    CMD_ENGINE --> DOC_ENGINE
    DOC_ENGINE --> SKETCH_SOLVER
    DOC_ENGINE --> ROUTER
    ROUTER --> SOLIDCORE
    SOLIDCORE --> RECORD
```
