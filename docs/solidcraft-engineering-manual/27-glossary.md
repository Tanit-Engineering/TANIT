# 27. Glossary of CAD & Architecture Terms

## Terminology Definitions

- **B-Rep (Boundary Representation):** A method for representing 3D solid and surface objects by explicitly defining their topological boundaries (Faces, Wires, Edges, Vertices) and exact underlying mathematical geometry (Planes, Cylinders, NURBS).
- **CSG (Constructive Solid Geometry):** A technique for combining solid bodies using Boolean operations (Union, Difference/Cut, Intersection).
- **NURBS (Non-Uniform Rational B-Spline):** Mathematical representations of 2D curves and 3D surfaces capable of accurately representing both analytical primitives (circles, cones) and freeform organic shapes.
- **DOF (Degrees of Freedom):** The number of independent spatial or geometric variables required to define the state of a system. In the sketcher, unconstrained points have $\text{DOF} = 2$.
- **Levenberg-Marquardt (LM) Solver:** An iterative non-linear least-squares optimization algorithm combining Gradient Descent and Gauss-Newton methods used in SolidCraft's 2D sketch constraint solver.
- **DAG (Directed Acyclic Graph):** A directed graph with no closed loops used by `solidcraft-doc` to model feature dependency hierarchies and guide incremental recomputation.
- **Occurrence:** A spatial instance of a body or sub-assembly component positioned via a $4 \times 4$ rigid affine transformation matrix.
- **Tessellation:** The process of converting exact continuous B-Rep surface geometry into discrete triangle meshes (`Mesh`) for GPU rendering or STL export.
- **PBR (Physically-Based Rendering):** A shading model that simulates real-world optical properties (Albedo, Roughness, Metallic, Index of Refraction, Clear Coat) using physical light interaction equations.
- **WGSL (WebGPU Shading Language):** The native shader language used by `wgpu 30` to execute graphics and compute pipelines on Vulkan, Metal, DirectX 12, or WebGPU backends.
- **MCP (Model Context Protocol):** An open standard protocol allowing AI agent models to query, inspect, and execute SolidCraft CAD commands programmatically.
- **xtask:** A Cargo pattern where project-specific maintenance tasks, code checks, and build automation scripts are written in Rust as workspace crates (`xtask/`).
