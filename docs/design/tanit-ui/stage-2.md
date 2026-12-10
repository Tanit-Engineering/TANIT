Read docs/design/tanit-ui/RULES.md first, then do STAGE 2: the "puzzle" ribbon. Branch:
tanit-ui/2-ribbon. Stage 1 must be merged first. This is the hard stage: plan before coding and
post the plan in your first message.

MOCKUP SOURCE
JS: RIBBON_SRC (the data DSL) and RIBBON_CONFIG (its parser); PZ_SPAN, PZ_CUSTOM, PZ_LIKELY,
pzTile, renderRibbon, visibleNames, hiddenItems, openGroupDD, makeBtn, doAction.
CSS: ".ribbon", ".ribbon-group*", ".pz-*", ".group-dd", ".dd-*", ".ic" and the blocks "PUZZLE
RIBBON", "calmer puzzle", "tighter ribbon", "tool-family arrows", "arrows: hidden until hover",
"Sketch start tool", "arrow = full-width split strip".

DATA MODEL (mockup DSL -> repo)
Line forms: "@Tab", "#Group", ">Sub-heading", "Name|icon|mode|shortcut|label", "^Variant|icon|D|key"
(a split-button variant of the previous item), "~L:a,b;G:c,d;..." (layout hint), "+Name" (toggle).
Modes: R = ribbon button AND in the group dropdown; D = dropdown only; O = ribbon only (never in
the dropdown); S = the "select" text button. Map to the repo: R = a promoted command (the bold ids
in docs/ribbon-layout.md); D = a section-menu-only command; O = ribbon-only command; "^" = the
split-button variant menu that ui-kit's ribbon Out already supports; S = the VIEW/SELECT
selection-filter control. Dump the mockup's tab/group/item lists, diff them against
docs/ribbon-layout.md, and list every difference in your plan. Where they differ in placement or
promotion, the MOCKUP wins for what is visible; never invent a command.

LAYOUT ALGORITHM (port exactly, as a PURE function in crates/ui-kit, e.g. ribbon_puzzle.rs)
Each group is a grid of 6 rows x N columns: row height 10, column width 30, gap 2 (so a hero tile is
62 wide and 70 tall). Tile kinds: HERO ("xl": spans 2 columns x 6 rows) and ICON ("s": 1 column).
Icons stacked in one column share the height: 3 tiles -> 2 rows each (22 tall), 2 tiles -> 3 rows
each (34 tall), 1 tile -> 6 rows. A "key" hero spans 3 columns.
Choosing heroes for a group without a custom layout:
 - mains = items with mode R or O that are not toggles.
 - If the group has a "~" hint: heroes = items named in its L: lists; icon pool = items named in
   the other lists, in that order.
 - Else: if mains.len() <= 4 OR every main has variants -> all mains are heroes; else heroes = the
   first 3 mains that have a shortcut, topped up with mains in order (max 3). Remaining mains are
   the icon pool.
 - rest = mode-D items that are not toggles and not already placed. Candidate icons =
   pool, then rest items in the PZ_LIKELY set (Sweep, Loft, Box, Cylinder, Sphere, Rib, Thread, Coil,
   Combine, Split Body, Draft, Offset Plane, Offset Face), then the other rest items. k = count.
 - Symmetry by hero count h: h==2 -> one icon column between the heroes with up to 3 icons;
   h==1 or h==3 -> if k>=4: 2 icons left, 2 right; else if k>=2: all k (max 3) on the right;
   h==0 -> up to 3 icons on the right; h>=4 -> heroes only. For a lone hero with only a right icon
   column, alternate mirroring per group: keep a counter that increments ONLY for such groups,
   reset on every tab render, and reverse the column order when it is odd.
 - Group "Sketch/Constrain" is hand-tuned (PZ_CUSTOM): heroes Coincident, Sketch Dimension (KEY,
   3 columns wide), Equal; left icon block [Horizontal/Vertical, Parallel, Perpendicular] [Tangent,
   Concentric]; right block mirrored: [Fix/Unfix, Normal/Construction] [Collinear, Symmetry,
   MidPoint]. Port as data.
 - The Sketch "Create Sketch / New Sketch" hero is the START tool: wider margin (8 each side),
   icon 35, label 11px/700, key styling.
 - An "S" item renders as a text button (min-width 68, height 36, border, bg background, label
   11px/600 with a chevron) that opens the group's dropdown.
 - SHOWN = every tile placed. HIDDEN = items (not O, not S) not shown: they go in the group's
   title dropdown.
