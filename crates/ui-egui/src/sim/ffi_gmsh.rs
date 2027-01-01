//! Runtime detection for system- or user-installed `libgmsh` and `libnglib` shared libraries.
//!
//! `tanit-ui-egui` enforces `#![forbid(unsafe_code)]` and TANIT's clean-room rules prohibit
//! vendoring GPL/LGPL sources (`gmsh.h`, `nglib.h`). This module performs pure-safe runtime
//! library discovery across `bin/`, `/usr/lib`, `/usr/local/lib`, and `PATH` so the mesher
//! pipeline can report exact installation status and seamlessly fall back to [`super::mesher::CliMeshEngine`]
//! (or [`super::mesher::MockMeshEngine`] when neither library nor executable is installed).

use std::path::{Path, PathBuf};

/// Discovered native meshing library metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedLibrary {
    pub name: &'static str,
    pub path: PathBuf,
}

/// Candidate directory list searched for shared libraries (`libgmsh`, `libnglib`).
fn library_search_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from("bin")];
    #[cfg(unix)]
    {
        dirs.push(PathBuf::from("/usr/lib"));
        dirs.push(PathBuf::from("/usr/lib64"));
        dirs.push(PathBuf::from("/usr/lib/x86_64-linux-gnu"));
        dirs.push(PathBuf::from("/usr/local/lib"));
        dirs.push(PathBuf::from("/opt/homebrew/lib"));
    }
    if let Ok(path_var) = std::env::var("LD_LIBRARY_PATH") {
        dirs.extend(std::env::split_paths(&path_var));
    }
    if let Ok(path_var) = std::env::var("PATH") {
        dirs.extend(std::env::split_paths(&path_var));
    }
    dirs
}

fn find_first_existing(dirs: &[PathBuf], filenames: &[&str], label: &'static str) -> Option<DetectedLibrary> {
    for dir in dirs {
        for filename in filenames {
            let candidate = dir.join(filename);
            if candidate.is_file() {
                return Some(DetectedLibrary { name: label, path: candidate });
            }
        }
    }
    None
}

/// Detect an installed `libgmsh` shared library (`libgmsh.so`, `libgmsh.dylib`, `gmsh.dll`).
pub fn detect_gmsh_library() -> Option<DetectedLibrary> {
    let dirs = library_search_dirs();
    find_first_existing(&dirs, &["libgmsh.so", "libgmsh.so.4", "libgmsh.dylib", "gmsh.dll"], "libgmsh")
}

/// Detect an installed `libnglib` shared library (`libnglib.so`, `libnglib.dylib`, `nglib.dll`).
pub fn detect_nglib_library() -> Option<DetectedLibrary> {
    let dirs = library_search_dirs();
    find_first_existing(&dirs, &["libnglib.so", "libnglib.dylib", "nglib.dll"], "libnglib")
}

/// Return a clean-room status description for a Gmsh STEP mesh request when delegating from the
/// safe UI layer to the CLI subprocess backend.
pub fn describe_gmsh_runtime(step_path: &Path) -> String {
    match detect_gmsh_library() {
        Some(lib) => format!(
            "Detected {} at {} (running via isolated CLI subprocess for #![forbid(unsafe_code)] safety on {}).",
            lib.name,
            lib.path.display(),
            step_path.display()
        ),
        None => "libgmsh shared library not found; falling back to gmsh CLI / Mock mesher.".to_string(),
    }
}

/// Return a clean-room status description for a Netgen STEP mesh request.
pub fn describe_nglib_runtime(step_path: &Path) -> String {
    match detect_nglib_library() {
        Some(lib) => format!(
            "Detected {} at {} (running via isolated CLI subprocess for #![forbid(unsafe_code)] safety on {}).",
            lib.name,
            lib.path.display(),
            step_path.display()
        ),
        None => "libnglib shared library not found; falling back to netgen CLI / Mock mesher.".to_string(),
    }
}
