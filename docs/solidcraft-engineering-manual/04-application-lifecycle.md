# 04. Application Lifecycle & Execution Loop

## 1. Main Application Startup Sequence

The main desktop executable (`apps/solidcraft/src/main.rs`) initializes the runtime in a multi-stage startup pipeline:

```text
+-------------------------------------------------------------------+
| 1. Process Launch & CLI Flag Parsing                              |
|    - Parses --control <port>, --safe-mode, --read-only, target .sc|
|    - Initializes logging, crash handlers, & environment paths      |
+-------------------------------------------------------------------+
                                  |
                                  v
+-------------------------------------------------------------------+
| 2. Windowing & Graphics Initialization (`startup.rs`)             |
|    - Probes GPU hardware (`gpu_probe.rs`) & configures wgpu backend|
|    - Creates native OS window via winit/eframe                     |
|    - Sets up initial viewport surface & shader compilation worker   |
+-------------------------------------------------------------------+
                                  |
                                  v
+-------------------------------------------------------------------+
| 3. Engine Session & Service Instantiation                         |
|    - Instantiates `Session` in `solidcraft-engine`                |
|    - Loads user preferences, theme tokens, & localized catalogs   |
|    - Spawns background IPC control server (if requested)          |
+-------------------------------------------------------------------+
                                  |
                                  v
+-------------------------------------------------------------------+
| 4. Main GUI Loop Entry (`SolveApp`)                               |
|    - Wraps `SolveApp` inside `App` (implements `eframe::App`)     |
|    - Presents splash/starting screen while shaders settle          |
|    - Hands execution over to egui render pass loop                |
+-------------------------------------------------------------------+
```

---

## 2. Main Frame Execution Loop

SolidCraft runs an immediate-mode UI loop driven by `eframe::App`. Each frame executes the following sequence:

```rust
// Representative lifecycle structure from apps/solidcraft/src/main.rs
impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // 1. Collapse pointer motion & release stale OS inputs
        // 2. Poll 3D SpaceMouse hardware driver events
        // 3. Inject IPC/control events into the raw input stream
        self.solve.raw_input_hook_with_pointers(ctx, raw, self.pointers.take());
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // 1. Check OS system quit signals (SIGTERM / shutdown)
        // 2. Handle starting background setup tasks
        // 3. Process open-document requests & file drops
        // 4. Tick SpaceMouse, Navigation Bridge, and Control Server
        self.solve.logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // 1. Prepare text localization & font databases
        // 2. Render docking layout & active panels (`panel-layout`)
        // 3. Render 3D Viewport canvas via wgpu texture binding
        // 4. Compare changed settings & schedule background flush
    }
}
```

---

## 3. Event Dispatch & State Mutation Flow

When a user interacts with the application (e.g., dragging a dimension, clicking an Extrude button, or triggering an AI agent command), the event follows a strict unidirectional data flow:

```text
[1. User Input Event] (Mouse/Keyboard/SpaceMouse/IPC)
         |
         v
[2. Raw Input Hook] (`raw_input_hook`) -> Collapses events & updates pointer positions
         |
         v
[3. egui Layout Pass] (`ui`) -> UI component detects click/drag & creates Intent
         |
         v
[4. Engine Command Dispatch] (`solidcraft-engine`) -> Validates parameters via `CommandSpec`
         |
         v
[5. Document Mutation] (`solidcraft-doc`) -> Appends/modifies Feature in timeline
         |
         v
[6. Incremental DAG Recompute] (`eval.rs`) -> Re-evaluates affected features & sketches
         |
         v
[7. Kernel Operations] (`solidcraft-kernel`) -> Runs B-Rep ops on `solidcore`
         |
         v
[8. Tessellation] (`solidcore-tess`) -> Generates updated `Mesh` buffers
         |
         v
[9. Viewport Repaint] (`solidcraft-viewport-gpu`) -> Uploads GPU buffers & requests frame repaint
```

---

## 4. Device Loss & Graceful Shutdown

- **Device Recovery (`device_recovery.rs`):** If the GPU driver resets or drops the wgpu context, SolidCraft catches the loss without crashing, reconstructs the wgpu device surface, reloads compiled pipeline shaders, and recovers the active document state.
- **Forced Quit Safety (`system_quit.rs`):** When the OS sends a termination signal, SolidCraft intercept the quit, preserves unsaved design states into a recovery journal (`.sc.recovery`), and flushes persistent settings before exiting.
