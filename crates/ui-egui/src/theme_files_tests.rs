//! TANIT's theme files through the kit's `theme_files`: its shipped themes, read against its
//! tab table and icon palette.
use crate::test_support::tab_fixture;
use crate::theme_files::fixtures::*;
use crate::theme_files::*;
use egui::Color32;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tanit_theme::Tokens;

#[test]
fn tabs_import_is_strict_and_roundtrips_authored_surfaces() {
    crate::test_support::host_data();
    for base in ["dark", "light"] {
        let file = tab_fixture(base);
        assert_eq!(from_value(&export_file(&file)).unwrap(), file);
        let mut source = export_file(&file);
        source["tabs"] = json!(crate::workspace::TAB_ACCENTS.names().map(|tab| (tab, json!({"panel":"#18202aff"}))).collect::<BTreeMap<_, _>>());
        assert_eq!(from_value(&source).unwrap().tabs.len(), crate::workspace::TAB_ACCENTS.names().len());
        for (tabs, offending) in [
            (json!(null), "tabs"),
            (json!([]), "tabs"),
            (json!({"sketch":{}}), "sketch"),
            (json!({"MISSING":{}}), "MISSING"),
            (json!({"SKETCH":null}), "SKETCH"),
            (json!({"SKETCH":{"panel":"#bad"}}), "panel"),
            (json!({"SKETCH":{"panel":["#ffffff"]}}), "panel"),
            (json!({"SKETCH":{"panel":12}}), "panel"),
        ] {
            source["tabs"] = tabs;
            assert!(from_value(&source).unwrap_err().contains(offending));
        }
        // Refuse every known non-surface token, not only status colours.
        for key in keys().into_iter().filter(|key| !matches!(*key, "panel" | "viewport_top" | "viewport_bottom")) {
            source["tabs"] = json!({"SKETCH":{key:"#ffffff"}});
            assert!(from_value(&source).unwrap_err().contains(key), "{key}");
        }
        source["tabs"] = json!({"SKETCH":{"viewport_top":"#12345678"}});
        let file = from_value(&source).unwrap();
        assert_eq!(export_file(&file)["tabs"], source["tabs"]);
    }
}

#[test]
fn tabs_resolve_only_surfaces_and_off_is_exactly_base() {
    crate::test_support::host_data();
    for base in ["dark", "light"] {
        let file = tab_fixture(base);
        let defaults = BTreeMap::new();
        let base = resolve_with(&file, &defaults);
        for tab in crate::workspace::TAB_ACCENTS.names() {
            let mut want = base;
            if let Some(surfaces) = file.tabs.get(tab) {
                for (key, value) in surfaces {
                    slot(&mut want, key).unwrap().copy_from_slice(&colors_of(value, 1).unwrap());
                }
            }
            let effective = resolve_for_tab(&file, &defaults, Some(tab));
            assert_eq!(effective, want, "{tab}");
            assert_eq!(crate::workspace::tab_accent(&effective, tab), crate::workspace::tab_accent(&base, tab));
            let off = BTreeMap::from([("tab_colours".into(), OptionValue::Bool(false))]);
            assert_eq!(resolve_for_tab(&file, &off, Some(tab)), resolve_with(&file, &off));
        }
        let mut damaged = file.clone();
        damaged.tabs.get_mut("SKETCH").unwrap().insert("error".into(), json!("#ffffff"));
        assert_eq!(resolve_for_tab(&damaged, &defaults, Some("SKETCH")), base);
        let mut absent = file.clone();
        absent.tabs.clear();
        assert_eq!(resolve_for_tab(&absent, &defaults, Some("SKETCH")), base);
        assert_eq!(export_file(&file)["options"][1]["default"], 240.0);
    }
    for file in builtin() {
        let off = BTreeMap::from([("tab_colours".into(), OptionValue::Bool(false))]);
        let mut without_tabs = file.clone();
        without_tabs.tabs.clear();
        for tab in crate::workspace::TAB_ACCENTS.names() {
            assert_eq!(resolve_for_tab(file, &off, Some(tab)), resolve_with(file, &off), "{} {tab}: tabs off", file.id);
            assert_eq!(resolve_for_tab(&without_tabs, &BTreeMap::new(), Some(tab)), resolve(file), "{} {tab}: no tables", file.id);
            assert_eq!(
                resolve_for_tab(file, &BTreeMap::new(), Some(tab)),
                resolve_for_tab(&without_tabs, &BTreeMap::new(), Some(tab)),
                "{} {tab}: authored defaults leave tab surfaces off",
                file.id
            );
        }
    }
}

