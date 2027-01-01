# TANIT Product & Architectural Roadmap

This document outlines the development milestones for **TANIT**.

---

## Current Status: Milestone 1 — Core Architecture & Application Independence

- [x] Establish TANIT as the sole application & development target.
- [x] Consolidate AI Agent instruction routing in `AGENTS.md` and `.agents/skills/tanit-*`.
- [x] Harmonize MCP skills (`skills/tanit-*`).
- [x] Streamline workspace targets around `apps/tanit`, `apps/tanit-cli`, and `apps/tanit-web`.
- [x] Maintain `solidcore` as the vendored B-rep geometry engine foundation.

---

## Near-Term: Milestone 2 — Enhanced Parametric & Assembly Features

- [ ] Advanced sheet metal flange segment controls.
- [ ] Closed-loop assembly kinematics and joint solvers in `tanit-mechanisms`.
- [ ] Improved STEP Part 21 import/export fidelity.
- [ ] Performance optimizations for WebAssembly viewport rendering.

---

## Long-Term: Milestone 3 — Ecosystem & Automation

- [ ] Extended Rhai script engine APIs for parametric part generation.
- [ ] Native plugin packaging and verification tools.
- [ ] Multi-window layout customization and docking enhancements.
