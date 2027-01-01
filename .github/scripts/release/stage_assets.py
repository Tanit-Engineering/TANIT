#!/usr/bin/env python3
"""Rename one build job's raw packaging output to the release asset names and verify it.

    stage_assets.py <target> <version> <src-dir> <dst-dir> [ext,ext,...]

Raw names come from packaging/*: tanit-<version>-<platform>-<arch>[-portable|-setup].<ext> and
tanit-cli-<version>-<platform>-<arch>.<ext>. Architecture tokens differ per script (x64, aarch64);
the release uses one vocabulary: x86_64, x86, arm64, armv7, universal.
Exit status is 1 when a file the manifest requires of <target> is missing, after copying
everything that did build, so the job can still upload its successes. The optional last
argument limits the check to those extensions (a job that only makes the flatpak, say).
"""
import os
import re
import shutil
import sys

sys.path.insert(0, os.path.dirname(__file__))
from manifest import expected  # noqa: E402

ARCH = {"x64": "x86_64", "x86_64": "x86_64", "amd64": "x86_64", "aarch64": "arm64", "arm64": "arm64",
        "x86": "x86", "armv7": "armv7", "universal": "universal"}


def final_name(raw: str, version: str):
    for prefix in (f"tanit-cli-{version}-", f"tanit-{version}-"):
        if raw.startswith(prefix):
            kind = "tanit-cli-" if "cli" in prefix else "tanit-"
            rest = raw[len(prefix):]
            break
    else:
        return None
    rest = re.sub(r"^(windows|macos|linux|freebsd)-(x64|x86_64|amd64|aarch64|arm64|x86|armv7|universal)",
                  lambda m: f"{m[1]}-{ARCH[m[2]]}", rest)
    rest = re.sub(r"(windows-[a-z0-9_]+)-setup\.exe$", r"\1.exe", rest)
    return kind + rest


def main() -> int:
    target, version, src, dst = sys.argv[1:5]
    only = sys.argv[5].split(",") if len(sys.argv) > 5 else None
    os.makedirs(dst, exist_ok=True)
    for raw in sorted(os.listdir(src)):
        path = os.path.join(src, raw)
        if not os.path.isfile(path):
            continue
        name = final_name(raw, version)
        if name is None:
            print(f"::warning::{raw}: not a recognised packaging output, not published")
            continue
        shutil.copyfile(path, os.path.join(dst, name))
        print(f"{raw} -> {name}")
    want = [n for n in expected(target) if only is None or any(n.endswith("." + e) for e in only)]
    bad = [n for n in want if not os.path.isfile(os.path.join(dst, n)) or os.path.getsize(os.path.join(dst, n)) == 0]
    for n in bad:
        print(f"::error::{target}: required asset {n} was not produced")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
