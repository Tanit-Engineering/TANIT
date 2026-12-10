# GUI Interaction & Event Handling Architecture

```mermaid
sequenceDiagram
    autonumber
    actor User
    participant OS as OS / winit Event Loop
    participant Chrome as solidcraft-ui-egui (Window Chrome)
    participant EguiCtx as egui::Context
    participant App as SolveApp
    participant Engine as solidcraft-engine (Session)
    participant Doc as solidcraft-doc (Document)

    User->>OS: Mouse Click / Keyboard Input / Drag
    OS->>Chrome: Send WindowEvent (CursorMoved, MouseInput, KeyboardInput)
    Chrome->>Chrome: raw_input_hook() -> collapse pointer motion & read SpaceMouse
    Chrome->>EguiCtx: Feed RawInput to egui Context
    EguiCtx->>App: Run `App::ui()` immediate-mode pass
    App->>App: Render active panels, toolbars, & property inspectors
    App->>Engine: User triggers Action -> `Session::execute(cmd_name, params)`
    Engine->>Engine: Validate params via `CommandSpec` schema
    Engine->>Engine: Push transaction snapshot to Undo Stack & Journal
    Engine->>Doc: Mutate `Document` & trigger feature DAG evaluation
    Doc-->>Engine: Return updated B-Rep bodies & display mesh
    Engine-->>App: Command execution success & status update
    App->>EguiCtx: Request repaint (`ctx.request_repaint()`)
```
