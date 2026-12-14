// SPDX-License-Identifier: GPL-3.0-only
//! The native file format: a zip container of JSON entries and binary blob entries.
//!
//! Entries, in the order written:
//! 1. `manifest.json`: the format tag and version, the id counter, and the list of sections and
//!    of the history with the entries each one uses;
//! 2. `sections/<namespace>.json`: the objects of each namespace that holds at least one;
//! 3. `blobs/<namespace>/<n>.bin`: the bytes of each section's blob values;
//! 4. `history.json`: the undo and redo steps, when a history with at least one step is given;
//! 5. `history/blobs/<n>.bin`: the bytes of blobs only the history refers to.
//! 6. `view.json`: the active camera, every camera's pose and the display mode, when a view state
//!    is given.
//!
//! JSON is pretty-printed with sorted keys and every number states its unit, so a file can be
//! inspected and compared with ordinary zip and text tools. The same document and history always
//! give the same bytes.
//!
//! A section whose mod is not loaded is kept as stored and written back unchanged. The document
//! is the user's work and the history and the view state are not: a fault in a section or in the
//! manifest fails the read, and a fault in the history or the view state drops it with a warning.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

use self::manifest::{ListedHistory, ListedSection, ListedView, Manifest};
use self::sections::WrittenSection;
use self::values::{BlobBook, BlobReader, json_bytes, parse_json};
use crate::cloth::{self, ClothView};
use crate::pattern::PatternGeometry;
use crate::view::ViewState;
use crate::{
    Catalog, DEFAULT_UNDO_LIMIT, Document, History, HistoryDiscardReason, LoadWarning, Loaded,
    Location, Namespace, Object, OpaqueSection, ReadError, ReadErrorKind, WriteError,
};

mod container;
mod history_json;
mod manifest;
pub(crate) mod sections;
pub(crate) mod values;
mod view_json;

#[cfg(test)]
mod tests;

seamwright_prof::group!(IO, "io");

/// The tag in the manifest that names this format.
pub const FORMAT_TAG: &str = "seamwright";

/// The version of the container layout this build writes.
pub const FORMAT_VERSION: u32 = 1;

/// The file name extension of the format, without the dot.
pub const FILE_EXTENSION: &str = "seamwright";

/// The most entries `read` accepts in a container.
pub const MAX_ENTRIES: usize = 65_536;

/// The largest uncompressed entry `read` accepts, in bytes.
pub const MAX_ENTRY_BYTES: u64 = 1 << 30;

/// The largest sum of uncompressed entry sizes `read` accepts, in bytes.
pub const MAX_TOTAL_BYTES: u64 = 1 << 32;

/// The sizes a container may have to be read.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReadLimits {
    /// The most entries.
    pub(crate) max_entries: usize,
    /// The largest uncompressed entry, in bytes.
    pub(crate) max_entry_bytes: u64,
    /// The largest sum of uncompressed entry sizes, in bytes.
    pub(crate) max_total_bytes: u64,
}

impl Default for ReadLimits {
    fn default() -> ReadLimits {
        ReadLimits {
            max_entries: MAX_ENTRIES,
            max_entry_bytes: MAX_ENTRY_BYTES,
            max_total_bytes: MAX_TOTAL_BYTES,
        }
    }
}

