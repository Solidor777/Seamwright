// SPDX-License-Identifier: GPL-3.0-only
//! The `seamwright` executable: the desktop application.

use seamwright_ui::{AppDirs, ShellConfig, ShellError};

/// Process entry point. Finds the per-user folders, opens the window and runs the application
/// until the user quits. An error is reported by the process and ends it with failure.
fn main() -> Result<(), ShellError> {
    let dirs = AppDirs::resolve().map_err(ShellError::Dirs)?;
    seamwright_ui::run(ShellConfig::new(dirs))
}
