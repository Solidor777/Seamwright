// SPDX-License-Identifier: GPL-3.0-only
//! Values to and from JSON, and the typed readers every part of the container shares.
//!
//! Each value is a one-key object whose key names its type and unit, such as `{"mm": 25.0}`, so a
//! file states the unit of every number it holds. Readers track a JSON pointer (RFC 6901), so an
//! error names the exact value at fault.

use std::collections::{BTreeMap, BTreeSet};

use glam::{DVec2, DVec3};
use serde_json::{Map, Number, Value as Json, json};

use crate::{Blob, Location, ObjectId, ReadError, ReadErrorKind, Unit, Value, WriteError};

/// The pretty-printed bytes of a JSON entry.
pub(crate) fn json_bytes(json: &Json) -> Result<Vec<u8>, WriteError> {
    serde_json::to_vec_pretty(json).map_err(|error| WriteError::Container {
        message: error.to_string(),
    })
}

/// The value a missing object member reads as, so a missing member fails the typed reader of the
/// member and is located at the member's own pointer.
const ABSENT: Json = Json::Null;

/// A position in one JSON entry: the entry's name and a JSON pointer into it.
#[derive(Debug, Clone)]
pub(crate) struct At<'a> {
    /// The container entry.
    entry: &'a str,
    /// The JSON pointer of the value; empty at the root.
    pointer: String,
}

impl<'a> At<'a> {
    /// The root value of the entry `entry`.
    pub(crate) fn root(entry: &'a str) -> At<'a> {
        At {
            entry,
            pointer: String::new(),
        }
    }

    /// The member `key` of the object at this position. `~` and `/` in the key are escaped as the
    /// pointer syntax requires.
    pub(crate) fn key(&self, key: &str) -> At<'a> {
        let escaped = key.replace('~', "~0").replace('/', "~1");
        At {
            entry: self.entry,
            pointer: format!("{}/{escaped}", self.pointer),
        }
    }

    /// The element `index` of the array at this position.
    pub(crate) fn index(&self, index: usize) -> At<'a> {
        At {
            entry: self.entry,
            pointer: format!("{}/{index}", self.pointer),
        }
    }

    /// An error of the kind `kind` at this position.
    pub(crate) fn error(&self, kind: ReadErrorKind) -> ReadError {
        Location {
            pointer: (!self.pointer.is_empty()).then(|| self.pointer.clone()),
            ..Location::entry(self.entry)
        }
        .error(kind)
    }

    /// The error for a value of another shape than `expected` at this position.
    pub(crate) fn shape(&self, expected: &'static str) -> ReadError {
        self.error(ReadErrorKind::Shape { expected })
    }
}

/// Parses the entry `entry` as JSON. A syntax error is located by line and column.
pub(crate) fn parse_json(entry: &str, bytes: &[u8]) -> Result<Json, ReadError> {
    serde_json::from_slice(bytes).map_err(|error| {
        Location {
            line: Some(error.line()),
            column: Some(error.column()),
            ..Location::entry(entry)
        }
        .error(ReadErrorKind::Json {
            message: error.to_string(),
        })
    })
}

/// Reads a JSON object.
pub(crate) fn as_object<'j>(
    json: &'j Json,
    at: &At<'_>,
) -> Result<&'j Map<String, Json>, ReadError> {
    json.as_object().ok_or_else(|| at.shape("object"))
}

/// Reads a JSON array.
pub(crate) fn as_array<'j>(json: &'j Json, at: &At<'_>) -> Result<&'j [Json], ReadError> {
    json.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| at.shape("array"))
}

/// Reads a JSON string.
pub(crate) fn as_str<'j>(json: &'j Json, at: &At<'_>) -> Result<&'j str, ReadError> {
    json.as_str().ok_or_else(|| at.shape("string"))
}

/// Reads a number as `f64`. JSON holds no NaN or infinity, so the result is finite.
pub(crate) fn as_f64(json: &Json, at: &At<'_>) -> Result<f64, ReadError> {
    json.as_f64().ok_or_else(|| at.shape("number"))
}

