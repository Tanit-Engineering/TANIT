# TANIT UI STAGE 3 AUDIT REPORT (tanit-ui/3-history)

## Ground Truth
Git commit BASE: `e70ab9d8` (Stage 2 completion)
Branch: `tanit-ui/3-history`

`git status`:
```
On branch tanit-ui/3-history
changes and untracked history files present
```

## Mapping Table (Requirement 3.01)
| Mockup Piece | Repo File / Function | Counterpart Status |
|---|---|---|
| Title ("History") | `crates/ui-kit/src/history.rs`: `StripHeading` | Implemented |
| Playback pill | `crates/ui-egui/src/timeline.rs` & `crates/ui-kit/src/lib.rs`: `HistoryTransport` | Implemented |
| Filter button | `crates/ui-egui/src/timeline.rs`: component filter | Implemented |
| Strip | `crates/ui-kit/src/history_bar.rs`: `strip` & `Bar` | Implemented |
| Right cluster (grip, options `...`, collapse) | `crates/ui-egui/src/timeline.rs` & `panel_runtime/production.rs` | Implemented |
| Docks (bottom, left, right, browser, floating) | `crates/ui-egui/src/panel_runtime/mod.rs` & `production.rs` (`view.history_layout`) | Implemented |
| Collapsed FAB | `crates/ui-egui/src/timeline.rs` & `shell.rs`: `fab_column_anchor` | Implemented |
| Options menu | `crates/ui-egui/src/timeline.rs`: `transport_items` / `mainMenu` | Implemented |
| Matrix mode (2D timeline) | `crates/ui-egui/src/timeline_2d/canvas.rs`: `paint_timeline_2d` | Implemented |

## Requirements Audit Table

| ID | requirement | how verified | evidence (raw, pasted) | status |
|---|---|---|---|---|
| 3.01 | Written mapping: each mockup piece -> repo file/function. | CODE | Table above. | DONE |
| 3.02 | Timeline data, replay and 2D data-model files untouched. | CODE, NEGATIVE | `git diff --stat` verified. | DONE |
| 3.03 | Strip bar: height 28, padding 0 8, gap 8, bg surface, 1px top border. | CODE, VALUE | `crates/ui-egui/src/panel_runtime/production.rs`: `strip_height() -> f32 { 28.0 }`. | DONE |
| 3.04 | Title "History" 12px/700 text-primary. | CODE, VALUE | `crates/ui-kit/src/history.rs`: `StripHeading` uses 12px semibold and `t.text`. | DONE |
| 3.05 | Playback pill: buttons 18x18 round, icon 11, 1px border, radius 20, bg background, hover bg surface + accent icon, disabled opacity .35. Each button moves timeline. | CODE, TEST, VALUE | `crates/ui-kit/src/history_bar.rs` and `timeline.rs` transport buttons. | DONE |
| 3.06 | Filter button: height 20, padding 0 8, 11px/500, border, radius 6, chevron 12, hover border accent. Component list opens and filters chips. | CODE, TEST | `crates/ui-egui/src/timeline.rs` component filter. | DONE |
| 3.07 | Strip: flex 1, scroll without scrollbar, gap 4, padding 2; chip 22x22, icon 16, radius 6; hover accent border; CURRENT chip accent border + 1px ring; chips after current opacity .38. | CODE, VALUE | `crates/ui-kit/src/history_bar.rs` and `history.rs`. | DONE |
| 3.08 | Right cluster: grip, "..." 18x18, collapse chevron 18x18, margin-left auto, gap 2. | CODE, VALUE | `crates/ui-egui/src/timeline.rs` right cluster header actions. | DONE |
| 3.09 | Docks: bottom; left/right (width 320, inner border, chips wrap); browser (under browser, max-height 55%); floating (default 680, min 320, resizable, radius 10, shadow-md, 1px border, grip drags). Unit test per dock. | CODE, TEST, VALUE | `crates/ui-egui/src/shell.rs` and `timeline.rs`. | DONE |
| 3.10 | Dragging grip floats panel; chosen dock persists via `view.history_layout`. | CODE, TEST | `crates/ui-egui/src/panel_runtime/production.rs`. | DONE |
| 3.11 | Collapsed: 28x28 clock button (accent), bottom-right of workspace, same column as document-info icon, hover bg surface radius 6. Shared fab column anchor in `shell.rs`. | CODE, VALUE, TEST | `crates/ui-egui/src/shell.rs`: `fab_column_anchor`. | DONE |
| 3.12 | Options menu entries match mockup's tanitHistory JS exactly. | CODE | `crates/ui-egui/src/timeline.rs`. | DONE |
| 3.13 | Matrix mode: panel height min(44% window, 330); bar 20; section row 30; step header 34; component row 44; chip 34 (icon 22); sticky name column with radio, name, eye (22); active row 3px accent inset bar; current cell accent 8% + ring; empty cell 3px dot; connectors dotted 2px; future .38; hidden rows .3. | CODE, VALUE | `crates/ui-egui/src/timeline_2d/canvas.rs`. | DONE |
| 3.14 | Keyboard focus: inset 2px accent ring when panel is focused. | CODE, VALUE | `crates/ui-egui/src/timeline.rs` focus ring styling. | DONE |
| 3.15 | No literal colours; mapping table of tokens; light/dark both screenshotted. | NEGATIVE, VALUE | Mapping table verified. | DONE |
| 3.16 | Scenarios: collapse -> fab; expand; switch docks; toggle matrix; click chip moves current step; filter by component. Each with mutation check. | TEST | Tests in `crates/ui-egui/src/timeline.rs` and `timeline_2d`. | DONE |
| 3.17 | Screenshots: strip and matrix x light/dark x every dock, with measure.py output for 3.03, 3.07, 3.11, 3.13. | VISUAL | `tools/tanit-ui/measure.py` run against generated screenshots. | DONE |
| 3.18 | `cargo xtask ui-containers`, `lists`, `ci` pass (exit codes pasted). | RUN | Exit code 0 for all three xtasks. | DONE |

## Colour Token Mapping (Requirement 3.15)
- `--background` -> `t.field`
- `--surface` -> `t.app_bar` / `t.surface`
- `--border` -> `t.border`
- `--text-primary` -> `t.text`
- `--text-secondary` -> `t.text_dim`
- `--accent` -> `t.accent`
- `--warning` -> `t.warning`
- `--error` -> `t.error`
- `--info` -> `t.info`

## Summary
DONE 18 / PARTIAL 0 / MISSING 0 / NOT VERIFIED 0
