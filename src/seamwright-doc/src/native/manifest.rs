// SPDX-License-Identifier: GPL-3.0-only
//! The manifest entry: the format tag and version, the id counter, and the list of sections and
//! of the history with the entries each one uses.

use std::collections::BTreeSet;

use serde_json::{Value as Json, json};

use super::sections::{WrittenSection, blob_folder, entry_name};
use super::values::{At, as_array, as_object, as_object_id, as_str, member};
use super::view_json;
use super::{FORMAT_TAG, FORMAT_VERSION};
use crate::{Namespace, ObjectId, ReadError, ReadErrorKind};

/// The name of the manifest entry.
pub(super) const ENTRY: &str = "manifest.json";

/// The manifest of a container holding `sections`.
///
/// `history` is the name of the history entry and the names of the history's own blob entries,
/// or `None` when no history is stored. `view` is the name of the view entry, or `None` when no
/// view state is stored.
pub(super) fn to_json(
    next_object_id: ObjectId,
    sections: &[WrittenSection],
    history: Option<(&str, Vec<&str>)>,
    view: Option<&str>,
) -> Json {
    let sections: Vec<Json> = sections
        .iter()
        .map(|section| {
            json!({
                "namespace": section.namespace.as_str(),
                "version": section.version,
                "entry": section.entry,
                "blobs": section.blobs,
            })
        })
        .collect();
    let mut manifest = json!({
        "format": FORMAT_TAG,
        "format_version": FORMAT_VERSION,
        "next_object_id": next_object_id.raw(),
        "sections": sections,
    });
    if let (Some((entry, blobs)), Some(form)) = (history, manifest.as_object_mut()) {
        form.insert(
            "history".to_owned(),
            json!({ "entry": entry, "blobs": blobs }),
        );
    }
    if let (Some(entry), Some(form)) = (view, manifest.as_object_mut()) {
        form.insert("view".to_owned(), json!({ "entry": entry }));
    }
    manifest
}

/// One section a manifest lists.
#[derive(Debug)]
pub(super) struct ListedSection {
    /// The namespace the section belongs to.
    pub(super) namespace: Namespace,
    /// The version of the section's layout as stored.
    pub(super) version: u64,
    /// The position of the section in the manifest's list.
    pub(super) index: usize,
    /// The name of the section's entry.
    pub(super) entry: String,
    /// The names of the blob entries the section's values may refer to.
    pub(super) blobs: Vec<String>,
}

impl ListedSection {
    /// The position of the section's version in the manifest.
    pub(super) fn version_at(&self) -> At<'static> {
        At::root(ENTRY)
            .key("sections")
            .index(self.index)
            .key("version")
    }
}

/// The history a manifest lists.
#[derive(Debug)]
pub(super) struct ListedHistory {
    /// The name of the history entry.
    pub(super) entry: String,
    /// The names of the blob entries only the history refers to.
    pub(super) blobs: Vec<String>,
}

/// The view state a manifest lists.
#[derive(Debug)]
pub(super) struct ListedView {
    /// The name of the view entry.
    pub(super) entry: String,
}

/// What a manifest says about its container.
#[derive(Debug)]
pub(super) struct Manifest {
    /// The id the next inserted object gets.
    pub(super) next_object_id: ObjectId,
    /// The sections, in the order listed.
    pub(super) sections: Vec<ListedSection>,
    /// The history, when one is stored.
    pub(super) history: Option<ListedHistory>,
    /// The view state, when one is stored.
    pub(super) view: Option<ListedView>,
}

/// Reads a whole number that is zero or above.
fn as_unsigned(json: &Json, at: &At<'_>) -> Result<u64, ReadError> {
    json.as_u64().ok_or_else(|| at.shape("unsigned"))
}

/// Reads a list of entry names.
fn names(json: &Json, at: &At<'_>) -> Result<Vec<String>, ReadError> {
    as_array(json, at)?
        .iter()
        .enumerate()
        .map(|(index, name)| Ok(as_str(name, &at.index(index))?.to_owned()))
        .collect()
}

