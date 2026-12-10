# 06. Topology Kernel & SolidCore

## 1. Topological Data Model (`Brep`)

The fundamental data structure representing exact 3D solid and surface geometry in SolidCraft is the `Brep` (Boundary Representation) record defined in `solidcore/crates/solidcore-record/src/brep/brep.rs`.

```text
+-------------------------------------------------------------------+
|                            SOLID (Brep)                           |
+-------------------------------------------------------------------+
                                  | 1:N
                                  v
+-------------------------------------------------------------------+
|                            SHELL (Shell)                          |
+-------------------------------------------------------------------+
                                  | 1:N
                                  v
+-------------------------------------------------------------------+
|                            FACE (Face)                            |
|  - Surface Geometry (Plane, Cylinder, Sphere, Torus, NURBS)       |
|  - Orientation (Same / Opposite)                                  |
+-------------------------------------------------------------------+
                                  | 1:N
                                  v
+-------------------------------------------------------------------+
|                            WIRE (Wire)                            |
|  - Outer Loop & Inner Hole Loops                                  |
+-------------------------------------------------------------------+
                                  | 1:N
                                  v
+-------------------------------------------------------------------+
|                            EDGE (Edge)                            |
|  - 3D Curve Geometry (Line, Circle, Ellipse, B-Spline)            |
|  - Parameter Range [t_min, t_max] & Tolerance                     |
+-------------------------------------------------------------------+
                                  | 2:1
                                  v
+-------------------------------------------------------------------+
|                           VERTEX (Vertex)                         |
|  - 3D Point Coordinates (Point3) & Position Tolerance             |
+-------------------------------------------------------------------+
```

---

## 2. Geometry vs Topology Separation

SolidCore strictly separates geometric definitions from topological connectivity:

- **Geometric Entities:**
  - `Point3`: 3D Cartesian coordinates `(x, y, z)`.
  - `Curve3`: Parametric 3D curve representation (analytical lines, arcs, circles, conics, or B-Splines / NURBS curves).
  - `Surface3`: Parametric 3D surface representation (planes, cylinders, cones, spheres, tori, swept surfaces, or B-Spline / NURBS surfaces).
- **Topological Entities:**
  - `Vertex`: References a 3D point location with a geometric tolerance.
  - `Edge`: References an underlying 3D curve bounded by start and end `Vertex` indices.
  - `Wire`: An ordered closed or open loop of directed edges (`OrientedEdge`).
  - `Face`: A bounded surface patch. References a surface geometry and a list of `Wire` loops (1 outer loop, 0+ inner hole loops).
  - `Shell`: A connected set of faces forming an open sheet or closed solid boundary.
  - `Brep`: The top-level body container holding shells, faces, wires, edges, and vertices.

---

## 3. History & Topological Lineage (`History`)

When a B-Rep operation modifies a body (e.g., cutting a hole through a block), the kernel maintains topological provenance via `solidcore_record::brep::history::History`.

### How History Tracking Works
1. **Face Lineage:** Tracks which original face created, modified, split, or generated new faces.
2. **Edge Lineage:** Tracks edge generation during Boolean intersections or extrusion sweeps.
3. **Persistent Naming (`persistent_name.rs`):** Maps feature-level face/edge picks to persistent topological indices.
4. **Stable Selection Resolution:** If an upstream feature parameter changes (e.g., Extrude depth changes), persistent face names allow downstream features (like Fillet or Chamfer) to re-bind to the correct face indices without user re-selection.
