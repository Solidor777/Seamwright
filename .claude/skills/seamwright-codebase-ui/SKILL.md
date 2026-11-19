---
name: seamwright-codebase-ui
description: Use before reading, planning, implementing or reviewing code under src/seamwright-ui/ or src/seamwright/, or any code that adds panels, menus, strings or preferences to the Seamwright interface. Holds the interface crate's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and the notes on the interface toolkit.
---

# Seamwright codebase: the interface crate

`seamwright-ui` is the front end and `seamwright` is the executable that opens it. Load `seamwright-codebase-core` first, and `seamwright-codebase-cmd` for the registries and the session the interface draws from.

## Seams

- **Changing a document.** The interface changes a document only by running an engine command through `Session::run`. It holds no document logic of its own.
- **Strings.** Text the user sees comes from `Strings`. A fixed interface string is a `Text` variant. The name of a registry item (a command, tool, panel, kind, format, namespace, parameter or choice option) is looked up by a key derived from its id.
- **What this crate calls.** Every other library crate of the workspace; `serde_json`, `thiserror` and `tracing`.

Files by subject: `strings` (`Text`, `StringTable`, `Strings`, `SchemaOwner`, `StringsError`, `builtin_tables`), `dock` (the docking tree, named layouts, `layouts.json`), `generic_panel` (the content of a panel that has no custom drawing), and the English table `strings/en.json` in the crate folder.

## Invariants

- No user-visible literal lives outside `strings/en.json`. Code names a `Text` variant or a registry item, never English prose.
- Every `Text` key and every derived key of the built-in registry is in every built-in table. The tests in `strings/tests.rs` fail when a key is missing, and when the English table holds a key nothing uses.
- `Text::ALL` lists every variant, because the enum, the list and the keys come from one macro, `define_texts`.
- A lookup goes to the active table, then the English table, then a fallback: the key itself for a `Text`, the mod's own label for a registry item, the namespace text for a namespace.

## Gotchas

- **Derived keys.** `command.<id>`, `tool.<id>`, `panel.<id>`, `kind.<id>`, `format.<id>`, `namespace.<namespace>`, `param.<owner>.<owner id>.<param>` and `choice.<owner>.<owner id>.<param>.<option id>`, where `<owner>` is `kind`, `command` or `tool`. A registered message has the key `message.<key>`.
- **A message keyed by a command id has no key of its own.** It is translated through that command's `command.<id>` key, so a translator sees each command label once.
- **A new built-in command, parameter, choice option or message needs its English line** in `strings/en.json`, or the key tests fail. A removed one leaves an unused key, which also fails.
- **`Strings::format` scans the template once.** A value that itself holds `{name}` is not expanded again, and a placeholder with no argument stays as written.
- **An unknown starting language selects English** and logs a warning. `Strings::set_language` returns false for a language with no table.
- **Banned literal shapes.** The comment scan reads every string literal, declared identifier and file base name. A capital A, C, F, H, R or V followed by a single digit, and a capital D, I, T or W followed by digits, fail anywhere in code or comments.
- **An honest literal that trips the scan** gets a proposed entry in `.claude/comment-scan-allowlist.toml` for that file and exact text, and the owner rules on it. Never reword, split or assemble a string to hide it from the scan.

- **The dock** (`dock`) owns the egui_tiles tree, the named layouts and `layouts.json`. `ShellApp` holds one. It changes the dock through `ShellRequest` (`ResetLayout`, `SaveLayout`, `UseLayout`, `TogglePanel`, `FocusNextPanel`) drained after the frame, and calls `Dock::ui` and `Dock::names` directly while drawing. `Dock::load` takes `&Strings`, so its status messages follow the active language; the caller sets the language before loading. `Dock::unusable_message` holds the message for a layouts file found unusable, which `ShellApp` shows again when a save writes nothing.
- **Usable-tree invariant.** A saved tree is used only when its panes name each expected panel exactly once (and it has no loop or dangling child id). A `current` that is not a layout at all (the file fails to parse) gives the default layout and a message, and the file is never written in that run. A well-formed `current` that is unusable with these panels (wrong panes, a loop, a dangling child) also gives the default layout and a message, but the file stays writable.
- **The dock turns off egui_tiles' `cycle_tabs_with_keyboard`**, so `Ctrl+Tab` does not cycle tabs under the pointer; panel focus moves through `FocusNextPanel`.
- **Toggle commands** (`shell.toggle_panel_<hash>`) exist only because `assemble_registry` builds the registry twice: the first pass finds the non-centre panels. Every registry the shell runs on comes from it.
- **Layout names in the View menu** are `MenuEntry::Layout`; a click queues a `PanelEffect::Run` of `shell.use_layout`, so `MenuBar::show` takes the effect queue.

