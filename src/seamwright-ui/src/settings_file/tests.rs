// SPDX-License-Identifier: GPL-3.0-only
//! Tests for settings files: the round trip, and files that must never be overwritten.

use super::*;
use crate::fixtures::scratch_dir;

/// A saved body loads back, the parent folders are made, and no temporary file is left.
#[test]
fn saved_settings_load_back_and_a_missing_file_is_writable() {
    let scratch = scratch_dir();
    let path = scratch.join("nested").join("settings.json");
    let mut file = SettingsFile::new(path.clone(), "seamwright-test");
    assert!(matches!(file.load(|_| Ok(())), SettingsLoad::Missing));
    assert!(file.is_writable());
    let body = serde_json::json!({ "colour": "red" })
        .as_object()
        .unwrap()
        .clone();
    assert!(file.save(body).unwrap());
    let loaded = file.load(|m| {
        let colour = m.get("colour").and_then(|v| v.as_str());
        colour.map(str::to_string).ok_or("colour".to_string())
    });
    assert!(matches!(loaded, SettingsLoad::Loaded(ref c) if c == "red"));
    let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["settings.json"]);
    assert_eq!(file.path(), path);
}

/// A file that is not JSON, not an object, of a newer version, of another format or too large
/// is unusable, and a save after that leaves its bytes as they are.
#[test]
fn unreadable_file_is_kept_and_never_overwritten() {
    let cases: Vec<Vec<u8>> = vec![
        b"{not json".to_vec(),
        br#"["a list"]"#.to_vec(),
        br#"{"format":"seamwright-test","version":2}"#.to_vec(),
        br#"{"format":"seamwright-test","version":0}"#.to_vec(),
        br#"{"format":"other","version":1}"#.to_vec(),
        vec![b' '; usize::try_from(MAX_SETTINGS_BYTES + 1).unwrap()],
    ];
    for bytes in cases {
        let scratch = scratch_dir();
        let path = scratch.join("settings.json");
        std::fs::write(&path, &bytes).unwrap();
        let mut file = SettingsFile::new(path.clone(), "seamwright-test");
        assert!(matches!(
            file.load(|_| Ok(())),
            SettingsLoad::Unusable { .. }
        ));
        assert!(!file.is_writable());
        assert!(!file.save(serde_json::Map::new()).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

/// A body the caller's parser refuses makes the file unusable, with the parser's message.
#[test]
fn a_body_the_parser_refuses_makes_the_file_unusable() {
    let scratch = scratch_dir();
    let path = scratch.join("settings.json");
    std::fs::write(
        &path,
        br#"{"format":"seamwright-test","version":1,"colour":5}"#,
    )
    .unwrap();
    let mut file = SettingsFile::new(path, "seamwright-test");
    assert!(matches!(
        file.load(|_| Err::<(), _>("colour".to_string())),
        SettingsLoad::Unusable { ref message } if message.contains("colour")
    ));
    assert!(!file.is_writable());
}
