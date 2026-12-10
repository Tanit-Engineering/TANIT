Read docs/design/tanit-ui/RULES.md first, then do STAGE 4: the status bar. Branch:
tanit-ui/4-status. Stages 1 to 3 must be merged first.

MOCKUP SOURCE
HTML: <div class="status-bar">. CSS: ".status-bar", ".shading", ".shade-btn", ".bgpick", ".bg-btn",
".meters", ".meter", ".sb-btn", ".mini-btn", "Ring meters", "compact status bar (-25%)", "Round 8",
"review round 3". JS: the shading IIFE (setShade), the "RAM / CPU / GPU METERS" IIFE, the
collapse/expand code and the --fab-r/--fab-b layout code. Repo files: crates/ui-egui/src/status_bar.rs
(498 lines), crates/ui-kit/src/status.rs, crates/ui-egui/src/viewport_status.rs,
modules/status_line.rs.

SPEC (final cascaded values)
BAR: height 27, bg surface, border-top 1px, padding 0 16 (<=900 wide: padding 0 10 and the
left slot + info texts hide). Layout is a 3-column grid: 1fr | auto | 1fr.
LEFT: the active workspace's module icon (18px, accent). Click collapses/expands the bar. KEEP the
repo's existing status message/hint text in this area (right of the icon, ellipsised) rather than
dropping information, and list that as a deliberate deviation.
CENTRE: shading group, buttons 24x20, gap 2, no border or background, icon 14 with 1.8 stroke;
hover bg = border colour at 45%; the active button shows ONLY an accent icon (no underline, no
fill). Modes in the mockup: Wireframe, Solid, Material Preview, Rendered. Map them to the repo's
actual viewport display modes; show only the ones the repo supports and report the rest. After
them, a divider (1px left border, margin-left 6, padding-left 8) and the background picker with 3
buttons: Grid, Blueprint, Plain -> map to the repo's viewport background preferences.
RIGHT (gap 14): three RING METERS (RAM, CPU, GPU): 22px SVG-style ring (stroke 5 on a 36 unit box,
r 14, track = border colour, ring = accent, round caps, starts at 12 o'clock, filled clockwise),
value text inside (7px/700, the ring colour) and a label to its right (8px/600, letter spacing 1,
opacity .8, ring colour; hidden <=600 wide); colour thresholds: value >= 70 -> warning colour,
>= 90 -> error colour; gap 12 between meters; tooltips "Memory: <text>", "CPU", "GPU". Then an "AI"
button and a "Report" button (.sb-btn: height 20, padding 0 7, 11px/500, 14px icon + label, label
hidden <=600; hover/on: bg background + 1px border + text-primary), then "Units: mm" (live value of
the document's units) and the active workspace name in place of "Mode: CAD" (no modes in this repo),
then a 20x20 collapse chevron.
COLLAPSED: the bar becomes a 28x28 icon button at the bottom-right, right-aligned to the same
column as the document-info icon, bottom 0; hover bg surface radius 6. The history fab from stage
3 stacks directly above it (use the shared fab-column anchor stage 3 left in shell.rs).

BEHAVIOUR / DATA
- AI button toggles the repo's existing assistant/agent chat panel (ui-kit assistant.rs,
  ui-egui/src/agent_chat); Report opens the repo's existing report/log or bug-report flow. If
  either does not exist, wire the nearest existing one or hide the button and report it.
- Meter values (0..100): RAM = process memory / a budget (use total system RAM when available);
  CPU = process CPU load; GPU = frame-time pressure (share of frames over 16.7 ms, since wgpu
  exposes no true load). Smooth new values: v = v + (new - v) * 0.4. Sample about once a second on a
  background task, never on the UI thread (see solidcraft-performance). On wasm where process stats
  are unavailable, use the heap size and frame pressure, or hide the meter; the wasm build must
  still pass `cargo xtask wasm` and `cargo xtask web-offline-test`.
- Put the sampler behind a small trait so tests can feed fixed values.

VERIFY
- Unit tests: ring maths (dash offset for 0/37/70/90/100), threshold colours, smoothing, the
  collapsed-fab rect, shading/background mapping.
- Scenario: switching shading updates the viewport and the pressed state; collapse/expand; the
  collapsed button stacks under the history fab.
- Screenshots light/dark at 1440/1024/700 (check the <=900 and <=600 hiding rules).
  Then give the REPORT from RULES.md, plus a short whole-project checklist comparing all four
  stages against the mockup.