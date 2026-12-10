# Tanit UI Status Bar (Stage 4) Implementation Plan

Implement STAGE 4 of the Tanit UI port: the status bar (`crates/ui-egui/src/status_bar.rs` and associated UI components), matching the HTML mockup (`docs/design/tanit-ui/tanit_workspace.html`).

## User Review Required

> [!IMPORTANT]
> - **Colours**: All colors must use `solidcraft_theme::Tokens` (no hardcoded hex values).
> - **Behavior**: System load ring meters (RAM, CPU, GPU) with background sampling and smoothing (`v = v + (new - v) * 0.4`), shading buttons, background picker, AI button, Report button, units display, active workspace name, collapse/expand toggle, and collapsed floating button at bottom-right stacked with the history FAB.

## Proposed Changes

### [Status Bar UI & Components]
- **[MODIFY] [status_bar.rs](file:///home/m/Downloads/solidcraft-2-TANIT/crates/ui-egui/src/status_bar.rs)**
  - Implement 3-column grid layout (`1fr | auto | 1fr`), height 27, surface background, top border, responsive padding (0 16, or 0 10 <=900 wide).
  - Left slot: active workspace module icon (18px, accent), expand/collapse click, and retained status message/hint text (ellipsised).
  - Centre slot: Shading buttons (Wireframe, Solid, Material Preview, Rendered) with 24x20 size, gap 2, hover highlight, and active state (accent icon only), followed by a divider and Background picker buttons (Grid, Blueprint, Plain).
  - Right slot: Three ring meters (RAM, CPU, GPU) with 22px SVG-style rings (r 14, stroke 5, track = border, ring = accent, round caps, 12 o'clock start, clockwise fill), value text, label (hidden <=600 wide), color thresholds (warning >=70, error >=90), tooltips.
  - AI button (toggles agent chat) and Report button (opens report/log).
  - Units display (`Units: mm`) and active workspace name.
  - Collapse/expand chevron.
  - Collapsed mode: 28x28 icon button at bottom-right, right-aligned to document-info icon, bottom 0, hover bg surface radius 6, stacked below history FAB in shared fab-column.

- **[NEW/MODIFY] [status_sampler.rs](file:///home/m/Downloads/solidcraft-2-TANIT/crates/ui-egui/src/status_sampler.rs)**
  - Implement background task / sampler trait for RAM, CPU, and GPU load with smoothing (`v = v + (new - v) * 0.4`), testable with fixed mock values.

## Verification Plan

### Automated Tests
- Unit tests: ring math (dash offset for 0/37/70/90/100), threshold colors, smoothing, collapsed fab rect, shading/background mapping.
- Scenario tests: switching shading updates viewport and pressed state; collapse/expand; collapsed button stacking under history fab.
- `cargo test -p solidcraft-ui-egui`

### Manual / Visual Verification
- Verify layout at 1440, 1024, and 700 px wide (hiding rules <=900 and <=600).
- Light and dark theme rendering.
