# TANIT SIM Workspace Icons

This document specifies the exact directory structure and canonical SVG filenames required for TANIT's Simulation (SIM) environment tools and workspaces.

All filenames are lowercase kebab-case SVG files without version suffixes.

## Directory Structure

```text
icons/sim/
├── index
├── <tool-slug>.svg
└── workspaces/
    ├── structural.svg
    ├── cfd.svg
    ├── thermal.svg
    ├── em.svg
    ├── multiphysics.svg
    └── post.svg
```

---

## 1. Workspace Icons

Placed in `icons/sim/workspaces/`:

- `structural.svg` — Structural (FEM) Workspace
- `cfd.svg` — CFD (Fluid) Workspace
- `thermal.svg` — Thermal Workspace
- `em.svg` — EM (Electromagnetic) Workspace
- `multiphysics.svg` — Multiphysics / Coupled Workspace
- `post.svg` — Post / Results & Mesh Utilities Workspace

---

## 2. Structural-Specific Tools

Placed in `icons/sim/`:

- `new-analysis.svg` — New Analysis
- `solid-material.svg` — Solid Material
- `non-linear-mechanical-material.svg` — Non-Linear Mechanical Material
- `reinforced-material.svg` — Reinforced Material (Concrete)
- `material-editor.svg` — Material Editor
- `beam-cross-section.svg` — Beam Cross Section
- `beam-rotation.svg` — Beam Rotation
- `shell-plate-thickness.svg` — Shell Plate Thickness
- `plane-multi-point-constraint.svg` — Plane Multi-Point Constraint
- `section-print-feature.svg` — Section Print Feature
- `local-coordinate-system.svg` — Local Coordinate System
- `fixed-bc.svg` — Fixed BC
- `displacement-bc.svg` — Displacement BC
- `rigid-body-constraint.svg` — Rigid Body Constraint
- `contact-constraint.svg` — Contact Constraint
- `tie-constraint.svg` — Tie Constraint
- `spring-bc.svg` — Spring BC
- `force-load.svg` — Force Load
- `pressure-load.svg` — Pressure Load
- `centrifugal-load.svg` — Centrifugal Load
- `gravity-load.svg` — Gravity Load

---

## 3. CFD-Specific Tools

Placed in `icons/sim/`:

- `fluid-material.svg` — Fluid Material
- `fluid-section-for-1d-flow.svg` — Fluid Section for 1D Flow
- `initial-flow-velocity-condition.svg` — Initial Flow Velocity Condition
- `initial-pressure-condition.svg` — Initial Pressure Condition
- `flow-velocity-boundary-condition.svg` — Flow Velocity Boundary Condition
- `flow-equation.svg` — Flow Equation
- `flux-equation.svg` — Flux Equation

---

## 4. Thermal-Specific Tools

Placed in `icons/sim/`:

- `initial-temperature.svg` — Initial Temperature
- `temperature-boundary-condition.svg` — Temperature Boundary Condition
- `heat-flux-load.svg` — Heat Flux Load
- `body-heat-source.svg` — Body Heat Source
- `heat-equation.svg` — Heat Equation

---

## 5. EM-Specific Tools

Placed in `icons/sim/`:

- `electromagnetic-boundary-condition.svg` — Electromagnetic Boundary Condition
- `magnetization-boundary-condition.svg` — Magnetization Boundary Condition
- `current-density-boundary-condition.svg` — Current Density Boundary Condition
- `electric-charge-density.svg` — Electric Charge Density
- `constant-vacuum-permittivity.svg` — Constant Vacuum Permittivity
- `electrostatic-equation.svg` — Electrostatic Equation
- `electricforce-equation.svg` — Electricforce Equation
- `magnetodynamic-equation.svg` — Magnetodynamic Equation
- `magnetodynamic-2d-equation.svg` — Magnetodynamic 2D Equation
- `static-current-equation.svg` — Static Current Equation

---

## 6. Shared Mesh Tools

Placed in `icons/sim/`:

- `mesh-from-shape-by-netgen.svg` — Mesh From Shape by Netgen
- `mesh-from-shape-by-gmsh.svg` — Mesh From Shape by Gmsh
- `mesh-refinement.svg` — Mesh Refinement
- `mesh-group.svg` — Mesh Group
- `gmsh-refinements.svg` — GMSH Refinements
- `distance-based-refinement.svg` — Distance-Based Refinement
- `2d-boundary-layer.svg` — 2D Boundary Layer
- `shape-based-refinement.svg` — Shape-Based Refinement
- `manipulate-refinement.svg` — Manipulate Refinement
- `advanced-refinement-types.svg` — Advanced Refinement Types
- `structured-transfinite-curve.svg` — Structured Transfinite Curve
- `structured-transfinite-surface.svg` — Structured Transfinite Surface
- `structured-transfinite-volume.svg` — Structured Transfinite Volume
- `erase-elements.svg` — Erase Elements
- `fem-mesh-to-mesh.svg` — FEM Mesh to Mesh

---

## 7. Shared Solver Tools

Placed in `icons/sim/`:

- `elasticity-equation.svg` — Elasticity Equation
- `deformation-equation.svg` — Deformation Equation
- `solver-calculix.svg` — Solver CalculiX
- `solver-cfd.svg` — Solver CFD (Computational Fluid Dynamics)
- `solver-mystran.svg` — Solver Mystran
- `solver-z88.svg` — Solver Z88
- `solver-elmer.svg` — Solver Elmer
- `solver-opencourant.svg` — Solver OpenCourant (Explicit Crash, Impact & Blast)
- `solver-job-control.svg` — Solver Job Control
- `run-solver.svg` — Run Solver

---

## 8. Results and Post-Processing Tools

Placed in `icons/sim/`:

- `purge-results.svg` — Purge Results
- `show-result.svg` — Show Result
- `post-pipeline-from-result.svg` — Post Pipeline From Result
- `pipeline-branch.svg` — Pipeline Branch
- `apply-changes-to-pipeline.svg` — Apply Changes to Pipeline
- `warp-filter.svg` — Warp Filter
- `scalar-clip-filter.svg` — Scalar Clip Filter
- `region-clip-filter.svg` — Region Clip Filter
- `contours-filter.svg` — Contours Filter
- `stress-linearization-plot.svg` — Stress Linearization Plot
- `data-at-point-clip-filter.svg` — Data at Point Clip Filter
- `clipping-plane-on-face.svg` — Clipping Plane on Face
- `remove-all-clipping-planes.svg` — Remove All Clipping Planes
- `clear-fem-mesh.svg` — Clear FEM Mesh
- `clear-mesh-groups.svg` — Clear Mesh Groups
- `display-mesh-info.svg` — Display Mesh Info
- `fem-examples.svg` — FEM Examples
- `function-cut-filter.svg` — Function Cut Filter
- `line-clip-filter.svg` — Line Clip Filter
- `calculator-filter.svg` — Calculator Filter
- `glyph-filter.svg` — Glyph Filter
- `plane.svg` — Plane Function Filter
- `sphere.svg` — Sphere Function Filter
- `cylinder.svg` — Cylinder Function Filter
- `box.svg` — Box Function Filter
- `create-lineplot.svg` — Create Lineplot
- `create-histogram.svg` — Create Histogram
- `create-table.svg` — Create Table
