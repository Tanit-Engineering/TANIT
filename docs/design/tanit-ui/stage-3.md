Read docs/design/tanit-ui/RULES.md first, then do STAGE 3: the history bar / timeline chrome.
Branch: tanit-ui/3-history. Stages 1 and 2 must be merged first.

SCOPE
Restyle and re-lay-out the history panel. Do not change timeline data, replay logic or the
2D timeline's data model. The repo already has crates/ui-kit/src/history_bar.rs, history.rs,
history_group.rs and crates/ui-egui/src/timeline.rs, timeline_2d/, timeline_left.rs, history_rows.rs:
read them first and say in your plan which existing feature maps to which mockup piece.

MOCKUP SOURCE
HTML: <div class="history dock-bottom" id="history">. CSS: "History panel" block, "docks",
"collapsed: a small floating button", "2D timeline matrix", "history header bar at half height",
"review round 3" (hist-fab and --fab-r/--fab-b). JS: everything under window.tanitHistory (search
"tanitHistory", "hist-more", "hist-filter", "hist-strip", "hist-grip"): read it for the exact menu
entries, filter options and drag-to-float behaviour.

SPEC (final cascaded values)
STRIP MODE (default, docked at the bottom, full width under the workspace):
- bg surface, border-top 1px. Bar height 28, padding 0 8, gap 8.
- Left to right: "History" title 12px/700 text-primary; playback pill (Beginning, Back, Play, Next,
  End) with 1px border, radius 20, bg background, buttons 18x18 radius 50%, icon 11, hover bg
  surface + accent icon, disabled opacity .35; a filter button (label "All components" or the
  chosen component + 12px chevron, height 20, padding 0 8, 11px/500, 1px border, radius 6, bg
  background, hover border accent) that opens a component list; then the feature STRIP.
- Strip: flex 1, horizontal scroll with no scrollbar, gap 4, padding 2. Chip 22x22, icon 16, 1px
  border, radius 6, bg background, text-secondary; hover: accent border + text-primary. Current
  chip: accent border + 1px accent ring. Chips after the current step ("future"): opacity .38.
- Right cluster (margin-left auto, gap 2): a clock grip icon (drag it to float the panel), a "..."
  options button (18x18), a collapse chevron (18x18).
  DOCKS (chosen from the options menu): bottom (default); left and right (width 320, inside the
  workspace beside the browser, border on the inner side, chips wrap onto several rows); browser
  (docked under the browser panel, max-height 55%); floating (default width 680, min 320, resizable,
  radius 10, shadow-md, 1px border, the grip drags it). Use the repo's existing dock/placement
  concepts and Container surfaces; add a dock only where the repo has no equivalent and report it.
  COLLAPSED: the whole panel becomes a 28x28 icon button (clock, accent) floating at the
  bottom-right of the workspace, in the same column as the document-info icon and stacked directly
  ABOVE the collapsed status-bar button of stage 4 (leave a layout hook: a shared "fab column"
  anchor in shell.rs so stage 4 can reuse it). Hover: bg surface radius 6.
  MATRIX MODE (the 2D timeline): panel height min(44% of the window, 330); the bar shrinks to 20;
  the strip and filter hide; the body shows a grid: sticky section header row 30 (component name,
  tiny mono badge in accent, joint badges in info colour), step header row 34 (step numbers mono 11px
  accent, current step tinted accent 16%, future steps muted), then one row per component, row height
  44: a sticky name column (radio dot 14, name with ellipsis, eye toggle 22; active row gets a 3px
  accent inset bar on the left), cells with a 34x34 chip (icon 22; current cell tinted accent 8%
  with an accent ring; empty cells show a 3px dot; dotted 2px vertical connectors for features that
  span rows; future opacity .38; hidden rows .3). Map this onto the repo's timeline_2d; keep its
  data and interactions, change only the chrome.
  FOCUS: when the panel has keyboard focus, an inset 2px accent ring.

VERIFY
- Unit tests for dock placement maths (rects for bottom/left/right/browser/floating; collapsed fab
  rect; the fab stacking offset).
- Scenario: collapse -> fab appears bottom-right; expand; switch dock; toggle matrix mode; click
  a chip moves the current step; filter by component hides other chips.
- Screenshots: strip/matrix x light/dark x docks.
  Then give the REPORT from RULES.md.