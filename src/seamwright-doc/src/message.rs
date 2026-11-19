// SPDX-License-Identifier: GPL-3.0-only
//! Text handed to the user as a key and arguments.
//!
//! The engine never composes prose. It names what happened with a key in the producing mod's
//! namespace and passes the values involved; the interface picks the words for the user's language
//! and formats each value, so a length can be shown in the user's display unit.

use crate::{NameError, ParamName, ParamValues, QualifiedName, Value};

#[cfg(test)]
mod tests;

/// A translatable message: a stable key plus named arguments.
///
/// The arguments are sorted by name, so a saved message is deterministic.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{Message, ParamName, Value};
///
/// let count = ParamName::new("count").unwrap();
/// let message = Message::parse("geo.resized").unwrap().with_arg(count, Value::Int(2));
/// assert_eq!(message.key().to_string(), "geo.resized");
/// assert_eq!(message.args().len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// The key the interface translates. Its namespace is the producing mod's.
    key: QualifiedName,
    /// The values the translated text refers to by name.
    args: ParamValues,
}

impl Message {
    /// A message with no arguments.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Message, QualifiedName};
    ///
    /// let message = Message::new(QualifiedName::parse("geo.resized").unwrap());
    /// assert!(message.args().is_empty());
    /// ```
    pub fn new(key: QualifiedName) -> Message {
        Message {
            key,
            args: ParamValues::new(),
        }
    }

    /// A message with no arguments, from its key as text.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Message, NameError};
    ///
    /// assert_eq!(Message::parse("geo.resized").unwrap().key().to_string(), "geo.resized");
    /// assert_eq!(Message::parse("resized"), Err(NameError::NotQualified));
    /// ```
    pub fn parse(key: &str) -> Result<Message, NameError> {
        QualifiedName::parse(key).map(Message::new)
    }

    /// Adds an argument. An argument of the same name is replaced.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Message, ParamName, Value};
    ///
    /// let width = ParamName::new("width").unwrap();
    /// let message = Message::parse("geo.resized").unwrap().with_arg(width.clone(), Value::mm(12.5));
    /// assert_eq!(message.args().get(&width), Some(&Value::mm(12.5)));
    /// ```
    pub fn with_arg(mut self, name: ParamName, value: Value) -> Message {
        self.args.insert(name, value);
        self
    }

    /// The key the interface translates.
    ///
    /// # Examples
    ///
    /// ```
    /// let message = seamwright_doc::Message::parse("geo.resized").unwrap();
    /// assert_eq!(message.key().namespace().as_str(), "geo");
    /// ```
    pub fn key(&self) -> &QualifiedName {
        &self.key
    }

    /// The arguments, sorted by name.
    ///
    /// # Examples
    ///
    /// ```
    /// let message = seamwright_doc::Message::parse("geo.resized").unwrap();
    /// assert_eq!(message.args().len(), 0);
    /// ```
    pub fn args(&self) -> &ParamValues {
        &self.args
    }
}
