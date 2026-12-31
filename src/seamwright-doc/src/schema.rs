// SPDX-License-Identifier: GPL-3.0-only
//! Parameter definitions and the schemas built from them.
//!
//! A schema states which parameters an object kind or a command takes, the type and unit of each,
//! and its limits. Every value entering a document is checked against one, so a document never
//! holds a value its kind does not define.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use crate::{KindId, Message, Namespace, ParamName, QualifiedName, Unit, Value};

#[cfg(test)]
mod tests;

/// Parameter values by name, sorted by name.
pub type ParamValues = BTreeMap<ParamName, Value>;

/// One option of a choice parameter.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{ChoiceOption, ParamType};
///
/// let solid = ChoiceOption { id: "solid".into(), label: "Solid".into(), tip: String::new() };
/// let style = ParamType::Choice { options: vec![solid] };
/// assert!(matches!(style, ParamType::Choice { .. }));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceOption {
    /// The option's id, stored in the document. It follows the parameter-name rules.
    pub id: String,
    /// The option's English text.
    pub label: String,
    /// What the option does, in English, for its tooltip; empty for none.
    pub tip: String,
}

/// The type of a parameter and its limits.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{ParamType, Unit};
///
/// let seam_allowance = ParamType::Number { unit: Unit::Millimetre, min: 0.0, max: 100.0 };
/// assert_ne!(seam_allowance, ParamType::Bool);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum ParamType {
    /// True or false.
    Bool,
    /// A whole number from `min` to `max`, both included.
    Int {
        /// The smallest allowed value.
        min: i64,
        /// The largest allowed value.
        max: i64,
    },
    /// A real number in `unit` from `min` to `max`, both included.
    Number {
        /// The unit a value must carry.
        unit: Unit,
        /// The smallest allowed value, in `unit`.
        min: f64,
        /// The largest allowed value, in `unit`.
        max: f64,
    },
    /// Text of at most `max_chars` characters.
    Text {
        /// Whether the text may span lines.
        multiline: bool,
        /// The longest allowed text, in characters.
        max_chars: usize,
    },
    /// One of a fixed list of options.
    Choice {
        /// The options, in display order.
        options: Vec<ChoiceOption>,
    },
    /// A position in millimetres.
    Point,
    /// A position in 3D space in millimetres.
    Point3,
    /// A 3D rotation as angles in radians about world X, then Y, then Z.
    Rotation,
    /// A reference to an object.
    Ref {
        /// The kinds the target may have. Empty means any kind.
        kinds: Vec<KindId>,
        /// Whether the reference may be empty.
        optional: bool,
    },
    /// An ordered list of references to objects.
    RefList {
        /// The kinds each target may have. Empty means any kind.
        kinds: Vec<KindId>,
    },
    /// A file path.
    FilePath {
        /// Whether the path names a file to write.
        save: bool,
        /// The file extensions offered, without the dot. Empty means any file.
        extensions: Vec<String>,
    },
    /// Embedded bytes.
    Blob,
    /// An ordered list of items of one type, with a length limit.
    ///
    /// The item type is `Bool`, `Int`, `Number`, `Choice`, `Point`, `Point3` or `Rotation`: no
    /// references, so a list never names another object.
    List {
        /// The type of every item.
        item: Box<ParamType>,
        /// The fewest items allowed.
        min_len: usize,
        /// The most items allowed.
        max_len: usize,
    },
    /// Any value. The command that declares it checks the value against the target object's
    /// schema.
    Any,
}

