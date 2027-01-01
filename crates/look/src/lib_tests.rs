//! What installing TANIT's look gives the kit.
use super::*;
use tanit_theme::{AccentRamp, TabStyle, TabTable};
use tanit_ui_kit::{icons as kit_icons, theme_files, type_face};

/// The host's tab table, which is not the look's: it has none of the tabs the built-in themes
/// key per-tab surfaces by (Onyx's `tabs`), and every built-in loads under it.
const TABS: TabTable = TabTable::new(&[
    TabStyle { name: "DRAW", ramp: AccentRamp::Main, icon_accent: None },
    TabStyle { name: "SHAPE", ramp: AccentRamp::Surface, icon_accent: Some("surface") },
    TabStyle { name: "PAINT", ramp: AccentRamp::Render, icon_accent: None },
]);

#[test]
fn install_gives_the_kit_tanits_icons_glyphs_fonts_and_themes() {
    tanit_theme::install_tabs(TABS);
    let ctx = egui::Context::default();
    install(&ctx);
    install(&ctx);
    // The icon set is TANIT's, the same static set, and draws its artwork.
    assert!(std::ptr::eq(kit_icons::installed(), &icons::SET));
    assert!(!kit_icons::resolve("extrude").placeholder);
    assert_eq!(kit_icons::installed().master_ids(), icons::SET.master_ids());
    // The glyphs are TANIT's: the compass ends have its pointer target.
    assert_eq!(kit_icons::glyphs::axis_radius(), compass::AXIS_RADIUS);
    // Only built-in Light and Dark exist; no extra theme files are shipped.
    assert!(themes::BUILTIN.is_empty());
    assert!(theme_files::builtin().is_empty());
    // The fonts: Plex leads every weight family and the monospace one once a frame has begun.
    ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
    let installed = ctx.fonts(|f| f.definitions().clone());
    let bundled = fonts::definitions();
    for family in type_face::sans_families().into_iter().chain([egui::FontFamily::Monospace]) {
        assert_eq!(installed.families.get(&family), bundled.families.get(&family), "{family:?}");
    }
    assert_eq!(installed.font_data["plex-sans"].bytes(), fonts::PLEX_SANS);
    assert_eq!(installed.font_data["plex-mono"].bytes(), fonts::PLEX_MONO);
    assert!(ctx.fonts_mut(|f| f.has_glyphs(&type_face::semibold(14.0), "Extrude")));
    let heading = ctx.global_style().text_styles[&egui::TextStyle::Heading].family.clone();
    assert_eq!(heading, type_face::semibold(1.0).family);
}

/// Text and icons read on the surfaces the UI paints them on, in Dark, Light and every built-in
/// theme (#9468): 4.5:1 for body text, 3:1 for dim labels, icons, bold labels and marks. Inks the
/// kit chooses for a fill go through `ink_on`; the rest are the theme's own pairs.
#[test]
fn every_builtin_theme_keeps_text_and_icons_readable_on_their_surfaces() {
    install_tables();
    let themes = vec![("dark".to_string(), tanit_theme::Tokens::dark()), ("light".to_string(), tanit_theme::Tokens::light())];
    let c = tanit_theme::contrast_ratio;
    let over = tanit_theme::composite;
    let ink_on = tanit_ui_kit::ink_on;
    let mut failures = Vec::new();
    for (id, t) in &themes {
        let selected = over(t.selected_bg, t.dialog_body);
        let pairs = [
            ("text on panel", t.text, t.panel, 4.5),
            ("form_ink on dialog_body", t.form_ink, t.dialog_body, 4.5),
            ("text_dim on panel", t.text_dim, t.panel, 3.0),
            ("text_dim on toolbar", t.text_dim, t.toolbar, 3.0),
            ("text_dim on hover", t.text_dim, over(t.hover, t.panel), 3.0),
            ("form_dim on hover", t.form_dim, over(t.hover, t.dialog_body), 3.0),
            ("form_success on dialog_body", t.form_success, t.dialog_body, 3.0),
            ("selected_ink on selected_bg", t.selected_ink, selected, 4.5),
            ("navigation menu: selected row", ink_on(t, selected, t.form_primary, 3.0), selected, 3.0),
            ("navigation menu: selected row's detail", ink_on(t, selected, t.form_dim, 3.0), selected, 3.0),
            ("suggestions: picked row", ink_on(t, selected, t.form_primary, 4.5), selected, 4.5),
            ("footer toggle that is on", ink_on(t, selected, t.form_ink, 4.5), selected, 4.5),
        ];
        for (what, ink, fill, floor) in pairs {
            let ratio = c(ink, fill);
            if ratio < floor {
                failures.push(format!("{id}: {what} {ratio:.2}:1 (floor {floor})"));
            }
        }
    }
    assert!(failures.is_empty(), "below the floor:\n{}", failures.join("\n"));
}