#[test]
fn reserved_options_are_app_owned_and_ordered_with_their_children() {
    crate::test_support::host_data();
    let file = from_value(&option_theme(
        json!([
            {"id":"custom_first","type":"bool","default":false},
            {"id":"tab_fade_ms","type":"range","default":9999,"min":100,"max":500,"unit":"bad","parent":"wrong","step":null},
            {"id":"tab_colours","type":"bool","default":true,"advanced":"ignored","label":null},
            {"id":"blur","type":"range","default":-5,"help":false,"section":42},
            {"id":"custom_child","type":"choice","default":"a","parent":"tab_fade_ms",
                "values":[{"id":"a","label":{}},{"id":"b","label":{}}]},
            {"id":"opacity","type":"range","default":200,"min":60,"max":90,"step":0,"unit":false}
        ]),
        json!([]),
    ))
    .unwrap_err();
    assert!(file.contains("parent"), "a reserved range cannot be a bool parent");
    let file = from_value(&option_theme(
        json!([
            {"id":"custom_first","type":"bool","default":false},
            {"id":"tab_fade_ms","type":"range","default":9999,"min":100,"max":500,"unit":"bad","parent":"wrong","step":null},
            {"id":"tab_colours","type":"bool","default":true,"advanced":"ignored","label":null},
            {"id":"blur","type":"range","default":-5,"help":false,"section":42},
            {"id":"custom_child","type":"bool","default":true,"parent":"custom_first"},
            {"id":"opacity","type":"range","default":200,"min":60,"max":90,"step":0,"unit":false}
        ]),
        json!([]),
    ))
    .unwrap();
    let (values, notices) = effective_values(&file, &BTreeMap::new());
    assert!(notices.is_empty());
    assert_eq!(values["opacity"], OptionValue::Num(90.0));
    assert_eq!(values["blur"], OptionValue::Num(0.0));
    assert_eq!(values["tab_fade_ms"], OptionValue::Num(500.0));
    let fade = file.options.iter().find(|o| o.id == "tab_fade_ms").unwrap();
    assert_eq!(fade.parent.as_deref(), Some("tab_colours"));
    assert!(matches!(&fade.kind, OptionKind::Range { min:100.0, max:500.0, step:20.0, unit:Some(unit), .. } if unit == "ms"));
    assert!(
        file.options
            .iter()
            .filter(|o| STANDARD_OPTIONS.contains(&o.id.as_str()))
            .all(|o| o.label.is_empty() && o.help.is_empty() && !o.advanced && o.section.is_none())
    );
    assert_eq!(
        ordered_options(&file).iter().map(|o| o.id.as_str()).collect::<Vec<_>>(),
        ["accent", "opacity", "blur", "tab_colours", "tab_fade_ms", "custom_first", "custom_child"]
    );
    let child = from_value(&option_theme(
        json!([
            {"id":"child","type":"bool","default":false,"parent":"tab_colours"},
            {"id":"other","type":"bool","default":false},
            {"id":"tab_colours","type":"bool","default":true}
        ]),
        json!([]),
    ))
    .unwrap();
    assert_eq!(ordered_options(&child).iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["accent", "tab_colours", "child", "other"]);
}

