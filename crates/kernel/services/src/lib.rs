//! Kernel adapter services used by the geometry foundation. These operate on portable
//! values and have no dependency on TANIT bodies or the operation router.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub use tanitcore_ops::eval_surface;
pub use tanitcore_ops::form_cage;
pub use tanitcore_ops::form_curves;
pub use tanitcore_ops::form_fill;
pub use tanitcore_ops::form_match;
pub use tanitcore_ops::form_subdivision;
pub use tanitcore_ops::form_symmetry;
pub use tanitcore_ops::forms_view_queries;
pub use tanitcore_ops::ordered_solve;

/// The record's geometry evaluated (moved from tanit-geom, docs/design/kernel-layer.md §12 step 6).
pub mod brep;
/// The plan evaluator's glue in `cad_values` (moved from tanit-geom's `tess`).
pub mod plan_glue;
