# Contributing to TANIT

Thank you for your interest in contributing to **TANIT**! TANIT is a clean-room Rust parametric CAD application.

---

## 1. Ground Rules & Code Integrity

1. **Clean-Room Independence:** Never inspect, copy, or adapt code, icons, formulas, or assets from commercial CAD software or GPL-licensed CAD projects (OpenCASCADE, FreeCAD, SolveSpace, CadQuery, LibreCAD, QCAD). See [.agents/skills/tanit-ground-rules/SKILL.md](.agents/skills/tanit-ground-rules/SKILL.md).
2. **Crash Safety:** Non-test code must never call `unwrap()`, `expect()`, or `panic!`. All hostile or invalid user input must return a `Result`. See [.agents/skills/tanit-crash-safety/SKILL.md](.agents/skills/tanit-crash-safety/SKILL.md).
3. **Layer Separation:** Geometry mathematics belongs in `solidcore/`. Feature crates in `crates/` manage parameter selections and engine calls. See [.agents/skills/tanit-layers/SKILL.md](.agents/skills/tanit-layers/SKILL.md).
4. **Command Architecture:** Every user action is a command. Programmatic calls must never pop up UI dialogs. See [.agents/skills/tanit-commands/SKILL.md](.agents/skills/tanit-commands/SKILL.md).

---

## 2. Setting Up Your Environment

### Quick Start (Clone & Run)

To clone and run TANIT immediately:
```bash
git clone https://github.com/tanit-cad/tanit.git
cd TANIT
cargo run --package tanit
```

### Build & Test Commands

- **Run Desktop App:**
  ```bash
  cargo run --package tanit
  ```
- **Build Desktop App:**
  ```bash
  cargo build --package tanit
  ```
- **Build CLI Target:**
  ```bash
  cargo build --package tanit-cli
  ```
- **Run Skill & Instruction Checks:**
  ```bash
  cargo run --package xtask -- skills
  ```
- **Run Pre-Push Verification Suite:**
  ```bash
  cargo run --package xtask -- ci
  ```

### Local CI & PR Check Reference

Run these commands locally before pushing so GitHub Actions stays green. They mirror `.github/workflows/ci.yml` and `.github/workflows/pr-checks.yml`.

#### 1. Repository & Static Checks (`repo-checks`)
```bash
cargo fmt --all --check
cargo xtask assets
cargo xtask icons
cargo xtask licences --check
cargo xtask lists
cargo xtask skills
bash scripts/test-format-pending.sh
bash scripts/test-result-versions-pending.sh
cargo xtask layers
cargo xtask ui-containers
cargo xtask ui-modules
cargo xtask mesh-decisions
cargo xtask app-geometry
cargo xtask maths-copies
cargo xtask ui-text-ids
cargo xtask i18n --check --no-registry
cargo xtask shared
```
- **Common gotchas:**
  - `i18n --check --no-registry`: new UI strings go in `assets/locales/pending/<slug>.json` and must include the complete catalogs (`en`, `ar`, `he`, `ja`, `vi`, `zh`).
  - `ui-containers`: outer popups/areas/windows must use `ui_kit::Container` (never raw `egui::Area` with a caller-defined shadow).
  - `lists`: keep message catalogs, `tests/KNOWN_FAILING_TESTS`, `package-inputs.txt`, and `mod` lines sorted.

Optional workflow/shell linters (if installed locally; always run on GitHub Actions):
```bash
actionlint
shellcheck packaging/env.sh packaging/*.sh packaging/*/*.sh
```

#### 2. Clippy & Package Lint (`clippy`)
```bash
cargo clippy --workspace --all-targets --profile ci -- -D warnings
cargo xtask package-includes
```
- **Common gotchas:**
  - `clippy` treats all warnings as errors, including `unwrap`, `expect`, `panic!`, `unreachable!`, `dead_code`, and `unused_imports`.
  - `package-includes`: production `include_bytes!` / `include_str!` calls must stay inside their crate package. Register shared assets in `crates/<crate>/package-inputs.txt` and include them via `concat!(env!("OUT_DIR"), "/package-inputs/...")`.

#### 3. Unit, Integration & Doc Tests (`tests`)
Use **`CARGO_PROFILE_CI_DEBUG=0`** and pass **`--cargo-profile ci`** to `cargo nextest` so Cargo uses the compact `ci` profile (`target/ci`) instead of `dev` (`target/debug`, which is ~14× larger and exhausts CI runner disk).

