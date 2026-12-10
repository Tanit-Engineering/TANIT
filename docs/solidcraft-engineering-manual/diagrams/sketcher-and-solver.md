# Sketcher & Constraint Solver Execution Flow

```mermaid
flowchart TD
    Start["1. Sketch Solve Request (solve_after_edit)"] --> Decompose["2. Connected Component Decomposition (decompose.rs)"]
    Decompose --> SubGraph["Partition sketch into independent constraint sub-graphs"]
    
    SubGraph --> ConstructSeed["3. Constructive Seed Placement (construct.rs)"]
    ConstructSeed --> IntersectAnalytic["Analytically compute intersections for circles/lines"]
    IntersectAnalytic --> SelectBranch["Select branch preserving original point orientation & sign"]
    
    SelectBranch --> LMInit["4. Levenberg-Marquardt Optimization (solver.rs)"]
    LMInit --> EvalResidual["Compute residual vector r(x)"]
    EvalResidual --> EvalJacobian["Compute finite-difference Jacobian J"]
    EvalJacobian --> SolveNormal["Solve normal equations: (J^T J + λ I) Δx = -J^T r"]
    
    SolveNormal --> CheckStep{"Step Quality Improved?"}
    CheckStep -- Yes --> AcceptStep["Accept x = x + Δx, decrease λ"]
    CheckStep -- No --> RejectStep["Reject step, increase λ"]
    
    AcceptStep --> Convergence{"Residual ||r(x)|| < 1e-8?"}
    RejectStep --> MaxIter{"Max Iterations Reached?"}
    
    Convergence -- No --> LMInit
    MaxIter -- No --> LMInit
    
    Convergence -- Yes --> RankAnalysis["5. Rank Analysis & DOF Calculation"]
    MaxIter -- Yes --> RankAnalysis
    
    RankAnalysis --> GaussElim["Gaussian elimination on Jacobian J"]
    GaussElim --> CalcDOF["Calculate DOF = n - rank(J)"]
    CalcDOF --> ProfileSearch["6. Closed Region Profile Extraction (profiles.rs)"]
    ProfileSearch --> Done["Return Solved Sketch & Region2 Profiles"]
```
