# Viewport & GPU Rendering Pipeline Architecture

```mermaid
flowchart TD
    subgraph Input ["Mesh Data Input"]
        BREP["B-Rep Geometry"] --> TESSELLATION["solidcore-tess (Mesher)"]
        TESSELLATION --> CAD_MESH["cad-mesh (TessPlan & DisplayPlan)"]
    end

    subgraph GPU_Buffers ["GPU Buffer Allocation (solidcraft-gpu)"]
        CAD_MESH --> V_BUF["Vertex Buffer (Positions, Normals, UVs)"]
        CAD_MESH --> I_BUF["Index Buffer (Triangles & Edges)"]
        UNIFORM["Camera & Light Uniforms"] --> U_BUF["Uniform Buffer"]
    end

    subgraph Passes ["Viewport Pass Pipeline (solidcraft-viewport-gpu)"]
        V_BUF --> PASS_OPAQUE["1. Opaque PBR Shading Pass (WGSL Shader)"]
        U_BUF --> PASS_OPAQUE
        
        PASS_OPAQUE --> PASS_TRANSMISSION["2. Transmission / Glass Refraction Pass"]
        PASS_TRANSMISSION --> PASS_EDGE["3. Sharp Edge & Silhouette Outline Pass"]
        PASS_EDGE --> PASS_STENCIL["4. Selection & Hover Stencil Highlight Pass"]
        PASS_STENCIL --> PASS_OVERLAY["5. UI & 3D Grid Overlay Pass"]
    end

    subgraph Output ["Target Surface"]
        PASS_OVERLAY --> CANVAS["wgpu Viewport Texture Canvas (egui)"]
    end
```
