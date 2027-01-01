//! Puzzle ribbon planner tests and golden layout verification.

use crate::ribbon_puzzle::{self, GroupSpec, ItemSpec, Mode, TileKind, VariantSpec};
use std::collections::HashMap;

fn repo_root() -> std::path::PathBuf {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut current = manifest.to_path_buf();
    loop {
        let candidate = current.join("docs/design/tanit-ui/ribbon_layout_golden.json");
        if candidate.exists() {
            return current;
        }
        if !current.pop() {
            break;
        }
    }
    manifest.join("../../")
}

#[test]
fn test_golden_ribbon_layout_parity() {
    let root = repo_root();
    let golden_path = root.join("docs/design/tanit-ui/ribbon_layout_golden.json");

    if !golden_path.exists() {
        panic!("Golden ribbon layout file missing: {:?}", golden_path);
    }

    let golden_content = std::fs::read_to_string(&golden_path).expect("Failed to read golden file");
    let golden_map: HashMap<String, Vec<ribbon_puzzle::GroupPlan>> = serde_json::from_str(&golden_content).expect("Failed to parse golden json");

    let html_path = root.join("docs/design/tanit-ui/tanit_workspace.html");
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
    let key_col = plan.columns.iter().find(|c| c.key).expect("Key hero missing");
    assert_eq!(key_col.tiles[0].name, "Sketch Dimension");
    assert_eq!(key_col.span, 6);

    // Verify left and right block order
    let xl_names: Vec<String> = plan.columns.iter().filter(|c| c.kind == TileKind::Xl).map(|c| c.tiles[0].name.clone()).collect();
    assert_eq!(xl_names, ["Coincident", "Sketch Dimension", "Equal"]);
}

#[test]
fn test_hero_choice_mains_le_4() {
    let items = vec![item("Extrude", Mode::R), item("Revolve", Mode::R), item("Hole", Mode::R), item("Cell Grid", Mode::R)];
    let group_spec = GroupSpec { name: "TestGroup".to_string(), layout: None, items };
    let mut pz_no = 0;
    let plan = ribbon_puzzle::plan_group("TestTab", &group_spec, &mut pz_no);
    let xl_count = plan.columns.iter().filter(|c| c.kind == TileKind::Xl).count();
    assert_eq!(xl_count, 4, "When mains <= 4, all mains must be heroes");
}

#[test]
fn test_hero_choice_all_mains_have_variants() {
    let mut i1 = item("Line", Mode::R);
    i1.variants.push(variant("Line"));
    let mut i2 = item("Rectangle", Mode::R);
    i2.variants.push(variant("2-Point Rectangle"));
    let mut i3 = item("Circle", Mode::R);
    i3.variants.push(variant("Center Diameter Circle"));
    let mut i4 = item("Arc", Mode::R);
    i4.variants.push(variant("3-Point Arc"));
    let mut i5 = item("X-Line", Mode::R);
    i5.variants.push(variant("Construction Line"));

    let items = vec![i1, i2, i3, i4, i5];
    let group_spec = GroupSpec { name: "TestVariants".to_string(), layout: None, items };
    let mut pz_no = 0;
    let plan = ribbon_puzzle::plan_group("TestTab", &group_spec, &mut pz_no);
    let xl_count = plan.columns.iter().filter(|c| c.kind == TileKind::Xl).count();
    assert_eq!(xl_count, 5, "When all mains have variants, all mains must be heroes");
}

