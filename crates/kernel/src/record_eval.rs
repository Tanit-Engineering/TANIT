//! The record's read-only evaluation (kernel-api's [`eval`](tanit_kernel_api::eval)
//! traits): the compiled-in kernel's, or in the stub build
//! [`Unavailable`](tanit_kernel_api::eval::Unavailable), which refuses every request as
//! `EvalRefused::Unavailable`.
use tanit_kernel_api::eval::RecordEval;

/// What evaluates record curves and surfaces in this build.
#[cfg(feature = "solidcore")]
pub type RecordEvaluator = tanit_kernel_solidcore::record_geometry::RecordGeometry;
/// What evaluates record curves and surfaces in this build: nothing, in the stub build.
#[cfg(not(feature = "solidcore"))]
pub type RecordEvaluator = tanit_kernel_api::eval::Unavailable;

/// A record curve ready to evaluate, for callers that keep one.
pub type RecordCurve = <RecordEvaluator as RecordEval>::Curve;
/// A record surface ready to evaluate, for callers that keep one.
pub type RecordSurface = <RecordEvaluator as RecordEval>::Surface;

/// `curve` ready to evaluate, kept as this build's [`RecordCurve`].
pub fn record_curve(curve: &tanit_kernel_api::record::brep::Curve) -> Result<RecordCurve, tanit_kernel_api::eval::EvalRefused> {
    RecordEvaluator::default().curve(curve)
}

/// `surface` ready to evaluate, kept as this build's [`RecordSurface`].
pub fn record_surface(surface: &tanit_kernel_api::record::brep::Surface) -> Result<RecordSurface, tanit_kernel_api::eval::EvalRefused> {
    RecordEvaluator::default().surface(surface)
}

/// What evaluates record curves and surfaces in this build, through kernel-api's eval traits
/// alone. A caller that stores an evaluated curve or surface makes it with [`RecordEvaluator`]
/// and keeps it as [`RecordCurve`] or [`RecordSurface`].
#[must_use]
pub fn record_eval() -> impl RecordEval {
    RecordEvaluator::default()
}
