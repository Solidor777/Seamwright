// SPDX-License-Identifier: GPL-3.0-only
//! The tool bar: while a tool runs, its options under the menu bar and its prompt in the status
//! bar.
//!
//! The options of each tool are kept for the session, so a tool started again, from anywhere,
//! starts with the values the user last gave it.

use std::collections::BTreeMap;

use seamwright_cmd::{PickKind, ToolDef, ToolId, ToolInput};
use seamwright_doc::{ParamDef, ParamName, ParamSchema, ParamValues};

use crate::editors::show_field;
use crate::invoke::{attach_label, edited};
use crate::panel_context::{PanelEffect, PanelEnv};
use crate::property_heading::{property_heading, rows_by_property};
use crate::{EditorEnv, FieldValue, SchemaOwner, Text};

#[cfg(test)]
mod tests;

/// The options the user gave each tool, and the value being typed for the running tool.
#[derive(Default)]
pub(crate) struct ToolBar {
    /// The options of every tool the user changed an option of.
    options: BTreeMap<ToolId, ParamValues>,
    /// The values typed in the status bar for the picks of the running tool, by name.
    pending: BTreeMap<ParamName, FieldValue>,
}

/// The default of every parameter of `schema` that has one.
fn defaults(schema: &ParamSchema) -> ParamValues {
    let given = schema
        .defs()
        .iter()
        .filter_map(|def| Some((def.name.clone(), def.default.clone()?)));
    given.collect()
}

/// The value a field starts from when it holds `value`.
fn field_of(value: Option<&seamwright_doc::Value>) -> FieldValue {
    value
        .cloned()
        .map_or(FieldValue::Missing, FieldValue::Single)
}

impl ToolBar {
    /// The options `tool` starts with: those the user gave it, else its defaults.
    pub(crate) fn options_for(&self, tool: &ToolDef) -> ParamValues {
        let remembered = self.options.get(&tool.id);
        remembered.map_or_else(|| defaults(&tool.options), Clone::clone)
    }

    /// Forgets the values typed for the picks of the running tool.
    pub(crate) fn clear_pending(&mut self) {
        self.pending.clear();
    }

    /// Draws the running tool's name and one editor per option into `ui`, the options of each
    /// property after the property's heading.
    ///
    /// A changed option is remembered, and the tool is queued to start again with it. Does
    /// nothing when no tool runs.
    pub(crate) fn show_options(
        &mut self,
        ui: &mut egui::Ui,
        env: PanelEnv<'_>,
        effects: &mut Vec<PanelEffect>,
    ) {
        let Some(tool) = env.session.active_tool() else {
            return;
        };
        let Some(def) = env.session.registry().tool(tool) else {
            return;
        };
        let editor = EditorEnv {
            strings: env.strings,
            units: env.units,
            owner: SchemaOwner::Tool(&def.id),
            enabled: true,
        };
        let options = self.options_for(def);
        ui.horizontal(|ui| {
            ui.strong(env.strings.tool_label(def));
            let all: Vec<&ParamDef> = def.options.defs().iter().collect();
            for (group, params) in rows_by_property(&def.options, &all) {
                property_heading(ui, &env.strings.property_label(group));
                for param in params {
                    let name = env.strings.param_label(editor.owner, param);
                    let label = ui.label(&name);
                    let value = field_of(options.get(&param.name));
                    let (change, response) = show_field(ui, param, &value, &editor);
                    attach_label(&response, &label, &name, param);
                    if let Some(change) = change {
                        let new = edited(&value, &param.ty, &change.edit);
                        let remembered = self.options.entry(def.id.clone());
                        remembered
                            .or_insert_with(|| options.clone())
                            .insert(param.name.clone(), new);
                        effects.push(PanelEffect::StartTool(def.id.clone()));
                    }
                }
            }
        });
    }

    /// Draws the running tool's prompt into `ui` and returns whether a tool runs.
    ///
    /// The prompt's message comes first. A pick of a typed value then has an editor for the
    /// parameter of the tool's command, or else of the tool's own `values`, and an apply button, a pick of a confirmation has a
    /// confirm button, a pick of a back step has an undo-last-point button, and a cancel button
    /// always ends the line. A pointer pick shows only the message. The buttons queue their input.
    pub(crate) fn show_prompt(
        &mut self,
        ui: &mut egui::Ui,
        env: PanelEnv<'_>,
        effects: &mut Vec<PanelEffect>,
    ) -> bool {
        let session = env.session;
        let registry = session.registry();
        let Some(def) = session.active_tool().and_then(|tool| registry.tool(tool)) else {
            return false;
        };
        let Some(prompt) = session.tool_prompt() else {
            return false;
        };
        ui.label(env.strings.message(registry, &prompt.message, env.units));
        for pick in &prompt.accepts {
            match pick {
                PickKind::Value { name } => self.show_value(ui, env, def, name, effects),
                PickKind::Confirm => {
                    if ui.button(env.strings.text(Text::ToolConfirm)).clicked() {
                        effects.push(PanelEffect::ToolInput(ToolInput::Confirm));
                    }
                }
                PickKind::Back => {
                    if ui.button(env.strings.text(Text::PromptBack)).clicked() {
                        effects.push(PanelEffect::ToolInput(ToolInput::Back));
                    }
                }
                PickKind::Point | PickKind::Object { .. } | PickKind::Pointer { .. } => {}
            }
        }
        if ui.button(env.strings.text(Text::ToolCancel)).clicked() {
            effects.push(PanelEffect::CancelTool);
        }
        true
    }

    /// Draws the editor of the parameter `name` of `tool`'s command, or else of `tool`'s values,
    /// and the button that gives its value to the tool. The button is greyed out while the value
    /// is not set and the editor does not have focus.
    fn show_value(
        &mut self,
        ui: &mut egui::Ui,
        env: PanelEnv<'_>,
        tool: &ToolDef,
        name: &ParamName,
        effects: &mut Vec<PanelEffect>,
    ) {
        let command = env.session.registry().command(&tool.command);
        let (param, owner, schema) = match command.and_then(|c| c.params.get(name).map(|p| (p, c)))
        {
            Some((param, command)) => (param, SchemaOwner::Command(&command.id), &command.params),
            None => match tool.values.get(name) {
                Some(param) => (param, SchemaOwner::Tool(&tool.id), &tool.values),
                None => return,
            },
        };
        let editor = EditorEnv {
            strings: env.strings,
            units: env.units,
            owner,
            enabled: true,
        };
        let value = self
            .pending
            .entry(name.clone())
            .or_insert_with(|| field_of(param.default.as_ref()));
        if let Some(group) = schema.group_of(name) {
            property_heading(ui, &env.strings.property_label(group));
        }
        let label_text = env.strings.param_label(editor.owner, param);
        let label = ui.label(&label_text);
        let (change, response) = show_field(ui, param, value, &editor);
        attach_label(&response, &label, &label_text, param);
        if let Some(change) = change {
            *value = FieldValue::Single(edited(value, &param.ty, &change.edit));
        }
        let apply = egui::Button::new(env.strings.text(Text::ToolApply));
        let set = match value {
            FieldValue::Single(set) => Some(set.clone()),
            _ => None,
        };
        // The button stays live while the field has the keyboard focus: a click on it takes the
        // focus away, which commits the typed text, and a disabled button cannot take that click.
        let live = set.is_some() || response.has_focus();
        if ui.add_enabled(live, apply).clicked()
            && let Some(value) = set
        {
            effects.push(PanelEffect::ToolInput(ToolInput::Value {
                name: name.clone(),
                value,
            }));
        }
    }
}