#[test]
fn matching_overlays_apply_in_file_order_and_preserve_other_table_entries() {
    crate::test_support::host_data();
    let mut source = option_theme(
        sample_options(),
        json!([
            {"when":{"opt":"enabled","eq":true},"colors":{"panel":"#123456","axis_x":"#111111"},"radii":{"radius_sm":1},
                "borders":{"primary":{"width":2,"color":"#abcdef"}},"icon_palette":{"ink":"#112233"}},
            {"when":{"opt":"amount","gte":5,"lte":5},"colors":{"panel":"#abcdef","triad":["#222222","#333333","#444444"]},
                "radii":{"radius_md":2},"icon_palette":{"line":"#445566"}},
            {"when":{"opt":"amount","eq":6},"colors":{"panel":"#000000"}},
            {"when":{"opt":"style","eq":"cool"},"colors":{"panel":"#ffffff"}}
        ]),
    );
    source["colors"] = json!({"text":"#fedcba","axis_x":"#000000"});
    source["radii"] = json!({"radius_lg":3});
    source["borders"] = json!({"control":{"width":1,"color":"#123456"}});
    source["icon_palette"] = json!({"solid":["#ffffff","#777777","#000000"]});
    let theme = from_value(&source).unwrap();
    let resolved = resolve(&theme);
    assert_eq!(resolved.panel, parse_color("#abcdef").unwrap());
    assert_eq!(resolved.text, parse_color("#fedcba").unwrap());
    assert_eq!(resolved.axes(), [parse_color("#222222").unwrap(), parse_color("#333333").unwrap(), parse_color("#444444").unwrap()]);
    assert_eq!((resolved.radius_sm, resolved.radius_md, resolved.radius_lg), (1, 2, 3));
    assert_eq!(resolved.borders.primary.unwrap().width, 2.0);
    assert_eq!(resolved.borders.control.unwrap().width, 1.0);
    let palette = export_icon_palette(resolve_icon_palette(&theme, &BTreeMap::new()));
    assert_eq!(palette["ink"], json!("#112233"));
    assert_eq!(palette["line"], json!("#445566"));
    assert_eq!(palette["solid"], source["icon_palette"]["solid"]);
    assert_eq!(resolve_with(&theme, &BTreeMap::from([("amount".into(), OptionValue::Num(6.0))])).panel, Color32::BLACK);
    let no_matches = BTreeMap::from([("enabled".into(), OptionValue::Bool(false)), ("amount".into(), OptionValue::Num(1.0))]);
    assert_eq!(resolve_with(&theme, &no_matches), resolve_base(&theme));
    assert_eq!(resolve_with(&theme, &effective_values(&theme, &BTreeMap::new()).0), resolved);
}

#[test]
fn malformed_border_settings_are_refused_and_saved_settings_are_safe() {
    crate::test_support::host_data();
    for settings in [
        json!([]),
        json!({"unknown":{"width":1,"color":"#ffffff"}}),
        json!({"primary":true}),
        json!({"primary":{"width":-1,"color":"#ffffff"}}),
        json!({"primary":{"width":4.1,"color":"#ffffff"}}),
        json!({"primary":{"width":"1","color":"#ffffff"}}),
        json!({"primary":{"width":1,"color":"white"}}),
        json!({"primary":{"width":1,"color":"#ffffff","gap":1}}),
        json!({"primary_inset":{"width":1,"color":"#ffffff","gap":13}}),
        json!({"primary_inset":{"width":1,"color":"#ffffff"}}),
    ] {
        assert!(from_value(&json!({"format":FORMAT,"name":"Bad","base":"dark","borders":settings})).is_err(), "{settings}");
    }
    let file = ThemeFile { borders: BTreeMap::from([("primary".into(), json!({"width":1e100,"color":"#ffffff"}))]), ..Default::default() };
    assert_eq!(resolve(&file).borders, tanit_theme::Borders::LEGACY);
    assert!(parse_borders(&BTreeMap::from([("primary".into(), json!({"width":null,"color":"#ffffff"}))])).is_err());
    assert_eq!(resolve(find("blueprint", &[]).unwrap()).borders.primary.unwrap().color, Color32::WHITE);
    for id in ["gruvbox-dark", "gruvbox-light"] {
        assert_eq!(resolve(find(id, &[]).unwrap()).borders, tanit_theme::Borders::LEGACY);
    }
}

