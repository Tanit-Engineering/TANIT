# 07. 2D Sketcher Subsystem

## 1. Sketch Representation (`Sketch`)

The `solidcraft-sketch` crate (`crates/sketch/src/model.rs`) implements the 2D sketcher. A `Sketch` object represents 2D geometric entities, constraints, and dimensions on a 2D planar coordinate system:

```rust
pub struct Sketch {
    pub points: Vec<SPoint>,
    pub curves: Vec<Curve>,
    pub constraints: Vec<Constraint>,
    pub groups: Vec<SketchGroup>,
    // ... metadata & solver parameters
}
```

---

## 2. Sketch Primitive Entities

### 2.1 Points (`SPoint`)
Each 2D sketch point (`SPoint`) holds Cartesian coordinates `(x, y)` in sketch-plane space, solver state (fixed, free, driven), and identification flags.

### 2.2 Curves (`Curve`)
A 2D curve entity (`Curve`) references point indices and defines geometric primitives via `CurveKind`:

| `CurveKind` Variant | Description | Parameters & Point References |
|---|---|---|
| `Line` | Straight 2D line segment | Start point `p1`, end point `p2` |
| `Arc` | Circular arc segment | Center point `center`, start point `p1`, end point `p2` |
| `Circle` | Full 2D circle | Center point `center`, radius point `rim` (or explicit radius) |
| `Ellipse` | Full or partial 2D ellipse | Center point `center`, major axis point, minor axis length |
| `Spline` | B-Spline / Bezier curve | Control points array, knot vector, degree |
| `Conic` | Conic section (parabola, hyperbola) | Start point, end point, apex, rho parameter |

---

## 3. Geometric & Dimensional Constraints (`ConstraintKind`)

Sketch relationships are enforced through explicit constraints defined in `model.rs`:

| Constraint Category | `ConstraintKind` Variants | Mathematical Condition Enforced |
|---|---|---|
| **Coincidence** | `Coincident(p1, p2)` | $x_1 - x_2 = 0, \quad y_1 - y_2 = 0$ |
| **Orientation** | `Horizontal(p1, p2)`, `Vertical(p1, p2)` | $y_1 - y_2 = 0$ or $x_1 - x_2 = 0$ |
| **Alignment** | `Parallel(l1, l2)`, `Perpendicular(l1, l2)` | Vector cross-product $= 0$ or dot-product $= 0$ |
| **Tangency** | `Tangent(line, arc)` | Distance from center to line equals radius |
| **Equality** | `EqualLength(l1, l2)`, `EqualRadius(c1, c2)` | Length/radius difference $= 0$ |
| **Symmetry** | `Symmetric(p1, p2, axis)` | $p_1, p_2$ equidistant across `axis` |
| **Dimensional** | `Distance(p1, p2, d)` | $(x_1-x_2)^2 + (y_1-y_2)^2 - d^2 = 0$ |
| **Angular** | `Angle(l1, l2, angle)` | Angle between line direction vectors equals `angle` |
| **Radial** | `Radius(c, r)`, `Diameter(c, d)` | Circle radius equals $r$ or $d/2$ |

---

## 4. Profile Extraction & Closed Region Detection (`profiles.rs`)

To feed features like Extrude and Revolve, the 2D sketcher must find closed profile loops from intersecting curves:

1. **Intersection Computation (`shape.rs`):** Intersects all curves in the sketch to split lines/arcs into atomic sub-segments.
2. **Graph Construction (`profiles.rs`):** Builds a planar graph where vertices are intersection points and edges are atomic sub-curves.
3. **Planar Face Discovery:** Runs minimum-cycle planar face search (`find_profiles`) to extract enclosed 2D regions.
4. **Hole & Island Nesting (`without_text_counters`):** Analyzes region containment to determine inner hole loops vs outer boundary profiles.
5. **Region Output:** Returns `Profile` objects containing boundary loops suitable for planar region extrusion (`ExtrudePlanarRegions`).
