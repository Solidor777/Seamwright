# Command invocation, shortcuts and the tool bar

Files: `invoke` (`FileDialogs`, `ParamPrompt`, `PromptAnswer`, path helpers), `shortcuts` (`chord_from_key`, `press_of`), `tool_bar` (`ToolBar`). The orchestration (`invoke`, `run_invoked`, `answer_prompt`, `dispatch_shortcuts`, `start_tool`) lives in `app.rs`, because `ShellApp`'s fields are private.

## Seams

- **One entry for every command start.** Menus, shortcuts and `PanelEffect::Invoke` all reach `ShellApp::invoke`. It reports an unknown or disabled command, runs one with no missing parameters, opens a picker when the only missing parameter is a `FilePath` and `FileDialogs` is set, and otherwise opens the `ParamPrompt`.
- **Missing means `default: None`.** `ParamSchema::resolve` is the final check, and its error shows inside the prompt.
- **`FileDialogs`** is the public trait the executable implements with native dialogs. `ShellConfig::with_file_dialogs` sets it. Without it a path parameter is typed in the prompt. Its calls return a `PendingPick` and never block.
- **A picker in flight.** `invoke` stores a `PickInFlight` (command, parameter, the document active at that moment) in `ShellApp::picking`; `poll_pick` (once in `invoke` for an answer that is already there, then every frame, asking for a repaint after `PICK_POLL` while it waits) runs the command with the chosen path on that document, or drops the answer when the document is gone, or runs nothing when cancelled. `settle_save` and `begin_save` wait on it, so a quit or close that needs a save-as continues only after the picker answers. The prompt's Browse button holds its own pick in `ParamPrompt::browsing` and is disabled while it waits.
- **A `FilePath{save:true}` path with no extension** gets the schema's first extension, for the picker and the prompt alike (`add_save_extensions`).
- **Save without a path** (`CommandError::NoPath` from `seamwright.save`) continues as `seamwright.save_as`.
- **Tool options** are remembered per tool in `ToolBar::options` for the session. A change queues `PanelEffect::StartTool`, which `apply` turns into `start_tool` with the remembered options. Option effects are pushed before the status bar's button effects, so they apply first.
- **Status-bar tool prompt.** `status::show` takes a closure for it. A value pick draws the editor of the command parameter of that name, else of the tool's `values` entry (labelled by the key `param.tool.<tool id>.<name>`), and keeps its typed text in `ToolBar::pending`, cleared when a tool starts or none is active. The number editor commits typed text only when it loses focus, which happens in the frame of the click on Apply, so Apply stays enabled while the editor has focus; greying it out until a value is set would swallow that click.

## Gotchas

- **Shortcuts are skipped** while the prompt, the command palette or the recovery, quit or close dialog is open, a chord is being captured in the preferences window, or `text_edit_focused()` is true; a focused button does not stop them. A consumed press is removed from `input.events`, so a widget does not also see it.
- **While a tool runs**, Escape cancels it and Enter confirms it when its prompt accepts `PickKind::Confirm`, before the keymap is read. This holds even when a non-text widget (a Tab-focused checkbox, combo or button) has the focus: that widget does not see the consumed press.
- **`press_of`** ignores repeats, and maps Copy, Cut and Paste events to Mod+C, Mod+X and Mod+V.
- **`chord_from_key`** reads function keys from `Key::name()`. On macOS command is `mac_cmd`; elsewhere it is `ctrl` and the Cmd/Windows key is ignored.
- **The prompt's initial focus goes to the first text-style parameter** (`takes_text`: Text, Number, Int, Point, FilePath), never to a checkbox or combo, so a prompt of only those starts with nothing focused and Enter runs it.
- **The prompt is an `egui::Modal`.** Enter runs only when no widget holds the focus (a focused Browse button or combo takes the Enter itself), Escape and the Cancel button cancel (Escape not while a multi-line text field has the focus). A click outside the window does nothing: `Modal::should_close` also reports a backdrop click, so the prompt masks it with `backdrop_response.clicked()`. Run reads the field being edited because an editor commits on `lost_focus`.
- **Do not use `egui::Grid` in the prompt.** Its state keeps requesting repaints, so `Harness::run` exceeds its step limit. The rows are a label and a `horizontal` pair.
- **Visible labels** are tied to their field with `attach_label` (`labelled_by` plus an accessible name, except for points).

