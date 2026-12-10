# Walkthrough - Tanit UI Port: Stage 4 (Status Bar)

Implemented Stage 4 of the Tanit UI port along the window's bottom edge (`crates/ui-egui/src/status_bar.rs` and `crates/ui-egui/src/status_sampler.rs`), matching the mockup spec `docs/design/tanit-ui/tanit_workspace.html`.

## Changes Made

### 1. System Load Sampler & Smoothing (`crates/ui-egui/src/status_sampler.rs`)
- Created `SystemSample`, `SystemSampler` trait, `FixedSystemSampler`, and `NativeSystemSampler` (using `sysinfo`) and `WasmSystemSampler`.
- Implemented `MeterSmoother` with exponential smoothing (`v = v + (new - v) * 0.4`).
- Implemented ring dash-offset math and threshold tint functions (`>= 70` warning, `>= 90` error).

### 2. Status Bar Layout & Features (`crates/ui-egui/src/status_bar.rs`)
- 3-column responsive grid layout (`1fr | auto | 1fr`) with surface background (`t.toolbar`) and 1px top border (`t.border`).
- **Left Column**: Workspace module icon (18px accent) to toggle collapse, active editing feature (`status:editing`), and sketch constraint state (`status:sketch`).
- **Centre Column**: Viewport shading group buttons (Wireframe, Solid, Material Preview, Rendered), 1px divider, and background picker buttons (Grid, Blueprint, Plain).
- **Right Column**: 3 System Load Ring Meters (RAM, CPU, GPU) with color-coded warning/error thresholds, AI chat toggle button, Report bug button, Navigation preset (`status:navigation`), Units display (`status:units`), active workspace name (`Mode: CAD`), and collapse chevron button.
- **Collapsed Floating Action Button**: 28x28 icon button at bottom-right (`collapsed_fab_rect(viewport, 0)`), stacked directly below history FAB at index 1.

### 3. Preferences & Layout Defaults (`crates/ui-egui/src/prefs/fields/layout.rs`)
- Added `status_bar` and `status_bar_collapsed` preference flags.

## Verification Results

### Automated Tests
Ran cargo unit & integration tests (`cargo test -p solidcraft-ui-egui status_bar`):
- All 12 unit and integration tests passed (`12 passed; 0 failed`).
- Verified:
  - `ring_maths_dash_offset_test`
  - `threshold_colours_test`
  - `smoothing_exponential_decay_test`
  - `collapsed_fab_rect_test`
  - `shading_and_background_mapping_test`
  - `status_bar_names_commands_by_label`
  - `status_bar_stays_out_of_the_embed`
  - `bottom_readouts_clear_the_status_bar`
  - `status_bar_names_what_is_edited_and_the_sketch_state`
  - `status_bar_spans_the_window_below_history_in_both_layouts_and_is_covered`
  - `status_bar_units_open_the_units_menu_above_the_bar_and_change_units_in_one_undo_step`
  - `status_bar_mouse_mapping_opens_the_mappings_and_picks_one_as_the_preferences_page_does`
