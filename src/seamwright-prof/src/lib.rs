// SPDX-License-Identifier: GPL-3.0-only
//! Scope timers: named, nested scopes in declared groups, recorded per thread and per frame.
//!
//! The macros [`group!`], [`scope!`] and [`frame!`] are always available. With the `profile`
//! Cargo feature off, which is the default, every type of this crate has no size and every function
//! is empty: a scope does no work and keeps no data, and its name is text nothing reads. Every
//! group and scope name is built by the macros with [`NAME_TAG`] in front, so one search of a
//! binary for the tag shows whether any name is in it. With the feature on, scopes that run
//! inside a recording session are kept as spans, and the session returns them as a text profile
//! when it ends.
//!
//! Times are nanoseconds from the first use of the clock in the process. This crate depends on the
//! standard library only.

use std::path::PathBuf;

#[cfg(not(feature = "profile"))]
mod off;
#[cfg(feature = "profile")]
mod on;

#[cfg(not(feature = "profile"))]
pub use off::{
    Group, ScopeGuard, Session, Site, last_write_error, mark_frame, now_ns, record_track_span,
    set_gpu_timing, start, start_from_env, write_now,
};
#[cfg(feature = "profile")]
pub use on::{
    Group, ScopeGuard, Session, Site, last_write_error, mark_frame, now_ns, record_track_span,
    set_gpu_timing, start, start_from_env, write_now,
};

#[cfg(test)]
mod tests;

/// The text the macros put in front of every group and scope name. The program's code spells the
/// tag only here and in [`tagged!`], and reads it to check, build or strip a name, so a binary
/// that holds the tag holds a timer name. The recorder writes names without it.
///
/// # Examples
///
/// ```
/// use seamwright_prof::{NAME_TAG, tagged};
///
/// assert_eq!(tagged!("solver.step"), format!("{NAME_TAG}solver.step"));
/// ```
pub const NAME_TAG: &str = "seamwright-timer:";

/// Whether `name` starts with `NAME_TAG`.
const fn is_tagged(name: &str) -> bool {
    let tag = NAME_TAG.as_bytes();
    let bytes = name.as_bytes();
    if bytes.len() < tag.len() {
        return false;
    }
    let mut at = 0;
    while at < tag.len() {
        if bytes[at] != tag[at] {
            return false;
        }
        at += 1;
    }
    true
}

/// Whether this build records: true with the `profile` feature, false without it.
///
/// # Examples
///
/// ```
/// let session = seamwright_prof::start(seamwright_prof::SessionConfig::default());
/// assert_eq!(session.finish().is_some(), seamwright_prof::ENABLED);
/// ```
pub const ENABLED: bool = cfg!(feature = "profile");

/// The number of the profile file format, written in the file's first line.
///
/// # Examples
///
/// ```
/// assert_eq!(seamwright_prof::FORMAT_VERSION, 1);
/// ```
pub const FORMAT_VERSION: u32 = 1;

/// The span budget of a session that names none: the most spans kept in memory before the spans
/// of the fastest finished frames are folded into the totals and dropped.
///
/// 2,000,000 is the smallest round number that holds two minutes of a window that simulates with
/// every group recorded: a draped 500 mm piece measures 13,000 spans a second at its busiest,
/// which is 1,560,000 spans in two minutes. A span takes 24 bytes, so a full budget is 48 MB.
///
/// # Examples
///
/// ```
/// let config = seamwright_prof::SessionConfig::default();
/// assert_eq!(config.span_budget, seamwright_prof::DEFAULT_SPAN_BUDGET);
/// ```
pub const DEFAULT_SPAN_BUDGET: usize = 2_000_000;

/// Whether GPU time is measured, as the second line of a profile states it.
///
/// # Examples
///
/// ```
/// use seamwright_prof::GpuTiming;
///
/// seamwright_prof::set_gpu_timing(GpuTiming::Unavailable);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuTiming {
    /// Nothing measures GPU time: no window with a GPU device is open.
    No,
    /// GPU scopes are measured.
    Yes,
    /// The GPU device cannot write a timestamp inside a render pass.
    Unavailable,
}