## Icons and the toolbar

- `icons`: `Icon` (a char of the bundled solid icon font, with `ALL`), `ICON_FAMILY` and `install_fonts`. The font is `assets/font-awesome/fa-solid-900.otf` (Free edition only; Pro files never enter the repository) with its `LICENSE.txt`, listed in `docs/PROVENANCE.md`. `ShellApp::sync_theme` installs it on the first frame with `Context::add_font`. `install_fonts` also adds the icon font and a bundled symbol font (`assets/noto-sans-symbols-2/`, OFL, in `docs/PROVENANCE.md`) as the lowest-priority fallback of the proportional and monospace families: the macOS shortcut labels (`Chord::label`) are the control, option, shift and command key symbols, which no default font holds. The kittest fixtures panic on a missing glyph, so a macOS CI run catches a label with none.
- `UiRegistrar::toolbar_item(command, icon)` fills `UiRegistry::toolbar_items`. A command has one toolbar button and may also sit in a menu; the duplicate check for buttons is separate from `placed`.
- `show_toolbar` (in `app.rs`) draws the buttons in a top panel under the menu bar. A button is named by `labels::command_text`, so it shares its label with the menu entry. Its tooltip is `Text::ToolbarTooltip` with the first shortcut.

## Fixtures

`fixtures`: `FakeDialogs` (queued answers, `calls()`, `hold`, `release`), `DialogCall`, `Shell::start_with_dialogs`, `press`, `press_held`, `send`, `type_text`, `type_into`, `egui_key`, `all_keys`. `PadMod` has `pad.label_file` (a required `FilePath` and a required `Text`). `type_into` finds a text or number field by role, so a menu button of the same name does not clash.

## Accessibility fixtures

- `Shell::unnamed_controls` (a name needs a letter or digit, so an icon glyph alone fails), `focused_label`, `focused_control` and `interactive_controls` (node identity plus label, so two controls named alike stay apart; enabled controls only: a greyed control takes no Tab focus), `controls_out_of_reach` (not wholly inside the window, or its centre under a layer above the panels; meaningful only with no menu, dialog or window open), `focused_out_of_reach` (the same rule for the focused node) and `resize` (small-window runs). `INTERACTIVE` is the input roles the built-in surfaces draw plus the multiline, slider, colour, link, switch and splitter roles (not egui's whole input set), and is also the set `Shell::click` finds nodes in. The tests are `app/tests/accessibility.rs`; `surfaces()` lists every surface that must have named controls, and needs an expected sign per surface (a label, `has_in_menu` or an `app()` predicate) that is false on a fresh shell.
- Reach tests press real Tab and Shift+Tab.
- A point editor uses `horizontal_wrapped`, so its two fields wrap inside a narrow properties panel instead of clipping. The toolbar row (`show_toolbar`) is `horizontal_wrapped` because a mod may add any number of buttons. The tool options row does not wrap; it fits at 800 logical pixels.
- The property panel scrolls a field that gains the keyboard focus into view (`Response::scroll_to_me`); egui's scroll area does not follow Tab by itself.

## Start values and the system clipboard read

- `ShellApp::apply_start` runs the `CommandDef::start` function (`StartFn`) of a command whose parameter prompt opens, on both prompt paths (`ParamPrompt::laid_out` and `ParamPrompt::new`), and gives each returned value to `ParamPrompt::start_with`. The function gets the session and the `InterfaceSettings` that `canvas::interface_settings` builds from `CanvasSettings` and `DisplayUnits` at that moment: every canvas distance in millimetres under `canvas.<setting>`, every canvas on-off setting as a bool, and the millimetres in one display length unit (`to_display_length`). `canvas.set_snap_step` uses it (`snap_step_start`). A new canvas setting a prompt should see is a line in `interface_settings`.
- `SystemClipboard::must_read` takes the `CommandDef` and is true when it sets `reads_system_clipboard` and no paste event was just read. The shell names no paste command id. A mod command that sets the option gets the same read (`clipboard/tests.rs`, `MarkMod`).
