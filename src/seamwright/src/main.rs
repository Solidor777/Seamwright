// SPDX-License-Identifier: GPL-3.0-only
//! The `seamwright` executable: the desktop application.
// A release build on Windows opens no console window. The log file receives the error `run`
// returns, `tracing` events, `log` crate records from the toolkits, and panics. The attribute does
// nothing on macOS and Linux, and debug builds keep the console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dialogs;
mod logging;

use std::process::ExitCode;

use seamwright_mcp::McpServer;
use seamwright_ui::{AppDirs, ShellConfig};

use crate::dialogs::NativeFileDialogs;

/// Process entry point. Finds the per-user folders, starts the log, opens the window and runs the
/// application until the user quits. An error is logged and ends the process with failure.
fn main() -> ExitCode {
    let dirs = AppDirs::resolve();
    logging::init(dirs.as_ref().ok().map(|dirs| dirs.data.as_path()));
    let dirs = match dirs {
        Ok(dirs) => dirs,
        Err(error) => {
            tracing::error!("the per-user folders could not be found: {error}");
            return ExitCode::FAILURE;
        }
    };
    let config = ShellConfig::new(dirs)
        .with_file_dialogs(Box::new(NativeFileDialogs))
        .with_remote_server(Box::new(McpServer::new()));
    match seamwright_ui::run(config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("the application failed: {error}");
            ExitCode::FAILURE
        }
    }
}
