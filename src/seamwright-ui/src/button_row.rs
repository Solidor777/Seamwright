// SPDX-License-Identifier: GPL-3.0-only
//! Icon buttons: the shared row under the menu bar and the grid along the edge of a panel's pane
//! are drawn from the same button.

use egui::vec2;
use seamwright_cmd::{Action, CommandId};

use crate::icons::ICON_FAMILY;
use crate::panel_context::{PanelEnv, command_entry};
use crate::{Icon, Text, UiRegistry, labels};

/// The side of a button in a panel's grid, in points.
const BUTTON_POINTS: f32 = 28.0;

/// The empty space on each side of a panel's grid, in points.
const GRID_MARGIN: f32 = 4.0;

/// The number of buttons in a row of a panel's grid.
const GRID_COLUMNS: usize = 2;

/// The width in points that a grid of two columns of buttons takes in `ui`, margins included.
pub(crate) fn grid_width(ui: &egui::Ui) -> f32 {
    let gaps = (GRID_COLUMNS - 1) as f32;
    GRID_COLUMNS as f32 * BUTTON_POINTS + gaps * ui.spacing().item_spacing.x + 2.0 * GRID_MARGIN
}

/// The part of the grid's area `rect` that holds the buttons: `rect` less the margin on each side.
pub(crate) fn grid_inset(rect: egui::Rect) -> egui::Rect {
    rect.shrink(GRID_MARGIN)
}

/// The name of the button of `action`, or `None` when no mod registered it.
fn name_of(env: PanelEnv<'_>, action: &Action) -> Option<String> {
    let registry = env.session.registry();
    match action {
        Action::Command(command) => {
            let def = registry.command(command)?;
            Some(labels::command_text(
                env.strings,
                registry,
                env.toggles,
                def,
            ))
        }
        Action::Tool(tool) => {
            registry.tool(tool)?;
            Some(labels::tool_name(env.strings, registry, tool))
        }
    }
}

/// Draws the button of `action` showing `icon`, at least `side` points square, and returns its
/// response and its accessible name; `None` when no mod registered the command or tool.
///
/// The accessible name is the command's or tool's text, and the tooltip is that text with the
/// first shortcut, when there is one. A command button is greyed out while the command is
/// disabled and shows as pressed while its check mark is on. A tool button is greyed out while no
/// document is open and shows as pressed while its tool runs. A button that gains the keyboard focus scrolls into view.
pub(crate) fn draw_button(
    ui: &mut egui::Ui,
    env: PanelEnv<'_>,
    (action, icon): (&Action, Icon),
    side: f32,
) -> Option<(egui::Response, String)> {
    let name = name_of(env, action)?;
    let tip = match labels::shortcut_text(env.session, action, env.platform) {
        Some(shortcut) => {
            let args = [("command", name.as_str()), ("shortcut", shortcut.as_str())];
            env.strings.format(Text::ToolbarTooltip, &args)
        }
        None => name.clone(),
    };
    let (enabled, pressed) = match action {
        Action::Command(command) => (
            env.session.is_enabled(command),
            matches!(env.session.check_state(command), Some((_, true))),
        ),
        Action::Tool(tool) => (
            env.session.active().is_some(),
            env.session.active_tool() == Some(tool),
        ),
    };
    let family = egui::FontFamily::Name(ICON_FAMILY.into());
    let glyph = egui::RichText::new(icon.0).family(family);
    let button = egui::Button::new(glyph)
        .selected(pressed)
        .min_size(vec2(side, side));
    let response = ui.add_enabled(enabled, button);
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let response = response.accessible_name(&name);
    let response = response.on_hover_text(&tip).on_disabled_hover_text(&tip);
    Some((response, name))
}

/// Draws the small button after the button named `name` that opens `choices` as menu entries, and
/// adds the commands clicked to `chosen`.
fn dropdown(
    ui: &mut egui::Ui,
    env: PanelEnv<'_>,
    name: &str,
    choices: &[CommandId],
    chosen: &mut Vec<Action>,
) {
    let family = egui::FontFamily::Name(ICON_FAMILY.into());
    let caret = egui::RichText::new(Icon::CARET_DOWN.0).family(family);
    let opened = ui.menu_button(caret, |ui| {
        for choice in choices {
            if command_entry(ui, env, choice) {
                chosen.push(Action::Command(choice.clone()));
                ui.close();
            }
        }
    });
    let label = env
        .strings
        .format(Text::ToolbarChoices, &[("command", name)]);
    opened.response.accessible_name(label);
}

/// The commands that `registry` lists in the dropdown of the button of `action`.
fn choices_of<'a>(registry: &'a UiRegistry, action: &Action) -> &'a [CommandId] {
    match action {
        Action::Command(command) => registry.toolbar_choices(command),
        Action::Tool(_) => &[],
    }
}

/// Draws the buttons `items` into `ui` as a row and returns the actions whose button, or whose
/// entry in a button's dropdown, was clicked this frame.
///
/// A button that `registry` gives a dropdown is followed by a small button that opens the choices
/// as menu entries. The buttons wrap onto further rows when they pass the available width,
/// because a mod may add any number of them.
pub(crate) fn show(
    ui: &mut egui::Ui,
    env: PanelEnv<'_>,
    items: &[(Action, Icon)],
    registry: &UiRegistry,
) -> Vec<Action> {
    let mut chosen = Vec::new();
    ui.horizontal_wrapped(|ui| {
        for (action, icon) in items {
            let Some((response, name)) = draw_button(ui, env, (action, *icon), 0.0) else {
                continue;
            };
            if response.clicked() {
                chosen.push(action.clone());
            }
            let choices = choices_of(registry, action);
            if !choices.is_empty() {
                dropdown(ui, env, &name, choices, &mut chosen);
            }
        }
    });
    chosen
}

/// Draws the buttons `items` into `ui` as a grid of two columns, filled row by row, and returns
/// the actions whose button, or whose entry in a button's dropdown, was clicked this frame.
///
/// A button that `registry` gives a dropdown takes two cells: the button and the small button
/// that opens the choices. It starts a row, so the two stay together.
pub(crate) fn show_grid(
    ui: &mut egui::Ui,
    env: PanelEnv<'_>,
    items: &[(Action, Icon)],
    registry: &UiRegistry,
) -> Vec<Action> {
    let mut chosen = Vec::new();
    let grid = egui::Grid::new("tool_grid")
        .min_col_width(BUTTON_POINTS)
        .min_row_height(BUTTON_POINTS);
    grid.show(ui, |ui| {
        let mut column = 0;
        for (action, icon) in items {
            let choices = choices_of(registry, action);
            let cells = if choices.is_empty() { 1 } else { 2 };
            if column + cells > GRID_COLUMNS {
                ui.end_row();
                column = 0;
            }
            let Some((response, name)) = draw_button(ui, env, (action, *icon), BUTTON_POINTS)
            else {
                continue;
            };
            if response.clicked() {
                chosen.push(action.clone());
            }
            if !choices.is_empty() {
                dropdown(ui, env, &name, choices, &mut chosen);
            }
            column += cells;
            if column >= GRID_COLUMNS {
                ui.end_row();
                column = 0;
            }
        }
    });
    chosen
}
