# CAD Geometry Modeling Pipeline

```mermaid
sequenceDiagram
    autonumber
    actor User
    participant UI as solidcraft-ui-egui
    participant Engine as solidcraft-engine
    participant Doc as solidcraft-doc (DAG Eval)
    participant Sketch as solidcraft-sketch
    participant Router as solidcraft-kernel
    participant SolidCore as solidcore-ops
    participant Tess as solidcore-tess
    participant Viewport as solidcraft-viewport-gpu

    User->>UI: Clicks "Extrude" Tool (Depth=25mm)
    UI->>Engine: Session::execute("solid.extrude", {depth: 25.0})
    Engine->>Engine: Validate params via CommandSpec & schema
    Engine->>Doc: Append FeatureKind::Extrude to Document
    Doc->>Doc: Mark downstream DAG dirty & check EvalCache
    Doc->>Sketch: Evaluate profile loops (profiles.rs)
    Sketch-->>Doc: Return closed Region2 boundary loops
    Doc->>Router: solidcraft_kernel::extrude(regions, depth)
    Router->>Router: which(OpKind::Extrude) -> Which::Solidcore
    Router->>SolidCore: Solidcore::extrude(profile, depth)
    SolidCore->>SolidCore: Generate B-Rep solid & update History
    SolidCore-->>Router: Return Brep record & History
    Router-->>Doc: Return Exported body
    Doc->>Tess: solidcore-tess::tessellate(Brep, tolerance)
    Tess-->>Doc: Return DisplayPlan & triangle Mesh
    Doc-->>Engine: Update Document state & cache
    Engine->>Viewport: Upload Mesh vertex/index buffers to GPU
    Viewport-->>User: Render updated 3D shaded model in Viewport
```
