// SPDX-License-Identifier: GPL-3.0-only
//! The ids of registered things: commands, tools, panels and file formats.
//!
//! Each id is a qualified name, `namespace.local`, whose namespace is the registering mod's. The
//! four types are distinct so an id of one registry cannot be passed where another is expected.

use std::fmt;

use seamwright_doc::{NameError, Namespace, QualifiedName};

#[cfg(test)]
mod tests;

/// Defines one id type over a qualified name. `$what` names the thing in the doc comments and
/// `$sample` is the id the examples use.
macro_rules! registry_id {
    ($name:ident, $what:literal, $sample:literal) => {
        #[doc = concat!("The id of a registered ", $what, ", such as `", $sample, "`.")]
        ///
        /// # Examples
        ///
        /// ```
        #[doc = concat!("use seamwright_cmd::", stringify!($name), ";")]
        ///
        #[doc = concat!("let id = ", stringify!($name), "::parse(\"", $sample, "\").unwrap();")]
        #[doc = concat!("assert_eq!(id.to_string(), \"", $sample, "\");")]
        /// ```
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(QualifiedName);

        impl $name {
            #[doc = concat!("Parses the id of a ", $what, " from `namespace.local`.")]
            ///
            /// # Examples
            ///
            /// ```
            #[doc = concat!("use seamwright_cmd::", stringify!($name), ";")]
            ///
            #[doc = concat!("assert!(", stringify!($name), "::parse(\"", $sample, "\").is_ok());")]
            #[doc = concat!("assert!(", stringify!($name), "::parse(\"unqualified\").is_err());")]
            /// ```
            pub fn parse(text: &str) -> Result<$name, NameError> {
                QualifiedName::parse(text).map($name)
            }

            /// The id as a qualified name.
            ///
            /// # Examples
            ///
            /// ```
            #[doc = concat!("use seamwright_cmd::", stringify!($name), ";")]
            ///
            #[doc = concat!("let id = ", stringify!($name), "::parse(\"", $sample, "\").unwrap();")]
            #[doc = concat!("assert_eq!(id.name().to_string(), \"", $sample, "\");")]
            /// ```
            pub fn name(&self) -> &QualifiedName {
                &self.0
            }

            #[doc = concat!("The namespace of the mod that registers the ", $what, ".")]
            ///
            /// # Examples
            ///
            /// ```
            #[doc = concat!("use seamwright_cmd::", stringify!($name), ";")]
            ///
            #[doc = concat!("let id = ", stringify!($name), "::parse(\"", $sample, "\").unwrap();")]
            /// assert_eq!(id.namespace(), id.name().namespace());
            /// ```
            pub fn namespace(&self) -> &Namespace {
                self.0.namespace()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

registry_id!(CommandId, "command", "seamwright.save");
registry_id!(ToolId, "tool", "geo.line");
registry_id!(PanelId, "panel", "geo.notes");
registry_id!(FormatId, "file format", "seamwright.native");