impl ParamType {
    /// The `Value::type_name` token of the one variant this type accepts, or `None` for the type
    /// that accepts every variant.
    ///
    /// ```
    /// use seamwright_doc::ParamType;
    ///
    /// assert_eq!(ParamType::Bool.value_type_name(), Some("bool"));
    /// assert_eq!(ParamType::Any.value_type_name(), None);
    /// ```
    pub fn value_type_name(&self) -> Option<&'static str> {
        Some(match self {
            ParamType::Bool => "bool",
            ParamType::Int { .. } => "int",
            ParamType::Number { .. } => "number",
            ParamType::Text { .. } => "text",
            ParamType::Choice { .. } => "choice",
            ParamType::Point => "point",
            ParamType::Point3 => "point3",
            ParamType::Rotation => "rotation",
            ParamType::Ref { .. } => "ref",
            ParamType::RefList { .. } => "ref_list",
            ParamType::FilePath { .. } => "path",
            ParamType::Blob => "blob",
            ParamType::List { .. } => "list",
            ParamType::Any => return None,
        })
    }

    /// The reason token for a definition no value could satisfy or that is malformed, if any.
    fn definition_fault(&self) -> Option<&'static str> {
        match self {
            ParamType::Int { min, max } if min > max => Some("inverted_range"),
            ParamType::Number { min, max, .. } if min > max => Some("inverted_range"),
            ParamType::Number { min, max, .. } if !(min.is_finite() && max.is_finite()) => {
                Some("non_finite_bound")
            }
            ParamType::Choice { options } if options.is_empty() => Some("empty_choice_list"),
            ParamType::Choice { options }
                if options.iter().any(|o| ParamName::new(&o.id).is_err()) =>
            {
                Some("invalid_choice_id")
            }
            ParamType::Choice { options } => {
                let mut seen = BTreeSet::new();
                options
                    .iter()
                    .any(|o| !seen.insert(o.id.as_str()))
                    .then_some("duplicate_choice_id")
            }
            ParamType::Text { max_chars: 0, .. } => Some("zero_text_limit"),
            ParamType::List { item, .. }
                if !matches!(
                    **item,
                    ParamType::Bool
                        | ParamType::Int { .. }
                        | ParamType::Number { .. }
                        | ParamType::Choice { .. }
                        | ParamType::Point
                        | ParamType::Point3
                        | ParamType::Rotation
                ) =>
            {
                Some("invalid_list_item")
            }
            ParamType::List {
                min_len, max_len, ..
            } if min_len > max_len => Some("inverted_range"),
            ParamType::List { item, .. } => item.definition_fault(),
            _ => None,
        }
    }
}

/// Why a value or a definition does not fit a schema.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{ParamName, ParamSchema, ParamValues, SchemaError, Value};
///
/// let depth = ParamName::new("depth").unwrap();
/// let given = ParamValues::from([(depth.clone(), Value::mm(1.0))]);
/// assert_eq!(ParamSchema::empty().resolve(&given), Err(SchemaError::UnknownParam { name: depth }));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SchemaError {
    /// A value was given for a name the schema does not define.
    #[error("parameter `{name}` is not defined")]
    UnknownParam {
        /// The name given.
        name: ParamName,
    },
    /// A parameter with no default was not given.
    #[error("parameter `{name}` is required")]
    MissingParam {
        /// The parameter left out.
        name: ParamName,
    },
    /// Two definitions share a name.
    #[error("parameter `{name}` is defined twice")]
    DuplicateParam {
        /// The repeated name.
        name: ParamName,
    },
    /// The value is of another type.
    #[error("parameter `{name}` takes a {expected} value, not a {found} value")]
    TypeMismatch {
        /// The parameter checked.
        name: ParamName,
        /// The `Value::type_name` token the parameter takes.
        expected: &'static str,
        /// The `Value::type_name` token of the value given.
        found: &'static str,
    },
    /// The number carries another unit.
    #[error("parameter `{name}` takes a number in {expected:?}, not {found:?}")]
    UnitMismatch {
        /// The parameter checked.
        name: ParamName,
        /// The unit the parameter takes.
        expected: Unit,
        /// The unit of the value given.
        found: Unit,
    },
    /// The number is NaN or infinite.
    #[error("parameter `{name}` was given a number that is not finite")]
    NotFinite {
        /// The parameter checked.
        name: ParamName,
    },
    /// The number is outside the parameter's range.
    #[error("parameter `{name}` was given {value}; the range is {min} to {max}")]
    OutOfRange {
        /// The parameter checked.
        name: ParamName,
        /// The value given, in the parameter's unit.
        value: f64,
        /// The smallest allowed value, in the parameter's unit.
        min: f64,
        /// The largest allowed value, in the parameter's unit.
        max: f64,
    },
    /// The whole number is outside the parameter's range.
    #[error("parameter `{name}` was given {value}; the range is {min} to {max}")]
    IntOutOfRange {
        /// The parameter checked.
        name: ParamName,
        /// The value given.
        value: i64,
        /// The smallest allowed value.
        min: i64,
        /// The largest allowed value.
        max: i64,
    },
    /// The text is longer than the parameter allows.
    #[error("parameter `{name}` was given {found_chars} characters; the limit is {max_chars}")]
    TextTooLong {
        /// The parameter checked.
        name: ParamName,
        /// The longest allowed text, in characters.
        max_chars: usize,
        /// The length of the text given, in characters.
        found_chars: usize,
    },
    /// The choice is not one of the parameter's options.
    #[error("parameter `{name}` has no option `{found}`")]
    UnknownChoice {
        /// The parameter checked.
        name: ParamName,
        /// The option id given.
        found: String,
    },
    /// An empty reference was given to a parameter that needs a target.
    #[error("parameter `{name}` needs a target object")]
    NullRef {
        /// The parameter checked.
        name: ParamName,
    },
    /// A list has fewer or more items than the parameter allows.
    #[error("parameter `{name}` was given {found} items; the length must be {min} to {max}")]
    ListLength {
        /// The parameter checked.
        name: ParamName,
        /// The fewest items allowed.
        min: usize,
        /// The most items allowed.
        max: usize,
        /// The number of items given.
        found: usize,
    },
    /// A definition is malformed.
    #[error("the definition of parameter `{name}` is invalid: {reason}")]
    InvalidDefinition {
        /// The parameter defined.
        name: ParamName,
        /// One of `inverted_range`, `non_finite_bound`, `empty_choice_list`, `invalid_choice_id`,
        /// `duplicate_choice_id`, `zero_text_limit`, `invalid_list_item`, `default_fails_check`,
        /// `invalid_ratio_link`, `invalid_applies_to`.
        reason: &'static str,
    },
    /// A grouping of the parameters is malformed.
    #[error("the parameter groups are invalid: {reason}")]
    InvalidGroups {
        /// One of `duplicate_group`, `empty_group`, `unknown_param`, `param_in_two_groups`,
        /// `ungrouped_param`.
        reason: &'static str,
    },
}

