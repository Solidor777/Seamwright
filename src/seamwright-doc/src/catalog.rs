// SPDX-License-Identifier: GPL-3.0-only
//! The catalog of document sections and object kinds that the loaded mods define.

use std::collections::BTreeMap;

use crate::{KindId, KindSchema, Namespace, SectionSchema};

#[cfg(test)]
mod tests;

/// Why a section or kind cannot be added to a catalog.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{Catalog, CatalogError, Namespace, SectionSchema};
///
/// let geo = Namespace::new("geo").unwrap();
/// assert_eq!(
///     Catalog::new().add_section(SectionSchema::new(geo.clone(), 0)),
///     Err(CatalogError::ZeroVersion(geo))
/// );
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CatalogError {
    /// The namespace already has a section.
    #[error("section `{0}` is already defined")]
    DuplicateSection(Namespace),
    /// The kind id is already defined.
    #[error("kind `{0}` is already defined")]
    DuplicateKind(KindId),
    /// The kind's namespace has no section yet.
    #[error("kind `{0}` needs its namespace's section to be defined first")]
    SectionMissing(KindId),
    /// A section version of zero; versions start at one.
    #[error("section `{0}` has version 0; versions start at 1")]
    ZeroVersion(Namespace),
}

/// Every section and kind a document may hold, by name.
///
/// A kind belongs to the section of its namespace, so a section is defined before its kinds.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{Catalog, KindId, KindSchema, Namespace, ParamSchema, SectionSchema};
///
/// let mut catalog = Catalog::new();
/// catalog.add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1)).unwrap();
/// let id = KindId::parse("geo.note").unwrap();
/// catalog.add_kind(KindSchema { id: id.clone(), label: "Note".into(), params: ParamSchema::empty() }).unwrap();
/// assert_eq!(catalog.kind(&id).map(|kind| kind.label.as_str()), Some("Note"));
/// ```
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    /// Sections by namespace.
    sections: BTreeMap<Namespace, SectionSchema>,
    /// Kinds by id.
    kinds: BTreeMap<KindId, KindSchema>,
}

impl Catalog {
    /// An empty catalog.
    ///
    /// # Examples
    ///
    /// ```
    /// let catalog = seamwright_doc::Catalog::new();
    /// assert_eq!(catalog.sections().count(), 0);
    /// ```
    pub fn new() -> Catalog {
        Catalog::default()
    }

    /// Defines a section.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Catalog, CatalogError, Namespace, SectionSchema};
    ///
    /// let geo = Namespace::new("geo").unwrap();
    /// let mut catalog = Catalog::new();
    /// assert_eq!(catalog.add_section(SectionSchema::new(geo.clone(), 1)), Ok(()));
    /// assert_eq!(
    ///     catalog.add_section(SectionSchema::new(geo.clone(), 1)),
    ///     Err(CatalogError::DuplicateSection(geo))
    /// );
    /// ```
    pub fn add_section(&mut self, section: SectionSchema) -> Result<(), CatalogError> {
        if section.version == 0 {
            return Err(CatalogError::ZeroVersion(section.namespace));
        }
        if self.sections.contains_key(&section.namespace) {
            return Err(CatalogError::DuplicateSection(section.namespace));
        }
        self.sections.insert(section.namespace.clone(), section);
        Ok(())
    }

    /// Defines a kind in the section of its namespace.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Catalog, CatalogError, KindId, KindSchema, Namespace, ParamSchema, SectionSchema};
    ///
    /// let note = KindSchema {
    ///     id: KindId::parse("geo.note").unwrap(),
    ///     label: "Note".into(),
    ///     params: ParamSchema::empty(),
    /// };
    /// let mut catalog = Catalog::new();
    /// assert_eq!(catalog.add_kind(note.clone()), Err(CatalogError::SectionMissing(note.id.clone())));
    /// catalog.add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1)).unwrap();
    /// assert_eq!(catalog.add_kind(note), Ok(()));
    /// ```
    pub fn add_kind(&mut self, kind: KindSchema) -> Result<(), CatalogError> {
        if !self.sections.contains_key(kind.id.namespace()) {
            return Err(CatalogError::SectionMissing(kind.id));
        }
        if self.kinds.contains_key(&kind.id) {
            return Err(CatalogError::DuplicateKind(kind.id));
        }
        self.kinds.insert(kind.id.clone(), kind);
        Ok(())
    }

    /// The section of `namespace`, if defined.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Catalog, Namespace, SectionSchema};
    ///
    /// let geo = Namespace::new("geo").unwrap();
    /// let mut catalog = Catalog::new();
    /// catalog.add_section(SectionSchema::new(geo.clone(), 3)).unwrap();
    /// assert_eq!(catalog.section(&geo).map(|s| s.version), Some(3));
    /// ```
    pub fn section(&self, namespace: &Namespace) -> Option<&SectionSchema> {
        self.sections.get(namespace)
    }

    /// The kind with the id `id`, if defined.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Catalog, KindId};
    ///
    /// let catalog = Catalog::new();
    /// assert!(catalog.kind(&KindId::parse("geo.note").unwrap()).is_none());
    /// ```
    pub fn kind(&self, id: &KindId) -> Option<&KindSchema> {
        self.kinds.get(id)
    }

    /// Every section, in namespace order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Catalog, Namespace, SectionSchema};
    ///
    /// let mut catalog = Catalog::new();
    /// catalog.add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1)).unwrap();
    /// assert_eq!(catalog.sections().count(), 1);
    /// ```
    pub fn sections(&self) -> impl Iterator<Item = &SectionSchema> {
        self.sections.values()
    }

    /// Every kind, in id order.
    ///
    /// # Examples
    ///
    /// ```
    /// let catalog = seamwright_doc::Catalog::new();
    /// assert_eq!(catalog.kinds().count(), 0);
    /// ```
    pub fn kinds(&self) -> impl Iterator<Item = &KindSchema> {
        self.kinds.values()
    }
}
