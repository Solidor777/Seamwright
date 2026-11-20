// SPDX-License-Identifier: GPL-3.0-only
//! The system open and save pickers.

use std::path::PathBuf;

use rfd::FileDialog;
use seamwright_ui::FileDialogs;

/// The file pickers of the operating system, opened through `rfd`'s blocking dialog.
///
/// # Examples
///
/// ```no_run
/// use seamwright_ui::FileDialogs;
///
/// let picked = NativeFileDialogs.pick_open("Open", &["seamwright".to_owned()]);
/// if let Some(path) = picked {
///     assert!(path.extension().is_some());
/// }
/// ```
pub struct NativeFileDialogs;

/// A dialog titled `title` that offers one filter holding `extensions`, named with the extensions
/// joined by `, `. Without extensions it offers every file.
fn dialog(title: &str, extensions: &[String]) -> FileDialog {
    let dialog = FileDialog::new().set_title(title);
    if extensions.is_empty() {
        return dialog;
    }
    dialog.add_filter(extensions.join(", "), extensions)
}

impl FileDialogs for NativeFileDialogs {
    /// Opens the system open picker and blocks until the user answers.
    fn pick_open(&self, title: &str, extensions: &[String]) -> Option<PathBuf> {
        dialog(title, extensions).pick_file()
    }

    /// Opens the system save picker, starting with `suggested_name`, and blocks until the user
    /// answers.
    fn pick_save(
        &self,
        title: &str,
        extensions: &[String],
        suggested_name: &str,
    ) -> Option<PathBuf> {
        dialog(title, extensions)
            .set_file_name(suggested_name)
            .save_file()
    }
}
