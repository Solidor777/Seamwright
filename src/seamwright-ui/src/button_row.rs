// SPDX-License-Identifier: GPL-3.0-only
//! A row of icon buttons: the shared row under the menu bar and the row at the top of a panel's
//! pane are drawn by the same function.

use seamwright_cmd::CommandId;

use crate::icons::ICON_FAMILY;
use crate::panel_context::{PanelEnv, command_entry};
use crate::{Icon, Text, UiRegistry, labels};

/// Draws the buttons `items` into `ui` and returns the commands whose button, or whose entry in a
/// button's dropdown, was clicked this frame.
///
/// A button shows its icon in the icon font family. Its accessible name is the command's text,
/// and its tooltip is that text with the command's first shortcut, when it has one. It is greyed
/// out while the command is disabled. A button that `registry` gives a dropdown is followed by a
/// small button that opens the choices as menu entries. The buttons wrap onto further rows when
/// they pass the available width, because a mod may add any number of them.
pub(crate) fn show(
    ui: &mut egui::Ui,
    env: PanelEnv<'_>,
    items: &[(CommandId, Icon)],
    registry: &UiRegistry,
) -> Vec<CommandId> {
    let mut chosen = Vec::new();
    let commands = env.session.registry();
    let family = egui::FontFamily::Name(ICON_FAMILY.into());
    ui.horizontal_wrapped(|ui| {
        for (id, icon) in items {
            let Some(def) = commands.command(id) else {
                continue;
            };
            let name = labels::command_text(env.strings, commands, env.toggles, def);
            let action = seamwright_cmd::Action::Command(id.clone());
            let tip = match labels::shortcut_text(env.session, &action, env.platform) {
                Some(shortcut) => {
                    let args = [("command", name.as_str()), ("shortcut", shortcut.as_str())];
                    env.strings.format(Text::ToolbarTooltip, &args)
                }
                None => name.clone(),
            };
            let glyph = egui::RichText::new(icon.0).family(family.clone());
            let enabled = env.session.is_enabled(id);
            let button = ui.add_enabled(enabled, egui::Button::new(glyph));
            let button = button.accessible_name(&name);
            let button = button.on_hover_text(&tip).on_disabled_hover_text(&tip);
            if button.clicked() {
                chosen.push(id.clone());
            }
            let choices = registry.toolbar_choices(id);
            if choices.is_empty() {
                continue;
            }
            let caret = egui::RichText::new(Icon::CARET_DOWN.0).family(family.clone());
            let opened = ui.menu_button(caret, |ui| {
                for choice in choices {
                    if command_entry(ui, env, choice) {
                        chosen.push(choice.clone());
                        ui.close();
                    }
                }
            });
            let label = env
                .strings
                .format(Text::ToolbarChoices, &[("command", name.as_str())]);
            opened.response.accessible_name(label);
        }
    });
    chosen
}
