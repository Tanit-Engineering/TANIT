# 19. Developer Cookbook: How to Extend SolidCraft

This chapter provides step-by-step engineering recipes for adding new functionality to SolidCraft.

---

## Recipe 1: How to Add a New Parametric Modeling Feature

To add a new parametric feature (e.g., a "Slot" feature or a "Pyramid" primitive):

### Step 1: Define `OpKind` in `crates/kernel-api/src/lib.rs`
If the feature requires a new low-level kernel operation, add a variant to `OpKind`:
```rust
pub enum OpKind {
    // ...
    Pyramid,
}
```

### Step 2: Implement Kernel Router Function in `crates/kernel/src/lib.rs`
Add the router function dispatching to `solidcore`:
```rust
pub fn pyramid(base: Vec2, height: f64) -> Result<Exported> {
    match which(OpKind::Pyramid) {
        Which::Solidcore => solidcraft_kernel_solidcore::pyramid(base, height),
        Which::Stub => Err(KernelError::Unsupported("pyramid in stub".into())),
    }
}
```

### Step 3: Add `FeatureKind` Variant in `crates/doc/src/document.rs`
Register the new feature variant in the document model:
```rust
pub enum FeatureKind {
    // ...
    Pyramid { base_x: Expr, base_y: Expr, height: Expr },
}
```

### Step 4: Implement Evaluation in `crates/doc/src/eval.rs`
Add evaluation logic inside `eval_feature()`:
```rust
FeatureKind::Pyramid { base_x, base_y, height } => {
    let bx = eval_expr(base_x, ctx)?;
    let by = eval_expr(base_y, ctx)?;
    let h = eval_expr(height, ctx)?;
    let body = solidcraft_kernel::pyramid(Vec2::new(bx, by), h)?;
    Ok(FeatureResult::Body(body))
}
```

### Step 5: Register Engine Command in `crates/engine/src/cmd/`
Define the command schema and handler:
```rust
pub fn register_pyramid_cmd(registry: &mut CommandRegistry) {
    registry.register(CommandSpec {
        name: "solid.pyramid",
        label: "Pyramid",
        description: "Creates a parametric pyramid solid",
        category: CommandCategory::Solid,
        parameters_schema: schemars::schema_for!(PyramidParams),
        returns_schema: schemars::schema_for!(FeatureId),
        handler: handle_pyramid,
    });
}
```

### Step 6: Create egui Tool Dialog in `crates/ui-egui/src/dialogs/`
Create `dialogs_pyramid.rs` to render parameter input sliders and dispatch the command.

---

## Recipe 2: How to Add a New 2D Sketch Constraint

To add a new geometric constraint to the 2D sketcher (`solidcraft-sketch`):

1. **Add Variant to `ConstraintKind` (`crates/sketch/src/model.rs`):**
   ```rust
   pub enum ConstraintKind {
       // ...
       PointOnCircle(usize, usize), // (Point index, Circle curve index)
   }
   ```
2. **Implement Residual Function (`crates/sketch/src/solver.rs`):**
   Add a residual evaluator inside `constraint_residual()`:
   ```rust
   ConstraintKind::PointOnCircle(p_idx, c_idx) => {
       let p = get_point(points, *p_idx);
       let c = get_circle(curves, *c_idx);
       let dist = (p - c.center).length();
       vec![dist - c.radius]
   }
   ```
3. **Add Constructive Seed Handling (`crates/sketch/src/construct.rs`):**
   Implement analytical seed placement to prevent flipping during initial layout.
4. **Add UI Interaction & Icons (`crates/ui-egui/src/sketch_tools.rs`):**
   Bind toolbar action to append the new constraint to `sketch.constraints`.