#[test]
fn test_hero_choice_gt_4_mains_shortcut_topup() {
    let i1 = item("M1", Mode::R);
    let i2 = item("M2", Mode::R);
    let mut i3 = item("M3", Mode::R);
    i3.shortcut = Some("E".to_string());
    let i4 = item("M4", Mode::R);
    let mut i5 = item("M5", Mode::R);
    i5.shortcut = Some("H".to_string());

    let items = vec![i1, i2, i3, i4, i5];
    let group_spec = GroupSpec { name: "TestTopUp".to_string(), layout: None, items };
    let mut pz_no = 0;
    let plan = ribbon_puzzle::plan_group("TestTab", &group_spec, &mut pz_no);
    let xl_names: Vec<String> = plan.columns.iter().filter(|c| c.kind == TileKind::Xl).map(|c| c.tiles[0].name.clone()).collect();
    assert_eq!(xl_names.len(), 3, "Max 3 heroes chosen when >4 mains");
    assert_eq!(xl_names, ["M1", "M3", "M5"], "Preserves mains order for selected heroes (M3, M5, M1)");
}

#[test]
fn test_hero_choice_layout_hint() {
    let items = vec![item("Trim", Mode::R), item("Offset", Mode::R), item("Fillet", Mode::R), item("Chamfer", Mode::R), item("Transform", Mode::D)];
    let hint = vec![
        ribbon_puzzle::LayoutHintBlock { block_type: "L".to_string(), names: vec!["Trim".to_string(), "Offset".to_string()] },
        ribbon_puzzle::LayoutHintBlock { block_type: "G".to_string(), names: vec!["Transform".to_string()] },
        ribbon_puzzle::LayoutHintBlock { block_type: "L".to_string(), names: vec!["Fillet".to_string(), "Chamfer".to_string()] },
    ];
    let group_spec = GroupSpec { name: "TestHint".to_string(), layout: Some(hint), items };
    let mut pz_no = 0;
    let plan = ribbon_puzzle::plan_group("TestTab", &group_spec, &mut pz_no);
    let xl_names: Vec<String> = plan.columns.iter().filter(|c| c.kind == TileKind::Xl).map(|c| c.tiles[0].name.clone()).collect();
    assert_eq!(xl_names, ["Trim", "Offset", "Fillet", "Chamfer"]);
}

#[test]
fn test_candidate_order_pz_likely() {
    let items = vec![
        item("Hero1", Mode::R),
        item("RestNonLikely1", Mode::D),
        item("Sweep", Mode::D), // In PZ_LIKELY
        item("RestNonLikely2", Mode::D),
        item("Loft", Mode::D), // In PZ_LIKELY
    ];
    let group_spec = GroupSpec { name: "TestLikely".to_string(), layout: None, items };
    let mut pz_no = 0;
    let plan = ribbon_puzzle::plan_group("TestTab", &group_spec, &mut pz_no);

    let all_s_tiles: Vec<String> =
        plan.columns.iter().filter(|c| c.kind == TileKind::S).flat_map(|c| c.tiles.iter().map(|t| t.name.clone())).collect();
    assert_eq!(all_s_tiles, ["Sweep", "Loft", "RestNonLikely1", "RestNonLikely2"], "PZ_LIKELY candidates must be picked before other rest items");
}

