Read docs/design/tanit-ui/RULES.md first, then do STAGE 1: the flush chrome, top bar, workspace
selector and tab row. Branch: tanit-ui/1-chrome.

MOCKUP SOURCE
CSS: ".top-bar-l1", ".logo-pill", ".menu-btn", ".save-btn", ".doc-tab*", ".new-tab-btn",
".tab-dropdown*", ".top-bar-l2", ".workspace-selector", ".ws-tabs-wrapper", ".ws-tab",
".workspace-dropdown", ".ws-dropdown-*", plus the blocks "Flush layout", "Zero dead space" and
"review round 4" (they override the earlier values). HTML: the <div class="top-bar-l1"> and
<div class="toolbar-system"> blocks. JS: renderWorkspaceTabs, renderWorkspaceDropdown,
tabsFor, enterSketch/exitSketch.

SPEC (final cascaded values)
Flush layout: no outer margin/padding, no border-radius, no shadows on bars; separation is only
1px border lines (top bar bottom, toolbar-system bottom).
TOP BAR (row 1): height 44, bg surface, padding 0 16, gap 10 (<=900 wide: padding 0 10, gap 6).
Left to right: logo pill (bg background, 1px border, radius 20, padding 6x14, 14px/700, letter
spacing 1, 20px mark in accent, hover border accent; <=600 wide: mark only); menu button 32x32;
save 32x32; undo and redo 32x32 each (icon 17, margin-left -6 on both; hidden <=700 wide); document
tabs; "+" new-tab button 28x28. Right cluster (margin-left auto, gap 8): bug-report button 30x30,
settings 30x30, theme toggle 32x32 (moon in light, sun in dark). Button states: transparent
1px border; hover = bg background + 1px border + text-primary. Icons are 16-18px strokes.
DOCUMENT TABS: padding 6/8/6/14, radius 6, gap 8, 1px transparent border, text-secondary. Active:
bg background, text-primary, shadow-sm, 1px border. Hover (inactive): bg background + border.
Title max 170 wide with ellipsis; leading icon opacity .6; close "x" 18x18 radius 4 (icon 11),
hover bg border. Tab context menu: min-width 170, radius 10, padding 6, items 12px/500 with
padding 8x12 and 14px icons, a danger style (error colour) for Close / Close Others, separators
1px with 4x6 margin.
ROW 2 (workspace + tabs): height 44, bg surface, border-bottom 1px.
- Workspace selector block: stretches the full 44 height, margin-left 10, padding 0 16, 1px border
  on left and right ONLY (no top, no bottom: it merges into the lines above and below), radius 0,
  bg background. Shows only the workspace name, 14px/600, followed by a muted chevron. Hover or
  open: bg surface + accent border.
- Tab strip: height 30, aligned to the BOTTOM of the row, padding 0 8 0 0, gap 2, horizontal
  scroll with no scrollbar. Tab: padding 0 16, radius 10 10 0 0, 12px/500, text-secondary; hover
  text-primary. ACTIVE tab: bg accent, border accent, white text, 600 weight, margin-bottom -1 so it
  merges into the ribbon below. CONTEXTUAL tab (Sketch) when not active: accent text, bg
  background, 1px accent border, no bottom border.
  WORKSPACE DROPDOWN: min-width 320 (clamped to window), padding 8, radius 10, shadow-md. Header
  "WORKSPACE" 11px/600 uppercase muted, letter spacing .5. Item: padding 10x12, 3px left border
  (accent + bg background when current), title 13px/600 with a "Current" badge (10px/600, warning
  fill, radius 10, padding 2x6), description 11px secondary, sub-description 10px muted (the tab
  names). Use the repo's real workspaces and tab lists; take the description strings from the
  mockup's APP_MODES.CAD block (Design, Drawing, Render) and put them in the locale file.
  WORKSPACE TABS in the mockup: Design = Model, Surface, Assemble, Insert, Inspect, Manage, View,
  Sheet Metal, Weldments (+ contextual Sketch inserted at index 1 while a sketch is open); Drawing =
  Layout, Annotate, Parts & Tables, Review; Render = Scene, Image. Use the repo's tab list; report
  differences.

REPO WORK
Current repo values (docs/ribbon-layout.md): 34px app bar, TAB_ROW_HEIGHT 30, workspace column 88.
Likely files: crates/ui-egui/src/titlebar.rs, app_bar_custom.rs, toolbar.rs (workspace selector and
tab row), shell.rs (reservations), crates/ui-kit/src/app_bar*.rs and ribbon.rs (`tabs`),
crates/ui-egui/src/workspace.rs. Replace the 88px workspace column with the auto-width selector
block. Change the heights, update RIBBON_HEIGHT-style reservations in one place so the browser,
viewport and floating panels follow, and update the "Docked ribbon painting" paragraph in
docs/ribbon-layout.md. Keep the repo's own platform window controls and menus. Wire bug, settings
and theme buttons to existing commands; if the repo has no theme-toggle command, report it instead
of adding one. Use the repo's name/logo, not the text "TANIT".
Responsive (by available width): hide undo/redo <=700, shrink the logo <=600, tabs scroll.

VERIFY
- A unit test that the shell reservations equal 44 + 44 + ribbon height with no gaps.
- UI scenario(s) in crates/ui-egui/tests/scenarios: switch workspace via the dropdown; the active
  tab is accent-filled; the Sketch tab is accent-outlined while a sketch is open.
- Screenshots light/dark at 1440/1024/700.
  Then give the REPORT from RULES.md.