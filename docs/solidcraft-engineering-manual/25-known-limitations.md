# 25. Known Limitations & Edge Cases

## 1. Topological Naming Limitations

Like all parametric CAD systems, SolidCraft faces the classic **Topological Naming Problem**:

- **Problem Statement:** When an upstream feature's topology changes dramatically (e.g., editing Sketch 1 to change a rectangle profile into an 8-sided octagon), existing face and edge indices change.
- **Current Behavior:** Downstream features (like Fillet 1) that referenced `FaceId(3)` may fail to resolve their original reference, producing a typed `DocError::Reselect` warning.
- **Mitigation:** The persistent naming subsystem (`persistent_name.rs`, `face_anchor.rs`) uses geometric signature matching (face normal, centroid, area) to re-bind stale selections automatically whenever possible.

---

## 2. Geometric Kernel Precision Boundaries

- **Tolerance Floor ($10^{-7}$ m / $0.1\ \mu\text{m}$):** SolidCore operates with a standard geometric tolerance threshold of $10^{-7}$ meters. Features or intersections smaller than this limit are treated as coincident points/edges to prevent numerical instability.
- **Micro-Geometry Refusals:** Operations creating features smaller than $0.1\ \mu\text{m}$ (or Fillet radii smaller than $0.001\ \text{mm}$) return `BackendError::NoRoom` or `BackendError::TooLarge` with suggested valid bounds.

---

## 3. 2D Sketch Solver Capacity Bounds

To guarantee real-time interactive solving and prevent memory exhaustion, `solidcraft-sketch` defines hard ceiling limits (`crates/sketch/src/model.rs`):

| Resource Parameter | Ceiling Limit | Description |
|---|---|---|
| `CEILING_POINTS` | 10,000 | Maximum SPoint entities per sketch |
| `CEILING_CURVES` | 10,000 | Maximum Curve entities per sketch |
| `CEILING_CONSTRAINTS` | 10,000 | Maximum active constraints per sketch |
| `MAX_COMPONENT_VARS` | 500 | Maximum free variables per connected solver component |

Sketches exceeding these limits return `SketchError::LimitExceeded` and suggest breaking the sketch down into multiple simpler features.