- **Schema editors and the property panel** (`editors`, `properties`). `param_field` draws one editor per `ParamType` and returns a `ParamChange` only on a real change; the panel turns it into `seamwright.set_param` through `PanelContext::run_command`, so every edit is undoable and the steps of one drag share a `GestureId`. `generic_panel` draws a `PanelItem::Properties` item with the same `object_fields`. `show_field` is the crate-private form that also returns the response.
- **Editor gotchas.** `Response::labelled_by` clears the explicit accessible name, so `object_fields` sets the name again after it. `Response::context_menu` opens its popup under the id a combo box uses for its own popup, so the reset menu is `Popup::context_menu(..).id(..)` with an id of its own. `Ui::data_mut(..).remove_temp` needs `Default`; a `GestureId` is removed with `remove`. A mixed number starts its field at zero (or the nearest bound), because `FieldValue::Mixed` carries no value.

## Tests and fixtures

- `dock` has its tests in `dock/tests.rs`. Fixtures there: `ExtraMod` (a left and a bottom panel), `CanvasMod` (a centre panel), `registry_with` (built-ins, shell mod, `PadMod`, then the given mods), `fresh_dock`, `write_layouts`, `saved_default` and `a_container_key`. `PadMod` and `scratch_dir` come from `crate::fixtures`. `Dock::is_visible` and `Dock::focused` exist only under `cfg(test)`.
- `strings` has its tests in `strings/tests.rs`. `LoneMod` there is a one-off mod with no line in any table, for the fallback to a mod's own label.

## Toolkit notes

For egui 0.37.0, eframe 0.37.0, egui_kittest 0.37.0 and kittest 0.5.0. Signatures are read from the crate sources in the cargo registry. Lines marked "not confirmed" are not: check the source before relying on them.

### The app and its window

- `eframe::App`: the required hook is `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)`. The optional `fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame)` runs without drawing.
- `eframe::run_native(app_name: &str, NativeOptions, AppCreator) -> eframe::Result`. `AppCreator` is `Box<dyn FnOnce(&CreationContext<'_>) -> Result<Box<dyn App>, Box<dyn Error + Send + Sync>>>`. `CreationContext::egui_ctx` is the context.
- `NativeOptions { viewport: egui::ViewportBuilder, renderer, persist_window, clipboard_shortcuts, .. }`. `ViewportBuilder::with_inner_size([w, h])`.
- Close: `ctx.input(|i| i.viewport().close_requested())`; `ctx.send_viewport_cmd(ViewportCommand::CancelClose)`, `Close`, `Title(String)`.
- `ctx.request_repaint()`, `ctx.request_repaint_after(Duration)`.

### Layout

- Panels are shown inside a `Ui`: `egui::Panel::top(id_salt)`, `bottom`, `left`, `right`, with `.resizable(..)`, `.default_size(..)`, `.show(ui, |ui| ..)`. `egui::CentralPanel::default().show(ui, |ui| ..)` goes last.
- `ui.horizontal`, `ui.add`, `ui.add_enabled(bool, widget)`, `ui.add_enabled_ui`, `ui.label`, `ui.button`, `ui.separator`, `ui.heading`, `ui.max_rect`, `ui.available_size`, `ui.painter`, `ui.ctx`. `Ui` derefs to `Context`.
- `ScrollArea::vertical().id_salt(..).show(ui, ..)`, `CollapsingHeader::new(text).default_open(..).show(ui, ..)`, `Grid::new(salt).num_columns(..).show(ui, ..)`, `Label::new(..).truncate()`.
- `UiBuilder::new().id_salt(..).max_rect(..).layout(..).sense(..).disabled()` with `ui.scope_builder(builder, |ui| ..)`. `ui.allocate_response(size, Sense) -> Response`, `ui.interact(rect, id, sense)`.
- Ids: `Id::unique(x)` for a global id, `id.with(salt)` for a child. `Ui::scope_id()`, `Ui::unique_id()`, `ui.make_persistent_id(salt)`, `ui.push_id(salt, |ui| ..)`.