/// The id of the group that `ParamSchema::grouped_as_options` creates.
///
/// # Examples
///
/// ```
/// assert_eq!(seamwright_doc::OPTIONS_GROUP, "seamwright.options");
/// ```
pub const OPTIONS_GROUP: &str = "seamwright.options";

/// A named group of parameters that an interface shows as one property.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{ParamGroup, ParamName, QualifiedName};
///
/// let group = ParamGroup {
///     id: QualifiedName::parse("pattern.lock").unwrap(),
///     label: "Lock".into(),
///     params: vec![ParamName::new("locked").unwrap()],
/// };
/// assert_eq!(group.params.len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ParamGroup {
    /// The property id. One id may be shared by several kinds.
    pub id: QualifiedName,
    /// The English text; the string key is `property.<id>`.
    pub label: String,
    /// The parameters of the group, in display order.
    pub params: Vec<ParamName>,
}

/// The definition of one parameter.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{ParamDef, ParamName, ParamType, Value};
///
/// let closed = ParamDef {
///     name: ParamName::new("closed").unwrap(),
///     label: "Closed".into(),
///     tip: String::new(),
///     ty: ParamType::Bool,
///     default: Some(Value::Bool(false)),
/// };
/// assert_eq!(closed.check(&Value::Bool(true)), Ok(()));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ParamDef {
    /// The parameter's name, unique within its schema.
    pub name: ParamName,
    /// The parameter's English text.
    pub label: String,
    /// What the parameter is, in English, for its tooltip; empty for none.
    pub tip: String,
    /// The type of value the parameter takes, and its limits.
    pub ty: ParamType,
    /// The value used when none is given. `None` makes the parameter required.
    pub default: Option<Value>,
}

