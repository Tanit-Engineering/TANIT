//! The app's centralized icon registry: the supplied TANIT SVG library is its default artwork,
//! drawn by the kit's renderer (`tanit_ui_kit::icons`).
//!
//! The masters, `palette.toml` (every colour role in light and dark, the accents and the icons'
//! default accents) and mappings are embedded at build time (see `build.rs`) as [`DATA`],
//! which [`SET`] draws and [`install`] makes the kit's set.
//!
//! A host that draws these icons plus a few masters of its own installs
//! `IconSet::extended(DATA, extension)` instead of [`SET`]: the same tables, never a copy.

use tanit_ui_kit::icons::{self, IconData, IconSet};

// The compiled tables: the complete TANIT SVG library, and the
// semantic mappings that make TANIT artwork authoritative for matched identifiers.
include!(concat!(env!("OUT_DIR"), "/icon_data.rs"));

const _: () = assert!(
    ROLE_NAMES.len() <= icons::MAX_ROLES && ACCENT_NAMES.len() <= icons::MAX_ACCENTS,
    "a theme file must be able to override every role and accent"
);

/// Shared icon artwork and TANIT defaults, for [`SET`] or a host's `IconSet::extended` over it.
pub const DATA: IconData = IconData {
    role_names: ROLE_NAMES,
    role_source_hex: ROLE_SOURCE_HEX,
    palette: PALETTE,
    accent_names: ACCENT_NAMES,
    accents: ACCENTS,
    accent_variants: ACCENT_VARIANTS,
    masters: MASTERS,
    raw_masters: TANIT_MASTERS,
    aliases: ALIASES,
    icon_accents: ICON_ACCENTS,
    danger_accent: "constraint",
};

/// The one authoritative application icon registry.
pub static SET: IconSet = IconSet::new(DATA);

