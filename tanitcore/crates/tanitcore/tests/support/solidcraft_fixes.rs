//! TANIT's fix preset (`core::fixes()` in TANIT's `crates/smlib/src/core.rs`): every
//! `UpstreamFixes` flag on. A fix that is broken is fixed or removed in solidcore, never held
//! off in TANIT.
//!
//! Other crates' tests include this file by path (`#[path]`), each using part of it.
#![allow(dead_code)] // a test helper

use tanitcore::kernel::UpstreamFixes;

/// Every `UpstreamFixes` flag on, as TANIT runs.
pub fn tanit_fixes() -> UpstreamFixes {
    UpstreamFixes::all()
}

/// The names of the flags [`tanit_fixes`] turns on, sorted by name (as
/// `UpstreamFixes::NAMES`).
pub fn tanit_fix_names() -> Vec<&'static str> {
    tanit_fixes()
        .flags()
        .filter(|&(_, on)| on)
        .map(|(name, _)| name)
        .collect()
}
