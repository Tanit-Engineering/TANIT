#![forbid(unsafe_code)]

#[path = "../tanit-cli/build_stamp.rs"]
mod build_stamp;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    build_stamp::stamp();
    let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/app/windows/exports/tanit-executable.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../Cargo.toml");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
    if std::env::var("CARGO_CFG_TARGET_OS")? != "windows" {
        return Ok(());
    }
    if std::env::var("CARGO_CFG_TARGET_ENV")? == "msvc" {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:opengl32.dll");
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").ok_or("missing OUT_DIR")?);
    let copy = out.join("tanit.ico");
    std::fs::copy(&icon, &copy)?;
    let rc = out.join("tanit.rc");
    let icon_line = format!("1 ICON \"{}\"\n", copy.display().to_string().replace('\\', "/"));
    let version = std::env::var("TANIT_VERSION").unwrap_or_else(|_| std::env::var("CARGO_PKG_VERSION").unwrap_or_default());
    std::fs::write(&rc, format!("{icon_line}{}", version_resource(&version)))?;
    embed_resource::compile_for(&rc, ["tanit"], embed_resource::NONE).manifest_required()?;
    Ok(())
}

fn version_resource(version: &str) -> String {
    let (major, minor, patch) = match version {
        "vAlpha1.0" | "1.0.0-alpha" | "1.0-alpha" => (1, 0, 0),
        "vAlpha1.5" | "1.5.0-alpha" | "1.5-alpha" => (1, 5, 0),
        _ => (1, 0, 0),
    };
    let display_ver = match version {
        "1.0.0-alpha" | "1.0-alpha" => "Alpha1.0",
        "1.5.0-alpha" | "1.5-alpha" => "Alpha1.5",
        other => other.trim_start_matches('v'),
    };
    format!(
        "1 VERSIONINFO\nFILEVERSION {major},{minor},{patch},0\nPRODUCTVERSION {major},{minor},{patch},0\nFILEOS 0x40004\nFILETYPE 0x1\n{{\nBLOCK \"StringFileInfo\"\n{{\nBLOCK \"040904B0\"\n{{\nVALUE \"CompanyName\", \"TANIT contributors\"\nVALUE \"FileDescription\", \"TANIT, parametric 3D CAD\"\nVALUE \"FileVersion\", \"{display_ver}\"\nVALUE \"InternalName\", \"tanit\"\nVALUE \"OriginalFilename\", \"tanit.exe\"\nVALUE \"ProductName\", \"TANIT\"\nVALUE \"ProductVersion\", \"{display_ver}\"\n}}\n}}\nBLOCK \"VarFileInfo\"\n{{\nVALUE \"Translation\", 0x0409, 1200\n}}\n}}\n"
    )
}