### Menus and windows

- `egui::MenuBar::new().ui(ui, |ui| ..)`. `ui.menu_button(text, |ui| ..)` opens a menu, and a submenu when called inside one.
- An entry is `egui::Button::new(text).shortcut_text(text)`. The shortcut is drawn weak at the right edge. A click closes the menu. `ui.close()` closes it by hand. A greyed entry is `ui.add_enabled(false, button)`.
- **A button's accessible label is all its text joined by spaces, the shortcut included**: `New Ctrl+N`. `menu::entry` is the one place a menu entry is drawn: it names the node by the command alone with `response.accessible_name(text)` and reports the shortcut with `ctx.accesskit_node_builder(response.id, |node| node.set_keyboard_shortcut(..))`. A test finds an entry by its command name.
- `MenuConfig { close_behavior: PopupCloseBehavior, .. }` changes when a menu closes.
- Context menus: `response.context_menu(|ui| ..)`. The widget must sense clicks.
- `egui::Modal::new(id).show(ctx, |ui| ..) -> ModalResponse<T>` with `inner`, `response`, `backdrop_response` and `should_close()` (a backdrop click, `ui.close()` or Escape).
- `egui::Window::new(title).id(..).open(&mut bool).collapsible(..).resizable(..).anchor(Align2, offset).show(ctx, |ui| ..)`.

### Widgets

- `DragValue::new(&mut n)` with `.range(a..=b)`, `.speed(..)`, `.min_decimals(..)`, `.max_decimals(..)`, `.fixed_decimals(..)`, `.prefix(..)`, `.suffix(..)`, `.clamp_existing_to_range(bool)` (default true), `.update_while_editing(bool)` (default true), `.custom_formatter(|f64, RangeInclusive<usize>| -> String)`, `.custom_parser(|&str| -> Option<f64>)`.
- `Response`: `drag_started`, `dragged`, `drag_stopped`, `changed`, `lost_focus`, `gained_focus`, `has_focus`, `clicked`, `on_hover_text`, `on_disabled_hover_text`.
- `Checkbox::new(&mut bool, text).indeterminate(bool)`. The mixed state is drawn and reported to accessibility as mixed; the bool is unchanged.
- `TextEdit::singleline(&mut text).id_salt(..).hint_text(..).char_limit(usize).desired_width(f32).show(ui) -> TextEditOutput`. `ui.text_edit_singleline(&mut text) -> Response`. A single-line field loses focus on Enter.
- `ComboBox::from_id_salt(salt)` or `from_label(..)`, then `.selected_text(..).width(..).show_ui(ui, |ui| ..)`. Options are `ui.selectable_value(&mut current, value, text)`; `ui.selectable_label(checked, text)` is the bare form.

### Theme and fonts

- `ctx.set_theme(egui::ThemePreference::Dark)`, `Light` or `System`. `ctx.theme() -> Theme`. `ctx.set_visuals_of(Theme, Visuals)`, `ctx.style_mut_of(Theme, |style| ..)`.
- Fonts: `FontDefinitions::default()`, `font_data.insert(name, Arc::new(FontData::from_static(bytes)))`, `families.insert(FontFamily::Name("x".into()), vec![..])`, `ctx.set_fonts(..)`. `ctx.add_font(FontInsert::new(..))` adds one font. `RichText::new(..).family(..)` uses a named family.

### Focus and input

- `response.request_focus()`, `surrender_focus()`, `has_focus()`. `Memory::request_focus(id)`, `has_focus(id)`, `focused()`, `set_focus_lock_filter(id, EventFilter)`.
- `ctx.egui_wants_keyboard_input()` is true while any widget has keyboard focus. `ctx.text_edit_focused()` is true only for a text field.
- Events, read with `ctx.input(|i| ..)` from `i.events`: `Event::Key { key, physical_key, pressed, repeat, modifiers }`, `Copy`, `Cut`, `Paste(String)`, `Text(String)`, `ModifiersChanged`, `PointerMoved(Pos2)`, `PointerButton { pos, button, pressed, modifiers }`, `MouseWheel { unit, delta, phase, source, modifiers }`.
- `Modifiers { alt, ctrl, shift, mac_cmd, command }`. `command` is Ctrl on Windows and Linux and Cmd on macOS.
- `egui::Key::name()`, `symbol_or_name()`, `from_name()`. `egui::PointerButton::{Primary, Secondary, Middle, Extra1, Extra2}`.
- `i.key_pressed(Key)`, `i.modifiers`, `i.pointer.hover_pos()`, `i.pointer.interact_pos()`, `i.pointer.button_down(..)`, `i.smooth_scroll_delta`, `i.zoom_delta()`.
- Consuming a key, inside `ctx.input_mut(|i| ..)`: `i.consume_key(Modifiers, Key) -> bool`, `i.consume_shortcut(&KeyboardShortcut::new(modifiers, key))`. Matching ignores extra Shift and Alt, so test the most specific chord first. `i.events.retain(..)` removes events by hand.
- Temporary data: `ctx.data_mut(|d| d.insert_temp(id, value))`, `ctx.data(|d| d.get_temp::<T>(id))`, `get_temp_mut_or_default`, `remove_temp`. The value is `Any + Clone + Send + Sync`.

