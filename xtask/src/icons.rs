//! TANIT icon pack and mapping validation.
use std::path::Path;
use std::process::Command;

const MINIMUM: &str = "3.11";
const VERSION_CHECK: &str = "import sys; sys.exit(0 if sys.version_info >= (3, 11) else 1)";

fn candidates() -> &'static [&'static [&'static str]] {
    if cfg!(windows) { &[&["python3"], &["python"], &["py", "-3"]] } else { &[&["python3"]] }
}

fn choose<'a>(candidates: &[&'a [&'a str]], works: impl Fn(&[&str]) -> bool) -> Option<&'a [&'a str]> {
    candidates.iter().copied().find(|candidate| works(candidate))
}

fn runs_new_enough(candidate: &[&str]) -> bool {
    let Some((program, prefix)) = candidate.split_first() else { return false };
    Command::new(program).args(prefix).args(["-c", VERSION_CHECK]).output().is_ok_and(|out| out.status.success())
}

pub(crate) fn python() -> Result<&'static [&'static str], String> {
    choose(candidates(), runs_new_enough).ok_or_else(|| {
        let tried: Vec<String> = candidates().iter().map(|c| c.join(" ")).collect();
        format!("the repository's tools need Python {MINIMUM}+, but none of these started one: {}", tried.join(", "))
    })
}

pub fn run(root: &Path) -> Result<(), String> {
    let tanit_dir = root.join("crates/look/icons/tanit");
    let index_path = tanit_dir.join("index.csv");
    let mapping_path = tanit_dir.join("mapping.toml");
    let alias_path = tanit_dir.join("asset_aliases.toml");

    if !index_path.is_file() {
        return Err(format!("missing index.csv at {}", index_path.display()));
    }
    if !mapping_path.is_file() {
        return Err(format!("missing mapping.toml at {}", mapping_path.display()));
    }
    if !alias_path.is_file() {
        return Err(format!("missing asset_aliases.toml at {}", alias_path.display()));
    }

    let mapping_text = std::fs::read_to_string(&mapping_path).map_err(|e| e.to_string())?;
    let _mapping: toml::Table = mapping_text.parse().map_err(|e| format!("mapping.toml: {e}"))?;

    let alias_text = std::fs::read_to_string(&alias_path).map_err(|e| e.to_string())?;
    let _aliases: toml::Table = alias_text.parse().map_err(|e| format!("asset_aliases.toml: {e}"))?;

    let index_text = std::fs::read_to_string(&index_path).map_err(|e| e.to_string())?;
    let source_aliases = _aliases.get("source").and_then(toml::Value::as_table);

    for (i, line) in index_text.lines().enumerate() {
        if i == 0 || line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(',').collect();
        if parts.is_empty() {
            return Err(format!("index.csv:{}: empty line", i + 1));
        }
        let svg_id = parts[0].trim_matches('"');
        let source_relative = source_aliases
            .and_then(|t| t.get(svg_id))
            .and_then(toml::Value::as_str)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("crates/look/icons/tanit").join(svg_id));

        let full_path = root.join(&source_relative);
        if !full_path.is_file() {
            let alt_path = tanit_dir.join(svg_id);
            if !alt_path.is_file() {
                return Err(format!("index.csv:{}: referenced icon SVG not found: {svg_id}", i + 1));
            }
        }
    }

    println!("TANIT icon pack validation passed successfully.");
    Ok(())
}
