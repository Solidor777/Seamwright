# The command palette and the document area

Files: `palette` (`fuzzy_score`, `rank`, `PaletteEntry`, `PaletteAction`, `entries`, `Palette`, `PaletteAnswer`), `document_area` (`DocumentAreaView`). `ShellApp` holds `palette: Option<Palette>`; `answer_palette` and `choose` in `app.rs` act on the answer.

## Seams

- **Opening.** The shell command `shell.command_palette` (`Mod+Shift+P`, in the Help menu) posts `ShellRequest::OpenPalette`, and `handle` creates the `Palette`.
- **Entries are rebuilt every frame** by `palette::entries` from `PanelEnv` and the layout names: non-internal commands in registry order (label from `labels::command_text`, so a panel toggle reads "Show or Hide X"), then tools, then `Layout: {name}` for each saved layout, then `Open Recent: {name}` for each recent file (detail: the full path; choosing queues `menu::open_recent_effect`). The `Palette` holds only the query and the choice.
- **Choosing** goes through `ShellApp::choose`: a disabled command entry sets the status text from `ShellApp::unavailable_text` (`Text::StatusUnavailableBecause` with the reason when the command declares one, `Text::StatusUnavailable` otherwise), and a disabled tool, layout or recent-file entry sets `Text::StatusUnavailable`; a command goes to `invoke` (so prompts and pickers apply); a tool to `start_tool`; a layout applies `menu::use_layout_effect`.
- **Test accessors** `ShellApp::palette_labels` and `palette_choice` are `cfg(test)`; `ShellApp::env_of` builds a `PanelEnv` from the shell's parts so `draw` and the accessor share one construction while `draw` still borrows `self.palette` mutably.
- **Document area.** `DocumentAreaView` allocates its whole pane with `Sense::click()`, names it `Text::DocumentArea` and opens a context menu of `seamwright.new`, `seamwright.open` and `shell.command_palette` through `PanelContext::command_menu_item`. `show_context_menu_with` draws the same menu with extra entries above them (egui's open rule: secondary click opens, primary click closes); `show_context_menu_opened` takes the open command from the caller (`Some(true)`, `Some(false)` or `None`), as the 3D view does; the canvas view uses it for the object under a right-click and calls it only when there is one.

## Gotchas

- **Palette keys are consumed first, and only while the query field has focus.** `Palette::show` takes Up, Down, Enter and Escape with `consume_key` before the query field is drawn, so the field does not move its cursor or surrender focus on them. It reads focus from the field id kept from the previous frame; on the opening frame (`focus_query`) it counts as focused. Enter on an empty list does nothing.
- **The palette closes when the query field loses focus**, a click outside it included. The check runs after the field is drawn and never on the opening frame, where the focus request has not yet taken effect. A click on an entry in the frame focus is lost still chooses the entry. Once closed it takes no keys, so Enter in a property field commits that field only.
- **Shortcut dispatch skips while the palette is open** (so while its field has focus), as it does for the parameter prompt. Shortcuts run again from the frame after it closes.
- **A disabled entry is a normal button drawn weak**, not an `add_enabled(false, ..)` widget, because egui ignores clicks on a disabled widget and the entry must report why it did nothing.
- **The list scrolls** (320 logical pixels). A positional click on an entry outside the visible part misses it: a test types a query first so the entry is on screen.
- **Fixture.** `Shell::secondary_click_document_area` sends positional secondary press and release at the centre of the node labelled "Document area", whatever its role. `Shell::primary_click_document_area` clicks 20 logical pixels inside its top left corner, because the centre lies under the open palette's list.
