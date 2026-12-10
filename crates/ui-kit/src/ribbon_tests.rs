//! Puzzle ribbon planner tests and golden layout verification.

use super::*;
use crate::ribbon_puzzle::{self, GroupSpec, ItemSpec, Mode, TileKind};
use std::collections::HashMap;

#[test]
fn test_golden_ribbon_layout_parity() {
    let golden_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/tanit-ui/ribbon_layout_golden.json");

    if !golden_path.exists() {
        panic!("Golden ribbon layout file missing: {:?}", golden_path);
    }

    let golden_content = std::fs::read_to_string(&golden_path).expect("Failed to read golden file");
    let golden_map: HashMap<String, Vec<ribbon_puzzle::GroupPlan>> = serde_json::from_str(&golden_content).expect("Failed to parse golden json");

    let html_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/tanit-ui/tanit_workspace.html");
    let html_content = std::fs::read_to_string(&html_path).expect("Failed to read HTML mockup");

    let start_idx = html_content.find("const RIBBON_SRC = `").expect("Could not find RIBBON_SRC start in html") + "const RIBBON_SRC = `".len();
    let end_idx = html_content[start_idx..].find("`;").expect("Could not find RIBBON_SRC end in html") + start_idx;
    let ribbon_src = &html_content[start_idx..end_idx];
    let parsed_config = parse_ribbon_src(ribbon_src);

    for (tab_name, golden_groups) in golden_map {
        let spec_groups = parsed_config.get(&tab_name).unwrap_or_else(|| {
            panic!("Tab {} not found in parsed RIBBON_SRC", tab_name);
        });

        let rust_tab_plan = ribbon_puzzle::plan_tab(&tab_name, spec_groups);
        assert_eq!(rust_tab_plan.groups.len(), golden_groups.len(), "Group count mismatch for tab {}", tab_name);

        for (rust_group, golden_group) in rust_tab_plan.groups.iter().zip(golden_groups) {
            assert_eq!(rust_group.group, golden_group.group, "Group name mismatch in tab {}", tab_name);
            assert_eq!(rust_group.columns, golden_group.columns, "Columns mismatch in tab {} group {}", tab_name, rust_group.group);
            assert_eq!(rust_group.hidden, golden_group.hidden, "Hidden items mismatch in tab {} group {}", tab_name, rust_group.group);
        }
    }
}

#[test]
fn test_sketch_constrain_custom_layout() {
    let items = vec![
        item("Horizontal/Vertical", Mode::R),
        item("Coincident", Mode::R),
        item("Tangent", Mode::R),
        item("Equal", Mode::R),
        item("Parallel", Mode::D),
        item("Perpendicular", Mode::D),
        item("Sketch Dimension", Mode::R),
        item("Fix/Unfix", Mode::D),
        item("MidPoint", Mode::D),
        item("Concentric", Mode::D),
        item("Collinear", Mode::D),
        item("Symmetry", Mode::D),
        item("Normal/Construction", Mode::D),
    ];

    let group_spec = GroupSpec { name: "Constrain".to_string(), layout: None, items };

    let mut pz_no = 0;
    let plan = ribbon_puzzle::plan_group("Sketch", &group_spec, &mut pz_no);

    assert_eq!(plan.group, "Constrain");
    assert!(!plan.columns.is_empty());
    assert!(plan.columns.iter().any(|c| c.key && c.tiles.iter().any(|t| t.name == "Sketch Dimension")));
}

#[test]
fn test_hero_symmetry_rules() {
    let items = vec![item("Extrude", Mode::R), item("Revolve", Mode::R), item("Sweep", Mode::D), item("Loft", Mode::D)];

    let group_spec = GroupSpec { name: "Create".to_string(), layout: None, items };

    let mut pz_no = 0;
    let plan = ribbon_puzzle::plan_group("Model", &group_spec, &mut pz_no);

    assert_eq!(plan.columns.len(), 3);
    assert_eq!(plan.columns[0].kind, TileKind::Xl);
    assert_eq!(plan.columns[1].kind, TileKind::S);
    assert_eq!(plan.columns[2].kind, TileKind::Xl);
}

fn item(name: &str, mode: Mode) -> ItemSpec {
    ItemSpec {
        name: name.to_string(),
        icon: "sketch".to_string(),
        mode,
        shortcut: None,
        label: name.to_string(),
        sub_heading: None,
        is_toggle: false,
        toggle_on: false,
        variants: Vec::new(),
    }
}

fn parse_ribbon_src(src: &str) -> HashMap<String, Vec<GroupSpec>> {
    let mut config: HashMap<String, Vec<GroupSpec>> = HashMap::new();
    let mut current_tab = String::new();
    let mut current_group: Option<GroupSpec> = None;
    let mut current_sub: Option<String> = None;

    for line in src.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        if let Some(tab_name) = line.strip_prefix('@') {
            if let Some(g) = current_group.take() {
                config.entry(current_tab.clone()).or_default().push(g);
            }
            current_tab = tab_name.to_string();
        } else if let Some(group_name) = line.strip_prefix('#') {
            if let Some(g) = current_group.take() {
                config.entry(current_tab.clone()).or_default().push(g);
            }
            current_group = Some(GroupSpec { name: group_name.to_string(), layout: None, items: Vec::new() });
            current_sub = None;
        } else if let Some(sub) = line.strip_prefix('>') {
            current_sub = Some(sub.to_string());
        } else if let Some(variant_line) = line.strip_prefix('^') {
            let parts: Vec<&str> = variant_line.split('|').collect();
            if let Some(ref mut g) = current_group {
                if let Some(last_item) = g.items.last_mut() {
                    last_item.variants.push(ribbon_puzzle::VariantSpec {
                        name: parts[0].to_string(),
                        icon: parts.get(1).unwrap_or(&"").to_string(),
                        mode: Mode::D,
                        shortcut: parts.get(3).filter(|s| !s.is_empty()).map(|s| s.to_string()),
                        label: parts[0].to_string(),
                    });
                }
            }
        } else if let Some(layout_line) = line.strip_prefix('~') {
            let blocks = layout_line
                .split(';')
                .map(|p| {
                    let mut parts = p.split(':');
                    let block_type = parts.next().unwrap_or("").to_string();
                    let names = parts.next().unwrap_or("").split(',').map(|s| s.to_string()).collect();
                    ribbon_puzzle::LayoutHintBlock { block_type, names }
                })
                .collect();
            if let Some(ref mut g) = current_group {
                g.layout = Some(blocks);
            }
        } else {
            let is_toggle = line.starts_with('+');
            let clean_line = if is_toggle { &line[1..] } else { line };
            let parts: Vec<&str> = clean_line.split('|').collect();
            let name = parts[0].to_string();
            let icon = parts.get(1).unwrap_or(&"").to_string();
            let mode_str = parts.get(2).unwrap_or(&"R");
            let mode = match *mode_str {
                "D" => Mode::D,
                "O" => Mode::O,
                "S" => Mode::S,
                _ => Mode::R,
            };
            let shortcut = parts.get(3).filter(|s| !s.is_empty()).map(|s| s.to_string());
            let label = parts.get(4).filter(|s| !s.is_empty()).unwrap_or(&parts[0]).to_string();

            if let Some(ref mut g) = current_group {
                g.items.push(ItemSpec {
                    name,
                    icon,
                    mode,
                    shortcut,
                    label,
                    sub_heading: current_sub.clone(),
                    is_toggle,
                    toggle_on: is_toggle,
                    variants: Vec::new(),
                });
            }
        }
    }

    if let Some(g) = current_group.take() {
        config.entry(current_tab).or_default().push(g);
    }

    config
}
