//! Exact spline restrictions over borrowed homogeneous record data: moved to tanitcore-nurbs
//! (`tanitcore_nurbs::parameter_line`), which this path re-exports.
#[doc = "moved to tanitcore-nurbs"]
pub use tanitcore_nurbs::parameter_line::{
    basis_bezier, extract, restrict_row, split_basis, Error,
};
