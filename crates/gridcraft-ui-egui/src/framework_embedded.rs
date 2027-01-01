//! What GridCraft needs from its window when another app embeds it (without the `standalone`
//! feature): Escape comes from egui, and GridCraft's fonts are added to the host's.

use std::collections::BTreeSet;

use egui::{FontDefinitions, FontFamily};

use crate::SheetApp;

/// Keeps Tab, the arrows and Escape with the grid while it has egui focus.
pub(crate) fn host_canvas(ctx: &egui::Context, id: egui::Id) {
    ctx.memory_mut(|m| {
        m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true });
    });
}

pub(crate) fn escape_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape))
}

pub(crate) fn consume_escape(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

pub(crate) fn take_window_cancel(ctx: &egui::Context) -> bool {
    consume_escape(ctx)
}

/// Adds GridCraft's named font families to the host's fonts. The host's own families, its
/// Proportional and Monospace included, stay as they are. Takes effect from the next pass.
pub(crate) fn load_fonts(ctx: &egui::Context, ours: FontDefinitions) {
    let mut fonts = ctx.fonts(|f| f.definitions().clone());
    let faces: BTreeSet<String> = ours.font_data.keys().cloned().collect();
    // Faces get a prefix, so a host face of the same name is never replaced.
    let prefixed = |face: String| if faces.contains(&face) { format!("gridcraft/{face}") } else { face };
    for (name, data) in ours.font_data {
        fonts.font_data.insert(format!("gridcraft/{name}"), data);
    }
    for (family, chain) in ours.families {
        if matches!(family, FontFamily::Name(_)) {
            fonts.families.insert(family, chain.into_iter().map(prefixed).collect());
        }
    }
    ctx.set_fonts(fonts);
}

impl SheetApp {
    /// The update dialogs belong to the standalone app.
    pub(crate) fn run_framework_dialogs(&mut self, _ui: &mut egui::Ui) {}
}
