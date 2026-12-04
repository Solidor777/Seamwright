// SPDX-License-Identifier: GPL-3.0-only
//! Property headings: the heading row of one property and the split of a form's fields by
//! property.

use seamwright_doc::{ParamDef, ParamGroup, ParamSchema};

/// Draws the heading row of one property, a plain strong label named `label`.
pub(crate) fn property_heading(ui: &mut egui::Ui, label: &str) {
    ui.strong(label);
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