/// What a recording session records and where it writes.
///
/// # Examples
///
/// ```
/// use seamwright_prof::SessionConfig;
///
/// let config = SessionConfig {
///     groups: Some(vec!["sim".to_owned()]),
///     ..SessionConfig::default()
/// };
/// assert!(config.output.is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionConfig {
    /// The names of the groups to record; `None` records every group.
    pub groups: Option<Vec<String>>,
    /// The file the profile is written to when the session ends; `None` writes no file.
    pub output: Option<PathBuf>,
    /// The most spans kept in memory.
    pub span_budget: usize,
}

impl Default for SessionConfig {
    /// Every group, no file, and `DEFAULT_SPAN_BUDGET`.
    fn default() -> SessionConfig {
        SessionConfig {
            groups: None,
            output: None,
            span_budget: DEFAULT_SPAN_BUDGET,
        }
    }
}

/// Declares a timer group: `group!(pub SIM, "sim")` makes a static `SIM` that scopes name.
///
/// A group's name is fixed text in lower case with no white space. A session records a group when
/// its configuration lists the name, or lists no names at all.
///
/// # Examples
///
/// ```
/// seamwright_prof::group!(pub SIM, "sim");
///
/// fn step() {
///     seamwright_prof::scope!(SIM, "solver.step");
/// }
/// step();
/// ```
#[macro_export]
macro_rules! group {
    ($vis:vis $ident:ident, $name:literal) => {
        #[doc = concat!("The `", $name, "` timer group.")]
        $vis static $ident: $crate::Group = $crate::Group::new($crate::tagged!($name));
    };
}

/// Times the rest of the enclosing block as one span named `$name` in the group `$group`.
///
/// Scopes nest: a scope opened while another is open on the same thread is recorded one level
/// below it. The name is fixed text in lower case with no white space.
///
/// # Examples
///
/// ```
/// seamwright_prof::group!(SIM, "sim");
///
/// fn assemble() {
///     seamwright_prof::scope!(SIM, "assemble");
///     {
///         seamwright_prof::scope!(SIM, "assemble.membrane");
///     }
/// }
/// assemble();
/// ```
#[macro_export]
macro_rules! scope {
    ($group:expr, $name:literal) => {
        let _scope_guard = {
            #[doc = concat!("The `", $name, "` scope.")]
            static SITE: $crate::Site = $crate::site!($name);
            $crate::ScopeGuard::enter(&$group, &SITE)
        };
    };
}

/// The site of a scope named `$name`, for a static that is declared apart from its scope: a
/// span measured elsewhere, or a scope picked at run time from a table. The name is fixed text in
/// lower case with no white space.
///
/// # Examples
///
/// ```
/// seamwright_prof::group!(GPU, "gpu");
/// static CLOTH: seamwright_prof::Site = seamwright_prof::site!("view3d.cloth");
/// seamwright_prof::record_track_span("gpu", &GPU, &CLOTH, 0, seamwright_prof::now_ns(), 1_000);
/// ```
#[macro_export]
macro_rules! site {
    ($name:literal) => {
        $crate::Site::new($crate::tagged!($name))
    };
}

/// The name `$name` with `NAME_TAG` in front, as `Group::new` and `Site::new` take it.
///
/// # Examples
///
/// ```
/// assert!(seamwright_prof::tagged!("sim").ends_with("sim"));
/// ```
#[macro_export]
macro_rules! tagged {
    ($name:literal) => {
        concat!("seamwright-timer:", $name)
    };
}

/// Marks the start of a frame on the calling thread. A frame runs to the next mark.
///
/// # Examples
///
/// ```
/// seamwright_prof::frame!();
/// ```
#[macro_export]
macro_rules! frame {
    () => {
        $crate::mark_frame()
    };
}
