# 12. Feature & Parametric Modeling Engine

## 1. Parametric Timeline & Dependency DAG (`eval.rs`)

The core modeling engine of SolidCraft (`crates/doc/src/eval.rs`) evaluates a sequential timeline of parametric features. Features depend on earlier features, sketches, user parameters, or topological references, forming a Directed Acyclic Graph (DAG).

```text
  [User Param: L=100.0]        [User Param: D=20.0]
           |                            |
           v                            v
  [Feature 1: Sketch1] --------> [Feature 2: Extrude1 (depth=L)]
                                        |
                                        v
                                 [Feature 3: Hole1 (dia=D)]
                                        |
                                        v
                                 [Feature 4: Fillet1 (r=2.0)]
```

---

## 2. Feature Timeline Structure (`Feature`)

A `Document` maintains an ordered `Vec<Feature>` timeline. Each feature is represented by a `Feature` struct (`crates/doc/src/document.rs`):

```rust
pub struct Feature {
    pub id: FeatureId,
    pub name: FeatureName,
    pub kind: FeatureKind,
    pub suppressed: bool,
    pub parameters: Vec<ParamRow>,
    // ... persistent reference maps & execution status
}
```

### Feature Kinds (`FeatureKind`)
- `Sketch`: 2D planar sketch definition & solver state.
- `Extrude`: Linear extrusion of 2D profiles (Solid or Sheet).
- `Revolve`: Rotational revolution around an axis.
- `Fillet` / `Chamfer`: Edge/vertex blends and chamfers.
- `Shell`: Hollowing solids with uniform/variable wall thickness.
- `Hole`: Hole wizard (simple, tapped, counterbore, countersink).
- `Pattern`: Linear, circular, or sketch-driven feature/body arrays.
- `SheetMetal`: Flanges, bends, unbend, and flat patterns.
- `Import`: Imported STEP/STL geometry insertion.

---

## 3. Incremental Recomputation Algorithm (`eval.rs`)

To achieve real-time parametric performance, SolidCraft evaluates the timeline incrementally using `EvalCache`:

```text
[Feature Timeline Edit (e.g., Edit Feature 2 depth)]
                          |
                          v
[1. Mark Downstream Dirty] -> Flags Feature 2, 3, 4 as dirty; Features 0 & 1 remain clean
                          |
                          v
[2. Cache Lookup (`EvalCache`)] -> Reuses cached B-Rep solid from Feature 1
                          |
                          v
[3. Parameter Evaluation (`expr.rs`)] -> Evaluates mathematical expressions for Feature 2
                          |
                          v
[4. Topological Reference Binding] -> Resolves persistent face/edge names (`persistent_name.rs`)
                          |
                          v
[5. Kernel Call] -> Calls `solidcraft_kernel::extrude()`, `fillet()`, etc.
                          |
                          v
[6. Cache Update & Continuation] -> Caches Feature 2 result & proceeds to Feature 3
```

---

## 4. Parametric Expression Engine (`expr.rs`)

Parameters can be literal numbers or mathematical expressions:

- **Expression Types (`Expr`):** Supports operators (`+`, `-`, `*`, `/`, `^`), functions (`sin`, `cos`, `tan`, `sqrt`, `abs`, `min`, `max`), and references to user variables (e.g., `Length / 2 + 5.0`).
- **Dependency Sorting:** Automatically resolves dependency cycles using topological sorting. Cycles produce typed `DocError::Expr("circular dependency")` errors.
