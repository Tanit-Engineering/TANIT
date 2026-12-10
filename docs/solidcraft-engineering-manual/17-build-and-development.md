# 17. Build & Development Manual

## 1. System Requirements & Toolchain Setup

SolidCraft requires a modern Rust toolchain (Edition 2024, Minimum Supported Rust Version 1.95):

```bash
# Verify Rust toolchain version
rustc --version
# Output should indicate rustc 1.95.0 or newer
```

### Linux System Dependencies
On Linux systems, standard development headers for X11, Wayland, and graphics drivers are required:
```bash
# Debian / Ubuntu dependencies
sudo apt-get install -y build-essential pkg-config libx11-dev libxcursor-dev \
  libxrandr-dev libxi-dev libwayland-dev libvulkan-dev libfontconfig1-dev
```

---

## 2. Cargo Workspace Commands Table

| Task / Purpose | Cargo Command | Description |
|---|---|---|
| **Build Desktop App** | `cargo build -p solidcraft` | Compiles debug build of the main desktop GUI application. |
| **Run Desktop App** | `cargo run -p solidcraft` | Compiles and launches SolidCraft with default options. |
| **Run in Safe Mode** | `cargo run -p solidcraft -- --safe-mode` | Starts with software rendering, default settings, and no recovery. |
| **Run Control Server** | `cargo run -p solidcraft -- --control 8080` | Starts app with localhost JSON-RPC control server on port 8080. |
| **Build CLI Tool** | `cargo build -p solidcraft-cli` | Builds command-line interface tool (`solidcraft-cli`). |
| **Run MCP Server** | `cargo run -p solidcraft-mcp-server` | Launches AI agent Model Context Protocol server. |
| **Run All Tests** | `cargo test --workspace` | Runs unit and integration tests across all workspace crates. |
| **Run Specific Crate Test**| `cargo test -p solidcraft-sketch` | Runs tests exclusively for the sketcher crate. |
| **Full CI Suite Check** | `cargo xtask ci` | Executed by CI: runs lints, layer checks, license checks, and tests. |
| **Build WASM Web Target** | `cargo xtask wasm` | Compiles browser WASM bundle (`apps/solidcraft-web`) using `web-release`. |
| **Check Dependencies** | `cargo xtask licences --check` | Verifies that no copyleft (GPL) dependencies exist. |
| **Check Layers Split** | `cargo xtask layers` | Validates layer boundary rules between app, router, and kernel. |
| **Check Sorted Lists** | `cargo xtask lists` | Ensures catalogs, mod statements, and attributions remain sorted. |

---

## 3. Cargo Profiles Breakdown

SolidCraft defines customized profiles in the root `Cargo.toml`:

```toml
[profile.dev]
opt-level = 1
debug = "line-tables-only"

[profile.ci]
inherits = "dev"
opt-level = 1
debug = "line-tables-only"
debug-assertions = false
overflow-checks = true

[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 16
debug = "line-tables-only"

[profile.web-release]
inherits = "release"
opt-level = "s"
debug = false
```

- **`dev`:** Optimized for fast developer iteration (`opt-level = 1`) with line tables for backtraces.
- **`ci`:** Optimized for fast CI test execution without expensive debug assertions in third-party dependencies.
- **`release`:** Production native builds with thin Link-Time Optimization (`lto = "thin"`).
- **`web-release`:** Browser WASM release profile. Uses `opt-level = "s"` for code size, but overrides core math/kernel crates to `opt-level = 3` for maximum geometry speed.
