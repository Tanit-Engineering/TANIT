TANIT UI PORT: SHARED RULES (every stage prompt starts by reading this)

GOAL
This repo is a fork of tangency-labs/solidcraft (Rust, egui). Make its chrome (top bar, workspace
selector, tabs, ribbon, history bar, status bar) match the HTML mockup
docs/design/tanit-ui/tanit_workspace.html, in looks and behaviour. HTML px = egui points, 1:1.
Four stages, one branch each: tanit-ui/1-chrome, 2-ribbon, 3-history, 4-status.

AUTHORITY
The fork owner approves this UI restructuring, so the AGENTS.md "ask the owner first" rule for
title-bar/ribbon changes is satisfied. Every OTHER AGENTS.md rule still binds.

READ FIRST
AGENTS.md; .agents/skills/solidcraft-ui, solidcraft-ui-text, solidcraft-tests,
solidcraft-agent-tools, solidcraft-performance (each SKILL.md); docs/ui-kit.md;
docs/ui-container-audit.md; docs/ribbon-layout.md; crates/theme/src/lib.rs (Tokens).

HARD RULES THAT BITE HERE
- Colours only from theme::Tokens. NEVER copy the mockup's hex values. Map each mockup variable
  (--background, --surface, --border, --text-primary/secondary/muted, --accent, --warning,
  --error, --info) to the nearest existing token and list the mapping in your report. Add a token
  in crates/theme only if none fits, with light AND dark values.
- Every panel/menu/popup/window goes through ui_kit::Container (Panel/Window/Menu). No raw egui
  hosts. Tooltips via ui_kit::BackingTooltipExt. `cargo xtask ui-containers` must pass.
- No unwrap/expect/panic/unsafe outside tests. Clippy -D warnings. Must still build for wasm
  (`cargo xtask wasm`).
- New UI strings: assets/locales/pending/<slug>.json. New icons: original SVG masters plus a row in
  attribution/pending/<slug>.md; read assets/AGENTS.md, crates/look/icons/AGENTS.md and
  STYLE_GUIDE.md first; run `cargo xtask icons` and `cargo xtask assets`.
- Everything is a command: the UI reads engine state and calls app.run/app.start. No new engine
  behaviour. Never invent commands: a mockup item with no engine command is reported, not faked.
- Keep automation handles (tab:<NAME>, panel:<tab>:<section>, collapsed:..., ribbon:add_tab, ...),
  saved toolbar preferences, user pins, drag targets, availability/"coming soon" states and
  plugin ribbon groups working. Tests are updated, never deleted to get green. Regression tests go
  in existing area files, not per-bug files.
- Layout/geometry maths is pure functions with unit tests; painting stays thin.

MOCKUP READING TIPS
The file has many CSS override blocks: the LAST matching rule wins, so the final value is not the
first one you find. Grep for these markers: "Strict Color System", "Flush layout", "Zero dead
space", "review round 4", "PUZZLE RIBBON", "RIBBON DATA", "renderRibbon", "PZ_CUSTOM",
"History panel", "Status bar:", "Ring meters", "Round 8", "review round 3", "tanitHistory".

OUT OF SCOPE (all stages)
CAD/SIM/PCB mode switch (the repo has no such modes: use the repo's existing Design / Drawing /
Render workspaces only), view cube, document-info panel, AI panel internals, log window internals,
glass sidebar, browser tree, window-control dots, donate/GitHub/Discord icons.

METHOD
1. Read the mockup parts named in your stage. 2. Write a table "mockup value -> repo constant/token".
3. Implement in small commits. 4. Run the app and screenshot per solidcraft-agent-tools, light AND
   dark, at 1440, 1024 and 700 px wide; compare with the mockup opened in a browser at the same sizes.
5. Run `cargo xtask ci`; fix everything it reports.

REPORT (final message of every stage)
Files changed; the value table with a pass/fail per row; screenshot paths; tests added/updated;
deviations from the mockup and why; mockup items with no repo equivalent; open questions.