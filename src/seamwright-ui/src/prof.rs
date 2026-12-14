// SPDX-License-Identifier: GPL-3.0-only
//! The interface crate's timer group, and the scope of each built-in panel.

use seamwright_cmd::PanelId;
use seamwright_cmd::builtin::PANEL_OBJECTS;
use seamwright_prof::{ScopeGuard, Site};

use crate::canvas::{PANEL_CANVAS, PANEL_TRANSFORM};
use crate::shell_mod::{PANEL_DOCUMENT, PANEL_PROPERTIES};
use crate::view3d::PANEL_VIEW3D;

seamwright_prof::group!(pub(crate) UI, "ui");

pub(crate) use seamwright_render::RENDER;

/// The scope site of each built-in panel, by panel id. A scope's name is fixed text, so the
/// panels a build knows are listed here. The names start with `panel_draw.` and not `panel.`:
/// `panel.` followed by a panel id is the key of the panel's title in the interface strings,
/// and a scope name is text no shipping build holds.
static PANELS: [(&str, Site); 6] = [
    (PANEL_DOCUMENT, Site::new("panel_draw.shell.document")),
    (PANEL_PROPERTIES, Site::new("panel_draw.shell.properties")),
    (PANEL_CANVAS, Site::new("panel_draw.canvas.pattern")),
    (PANEL_TRANSFORM, Site::new("panel_draw.canvas.transform")),
    (PANEL_OBJECTS, Site::new("panel_draw.scene.objects")),
    (PANEL_VIEW3D, Site::new("panel_draw.view3d.main")),
];

/// The scope site of every panel `PANELS` does not list: a mod's panel.
static OTHER_PANEL: Site = Site::new("panel_draw.other");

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
