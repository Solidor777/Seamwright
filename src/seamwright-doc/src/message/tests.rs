// SPDX-License-Identifier: GPL-3.0-only
//! Tests for messages.

use super::*;
use crate::NameError;

/// A message carries its key and its arguments, and a repeated argument name replaces the value.
#[test]
fn message_holds_a_namespaced_key_and_named_arguments() {
    let width = ParamName::new("width").unwrap();
    let count = ParamName::new("count").unwrap();
    let m = Message::parse("geo.resized")
        .unwrap()
        .with_arg(width.clone(), Value::mm(12.5))
        .with_arg(count.clone(), Value::Int(2));
    assert_eq!(m.key().to_string(), "geo.resized");
    assert_eq!(m.key().namespace().as_str(), "geo");
    assert_eq!(m.args().get(&width), Some(&Value::mm(12.5)));
    assert_eq!(m.args().len(), 2);
    let replaced = m.clone().with_arg(count.clone(), Value::Int(3));
    assert_eq!(replaced.args().get(&count), Some(&Value::Int(3)));
    assert_ne!(replaced, m);
    assert_eq!(
        Message::new(QualifiedName::parse("geo.resized").unwrap()),
        Message::parse("geo.resized").unwrap()
    );
    assert!(Message::parse("geo.resized").unwrap().args().is_empty());
}

/// A message key is a qualified name and fails the same way one does.
#[test]
fn message_keys_follow_the_name_rules() {
    assert_eq!(Message::parse("resized"), Err(NameError::NotQualified));
    assert_eq!(
        Message::parse("Geo.resized"),
        Err(NameError::BadStart { found: 'G' })
    );
}