#[test]
fn test_symmetry_rules_matrix() {
    // h=2, k=2 -> 1 icon col between heroes
    let items_h2 = vec![item("H1", Mode::R), item("H2", Mode::R), item("Sweep", Mode::D), item("Loft", Mode::D)];
    let group_h2 = GroupSpec { name: "H2".to_string(), layout: None, items: items_h2 };
    let mut pz_no = 0;
    let plan_h2 = ribbon_puzzle::plan_group("Tab", &group_h2, &mut pz_no);
    assert_eq!(plan_h2.columns.len(), 3);
    assert_eq!(plan_h2.columns[0].kind, TileKind::Xl);
    assert_eq!(plan_h2.columns[1].kind, TileKind::S);
    assert_eq!(plan_h2.columns[2].kind, TileKind::Xl);

    // h=1, k=4 -> 2 icons left, 2 icons right
    let items_h1_k4 = vec![item("H1", Mode::R), item("Sweep", Mode::D), item("Loft", Mode::D), item("Box", Mode::D), item("Cylinder", Mode::D)];
    let group_h1_k4 = GroupSpec { name: "H1K4".to_string(), layout: None, items: items_h1_k4 };
    let mut pz_no = 0;
    let plan_h1_k4 = ribbon_puzzle::plan_group("Tab", &group_h1_k4, &mut pz_no);
    assert_eq!(plan_h1_k4.columns.len(), 3);
    assert_eq!(plan_h1_k4.columns[0].kind, TileKind::S); // Lc (2 icons)
    assert_eq!(plan_h1_k4.columns[1].kind, TileKind::Xl); // Hero
    assert_eq!(plan_h1_k4.columns[2].kind, TileKind::S); // Rc (2 icons)

    // h=0, k=3 -> 1 right icon column
    let items_h0 = vec![item("Sweep", Mode::D), item("Loft", Mode::D), item("Box", Mode::D)];
    let group_h0 = GroupSpec { name: "H0".to_string(), layout: None, items: items_h0 };
    let mut pz_no = 0;
    let plan_h0 = ribbon_puzzle::plan_group("Tab", &group_h0, &mut pz_no);
    assert_eq!(plan_h0.columns.len(), 1);
    assert_eq!(plan_h0.columns[0].kind, TileKind::S);

    // h=4 -> heroes only
    let items_h4 = vec![item("H1", Mode::R), item("H2", Mode::R), item("H3", Mode::R), item("H4", Mode::R)];
    let group_h4 = GroupSpec { name: "H4".to_string(), layout: None, items: items_h4 };
    let mut pz_no = 0;
    let plan_h4 = ribbon_puzzle::plan_group("Tab", &group_h4, &mut pz_no);
    assert_eq!(plan_h4.columns.len(), 4);
    assert!(plan_h4.columns.iter().all(|c| c.kind == TileKind::Xl));
}

#[test]
fn test_mirroring_counter() {
    let items = vec![item("Hero1", Mode::R), item("Sweep", Mode::D), item("Loft", Mode::D)];
    let group_spec = GroupSpec { name: "MirrorGroup".to_string(), layout: None, items };

    let mut pz_no = 0;

    // Group 1: pz_no = 0 (even) -> [Hero1, [Sweep, Loft]]
    let plan1 = ribbon_puzzle::plan_group("Tab", &group_spec, &mut pz_no);
    assert_eq!(plan1.columns[0].kind, TileKind::Xl);
    assert_eq!(plan1.columns[1].kind, TileKind::S);
    assert_eq!(pz_no, 1, "Mirroring counter must increment after qualifying group 1");

    // Group 2: pz_no = 1 (odd) -> [[Sweep, Loft], Hero1]
    let plan2 = ribbon_puzzle::plan_group("Tab", &group_spec, &mut pz_no);
    assert_eq!(plan2.columns[0].kind, TileKind::S);
    assert_eq!(plan2.columns[1].kind, TileKind::Xl);
    assert_eq!(pz_no, 2, "Mirroring counter must increment after qualifying group 2");

    // Group 3: pz_no = 2 (even) -> [Hero1, [Sweep, Loft]]
    let plan3 = ribbon_puzzle::plan_group("Tab", &group_spec, &mut pz_no);
    assert_eq!(plan3.columns[0].kind, TileKind::Xl);
    assert_eq!(plan3.columns[1].kind, TileKind::S);
    assert_eq!(pz_no, 3, "Mirroring counter must increment after qualifying group 3");
}