impl ParamDef {
    /// Checks `value` against this definition: its type, then its unit, then that a number is
    /// finite, then its range. A point, and a number or point given to the any-type, must be
    /// finite too. A list for a list type is checked for its length, then item by item against the
    /// item type; the any-type accepts a list without looking at its items.
    ///
    /// The kinds of a reference's target are not checked here: that needs the document.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamDef, ParamName, ParamType, SchemaError, Unit, Value};
    ///
    /// let width = ParamDef {
    ///     name: ParamName::new("width").unwrap(),
    ///     label: "Width".into(),
    ///     tip: String::new(),
    ///     ty: ParamType::Number { unit: Unit::Millimetre, min: 0.0, max: 1000.0 },
    ///     default: None,
    /// };
    /// assert_eq!(width.check(&Value::mm(12.5)), Ok(()));
    /// assert!(matches!(width.check(&Value::rad(1.0)), Err(SchemaError::UnitMismatch { .. })));
    /// ```
    pub fn check(&self, value: &Value) -> Result<(), SchemaError> {
        let name = || self.name.clone();
        match (&self.ty, value) {
            // The file format cannot hold a NaN or infinite number, and NaN never compares equal,
            // so an undo step could not match it.
            (ParamType::Any | ParamType::Point, Value::Point(point)) if !point.is_finite() => {
                Err(SchemaError::NotFinite { name: name() })
            }
            (ParamType::Any | ParamType::Point3, Value::Point3(vector))
            | (ParamType::Any | ParamType::Rotation, Value::Rotation(vector))
                if !vector.is_finite() =>
            {
                Err(SchemaError::NotFinite { name: name() })
            }
            (ParamType::Any, Value::Number { value, .. }) if !value.is_finite() => {
                Err(SchemaError::NotFinite { name: name() })
            }
            (
                ParamType::List {
                    item,
                    min_len,
                    max_len,
                },
                Value::List(items),
            ) => {
                if items.len() < *min_len || items.len() > *max_len {
                    return Err(SchemaError::ListLength {
                        name: name(),
                        min: *min_len,
                        max: *max_len,
                        found: items.len(),
                    });
                }
                let item_def = ParamDef {
                    name: name(),
                    label: String::new(),
                    tip: String::new(),
                    ty: (**item).clone(),
                    default: None,
                };
                items.iter().try_for_each(|value| item_def.check(value))
            }
            (ParamType::Any, _)
            | (ParamType::Bool, Value::Bool(_))
            | (ParamType::Point, Value::Point(_))
            | (ParamType::Point3, Value::Point3(_))
            | (ParamType::Rotation, Value::Rotation(_))
            | (ParamType::RefList { .. }, Value::RefList(_))
            | (ParamType::FilePath { .. }, Value::Path(_))
            | (ParamType::Blob, Value::Blob(_)) => Ok(()),
            (ParamType::Int { min, max }, Value::Int(v)) => {
                if v < min || v > max {
                    return Err(SchemaError::IntOutOfRange {
                        name: name(),
                        value: *v,
                        min: *min,
                        max: *max,
                    });
                }
                Ok(())
            }
            (ParamType::Number { unit, min, max }, Value::Number { value, unit: found }) => {
                if unit != found {
                    return Err(SchemaError::UnitMismatch {
                        name: name(),
                        expected: *unit,
                        found: *found,
                    });
                }
                if !value.is_finite() {
                    return Err(SchemaError::NotFinite { name: name() });
                }
                if value < min || value > max {
                    return Err(SchemaError::OutOfRange {
                        name: name(),
                        value: *value,
                        min: *min,
                        max: *max,
                    });
                }
                Ok(())
            }
            (ParamType::Text { max_chars, .. }, Value::Text(text)) => {
                let found_chars = text.chars().count();
                if found_chars > *max_chars {
                    return Err(SchemaError::TextTooLong {
                        name: name(),
                        max_chars: *max_chars,
                        found_chars,
                    });
                }
                Ok(())
            }
            (ParamType::Choice { options }, Value::Choice(id)) => {
                if !options.iter().any(|o| &o.id == id) {
                    return Err(SchemaError::UnknownChoice {
                        name: name(),
                        found: id.clone(),
                    });
                }
                Ok(())
            }
            (ParamType::Ref { optional, .. }, Value::Ref(target)) => {
                if target.is_none() && !optional {
                    return Err(SchemaError::NullRef { name: name() });
                }
                Ok(())
            }
            (ty, value) => match ty.value_type_name() {
                Some(expected) => Err(SchemaError::TypeMismatch {
                    name: name(),
                    expected,
                    found: value.type_name(),
                }),
                None => Ok(()),
            },
        }
    }

