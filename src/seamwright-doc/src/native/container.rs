// SPDX-License-Identifier: GPL-3.0-only
//! The zip layer of the native container: named entries in and out.
//!
//! Writing is deterministic: entries go in the order given, each Deflate-compressed and stamped
//! with the zip format's zero time, so the same entries always give the same bytes. Reading holds
//! every entry in memory, so it enforces limits on the entry count and on the uncompressed sizes.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use super::ReadLimits;
use crate::{Location, ReadError, ReadErrorKind, WriteError};

/// Wraps a failure of the zip library on write.
fn write_failed(error: impl std::fmt::Display) -> WriteError {
    WriteError::Container {
        message: error.to_string(),
    }
}

/// Wraps a failure of the zip library on read.
fn not_a_container(error: impl std::fmt::Display) -> ReadError {
    Location::container().error(ReadErrorKind::NotAContainer {
        message: error.to_string(),
    })
}

/// Packs `entries`, in order, into the bytes of a zip.
pub(super) fn pack(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, WriteError> {
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in entries {
        writer
            .start_file(name.as_str(), options)
            .map_err(write_failed)?;
        writer.write_all(content).map_err(write_failed)?;
    }
    Ok(writer.finish().map_err(write_failed)?.into_inner())
}

/// Reads every file entry of the zip in `bytes`, by name, within `limits`. Directory entries hold
/// no data and are skipped.
///
/// The entry count is checked before any entry is read, and an entry's declared size before the
/// entry is read. Each read also stops one byte past the entry limit, so an entry whose header
/// understates its size is refused all the same.
pub(super) fn unpack(
    bytes: &[u8],
    limits: &ReadLimits,
) -> Result<BTreeMap<String, Vec<u8>>, ReadError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(not_a_container)?;
    if archive.len() > limits.max_entries {
        return Err(Location::container().error(ReadErrorKind::TooManyEntries {
            limit: limits.max_entries,
        }));
    }
    let mut entries = BTreeMap::new();
    let mut total_bytes: u64 = 0;
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(not_a_container)?;
        if file.is_dir() {
            continue;
        }
        let name = file.name().map_err(not_a_container)?.into_owned();
        let too_large = || {
            Location::entry(&name).error(ReadErrorKind::EntryTooLarge {
                limit: limits.max_entry_bytes,
            })
        };
        if file.size() > limits.max_entry_bytes {
            return Err(too_large());
        }
        let mut content = Vec::new();
        file.take(limits.max_entry_bytes.saturating_add(1))
            .read_to_end(&mut content)
            .map_err(not_a_container)?;
        let read_bytes = u64::try_from(content.len()).unwrap_or(u64::MAX);
        if read_bytes > limits.max_entry_bytes {
            return Err(too_large());
        }
        total_bytes = total_bytes.saturating_add(read_bytes);
        if total_bytes > limits.max_total_bytes {
            return Err(Location::entry(&name).error(ReadErrorKind::TotalTooLarge {
                limit: limits.max_total_bytes,
            }));
        }
        entries.insert(name, content);
    }
    Ok(entries)
}