#[test]
fn test_shown_vs_hidden() {
    let items = vec![
        item("Hero1", Mode::R),
        item("Rest1", Mode::D),
        item("Rest2", Mode::D),
        item("Rest3", Mode::D),
        item("Rest4", Mode::D), // 4 rest items, so 3 shown in Rc, 1 hidden
        item("RibbonOnly", Mode::O),
    ];
    let group_spec = GroupSpec { name: "HiddenTest".to_string(), layout: None, items };
    let mut pz_no = 0;
    let plan = ribbon_puzzle::plan_group("Tab", &group_spec, &mut pz_no);

    assert!(plan.hidden.contains(&"Rest4".to_string()), "Excess rest item must go to hidden list");
    assert!(!plan.hidden.contains(&"RibbonOnly".to_string()), "Mode O items must NEVER be in hidden list");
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

fn variant(name: &str) -> VariantSpec {
    VariantSpec { name: name.to_string(), icon: "sketch".to_string(), mode: Mode::D, shortcut: None, label: name.to_string() }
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
            if let Some(ref mut g) = current_group
                && let Some(last_item) = g.items.last_mut()
            {
                last_item.variants.push(VariantSpec {
                    name: parts[0].to_string(),
                    icon: parts.get(1).unwrap_or(&"").to_string(),
                    mode: Mode::D,
                    shortcut: parts.get(3).filter(|s| !s.is_empty()).map(|s| s.to_string()),
                    label: parts[0].to_string(),
                });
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

#[test]
fn test_ribbon_button_index_dispatching() {
    use crate::ribbon::{Button, ButtonSize, Group, Handles, Row, show};

    let b1 = Button {
        id: "extrude",
        run: "extrude",
        label: "Extrude",
        name: "Extrude",
        icon: "extrude",
        size: ButtonSize { width: 62.0, min_width: 54.0 },
        enabled: true,
        planned: false,
        pressed: false,
        exit: false,
        split: None,
        app_paints: false,
        covers: &[],
    };
    let b2 = Button {
        id: "revolve",
        run: "revolve",
        label: "Revolve",
        name: "Revolve",
        icon: "revolve",
        size: ButtonSize { width: 62.0, min_width: 54.0 },
        enabled: true,
        planned: false,
        pressed: false,
        exit: false,
        split: None,
        app_paints: false,
        covers: &[],
    };
    let b3 = Button {
        id: "hole",
        run: "hole",
        label: "Hole",
        name: "Hole",
        icon: "hole",
        size: ButtonSize { width: 62.0, min_width: 54.0 },
        enabled: true,
        planned: false,
        pressed: false,
        exit: false,
        split: None,
        app_paints: false,
        covers: &[],
    };

    let group = Group {
        key: "MODEL:CREATE",
        name: "CREATE",
        label: "CREATE",
        tip: "CREATE",
        buttons: vec![b1, b2, b3],
        cells: Vec::new(),
        commands: vec!["extrude", "revolve", "hole"],
        icon: Some("extrude"),
        enabled: true,
        open: false,
        running: None,
        more: Vec::new(),
    };

    let handles = Handles {
        button: &["toolbar:"],
        button_rect: "button:",
        split: "family:",
        cell: &["toolbar:"],
        collapsed: "collapsed:",
        section: "panel:",
        section_target: "ribbon:section:",
        group: "panel:",
        running: "ribbon:running_section:",
        reveal: "ribbon:reveal",
        more: "toolbar:overflow",
        more_row: "toolbar:",
        collapsed_count: "toolbar_collapsed",
        more_count: "toolbar_more",
        trimmed_count: "toolbar_trimmed",
        drag: "toolbar_drag",
        drag_remove: "toolbar_drag:remove",
    };

    let t = tanit_theme::Tokens::get();
    let accent = tanit_theme::TabAccent::for_ramp(&t, tanit_theme::AccentRamp::Main);

    let row = Row { groups: vec![group], labels: true, small_icons: false, accent, exit: false, reveal: None, more_tip: "More", handles };

    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 88.0));
        let mut more_fn = |_| None;
        let out = show(ui, &row, rect, &mut more_fn);

        assert_eq!(out.buttons.len(), 3, "All three tools should be drawn");

        // Verify that each drawn button gets its OWN unique index in the group's buttons list!
        let indices: Vec<usize> = out.buttons.iter().map(|d| d.index).collect();
        assert_eq!(indices, vec![0, 1, 2], "Each tool button must have its own distinct button index!");
    });
    output.textures_delta.clear();
}
