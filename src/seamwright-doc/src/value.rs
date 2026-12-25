// SPDX-License-Identifier: GPL-3.0-only
//! Parameter values, their units and shared byte blobs.

use std::path::PathBuf;
use std::sync::Arc;

use glam::{DVec2, DVec3};

use crate::ObjectId;

#[cfg(test)]
mod tests;

/// The physical unit of a number.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Unit;
///
/// assert_eq!(Unit::Radian.symbol(), "rad");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    /// A plain number: a count, a ratio or a factor.
    Dimensionless,
    /// A length in millimetres.
    Millimetre,
    /// An angle in radians.
    Radian,
    /// A stiffness or pull strength in newtons per metre.
    NewtonPerMetre,
    /// A force in newtons.
    Newton,
}

impl Unit {
    /// The unit's symbol: empty for a plain number, `mm`, `rad`, `N/m` or `N`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Unit;
    ///
    /// assert_eq!(Unit::Millimetre.symbol(), "mm");
    /// assert_eq!(Unit::Dimensionless.symbol(), "");
    /// ```
    pub fn symbol(self) -> &'static str {
        match self {
            Unit::Dimensionless => "",
            Unit::Millimetre => "mm",
            Unit::Radian => "rad",
            Unit::NewtonPerMetre => "N/m",
            Unit::Newton => "N",
        }
    }
}

/// Immutable bytes shared between copies. Two blobs are equal when their bytes are equal.
///
/// Cloning shares the allocation, so a document snapshot does not copy an embedded image.
///
/// # Examples
///
/// ```
/// let blob = seamwright_doc::Blob::new(vec![1, 2, 3]);
/// assert_eq!(blob.clone(), blob);
/// assert_eq!(blob.len(), 3);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blob(Arc<[u8]>);

impl Blob {
    /// Whether the two blobs are copies of one allocation, which is cheaper to test than their
    /// bytes and lets a writer store shared bytes once.
    pub(crate) fn shares_allocation(&self, other: &Blob) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Wraps `bytes`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Blob;
    ///
    /// assert_eq!(Blob::new(vec![1, 2]), Blob::new(vec![1, 2]));
    /// ```
    pub fn new(bytes: Vec<u8>) -> Blob {
        Blob(bytes.into())
    }

    /// The bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// let blob = seamwright_doc::Blob::new(vec![1, 2]);
    /// assert_eq!(blob.bytes(), &[1, 2]);
    /// ```
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// The number of bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::Blob::new(vec![1, 2]).len(), 2);
    /// ```
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the blob holds no bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(seamwright_doc::Blob::new(Vec::new()).is_empty());
    /// ```
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// One parameter value of an object, a command or a message.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Value;
///
/// assert_eq!(Value::Text("hem".into()).type_name(), "text");
/// assert_ne!(Value::mm(1.0), Value::rad(1.0));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// True or false.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A real number in the stated unit.
    Number {
        /// The magnitude, in `unit`.
        value: f64,
        /// The unit of `value`.
        unit: Unit,
    },
    /// Free text.
    Text(String),
    /// The id of one option of a choice parameter.
    Choice(String),
    /// A position in millimetres.
    Point(DVec2),
    /// A position in 3D space in millimetres.
    Point3(DVec3),
    /// A 3D rotation as angles in radians about world X, then Y, then Z.
    Rotation(DVec3),
    /// A reference to another object, or none.
    Ref(Option<ObjectId>),
    /// References to other objects, in order.
    RefList(Vec<ObjectId>),
    /// A file path.
    Path(PathBuf),
    /// Embedded bytes.
    Blob(Blob),
    /// An ordered list of values. A parameter of list type holds only booleans, whole numbers,
    /// numbers, choices, points, 3D points and rotations.
    List(Vec<Value>),
}

impl Value {
    /// A length of `value` millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Unit, Value};
    ///
    /// assert_eq!(Value::mm(12.5), Value::Number { value: 12.5, unit: Unit::Millimetre });
    /// ```
    pub fn mm(value: f64) -> Value {
        Value::Number {
            value,
            unit: Unit::Millimetre,
        }
    }

    /// An angle of `value` radians.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Unit, Value};
    ///
    /// assert_eq!(Value::rad(0.5), Value::Number { value: 0.5, unit: Unit::Radian });
    /// ```
    pub fn rad(value: f64) -> Value {
        Value::Number {
            value,
            unit: Unit::Radian,
        }
    }

    /// A number with no unit.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Unit, Value};
    ///
    /// assert_eq!(Value::number(2.0), Value::Number { value: 2.0, unit: Unit::Dimensionless });
    /// ```
    pub fn number(value: f64) -> Value {
        Value::Number {
            value,
            unit: Unit::Dimensionless,
        }
    }

    /// The token naming this value's type, as schema errors report it.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Value;
    ///
    /// assert_eq!(Value::mm(1.0).type_name(), "number");
    /// assert_eq!(Value::Ref(None).type_name(), "ref");
    /// ```
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Number { .. } => "number",
            Value::Text(_) => "text",
            Value::Choice(_) => "choice",
            Value::Point(_) => "point",
            Value::Point3(_) => "point3",
            Value::Rotation(_) => "rotation",
            Value::Ref(_) => "ref",
            Value::RefList(_) => "ref_list",
            Value::Path(_) => "path",
            Value::Blob(_) => "blob",
            Value::List(_) => "list",
        }
    }
}