    /// The unit of the parameter's value: the number's unit, millimetres for a point, radians for
    /// a rotation, the item
    /// type's unit for a list, and dimensionless for every other type.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamDef, ParamName, ParamType, Unit};
    ///
    /// let at = ParamDef {
    ///     name: ParamName::new("at").unwrap(),
    ///     label: "Position".into(),
    ///     tip: String::new(),
    ///     ty: ParamType::Point,
    ///     default: None,
    /// };
    /// assert_eq!(at.unit(), Unit::Millimetre);
    /// ```
    pub fn unit(&self) -> Unit {
        match &self.ty {
            ParamType::Number { unit, .. } => *unit,
            ParamType::Point | ParamType::Point3 => Unit::Millimetre,
            ParamType::Rotation => Unit::Radian,
            ParamType::List { item, .. } => ParamDef {
                name: self.name.clone(),
                label: String::new(),
                tip: String::new(),
                ty: (**item).clone(),
                default: None,
            }
            .unit(),
            _ => Unit::Dimensionless,
        }
    }
}

/// The parameters of an object kind or a command, in declaration order.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{ParamSchema, ParamValues};
///
/// assert_eq!(ParamSchema::empty().resolve(&ParamValues::new()), Ok(ParamValues::new()));
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParamSchema {
    /// The definitions, with unique names.
    defs: Vec<ParamDef>,
    /// The proportional pairs of parameter names, in declaration order.
    ratio_links: Vec<(ParamName, ParamName)>,
    /// The applicability rules: the parameter, the reference parameter it depends on and the
    /// kinds that reference must refer to.
    applies_to: Vec<(ParamName, ParamName, Vec<KindId>)>,
    /// The parameter groups, in display order; empty until grouped.
    groups: Vec<ParamGroup>,
}

impl ParamSchema {
    /// Builds a schema, refusing duplicate names and malformed definitions.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamDef, ParamName, ParamSchema, ParamType, SchemaError};
    ///
    /// let flag = ParamDef {
    ///     name: ParamName::new("flag").unwrap(),
    ///     label: "Flag".into(),
    ///     tip: String::new(),
    ///     ty: ParamType::Bool,
    ///     default: None,
    /// };
    /// assert!(ParamSchema::new(vec![flag.clone()]).is_ok());
    /// assert_eq!(
    ///     ParamSchema::new(vec![flag.clone(), flag.clone()]),
    ///     Err(SchemaError::DuplicateParam { name: flag.name })
    /// );
    /// ```
    pub fn new(defs: Vec<ParamDef>) -> Result<ParamSchema, SchemaError> {
        let mut names = BTreeSet::new();
        for def in &defs {
            if !names.insert(&def.name) {
                return Err(SchemaError::DuplicateParam {
                    name: def.name.clone(),
                });
            }
            let fault = def.ty.definition_fault().or_else(|| {
                let default = def.default.as_ref()?;
                def.check(default).is_err().then_some("default_fails_check")
            });
            if let Some(reason) = fault {
                return Err(SchemaError::InvalidDefinition {
                    name: def.name.clone(),
                    reason,
                });
            }
        }
        Ok(ParamSchema {
            defs,
            ratio_links: Vec::new(),
            applies_to: Vec::new(),
            groups: Vec::new(),
        })
    }

