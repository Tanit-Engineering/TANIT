//! The commit and the UTC build date a program reports (Help › About, crash reports, `version`,
//! the import caches' key), stamped into the program's own crate. The library crates below it
//! (io, ui-egui) take them at start-up (`set_source_commit`, `help::set_build`), so a new commit
//! rebuilds only the program, not io and every crate above it. Shared by the CLI's and the web
//! app's build scripts (the desktop app takes the CLI's).
//!
//! - `TANIT_COMMIT`: the full commit, `"unknown"` without Git (a source archive).
//! - `TANIT_SHORT_COMMIT`: the short commit, with `+` when the tree had uncommitted changes.
//! - `TANIT_BUILD_DATE`: `YYYY-MM-DD`, UTC.

use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

/// Days since 1970-01-01 to a civil date (proleptic Gregorian).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub fn stamp() {
    let crate_dir = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    // Only this repository's own history: a packaged crate unpacked inside some other repository
    // must not report that repository's commit.
    let has_git = crate_dir.join("../../.git").exists();
    let ask = |args: &[&str]| has_git.then(|| git(&crate_dir, args)).flatten();
    let commit = ask(&["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let short = ask(&["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let dirty = ask(&["status", "--porcelain", "--untracked-files=no"]).is_some();
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (y, m, d) = civil(secs.div_euclid(86_400));

    let cargo_version = env!("CARGO_PKG_VERSION");
    let fallback_version = match cargo_version {
        "1.0.0-alpha" | "1.0-alpha" => "Alpha1.0",
        "1.5.0-alpha" | "1.5-alpha" => "Alpha1.5",
        "3.5.0-bravo" | "3.5-bravo" => "Bravo3.5",
        _ => "Alpha1.0",
    };

    let _git_version = ask(&["describe", "--tags", "--match", "v*"]).unwrap_or_else(|| fallback_version.into());
    let tanit_version = std::env::var("TANIT_VERSION").ok().filter(|v| !v.trim().is_empty()).unwrap_or(fallback_version.to_string());

    let is_stable = tanit_version.ends_with("1.0");
    let stability_status = if is_stable { "STABLE" } else { "UNSTABLE — NOT FOR PRODUCTION" };

    println!("cargo:rustc-env=TANIT_VERSION={tanit_version}");
    println!("cargo:rustc-env=TANIT_STABILITY_STATUS={stability_status}");
    println!("cargo:rustc-env=TANIT_UPSTREAM_VERSION=TANIT {tanit_version}, solidcore v1.0.0");
    println!("cargo:rustc-env=TANIT_COMMIT={commit}");
    println!("cargo:rustc-env=TANIT_SHORT_COMMIT={short}{}", if dirty { "+" } else { "" });
    println!("cargo:rustc-env=TANIT_BUILD_DATE={y:04}-{m:02}-{d:02}");
    // A new commit in this checkout (or worktree) restamps the program.
    if let Some(dir) = ask(&["rev-parse", "--git-dir"]) {
        println!("cargo:rerun-if-changed={}", crate_dir.join(dir).join("logs/HEAD").display());
    }
}
