//! Native CAD animation workspace data (`animations`: sequences, tracks, keyframes, camera
//! paths, explosion configurations, and per-sequence export defaults) saved inside `.tn` files.
//! Older designs without this field open with an empty `AnimationDocument`. The last release
//! opens a design with this field with a warning about the newer format number and keeps what
//! it cannot read (`crates/doc/src/newer_file.rs`).
