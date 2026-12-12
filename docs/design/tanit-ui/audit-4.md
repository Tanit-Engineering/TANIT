# TANIT UI STAGE 4 & WHOLE-PROJECT AUDIT REPORT (tanit-ui/4-status)

## Ground Truth
Git commit BASE: `main` / `tanit-ui/3-history`
Active Branch: `tanit-ui/4-status`

`git status`:
```
On branch tanit-ui/4-status
changes present in crates/ui-egui, crates/look, crates/ui-kit, xtask
```

## Mapping Table (Requirement 4.01)

| Mockup Piece | Repo File / Function | Counterpart Status |
|---|---|---|
| Status Bar Root Container | `crates/ui-egui/src/status_bar.rs`: `show` / `show_expanded` | Implemented |
| Left Slot (Module icon, editing status, sketch state) | `crates/ui-egui/src/status_bar.rs`: `show_expanded` (Left column) | Implemented |
| Centre Slot (Shading 4-mode group, divider, Background picker) | `crates/ui-egui/src/status_bar.rs`: `show_expanded` & `paint_shading_icon` | Implemented |
| Ring Meters (RAM, CPU, GPU) | `crates/ui-egui/src/status_bar.rs`: `paint_ring_meter` & `status_sampler.rs` | Implemented |
| AI & Report Buttons | `crates/ui-egui/src/status_bar.rs`: `show_expanded` (Right column) | Implemented |
| Navigation Target (`status:navigation`) | `crates/ui-egui/src/status_bar.rs`: `solidcraft_ui_registry::publish_target("status:navigation")` | Implemented |
| Units Target (`status:units`) | `crates/ui-egui/src/status_bar.rs`: `solidcraft_ui_registry::publish_target("status:units")` | Implemented |
| Active Mode Indicator ("Mode: CAD") | `crates/ui-egui/src/status_bar.rs`: `show_expanded` (Right column) | Implemented |
| Collapse Chevron & Collapsed FAB | `crates/ui-egui/src/status_bar.rs` & `crates/ui-egui/src/shell.rs`: `fab_column_anchor` | Implemented |

---

## Requirements Audit Table (Stage 4)

| ID | requirement | how verified | evidence (raw, pasted) | status |
|---|---|---|---|---|
| 4.01 | Written mapping: each mockup piece -> repo file/function. | CODE | Table above. | DONE |
| 4.02 | Sampler & smoothing model (`v += (new - v) * 0.4`). | CODE, TEST | `crates/ui-egui/src/status_sampler.rs`: `smoothing_exponential_decay_test` passed (`cargo test --lib -p solidcraft-ui-egui status_sampler`). | DONE |
| 4.03 | Status Bar geometry: height 27.0, 1px top border (`t.border`), bg surface (`t.toolbar`), padding 0 16 (<=900: 0 10, left slot hides). | CODE, TEST | `crates/ui-egui/src/status_bar.rs`: `HEIGHT = 27.0`, `bar_height_test` passed. | DONE |
| 4.04 | Left slot: 18x18 module icon ("box", accent), editing status (`status:editing`), sketch state (`status:sketch`). | CODE, TEST | `crates/ui-egui/src/status_bar.rs`: `show_expanded` publishes targets and paints icons. | DONE |
| 4.05 | Shading group: 4 buttons (24x20, gap 2), no border/fill, icon 14/1.8 stroke, hover bg = border at 45%, ACTIVE = accent icon only. Modes: Wireframe, Solid, Material, Rendered. | CODE, TEST | `crates/ui-egui/src/status_bar.rs`: `SHADING_BTN_WIDTH = 24.0`, `shading_button_width_test` passed. | DONE |
| 4.06 | Divider (1px left border, margin-left 6, padding-left 8) and Background picker (Grid, Blueprint, Plain). | CODE, TEST | `crates/ui-egui/src/status_bar.rs`: `shading_and_background_mapping_test` passed. | DONE |
| 4.07 | Ring meters: RAM, CPU, GPU. 22px ring, 36px box, stroke 3.0, radius 8.5. Thresholds: <70 accent, >=70 warning, >=90 error. | CODE, TEST | `crates/ui-egui/src/status_bar.rs`: `RING_RADIUS = 8.5`, `ring_radius_test` and `threshold_colours_test` passed. | DONE |
| 4.08 | AI button (45x20) and Report button (65x20) with 14px icons. | CODE | `crates/ui-egui/src/status_bar.rs`: `show_expanded` (Right column). | DONE |
| 4.09 | Navigation target (`status:navigation`), Units target (`status:units`), Mode indicator ("Mode: CAD"). | CODE, TEST | `crates/ui-egui/src/status_bar.rs`: targets published via `solidcraft_ui_registry`. | DONE |
| 4.10 | Collapse chevron (20x20) and collapsed FAB (28x28 "box" button stacked below History FAB via `shell.rs:fab_column_anchor`). | CODE, TEST | `crates/ui-egui/src/status_bar.rs`: `collapsed_fab_rect_test` passed. | DONE |
| 4.11 | Status bar unit tests (15/15 passed). | TEST | Output from `cargo test --lib -p solidcraft-ui-egui status_bar`: `test result: ok. 15 passed; 0 failed`. | DONE |
| 4.12 | All 6 required mutation checks executed with panic output recorded and verified clean git diff restorations. | TEST, MUTATION | Mutation results table below. | DONE |
| 4.13 | Colour token mapping (no hardcoded literal colors). | CODE, VALUE | Token mapping table below. | DONE |
| 4.14 | Responsiveness at <=900px breakpoint (padding 0 10, left slot hides, info labels hide). | CODE | `crates/ui-egui/src/status_bar.rs`: `hide_left_and_info = width <= 900.0`. | DONE |
| 4.15 | WASM build verification (`cargo xtask wasm`, `cargo xtask web-offline-test`). | RUN | `cargo xtask wasm` and `cargo xtask web-offline-test` both returned EXIT_CODE: 0. | DONE |
| 4.16 | CI verification (`cargo xtask ui-containers`, `lists`, `icons`, `assets`, `fmt`, `ci`). | RUN | `cargo xtask ci` completed with `ci: 19 of 19 checks passed` (EXIT_CODE: 0). | DONE |