#[test]
fn bevel_settings_roundtrip_and_reject_invalid_values() {
    crate::test_support::host_data();
    let bevel = json!({"width":1,"highlight":"#ffffff","light":"#dfdfdf","shadow":"#808080","dark_shadow":"#000000"});
    for base in ["light", "dark"] {
        let source = json!({"format":FORMAT,"name":"Beveled","base":base,"borders":{"bevel":bevel}});
        let file = from_value(&source).unwrap();
        let tokens = resolve(&file);
        assert_eq!(resolve(&from_value(&export("Beveled", file.base, &tokens, resolve_icon_palette(&file, &BTreeMap::new()))).unwrap()), tokens);
        assert_eq!(tokens.input_fill(), tokens.field);
        for invalid in [json!(0), json!(-1), json!(2.1), json!("1"), Value::Null] {
            let mut bad = source.clone();
            bad["borders"]["bevel"]["width"] = invalid;
            assert!(from_value(&bad).is_err());
        }
        for key in ["highlight", "light", "shadow", "dark_shadow"] {
            let mut bad = source.clone();
            bad["borders"]["bevel"][key] = json!("white");
            assert!(from_value(&bad).is_err());
        }
        let mut bad = source;
        bad["borders"]["bevel"]["extra"] = json!(true);
        assert!(from_value(&bad).is_err());
    }
    for theme in builtin() {
        assert_eq!(resolve(theme).borders.bevel.is_some(), theme.id == "tanit-95", "{}", theme.id);
    }
}

#[test]
fn icon_palette_import_export_is_bounded_and_keeps_legacy_defaults() {
    crate::test_support::host_data();
    let source = json!({"format":FORMAT,"name":"Icons","base":"dark","icon_palette": {
        "ink":"#123456", "line":"#abcdef", "solid":["#c0d0e0","#456789","#123456"],
        "sketch":["#c0e0d0","#458967","#125634"] }});
    let file = from_value(&source).unwrap();
    let tokens = resolve(&file);
    let icons = resolve_icon_palette(&file, &BTreeMap::new());
    assert!(icons.is_some());
    let exported = from_value(&export("Icons", file.base, &tokens, icons)).unwrap();
    assert_eq!((resolve(&exported), resolve_icon_palette(&exported, &BTreeMap::new())), (tokens, icons));
    for (key, value) in [
        ("gap", json!("#ffffff")),
        ("unknown", json!("#ffffff")),
        ("ink", json!("#ffffff80")),
        ("solid", json!(["#ffffff"])),
        ("surface", json!(["#ffffff", "#ffffff", "no"])),
    ] {
        let mut bad = source.clone();
        bad["icon_palette"][key] = value;
        assert!(from_value(&bad).is_err(), "{bad}");
    }
    let old = from_value(&json!({"format":FORMAT,"name":"Legacy","base":"light"})).unwrap();
    assert!(resolve_icon_palette(&old, &BTreeMap::new()).is_none());
    let damaged = ThemeFile { icon_palette: BTreeMap::from([("gap".into(), json!("#ffffff"))]), ..Default::default() };
    assert!(resolve_icon_palette(&damaged, &BTreeMap::new()).is_none());
}

