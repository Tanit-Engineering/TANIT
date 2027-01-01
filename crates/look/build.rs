//! Compiles the app's look into tables: TANIT icon sources and mappings, theme colours
//! and palette roles (`icons/tanit`), plus built-in themes. The colour crate owns the shared palette.
// A build script reports to cargo on stderr; nothing else reads it (see print_stderr in Cargo.toml).
#![allow(clippy::print_stderr)]

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if let Err(e) = icon_data() {
        eprintln!("icon data: {e}");
        std::process::exit(1);
    }
    if let Err(e) = builtin_themes() {
        eprintln!("themes: {e}");
        std::process::exit(1);
    }
}

/// Split one CSV record, including quoted fields and escaped quotes. The icon manifest has no
/// multiline fields; malformed records fail the build instead of silently changing assignments.
fn csv_record(line: &str) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut chars = line.chars().peekable();
    let mut quoted = false;
    while let Some(ch) = chars.next() {
        match (ch, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => fields.push(std::mem::take(&mut field)),
            (_, _) => field.push(ch),
        }
    }
    if quoted {
        return Err("unterminated quoted field".into());
    }
    fields.push(field);
    Ok(fields)
}

/// The TANIT SVG sources and mappings, plus the colour crate's palette, compiled into
/// `$OUT_DIR/icon_data.rs` for `icons.rs`.
fn icon_data() -> Result<(), String> {
    use std::fmt::Write as _;
    let manifest = std::env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?;
    let hex = |v: Option<&toml::Value>, what: &str| -> Result<String, String> {
        let s = v.and_then(toml::Value::as_str).ok_or_else(|| format!("{what}: missing hex"))?;
        let ok = s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit());
        if ok { Ok(s.to_ascii_lowercase()) } else { Err(format!("{what}: `{s}` is not #rrggbb")) }
    };
    let rgb = |h: &str| format!("[0x{}, 0x{}, 0x{}]", &h[1..3], &h[3..5], &h[5..7]);
    println!("cargo:rerun-if-changed={}", tanit_color::ICON_PALETTE_PATH);
    let palette = tanit_color::ICON_PALETTE.parse::<toml::Table>().map_err(|e| e.to_string())?;
    let roles = palette.get("roles").and_then(toml::Value::as_table).ok_or("palette.toml: no [roles]")?;
    let names: Vec<&String> = roles.keys().collect();
    let mut out = String::new();
    let _ = writeln!(out, "pub const ROLE_NAMES: &[&str] = &{:?};", names);
    let (mut lights, mut darks, mut light_hex) = (Vec::new(), Vec::new(), Vec::new());
    for (name, role) in roles {
        let l = hex(role.get("light"), &format!("role {name} light"))?;
        let d = hex(role.get("dark"), &format!("role {name} dark"))?;
        lights.push(rgb(&l));
        darks.push(rgb(&d));
        light_hex.push(hex(role.get("source").or_else(|| role.get("light")), &format!("role {name} source"))?);
    }
    let _ = writeln!(out, "pub const ROLE_SOURCE_HEX: &[&str] = &{:?};", light_hex);
    let _ = writeln!(out, "pub const PALETTE: [&[[u8; 3]]; 2] = [&[{}], &[{}]];", lights.join(", "), darks.join(", "));
    let mut accent_names = Vec::new();
    let mut accents = Vec::new();
    if let Some(table) = palette.get("accents").and_then(toml::Value::as_table) {
        for (acc, roles_of) in table {
            let roles_of = roles_of.as_table().ok_or_else(|| format!("accent {acc}: not a table"))?;
            let mut items = Vec::new();
            for (role, v) in roles_of {
                let idx = names.iter().position(|n| *n == role).ok_or_else(|| format!("accent {acc}: unknown role {role}"))?;
                let v = if let Some(link) = v.get("use").and_then(toml::Value::as_str) {
                    roles_of.get(link).ok_or_else(|| format!("accent {acc}: unknown linked role {link}"))?
                } else {
                    v
                };
                let l = hex(v.get("light"), &format!("accent {acc} {role} light"))?;
                let d = hex(v.get("dark"), &format!("accent {acc} {role} dark"))?;
                items.push(format!("({idx}, {}, {})", rgb(&l), rgb(&d)));
            }
            accent_names.push(acc.clone());
            accents.push(format!("&[{}]", items.join(", ")));
        }
    }
    let _ = writeln!(out, "pub const ACCENT_NAMES: &[&str] = &{:?};", accent_names);
    let _ = writeln!(out, "pub const ACCENTS: &[&[(usize, [u8; 3], [u8; 3])]] = &[{}];", accents.join(", "));
    let mut variants = Vec::new();
    if let Some(groups) = palette.get("variants").and_then(toml::Value::as_table) {
        for (vision, group) in groups {
            if !matches!(vision.as_str(), "red-green" | "blue-yellow") {
                return Err(format!("unknown icon colour-vision group {vision}"));
            }
            for (accent, overrides) in group.as_table().ok_or("invalid variant group")? {
                let a = accent_names.iter().position(|n| n == accent).ok_or_else(|| format!("variant: unknown accent {accent}"))?;
                for (role, value) in overrides.as_table().ok_or("invalid variant roles")? {
                    let r = names.iter().position(|n| *n == role).ok_or_else(|| format!("variant: unknown role {role}"))?;
                    let l = hex(value.get("light"), "variant light")?;
                    let d = hex(value.get("dark"), "variant dark")?;
                    variants.push(format!("({vision:?}, {a}, {r}, {}, {})", rgb(&l), rgb(&d)));
                }
            }
        }
    }
    let _ = writeln!(out, "pub const ACCENT_VARIANTS: &[(&str, usize, usize, [u8; 3], [u8; 3])] = &[{}];", variants.join(", "));

    // No legacy palette masters; all icons are in TANIT library.
    let _ = writeln!(out, "pub const MASTERS: &[(&str, &str, &str)] = &[];");

    let mut repo =
        std::path::Path::new(&manifest).parent().and_then(std::path::Path::parent).unwrap_or(std::path::Path::new(&manifest)).to_path_buf();
    let mut check = std::path::PathBuf::from(&manifest);
    while let Some(parent) = check.parent().map(|p| p.to_path_buf()) {
        if parent.components().any(|c| c.as_os_str() == "target") {
            check = parent;
            continue;
        }
        if parent.join("Cargo.toml").is_file()
            && let Ok(text) = std::fs::read_to_string(parent.join("Cargo.toml"))
            && text.contains("[workspace]")
        {
            repo = parent;
            break;
        }
        check = parent;
    }
    let tanit_dir = std::path::Path::new(&manifest).join("icons/tanit");
    let inventory_path = tanit_dir.join("index.csv");
    let alias_path = tanit_dir.join("asset_aliases.toml");
    let mapping_path = tanit_dir.join("mapping.toml");
    for path in [&inventory_path, &alias_path, &mapping_path] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let source_aliases: toml::Table = std::fs::read_to_string(&alias_path)
        .map_err(|e| format!("TANIT asset aliases: {e}"))?
        .parse()
        .map_err(|e| format!("TANIT asset aliases: {e}"))?;
    let source_aliases = source_aliases.get("source").and_then(toml::Value::as_table).ok_or("asset_aliases.toml: no [source]")?;
    let inventory = std::fs::read_to_string(&inventory_path).map_err(|e| format!("TANIT icon inventory: {e}"))?;
    let mut tanit_sources = Vec::new();
    let mut tanit_ids = std::collections::BTreeSet::new();
    for (line_number, line) in inventory.lines().enumerate() {
        if line_number == 0 {
            continue;
        }
        let columns = csv_record(line).map_err(|e| format!("index.csv:{}: {e}", line_number + 1))?;
        if columns.len() != 3 {
            return Err(format!("index.csv:{}: expected 3 columns", line_number + 1));
        }
        let id = &columns[0];
        let relative = std::path::Path::new(id);
        if !id.ends_with(".svg") || relative.components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
            return Err(format!("index.csv:{}: unsafe or non-SVG path {id:?}", line_number + 1));
        }
        if !tanit_ids.insert(id.clone()) {
            return Err(format!("index.csv:{}: duplicate icon path {id}", line_number + 1));
        }
        let source_relative = source_aliases
            .get(id)
            .and_then(toml::Value::as_str)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("crates/look/icons/tanit").join(relative));
        let mut source_path = repo.join(&source_relative);
        if !source_path.exists() {
            let alt1 = std::path::Path::new(&manifest).join(&source_relative);
            if alt1.exists() {
                source_path = alt1;
            } else if source_relative.starts_with("crates/look") {
                if let Ok(stripped) = source_relative.strip_prefix("crates/look") {
                    let alt2 = std::path::Path::new(&manifest).join(stripped);
                    if alt2.exists() {
                        source_path = alt2;
                    }
                }
            } else {
                let alt3 = tanit_dir.join(relative);
                if alt3.exists() {
                    source_path = alt3;
                }
            }
        }
        if !source_path.exists() {
            let mut cur = std::path::PathBuf::from(&manifest);
            while let Some(parent) = cur.parent() {
                let test_path = parent.join(&source_relative);
                if test_path.exists() {
                    source_path = test_path;
                    break;
                }
                cur = parent.to_path_buf();
            }
        }
        let source_path = source_path.canonicalize().map_err(|e| format!("TANIT source {id}: {e}"))?;
        let repo_canonical = repo.canonicalize().map_err(|e| e.to_string())?;
        if !source_path.starts_with(&repo_canonical) || !source_path.is_file() {
            return Err(format!("TANIT source {id}: source leaves the repository or is not a file"));
        }
        let source = std::fs::read_to_string(&source_path).map_err(|e| format!("TANIT source {id}: {e}"))?;
        if source.len() > 128 * 1024 {
            return Err(format!("TANIT source {id}: larger than 128 KiB"));
        }
        println!("cargo:rerun-if-changed={}", source_path.display());
        tanit_sources.push(format!("({id:?}, include_str!({:?}))", source_path.display().to_string()));
    }
    if tanit_ids.is_empty() {
        return Err("TANIT icon inventory is empty".into());
    }
    let _ = writeln!(out, "pub const TANIT_MASTERS: &[(&str, &str)] = &[{}];", tanit_sources.join(", "));

    let mapping_document: toml::Table = std::fs::read_to_string(&mapping_path)
        .map_err(|e| format!("TANIT icon mapping: {e}"))?
        .parse()
        .map_err(|e| format!("TANIT icon mapping: {e}"))?;
    let mapping = mapping_document.get("map").and_then(toml::Value::as_table).ok_or("mapping.toml: no [map]")?;
    let mut tanit_mapping = std::collections::BTreeMap::new();
    for (icon, value) in mapping {
        let asset = value.as_str().ok_or_else(|| format!("mapping {icon}: expected an SVG path"))?;
        if !tanit_ids.contains(asset) {
            return Err(format!("mapping {icon}: unknown TANIT asset {asset}"));
        }
        tanit_mapping.insert(icon.clone(), asset.to_string());
    }
    let preserved = mapping_document.get("preserve").and_then(toml::Value::as_table).ok_or("mapping.toml: no [preserve]")?;
    let mut tanit_preserved = std::collections::BTreeMap::new();
    for (icon, value) in preserved {
        let reason = value.as_str().ok_or_else(|| format!("preserve {icon}: expected a reason"))?;
        if reason.trim().is_empty() || tanit_mapping.contains_key(icon) {
            return Err(format!("preserve {icon}: missing reason or also mapped"));
        }
        tanit_preserved.insert(icon.clone(), reason.to_string());
    }

    let mut ids = std::collections::BTreeSet::new();
    ids.extend(tanit_ids.iter().cloned());
    for id in tanit_mapping.keys().chain(tanit_preserved.keys()) {
        ids.insert(id.clone());
    }
    if let Some(groups) = palette.get("icon-accents").and_then(toml::Value::as_table) {
        for (_, icons) in groups {
            if let Some(arr) = icons.as_array() {
                for icon in arr {
                    if let Some(s) = icon.as_str() {
                        ids.insert(s.to_string());
                    }
                }
            }
        }
    }

    let requested_path = tanit_dir.join("requested_icons.txt");
    println!("cargo:rerun-if-changed={}", requested_path.display());
    let requested = std::fs::read_to_string(&requested_path).map_err(|e| format!("requested icon inventory: {e}"))?;
    let requested_ids: std::collections::BTreeSet<_> = requested.lines().filter_map(|line| line.split_whitespace().next()).collect();
    let accounted: std::collections::BTreeSet<_> = tanit_mapping.keys().chain(tanit_preserved.keys()).map(String::as_str).collect();
    if let Some(id) = requested_ids.difference(&accounted).next() {
        return Err(format!("mapping.toml: requested icon {id} has no TANIT mapping or preservation reason"));
    }
    if let Some(id) = accounted.difference(&requested_ids).next() {
        return Err(format!("mapping.toml: unknown requested icon {id}"));
    }
    let mappings: Vec<_> = tanit_mapping.iter().map(|(id, asset)| format!("({id:?}, {asset:?})")).collect();
    let _ = writeln!(out, "pub const TANIT_MAPPING: &[(&str, &str)] = &[{}];", mappings.join(", "));
    let preserved: Vec<_> = tanit_preserved.iter().map(|(id, reason)| format!("({id:?}, {reason:?})")).collect();
    let _ = writeln!(out, "pub const TANIT_PRESERVED: &[(&str, &str)] = &[{}];", preserved.join(", "));

    let mut al = Vec::new();
    for (alias, master) in &tanit_mapping {
        al.push(format!("({alias:?}, {master:?}, \"\")"));
    }
    for alias in tanit_preserved.keys() {
        al.push(format!("({alias:?}, \"cad/design/model/create/box.svg\", \"\")"));
    }
    let _ = writeln!(out, "pub const ALIASES: &[(&str, &str, &str)] = &[{}];", al.join(", "));

    let mut defaults = std::collections::BTreeMap::new();
    if let Some(groups) = palette.get("icon-accents").and_then(toml::Value::as_table) {
        for (accent, icons) in groups {
            if !accent_names.contains(accent) {
                return Err(format!("icon-accents: unknown accent {accent}"));
            }
            for icon in icons.as_array().ok_or("icon-accents: expected icon array")? {
                let icon = icon.as_str().ok_or("icon-accents: expected icon id")?;
                if !ids.contains(icon) || defaults.insert(icon, accent).is_some() {
                    return Err(format!("icon-accents: unknown or repeated icon {icon}"));
                }
            }
        }
    }
    let defaults: Vec<_> = defaults.iter().map(|(id, accent)| format!("({id:?}, {accent:?})")).collect();
    let _ = writeln!(out, "pub const ICON_ACCENTS: &[(&str, &str)] = &[{}];", defaults.join(", "));
    let dest = std::path::Path::new(&std::env::var("OUT_DIR").map_err(|e| e.to_string())?).join("icon_data.rs");
    std::fs::write(dest, out).map_err(|e| e.to_string())
}

/// Built-in themes are only Light and Dark (`Tokens::light()` / `Tokens::dark()`); no extra
/// theme JSON files are shipped.
fn builtin_themes() -> Result<(), String> {
    let out =
        "/// Additional theme files shipped with TANIT (none: only built-in Light and Dark exist).\npub const BUILTIN: &[(&str, &str)] = &[];\n";
    let dest = std::path::Path::new(&std::env::var("OUT_DIR").map_err(|e| e.to_string())?).join("builtin_themes.rs");
    std::fs::write(dest, out).map_err(|e| e.to_string())
}