### Accessibility

- `response.labelled_by(id)`, `response.widget_info(|| WidgetInfo::labeled(Role, enabled, label))`. Other builders: `WidgetInfo::selected`, `drag_value`, `slider`, `text_edit`. Roles are `egui::Role`, the accesskit type.
- Not confirmed: the role a bare `allocate_response` node gets.

### Tests with egui_kittest

- `Harness::new_ui(|ui| ..)`, `Harness::new_ui_state(|ui, state| .., state)`, or `Harness::builder()` with `.with_size(..)`, `.with_pixels_per_point(..)`, `.with_max_steps(u64)` (default 4), `.with_step_dt(..)`, `.with_os(..)`, `.with_theme(..)`, `.with_accessibility_check(bool)`, `.with_context_setup(|ctx| ..)`, then `.build_ui(..)` or `.build_ui_state(..)`. The closure always gets `&mut egui::Ui`. The field `harness.ctx` is the context.
- **The accessibility check is on by default**: the harness panics when a visible input widget has no accessible name. Give the widget a label; do not turn the check off.
- Frames: `step()`, `run()` (panics if still repainting after the step limit), `try_run()`, `run_ok()`, `run_steps(n)`.
- Input: `key_press(Key)`, `key_press_modifiers(Modifiers, Key)`, `key_down`, `key_up`, `key_combination(&[Key])`, `event(Event)` for a raw event, `hover_at(Pos2)`, `drag_at`, `drop_at`, `remove_cursor()`, `set_size(..)`. App state: `state()`, `state_mut()`.
- Queries need `use egui_kittest::kittest::Queryable;`. `get_by_label(&str)` panics on no match or several; `query_by_label` gives an `Option`. Also `get_by_label_contains`, `get_all_by_label`, `query_all_by_role`, `get_by_role(Role)`, `get_by_role_and_label`, `get_by_value`, `get_by(predicate)`.
- A node: `click()`, `click_secondary()`, `hover()`, `focus()`, `type_text(&str)`, `rect()`, `value()`, `is_focused()`. With `use egui_kittest::kittest::NodeT;`, `node.accesskit_node()` gives `label()`, `value()`, `role()`, `is_focused()`, `is_disabled()`, `toggled()`, `numeric_value()`.
- A click on a disabled node is sent and egui ignores it.
- One headless pass, for a doctest: `let ctx = egui::Context::default(); let output = ctx.run_ui(egui::RawInput::default(), |ui| { .. }); output.drop_without_applying_deltas();`. An output that is just dropped panics in a debug build, because its texture updates were not handled. `ctx.run_pass(input, |ctx| ..)` gives the context instead of a `Ui`.

### Docking with egui_tiles

For egui_tiles 0.18.0, read from the crate source. The registry copy has no changelog; the changes since 0.15.0 below come from comparing the public items of the two source trees.