#[test]
fn surface_brightness_preserves_alpha_and_semantics_and_scales_authored_layers() {
    crate::test_support::host_data();
    let mut source = brightness_fixture();
    source["colors"]["grid"] = json!("#64646480");
    source["colors"]["border"] = json!("#64646480");
    source["borders"] = json!({"primary":{"width":1,"color":"#64646480"}});
    let theme = from_value(&source).unwrap();
    let original = resolve(&theme);
    for percent in [60.0, 120.0] {
        let mut before = original;
        let mut after = resolve_with(&theme, &BTreeMap::from([("exposure".into(), OptionValue::Num(percent))]));
        assert_ne!(after.grid, before.grid);
        assert_ne!(after.border, before.border);
        assert_ne!(after.borders.primary, before.borders.primary);
        assert_eq!(after.borders.primary.unwrap().color.a(), before.borders.primary.unwrap().color.a());
        assert_eq!(after.borders.primary.unwrap().width, before.borders.primary.unwrap().width);
        for key in keys() {
            let alphas = |colors: &[Color32]| colors.iter().map(|color| color.a()).collect::<Vec<_>>();
            assert_eq!(alphas(slot(&mut after, key).unwrap()), alphas(slot(&mut before, key).unwrap()), "{percent} {key}: alpha");
        }
        for key in [
            "text",
            "text_dim",
            "form_ink",
            "form_dim",
            "dialog_label",
            "accent",
            "selected_bg",
            "selected_ink",
            "hover",
            "error",
            "warning",
            "agent_busy",
            "agent_ok",
            "axis_x",
            "axis_y",
            "axis_z",
            "sketch",
            "sketch_fixed",
            "sketch_conflict",
        ] {
            assert_eq!(slot(&mut after, key), slot(&mut before, key), "{percent} {key}: semantic colour");
        }
    }
    source["overlays"] = json!([{"when":{"opt":"exposure","gte":60},"colors":{"panel":"#323232","viewport_top":"#969696"}}]);
    source["tabs"] = json!({"SKETCH":{"panel":"#3c3c3c","viewport_top":"#c8c8c8"}});
    source["options"]
        .as_array_mut()
        .unwrap()
        .extend([json!({"id":"tab_colours","type":"bool","default":true}), json!({"id":"opacity","type":"range","default":60})]);
    let theme = from_value(&source).unwrap();
    for (percent, overlay_channel, tab_channel) in [(60.0, 90, 120), (120.0, 180, 240)] {
        let values = BTreeMap::from([("exposure".into(), OptionValue::Num(percent))]);
        let overlay = resolve_with(&theme, &values);
        let tab = resolve_for_tab(&theme, &values, Some("SKETCH"));
        assert_eq!(overlay.viewport_top, Color32::from_gray(overlay_channel));
        assert_eq!(tab.viewport_top, Color32::from_gray(tab_channel));
        assert_eq!(tab.axis_x, original.axis_x);
        for tokens in [overlay, tab] {
            for background in [Color32::BLACK, Color32::WHITE] {
                let ground = tanit_theme::composite(tokens.panel, background);
                assert!(tanit_theme::contrast_ratio(tanit_theme::composite(tokens.text, ground), ground) >= 4.5);
            }
        }
    }
}

