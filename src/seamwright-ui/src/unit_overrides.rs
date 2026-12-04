// SPDX-License-Identifier: GPL-3.0-only
//! Unit overrides: the length unit a user picked for one property of one panel, prompt or tool,
//! kept with the layout.
//!
//! A property that holds a length shows it in the Units preference until the user picks a unit
//! from the list in its heading. The pick is stored under the scope that shows the property (a
//! panel id, a command prompt or a tool) and the property's id.

use std::collections::BTreeMap;

use seamwright_cmd::{CommandId, ToolId};
use seamwright_doc::{ParamDef, Unit};
use serde_json::{Map, Value as Json};

use crate::{DisplayUnits, LengthUnit};

#[cfg(test)]
mod tests;

/// The length unit picked for each property, by the scope that shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct UnitOverrides {
    /// The picked unit of each property id text, by scope text.
    picked: BTreeMap<String, BTreeMap<String, LengthUnit>>,
}

impl UnitOverrides {
    /// The unit picked for `property` in `scope`, if the user picked one.
    pub(crate) fn get(&self, scope: &str, property: &str) -> Option<LengthUnit> {
        self.picked.get(scope)?.get(property).copied()
    }

    /// Stores `unit` for `property` in `scope`. `None` removes the override.
    pub(crate) fn set(&mut self, scope: &str, property: &str, unit: Option<LengthUnit>) {
        match unit {
            Some(unit) => {
                let properties = self.picked.entry(scope.to_owned()).or_default();
                properties.insert(property.to_owned(), unit);
            }
            None => {
                if let Some(properties) = self.picked.get_mut(scope) {
                    properties.remove(property);
                    if properties.is_empty() {
                        self.picked.remove(scope);
                    }
                }
            }
        }
    }

    /// The units `property` of `scope` is shown in: `preference`, with the length unit of the
    /// override when there is one. The angle unit is always the preference's.
    pub(crate) fn units(
        &self,
        scope: &str,
        property: &str,
        preference: &DisplayUnits,
    ) -> DisplayUnits {
        DisplayUnits {
            length: self.get(scope, property).unwrap_or(preference.length),
            angle: preference.angle,
        }
    }

    /// The overrides as JSON: `{"<scope>": {"<property>": "<unit id>"}}`.
    pub(crate) fn to_json(&self) -> Json {
        let scopes = self.picked.iter().map(|(scope, properties)| {
            let properties = properties
                .iter()
                .map(|(property, unit)| (property.clone(), Json::from(unit.id())))
                .collect::<Map<String, Json>>();
            (scope.clone(), Json::Object(properties))
        });
        Json::Object(scopes.collect())
    }

    /// The overrides `json` holds, or what is wrong with it: it is not an object of objects of
    /// unit ids.
    pub(crate) fn from_json(json: &Json) -> Result<UnitOverrides, String> {
        let scopes = json
            .as_object()
            .ok_or("the unit overrides are not an object")?;
        let mut overrides = UnitOverrides::default();
        for (scope, properties) in scopes {
            let properties = properties
                .as_object()
                .ok_or_else(|| format!("the unit overrides of `{scope}` are not an object"))?;
            for (property, unit) in properties {
                let unit = unit
                    .as_str()
                    .and_then(LengthUnit::from_id)
                    .ok_or_else(|| format!("`{scope}` `{property}` names no length unit"))?;
                overrides.set(scope, property, Some(unit));
            }
        }
        Ok(overrides)
    }
}

/// The scope of the prompt of `command`: `prompt.<command id>`.
pub(crate) fn prompt_scope(command: &CommandId) -> String {
    format!("prompt.{command}")
}

/// The scope of the options and prompt values of `tool`: `tool.<tool id>`.
pub(crate) fn tool_scope(tool: &ToolId) -> String {
    format!("tool.{tool}")
}

/// Whether the parameter `def` holds a length: a number, point, 3D point or list of them whose
/// unit is millimetres.
pub(crate) fn holds_length(def: &ParamDef) -> bool {
    def.unit() == Unit::Millimetre
}
