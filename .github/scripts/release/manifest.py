#!/usr/bin/env python3
"""The release asset manifest: every file a complete TANIT release must carry, per target.

    manifest.py targets                       list target ids (one per line)
    manifest.py expected <target>             asset names one target must produce
    manifest.py check <dir> [--report FILE] [--github-output FILE]
                                              compare <dir> against the manifest, write a
                                              Markdown report, set complete=true|false and
                                              missing=<comma list>

Asset names are lower-case and version-less: tanit-<platform>-<arch>.<ext>. The version lives in
the tag. Extras that are not in the manifest (CLI archives, .pdb, policy templates, SHA256SUMS)
are published when present but never make a release incomplete.
"""
import argparse
import os
import sys

MANIFEST = {
    "windows-x86_64": ["msi", "exe", "portable.zip", "msix"],
    "windows-x86": ["msi", "exe", "portable.zip"],
    "windows-arm64": ["msi", "exe", "portable.zip", "msix"],
    "macos-universal": ["dmg", "pkg", "app.tar.gz"],
    "macos-arm64": ["dmg", "pkg", "app.tar.gz"],
    "macos-x86_64": ["dmg", "pkg", "app.tar.gz"],
    "linux-x86_64": ["deb", "rpm", "AppImage", "tar.gz", "flatpak", "snap", "pkg.tar.zst"],
    "linux-arm64": ["deb", "rpm", "AppImage", "tar.gz", "flatpak", "snap"],
    "linux-armv7": ["deb", "tar.gz"],
}


def expected(target: str):
    plat, arch = target.split("-", 1)
    return [f"tanit-{plat}-{arch}.{ext}".replace(f"{arch}.portable.zip", f"{arch}-portable.zip") for ext in MANIFEST[target]]


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("targets")
    e = sub.add_parser("expected")
    e.add_argument("target")
    c = sub.add_parser("check")
    c.add_argument("dir")
    c.add_argument("--report")
    c.add_argument("--github-output")
    a = ap.parse_args()

    if a.cmd == "targets":
        print("\n".join(MANIFEST))
        return 0
    if a.cmd == "expected":
        print("\n".join(expected(a.target)))
        return 0

    have = set(os.listdir(a.dir)) if os.path.isdir(a.dir) else set()
    rows, missing = [], []
    for t in MANIFEST:
        want = expected(t)
        miss = [n for n in want if n not in have or os.path.getsize(os.path.join(a.dir, n)) == 0]
        missing += miss
        rows.append((t, len(want) - len(miss), len(want), miss))
    total = sum(len(expected(t)) for t in MANIFEST)
    got = total - len(missing)
    lines = [
        f"**{got} of {total} required assets built.**",
        "",
        "| Target | Built | Missing |",
        "|---|---|---|",
    ]
    for t, ok, n, miss in rows:
        mark = "\u2705" if not miss else "\u274c"
        lines.append(f"| {mark} {t} | {ok}/{n} | {', '.join(f'`{m}`' for m in miss) or '\u2014'} |")
    report = "\n".join(lines) + "\n"
    print(report)
    if a.report:
        with open(a.report, "w", encoding="utf-8") as f:
            f.write(report)
    if a.github_output:
        with open(a.github_output, "a", encoding="utf-8") as f:
            f.write(f"complete={'true' if not missing else 'false'}\n")
            f.write(f"missing={','.join(missing)}\n")
            f.write(f"built={got}\ntotal={total}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
