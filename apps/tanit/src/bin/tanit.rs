//! The `tanit` program: the desktop app in [`tanit::run`].

#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    tanit::run()
}

#[cfg(target_arch = "wasm32")]
fn main() {}
