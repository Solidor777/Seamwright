// SPDX-License-Identifier: GPL-3.0-only
//! The control layer's interface half: simulated mouse and keys, and the list of named controls.
//!
//! The requests and the channel are in `seamwright_cmd::control`; this module carries them out on
//! the interface thread, once per frame, through the toolkit's inspection plugin.

mod controls;
mod input;

#[cfg(test)]
mod tests;

pub(crate) use controls::{mark_panel, name_panel};
pub(crate) use input::{Driver, wake};