/// Reads an object id: a whole number above zero.
pub(crate) fn as_object_id(json: &Json, at: &At<'_>) -> Result<ObjectId, ReadError> {
    json.as_u64()
        .and_then(ObjectId::from_raw)
        .ok_or_else(|| at.shape("object_id"))
}

/// The member `key` of `object` and its position. A missing member reads as JSON null.
pub(crate) fn member<'j, 'a>(
    object: &'j Map<String, Json>,
    key: &str,
    at: &At<'a>,
) -> (&'j Json, At<'a>) {
    (object.get(key).unwrap_or(&ABSENT), at.key(key))
}

/// Why a value cannot be written as JSON.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Unwritable {
    /// A number or a point coordinate is NaN or infinite.
    NonFinite,
    /// A path is not valid Unicode.
    NonUtf8Path,
}

/// A finite number as JSON.
pub(crate) fn number(value: f64) -> Result<Json, Unwritable> {
    Number::from_f64(value)
        .map(Json::Number)
        .ok_or(Unwritable::NonFinite)
}

/// The JSON form of `value`. `blob_name` returns the entry name a blob's bytes are stored under.
pub(crate) fn value_to_json(
    value: &Value,
    blob_name: &mut dyn FnMut(&Blob) -> String,
) -> Result<Json, Unwritable> {
    Ok(match value {
        Value::Bool(flag) => json!({ "bool": flag }),
        Value::Int(int) => json!({ "int": int }),
        Value::Number { value, unit } => {
            let key = match unit {
                Unit::Dimensionless => "number",
                Unit::Millimetre => "mm",
                Unit::Radian => "rad",
                Unit::NewtonPerMetre => "n_per_m",
                Unit::Newton => "n",
            };
            json!({ key: number(*value)? })
        }
        Value::Text(text) => json!({ "text": text }),
        Value::Choice(id) => json!({ "choice": id }),
        Value::Point(point) => json!({ "point_mm": [number(point.x)?, number(point.y)?] }),
        Value::Point3(point) => {
            json!({ "point3_mm": [number(point.x)?, number(point.y)?, number(point.z)?] })
        }
        Value::Rotation(angles) => {
            json!({ "rotation_rad": [number(angles.x)?, number(angles.y)?, number(angles.z)?] })
        }
        Value::Ref(target) => json!({ "ref": target.map(ObjectId::raw) }),
        Value::RefList(targets) => {
            json!({ "refs": targets.iter().map(|id| id.raw()).collect::<Vec<_>>() })
        }
        Value::Path(path) => json!({ "path": path.to_str().ok_or(Unwritable::NonUtf8Path)? }),
        Value::Blob(blob) => json!({ "blob": blob_name(blob) }),
        Value::List(items) => {
            let encoded = items
                .iter()
                .map(|item| value_to_json(item, blob_name))
                .collect::<Result<Vec<_>, _>>()?;
            json!({ "list": encoded })
        }
    })
}

impl Value {
    /// The JSON form of this value, the one-key object the native format stores, such as
    /// `{"mm": 25.0}`. A blob is written as its byte count, `{"blob": "12 bytes"}`, and cannot be
    /// read back. A number that is not finite or a path that is not Unicode gives `null`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Value;
    ///
    /// assert_eq!(Value::mm(25.0).to_json(), serde_json::json!({ "mm": 25.0 }));
    /// ```
    pub fn to_json(&self) -> Json {
        let mut count_bytes = |blob: &Blob| format!("{} bytes", blob.bytes().len());
        value_to_json(self, &mut count_bytes).unwrap_or(Json::Null)
    }

