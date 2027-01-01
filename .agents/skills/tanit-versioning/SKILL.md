---
name: tanit-versioning
description: Use when determining, inspecting, preparing, or applying TANIT release versions, managing weekly NATO phonetic release iterations, enforcing stable vs unstable release policies, updating version tags, or modifying GitHub release workflows.
---
# TANIT Release Versioning & Policy

Teaches agents and contributors how TANIT release versioning works, how release iterations progress, how stability is classified, and how version references are maintained.

## 1. Core Versioning System

TANIT uses the **NATO phonetic alphabet** for major release generations and a weekly iteration numbering scheme:

**NATO Sequence:**
Alpha → Bravo → Charlie → Delta → Echo → Foxtrot → Golf → Hotel → India → Juliett → Kilo → Lima → Mike → November → Oscar → Papa → Quebec → Romeo → Sierra → Tango → Uniform → Victor → Whiskey → Xray → Yankee → Zulu.

**Weekly Cadence:**
- `.0` = Major weekly milestone
- `.5` = Intermediate weekly milestone
- Each NATO generation lasts ~2 months (8 weekly releases). Advance to the next NATO codename and reset iteration at `1.0`.

**Progression Example:**
`vAlpha1.0` → `vAlpha1.5` → `vAlpha2.0` → `vAlpha2.5` → `vAlpha3.0` → `vAlpha3.5` → `vAlpha4.0` → `vAlpha4.5` → `vBravo1.0` → `vBravo1.5` ...

## 2. Cargo SemVer Mapping Rule

Because Cargo strictly requires numeric Semantic Versioning (`MAJOR.MINOR.PATCH[-prerelease]`) in `Cargo.toml`, NATO release versions map to valid Cargo SemVer prerelease strings:
- `vAlpha1.0` → `1.0-alpha`
- `vAlpha1.5` → `1.5-alpha`
- `vBravo3.5` → `3.5-bravo`
- **Formula:** `<iteration>-<codenamelower>` (e.g. `Alpha` → `alpha`, `1.0` → `1.0-alpha`).

## 3. Release Stability Policy

- **Stable (`STABLE`):** The first release of each NATO generation (`vX1.0`, e.g. `vAlpha1.0`, `vBravo1.0`). Production-ready.
- **Unstable (`UNSTABLE — NOT FOR PRODUCTION`):** All intermediate releases (`vAlpha1.5`, `vAlpha2.0`, etc.). Must state: `UNSTABLE`, `NOT FOR PRODUCTION USE`, and warn that bugs, crashes, and breaking changes may occur.
- Never promote an unstable build to stable.

## 4. GitHub Release Management

- **Latest Release:** Most recently published release (can be unstable).
- **Latest Stable Release:** Most recent `vX1.0` release.
- **Automation Rules:**
  - Inspect existing tags (`git tag -l "v*"`) before proposing version changes.
  - Stable (`vX1.0`): `prerelease: false`, updates persistent `stable` Git tag / reference.
  - Unstable (`.5` / non-`1.0`): `prerelease: `true`, must **NEVER** modify `stable` tag or stable pointers.

## 5. File Synchronization & Artifacts

- Keep `Cargo.toml` (`[workspace.package] version`), `VERSIONING.md`, `README.md`, `CONTRIBUTING.md`, and release workflows synchronized.
- **Git Tags:** `v<Codename><Iteration>` (e.g. `vAlpha1.0`, `vAlpha1.5`).
- **AppImage:** `TANIT-<version>-linux-x86_64.AppImage` (unversioned: `TANIT-linux-x86_64.AppImage`).
- **Packages:** `TANIT-<version>-<os>-<arch>.<ext>`.
