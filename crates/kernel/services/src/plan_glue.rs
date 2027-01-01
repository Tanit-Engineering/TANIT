//! The plan evaluator's glue: tanitcore-tess's evaluator forms, jets, partials and B-spline limits
//! (tanitcore-nurbs' plan evaluator, on `cad_values::Vec3`, so nothing converts), and the display
//! plan evaluated into a mesh (moved from tanit-geom's `tess` module,
//! docs/design/kernel-layer.md §12 step 6).
/// The display plan as the application holds it: plain data
/// ([`cad_mesh::TessPlan`]), evaluated by tanitcore-tess ([`EvaluateMesh`]).
pub use cad_mesh::TessPlan;
pub use tanitcore_tess::eval::{MAX_EVAL_KNOTS, MAX_EVAL_POINTS, MAX_SPLINE_DEGREE, basis, basis_ders, partials, span_of, uv};
pub use tanitcore_tess::nurbs_derivs;
pub use tanitcore_tess::{EvalCurve, EvalSurface, FacePlan, SurfaceJet};

/// A plan evaluated into TANIT's `Mesh`.
pub trait EvaluateMesh {
    /// The plan's mesh ([`tanitcore_tess::TessPlan::evaluate`]), as TANIT's mesh.
    fn evaluate_mesh(&self) -> tanitcore_tess::Mesh;
}

impl EvaluateMesh for tanitcore_tess::TessPlan {
    fn evaluate_mesh(&self) -> tanitcore_tess::Mesh {
        self.evaluate().0
    }
}

/// Plain data is evaluated as the plan it was made from
/// ([`tanitcore_tess::TessPlan::evaluate_data`]), so the mesh is the same.
impl EvaluateMesh for TessPlan {
    fn evaluate_mesh(&self) -> tanitcore_tess::Mesh {
        tanitcore_tess::TessPlan::evaluate_data(self).0
    }
}