    /// Reads a value from its one-key JSON form. A blob cannot be read, since its bytes live in a
    /// container entry. A fault is located by JSON pointer under the entry name `value`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Value;
    ///
    /// let value = Value::from_json(&serde_json::json!({ "mm": 25.0 })).unwrap();
    /// assert_eq!(value, Value::mm(25.0));
    /// assert!(Value::from_json(&serde_json::json!({ "blob": "12 bytes" })).is_err());
    /// ```
    pub fn from_json(json: &Json) -> Result<Value, ReadError> {
        let entries = BTreeMap::new();
        let mut blobs = BlobReader::new(&entries);
        value_from_json(json, &At::root("value"), &mut blobs)
    }
}

/// The blobs of a container being written, in first-seen order, each with its entry name.
#[derive(Debug, Default)]
pub(crate) struct BlobBook {
    /// Every blob given a name so far, in the order the names were given.
    written: Vec<(Blob, String)>,
}

impl BlobBook {
    /// The number of blobs named so far. A blob named later sits at or after this position.
    pub(crate) fn mark(&self) -> usize {
        self.written.len()
    }

    /// The entry name of `blob`.
    ///
    /// A blob that shares its allocation with one named at or after the position `from` reuses
    /// that name, so shared bytes are stored once. Any other blob gets the next free number in
    /// `folder`, starting at zero.
    pub(crate) fn name_in(&mut self, blob: &Blob, folder: &str, from: usize) -> String {
        let mut known = self.written.iter().skip(from);
        if let Some((_, name)) = known.find(|(written, _)| written.shares_allocation(blob)) {
            return name.clone();
        }
        let prefix = format!("{folder}/");
        let number = self
            .written
            .iter()
            .filter(|(_, name)| name.starts_with(&prefix))
            .count();
        let name = format!("{prefix}{number}.bin");
        self.written.push((blob.clone(), name.clone()));
        name
    }

    /// The entry names given at or after the position `from`, in the order given.
    pub(crate) fn names_from(&self, from: usize) -> Vec<&str> {
        let named = self.written.iter().skip(from);
        named.map(|(_, name)| name.as_str()).collect()
    }

    /// The blob entries as names and bytes: the ones named before the position `split`, then the
    /// ones named at or after it. Each list is sorted by name.
    pub(crate) fn into_entries(self, split: usize) -> [Vec<(String, Vec<u8>)>; 2] {
        let mut early: Vec<_> = self
            .written
            .into_iter()
            .map(|(blob, name)| (name, blob.bytes().to_vec()))
            .collect();
        let mut late = early.split_off(split.min(early.len()));
        early.sort_by(|a, b| a.0.cmp(&b.0));
        late.sort_by(|a, b| a.0.cmp(&b.0));
        [early, late]
    }
}

/// The blobs of a container being read, by entry name.
///
/// Each entry becomes one `Blob`, shared by every value that names it, so values that share bytes
/// in the file share them in memory and are written once again on the next save.
///
/// A value may name only the entries of the list set with `allow`: a section's values the blobs
/// the manifest lists for that section, and the history's values every listed blob.
#[derive(Debug)]
pub(crate) struct BlobReader<'e> {
    /// Every entry of the container, by name.
    entries: &'e BTreeMap<String, Vec<u8>>,
    /// The blobs handed out so far, by entry name.
    cache: BTreeMap<String, Blob>,
    /// The entry names the values being read may name.
    allowed: BTreeSet<String>,
}

/// Why a blob reference cannot be followed.
#[derive(Debug, Clone, Copy)]
enum BlobFault {
    /// The name is not in the list the value may use.
    OutsideList,
    /// The name is listed and the container has no such entry.
    Missing,
}

impl<'e> BlobReader<'e> {
    /// A reader over the container's entries that allows no name yet.
    pub(crate) fn new(entries: &'e BTreeMap<String, Vec<u8>>) -> BlobReader<'e> {
        BlobReader {
            entries,
            cache: BTreeMap::new(),
            allowed: BTreeSet::new(),
        }
    }

    /// Sets the entry names the values read from here on may name.
    pub(crate) fn allow<'n>(&mut self, names: impl IntoIterator<Item = &'n String>) {
        self.allowed = names.into_iter().cloned().collect();
    }

