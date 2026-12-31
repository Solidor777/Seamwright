// SPDX-License-Identifier: GPL-3.0-only
//! The property panel: the parameters of the selected objects, one row each, drawn from the
//! kind's parameter schema.
//!
//! Every edit is queued as a run of `seamwright.set_param`, so it is one undo step, and the
//! steps of a drag share a gesture and are one step together.

use seamwright_cmd::CommandId;
use seamwright_cmd::builtin::CMD_SET_PARAM;
use seamwright_doc::{
    Document, GestureId, Object, ObjectId, ParamDef, ParamName, ParamSchema, ParamType, Unit, Value,
};

use crate::editors::{
    EditorEnv, FieldValue, ParamEdit, Suffix, common_params, is_editable, names_its_axes,
    set_param_args, show_field_with, take_cancelled_gestures,
};
use crate::panel_context::{follow_focus, scrolled_rows};
use crate::property_heading::{property_heading, rows_by_property, unit_list};
use crate::unit_overrides::holds_length;
use crate::{LengthUnit, PanelContext, PanelView, SchemaOwner, Text, labels};

#[cfg(test)]
mod tests;

/// The view of the property panel: the parameters of the active document's selection.
pub(crate) struct PropertiesView;

impl PanelView for PropertiesView {
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
        let selected = cx
            .session()
            .active_document()
            .map(|open| open.selection().ids().to_vec())
            .unwrap_or_default();
        scrolled_rows(ui, |ui| object_fields(ui, cx, &selected));
    }
}

/// One edit the user asked for this frame.
struct PendingEdit {
    /// The parameter to change.
    param: ParamName,
    /// The new value.
    edit: ParamEdit,
    /// The drag the edit belongs to.
    gesture: Option<GestureId>,
}

/// Whether the parameter `def` of `schema` applies to every object of `objects`: it has no
/// applicability rule, or each object's reference parameter named by the rule refers to an object of
/// one of the rule's kinds. An empty reference does not satisfy a rule.
fn applies_to_all(
    schema: Option<&ParamSchema>,
    document: Option<&Document>,
    objects: &[&Object],
    def: &ParamDef,
) -> bool {
    let Some((reference, kinds)) = schema.and_then(|schema| schema.applies_to(&def.name)) else {
        return true;
    };
    objects.iter().all(|object| {
        let Some(Value::Ref(Some(target))) = object.value(reference) else {
            return false;
        };
        document
            .and_then(|document| document.object(*target))
            .is_some_and(|target| kinds.contains(target.kind()))
    })
}

