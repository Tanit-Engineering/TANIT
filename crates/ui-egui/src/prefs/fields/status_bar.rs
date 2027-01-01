//! Stored preferences on the Status Bar page (`PAGE_STATUS_BAR`).
//!
//! Each entry is one field of `Prefs`, in `preference_settings!`'s form:
//! `field: Type = default, PAGE[, accept(range)][ => control(...)];`. Add a new preference
//! to the file of the page whose Defaults resets it, in alphabetical order by field name, so
//! two new preferences rarely land on the same line.

macro_rules! status_bar_preferences {
    ($next:ident $(, $rest:ident)* ; $($fields:tt)*) => {
        $next! { $($rest),* ; $($fields)*
            /// Battery saver mode (false = Off, true = On).
            battery_saver: bool = false, PAGE_STATUS_BAR;
            /// Garage Scene ambient bounce intensity (0.1 to 1.5).
            garage_ambient: f32 = 0.55, PAGE_STATUS_BAR, accept(0.1..=1.5);
            /// Keep the Scene Mode camera inside the enclosed garage walls, floor and ceiling.
            garage_confine_camera: bool = true, PAGE_STATUS_BAR;
            /// Optional custom garage GLB file path (empty uses bundled TANIT garage).
            garage_custom_glb: String = String::new(), PAGE_STATUS_BAR;
            /// Garage Scene overhead light intensity (0.2 to 2.5).
            garage_light_intensity: f32 = 1.0, PAGE_STATUS_BAR, accept(0.2..=2.5);
            /// Garage Scene rendering quality ("low", "medium", "high", "ultra").
            garage_quality: String = "high".into(), PAGE_STATUS_BAR;
            /// Show the 3D move/rotate gizmo in Garage Scene Mode.
            garage_show_gizmo: bool = true, PAGE_STATUS_BAR;
            /// Show the Garage Scene toggle button in the status bar.
            garage_status_button: bool = true, PAGE_STATUS_BAR;
            /// Edge clearance margin in mm when auto-placing on the workbench mat or floor.
            garage_zone_margin_mm: f64 = 25.0, PAGE_STATUS_BAR, accept(0.0..=200.0);
            /// Grid cell size in mm (1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0).
            grid_cell_size: f64 = 5.0, PAGE_STATUS_BAR;
            /// Grid dynamic plane orientation scaling (false = Off, true = On).
            grid_dynamic_orientation: bool = false, PAGE_STATUS_BAR;
            /// Grid dynamic size zoom scaling (false = Off, true = On).
            grid_dynamic_size: bool = false, PAGE_STATUS_BAR;
            /// Grid background color selection ("" = Auto, "#ffffff" = White, "#e6eaf0" = Gray, "#f3e9d2" = Sand, "#14213d" = Navy, "#222831" = Charcoal, "#000000" = Black).
            grid_fill: String = String::new(), PAGE_STATUS_BAR;
            /// Grid line color selection ("" = Auto, "#2ea043" = Green, "#d4650b" = Orange, "#cf222e" = Red).
            grid_line_color: String = String::new(), PAGE_STATUS_BAR;
            /// Grid line strength / opacity percentage (5.0, 20.0, 35.0, 60.0, 100.0).
            grid_line_strength: f32 = 35.0, PAGE_STATUS_BAR;
            /// Grid line width in px (0.5, 1.0, 2.0, 3.0, 4.0).
            grid_line_width: f32 = 1.0, PAGE_STATUS_BAR;
            /// Grid major line interval (5 = Every 5, 10 = Every 10, 0 = Off).
            grid_major_lines: usize = 5, PAGE_STATUS_BAR;
            /// Grid style ("Grid").
            grid_style: String = "Grid".into(), PAGE_STATUS_BAR;
            /// Ordered view controls and their appearance.
            #[serde(default)]
            navigation_bar: crate::navigation_bar::NavigationBar = Default::default(), PAGE_STATUS_BAR;
            /// Show or hide the status bar.
            status_bar: bool = true, PAGE_STATUS_BAR;
            /// Show or hide AI and Report buttons in the status bar.
            status_bar_ai_report: bool = true, PAGE_STATUS_BAR;
            /// Start the status bar collapsed.
            status_bar_collapsed: bool = false, PAGE_STATUS_BAR;
            /// Status bar height in logical pixels (27.0 to 37.0).
            status_bar_height: f32 = 27.0, PAGE_STATUS_BAR, accept(27.0..=37.0);
            /// Show or hide workspace info, units and navigation in the status bar.
            status_bar_info: bool = true, PAGE_STATUS_BAR;
            /// Show or hide system load meters (RAM, CPU, GPU) in the status bar.
            status_bar_meters: bool = true, PAGE_STATUS_BAR;
            /// Status bar metrics refresh frequency in seconds (0.5s up to 2.0s).
            status_bar_refresh_secs: f32 = 1.0, PAGE_STATUS_BAR, accept(0.5..=2.0);
            /// Show or hide viewport tools and pick modes in the status bar.
            status_bar_tools: bool = true, PAGE_STATUS_BAR;
            /// Smart suggestions mode ("off", "on", "smart").
            suggestions_mode: String = "off".into(), PAGE_STATUS_BAR;
            /// Custom TANIT green pointer (true = On, false = Off).
            tanit_cursor: bool = true, PAGE_STATUS_BAR;
        }
    };
}
