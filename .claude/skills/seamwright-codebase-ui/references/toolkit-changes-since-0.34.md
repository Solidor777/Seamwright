# Toolkit changes since egui 0.34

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