/// Draws the heading and the parameter rows of the objects `ids` of the active document, and
/// queues the edits the user makes.
///
/// Ids that name no object are skipped. With no object left it says so. The rows are the
/// parameters that every object's kind has under the same name and type and that the user can
/// edit, each property of the first object's kind under a heading of its own. A property whose
/// one row is a checkbox has no heading, and a first property named like the kind has none
/// either: its unit list sits on the kind's title.
///
/// With one object whose kind has [`crate::KindDetails`], its lines of text and its command
/// buttons stand above the rows.
///
/// The fields of points and rotations show bare numbers; the unit is in the property's unit list
/// and in a rotation's row label.
pub(crate) fn object_fields(ui: &mut egui::Ui, cx: &mut PanelContext<'_>, ids: &[ObjectId]) {
    let mut focus_wanted = cx.take_focus_request();
    let set_param = CommandId::parse(CMD_SET_PARAM).expect("the built-in command id is valid");
    let enabled = cx.session().is_enabled(&set_param);
    let (pending, existing, picks, pressed) = {
        let session = cx.session();
        let strings = cx.strings();
        let document = session
            .active_document()
            .map(|open| open.editor().document());
        let objects: Vec<&Object> = ids
            .iter()
            .filter_map(|id| document.and_then(|document| document.object(*id)))
            .collect();
        let existing: Vec<ObjectId> = objects.iter().map(|object| object.id()).collect();
        let mut pending = Vec::new();
        let mut picks: Vec<(String, Option<LengthUnit>)> = Vec::new();
        let Some(first) = objects.first() else {
            ui.label(strings.text(Text::PropertiesNothingSelected));
            return;
        };
        let catalog = session.registry().catalog();
        let title = if objects.len() == 1 {
            match catalog.kind(first.kind()) {
                Some(schema) => strings.kind_label(schema),
                None => first.kind().to_string(),
            }
        } else {
            let count = objects.len().to_string();
            strings.format(Text::PropertiesObjects, &[("count", &count)])
        };
        let owner = SchemaOwner::Kind(first.kind());
        let env = EditorEnv {
            strings,
            units: cx.units(),
            owner,
            enabled,
        };
        let shown: Vec<&ParamDef> = common_params(&objects, catalog)
            .into_iter()
            .filter(|def| is_editable(&def.ty))
            .collect();
        let params = catalog.kind(first.kind()).map(|schema| &schema.params);
        let properties = params
            .map(|params| rows_by_property(params, &shown))
            .unwrap_or_default();
        let preference = cx.units().length;
        let merged = objects.len() == 1
            && properties
                .first()
                .is_some_and(|(group, _)| strings.property_label(group) == title);
        ui.horizontal(|ui| {
            ui.heading(&title);
            if let (true, Some((group, defs))) = (merged, properties.first())
                && defs.iter().any(|def| holds_length(def))
            {
                let property = group.id.to_string();
                let choice = cx.unit_override(&property);
                let pick = unit_list(ui, &title, choice, preference, strings);
                picks.extend(pick.map(|unit| (property, unit)));
            }
        });
        let mut pressed = Vec::new();
        if let ([object], Some(document)) = (&objects[..], document)
            && let Some(details) = cx.kind_details(object.kind())
        {
            let registry = session.registry();
            for line in (details.lines)(document, object.id()) {
                ui.label(strings.message(registry, &line, cx.units()));
            }
            for command in &details.commands {
                let Some(def) = registry.command(command) else {
                    continue;
                };
                let button = egui::Button::new(strings.button_label(def));
                let response = ui.add_enabled(session.is_enabled(command), button);
                let reason = session
                    .disabled_reason(command)
                    .map(|message| strings.message(registry, &message, cx.units()));
                let tip = reason
                    .as_deref()
                    .unwrap_or_else(|| strings.command_tip(def));
                let response = labels::tipped(response, tip);
                follow_focus(&response);
                if response.clicked() {
                    pressed.push(command.clone());
                }
            }
        }
        egui::Grid::new(("object_fields", first.id()))
            .num_columns(2)
            .show(ui, |ui| {
                for (index, (group, defs)) in properties.into_iter().enumerate() {
                    let property = group.id.to_string();
                    let lengths = defs.iter().any(|def| holds_length(def));
                    let lone_checkbox = matches!(defs[..], [def] if def.ty == ParamType::Bool);
                    if !(merged && index == 0) && !lone_checkbox {
                        let choice = cx.unit_override(&property);
                        let heading = property_heading(
                            ui,
                            &strings.property_label(group),
                            lengths,
                            choice,
                            preference,
                            strings,
                        );
                        picks.extend(heading.map(|unit| (property.clone(), unit)));
                        ui.end_row();
                    }
                    let units = cx.property_units(&property);
                    let env = EditorEnv {
                        units: &units,
                        ..env
                    };
                    for def in defs {
                        let applies = applies_to_all(params, document, &objects, def);
                        let env = EditorEnv {
                            enabled: enabled && applies,
                            ..env
                        };
                        let values: Vec<&Value> = objects
                            .iter()
                            .filter_map(|object| object.value(&def.name))
                            .collect();
                        let value = FieldValue::from_values(&values);
                        let name = strings.param_label(owner, def);
                        let shown_name = match def.ty {
                            ParamType::Rotation => strings.format(
                                Text::FieldRowUnit,
                                &[("name", &name), ("unit", env.units.suffix(Unit::Radian))],
                            ),
                            _ => name.clone(),
                        };
                        let label =
                            labels::tipped(ui.label(&shown_name), strings.param_tip(owner, def));
                        let (change, response) =
                            show_field_with(ui, def, &value, &env, Suffix::Hidden);
                        // A point's, 3D point's or rotation's fields are named by their axis, which
                        // the row label cannot replace.
                        if !names_its_axes(&def.ty) {
                            response
                                .clone()
                                .labelled_by(label.id)
                                .accessible_name(&name);
                        }
                        follow_focus(&response);
                        if focus_wanted && env.enabled {
                            response.request_focus();
                            focus_wanted = false;
                        }
                        // A popup id of its own: a combo box opens its popup under the id that
                        // `Response::context_menu` would also use.
                        let menu_id = response.id.with("reset_to_default");
                        egui::Popup::context_menu(&response).id(menu_id).show(|ui| {
                            let reset =
                                egui::Button::new(strings.text(Text::PropertiesResetToDefault));
                            let default = def.default.as_ref();
                            if ui
                                .add_enabled(applies && default.is_some(), reset)
                                .clicked()
                                && let Some(default) = default
                            {
                                pending.push(PendingEdit {
                                    param: def.name.clone(),
                                    edit: ParamEdit::Set(default.clone()),
                                    gesture: None,
                                });
                                ui.close();
                            }
                        });
                        if let Some(change) = change {
                            pending.push(PendingEdit {
                                param: def.name.clone(),
                                edit: change.edit,
                                gesture: change.gesture,
                            });
                        }
                        ui.end_row();
                    }
                }
            });
        (pending, existing, picks, pressed)
    };
    for command in pressed {
        cx.invoke(command);
    }
    for (property, unit) in picks {
        cx.set_unit_override(&property, unit);
    }
    for edit in pending {
        let args = set_param_args(&existing, &edit.param, &edit.edit);
        cx.run_command(set_param.clone(), args, edit.gesture);
    }
    for gesture in take_cancelled_gestures(ui.ctx()) {
        cx.cancel_gesture(gesture);
    }
}
