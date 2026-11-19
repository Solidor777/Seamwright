// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the recent-files list.

use super::*;

/// The list is newest first, holds each path once and keeps at most `MAX_RECENT` paths.
#[test]
fn recent_files_are_newest_first_without_duplicates_and_capped() {
    let mut recent = RecentFiles::from_paths(Vec::new());
    for i in 0..12 {
        recent.add(PathBuf::from(format!("f{i}.seamwright")));
    }
    assert_eq!(recent.paths().len(), MAX_RECENT);
    assert_eq!(recent.paths()[0], PathBuf::from("f11.seamwright"));
    recent.add(PathBuf::from("f5.seamwright"));
    assert_eq!(recent.paths()[0], PathBuf::from("f5.seamwright"));
    let same = |p: &&PathBuf| p.as_path() == Path::new("f5.seamwright");
    assert_eq!(recent.paths().iter().filter(same).count(), 1);
    recent.remove(Path::new("f5.seamwright"));
    assert_eq!(recent.paths()[0], PathBuf::from("f11.seamwright"));
}