    /// Marks the parameters `a` and `b` as a proportional pair.
    ///
    /// Both must be defined here as number parameters of the same unit; otherwise the error is
    /// `SchemaError::InvalidDefinition` for the first name that is not suitable (`a` when both
    /// are) with the reason `invalid_ratio_link`. The link changes no check and no run: a command
    /// still receives each value as given. An interface may use it to keep two fields in
    /// proportion while a person edits them.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamDef, ParamName, ParamSchema, ParamType, Unit};
    ///
    /// let side = |name: &str| ParamDef {
    ///     name: ParamName::new(name).unwrap(),
    ///     label: name.into(),
    ///     tip: String::new(),
    ///     ty: ParamType::Number { unit: Unit::Millimetre, min: 0.0, max: 1000.0 },
    ///     default: None,
    /// };
    /// let (width, height) = (ParamName::new("width").unwrap(), ParamName::new("height").unwrap());
    /// let schema = ParamSchema::new(vec![side("width"), side("height")])
    ///     .unwrap()
    ///     .with_ratio_link(width.clone(), height.clone())
    ///     .unwrap();
    /// assert_eq!(schema.ratio_links(), &[(width, height)]);
    /// ```
    pub fn with_ratio_link(
        mut self,
        a: ParamName,
        b: ParamName,
    ) -> Result<ParamSchema, SchemaError> {
        let number_unit = |name: &ParamName| match self.get(name).map(|def| &def.ty) {
            Some(ParamType::Number { unit, .. }) => Some(*unit),
            _ => None,
        };
        let (unit_a, unit_b) = (number_unit(&a), number_unit(&b));
        let invalid = |name: ParamName| SchemaError::InvalidDefinition {
            name,
            reason: "invalid_ratio_link",
        };
        match (unit_a, unit_b) {
            (None, _) => Err(invalid(a)),
            (_, None) => Err(invalid(b)),
            (Some(x), Some(y)) if x != y || a == b => Err(invalid(a)),
            _ => {
                self.ratio_links.push((a, b));
                Ok(self)
            }
        }
    }

    /// The proportional pairs set by `with_ratio_link`, in the order they were added.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(seamwright_doc::ParamSchema::empty().ratio_links().is_empty());
    /// ```
    pub fn ratio_links(&self) -> &[(ParamName, ParamName)] {
        &self.ratio_links
    }

    /// Says that `param` applies only while the reference parameter `reference` refers to an
    /// object of one of `kinds`.
    ///
    /// `reference` must be a reference parameter defined here and differ from `param`, and
    /// `param` must be defined here; otherwise the error is `SchemaError::InvalidDefinition`
    /// for the first name that is not suitable (`param` when both are) with the reason
    /// `invalid_applies_to`. A second rule for the same `param` replaces the first. The rule
    /// changes no check and no run: the value stays stored and a command still receives it. An
    /// interface may show a parameter that does not apply as unavailable.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{KindId, ParamDef, ParamName, ParamSchema, ParamType};
    ///
    /// let name = |text: &str| ParamName::new(text).unwrap();
    /// let sphere = KindId::parse("scene.sphere").unwrap();
    /// let schema = ParamSchema::new(vec![
    ///     ParamDef {
    ///         name: name("to"),
    ///         label: "To".into(),
    ///         tip: String::new(),
    ///         ty: ParamType::Ref { kinds: vec![], optional: true },
    ///         default: None,
    ///     },
    ///     ParamDef { name: name("flag"), label: "Flag".into(), tip: String::new(), ty: ParamType::Bool, default: None },
    /// ])
    /// .unwrap()
    /// .with_applies_to(name("flag"), name("to"), vec![sphere.clone()])
    /// .unwrap();
    /// assert_eq!(schema.applies_to(&name("flag")), Some((&name("to"), &[sphere][..])));
    /// ```
    pub fn with_applies_to(
        mut self,
        param: ParamName,
        reference: ParamName,
        kinds: Vec<KindId>,
    ) -> Result<ParamSchema, SchemaError> {
        let invalid = |name: ParamName| SchemaError::InvalidDefinition {
            name,
            reason: "invalid_applies_to",
        };
        if self.get(&param).is_none() || param == reference {
            return Err(invalid(param));
        }
        if !matches!(
            self.get(&reference).map(|def| &def.ty),
            Some(ParamType::Ref { .. })
        ) {
            return Err(invalid(reference));
        }
        self.applies_to
            .retain(|(existing, _, _)| existing != &param);
        self.applies_to.push((param, reference, kinds));
        Ok(self)
    }

    /// The rule set by `with_applies_to` for `param`: the reference parameter it depends on and
    /// the kinds that reference must refer to. `None` when the parameter always applies.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamName, ParamSchema};
    ///
    /// assert!(ParamSchema::empty().applies_to(&ParamName::new("flag").unwrap()).is_none());
    /// ```
    pub fn applies_to(&self, param: &ParamName) -> Option<(&ParamName, &[KindId])> {
        self.applies_to
            .iter()
            .find(|(name, _, _)| name == param)
            .map(|(_, reference, kinds)| (reference, kinds.as_slice()))
    }

