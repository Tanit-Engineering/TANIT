# Icon Migration Audit Report

This report summarizes the audit of icon usage across the TANIT / TANIT codebase, verifying the migration of custom TANIT masters to official TANIT SVG vector assets, and documenting preserved exceptions.

## Summary of Fixes & Migrations

1. **Vertex Chamfer Icon (`vcham`)**:
   - **Issue**: Previously missing from `mapping.toml` and displaying a placeholder/fallback in the UI dropdown panel.
   - **Fix**: Added `"vcham" = "cad/design/model/modify/edges/vertex-chamfer.svg"` to `mapping.toml` and registered `vcham` in `requested_icons.txt`.

2. **Plane Construction Icon (`plane_auto`)**:
   - **Issue**: The automatic construction plane command (`construct.plane`) was preserved under legacy TANIT artwork (`plane_auto.svg`).
   - **Fix**: Migrated `"plane_auto"` from `[preserve]` to `[map]` in `mapping.toml`, linking it directly to `cad/design/model/construct/planes/plane.svg`.

## Icon Audit Findings & Preservation Rationale

The remaining items in `mapping.toml` under `[preserve]` fall into well-defined categories where legacy TANIT artwork is retained intentionally:

- **Shared Multi-Purpose UI Actions**: Icons like `paste`, `edit`, `delete`, and `export` that serve across multiple contexts (clipboard, text, geometry, files) where TANIT only provides narrow domain-specific variants.
- **Viewport & Rendering Modes**: Special rendering modes (`ambient_occlusion`, `render_image`, `render_scene`, `render_pick_up`) not explicitly covered by separate standalone assets in the base TANIT icon set.
- **Browser & Tree Object Kinds**: Specific object state markers in the browser tree (`mesh_body`, `feature_group`) retained for visual consistency with hierarchical UI trees.
- **Selection & Tool Variants**: Minor sketch/selection modifier variants (`select_faces_edges`, `arc_slot`, `polygon_edge`, etc.) where exact semantic disambiguation requires retaining the precise legacy drawing.

## Verification
- All icon tests (`icon_audit`) and build scripts successfully validate the asset registry and mapping constraints.
