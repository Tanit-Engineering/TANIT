#!/usr/bin/env python3
"""The files a TANIT release must carry. Add or remove a package here and nowhere else.

    release_files.py list <tag> <numeric-version>
    release_files.py assemble <tag> <numeric-version> <cargo-version> <src-dir> <dst-dir>

assemble renames the packaging scripts' tanit-<cargo-version>-* outputs to TANIT-<X>-* (X is the
tag without its "v"), adds the version-less copies, writes SHA256SUMS.txt, and fails if any
required file is missing or empty. Outputs that are not listed here are not published.
"""
import hashlib
import os
import shutil
import sys

SUMS = "SHA256SUMS.txt"
OPTIONAL_PATTERNS = (".pdb.zip", ".AppImage.zsync")


def is_optional(name: str) -> bool:
    return any(name.endswith(pat) for pat in OPTIONAL_PATTERNS)


def table():
    """(name after "TANIT-", also published without the version)"""
    rows = []
    for arch in ("x86_64", "aarch64"):
        rows += [(f"linux-{arch}.{e}", True) for e in ("AppImage", "deb", "flatpak", "pkg.tar.zst", "rpm", "snap")]
        rows += [(f"linux-{arch}.{e}", False) for e in ("AppImage.zsync", "tar.gz")]
    for arch in ("x64", "x86", "arm64"):
        rows += [(f"windows-{arch}.msi", True), (f"windows-{arch}-portable.zip", True)]
        rows += [(f"windows-{arch}.pdb.zip", False)]
    rows += [("windows-policy-templates.zip", False)]
    rows += [(f"macos-{arch}.dmg", True) for arch in ("aarch64", "universal", "x86_64")]
    return rows


CLI = (
    [f"linux-{a}.tar.gz" for a in ("x86_64", "aarch64")]
    + [f"windows-{a}.zip" for a in ("x64", "x86", "arm64")]
    + [f"macos-{a}.zip" for a in ("aarch64", "x86_64")]
)


def expected(x: str, numeric: str):
    """Every published name except SHA256SUMS.txt. A wheel's version must be PEP 440, which
    "Alpha1.0" is not (pip rejects it), so the wheel alone carries the numeric version."""
    names = []
    for rest, alias in table():
        names.append(f"TANIT-{x}-{rest}")
        if alias:
            names.append(f"TANIT-{rest}")
    names += [f"TANIT-cli-{x}-{rest}" for rest in CLI]
    names += [f"TANIT-web-{x}.zip", f"TANIT-{numeric}-py3-none-any.whl"]
    return sorted(names)


def release_name(raw: str, x: str, cargo: str) -> str:
    for old, new in ((f"tanit-cli-{cargo}-", f"TANIT-cli-{x}-"), (f"tanit-web-{cargo}.", f"TANIT-web-{x}."),
                     (f"tanit-{cargo}-", f"TANIT-{x}-")):
        if raw.startswith(old):
            return new + raw[len(old):]
    return raw


def retarget_zsync(path: str, old: str, new: str) -> None:
    """The .zsync header names the AppImage it updates to; rename it along with the file."""
    with open(path, "rb") as f:
        head, sep, body = f.read().partition(b"\n\n")
    lines = [l.replace(old.encode(), new.encode()) if l.startswith((b"Filename:", b"URL:")) else l
             for l in head.split(b"\n")]
    with open(path, "wb") as f:
        f.write(b"\n".join(lines) + sep + body)


def assemble(tag: str, numeric: str, cargo: str, src: str, dst: str, allow_partial: bool = False) -> int:
    x = tag[1:]
    want = expected(x, numeric)
    os.makedirs(dst, exist_ok=True)

    seen_sources = {}
    collisions = []

    # Walk src recursively to handle subdirectories from artifact downloads
    for root, _, files in os.walk(src):
        for raw in sorted(files):
            full_src = os.path.join(root, raw)
            name = release_name(raw, x, cargo)
            if name not in want:
                print(f"not published: {raw} ({full_src})")
                continue
            if name in seen_sources and seen_sources[name] != full_src:
                collisions.append((name, seen_sources[name], full_src))
            else:
                seen_sources[name] = full_src

    if collisions:
        print(f"::error::Detected {len(collisions)} artifact collision(s):")
        for name, p1, p2 in collisions:
            print(f"  {name}: {p1} vs {p2}")
        return 1

    for name, full_src in seen_sources.items():
        out = os.path.join(dst, name)
        shutil.copyfile(full_src, out)
        if name.endswith(".AppImage.zsync"):
            retarget_zsync(out, os.path.basename(full_src)[: -len(".zsync")], name[: -len(".zsync")])

    for rest, alias in table():
        versioned = os.path.join(dst, f"TANIT-{x}-{rest}")
        if alias and os.path.isfile(versioned):
            shutil.copyfile(versioned, os.path.join(dst, f"TANIT-{rest}"))

    missing = [n for n in want if not os.path.isfile(os.path.join(dst, n)) or not os.path.getsize(os.path.join(dst, n))]
    required_missing = [n for n in missing if not is_optional(n)]
    if missing:
        if allow_partial or not required_missing:
            print(f"::warning::{len(missing)} of {len(want)} release files missing in assembly (required missing: {len(required_missing)}):")
            print("\n".join(f"  {n}" for n in missing))
        else:
            print(f"::error::{len(missing)} of {len(want)} release files are missing ({len(required_missing)} required):")
            print("\n".join(f"  {n}" for n in missing))
            return 1

    present = [n for n in want if os.path.isfile(os.path.join(dst, n)) and os.path.getsize(os.path.join(dst, n)) > 0]
    with open(os.path.join(dst, SUMS), "w", encoding="utf-8", newline="\n") as f:
        for n in present:
            with open(os.path.join(dst, n), "rb") as a:
                f.write(f"{hashlib.file_digest(a, 'sha256').hexdigest()}  {n}\n")
    print(f"{len(present)} files + {SUMS} ready")
    return 0


def check_matrix(workflow_path: str) -> int:
    if not os.path.isfile(workflow_path):
        print(f"::error::workflow file not found: {workflow_path}")
        return 1
    with open(workflow_path, "r", encoding="utf-8") as f:
        content = f.read()

    # Verify that matrix definitions exist for all required architectures/platforms
    required_tokens = [
        "arch: x86_64", "arch: aarch64", "arch: x64", "arch: x86", "arch: arm64"
    ]
    missing = [t for t in required_tokens if t not in content]
    if missing:
        print(f"::error::workflow matrix missing required tokens: {missing}")
        return 1
    print(f"Matrix check passed for {workflow_path}")
    return 0


if __name__ == "__main__":
    cmd, *args = sys.argv[1:] or [""]
    allow_partial = "--allow-partial" in args
    args = [a for a in args if a != "--allow-partial"]
    if cmd == "list" and len(args) == 2:
        print("\n".join(expected(args[0][1:], args[1]) + [SUMS]))
    elif cmd == "assemble" and len(args) == 5:
        sys.exit(assemble(args[0], args[1], args[2], args[3], args[4], allow_partial=allow_partial))
    elif cmd == "--check-matrix" and len(args) == 1:
        sys.exit(check_matrix(args[0]))
    else:
        sys.exit(__doc__)

