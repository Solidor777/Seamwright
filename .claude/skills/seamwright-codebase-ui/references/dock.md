# The dock and the layouts

File: `dock` (the docking tree, the named layouts and `layouts.json`).

## Seams

- `ShellApp` holds one `Dock`. It changes the dock through `ShellRequest` (`ResetLayout`, `SaveLayout`, `UseLayout`, `TogglePanel`, `FocusNextPanel`) drained after the frame, and calls `Dock::ui` and `Dock::names` directly while drawing.
- `Dock::load` takes `&Strings`, so its status messages follow the active language; the caller sets the language before loading.
- `Dock::unusable_message` holds the message for a layouts file found unusable, which `ShellApp` shows again when a save writes nothing.
- A layout name in the Window menu's Layouts submenu is `MenuEntry::Layout`; a click queues a `PanelEffect::Run` of `shell.use_layout`, so `MenuBar::show` takes the effect queue.

## Invariants and gotchas

- A saved layout stores the set of hidden panels (`hidden`, the panels' id texts) beside the egui_tiles tree. On load, visibility comes from that list alone, whatever the tree's own record of it says, and only a panel outside the centre is hidden.
- A saved tree is used only when its panes name each expected panel exactly once (and it has no loop or dangling child id). A `current` that is not a layout at all (the file fails to parse) gives the default layout and a message, and the file is never written in that run. A well-formed `current` that is unusable with these panels (wrong panes, a loop, a dangling child) also gives the default layout and a message, but the file stays writable.
- The dock turns off egui_tiles' `cycle_tabs_with_keyboard`, so `Ctrl+Tab` does not cycle tabs under the pointer; panel focus moves through `FocusNextPanel`. Command and tool shortcuts are keymap bindings. The exceptions are Escape, Enter and Backspace while a tool runs, which `ShellApp::dispatch_shortcuts` handles before it reads the keymap, and the Escape and Enter presses that the palette, the parameter prompt and the dialogs read themselves, and the Escape press that the preferences window reads.
- Every pane keeps a tab (`all_panes_must_have_tabs`).
- **Unit overrides.** The dock keeps the current layout's `UnitOverrides` (`unit_overrides.rs`: scope text, then property id text, then `LengthUnit`). Each layout object of `layouts.json` (`current` and every named one) holds them under `units`; a layout without the field has none. `save_named` stores them, `use_named` makes the named layout's the current ones, `reset` clears them. The file is version 2 (`LAYOUTS_VERSION`) and reads versions 1 and 2; every other settings file stays version 1 (`SettingsFile::new` takes the version). `ShellApp::draw` hands panes a copy of the overrides in `PanelEnv` because the dock is borrowed mutably to draw; a pick reaches the dock as `PanelEffect::SetUnitOverride`.
- **Top bars.** `top_bar.rs` holds the four item kinds (`BarItem`: Button, Toggle, Dropdown, Number), registered with `UiRegistrar::bar_button`, `bar_toggle`, `bar_dropdown` and `bar_number` per panel and `BarGroup` (Start from the left, End at the right edge). `DockBehavior::pane_ui` draws a strip above the side grid and the view when the panel has items, and none otherwise. Each item is backed by a command; a toggle needs a `CheckKind::Toggle` check, a fixed dropdown entry a `Choice` check, a number a start function and exactly one number parameter. A built dropdown holds `BarEntry::Run` (the command with exactly the given parameters), `BarEntry::Invoke` (the command the way a menu runs it: enabled check, parameter prompt with start values, failures in the status line) and `BarEntry::Separator`. A dropdown's text is the key `bar.<name>`, which `strings/tests.rs` collects from `UiRegistry::bar_dropdown_names`. A dropdown button's accessible name is that text and its node value is the entry it shows. `PanelEnv::interface` carries the `InterfaceSettings` a number field's start function reads. The end group's width is measured in the same frame, by drawing it on one row in an invisible child ui (`end_width`); it sits at the right edge when it fits beside the start group and otherwise wraps from the next row.
- The focused pane's outline is drawn with `widgets.active.bg_stroke`, the stroke `theme::apply_theme` sets as the focus outline.

- **Panel focus.** `DockBehavior::pane_ui` gives a pane the panel focus on a primary or secondary press inside its rect, so a command run from a right-click menu (Focus) acts on that pane.

## Fixtures

`dock/tests.rs`: `ExtraMod` (a left and a bottom panel), `CanvasMod` (a centre panel), `registry_with` (built-ins, shell mod, `PadMod`, then the given mods), `fresh_dock`, `write_layouts`, `saved_default` and `a_container_key`. `Dock::is_visible` and `Dock::focused` exist only under `cfg(test)`.

## Focus

`view.focus` (`ViewMod`, namespace `view`, key F, `view_mod.rs`) posts `ShellRequest::FocusView`; `ShellApp::handle` calls `Dock::request_frame` with the pointer (the latest position, dropped when another layer such as a menu is over it). The dock records each pane's rect every frame and picks the pane under the pointer, else the focused pane; that pane sees `PanelContext::take_frame_request` once in the next frame and frames its content (the canvas fits the selection or every piece, the 3D view frames the bounding sphere of the selected primitives or all of them and moves the pivot unless the pivot mode is Origin). A pane that ignores the request drops it. Both top bars end with the Focus button.
