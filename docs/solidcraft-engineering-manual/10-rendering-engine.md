# 10. Rendering Engine Architecture

## 1. Overview & Rendering Pipeline

SolidCraft implements a hybrid graphics architecture in `solidcraft-render` (`crates/render`) and `solidcraft-viewport-gpu` (`crates/viewport-gpu`). It supports both real-time interactive GPU rendering (via `wgpu 30`) and high-fidelity progressive path tracing (CPU/GPU).

```text
+--------------------------------------------------------------------+
| 1. Tessellation & Mesh Upload (`solidcore-tess` -> `cad-mesh`)     |
|    - B-Rep faces tessellated into triangle meshes & edge lines     |
|    - Uploaded to wgpu Vertex & Index Buffers                       |
+--------------------------------------------------------------------+
                                   |
                                   v
+--------------------------------------------------------------------+
| 2. Real-time Interactive GPU Pass (`solidcraft-viewport-gpu`)      |
|    - Opaque PBR Pass (Metallic/Roughness, Normal Maps, Shading)    |
|    - Transmission & Glass Pass (Refraction, Beer's Law Absorption) |
|    - Edge & Silhouette Pass (Sharp BREP edges, Hidden line modes) |
|    - Selection & Hover Overlay Pass (Stencil outline highlights)   |
|    - UI & Grid Overlay Pass (3D Grid, Axis Triad, Gizmos)          |
+--------------------------------------------------------------------+
                                   |
                                   v
+--------------------------------------------------------------------+
| 3. Offline Progressive Path Tracer (`solidcraft-render/src/film.rs`)|
|    - Physically-based path tracing, HDR environment maps           |
|    - Adaptive sampling & denoiser integration                      |
|    - Output PNG/EXR film accumulation                              |
+--------------------------------------------------------------------+
```

---

## 2. PBR Material Model & Shaders (WGSL)

The interactive real-time shader pipeline uses WebGPU Shading Language (WGSL) shaders:

- **Surface Attributes:**
  - Base Color (Albedo) + Alpha Transparency
  - Metallic / Roughness parameters
  - Normal mapping & Bump textures
  - Clear coat & Anisotropic GGX microfacet distribution
  - Physical refraction index ($n$) and absorption coefficient ($\kappa$)
- **Lighting Infrastructure:**
  - Multi-light support (Directional, Point, Spot, HDR Environment Maps)
  - Ambient Occlusion (SSAO) and soft ground shadows

---

## 3. Offscreen Film & Progressive Accumulation (`film.rs`)

For photo-realistic product renders, `solidcraft-render` provides a progressive CPU/GPU path tracer:

- **Film Buffer (`Film`):** Accumulates floating-point radiance values per pixel across frames.
- **Adaptive Sampling (`film_adaptive.rs`):** Dynamically allocates sample rays to high-variance pixel regions (refractive caustics, shadow boundaries) until target noise threshold is reached.
- **Glass Model (`glass_model.rs`):** Full dielectric refraction, Total Internal Reflection (TIR), and dispersion calculations.
- **Export Filters (`film_png.rs`):** Tonemaps HDR linear accumulation buffers into standard sRGB PNG/EXR output images.