    /// Groups the parameters into properties.
    ///
    /// Every parameter must be in exactly one group, every named parameter must exist, no group
    /// may be empty and no two groups may share an id; otherwise the error is
    /// `SchemaError::InvalidGroups` with the reason `duplicate_group`, `empty_group`,
    /// `unknown_param`, `param_in_two_groups` or `ungrouped_param`. Groups and ratio links do not
    /// affect each other.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamDef, ParamGroup, ParamName, ParamSchema, ParamType, QualifiedName};
    ///
    /// let flag = ParamName::new("flag").unwrap();
    /// let schema = ParamSchema::new(vec![ParamDef {
    ///     name: flag.clone(),
    ///     label: "Flag".into(),
    ///     tip: String::new(),
    ///     ty: ParamType::Bool,
    ///     default: None,
    /// }])
    /// .unwrap();
    /// let group = ParamGroup {
    ///     id: QualifiedName::parse("demo.flags").unwrap(),
    ///     label: "Flags".into(),
    ///     params: vec![flag.clone()],
    /// };
    /// let grouped = schema.with_groups(vec![group.clone()]).unwrap();
    /// assert_eq!(grouped.group_of(&flag), Some(&group));
    /// ```
    pub fn with_groups(mut self, groups: Vec<ParamGroup>) -> Result<ParamSchema, SchemaError> {
        let invalid = |reason| SchemaError::InvalidGroups { reason };
        let mut seen: BTreeSet<&ParamName> = BTreeSet::new();
        for (index, group) in groups.iter().enumerate() {
            if groups[..index].iter().any(|earlier| earlier.id == group.id) {
                return Err(invalid("duplicate_group"));
            }
            if group.params.is_empty() {
                return Err(invalid("empty_group"));
            }
            for name in &group.params {
                if self.get(name).is_none() {
                    return Err(invalid("unknown_param"));
                }
                if !seen.insert(name) {
                    return Err(invalid("param_in_two_groups"));
                }
            }
        }
        if self.defs.iter().any(|def| !seen.contains(&def.name)) {
            return Err(invalid("ungrouped_param"));
        }
        self.groups = groups;
        Ok(self)
    }

    /// Puts every parameter into one group, `OPTIONS_GROUP` labelled "Options", in schema order.
    /// A schema with no parameters is returned as it is.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamDef, ParamName, ParamSchema, ParamType};
    ///
    /// let schema = ParamSchema::new(vec![ParamDef {
    ///     name: ParamName::new("flag").unwrap(),
    ///     label: "Flag".into(),
    ///     tip: String::new(),
    ///     ty: ParamType::Bool,
    ///     default: None,
    /// }])
    /// .unwrap()
    /// .grouped_as_options();
    /// assert_eq!(schema.groups().len(), 1);
    /// assert!(ParamSchema::empty().grouped_as_options().groups().is_empty());
    /// ```
    pub fn grouped_as_options(mut self) -> ParamSchema {
        if !self.defs.is_empty() {
            self.groups = vec![ParamGroup {
                id: QualifiedName::parse(OPTIONS_GROUP)
                    .expect("the options group id is a qualified name"),
                label: "Options".to_owned(),
                params: self.defs.iter().map(|def| def.name.clone()).collect(),
            }];
        }
        self
    }

    /// The parameter groups in display order; empty until `with_groups` or `grouped_as_options`.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(seamwright_doc::ParamSchema::empty().groups().is_empty());
    /// ```
    pub fn groups(&self) -> &[ParamGroup] {
        &self.groups
    }

    /// The group that holds the parameter `name`, if any.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamName, ParamSchema};
    ///
    /// let width = ParamName::new("width").unwrap();
    /// assert!(ParamSchema::empty().group_of(&width).is_none());
    /// ```
    pub fn group_of(&self, name: &ParamName) -> Option<&ParamGroup> {
        self.groups.iter().find(|group| group.params.contains(name))
    }

    /// A schema with no parameters.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(seamwright_doc::ParamSchema::empty().defs().is_empty());
    /// ```
    pub fn empty() -> ParamSchema {
        ParamSchema::default()
    }

    /// The definitions, in declaration order.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::ParamSchema::empty().defs().len(), 0);
    /// ```
    pub fn defs(&self) -> &[ParamDef] {
        &self.defs
    }