/// Writes `document`, and `history` when it holds at least one step, and `view` when given, as the
/// bytes of a container.
///
/// Every object's namespace needs a section in `catalog`. A path that is not valid Unicode and a
/// number that is not finite cannot be stored, and the error names the object and the parameter.
/// A section the document holds unread is written back as stored; `catalog` must not define its
/// namespace. A view state with a number that is not finite is left out with a warning in the
/// log; the save still succeeds.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{Catalog, Document, native};
///
/// let bytes = native::write(&Document::new(), None, None, &Catalog::new()).unwrap();
/// assert_eq!(bytes, native::write(&Document::new(), None, None, &Catalog::new()).unwrap());
/// assert!(native::read(&bytes, &Catalog::new()).unwrap().document.is_empty());
/// ```
pub fn write(
    document: &Document,
    history: Option<&History>,
    view: Option<&ViewState>,
    catalog: &Catalog,
) -> Result<Vec<u8>, WriteError> {
    seamwright_prof::scope!(IO, "io.save");
    if let Some(known) = document
        .opaque_sections()
        .find(|section| catalog.section(section.namespace()).is_some())
    {
        return Err(WriteError::SectionConflict(known.namespace().clone()));
    }
    let mut book = BlobBook::default();
    let mut sections = sections::write_sections(document, catalog, &mut book)?;
    let history_mark = book.mark();
    let history = history
        .filter(|history| history.undo_len() + history.redo_len() > 0)
        .map(|history| history_json::to_json(history, &mut book))
        .transpose()?;
    let mut opaque_blobs = Vec::new();
    for opaque in document.opaque_sections() {
        sections.push(WrittenSection {
            namespace: opaque.namespace().clone(),
            version: opaque.version(),
            entry: sections::entry_name(opaque.namespace()),
            content: opaque.entry().to_vec(),
            blobs: opaque.blobs().keys().cloned().collect(),
        });
        let stored = opaque.blobs().iter();
        opaque_blobs.extend(stored.map(|(name, bytes)| (name.clone(), bytes.clone())));
    }
    sections.sort_by(|a, b| a.namespace.cmp(&b.namespace));
    let listed_history = history
        .as_ref()
        .map(|_| (history_json::ENTRY, book.names_from(history_mark)));
    let view = view.and_then(|state| {
        let written = view_json::to_json(state);
        if written.is_none() {
            tracing::warn!("a view state with a number that is not finite is left out of the file");
        }
        written
    });
    let listed_view = view.as_ref().map(|_| view_json::ENTRY);
    let manifest = manifest::to_json(
        document.next_object_id(),
        &sections,
        listed_history,
        listed_view,
    );
    let [mut section_blobs, history_blobs] = book.into_entries(history_mark);
    section_blobs.extend(opaque_blobs);
    section_blobs.sort_by(|a, b| a.0.cmp(&b.0));
    let mut entries = vec![(manifest::ENTRY.to_owned(), json_bytes(&manifest)?)];
    entries.extend(
        sections
            .into_iter()
            .map(|section| (section.entry, section.content)),
    );
    entries.extend(section_blobs);
    if let Some(history) = &history {
        entries.push((history_json::ENTRY.to_owned(), json_bytes(history)?));
    }
    entries.extend(history_blobs);
    if let Some(view) = &view {
        entries.push((view_json::ENTRY.to_owned(), json_bytes(view)?));
    }
    container::pack(&entries)
}

/// The bytes of the entry `name`, or `MissingEntry` located at that entry.
fn entry<'e>(entries: &'e BTreeMap<String, Vec<u8>>, name: &str) -> Result<&'e [u8], ReadError> {
    entries
        .get(name)
        .map(Vec::as_slice)
        .ok_or_else(|| Location::entry(name).error(ReadErrorKind::MissingEntry))
}

/// Checks the entries against the manifest's lists: the container holds no entry the manifest
/// does not list, and holds every section entry and section blob it lists.
fn check_entries(
    entries: &BTreeMap<String, Vec<u8>>,
    manifest: &Manifest,
) -> Result<(), ReadError> {
    let sections = manifest.sections.iter();
    let section_names = sections.flat_map(|section| section.blobs.iter().chain([&section.entry]));
    let history = manifest.history.iter();
    let history_names = history.flat_map(|history| history.blobs.iter().chain([&history.entry]));
    let view_names = manifest.view.iter().map(|view| &view.entry);
    let mut listed: BTreeSet<&str> = BTreeSet::from([manifest::ENTRY]);
    listed.extend(section_names.clone().map(String::as_str));
    listed.extend(history_names.map(String::as_str));
    listed.extend(view_names.map(String::as_str));
    if let Some(unlisted) = entries.keys().find(|name| !listed.contains(name.as_str())) {
        return Err(Location::entry(unlisted).error(ReadErrorKind::UnlistedEntry));
    }
    for name in section_names {
        entry(entries, name)?;
    }
    Ok(())
}

/// The section `listed`, of a mod that is not loaded, kept as stored.
fn opaque_section(
    listed: &ListedSection,
    entries: &BTreeMap<String, Vec<u8>>,
) -> Result<OpaqueSection, ReadError> {
    let version =
        u32::try_from(listed.version).map_err(|_| listed.version_at().shape("unsigned"))?;
    let mut blobs = BTreeMap::new();
    for name in &listed.blobs {
        blobs.insert(name.clone(), entry(entries, name)?.to_vec());
    }
    Ok(OpaqueSection::new(
        listed.namespace.clone(),
        version,
        entry(entries, &listed.entry)?.to_vec(),
        blobs,
    ))
}