/// #4868: a theme that sets none of the File view's colours gets them
/// from its own palette, readable: the rail and primary action from its accent, the page from
/// its panel, not Dark's or Light's blue and grey. One it does set stays as set.
#[test]
fn the_file_view_follows_a_theme_that_does_not_set_its_colours() {
    crate::test_support::host_data();
    for theme in builtin() {
        let t = resolve(theme);
        // File colours derive from the authored material before floating-surface opacity.
        let mut opaque = theme.clone();
        opaque.options.retain(|option| option.id != "opacity");
        let material = resolve(&opaque);
        if !theme.colors.contains_key("file_rail") {
            assert_eq!((t.file_background, t.file_primary), (material.panel, material.accent_soft), "{}", theme.id);
            let base = if theme.base.is_dark() { Tokens::dark() } else { Tokens::light() };
            assert!(t.accent == base.accent || t.file_rail != base.file_rail, "{}: the rail is the base's", theme.id);
        }
        if !theme.colors.contains_key("file_surface") {
            assert_eq!(t.file_surface, material.dialog_bg, "{}", theme.id);
        }
        // 4.5:1, or the best any of the theme's own inks reaches on that fill when that is less
        // (Solarized Light's text on its soft accent is 4.29:1): a derived colour can't do
        // better than the theme itself.
        let own = [t.text, t.form_ink, t.accent, t.on_accent];
        let floor = |fill: Color32| own.iter().map(|i| tanit_theme::contrast_ratio(*i, fill)).fold(0.0, f64::max).min(4.5) - 1e-6;
        for (ink, fill) in [
            (t.file_rail_ink, t.file_rail),
            (t.file_rail_ink, t.file_rail_hover),
            (t.file_primary_ink, t.file_primary),
            (t.file_primary_ink, t.file_background),
            (t.file_dim, t.file_surface),
            (t.file_dim, t.file_background),
        ] {
            let ratio = tanit_theme::contrast_ratio(ink, fill);
            assert!(ratio >= floor(fill), "{}: {ink:?} on {fill:?} is {ratio:.2}:1 (floor {:.2})", theme.id, floor(fill));
        }
    }
    let green = builtin().iter().find(|t| t.id == "green-phosphor").unwrap();
    assert_ne!(resolve(green).file_rail, Tokens::dark().file_rail, "Green Phosphor's rail isn't Dark's blue");
    let own =
        parse(r##"{"format":"tanit-theme/1","name":"Own rail","base":"dark","colors":{"accent":"#ff0000","file_rail":"#102030"}}"##).unwrap();
    assert_eq!(resolve(&own).file_rail, Color32::from_rgb(0x10, 0x20, 0x30));
}

/// Conflicting sketch geometry (#7244) is the error red by default, follows a theme's own
/// `error` when the theme leaves `sketch_conflict` out, and takes the theme's own key when set.
#[test]
fn sketch_conflict_defaults_to_the_error_colour_and_a_theme_can_set_its_own() {
    crate::test_support::host_data();
    for t in [Tokens::light(), Tokens::dark()] {
        assert_eq!(t.sketch_conflict, t.error);
    }
    let file = |colors: &str| {
        resolve(&parse(&format!(r#"{{"format":"tanit-theme/1","name":"Conflict","base":"light","colors":{{{colors}}}}}"#)).unwrap())
    };
    let (red, green) = (Color32::from_rgb(0xcc, 0x24, 0x1d), Color32::from_rgb(0x12, 0xab, 0x34));
    assert_eq!(file(r##""error":"#cc241d""##).sketch_conflict, red, "the theme's error colour");
    assert_eq!(file(r##""error":"#cc241d","sketch_conflict":"#12ab34""##).sketch_conflict, green, "the theme's own key wins");
    assert_eq!(file(r##""panel":"#102030""##).sketch_conflict, Tokens::light().error);
    for theme in builtin() {
        let t = resolve(theme);
        assert_eq!(t.sketch_conflict, t.error, "{}: conflicts in the theme's error colour", theme.id);
    }
    assert!(keys().contains(&"sketch_conflict"), "exported and imported by name");
}

#[test]
fn imported_ids_never_take_a_built_in_or_mode_id_and_replace_their_own() {
    crate::test_support::host_data();
    let mut custom = Vec::new();
    let mk = |name: &str| ThemeFile { id: slug(name), name: name.into(), ..Default::default() };
    assert_eq!(add(&mut custom, mk("Gruvbox Dark")).unwrap(), "custom-gruvbox-dark");
    assert_eq!(add(&mut custom, mk("Dark")).unwrap(), "custom-dark");
    assert_eq!(add(&mut custom, mk("Mine")).unwrap(), "mine");
    let again = ThemeFile { base: Base::Light, ..mk("Mine") };
    assert_eq!(add(&mut custom, again).unwrap(), "mine");
    assert_eq!(custom.len(), 3);
    assert_eq!(custom.iter().find(|t| t.id == "mine").map(|t| t.base), Some(Base::Light));
    for i in custom.len()..MAX_CUSTOM {
        add(&mut custom, mk(&format!("t{i}"))).unwrap();
    }
    assert!(add(&mut custom, mk("one too many")).is_err());
    assert!(find("gruvbox-dark", &custom).is_some() && find("mine", &custom).is_some() && find("dark", &custom).is_none());
}

#[test]
fn shipped_themes_keep_menu_separators_visible_on_dialog_body() {
    crate::test_support::host_data();
    let check = |label: &str, t: &Tokens| {
        let stroke = crate::ui_kit::Menu::separator_stroke(t);
        let visible = tanit_theme::composite(stroke.color, t.dialog_body);
        assert!(
            stroke.width > 0.0 && tanit_theme::contrast_ratio(visible, t.dialog_body) >= crate::ui_kit::Menu::SEPARATOR_MIN_CONTRAST,
            "{label}: {stroke:?} on {:?}",
            t.dialog_body
        );
    };
    check("light", &Tokens::light());
    check("dark", &Tokens::dark());
    for file in builtin() {
        let gruvbox = matches!(file.id.as_str(), "gruvbox-dark" | "gruvbox-light");
        let contrasts: &[&str] = if gruvbox { &["soft", "standard", "hard"] } else { &["standard"] };
        for contrast in contrasts {
            let options = if gruvbox { BTreeMap::from([("contrast".into(), OptionValue::Choice((*contrast).into()))]) } else { BTreeMap::new() };
            check(&format!("{} ({contrast})", file.id), &resolve_with(file, &options));
        }
    }
}
