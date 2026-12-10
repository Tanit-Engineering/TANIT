# TANIT SVG icon library

This directory contains the original TANIT icon library supplied for this migration. The artwork is approved for redistribution under **MIT OR Apache-2.0**.

`index.csv` preserves the supplied file path and function metadata. Its `old_key` column belongs to another application version and is not used for SolidCraft icon assignments. The current application mapping is in `mapping.toml`; every current runtime icon is either mapped to a semantically appropriate TANIT file or listed in `[preserve]` with a reason.

The inventory contains all 530 supplied SVG paths. Byte-identical artwork is stored once; `asset_aliases.toml` resolves duplicate inventory paths to that canonical source. The application embeds the full inventory through the existing `solidcraft-look` icon set and renders it with the native `resvg` renderer. The SVG source is unchanged. Runtime rendering resolves `currentColor` and the TANIT border, surface and text colors through theme tokens while preserving the fixed TANIT green.

Run `cargo xtask icons` to validate the SVG sources, source aliases, semantic mapping, and preservation coverage.
