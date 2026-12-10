# 14. Commands & Undo/Redo Engine

## 1. Command-Centric Architecture

Everything in SolidCraft is executed through explicit commands managed by `solidcraft-engine` (`crates/engine/src/lib.rs`). UI dialogs, keyboard shortcuts, script calls, and AI agent commands all dispatch commands through a unified execution boundary:

```text
[UI Action / Script / Agent] -> Invokes `Session::execute("solid.box", params)`
                                           |
                                           v
[Command Registry] ----------> Validates parameters via `CommandSpec` & JSON Schema
                                           |
                                           v
[Transaction Recording] ------> Pushes undo state & transaction delta to `Session`
                                           |
                                           v
[Command Execution] ---------> Mutates `Document`, triggers feature DAG recompute
                                           |
                                           v
[Journal Logging] -----------> Logs execution to crash recovery & control log
```

---

## 2. `CommandSpec` Definition

Every engine command defines an explicit schema implementing parameter validation (`schemars`):

```rust
pub struct CommandSpec {
    pub name: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub category: CommandCategory,
    pub parameters_schema: schemars::schema::RootSchema,
    pub returns_schema: schemars::schema::RootSchema,
    pub handler: CommandHandlerFn,
}
```

### Example Engine Commands
- `solid.box`: Creates a primitive box feature.
- `solid.extrude`: Extrudes a 2D profile into a solid/sheet body.
- `solid.fillet`: Applies edge fillets to chosen B-Rep edges.
- `sketch.add_line`: Adds a line segment to an active sketch.
- `sketch.add_constraint`: Adds a geometric/dimensional constraint to a sketch.
- `document.set_parameter`: Updates or creates a user parameter.

---

## 3. Undo/Redo & Transaction Journal

- **Transaction Bundling:** Operations executed within a single UI interaction (e.g., creating a sketch and adding 4 lines) are grouped into a single atomic transaction.
- **Undo Stack:** `Session` maintains an undo/redo history stack of document state deltas. Executing `Session::undo()` reverts the document to the state prior to the transaction and triggers a re-evaluation.
- **Crash Recovery Journaling (`crash.rs`):** Every executed command is serialized into a local crash journal stream. If a system crash or power outage occurs, SolidCraft replays the journal from the last saved state to reconstruct the user's work perfectly.