    /// The blob stored in the entry `name`.
    fn get(&mut self, name: &str) -> Result<Blob, BlobFault> {
        if !self.allowed.contains(name) {
            return Err(BlobFault::OutsideList);
        }
        if let Some(blob) = self.cache.get(name) {
            return Ok(blob.clone());
        }
        let bytes = self.entries.get(name).ok_or(BlobFault::Missing)?;
        let blob = Blob::new(bytes.clone());
        self.cache.insert(name.to_owned(), blob.clone());
        Ok(blob)
    }
}

/// Reads three numbers from `inner`; a shape error naming `expected` at `at` when it is not an
/// array of exactly three numbers.
pub(crate) fn vec3_in(
    inner: &Json,
    at: &At<'_>,
    expected: &'static str,
) -> Result<DVec3, ReadError> {
    match inner.as_array().map(Vec::as_slice) {
        Some([x, y, z]) => match (x.as_f64(), y.as_f64(), z.as_f64()) {
            (Some(x), Some(y), Some(z)) => Ok(DVec3::new(x, y, z)),
            _ => Err(at.shape(expected)),
        },
        _ => Err(at.shape(expected)),
    }
}

/// Reads a value from its one-key JSON form.
pub(crate) fn value_from_json(
    json: &Json,
    at: &At<'_>,
    blobs: &mut BlobReader<'_>,
) -> Result<Value, ReadError> {
    let form = json.as_object().filter(|form| form.len() == 1);
    let Some((key, inner)) = form.and_then(|form| form.iter().next()) else {
        return Err(at.shape("value"));
    };
    let inner_at = at.key(key);
    let number_in = |unit| as_f64(inner, &inner_at).map(|value| Value::Number { value, unit });
    Ok(match key.as_str() {
        "bool" => Value::Bool(inner.as_bool().ok_or_else(|| inner_at.shape("bool"))?),
        "int" => Value::Int(inner.as_i64().ok_or_else(|| inner_at.shape("integer"))?),
        "number" => number_in(Unit::Dimensionless)?,
        "mm" => number_in(Unit::Millimetre)?,
        "rad" => number_in(Unit::Radian)?,
        "n_per_m" => number_in(Unit::NewtonPerMetre)?,
        "n" => number_in(Unit::Newton)?,
        "text" => Value::Text(as_str(inner, &inner_at)?.to_owned()),
        "choice" => Value::Choice(as_str(inner, &inner_at)?.to_owned()),
        "point_mm" => match inner.as_array().map(Vec::as_slice) {
            Some([x, y]) => Value::Point(DVec2::new(
                as_f64(x, &inner_at.index(0))?,
                as_f64(y, &inner_at.index(1))?,
            )),
            _ => return Err(inner_at.shape("point")),
        },
        "point3_mm" => Value::Point3(vec3_in(inner, &inner_at, "point3")?),
        "rotation_rad" => Value::Rotation(vec3_in(inner, &inner_at, "rotation")?),
        "ref" if inner.is_null() => Value::Ref(None),
        "ref" => Value::Ref(Some(as_object_id(inner, &inner_at)?)),
        "refs" => Value::RefList(
            as_array(inner, &inner_at)?
                .iter()
                .enumerate()
                .map(|(index, id)| as_object_id(id, &inner_at.index(index)))
                .collect::<Result<_, _>>()?,
        ),
        "list" => Value::List(
            as_array(inner, &inner_at)?
                .iter()
                .enumerate()
                .map(|(index, item)| value_from_json(item, &inner_at.index(index), blobs))
                .collect::<Result<_, _>>()?,
        ),
        "path" => Value::Path(as_str(inner, &inner_at)?.into()),
        "blob" => {
            let name = as_str(inner, &inner_at)?;
            Value::Blob(blobs.get(name).map_err(|fault| match fault {
                BlobFault::OutsideList => at.error(ReadErrorKind::BlobOutsideList),
                BlobFault::Missing => Location::entry(name).error(ReadErrorKind::MissingEntry),
            })?)
        }
        _ => return Err(at.shape("value")),
    })
}
