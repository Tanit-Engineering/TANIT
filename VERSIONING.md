# TANIT Versioning & Release Policy

This document defines the unified release-versioning system, release cadence, stability classification policy, and release management rules for TANIT.

---

## 1. Versioning System

TANIT uses a versioning system based on the **NATO phonetic alphabet** for major release generations, combined with a weekly iteration numbering scheme.

### 1.1 NATO Generation Sequence

Major release generations follow the standard NATO phonetic alphabet in strict sequential order:

1. **Alpha**
2. **Bravo**
3. **Charlie**
4. **Delta**
5. **Echo**
6. **Foxtrot**
7. **Golf**
8. **Hotel**
9. **India**
10. **Juliett**
11. **Kilo**
12. **Lima**
13. **Mike**
14. **November**
15. **Oscar**
16. **Papa**
17. **Quebec**
18. **Romeo**
19. **Sierra**
20. **Tango**
21. **Uniform**
22. **Victor**
23. **Whiskey**
24. **Xray**
25. **Yankee**
26. **Zulu**

### 1.2 Weekly Release Cadence & Numbering

TANIT follows a **weekly release schedule**:

- **Major weekly milestone:** `.0`
- **Intermediate weekly milestone:** `.5`

Each NATO generation lasts approximately **two months** (8 weekly releases). After completing a generation, TANIT advances to the next NATO codename in sequence and restarts iteration at `1.0`.

#### Standard Generation Progression Example

- `vAlpha1.0` (Week 1 — Generation Start)
- `vAlpha1.5` (Week 2)
- `vAlpha2.0` (Week 3)
- `vAlpha2.5` (Week 4)
- `vAlpha3.0` (Week 5)
- `vAlpha3.5` (Week 6)
- `vAlpha4.0` (Week 7)
- `vAlpha4.5` (Week 8 — Generation End)
- `vBravo1.0` (Week 9 — Next Generation Start)
- `vBravo1.5` (Week 10)
- *...continues through Zulu.*

---

## 2. Release Stability & Production Policy

TANIT enforces a strict classification of release stability based on release tags.

### 2.1 Stable Releases (`STABLE`)

> [!IMPORTANT]
> **Only the first release of each NATO generation (`vX1.0`) is classified as STABLE.**

**Examples of Stable Releases:**
- `vAlpha1.0` — Stable
- `vBravo1.0` — Stable
- `vCharlie1.0` — Stable
- `vDelta1.0` — Stable

**Policy:**
- Stable releases are the designated production-ready versions for their respective NATO generations.
- A release is NOT classified as stable merely because it has been built or published.
- The `X1.0` tag designation is strictly reserved for stable milestones.

### 2.2 Unstable Releases (`UNSTABLE — NOT FOR PRODUCTION`)

> [!WARNING]
> **All other weekly releases are classified as UNSTABLE.**

**Examples of Unstable Releases:**
- `vAlpha1.5`
- `vAlpha2.0`
- `vAlpha2.5`
- `vAlpha3.0`
- `vAlpha3.5`
- `vAlpha4.0`
- `vAlpha4.5`
- `vBravo1.5`
- `vBravo2.0`

**Policy & Communications:**
- Unstable releases are intended for development, testing, evaluation, and early feature access.
- Every unstable release must prominently display:
  - Label: **`UNSTABLE`**
  - Warning: **`NOT FOR PRODUCTION USE`**
  - Disclosure: *Experimental software; bugs, crashes, incomplete features, and breaking changes may occur.*

---

## 3. GitHub Release Management: Latest vs. Latest Stable

GitHub's native **Latest Release** indicator and TANIT's **Latest Stable Release** are distinct concepts and must be managed separately.

| Concept | Meaning | Tag / Pointer |
|---|---|---|
| **Latest Release** | The most recently published release (stable or unstable). | GitHub `Latest` badge |
| **Latest Stable Release** | The most recent `vX1.0` stable release. | `stable` Git tag / `stable-version.json` |

### 3.1 Release Automation Rules

