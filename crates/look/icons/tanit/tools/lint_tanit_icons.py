#!/usr/bin/env python3
"""Validate the imported TANIT icon inventory, sources, and current SolidCraft mapping."""
import csv
import hashlib
import sys
import tomllib
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[5]
TANIT = ROOT / "crates/look/icons/tanit"
REQUESTED = ROOT / "crates/look/icons/design/requested_icons.txt"


def fail(message):
    print(message, file=sys.stderr)
    raise SystemExit(1)


try:
    with (TANIT / "index.csv").open(newline="", encoding="utf-8") as stream:
        reader = csv.DictReader(stream)
        rows = list(reader)
    if reader.fieldnames != ["file", "function", "old_key"]:
        fail("index.csv: expected the original file,function,old_key columns")
    files = [row["file"] for row in rows]
    if len(files) != len(set(files)) or not rows:
        fail("index.csv: duplicate paths or empty inventory")

    source_aliases = tomllib.loads((TANIT / "asset_aliases.toml").read_text(encoding="utf-8")).get("source", {})
    inventory = set(files)
    if set(source_aliases) - inventory:
        fail("asset_aliases.toml: source aliases outside index.csv")

    groups = defaultdict(list)
    source_paths = {}
    unique_physical = set()
    for row in rows:
        relative = Path(row["file"])
        if relative.is_absolute() or relative.suffix.lower() != ".svg" or any(part in {".", ".."} for part in relative.parts):
            fail(f"index.csv: unsafe SVG path {row['file']!r}")
        source_relative = Path(source_aliases.get(row["file"], f"crates/look/icons/tanit/{row['file']}"))
        source_path = (ROOT / source_relative).resolve()
        if not source_path.is_relative_to(ROOT) or not source_path.is_file():
            fail(f"{row['file']}: source is missing or escapes the repository ({source_relative})")
        try:
            content = source_path.read_bytes()
            xml_root = ET.fromstring(content)
        except (OSError, ET.ParseError) as error:
            fail(f"{row['file']}: cannot read SVG XML: {error}")
        if not xml_root.tag.endswith("svg"):
            fail(f"{row['file']}: root element is not SVG")
        if len(content) > 64 * 1024:
            fail(f"{row['file']}: source exceeds the 64 KiB renderer limit")
        view_box = xml_root.get("viewBox")
        if not view_box:
            fail(f"{row['file']}: missing viewBox")
        for element in xml_root.iter():
            for attr, value in element.attrib.items():
                if attr.endswith("href") and value and not value.startswith(("#", "data:")):
                    fail(f"{row['file']}: external SVG reference is not permitted: {value!r}")
        digest = hashlib.sha256(content).hexdigest()
        groups[digest].append(row["file"])
        source_paths[row["file"]] = source_path
        if source_path.is_relative_to(TANIT.resolve()):
            unique_physical.add(source_path.relative_to(TANIT.resolve()).as_posix())

    physical = {path.relative_to(TANIT).as_posix() for path in TANIT.rglob("*.svg")}
    if physical != unique_physical:
        fail(f"TANIT SVG tree differs from canonical inventory sources: extra={sorted(physical-unique_physical)}, missing={sorted(unique_physical-physical)}")

    alias_count = sum(len(paths) - 1 for paths in groups.values())
    if len(source_aliases) != alias_count + 1:
        fail(f"asset_aliases.toml: expected {alias_count} duplicate rows plus the shared app-logo source")
    for digest, paths in groups.items():
        actual_sources = {source_paths[path] for path in paths}
        if len(actual_sources) != 1:
            fail(f"identical source group is copied more than once: {paths}")

    requested = {line.split()[0] for line in REQUESTED.read_text(encoding="utf-8").splitlines() if line.strip()}
    mapping = tomllib.loads((TANIT / "mapping.toml").read_text(encoding="utf-8"))
    mapped = mapping.get("map", {})
    preserved = mapping.get("preserve", {})
    if set(mapped) & set(preserved) or set(mapped) | set(preserved) != requested:
        fail("mapping.toml must account for every requested icon exactly once")
    for icon, asset in mapped.items():
        if asset not in inventory:
            fail(f"mapping {icon}: unknown TANIT asset {asset}")
    if not mapped.get("app_logo") == "top-bar/app-logo.svg":
        fail("mapping app_logo: the TANIT app logo must use its indexed asset")
    for icon, reason in preserved.items():
        if not isinstance(reason, str) or not reason.strip():
            fail(f"preserve {icon}: a reason is required")

except OSError as error:
    fail(str(error))
except tomllib.TOMLDecodeError as error:
    fail(f"invalid TOML: {error}")

view_boxes = defaultdict(int)
for row in rows:
    root = ET.parse(source_paths[row["file"]]).getroot()
    view_boxes[root.get("viewBox", "missing")] += 1
print(
    f"TANIT icons: {len(rows)} inventory entries, {len(groups)} distinct drawings, "
    f"{alias_count} byte-identical duplicates, {len(mapped)} mapped and {len(preserved)} preserved; "
    f"viewBoxes={dict(sorted(view_boxes.items()))}"
)
