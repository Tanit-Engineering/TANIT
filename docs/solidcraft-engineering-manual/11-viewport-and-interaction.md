# 11. Viewport & Interaction Systems

## 1. 3D Viewport Controller (`solidcraft-viewport`)

The 3D Viewport system (`crates/viewport/src/lib.rs`) handles 3D scene display, camera control, object picking, and interactive manipulator gizmos.

```rust
pub struct ViewportState {
    pub camera: Camera,
    pub selection: SelectionSet,
    pub hovered: Option<PickHit>,
    pub gizmos: GizmoState,
    pub display_mode: DisplayMode,
    // ... quiet motion tracking & view orientation
}
```

---

## 2. 3D Camera System (`views.rs`)

- **Projections:** Supports Perspective and Orthographic projection modes, as well as automatic switching to orthographic during 2D sketch editing.
- **Camera Navigation Modes:**
  - Orbit (Turntable / Free Trackball rotation)
  - Pan (Planar camera translation)
  - Zoom (Cursor-centered smooth zoom)
- **Standard View Presets:** Top, Bottom, Front, Back, Left, Right, Isometric, and Look-At-Face normal alignment.

---

## 3. Object Picking & Selection Architecture (`selection.rs`, `view_pick.rs`)

SolidCraft supports precise 3D picking across all CAD topological entity levels:

```text
[Mouse Click (x, y)]
       |
       v
[Raycast Generation] -> Computes 3D ray in world space from camera origin
       |
       v
[BVH / Mesh Intersect] -> Intersects ray against body tessellation bounding volumes
       |
       v
[Exact B-Rep Refinement] -> Queries exact B-Rep face/edge geometry (`solidcraft-kernel`)
       |
       v
[Selection Filter Check] -> Validates entity type (Body, Face, Edge, Vertex, Sketch Curve)
       |
       v
[Selection Set Update] -> Updates active `SelectionSet` & triggers stencil outline highlight
```

- **Selection Contexts:** `SelectionContext` allows filtering selection strictly to planar faces (e.g., when picking a sketch plane), circular edges (e.g., when placing hole centers), or solid bodies (e.g., for assembly movement).

---

## 4. Manipulator Gizmos (`gizmo.rs`, `place_gizmo.rs`)

Interactive 3D transform handles enable direct manipulation of model entities:

- **Translation Gizmo:** 3-axis arrows ($X, Y, Z$) + 3 planar drag handles ($XY, YZ, ZX$).
- **Rotation Gizmo:** 3 orthogonal rotation rings for angular orientation.
- **Dimension Drag Handles:** Dynamic handles overlaid on Extrude depth or Fillet radius arrows, allowing real-time parameter tweaking.

---

## 5. SpaceMouse 6-DOF Controller Integration (`crates/space-mouse`)

SolidCraft natively connects to 3Dconnexion SpaceMouse hardware drivers:
- Reads 6-DOF translation/rotation axis data asynchronously.
- Updates camera transformation matrix smoothly in parallel with standard mouse/keyboard input.
- Respects custom SpaceMouse button mappings for view orientation and tool triggers.