/// Reads the stored history, or says why it is dropped.
///
/// `migrated` is the first namespace whose section is migrated on this load. The reasons are
/// tried in a fixed order: a migrated section, an unreadable entry, an operation on a kind whose
/// mod is not loaded, an inserted or removed object that breaks its kind's schema, and steps that
/// do not apply to `document`. An inserted or removed object gets the defaults of the parameters
/// it leaves out, as a section's objects do.
fn read_history(
    listed: &ListedHistory,
    migrated: Option<Namespace>,
    entries: &BTreeMap<String, Vec<u8>>,
    blobs: &mut BlobReader<'_>,
    catalog: &Catalog,
    document: &Document,
) -> Result<History, HistoryDiscardReason> {
    if let Some(namespace) = migrated {
        return Err(HistoryDiscardReason::SectionMigrated { namespace });
    }
    let unreadable = |error| HistoryDiscardReason::Unreadable { error };
    let bytes = entry(entries, &listed.entry).map_err(unreadable)?;
    let json = parse_json(&listed.entry, bytes).map_err(unreadable)?;
    let (undo, redo) = history_json::from_json(&json, &listed.entry, blobs).map_err(unreadable)?;
    let foreign = history_json::first_foreign_kind(&undo, catalog)
        .or_else(|| history_json::first_foreign_kind(&redo, catalog));
    if let Some(kind) = foreign {
        return Err(HistoryDiscardReason::ForeignKind { kind: kind.clone() });
    }
    let undo =
        history_json::with_schema_defaults(undo, catalog, &listed.entry).map_err(unreadable)?;
    let redo =
        history_json::with_schema_defaults(redo, catalog, &listed.entry).map_err(unreadable)?;
    let history = History::from_entries(undo, redo, undo_limit());
    match history.verify(document) {
        Ok(()) => Ok(history),
        Err(_) => Err(HistoryDiscardReason::Inconsistent),
    }
}

/// Reads the stored view state, or says why it is dropped.
fn read_view(
    listed: &ListedView,
    entries: &BTreeMap<String, Vec<u8>>,
) -> Result<ViewState, ReadError> {
    let json = parse_json(&listed.entry, entry(entries, &listed.entry)?)?;
    view_json::from_json(&json)
}

/// The namespace of the simulation section.
fn cloth_namespace() -> Namespace {
    Namespace::new(cloth::NAMESPACE).expect("the simulation namespace is a valid namespace")
}

/// Removes every cloth that does not read, whose piece is missing or that no longer lies on its
/// piece, with one warning each. Runs before the history is read, so a stored step that touches a
/// removed cloth fails to apply and the history is discarded by the usual rule.
fn discard_stale_cloth(document: &mut Document, warnings: &mut Vec<LoadWarning>) {
    let geometry = PatternGeometry::build(document);
    let stale: Vec<Object> = document
        .objects_of_kind(&cloth::ClothKinds::new().cloth)
        .filter(|object| {
            !ClothView::read(object).is_ok_and(|view| cloth::cloth_fits(&geometry, &view))
        })
        .cloned()
        .collect();
    let any = !stale.is_empty();
    for object in stale {
        document.remove_object(&object);
        warnings.push(LoadWarning::ClothDiscarded { cloth: object.id() });
    }
    if any {
        document.restore_revision(0);
    }
}

/// The undo limit of a history that comes from a file.
fn undo_limit() -> NonZeroUsize {
    NonZeroUsize::new(DEFAULT_UNDO_LIMIT).unwrap_or(NonZeroUsize::MIN)
}

