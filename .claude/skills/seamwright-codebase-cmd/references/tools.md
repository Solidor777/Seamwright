# Tools: the registration and what the interface reads from it

A tool is registered with `Registrar::tool(ToolDef { .. })`. The fields the interface reads:

- `id`, `label`, `default_shortcut`: the tool's name, its English text and the chord that starts it until the user changes it.
- `options`: the parameters the tool starts with; `values`: the typed values its prompt can ask for that are not parameters of its command (`PickKind::Value` resolves from the command's parameters first, then `values`).
- `command`: the command the tool runs when it finishes. Any mod may have registered it.
- `create`: makes a running tool.
- `finishes_without_click: FinishesWithoutClickFn` (`fn(&Session) -> bool`): true when the tool can finish without a click right now, computed from the session by the registrant. `ShellApp::start_tool` reads it for any tool and, when it holds, runs the tool's command at once instead of starting the tool; it names no command or kind. `pattern.paste_here` sets it to true when the clipboard holds only primitives (`clipboard::holds_only_primitives`, the check `run_paste` shares); a clipboard holding a piece still starts the tool. Every `ToolDef` literal states it (`|_| false` for a tool that always waits).
- `tip: String`: what the tool does, in English, for its button's tooltip; empty for none. The interface prefers its `tip.tool.<id>` line.
- `escape_steps_back: bool`: Escape sends `ToolInput::Back` while the prompt accepts `PickKind::Back`. Otherwise the interface keeps a grid tool on and cancels any other (ui skill, `references/invoke-shortcuts-tool-bar.md`).

`Tool::preview` returns a `Preview`: `shapes`, `note` (text beside a pattern point, millimetres) and `refused` (why a click would be refused). While `refused` is set the canvas draws the shapes in `CanvasPalette::warning` and the status bar shows the message in place of the prompt.

- `places_at_pointer: bool`: when true, a start from a shortcut, with the pointer over the canvas, places at the pointer at once. The interface sends the running tool a click (`ToolInput::Pointer` with a click gesture) at the pointer's position, as if the user had clicked there. A start from a menu, the toolbar or a palette entry, or from a shortcut with the pointer off the canvas, leaves the tool waiting for a click. The tool must accept `PickKind::Pointer` for the click to count. `pattern.paste_here` sets it; a mod's click-to-place tool sets it the same way, so the interface crate holds no tool id for this. Every `ToolDef` literal states it (`false` for a tool that waits for a click).

The behaviour is read in `ShellApp::start_tool` (`seamwright-ui/src/app.rs`), which posts `CanvasRequest::PlaceAtPointer`; the canvas view resolves it. The test is `canvas/tests/at_pointer.rs`, over a mod defined in that file.