    /// The definition named `name`, if any.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamName, ParamSchema};
    ///
    /// let width = ParamName::new("width").unwrap();
    /// assert!(ParamSchema::empty().get(&width).is_none());
    /// ```
    pub fn get(&self, name: &ParamName) -> Option<&ParamDef> {
        self.defs.iter().find(|def| &def.name == name)
    }

    /// The full set of values for this schema: each given value checked, each missing one filled
    /// from its default.
    ///
    /// A name the schema does not define and a required parameter left out are errors.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{ParamDef, ParamName, ParamSchema, ParamType, ParamValues, Value};
    ///
    /// let flag = ParamName::new("flag").unwrap();
    /// let schema = ParamSchema::new(vec![ParamDef {
    ///     name: flag.clone(),
    ///     label: "Flag".into(),
    ///     tip: String::new(),
    ///     ty: ParamType::Bool,
    ///     default: Some(Value::Bool(false)),
    /// }])
    /// .unwrap();
    /// let resolved = schema.resolve(&ParamValues::new()).unwrap();
    /// assert_eq!(resolved.get(&flag), Some(&Value::Bool(false)));
    /// ```
    pub fn resolve(&self, given: &ParamValues) -> Result<ParamValues, SchemaError> {
        if let Some(name) = given.keys().find(|name| self.get(name).is_none()) {
            return Err(SchemaError::UnknownParam { name: name.clone() });
        }
        let mut resolved = ParamValues::new();
        for def in &self.defs {
            let value = match (given.get(&def.name), &def.default) {
                (Some(value), _) => {
                    def.check(value)?;
                    value
                }
                (None, Some(default)) => default,
                (None, None) => {
                    return Err(SchemaError::MissingParam {
                        name: def.name.clone(),
                    });
                }
            };
            resolved.insert(def.name.clone(), value.clone());
        }
        Ok(resolved)
    }
}

/// The definition of one object kind.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{KindId, KindSchema, ParamSchema};
///
/// let note = KindSchema {
///     id: KindId::parse("geo.note").unwrap(),
///     label: "Note".into(),
///     params: ParamSchema::empty(),
/// };
/// assert_eq!(note.id.namespace().as_str(), "geo");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct KindSchema {
    /// The kind's id. Its namespace names the section the kind's objects are stored in.
    pub id: KindId,
    /// The kind's English text.
    pub label: String,
    /// The parameters every object of the kind holds.
    pub params: ParamSchema,
}

/// Brings a section stored at an older version up to the current one.
///
/// The `u32` is the stored version. The function returns the section JSON at the current version,
/// or a message in the migrating mod's namespace saying why it cannot.
pub type SectionMigration =
    Arc<dyn Fn(u32, serde_json::Value) -> Result<serde_json::Value, Message> + Send + Sync>;

/// The definition of one mod's section of a document.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_doc::{Namespace, SectionMigration, SectionSchema};
///
/// let keep: SectionMigration = Arc::new(|_stored_version, json| Ok(json));
/// let section = SectionSchema { migrate: Some(keep), ..SectionSchema::new(Namespace::new("geo").unwrap(), 2) };
/// assert_eq!(section.version, 2);
/// ```
#[derive(Clone)]
pub struct SectionSchema {
    /// The owning mod's namespace.
    pub namespace: Namespace,
    /// The version of the section's layout that this build writes. Versions start at one.
    pub version: u32,
    /// The migration from older versions, if the mod supplies one.
    pub migrate: Option<SectionMigration>,
}

impl SectionSchema {
    /// A section with no migration.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Namespace, SectionSchema};
    ///
    /// let section = SectionSchema::new(Namespace::new("geo").unwrap(), 1);
    /// assert_eq!(section.version, 1);
    /// assert!(section.migrate.is_none());
    /// ```
    pub fn new(namespace: Namespace, version: u32) -> SectionSchema {
        SectionSchema {
            namespace,
            version,
            migrate: None,
        }
    }
}

impl fmt::Debug for SectionSchema {
    /// Prints whether a migration is present; the closure itself has no text form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SectionSchema")
            .field("namespace", &self.namespace)
            .field("version", &self.version)
            .field("migrate", &self.migrate.is_some())
            .finish()
    }
}