/// Make [`SET`] the icons the kit draws, once per process, before the first frame and in every test
/// context; calling it again does nothing.
pub fn install() {
    icons::install(&SET);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tanit_ui_kit::icons::{Look, Resolved, render, render_raw};

    // TANIT's set whether or not it is installed.
    fn resolve(name: &str) -> Resolved {
        SET.resolve(name)
    }

    fn accent_index(name: &str) -> Option<usize> {
        SET.accent_index(name)
    }

    fn primary(name: &str, dark: bool, vision: tanit_theme::ColorVision) -> egui::Color32 {
        SET.primary(name, dark, vision)
    }

    fn role_colour(name: &str, look: Look) -> egui::Color32 {
        SET.role_colour(name, look)
    }

    #[test]
    fn every_master_parses() {
        use tanit_theme::ColorVision;
        let look = Look::themed(false, None, ColorVision::Off);
        for (id, src) in TANIT_MASTERS {
            if let Err(e) = render_raw(src, look, egui::Color32::WHITE, 24) {
                panic!("{id}: {e}");
            }
        }
        assert!(!TANIT_MASTERS.is_empty(), "TANIT masters exist");
    }

    #[test]
    fn aliases_point_at_masters_and_known_accents() {
        for (alias, master, accent) in ALIASES {
            assert!(SET.has_master(master) || SET.raw_svg_for(master).is_some(), "{alias} -> {master}");
            assert!(accent.is_empty() || ACCENT_NAMES.contains(accent), "{alias}: accent {accent}");
            assert!(!resolve(alias).placeholder);
        }
    }

    #[test]
    fn every_current_icon_is_mapped_or_has_a_recorded_preservation_reason() {
        let requested = include_str!("../icons/tanit/requested_icons.txt")
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .collect::<std::collections::BTreeSet<_>>();
        let mapped = TANIT_MAPPING.iter().map(|(icon, _)| *icon).collect::<std::collections::BTreeSet<_>>();
        let preserved = TANIT_PRESERVED.iter().map(|(icon, _)| *icon).collect::<std::collections::BTreeSet<_>>();
        assert!(mapped.is_disjoint(&preserved));
        assert_eq!(mapped.union(&preserved).copied().collect::<std::collections::BTreeSet<_>>(), requested);
        for (icon, asset) in TANIT_MAPPING {
            let resolved = resolve(icon);
            assert_eq!(resolved.master, *asset, "{icon} maps to its declared TANIT asset");
            assert!(SET.raw_svg_for(asset).is_some(), "{icon}: {asset} is embedded");
        }
        for (icon, reason) in TANIT_PRESERVED {
            assert!(!reason.trim().is_empty(), "{icon} needs a preservation reason");
            assert!(!resolve(icon).placeholder, "preserved icon {icon} must remain available");
        }
    }

    #[test]
    fn every_tanit_svg_parses_and_renders_in_light_and_dark_themes() {
        use tanit_theme::ColorVision;
        for (id, source) in TANIT_MASTERS {
            for dark in [false, true] {
                let tokens = tanit_theme::Tokens::themed(dark, ColorVision::Off);
                let look = Look::themed(dark, None, ColorVision::Off);
                let image = render_raw(source, look, tokens.icon, 24).unwrap_or_else(|error| panic!("{id}: {error}"));
                assert_eq!((image.width(), image.height()), (24, 24), "{id}: output size");
                assert!(image.pixels().iter().any(|pixel| pixel.alpha() > 0), "{id}: rendering is not blank in {dark}");
            }
        }
    }

    #[test]
    fn knockout_fills_and_strokes_erase_earlier_layers_and_allow_later_foreground() {
        let doc = SET.parse("<svg><path d='M0 0L64 0L64 64L0 64Z' fill='#8e9faf'/><circle cx='20' cy='20' r='10' fill='#ffffff'/><circle cx='20' cy='20' r='3' fill='#236ead'/><path d='M8 44L56 44' stroke='#ffffff' stroke-width='6'/><circle cx='44' cy='20' r='6' fill='#ffffff' opacity='0.5'/></svg>").unwrap();
        for dark in [false, true] {
            for accent in std::iter::once(None).chain((0..ACCENT_NAMES.len()).map(Some)) {
                let look = Look { dark, accent, vision: tanit_theme::ColorVision::Off, palette: None };
                let pm = render(&doc, look, 64).unwrap();
                assert_eq!(pm.pixel(26, 20).unwrap().alpha(), 0, "fill must reveal the real background");
                assert_eq!(pm.pixel(20, 44).unwrap().alpha(), 0, "stroke must reveal the real background");
                assert_eq!(pm.pixel(20, 20).unwrap().alpha(), 255, "foreground is drawn after erasure");
                assert_eq!(pm.pixel(2, 2).unwrap().alpha(), 255, "unaffected base stays opaque");
                assert!((126..=128).contains(&pm.pixel(44, 20).unwrap().alpha()), "partial opacity erases partially");
            }
        }
    }

    #[test]
    fn knockout_respects_its_clip_and_combines_explicit_masks_with_clips() {
        let doc = SET.parse("<svg><defs><clipPath id='left'><path d='M0 0L32 0L32 64L0 64Z'/></clipPath><mask id='all'><path d='M0 0L64 0L64 64L0 64Z' fill='white'/></mask></defs><path d='M0 0L64 0L64 64L0 64Z' fill='#8e9faf'/><g clip-path='url(#left)'><circle cx='32' cy='32' r='16' fill='#ffffff' mask='url(#all)'/></g></svg>").unwrap();
        let pm = render(&doc, Look { dark: false, accent: None, vision: tanit_theme::ColorVision::Off, palette: None }, 64).unwrap();
        assert_eq!(pm.pixel(24, 32).unwrap().alpha(), 0);
        assert_eq!(pm.pixel(40, 32).unwrap().alpha(), 255, "cutout must not escape its parent clip");
    }

    #[test]
    fn accepted_badges_and_environment_sun_have_transparent_holes() {
        for dark in [false, true] {
            let look = Look { dark, accent: None, vision: tanit_theme::ColorVision::Off, palette: None };
            assert_eq!(role_colour("gap", look), egui::Color32::TRANSPARENT);
        }
    }

    /// The token crate writes the primary strokes it shares with the artwork in code; they stay `palette.toml`'s
    /// `active-3` values, including the colour vision variants.
    #[test]
    fn tokens_share_the_artworks_primary_strokes() {
        use tanit_theme::icon_strokes as tokens;
        let role = ROLE_NAMES.iter().position(|r| *r == "active-3").unwrap();
        let primary = |accent: &str| {
            let items = ACCENTS[accent_index(accent).unwrap()];
            items.iter().find(|(r, _, _)| *r == role).map(|(_, light, dark)| [*light, *dark]).unwrap()
        };
        let variant = |vision: &str, accent: &str| {
            let a = accent_index(accent).unwrap();
            ACCENT_VARIANTS
                .iter()
                .find(|(v, x, r, _, _)| *v == vision && *x == a && *r == role)
                .map(|(_, _, _, light, dark)| [*light, *dark])
                .unwrap()
        };
        assert_eq!(tokens::SKETCH_PRIMARY, primary("sketch"));
        assert_eq!(tokens::CONSTRAINT_PRIMARY, primary("constraint"));
        assert_eq!(tokens::CONSTRUCTION_PRIMARY, primary("construction"));
        assert_eq!(tokens::SKETCH_RED_GREEN, variant("red-green", "sketch"));
        assert_eq!(tokens::CONSTRUCTION_RED_GREEN, variant("red-green", "construction"));
        assert_eq!(tokens::CONSTRAINT_RED_GREEN, variant("red-green", "constraint"));
        assert_eq!(tokens::CONSTRUCTION_BLUE_YELLOW, variant("blue-yellow", "construction"));
        assert_eq!(tokens::CONSTRAINT_BLUE_YELLOW, variant("blue-yellow", "constraint"));
    }

    #[test]
    fn semantic_ui_tokens_and_icon_strokes_share_the_palette_including_accessibility() {
        for dark in [false, true] {
            for vision in tanit_theme::ColorVision::ALL {
                let tokens = tanit_theme::Tokens::themed(dark, vision);
                assert_eq!(primary("line", dark, vision), tokens.sketch_accent);
                assert_eq!(primary("c_parallel", dark, vision), tokens.glyph_text);
                assert_eq!(primary("construction", dark, vision), tokens.construction_geom);
                assert_eq!(primary("construction", dark, vision), tokens.construction_geom);
            }
        }
    }

    #[test]
    fn helper_controls_resolve_without_command_registry_entries() {
        for name in ["agent_chat", "normal", "infinite", "pattern_flip", "pattern_center"] {
            assert!(!resolve(name).placeholder, "UI helper: {name}");
        }
    }

    #[test]
    fn unknown_names_draw_the_placeholder() {
        assert!(resolve("no_such_icon").placeholder);
        assert!(resolve("").placeholder);
        assert!(!resolve("extrude").placeholder);
    }

    #[test]
    fn window_icons_are_distinct_and_fit_their_slots_in_both_themes() {
        for dark in [false, true] {
            let look = Look { dark, accent: None, vision: tanit_theme::ColorVision::Off, palette: None };
            let tokens = tanit_theme::Tokens::themed(dark, tanit_theme::ColorVision::Off);
            for px in [11, 12, 14, 16, 24] {
                let draw = |current| {
                    let name = tanit_ui_kit::icons::window_icon(current);
                    assert!(!resolve(name).placeholder);
                    let resolved = resolve(name);
                    let svg = SET.raw_svg_for(resolved.master).unwrap();
                    let icon = render_raw(svg, look, tokens.icon, px).unwrap();
                    assert!(icon.pixels().iter().any(|p| p.alpha() > 0));
                    icon
                };
                assert_ne!(draw(true).data(), draw(false).data());
            }
        }
    }

    #[test]
    fn palette_roles_are_distinct_and_complete() {
        assert_eq!(ROLE_NAMES.len(), ROLE_SOURCE_HEX.len());
        let mut seen = std::collections::HashSet::new();
        assert!(
            ROLE_NAMES.iter().zip(ROLE_SOURCE_HEX).filter(|(n, _)| **n != "line").all(|(_, h)| seen.insert(*h)),
            "two roles share a source identifier"
        );
        assert!(ROLE_NAMES.contains(&"line"));
        assert_eq!(PALETTE.len(), 2);
        assert!(PALETTE.iter().all(|p| p.len() == ROLE_NAMES.len()));
    }
}
