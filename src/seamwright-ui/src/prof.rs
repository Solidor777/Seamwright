// SPDX-License-Identifier: GPL-3.0-only
//! The interface crate's timer groups, and the scope of each built-in panel.

use seamwright_cmd::PanelId;
use seamwright_cmd::builtin::PANEL_OBJECTS;
use seamwright_prof::{ScopeGuard, Site};

use crate::canvas::{PANEL_CANVAS, PANEL_TRANSFORM};
use crate::shell_mod::{PANEL_DOCUMENT, PANEL_PROPERTIES};
use crate::view3d::PANEL_VIEW3D;

seamwright_prof::group!(pub(crate) UI, "ui");

#[cfg(feature = "profile")]
seamwright_prof::group!(pub(crate) TOOLKIT, "toolkit");

pub(crate) use seamwright_render::RENDER;

/// The scope site of each built-in panel, by panel id. A scope's name is fixed text, so the
/// panels a build knows are listed here.
static PANELS: [(&str, Site); 6] = [
    (
        PANEL_DOCUMENT,
        seamwright_prof::site!("panel_draw.shell.document"),
    ),
    (
        PANEL_PROPERTIES,
        seamwright_prof::site!("panel_draw.shell.properties"),
    ),
    (
        PANEL_CANVAS,
        seamwright_prof::site!("panel_draw.canvas.pattern"),
    ),
    (
        PANEL_TRANSFORM,
        seamwright_prof::site!("panel_draw.canvas.transform"),
    ),
    (
        PANEL_OBJECTS,
        seamwright_prof::site!("panel_draw.scene.objects"),
    ),
    (
        PANEL_VIEW3D,
        seamwright_prof::site!("panel_draw.view3d.main"),
    ),
];

/// The scope site of every panel `PANELS` does not list: a mod's panel.
static OTHER_PANEL: Site = seamwright_prof::site!("panel_draw.other");

/// Opens the scope of drawing `panel`. The panel's site is looked up only while the running
/// session records the interface group, so a build without timers does no work here.
pub(crate) fn panel_scope(panel: &PanelId) -> ScopeGuard {
    if !UI.recorded() {
        return ScopeGuard::enter(&UI, &OTHER_PANEL);
    }
    let id = panel.to_string();
    let site = PANELS
        .iter()
        .find(|(known, _)| *known == id)
        .map_or(&OTHER_PANEL, |(_, site)| site);
    ScopeGuard::enter(&UI, site)
}
