// SPDX-License-Identifier: GPL-3.0-only
//! Tests that drive the whole shell through its accessibility tree, split by subject.

mod accessibility;
mod autosave;
mod camera_controls;
mod cloth_solver;
mod context_menus;
mod drape;
mod drape_exit;
mod exit;
mod exit_cases;
mod key_panel;
mod layouts;
mod lifecycle;
mod menu_size;
mod menu_tree;
mod menus;
mod primitives;
#[cfg(feature = "profile")]
mod profile;
mod remote;
mod sewing_exit;
mod skirt_exit;
mod startup;
mod suggest;
mod tips;
mod toolbar;
mod views_exit;
