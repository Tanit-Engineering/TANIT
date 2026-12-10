# 13. Document & Data Model

## 1. Document Architecture (`Document`)

The `Document` struct in `crates/doc/src/document.rs` represents a complete SolidCraft design, encompassing user parameters, features, bodies, assemblies, technical drawings, and materials:

```rust
pub struct Document {
    pub metadata: Metadata,
    pub params: Vec<ParamUser>,
    pub features: Vec<Feature>,
    pub bodies: Vec<Body>,
    pub occurrences: Vec<Occurrence>,
    pub appearance_pack: AppearancePack,
    // ... drawing sheets, materials, BOM configurations
}
```

---

## 2. Body & Geometry Ownership (`Body`)

A `Document` can contain multiple solid bodies, sheet bodies, or mesh bodies:

- **Solid Body:** Exact closed 3D B-Rep manifold solid (`Brep` record).
- **Sheet Body:** Open 3D B-Rep surface shell.
- **Mesh Body:** Tessellated triangle mesh (imported STL/OBJ/3MF or scan point cloud).
- **Body Identification:** Every body has a unique `BodyId`, human-readable `BodyName` (e.g., `"Body 1"`), visual appearance properties (color, material, opacity), and display mesh level-of-detail cache.

---

## 3. Assembly & Occurrence Tree (`Occurrence`)

SolidCraft supports multi-component assemblies within a document or across external linked documents using an occurrence tree (`assembly.rs`):

```text
[Document: Root Assembly]
       |
       +---> [Occurrence 1: Sub-Assembly A] (Transform Matrix M1)
       |           |
       |           +---> [Occurrence 1.1: Part X] (Transform Matrix M1.1)
       |
       +---> [Occurrence 2: Part Y] (Transform Matrix M2)
```

- **Transform Matrix (`Mat`):** $4 \times 4$ rigid affine transformation matrix specifying global position, rotation, and placement depth.
- **Assembly Joints (`joints.rs`):** Defines kinematic constraints between component occurrences (Rigid, Revolute, Slider, Cylindrical, Spherical, Planar).

---

## 4. Parameters & Units (`ParamUser`, `display_units.rs`)

- **User Parameters:** Custom named variables defined by the user (e.g., `wall_thickness = 2.5 mm`).
- **Driven Parameters:** Values computed dynamically from geometry queries (e.g., distance between two faces, mass properties, or bounding box dimensions).
- **Unit System (`display_units.rs`):** All internal backend calculations use metric SI units (meters, kilograms, radians). Display units (mm, cm, in, ft, deg) are converted at the UI presentation boundary.