- `Tree<Pane>`: `Tree::new(id, root: TileId, tiles: Tiles<Pane>)`, `Tree::empty(id)`, `new_tabs`, `new_horizontal`, `new_vertical`. Public fields `root: Option<TileId>` and `tiles`. `tree.ui(&mut behavior, ui)` simplifies, drops unreachable tiles, lays out and draws, in that order.
- `Tiles<Pane>`: `insert_pane(pane) -> TileId`, `insert_container(impl Into<Container>) -> TileId`, `insert_tab_tile`, `insert_horizontal_tile`, `insert_vertical_tile`, `get(id) -> Option<&Tile<Pane>>`, `get_pane(&id)`, `get_container(id)`, `get_mut(id)`, `iter()` and `tile_ids()` (arbitrary order), `parent_of(id)` (a scan of every tile), `rect(id)` (set by the last `ui`).
- `TileId(pub u64)`. `Tile::Pane(pane)` or `Tile::Container(container)`.
- `Container::{Tabs(Tabs), Linear(Linear), Grid(Grid)}`; `container.children()` iterates the child ids in order. `Tabs::new(children)` with public `children` and `active: Option<TileId>`, and `set_active(child)`. `Linear::new(LinearDir::Horizontal | Vertical, children)` with public `children`, `dir` and `shares`; `linear.shares.set_share(child, share)`. Shares are relative weights and default to 1.
- **Visibility.** `tiles.set_visible(id, bool)` and `is_visible(id)` are the flag set by the caller. A hidden tile keeps its place among its parent's children. `is_visible_in_layout(id)` is false too for a container whose children are all hidden.
- **Making a tab active.** `tree.make_active(|id, tile| ..) -> bool` makes each matching tile, and its ancestors, the active tab of the tab containers above it.
- **`Behavior<Pane>` hooks.** Required: `pane_ui(&mut self, ui, tile_id, pane: &mut Pane) -> UiResponse` (return `UiResponse::None` unless the pane starts its own drag) and `tab_title_for_pane(&mut self, pane: &Pane) -> WidgetText`. Optional: `is_tab_closable(&self, tiles, tile_id) -> bool` (false by default), `on_tab_button(&mut self, tiles: &mut Tiles<Pane>, tile_id, response: Response) -> Response` (called for each tab; the place for a context menu), `simplification_options(&self) -> SimplificationOptions`, `paint_on_top_of_tile(&self, painter, style, tile_id, rect)`, `tab_ui` to draw a tab entirely.
- **Simplification runs every frame.** The default options remove a tab container that has one child, so a lone pane has no tab. `all_panes_must_have_tabs: true` keeps a tab on every pane. Container tiles can be removed, joined or replaced; a pane keeps its `TileId`.
- **A tab is an accessibility node** of role `Button` named by its title, marked selected when active. A test finds it by label.
- **Serde** (feature `serde`): `Tree`, `Tiles`, `Tile`, `TileId` and the containers derive both traits when `Pane` does. The hidden set is part of the serialised `Tiles`; the rectangles are not. An infinite tree width or height is written as null.
- **A tree read from a file is not checked.** Drawing skips a child id that has no tile. Not confirmed by a run, but read from the recursive drawing code: a container that is its own descendant recurses without end. `Dock` checks a read tree before using it.
- **Changed since 0.15.** New: `Behavior::cycle_tabs_with_keyboard` (true by default: `Ctrl+Tab` and `Ctrl+Shift+Tab` cycle the tab container under the pointer), `Behavior::is_tab_bar_visible`, `Container::replace_child`, `Tabs::cycle_active`, `Tiles::is_visible_in_layout`, `Tree::is_visible_in_layout`, `Tiles::recompute_next_tile_id`. `Linear::layout` is no longer public. The `ScrollState` arrow and update methods take a size and an id.

### Changed since 0.34

- `App::update` is gone: the hooks are `ui` and `logic`.
- `Context::run` is gone: use `run_ui` or `run_pass`.
- `TopBottomPanel` and `SidePanel` are gone: `Panel` is shown in a `Ui`. `show_inside` is a deprecated name for `show`, and `show_animated_inside` became `show_collapsible`.
- `Id::new` is deprecated (0.37): use `Id::unique` or a salt. `Ui::id` became `Ui::scope_id` (0.37).
- `WidgetType` became `Role` (0.37).
- Widgets take text and images as atoms (`IntoAtoms`), which is how a button holds a shortcut text.
- Modifier changes arrive as `Event::ModifiersChanged` (0.36).
- `raw_scroll_delta` is gone: use `smooth_scroll_delta` or the `MouseWheel` event.
- `wants_keyboard_input` is named `egui_wants_keyboard_input`.
- In egui_kittest the accessibility check and a panic on a missing glyph are on by default (0.37). `.allow_missing_glyphs()` on the builder turns the second off.
- `default_fonts` is no longer a default feature of egui (0.37). The workspace turns it on through eframe.
- A `Window` moves only by its title bar (0.35).
- A menu opens on hover while another menu is open (0.37).
- The release-note facts above were read as summaries of the changelog, not as its full text.
