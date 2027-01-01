//! Simulation study extensions for CFD (`cfd_settings`, fluid properties, and flow boundary
//! conditions), OpenCourant explicit dynamic FEA (`explicit_settings` for crash, impact, and
//! explosion/blast events, plus dynamic boundary/load kinds and `time_history` samples), and
//! per-body selection/geometry tracking (`CadBodyLink::included`, `CadBodyLink::geometry_hash`).
//! Older designs without these fields open with default CFD and OpenCourant settings (`included`
//! defaults to `true`, `geometry_hash` to `0`). The last release opens a design with these fields
//! with a warning about the newer format number and keeps what it cannot read (`crates/doc/src/newer_file.rs`).
