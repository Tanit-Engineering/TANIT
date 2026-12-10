# 23. Security & Reliability Architecture

## 1. Zero-Panic Mandate & Hostile Input Resilience

SolidCraft treats all external inputs—user mouse gestures, mathematical expressions, imported STEP/IGES files, network control packets, and design containers—as **hostile**.

### Compiler-Enforced Safety
- **No Unsafe Code:** `#![forbid(unsafe_code)]` is active across all application and engine crates. Memory access is guaranteed safe by Rust's type system.
- **No Panic Annotations:** All core modules enforce:
  ```rust
  #![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
  ```
- **Fuzz Testing (`fuzz.rs`):** Fuzzing harnesses continuously feed random bitstreams into file parsers (STEP, DXF, Gerber, 3MF) to verify that corrupt data returns `Err` without panicking.

---

## 2. Embedded Scripting Sandboxing (`crates/script`)

SolidCraft provides embedded scripting via Rhai (`craft-script`), governed by strict sandbox security boundaries (`docs/design/scripting.md`):

1. **No System Access:** The Rhai engine has no access to the file system, network sockets, or OS process execution.
2. **No Clock / Time Access:** Time functions are disabled to prevent timing side-channel attacks and ensure deterministic WASM execution.
3. **Execution Limits:** `rhai::Engine` is configured with strict operation counts and memory limits to prevent infinite loop Denial-of-Service (DoS) attacks:
   ```rust
   let mut engine = Engine::new();
   engine.set_max_operations(100_000); // Caps maximum operations per evaluation
   engine.set_max_expr_depths(50, 50); // Caps recursion depth
   ```

---

## 3. Memory Admission & Resource Protection

- **Memory Limits (`sysinfo`):** Before allocating large buffers for dense mesh conversions or point cloud imports, SolidCraft queries available system RAM (`sysinfo`). If an import operation exceeds memory admission limits, it fails gracefully with `DocError::Invalid("insufficient memory for import")`.
- **JSON Budget Allocator (`json_budget.rs`):** Caps maximum allocation sizes when deserializing complex JSON payloads over the control server.