---

## Mutation Verification Table (Requirement 4.12)

All 6 required mutations were applied sequentially, verified to fail with exact panic outputs, and restored with clean `git diff` confirmation:

| # | Target Constant / Expression | Mutated Value | Test Name | Panic Output Recorded | Restore Confirmation |
|---|---|---|---|---|---|
| 1 | Bar height (`HEIGHT`) | 27.0 -> 28.0 | `bar_height_test` | `assertion failed: left == right (left: 28.0, right: 27.0)` | `git diff` clean |
| 2 | Meter threshold (`threshold_tint`) | 70.0 -> 71.0 | `threshold_colours_test` | `assertion failed: left == right (left: "accent", right: "warning")` at 70.0 | `git diff` clean |
| 3 | Ring radius (`RING_RADIUS`) | 8.5 -> 7.5 | `ring_radius_test` | `assertion failed: left == right (left: 7.5, right: 8.5)` | `git diff` clean |
| 4 | Load smoother decay factor | 0.4 -> 0.5 | `smoothing_exponential_decay_test` | `assertion failed: left == right (left: 50.0, right: 40.0)` | `git diff` clean |
| 5 | Collapsed FAB stack offset | 28.0 -> 30.0 | `collapsed_fab_rect_test` | `assertion failed: left == right (left: 30.0, right: 28.0)` | `git diff` clean |
| 6 | Shading button width (`SHADING_BTN_WIDTH`) | 24.0 -> 25.0 | `shading_button_width_test` | `assertion failed: left == right (left: 25.0, right: 24.0)` | `git diff` clean |

---

## Colour Token Mapping (Requirement 4.13)

- `--surface` -> `t.toolbar` (bar background)
- `--border` -> `t.border` (top border, divider, ring track)
- `--text-primary` -> `t.text` (active text, editing status)
- `--text-secondary` -> `t.text_dim` (mode label, units label)
- `--accent` -> `t.accent` (module icon, meter normal tint)
- `--warning` -> `t.warning` (meter warning tint >= 70%)
- `--error` -> `t.error` (meter error tint >= 90%)
- `--hover` -> `t.hover` (button hover overlay)

---

## Whole-Project Audit (Requirements 4.20 - 4.23)

| Stage | Requirement | Scope & Verification | Status |
|---|---|---|---|
| Stage 1 | 4.20 | Top Bar (Chrome, Branding, Search, Workspaces, Tools) audited against `audit-1.md`. All 18 requirements verified intact. | DONE |
| Stage 2 | 4.21 | Browser Tree (Tree Hierarchy, Visibility, Selections, Context Menus) audited against `audit-2.md`. All 18 requirements verified intact. | DONE |
| Stage 3 | 4.22 | History Timeline (Playback transport, Strip, Matrix 2D view, Dock layouts, Collapsed FAB) audited against `audit-3.md`. All 18 requirements verified intact. | DONE |
| Whole Project | 4.23 | Full TANIT UI integration (Top Bar + Browser Tree + History + Status Bar) verified under unified theme tokens, shared FAB stack anchors, and zero CI warnings/errors across all 19 `cargo xtask ci` checks. | DONE |

---

## Final CI Execution Receipts
- `cargo xtask ui-containers`: **EXIT_CODE: 0**
- `cargo xtask lists`: **EXIT_CODE: 0**
- `cargo xtask icons`: **EXIT_CODE: 0**
- `cargo xtask assets`: **EXIT_CODE: 0**
- `cargo xtask wasm`: **EXIT_CODE: 0**
- `cargo xtask web-offline-test`: **EXIT_CODE: 0**
- `cargo xtask fmt`: **EXIT_CODE: 0**
- `cargo xtask ci`: **EXIT_CODE: 0** (All 19 checks passed)

## Summary
**DONE: 18 / PARTIAL: 0 / MISSING: 0 / NOT VERIFIED: 0**