TILE LOOK: radius 6. Hero: bg background, transparent border, icon 28 (32 for key), label 10px/600
text-primary centred, max 2 lines, padding 2x3, gap 3; hover: accent border + shadow-sm, icon
stroke becomes accent. KEY hero: bg = accent at 9% over background, border = accent at 40%, icon
stroke accent. Icon tile: transparent bg/border, icon 16 (20 when the tile is 3 rows tall), hover:
bg background + accent border. Toggle tile on: accent 16% bg + accent border + accent icon.
Hero WITH variants: bottom padding 13 and a full-width caret strip (13 tall, 1px top border, bottom
radius 5) at its bottom, invisible until the tile is hovered or focused (always 70% visible on touch
devices); strip hover darkens it. Clicking the strip opens the variants dropdown; clicking the rest
of the tile runs the first variant.
GROUP: padding 3 8 2, 1px right border, group title row: 9px, text-muted, capitalised, line height
12, margin-top 1, centred. A group with hidden items shows a 10px chevron after its title; the
title is then a button (hover bg background) that opens the dropdown. Group content height 70, group
total = 3 + 70 + 1 + 12 + 2 = 88, ribbon = 88 + 1px line.
GROUP DROPDOWN: min-width 270, max-height 70% of the window (scrolls), padding 6, radius 10,
shadow-md, positioned under the anchor (left clamped to the window). Rows: 20px icon + 12px/500
name; shortcut right-aligned 11px muted; toggles show a 15px checkbox (accent when on). Sub-headings
(">" lines, and the parent item's name above its variants) are 10px/600 uppercase muted. Items
with mode O or S never appear.
OVERFLOW: the ribbon scrolls horizontally (thin scrollbar). Groups never collapse and there is no
" >> " overflow menu. This REPLACES ribbon::fit / Plan / Fit::Collapsed / Fit::More: remove the dead
code, keep anything other crates still call, and update crates/ui-kit/src/ribbon_tests.rs.
CONTEXT: the Sketch tab inserts after Model while a sketch is open; Drawing tabs use the same
renderer; Render keeps its own ribbon (render_workspace_ribbon.rs) restyled with the same tiles.

ICONS
The mockup draws icons procedurally (24x24 viewBox, 1.5 stroke, round caps; layers: .a accent
stroke, .f accent fill at 16%, .k solid accent dot, .d dashed). Do NOT port the whole library. First
check whether the repo's icon pipeline (crates/look) supports an accent layer; if it does, keep the
repo icons. If not, draw the repo's icons in text-secondary and switch to accent on hover. List
commands that have no icon; port only those, with attribution rows.

KEEP WORKING
Pins, drag targets, availability/"coming soon" fading, plugin ribbon groups
(plugin_menu.rs RibbonButton), command help, tooltips (name + shortcut, like the mockup's title), UI
intent catalog nodes (module_host.rs ribbon_catalog / activate_ribbon_node / take_ribbon_menu),
automation handles, collapsed:<tab>:<section> state (map it onto "hidden in dropdown" or report).

VERIFY
1. If node is available, write tools/tanit-ui/dump_ribbon_layout.js that runs the mockup's DSL
   parser and planner WITHOUT the DOM and prints, for every tab and group, the columns (tile kind,
   span, item names) as JSON. Commit it as a golden file and add a Rust test that feeds the repo's
   command ids (via a MOCKUP_NAME -> command id table) through the Rust planner and compares.
2. Unit tests for each branch of the hero/symmetry rules and for PZ_CUSTOM.
3. Scenario tests: open a group dropdown from the title; click a hero's caret strip; the Sketch tab
   appears when a sketch opens; a disabled command stays disabled.
4. Screenshots of every tab of Design and Drawing, light and dark.
Then give the REPORT from RULES.md, including the mockup-vs-docs/ribbon-layout.md diff table.