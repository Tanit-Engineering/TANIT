#!/usr/bin/env python3
"""Resolve a TANIT release tag (see VERSIONING.md) into the values the release workflow needs.

    version.py <tag> [--cargo-toml Cargo.toml] [--github-output FILE]

Prints key=value lines (also appended to --github-output). Exits 1 with a clear message on any
tag that does not follow the NATO scheme, or whose Cargo.toml version does not match it: a binary
must report the version of the release it is published under.

Tag grammar:  v<Generation><N>.<0|5>[.<patch>]     e.g. vAlpha1.0  vAlpha1.5  vBravo2.0  vAlpha1.0.1
  stable   : N == 1, half == 0 (vX1.0 and its patches vX1.0.n)       -> prerelease=false
  unstable : everything else                                         -> prerelease=true

Cargo version : <N>.<half>.<patch>-<generation lower>   (vAlpha1.5 -> 1.5.0-alpha)
Numeric version (installers, deb/rpm/pkg, MSI, MSIX, macOS pkg): must grow with every release,
across generations too, so it cannot be the Cargo version (1.0.0-bravo would sort *before*
1.5.0-alpha):   <generation index>.<N>.<half*100 + patch>   (vAlpha1.5 -> 1.1.500, vBravo1.0 -> 2.1.0)
"""
import argparse
import re
import sys

GENERATIONS = [
    "Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliett",
    "Kilo", "Lima", "Mike", "November", "Oscar", "Papa", "Quebec", "Romeo", "Sierra", "Tango",
    "Uniform", "Victor", "Whiskey", "Xray", "Yankee", "Zulu",
]
TAG_RE = re.compile(
    r"^v(?P<gen>%s)(?P<n>[1-9][0-9]{0,2})\.(?P<half>[05])(?:\.(?P<patch>[1-9][0-9]{0,1}))?$"
    % "|".join(GENERATIONS)
)


def resolve(tag: str) -> dict:
    m = TAG_RE.match(tag)
    if not m:
        raise ValueError(
            f"tag {tag!r} is not a valid TANIT release tag. Expected v<Generation><N>.<0|5>[.<patch>], "
            "for example vAlpha1.0, vAlpha1.5, vBravo1.0, vAlpha1.0.1 (VERSIONING.md)."
        )
    gen, n, half, patch = m["gen"], int(m["n"]), int(m["half"]), int(m["patch"] or 0)
    stable = n == 1 and half == 0
    if patch and not stable:
        raise ValueError(f"{tag}: patch releases are only defined on stable milestones (vX1.0.n)")
    numeric = (GENERATIONS.index(gen) + 1, n, half * 100 + patch)
    if numeric[0] > 255 or numeric[1] > 255 or numeric[2] > 65535:
        raise ValueError(f"{tag}: numeric version {numeric} exceeds the MSI limits")
    return {
        "tag": tag,
        "asset_version": tag[1:],
        "generation": gen,
        "stable": "true" if stable else "false",
        "prerelease": "false" if stable else "true",
        "status_label": "STABLE" if stable else "UNSTABLE \u2014 NOT FOR PRODUCTION",
        "cargo_version": f"{n}.{half}.{patch}-{gen.lower()}",
        "numeric_version": "%d.%d.%d" % numeric,
        "msix_version": "%d.%d.%d.0" % numeric,
    }


def tag_from_cargo(version: str) -> str:
    """1.0.0-alpha -> vAlpha1.0, 1.5.0-alpha -> vAlpha1.5, 1.0.1-bravo -> vBravo1.0.1."""
    m = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)-([a-z]+)", version)
    if not m:
        raise ValueError(f"Cargo version {version!r} is not <N>.<half>.<patch>-<generation> (VERSIONING.md)")
    n, half, patch, gen = m.groups()
    return f"v{gen.capitalize()}{n}.{half}" + (f".{patch}" if patch != "0" else "")


def cargo_workspace_version(path: str) -> str:
    in_pkg = False
    with open(path, encoding="utf-8") as f:
        for line in f:
            s = line.strip()
            if s.startswith("["):
                in_pkg = s == "[workspace.package]"
                continue
            if in_pkg:
                m = re.match(r'version\s*=\s*"([^"]+)"', s)
                if m:
                    return m.group(1)
    raise ValueError(f"no [workspace.package] version in {path}")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("tag", nargs="?", help="default: derived from the Cargo.toml version")
    ap.add_argument("--cargo-toml", default="Cargo.toml")
    ap.add_argument("--github-output")
    ap.add_argument("--skip-cargo-check", action="store_true")
    a = ap.parse_args()
    try:
        a.tag = a.tag or tag_from_cargo(cargo_workspace_version(a.cargo_toml))
        info = resolve(a.tag)
        if not a.skip_cargo_check:
            have = cargo_workspace_version(a.cargo_toml)
            if have != info["cargo_version"]:
                raise ValueError(
                    f"{a.tag} requires [workspace.package] version = \"{info['cargo_version']}\" in "
                    f"{a.cargo_toml}, but it is \"{have}\". Fix Cargo.toml (and Cargo.lock) on the tagged commit."
                )
    except ValueError as e:
        print(f"::error::{e}")
        return 1
    out = "".join(f"{k}={v}\n" for k, v in info.items())
    sys.stdout.write(out)
    if a.github_output:
        with open(a.github_output, "a", encoding="utf-8") as f:
            f.write(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
