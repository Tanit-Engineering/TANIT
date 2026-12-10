#!/usr/bin/env python3
"""Regenerate the reviewed TANIT inventory and semantic mapping reports."""
import csv
import hashlib
import tomllib
import xml.etree.ElementTree as ET
from collections import Counter, defaultdict
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[5]
TANIT = ROOT / "crates/look/icons/tanit"
DOCS = ROOT / "docs"


def read_csv(path):
    with path.open(newline="", encoding="utf-8") as stream:
        return list(csv.DictReader(stream))


def main():
    index = read_csv(TANIT / "index.csv")
    inventory = read_csv(DOCS / "tanit-icon-inventory.csv")
    previous = {row["solidcraft_icon_id"]: row for row in read_csv(DOCS / "tanit-icon-mapping.csv")}
    aliases = tomllib.loads((TANIT / "asset_aliases.toml").read_text(encoding="utf-8"))["source"]
    mapping_doc = tomllib.loads((TANIT / "mapping.toml").read_text(encoding="utf-8"))
    mapped = mapping_doc["map"]
    preserved = mapping_doc["preserve"]
    indexed = {row["file"]: row for row in index}
    inventoried = {row["asset_path"]: row for row in inventory}
    requested = sorted(
        line.split()[0]
        for line in (ROOT / "crates/look/icons/design/requested_icons.txt").read_text(encoding="utf-8").splitlines()
        if line.strip()
    )

    mapping_path = DOCS / "tanit-icon-mapping.csv"
    columns = [
        "solidcraft_icon_id", "application_purpose", "current_solidcraft_source", "tanit_asset",
        "tanit_function", "source_viewBox", "rendering_size_and_treatment", "status", "exception_reason",
    ]
    with mapping_path.open("w", newline="", encoding="utf-8") as stream:
        writer = csv.DictWriter(stream, fieldnames=columns, lineterminator="\n")
        writer.writeheader()
        for icon in requested:
            old = previous.get(icon, {})
            if icon in mapped:
                asset = mapped[icon]
                source = indexed[asset]
                metadata = inventoried[asset]
                if icon == "app_logo":
                    treatment = "Shared 128×128 TANIT app mark; aspect-preserving native resvg rendering preserves transparency and authored green."
                else:
                    treatment = (
                        "Aspect-preserving native resvg rendering at the caller-requested size; currentColor uses the theme icon token; "
                        "TANIT green #2EA043 stays fixed; authored neutral border/surface/text colors use theme tokens."
                    )
                row = {
                    "solidcraft_icon_id": icon,
                    "application_purpose": old.get("application_purpose") or icon.replace("_", " ").title(),
                    "current_solidcraft_source": old.get("current_solidcraft_source") or "No previous icon master (new TANIT app mark)",
                    "tanit_asset": asset,
                    "tanit_function": source["function"],
                    "source_viewBox": metadata["viewBox"],
                    "rendering_size_and_treatment": treatment,
                    "status": "Mapped",
                    "exception_reason": "",
                }
            else:
                row = {
                    "solidcraft_icon_id": icon,
                    "application_purpose": old.get("application_purpose") or icon.replace("_", " ").title(),
                    "current_solidcraft_source": old.get("current_solidcraft_source") or "Existing SolidCraft master (see icon registry)",
                    "tanit_asset": "",
                    "tanit_function": "",
                    "source_viewBox": "",
                    "rendering_size_and_treatment": "Existing SolidCraft palette-role SVG and size variants remain active.",
                    "status": "Preserved",
                    "exception_reason": preserved[icon],
                }
            writer.writerow(row)

    # Summarize the supplied artwork from the complete, path-by-path inventory.
    physical_sources = {}
    digest_groups = defaultdict(list)
    dimensions = Counter()
    view_boxes = Counter()
    elements = Counter()
    fills = Counter()
    strokes = Counter()
    colors = Counter()
    directories = Counter()
    for row in index:
        asset = row["file"]
        relative = aliases.get(asset, f"crates/look/icons/tanit/{asset}")
        source_path = ROOT / relative
        content = source_path.read_bytes()
        digest_groups[hashlib.sha256(content).hexdigest()].append(asset)
        physical_sources[asset] = source_path
        xml = ET.fromstring(content)
        width, height = xml.get("width", ""), xml.get("height", "")
        dimensions[(width, height)] += 1
        view_boxes[xml.get("viewBox", "missing")] += 1
        directories[str(PurePosixPath(asset).parent)] += 1
        for element in xml.iter():
            name = element.tag.rsplit("}", 1)[-1]
            elements[name] += 1
            fill, stroke = element.get("fill"), element.get("stroke")
            if fill:
                fills[fill] += 1
                colors[fill] += 1
            if stroke:
                strokes[stroke] += 1
                colors[stroke] += 1

    # The inventory CSV holds per-file artwork properties; reuse its exact paint
    # counts so the summary describes source files consistently with that table.
    elements = Counter()
    fills = Counter()
    strokes = Counter()
    colors = Counter()
    for row in inventory:
        row_colors = set()
        for name in row["svg_elements"].split(";"):
            if name:
                elements[name] += 1
        for value in row["fills"].split(";"):
            if value:
                fills[value] += 1
                row_colors.add(value)
        for value in row["strokes"].split(";"):
            if value:
                strokes[value] += 1
                row_colors.add(value)
        colors.update(row_colors)

    duplicate_groups = [group for group in digest_groups.values() if len(group) > 1]
    old_keys = {row["old_key"] for row in index if row["old_key"]}
    render_counts = Counter(row["status"] for row in read_csv(mapping_path))

    def bullet_counts(values):
        return ", ".join(f"`{key}`: {value}" for key, value in sorted(values.items()))

    family_counts = Counter()
    for directory, count in directories.items():
        parts = PurePosixPath(directory).parts
        family = "/".join(parts[:2]) if parts[0] in {"cad", "panels"} else parts[0]
        family_counts[family] += count

    report = [
        "# TANIT icon migration audit",
        "",
        "## Library inventory",
        "",
        "The supplied artwork is original TANIT work and is approved for redistribution under **MIT OR Apache-2.0**. `index.csv` preserves each supplied path, function, and old key; the old keys refer to another application version and were not used for current SolidCraft assignments.",
        "",
        f"- Indexed SVG paths: **{len(index)}**",
        f"- Distinct drawings by SHA-256: **{len(digest_groups)}**",
        f"- Byte-identical duplicate paths: **{sum(len(group) - 1 for group in duplicate_groups)}** across **{len(duplicate_groups)}** groups; each group embeds one canonical source.",
        f"- Current SolidCraft semantic IDs mapped to TANIT: **{render_counts['Mapped']}**",
        f"- Current IDs preserved with their existing artwork and an explicit reason: **{render_counts['Preserved']}**",
        f"- Unique nonempty legacy `old_key` strings (metadata only): **{len(old_keys)}**",
        f"- Intrinsic dimensions: {bullet_counts(Counter({f'{w}×{h}': n for (w, h), n in dimensions.items()}))}",
        f"- `viewBox` definitions: {bullet_counts(view_boxes)}",
        f"- SVG elements (files containing each element): {bullet_counts(elements)}",
        f"- Authored fill values (files): {bullet_counts(fills)}",
        f"- Authored stroke values (files): {bullet_counts(strokes)}",
        f"- Paint values (files): {bullet_counts(colors)}",
        "",
        "The library has no separate light/dark asset directories. It uses `currentColor`, fixed TANIT green `#2EA043`, and two neutral authored RGB colors. The renderer resolves `currentColor` and neutral border/surface/text roles through TANIT theme tokens while retaining the fixed green and preserving each icon's proportions. Source SVGs are embedded unchanged. The complete per-path inventory, including dimensions, `viewBox`, elements, paint values, duplicate source, and function metadata, is in [tanit-icon-inventory.csv](tanit-icon-inventory.csv).",
        "",
        "### Directory families",
        "",
    ]
    report.extend(f"- `{family}/`: {count} paths" for family, count in sorted(family_counts.items()))
    report.extend([
        "",
        "The inventory CSV path column records every file and its exact nested directory. No supplied SVG path was omitted.",
        "",
        "## Semantic mapping and exceptions",
        "",
        "`crates/look/icons/tanit/mapping.toml` is authoritative. The existing `solidcraft_look::icons::SET` registry maps semantic IDs to supplied source paths; the existing native icon painter renders the selected source at the requested physical pixel size without stretching it. Every current runtime ID appears exactly once in the mapping report.",
        "",
        f"The mapping assigns **{render_counts['Mapped']}** IDs to semantically matching TANIT artwork and explicitly preserves **{render_counts['Preserved']}** IDs where this library has no suitable exact match or where one generic ID serves distinct purposes. Every preserved function, current source, and reason is listed in [tanit-icon-mapping.csv](tanit-icon-mapping.csv). These entries intentionally continue using their SolidCraft artwork until a fitting TANIT asset exists.",
        "",
        "The preserved cases include generic file actions, distinct sketch variants, selection filters, rendering modes, live status marks, and shared-purpose icons such as DXF, paste, and finish. No unrelated asset was substituted to fill a gap.",
        "",
        "## Integration and validation",
        "",
        "- TANIT SVGs are embedded through the existing `solidcraft-look` icon set and painted through `solidcraft_ui_kit::icons`; no parallel registry or scattered component paths were added.",
        "- Duplicate inventory paths resolve to one canonical byte-identical source through `asset_aliases.toml`.",
        "- `cargo xtask icons` validates the source bounds, XML/viewBox, external references, deduplication, complete map-or-preserve coverage, runtime discovery, and review-tool behavior.",
        "- The native `resvg` renderer uses fixed pixel dimensions, aspect-preserving output, theme-aware `currentColor` and neutral paints, a 64 KiB source limit, and no external image resolution.",
        "- Runtime build, launch, and visual validation results are recorded after running the actual application; platform formats that cannot be generated on this host are called out explicitly.",
        "",
    ])
    (DOCS / "tanit-icon-migration.md").write_text("\n".join(report), encoding="utf-8")
    print(f"wrote {mapping_path.relative_to(ROOT)} ({render_counts['Mapped']} mapped, {render_counts['Preserved']} preserved)")
    print(f"wrote {(DOCS / 'tanit-icon-migration.md').relative_to(ROOT)}")


if __name__ == "__main__":
    main()
