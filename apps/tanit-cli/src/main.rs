//! The `tanit-cli` program: the CLI in [`tanit_cli::run`].
//!
//! Kept to this one line because the same code also runs from the desktop app on macOS, where the
//! app bundle ships one engine binary under two names (packaging/macos/package.sh).

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    tanit_cli::run()
}

#[cfg(target_arch = "wasm32")]
fn main() -> std::process::ExitCode {
    std::process::ExitCode::FAILURE
}
