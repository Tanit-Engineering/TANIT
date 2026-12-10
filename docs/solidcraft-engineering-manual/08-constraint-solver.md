# 08. Constraint Solver Internals

## 1. Mathematical Formulation & Architecture

The 2D constraint solver in `solidcraft-sketch` (`crates/sketch/src/solver.rs`) is a clean-room, numerical solver designed to solve non-linear systems of geometric constraints.

### Variable Vector ($\mathbf{x}$)
The state vector $\mathbf{x} \in \mathbb{R}^n$ collects all free coordinates of points, circle radii, and angle variables:
$$\mathbf{x} = [x_1, y_1, x_2, y_2, \dots, x_k, y_k, r_1, \dots]^T$$

### Residual Vector ($\mathbf{r}(\mathbf{x})$)
Each active constraint $C_i$ contributes one or more residual equations $r_i(\mathbf{x}) = 0$. The total residual vector is $\mathbf{r}(\mathbf{x}) \in \mathbb{R}^m$. The solver seeks a state vector $\mathbf{x}^*$ that minimizes the sum of squared residuals:
$$\min_{\mathbf{x}} \frac{1}{2} \|\mathbf{r}(\mathbf{x})\|^2 = \min_{\mathbf{x}} \frac{1}{2} \sum_{i=1}^m r_i(\mathbf{x})^2$$

---

## 2. Execution Pipeline

```text
+--------------------------------------------------------------------+
| 1. Connected Component Decomposition (`decompose.rs`)             |
|    - Partition sketch graph into independent constraint clusters   |
+--------------------------------------------------------------------+
                                   |
                                   v
+--------------------------------------------------------------------+
| 2. Constructive Seed Placement (`construct.rs`, `symmetry_seed.rs`)|
|    - Analytically compute initial positions for points pinned by   |
|      circles, lines, and midpoints to preserve branch orientation   |
+--------------------------------------------------------------------+
                                   |
                                   v
+--------------------------------------------------------------------+
| 3. Levenberg-Marquardt Iteration Loop (`solver.rs`)                |
|    - Evaluate residual vector r(x)                                 |
|    - Compute numerical Jacobian matrix J via finite differences   |
|    - Solve normal equations: (J^T J + λ I) Δx = -J^T r            |
|    - Adjust damping parameter λ based on step quality              |
+--------------------------------------------------------------------+
                                   |
                                   v
+--------------------------------------------------------------------+
| 4. Rank Analysis & DOF Evaluation (`solver.rs`)                    |
|    - Perform Gaussian elimination / QR decomposition on Jacobian J |
|    - Calculate Degrees of Freedom: DOF = n - rank(J)              |
|    - Identify overconstrained / underconstrained entities          |
+--------------------------------------------------------------------+
```

---

## 3. The Constructive Seed Step (`construct.rs`)

A critical innovation in SolidCraft's sketch solver is the **constructive seed step**. Pure numerical optimization (like Newton-Raphson or LM) can easily jump across branch cuts or flip geometry when a dimension is edited (e.g., flipping an arc inside-out or mirroring a triangle).

Before numerical iteration begins:
1. Analytical geometric rules (`construct.rs`) compute intersection solutions for point-line, line-circle, and circle-circle pairs.
2. The seed selector chooses the analytical branch that maintains the point orientation and sign relative to the state before the solve.
3. The numerical solver starts iteration from this seed, guaranteeing smooth edits without topological flipping.

---

## 4. Rank Analysis & Degree of Freedom (DOF) Calculation

After convergence (or when requested for UI feedback):
- **Degrees of Freedom:** Calculated as $\text{DOF} = n - \text{rank}(J)$, where $n$ is the number of free variables and $\text{rank}(J)$ is the numerical rank of the Jacobian matrix evaluated using tolerance $\epsilon = 10^{-8}$.
- **Underconstrained Entities:** Indicated in the UI (blue color coding) when points/curves have unconstrained directions ($\text{DOF} > 0$).
- **Fully Constrained Entities:** Indicated in black when $\text{DOF} = 0$.
- **Overconstrained Conflicts:** Detected when redundant constraints cause $m > n$ with linear dependencies in $J$. Conflicting constraints are flagged in red.