```bash
export CARGO_PROFILE_CI_DEBUG=0

# Core & engine shard (automatically covers any new workspace crate)
cargo nextest run --profile ci --cargo-profile ci --no-fail-fast \
  --workspace \
  --exclude tanit-ui-egui --exclude tanit-ui-kit --exclude tanit \
  --exclude tanit-gpu --exclude tanit-render --exclude tanit-look \
  --exclude tanit-views --exclude tanit-control-egui --exclude ui-kit-gallery

# UI & GPU shard
cargo nextest run --profile ci --cargo-profile ci --no-fail-fast \
  -p tanit-ui-egui -p tanit-ui-kit -p tanit -p tanit-gpu \
  -p tanit-render -p tanit-look -p tanit-views -p tanit-control-egui \
  -p ui-kit-gallery

# Grade a shard's JUnit report against tests/KNOWN_FAILING_TESTS
# (required so the known solidcore failures do not turn the run red)
cargo xtask known-failing --junit target/nextest/ci/junit.xml --nextest-exit <rc>

# Doc tests (same ci profile; avoids a second dev build)
cargo test --doc --profile ci -p tanit-engine -p gridcraft-calc -p tanit-cli
```
- **Important insights:**
  - In `cargo-nextest`, `--profile ci` selects the **nextest** profile in `.config/nextest.toml`, while `--cargo-profile ci` selects the **Cargo** profile in `Cargo.toml`. Both are required.
  - Known solidcore failures live in `tests/KNOWN_FAILING_TESTS` using `tanit-*::` binary IDs. `cargo xtask known-failing` fails both on **new regressions** and on **listed tests that now pass** (remove the line in the same PR when fixed).
  - If `cargo-nextest` is not installed locally (`cargo install cargo-nextest`), you can target specific crates with `cargo test --profile ci -p <crate>`.

#### 4. WASM & Web Offline Tests (`wasm-web`)
```bash
rustup target add wasm32-unknown-unknown
cargo check --target wasm32-unknown-unknown
cargo xtask plugin-examples
cargo xtask web-offline-test
```

#### 5. Pull Request Checks (`pr-checks.yml`)
Run the PR check script unit tests locally if you touch `.github/` or `scripts/pr-checks/`:
```bash
node --test scripts/pr-checks/pr-checks.test.js
```
Every PR is automatically checked against five rules in `scripts/pr-checks/pr-checks.js`:
1. **`checkDuplicate`**: avoid duplicating an existing open issue/PR claiming the same work.
2. **`checkDefaults`**: if you change a user-facing default, shortcut, or visual look, fill out the PR template's `Changes a default:` line.
3. **`checkPicture`**: attach screenshots for any visible UI or viewport change.
4. **`checkTestChange`**: if you modify existing test expectations or golden files, explain why in the PR body.
5. **`checkSlowdown`**: document any intentional performance regressions or newly added slow tests.

---

## 3. Release Preparation & Version Management

TANIT follows a unified NATO phonetic versioning scheme (`v<Codename><Iteration>`, e.g., `vAlpha1.0`, `vAlpha1.5`). See [VERSIONING.md](VERSIONING.md) for full details.

### 3.1 Identifying & Updating Version References

When preparing a release, maintainers and contributors must ensure version identifiers remain synchronized across:
- `Cargo.toml` (`[workspace.package] version`)
- Application metadata and packaging scripts (`packaging/env.sh`, `packaging/linux/package.sh`)
- Relevant documentation (`README.md`, `VERSIONING.md`)

*Do not arbitrarily bump versions in pull requests unless specifically preparing a scheduled release.*

### 3.2 Cargo SemVer Mapping Rule
Because Cargo strictly requires numeric Semantic Versioning (`MAJOR.MINOR.PATCH[-prerelease]`) in `Cargo.toml`, NATO release tags map to valid Cargo SemVer strings:
- `vAlpha1.0` $\rightarrow$ `1.0-alpha`
- `vAlpha1.5` $\rightarrow$ `1.5-alpha`
- `vBravo3.5` $\rightarrow$ `3.5-bravo`
- **Formula:** `<iteration>-<codenamelower>`

### 3.3 Stable vs. Unstable Release Classification

- **Stable Release (`STABLE`):** The first release of a NATO generation (`vX1.0`, e.g., `vAlpha1.0`, `vBravo1.0`).
- **Unstable Release (`UNSTABLE — NOT FOR PRODUCTION`):** All intermediate weekly releases (`vAlpha1.5`, `vAlpha2.0`, `vAlpha2.5`, etc.).

### 3.4 Tagging & GitHub Release Guidelines

1. **Tag Format:** Tags must follow `v<Codename><Iteration>` (e.g., `vAlpha1.0`, `vAlpha1.5`).
2. **Publishing Stable Releases (`vX1.0`):**
   - Create release tag: `git tag -a vAlpha1.0 -m "TANIT Release vAlpha1.0 (STABLE)"`
   - Automated workflows will mark the release as stable (`prerelease: false`) and update the persistent `stable` Git tag / reference.
3. **Publishing Unstable Releases (`vX1.5`, `vX2.0`, etc.):**
   - Create release tag: `git tag -a vAlpha1.5 -m "TANIT Release vAlpha1.5 (UNSTABLE)"`
   - Automated workflows will mark the release as a pre-release (`prerelease: true`) and include mandatory instability warnings.
   - **Crucial Rule:** Unstable releases must **NEVER** overwrite or update the `stable` Git tag or stable release pointers.
4. **Preserving Release History:** Never delete or overwrite historical stable release assets.

---

## 4. Submitting Pull Requests

1. Read [AGENTS.md](AGENTS.md) and [.agents/skills/tanit-contributing/SKILL.md](.agents/skills/tanit-contributing/SKILL.md).
2. Create a feature branch for your changes.
3. Ensure all tests pass (`cargo xtask ci`).
4. Include screenshots for any visible UI or viewport changes.
5. Open a Pull Request following the PR template.