1. **Publishing a Stable Release (`vX1.0`):**
   - Published as a regular GitHub release (`prerelease: false`).
   - Title format: `TANIT <VERSION> (STABLE)`
   - Updates the `stable` Git pointer / tag to the release commit.
   - Updates machine-readable stable metadata (`stable-version.json`).
   - Replaces the previous Latest Stable reference.

2. **Publishing an Unstable Release (`vX1.5`, `vX2.0`, etc.):**
   - Published as a pre-release (`prerelease: true`).
   - Title format: `TANIT <VERSION> (UNSTABLE — NOT FOR PRODUCTION)`
   - Must **NEVER** update, overwrite, or touch the `stable` Git tag or stable release pointers.
   - Historical stable releases remain unchanged and fully downloadable.

3. **Identifying & Downloading the Latest Stable Version:**
   - Users and automated tools can always resolve the latest stable release via:
     - The persistent Git tag / pointer: `stable`
     - The README download table link for **Latest Stable Release**.
     - Machine-readable metadata file: `stable-version.json`.

---

## 4. Cargo SemVer Mapping Rule

Because Cargo strictly requires numeric Semantic Versioning (`MAJOR.MINOR.PATCH[-prerelease]`) in `Cargo.toml`, NATO phonetic release versions map to valid Cargo SemVer prerelease strings as follows:

| NATO Release Tag | Cargo SemVer Mapping (`Cargo.toml`) |
|---|---|
| `vAlpha1.0` | `1.0-alpha` |
| `vAlpha1.5` | `1.5-alpha` |
| `vBravo3.5` | `3.5-bravo` |
| `vCharlie2.0` | `2.0-charlie` |

- **Mapping Formula:** `<iteration>-<codenamelower>` (e.g., `Alpha` $\rightarrow$ `alpha`, iteration `1.0` $\rightarrow$ `1.0-alpha`).
- This allows Cargo to compile successfully while preserving the exact NATO release nomenclature and phonetic generation identity across tags, releases, UI about dialogs, and CLI versions.

---

## 5. Special Situations & Edge Cases

### 5.1 Emergency Hotfixes & Patches
If a critical security vulnerability or blocking crash is discovered in a stable `vX1.0` release, a patch release may be issued:
- Format: `vX1.0.1`, `vX1.0.2` (e.g., `vAlpha1.0.1`).
- Patch releases on top of a stable milestone inherit the `STABLE` classification and update the `stable` reference once verified.

### 5.2 Missed Weekly Releases
If a weekly release is skipped (e.g., due to holiday or CI maintenance):
- Resume at the scheduled iteration step for that week.
- Do not skip NATO codenames.

### 5.3 Development & Un-tagged Builds
- Local developer builds and un-tagged commits are marked with `-dev` or commit SHA suffixes (e.g., `vAlpha1.5-dev+a1b2c3d`).
- Development builds display **UNSTABLE / DEV BUILD** in application diagnostics and About dialogs.

---

## 6. Summary Matrix of Version Identifiers

| Version Tag | Cargo SemVer Mapping | Release Type | Stability Status | GitHub Prerelease Flag | Updates `stable` Pointer? |
|---|---|---|---|---|---|
| `vAlpha1.0` | `1.0-alpha` | Initial Generation Milestone | `STABLE` | `false` | **Yes** |
| `vAlpha1.0.1` | `1.0.1-alpha` | Emergency Hotfix | `STABLE` | `false` | **Yes** |
| `vAlpha1.5` | `1.5-alpha` | Weekly Milestone | `UNSTABLE` | `true` | **No** |
| `vAlpha2.0` | `2.0-alpha` | Weekly Milestone | `UNSTABLE` | `true` | **No** |
| `vAlpha2.5` | `2.5-alpha` | Weekly Milestone | `UNSTABLE` | `true` | **No** |
| `vBravo3.5` | `3.5-bravo` | Weekly Milestone | `UNSTABLE` | `true` | **No** |
| `vBravo1.0` | `1.0-bravo` | New Generation Milestone | `STABLE` | `false` | **Yes** |