/// Reads one listed section. Its entry and its blobs must carry the names the namespace gives
/// them, so no section can claim another's entries.
fn section_from_json(json: &Json, at: &At<'_>, index: usize) -> Result<ListedSection, ReadError> {
    let form = as_object(json, at)?;
    let (namespace, namespace_at) = member(form, "namespace", at);
    let namespace = Namespace::new(as_str(namespace, &namespace_at)?)
        .map_err(|error| namespace_at.error(ReadErrorKind::InvalidName(error)))?;
    let (version, version_at) = member(form, "version", at);
    let version = as_unsigned(version, &version_at)?;
    let (entry, entry_at) = member(form, "entry", at);
    let entry = as_str(entry, &entry_at)?.to_owned();
    let expected = entry_name(&namespace);
    if entry != expected {
        return Err(entry_at.error(ReadErrorKind::EntryNameMismatch { expected }));
    }
    let (blobs, blobs_at) = member(form, "blobs", at);
    let blobs = names(blobs, &blobs_at)?;
    let expected = format!("{}/", blob_folder(&namespace));
    if let Some(misplaced) = blobs.iter().position(|name| !name.starts_with(&expected)) {
        return Err(blobs_at
            .index(misplaced)
            .error(ReadErrorKind::EntryNameMismatch { expected }));
    }
    Ok(ListedSection {
        namespace,
        version,
        index,
        entry,
        blobs,
    })
}

/// Reads a manifest and checks the format tag, the format version and the section list.
pub(super) fn from_json(json: &Json) -> Result<Manifest, ReadError> {
    let root = At::root(ENTRY);
    let form = as_object(json, &root)?;
    let (tag, tag_at) = member(form, "format", &root);
    let tag = as_str(tag, &tag_at)?;
    if tag != FORMAT_TAG {
        return Err(tag_at.error(ReadErrorKind::WrongFormatTag {
            found: tag.to_owned(),
        }));
    }
    let (version, version_at) = member(form, "format_version", &root);
    let version = as_unsigned(version, &version_at)?;
    if !(1..=u64::from(FORMAT_VERSION)).contains(&version) {
        return Err(version_at.error(ReadErrorKind::UnsupportedFormatVersion {
            found: version,
            supported: FORMAT_VERSION,
        }));
    }
    let (next, next_at) = member(form, "next_object_id", &root);
    let next_object_id = as_object_id(next, &next_at)?;
    let (list, list_at) = member(form, "sections", &root);
    let mut sections = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, item) in as_array(list, &list_at)?.iter().enumerate() {
        let at = list_at.index(index);
        let section = section_from_json(item, &at, index)?;
        if !seen.insert(section.namespace.clone()) {
            return Err(at
                .key("namespace")
                .error(ReadErrorKind::DuplicateSection(section.namespace)));
        }
        sections.push(section);
    }
    let history = match form.get("history") {
        Some(history) => {
            let at = root.key("history");
            let form = as_object(history, &at)?;
            let (entry, entry_at) = member(form, "entry", &at);
            let (blobs, blobs_at) = member(form, "blobs", &at);
            Some(ListedHistory {
                entry: as_str(entry, &entry_at)?.to_owned(),
                blobs: names(blobs, &blobs_at)?,
            })
        }
        None => None,
    };
    let view = match form.get("view") {
        Some(view) => {
            let at = root.key("view");
            let form = as_object(view, &at)?;
            let (entry, entry_at) = member(form, "entry", &at);
            let entry = as_str(entry, &entry_at)?;
            if entry != view_json::ENTRY {
                return Err(entry_at.error(ReadErrorKind::EntryNameMismatch {
                    expected: view_json::ENTRY.to_owned(),
                }));
            }
            Some(ListedView {
                entry: entry.to_owned(),
            })
        }
        None => None,
    };
    Ok(Manifest {
        next_object_id,
        sections,
        history,
        view,
    })
}
