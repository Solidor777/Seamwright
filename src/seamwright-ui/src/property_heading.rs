// SPDX-License-Identifier: GPL-3.0-only
//! Property headings: the heading row of one property, with the list that picks the property's
//! length unit, and the split of a form's fields by property.

use seamwright_doc::{ParamDef, ParamGroup, ParamSchema};

use crate::{LengthUnit, Strings, Text};

/// Draws the heading row of one property: a strong label named `label` and, when the property
/// holds a length (`lengths`), the list of its length unit at the end of the row.
///
/// The list follows the label in the layout of `ui`, so in a grid it sits in the next cell.
/// A caller whose layout runs top to bottom wraps the call in `Ui::horizontal`.
///
/// `choice` is the unit the user picked, or `None` for the Units preference, whose length unit is
/// `preference`. Returns the new choice when the user picks a different entry: `Some(None)` for the
/// default entry.
pub(crate) fn property_heading(
    ui: &mut egui::Ui,
    label: &str,
    lengths: bool,
    choice: Option<LengthUnit>,
    preference: LengthUnit,
    strings: &Strings,
) -> Option<Option<LengthUnit>> {
    if !lengths {
        ui.strong(label);
        return None;
    }
    ui.strong(label);
    unit_list(ui, label, choice, preference, strings)
}

/// The list of the default entry and the length units, named after the property `label`.
///
/// The list shows the unit in use: `choice`, or `preference` when there is none. The default entry
/// names `preference`.
pub(crate) fn unit_list(
    ui: &mut egui::Ui,
    label: &str,
    choice: Option<LengthUnit>,
    preference: LengthUnit,
    strings: &Strings,
) -> Option<Option<LengthUnit>> {
    let default = strings.format(Text::UnitDefault, &[("unit", preference.id())]);
    let name = strings.format(Text::PropertyUnits, &[("property", label)]);
    let mut picked = None;
    let combo = egui::ComboBox::from_id_salt(("property_units", label))
        .selected_text(choice.unwrap_or(preference).id())
        .show_ui(ui, |ui| {
            if ui.selectable_label(choice.is_none(), &default).clicked() {
                picked = Some(None);
            }
            for unit in LengthUnit::ALL {
                let selected = choice == Some(unit);
                if ui.selectable_label(selected, unit.id()).clicked() {
                    picked = Some(Some(unit));
                }
            }
        });
    // A scroll area does not follow the keyboard focus by itself.
    if combo.response.gained_focus() {
        combo.response.scroll_to_me(None);
    }
    combo.response.accessible_name(name);
    picked.filter(|new| *new != choice)
}

/// The parameters `shown` split by their group in `schema`.
///
/// Groups come in schema order and each holds its shown parameters in the group's display order.
/// A group with no shown parameter is left out.
pub(crate) fn rows_by_property<'a>(
    schema: &'a ParamSchema,
    shown: &[&'a ParamDef],
) -> Vec<(&'a ParamGroup, Vec<&'a ParamDef>)> {
    schema
        .groups()
        .iter()
        .filter_map(|group| {
            let rows: Vec<&'a ParamDef> = group
                .params
                .iter()
                .filter_map(|name| shown.iter().copied().find(|def| &def.name == name))
                .collect();
            (!rows.is_empty()).then_some((group, rows))
        })
        .collect()
}
