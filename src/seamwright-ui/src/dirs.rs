// SPDX-License-Identifier: GPL-3.0-only
//! The per-user folders: where the program keeps its settings and its data.
//!
//! The folders are resolved from environment variables by each platform's convention. On Linux
//! that is the XDG Base Directory Specification, which says a relative path in one of its
//! variables is invalid and is ignored.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use seamwright_cmd::Platform;

#[cfg(test)]
mod tests;

/// The folder name on Windows and macOS.
const FOLDER: &str = "Seamwright";

/// The folder name on Linux, where per-user folders are lower-case by convention.
const FOLDER_LINUX: &str = "seamwright";

/// Why the per-user folders could not be resolved.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::Platform;
/// use seamwright_ui::{AppDirs, DirsError};
///
/// let none = AppDirs::from_env(Platform::Linux, |_name| None);
/// assert_eq!(none, Err(DirsError::Missing("HOME")));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DirsError {
    /// A needed environment variable is unset, empty or not an absolute path. The field is the
    /// variable's name.
    #[error("the environment variable `{0}` does not hold an absolute path")]
    Missing(&'static str),
}

/// The per-user folders of the program.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use seamwright_ui::AppDirs;
///
/// let dirs = AppDirs::at(Path::new("portable"));
/// assert_eq!(dirs.config, Path::new("portable").join("config"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppDirs {
    /// The folder of settings the user chose: preferences and layouts.
    pub config: PathBuf,
    /// The folder of data the program keeps for itself: the session, recent files and recovery
    /// copies.
    pub data: PathBuf,
}

impl AppDirs {
    /// The folders for the platform the program runs on, from the process environment.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::AppDirs;
    ///
    /// if let Ok(dirs) = AppDirs::resolve() {
    ///     assert!(dirs.config.is_absolute());
    ///     assert!(dirs.data.is_absolute());
    /// }
    /// ```
    pub fn resolve() -> Result<AppDirs, DirsError> {
        AppDirs::from_env(Platform::current(), |name| std::env::var_os(name))
    }

    /// The folders for `platform`, reading environment variables through `var`.
    ///
    /// - Windows: the config folder is `Seamwright` under `APPDATA`, which roams with the user,
    ///   and the data folder is `Seamwright` under `LOCALAPPDATA`, which stays on the machine.
    /// - macOS: both are `Library/Application Support/Seamwright` under `HOME`.
    /// - Linux: the config folder is `seamwright` under `XDG_CONFIG_HOME`, else under
    ///   `HOME/.config`; the data folder is `seamwright` under `XDG_DATA_HOME`, else under
    ///   `HOME/.local/share`.
    ///
    /// A variable that is unset, empty or not an absolute path counts as missing. The error
    /// names the first variable that was needed and missing.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// use seamwright_cmd::Platform;
    /// use seamwright_ui::AppDirs;
    ///
    /// let home = std::env::current_dir().unwrap();
    /// let var = |name: &str| (name == "HOME").then(|| OsString::from(&home));
    /// let dirs = AppDirs::from_env(Platform::Linux, var).unwrap();
    /// assert_eq!(dirs.config, home.join(".config").join("seamwright"));
    /// assert_eq!(dirs.data, home.join(".local").join("share").join("seamwright"));
    /// ```
    pub fn from_env(
        platform: Platform,
        var: impl Fn(&str) -> Option<OsString>,
    ) -> Result<AppDirs, DirsError> {
        let absolute = |name: &str| {
            let path = PathBuf::from(var(name)?);
            path.is_absolute().then_some(path)
        };
        let needed = |name: &'static str| absolute(name).ok_or(DirsError::Missing(name));
        match platform {
            Platform::Windows => Ok(AppDirs {
                config: needed("APPDATA")?.join(FOLDER),
                data: needed("LOCALAPPDATA")?.join(FOLDER),
            }),
            Platform::MacOs => {
                let support = needed("HOME")?
                    .join("Library")
                    .join("Application Support")
                    .join(FOLDER);
                Ok(AppDirs {
                    config: support.clone(),
                    data: support,
                })
            }
            Platform::Linux => {
                let config = match absolute("XDG_CONFIG_HOME") {
                    Some(config) => config,
                    None => needed("HOME")?.join(".config"),
                };
                let data = match absolute("XDG_DATA_HOME") {
                    Some(data) => data,
                    None => needed("HOME")?.join(".local").join("share"),
                };
                Ok(AppDirs {
                    config: config.join(FOLDER_LINUX),
                    data: data.join(FOLDER_LINUX),
                })
            }
        }
    }

    /// Both folders under `root`: `root/config` and `root/data`.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use seamwright_ui::AppDirs;
    ///
    /// let dirs = AppDirs::at(Path::new("portable"));
    /// assert_eq!(dirs.data, Path::new("portable").join("data"));
    /// ```
    pub fn at(root: &Path) -> AppDirs {
        AppDirs {
            config: root.join("config"),
            data: root.join("data"),
        }
    }
}
