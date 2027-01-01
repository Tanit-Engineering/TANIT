//! # solidcore
//!
//! The kernel's one public crate (`docs/layers.md`): it holds no code, only the re-exports of the
//! crates the kernel is built from, so every `tanitcore::<module>::…` path names the same item
//! wherever the module lives. The kernel's documentation is [`tanitcore_kernel`]'s.
#![forbid(unsafe_code)]

pub use tanitcore_blend::blend;
pub use tanitcore_deform::deform;
pub use tanitcore_develop::develop;
pub use tanitcore_faceted::{faceted_exchange, mesh_reduce};
pub use tanitcore_forms::{
    form_cage, form_curves, form_match, form_pipe, form_subdivision, form_symmetry,
};
pub use tanitcore_hlr::hlr;
pub use tanitcore_kernel::*;
pub use tanitcore_local::{gap_wedge, line_split, vertex_chamfer};
pub use tanitcore_meshfit::mesh_reconstruction;
pub use tanitcore_numerics as numerics;
pub use tanitcore_offset::{offset, topology};
pub use tanitcore_sweep::{prism, sweep};
pub use tanitcore_threads::threads;
