//! The kernel's side of the portable B-rep record ([`tanit_kernel_api::record::brep`]) that geom keeps:
//! splitting a record's edges ([`split_edges`]). Evaluation, exact NURBS forms of analytic geometry
//! and normal sections are the kernel services' (`tanit_kernel_services::brep`; app crates take
//! them as `tanit_kernel::services::brep`, docs/design/kernel-layer.md §12 step 6). The record
//! itself is data: see TANIT's docs/native-brep.md.

mod split;
pub use split::split_edges;
