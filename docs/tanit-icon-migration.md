# TANIT icon migration audit

## Library inventory

The supplied artwork is original TANIT work and is approved for redistribution under **MIT OR Apache-2.0**. `index.csv` preserves each supplied path, function, and old key; the old keys refer to another application version and were not used for current SolidCraft assignments.

- Indexed SVG paths: **530**
- Distinct drawings by SHA-256: **426**
- Byte-identical duplicate paths: **104** across **64** groups; each group embeds one canonical source.
- Current SolidCraft semantic IDs mapped to TANIT: **310**
- Current IDs preserved with their existing artwork and an explicit reason: **141**
- Unique nonempty legacy `old_key` strings (metadata only): **370**
- Intrinsic dimensions: `128×128`: 2, `18×16`: 1, `24×24`: 524, `36×36`: 3
- `viewBox` definitions: `0 0 128 128`: 2, `0 0 18 16`: 1, `0 0 24 24`: 524, `0 0 36 36`: 3
- SVG elements (files containing each element): `circle`: 180, `ellipse`: 18, `g`: 50, `line`: 3, `path`: 494, `polygon`: 1, `polyline`: 3, `rect`: 7, `svg`: 530, `text`: 14
- Authored fill values (files): `currentColor`: 23, `rgb(0, 0, 0)`: 3, `rgb(246, 248, 250)`: 15, `rgb(46, 160, 67)`: 195
- Authored stroke values (files): `currentColor`: 517, `rgb(208, 215, 222)`: 3, `rgb(46, 160, 67)`: 423
- Paint values (files): `currentColor`: 526, `rgb(0, 0, 0)`: 3, `rgb(208, 215, 222)`: 3, `rgb(246, 248, 250)`: 15, `rgb(46, 160, 67)`: 445

The library has no separate light/dark asset directories. It uses `currentColor`, fixed TANIT green `#2EA043`, and two neutral authored RGB colors. The renderer resolves `currentColor` and neutral border/surface/text roles through TANIT theme tokens while retaining the fixed green and preserving each icon's proportions. Source SVGs are embedded unchanged. The complete per-path inventory, including dimensions, `viewBox`, elements, paint values, duplicate source, and function metadata, is in [tanit-icon-inventory.csv](tanit-icon-inventory.csv).

### Directory families

- `cad/design/`: 372 paths
- `cad/drawing/`: 45 paths
- `document-tabs/`: 7 paths
- `module-switcher/`: 3 paths
- `panels/ai-assistant/`: 4 paths
- `panels/browser/`: 6 paths
- `panels/browser-tree/`: 33 paths
- `panels/history/`: 27 paths
- `panels/report-log/`: 2 paths
- `ribbon/`: 1 paths
- `status-bar/`: 6 paths
- `top-bar/`: 13 paths
- `unused/`: 3 paths
- `viewport/`: 8 paths

The inventory CSV path column records every file and its exact nested directory. No supplied SVG path was omitted.

## Semantic mapping and exceptions

`crates/look/icons/tanit/mapping.toml` is authoritative. The existing `solidcraft_look::icons::SET` registry maps semantic IDs to supplied source paths; the existing native icon painter renders the selected source at the requested physical pixel size without stretching it. Every current runtime ID appears exactly once in the mapping report.

The mapping assigns **310** IDs to semantically matching TANIT artwork and explicitly preserves **141** IDs where this library has no suitable exact match or where one generic ID serves distinct purposes. Every preserved function, current source, and reason is listed in [tanit-icon-mapping.csv](tanit-icon-mapping.csv). These entries intentionally continue using their SolidCraft artwork until a fitting TANIT asset exists.

The preserved cases include generic file actions, distinct sketch variants, selection filters, rendering modes, live status marks, and shared-purpose icons such as DXF, paste, and finish. No unrelated asset was substituted to fill a gap.

## Integration and validation

- TANIT SVGs are embedded through the existing `solidcraft-look` icon set and painted through `solidcraft_ui_kit::icons`; no parallel registry or scattered component paths were added.
- Duplicate inventory paths resolve to one canonical byte-identical source through `asset_aliases.toml`.
- `cargo xtask icons` validates the source bounds, XML/viewBox, external references, deduplication, complete map-or-preserve coverage, runtime discovery, and review-tool behavior.
- The native `resvg` renderer uses fixed pixel dimensions, aspect-preserving output, theme-aware `currentColor` and neutral paints, a 64 KiB source limit, and no external image resolution.
- Runtime build, launch, and visual validation results are recorded after running the actual application; platform formats that cannot be generated on this host are called out explicitly.