/// Reads a container from `bytes`. It works in memory and never touches the file system.
///
/// - Each object is checked against its kind's schema in `catalog`, and a parameter the file
///   leaves out gets its default.
/// - A section stored at an older version than `catalog` defines goes through the section's
///   migration first.
/// - A section whose namespace `catalog` does not define is kept unread in the document, with a
///   warning, and `write` stores it again unchanged.
/// - A stored history that cannot be read, that holds an inserted or removed object breaking its
///   kind's schema, or that does not fit the loaded document, is dropped with a warning that
///   states the reason. Those objects get the defaults of the parameters they leave out, as a
///   section's objects do; the document still loads. The history keeps
///   `DEFAULT_UNDO_LIMIT` steps, and is empty when the file stores none.
/// - A stored view state that cannot be read, or that `ViewState::from_parts` refuses, is dropped
///   with a warning; the document and history still load. `Loaded::view_state` is `None` when the
///   file stores none.
/// - A container with more than `MAX_ENTRIES` entries, an entry above `MAX_ENTRY_BYTES`, or
///   entries above `MAX_TOTAL_BYTES` together, is refused.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{Catalog, Document, ReadErrorKind, native};
///
/// let bytes = native::write(&Document::new(), None, None, &Catalog::new()).unwrap();
/// let loaded = native::read(&bytes, &Catalog::new()).unwrap();
/// assert_eq!(loaded.history.undo_len(), 0);
///
/// let error = native::read(b"not a container", &Catalog::new()).unwrap_err();
/// assert!(matches!(error.kind, ReadErrorKind::NotAContainer { .. }));
/// ```
pub fn read(bytes: &[u8], catalog: &Catalog) -> Result<Loaded, ReadError> {
    read_with_limits(bytes, catalog, &ReadLimits::default())
}

/// Reads a container from `bytes` as `read` does, within `limits`.
pub(crate) fn read_with_limits(
    bytes: &[u8],
    catalog: &Catalog,
    limits: &ReadLimits,
) -> Result<Loaded, ReadError> {
    seamwright_prof::scope!(IO, "io.load");
    let entries = container::unpack(bytes, limits)?;
    let manifest = parse_json(manifest::ENTRY, entry(&entries, manifest::ENTRY)?)?;
    let manifest = manifest::from_json(&manifest)?;
    check_entries(&entries, &manifest)?;
    let mut blobs = BlobReader::new(&entries);
    let mut objects = BTreeMap::new();
    let mut opaque = Vec::new();
    let mut warnings = Vec::new();
    let mut migrated = None;
    for listed in &manifest.sections {
        let namespace = &listed.namespace;
        let Some(schema) = catalog.section(namespace) else {
            opaque.push(opaque_section(listed, &entries)?);
            tracing::debug!(%namespace, "kept the section of a mod that is not loaded");
            warnings.push(LoadWarning::OpaqueSection {
                namespace: namespace.clone(),
            });
            continue;
        };
        let (found, supported) = (listed.version, schema.version);
        if found > u64::from(supported) {
            let newer = ReadErrorKind::NewerSectionVersion { found, supported };
            return Err(listed.version_at().error(newer));
        }
        let mut json = parse_json(&listed.entry, entry(&entries, &listed.entry)?)?;
        if let Some(stored) = u32::try_from(found)
            .ok()
            .filter(|stored| *stored < supported)
        {
            let fault = |kind| Location::entry(&listed.entry).error(kind);
            let migrate = schema
                .migrate
                .as_ref()
                .ok_or_else(|| fault(ReadErrorKind::MissingMigration { found, supported }))?;
            json = migrate(stored, json)
                .map_err(|message| fault(ReadErrorKind::MigrationFailed { message }))?;
            migrated.get_or_insert_with(|| namespace.clone());
        }
        blobs.allow(&listed.blobs);
        sections::read_section(
            &json,
            &listed.entry,
            namespace,
            catalog,
            manifest.next_object_id,
            &mut blobs,
            &mut objects,
        )?;
    }
    let mut document = Document::from_parts(
        objects.into_values().collect(),
        opaque,
        manifest.next_object_id,
    );
    if catalog.section(&cloth_namespace()).is_some() {
        discard_stale_cloth(&mut document, &mut warnings);
    }
    let mut history = History::new(undo_limit());
    if let Some(listed) = &manifest.history {
        let sections = manifest.sections.iter();
        blobs.allow(sections.flat_map(|s| &s.blobs).chain(&listed.blobs));
        match read_history(listed, migrated, &entries, &mut blobs, catalog, &document) {
            Ok(stored) => history = stored,
            Err(reason) => warnings.push(LoadWarning::HistoryDiscarded { reason }),
        }
    }
    let mut view_state = None;
    if let Some(listed) = &manifest.view {
        match read_view(listed, &entries) {
            Ok(stored) => view_state = Some(stored),
            Err(error) => warnings.push(LoadWarning::ViewStateDiscarded { error }),
        }
    }
    Ok(Loaded {
        document,
        history,
        view_state,
        warnings,
    })
}
