// SPDX-License-Identifier: GPL-3.0-only
//! The front end: the application shell, docking, panels and the hosts of the canvas and the view.
//!
//! This is the only library crate allowed to depend on the interface toolkit; the engine crates
//! run headless. It may depend on every other library crate of the workspace.

mod app;
mod arithmetic;
mod builtin_tree;
mod button_row;
mod canvas;
mod clipboard;
mod control;
mod dirs;
mod dock;
mod document_area;
mod editors;
#[cfg(test)]
mod fixtures;
mod frame_pacer;
mod generic_panel;
mod gpu;
mod icons;
mod invoke;
mod labels;
mod menu;
mod menu_skeleton;
mod navigation;
mod object_list;
mod palette;
mod panel_context;
mod prefs;
mod prefs_window;
mod prof;
mod properties;
mod property_heading;
mod recovery_ui;
mod scene_ui_mod;
pub mod sections;
mod settings_file;
mod shell_mod;
mod shell_ui_mod;
mod shortcuts;
mod slots;
mod status;
mod strings;
mod theme;
mod tool_bar;
#[cfg(feature = "profile")]
mod toolkit_timers;
mod top_bar;
mod ui_registry;
mod unit_overrides;
mod units;
mod view3d;
mod view_mod;

pub use app::{ShellApp, ShellConfig, ShellError, run};
pub use dirs::{AppDirs, DirsError};
pub use editors::{EditorEnv, FieldValue, ParamChange, ParamEdit, param_field};
pub use icons::Icon;
pub use invoke::{FileDialogs, PendingPick, PickReply};
pub use navigation::{DragGesture, NavAction, NavigationMap, PointerButton, WheelAction};
pub use panel_context::PanelContext;
pub use prefs::{AutosaveTarget, KeymapOverrides, Preferences, RemotePreferences, ThemeChoice};
pub use strings::{SchemaOwner, StringTable, Strings, StringsError, Text, builtin_tables};
#[cfg(feature = "profile")]
pub use toolkit_timers::{is_toolkit_timer, toolkit_timers};
pub use top_bar::{BarEntries, BarEntriesFn, BarEntry, BarGroup, BarItem};
pub use ui_registry::{
    KindDetails, Menu, MenuPlace, MenuSection, PanelEdge, PanelView, PanelViewFactory, UiMod,
    UiRegistrar, UiRegistry, UiRegistryError,
};
pub use units::{AngleUnit, DisplayUnits, LengthUnit};
