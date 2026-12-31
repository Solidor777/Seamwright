// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the dock: the default layout, hiding panels, named layouts, the layouts file and
//! the panel focus.

use std::sync::Arc;

use seamwright_cmd::{DockSide, Mod, PanelContent, PanelDef, Registrar, RegistryError};

use super::*;
use crate::builtin_tables;
use crate::canvas::CanvasShared;
use crate::fixtures::{PadMod, ScratchDir, scratch_dir};
use seamwright_sim::SimControl;

use crate::shell_mod::{ShellBus, assemble_registry};
use crate::view3d::View3dShared;

/// A panel `id` labelled `label` on the side `default_dock`, with no content.
fn empty_panel(id: &str, label: &str, default_dock: DockSide) -> PanelDef {
    PanelDef {
        id: p(id),
        label: label.to_owned(),
        tip: String::new(),
        default_dock,
        build: Arc::new(|_session| PanelContent { items: Vec::new() }),
    }
}

/// A mod with a panel on the left and a panel at the bottom.
struct ExtraMod;

impl Mod for ExtraMod {
    fn namespace(&self) -> &str {
        "extra"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        registrar.panel(empty_panel("extra.tree", "Tree", DockSide::Left))?;
        registrar.panel(empty_panel("extra.log", "Log", DockSide::Bottom))
    }
}

/// A mod with a panel in the middle of the window.
struct CentreMod;

impl Mod for CentreMod {
    fn namespace(&self) -> &str {
        "centre"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        registrar.panel(empty_panel("centre.view", "Centre", DockSide::Center))
    }
}

/// The registry of the built-in mods, the shell mod, `PadMod` and then `extra`.
fn registry_with(extra: &[&dyn Mod]) -> Registry {
    let mut mods: Vec<&dyn Mod> = vec![&PadMod];
    mods.extend(extra);
    assemble_registry(
        &mods,
        &ShellBus::default(),
        &CanvasShared::default(),
        &View3dShared::default(),
        &SimControl::new(),
    )
    .unwrap()
    .0
}

/// The English strings.
fn english() -> Strings {
    Strings::new(builtin_tables().unwrap(), "en").unwrap()
}

/// The panel id `id`.
fn p(id: &str) -> PanelId {
    PanelId::parse(id).unwrap()
}

/// A dock over `registry` whose layouts file, in a new scratch folder, does not exist.
fn fresh_dock(registry: &Registry) -> Dock {
    let scratch = scratch_dir();
    Dock::load(scratch.join(LAYOUTS_FILE), registry, &english()).0
}

/// The layouts file `path` with `current` as its current layout and no named layouts.
fn write_layouts(path: &std::path::Path, current: &Json) {
    let file = serde_json::json!({
        "format": LAYOUTS_TAG,
        "version": 1,
        "current": current,
        "named": {},
    });
    std::fs::write(path, serde_json::to_vec(&file).unwrap()).unwrap();
}

/// The current layout of the file a fresh dock over `registry` saves, the file's path, and the
/// scratch folder that holds it, which the caller keeps for as long as it uses the file.
fn saved_default(registry: &Registry) -> (ScratchDir, std::path::PathBuf, Json) {
    let scratch = scratch_dir();
    let path = scratch.join(LAYOUTS_FILE);
    let (dock, _) = Dock::load(path.clone(), registry, &english());
    assert_eq!(dock.save(), Ok(true));
    let file: Json = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    (scratch, path, file["current"].clone())
}

/// The id of the first tile of `layout` that is a container, as the key of the tile map.
fn a_container_key(layout: &Json) -> String {
    let tiles = layout["tree"]["tiles"]["tiles"].as_object().unwrap();
    let container = tiles
        .iter()
        .find(|(_, tile)| tile.get("Container").is_some());
    container.unwrap().0.clone()
}

/// Left panels share one tab group, then the centre over the bottom panels, then the right
/// panels, each in registration order.
#[test]
fn the_default_layout_orders_panels_left_centre_bottom_right() {
    let registry = registry_with(&[&ExtraMod]);
    let dock = fresh_dock(&registry);
    assert_eq!(
        dock.visible_panels(),
        [
            p("scene.objects"),
            p("pad.notes"),
            p("extra.tree"),
            p("canvas.pattern"),
            p("view3d.main"),
            p("extra.log"),
            p("shell.properties"),
            p("canvas.transform")
        ]
    );
    assert!(dock.same_tab_group(&p("pad.notes"), &p("extra.tree")));
    assert!(!dock.same_tab_group(&p("pad.notes"), &p("shell.properties")));
}

/// The document host is in the layout only when no other panel asks for the centre.
#[test]
fn the_document_host_steps_aside_for_another_centre_panel() {
    let dock = fresh_dock(&registry_with(&[&CentreMod]));
    assert!(dock.visible_panels().contains(&p("centre.view")));
    assert!(!dock.visible_panels().contains(&p("shell.document")));
}

/// A hidden panel comes back where it was, and a centre panel cannot be hidden.
#[test]
fn toggling_hides_and_shows_a_panel_in_place() {
    let mut dock = fresh_dock(&registry_with(&[]));
    let before = dock.visible_panels();
    assert!(dock.toggle(&p("pad.notes")));
    assert!(!dock.is_visible(&p("pad.notes")));
    assert!(dock.toggle(&p("pad.notes")));
    assert_eq!(dock.visible_panels(), before);
    assert!(!dock.toggle(&p("canvas.pattern")));
    assert!(dock.is_visible(&p("canvas.pattern")));
    assert!(!dock.toggle(&p("ghost.panel")));
    assert_eq!(dock.visible_panels(), before);
}

/// A layout saved under a name comes back by that name, and an unknown name is refused.
#[test]
fn named_layouts_save_apply_and_reset() {
    let registry = registry_with(&[]);
    let mut dock = fresh_dock(&registry);
    let default = dock.visible_panels();
    dock.toggle(&p("pad.notes"));
    dock.save_named("Cutting");
    dock.reset(&registry);
    assert_eq!(dock.visible_panels(), default);
    assert_eq!(dock.use_named("Cutting", &registry), Ok(()));
    assert!(!dock.is_visible(&p("pad.notes")));
    assert_eq!(dock.names(), ["Cutting"]);
    assert_eq!(
        dock.use_named("Ghost", &registry),
        Err(LayoutProblem::Unknown)
    );
    assert!(!dock.is_visible(&p("pad.notes")));
}

/// The current layout and the named ones come back from the file.
#[test]
fn layouts_round_trip_through_the_file() {
    let registry = registry_with(&[]);
    let scratch = scratch_dir();
    let path = scratch.join(LAYOUTS_FILE);
    let (mut dock, messages) = Dock::load(path.clone(), &registry, &english());
    assert!(messages.is_empty());
    dock.toggle(&p("shell.properties"));
    dock.save_named("Fitting");
    assert_eq!(dock.save(), Ok(true));
    let (again, messages) = Dock::load(path, &registry, &english());
    assert!(messages.is_empty());
    assert_eq!(again.visible_panels(), dock.visible_panels());
    assert_eq!(again.names(), ["Fitting"]);
}

/// A file saved with other panels installed gives the default layout and one message, and its
/// named layouts are refused when used.
#[test]
fn a_layout_saved_for_other_panels_is_not_used() {
    let scratch = scratch_dir();
    let path = scratch.join(LAYOUTS_FILE);
    let (mut dock, _) = Dock::load(path.clone(), &registry_with(&[&ExtraMod]), &english());
    dock.save_named("Wide");
    dock.save().unwrap();
    let registry = registry_with(&[]);
    let (mut narrow, messages) = Dock::load(path, &registry, &english());
    assert_eq!(messages.len(), 1);
    assert_eq!(
        narrow.visible_panels(),
        fresh_dock(&registry).visible_panels()
    );
    assert_eq!(
        narrow.use_named("Wide", &registry),
        Err(LayoutProblem::Mismatch)
    );
    assert_eq!(narrow.save(), Ok(true));
}

/// A file whose current layout is not a layout gives the default, is named in a message, and
/// is never written.
#[test]
fn unusable_saved_layout_falls_back_to_default_and_keeps_the_file() {
    let registry = registry_with(&[]);
    let scratch = scratch_dir();
    let path = scratch.join(LAYOUTS_FILE);
    let bytes = br#"{"format":"seamwright-layouts","version":1,"current":7,"named":{}}"#;
    std::fs::write(&path, bytes).unwrap();
    let (mut dock, messages) = Dock::load(path.clone(), &registry, &english());
    assert!(
        messages.iter().any(|m| m.contains(LAYOUTS_FILE)),
        "{messages:?}"
    );
    assert_eq!(
        dock.visible_panels(),
        fresh_dock(&registry).visible_panels()
    );
    dock.save_named("Lost");
    assert_eq!(dock.save(), Ok(false));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

/// The load messages follow the language of the strings it is given.
#[test]
fn load_messages_follow_the_language_of_the_strings() {
    let registry = registry_with(&[]);
    let scratch = scratch_dir();
    let path = scratch.join(LAYOUTS_FILE);
    std::fs::write(&path, b"not json").unwrap();
    let mut tables = builtin_tables().unwrap();
    tables.push(
        crate::StringTable::parse(
            r#"{"language":"xx","name":"Test language","strings":{"status.settings_unusable":"Xunusable {file}"}}"#,
        )
        .unwrap(),
    );
    let mut strings = Strings::new(tables, "en").unwrap();
    assert!(strings.set_language("xx"));
    let (dock, messages) = Dock::load(path.clone(), &registry, &strings);
    assert_eq!(messages.len(), 1);
    assert!(messages[0].starts_with("Xunusable "), "{messages:?}");
    assert_eq!(dock.unusable_message(), Some(messages[0].as_str()));
}

/// A saved tree in which a container holds itself, or one that names a tile that does not
/// exist, is not used.
#[test]
fn a_saved_tree_that_loops_or_dangles_is_not_used() {
    let registry = registry_with(&[]);
    let default = fresh_dock(&registry).visible_panels();
    let (_scratch, path, good) = saved_default(&registry);
    let key = a_container_key(&good);
    let id: u64 = key.parse().unwrap();
    for bad_child in [id, 9_999] {
        let mut layout = good.clone();
        let container = &mut layout["tree"]["tiles"]["tiles"][&key]["Container"];
        let children = container
            .as_object_mut()
            .and_then(|kinds| kinds.values_mut().next())
            .and_then(|kind| kind["children"].as_array_mut())
            .unwrap();
        children.push(Json::from(bad_child));
        write_layouts(&path, &layout);
        let (dock, messages) = Dock::load(path.clone(), &registry, &english());
        assert_eq!(messages.len(), 1, "{bad_child}");
        assert_eq!(dock.visible_panels(), default);
    }
}

/// A hidden-panel list that names a centre panel or an unknown one hides nothing for it.
#[test]
fn the_hidden_list_of_a_file_hides_only_side_panels() {
    let registry = registry_with(&[]);
    let (_scratch, path, mut layout) = saved_default(&registry);
    layout["hidden"] = serde_json::json!(["canvas.pattern", "ghost.panel", "pad.notes"]);
    write_layouts(&path, &layout);
    let (dock, messages) = Dock::load(path, &registry, &english());
    assert!(messages.is_empty(), "{messages:?}");
    assert_eq!(
        dock.visible_panels(),
        [
            p("scene.objects"),
            p("canvas.pattern"),
            p("view3d.main"),
            p("shell.properties"),
            p("canvas.transform")
        ]
    );
}

/// The focus goes through the visible panels in layout order, wraps round, and passes over a
/// hidden panel.
#[test]
fn focus_moves_through_visible_panels_in_order() {
    let mut dock = fresh_dock(&registry_with(&[]));
    assert_eq!(dock.focused(), None);
    let mut seen = Vec::new();
    for _ in 0..7 {
        dock.focus_next();
        seen.push(dock.focused().cloned().unwrap());
    }
    assert_eq!(
        seen,
        [
            p("scene.objects"),
            p("pad.notes"),
            p("canvas.pattern"),
            p("view3d.main"),
            p("shell.properties"),
            p("canvas.transform"),
            p("scene.objects")
        ]
    );
    dock.focus_next();
    assert_eq!(dock.focused(), Some(&p("pad.notes")));
    dock.toggle(&p("shell.properties"));
    dock.toggle(&p("canvas.transform"));
    dock.focus_next();
    assert_eq!(dock.focused(), Some(&p("canvas.pattern")));
    dock.focus_next();
    assert_eq!(dock.focused(), Some(&p("view3d.main")));
    dock.focus_next();
    assert_eq!(dock.focused(), Some(&p("scene.objects")));
}

/// Hiding the focused panel leaves no panel focused.
#[test]
fn hiding_the_focused_panel_clears_the_focus() {
    let mut dock = fresh_dock(&registry_with(&[]));
    dock.focus_next();
    dock.toggle(&p("scene.objects"));
    assert_eq!(dock.focused(), None);
}

/// A version 1 layouts file, which has no unit overrides, loads its layout with none and no
/// message, and a save writes it as version 2.
#[test]
fn a_version_one_layouts_file_loads_with_no_unit_overrides() {
    let registry = registry_with(&[]);
    let (_scratch, path, mut layout) = saved_default(&registry);
    layout.as_object_mut().unwrap().remove("units");
    layout["hidden"] = serde_json::json!(["pad.notes"]);
    write_layouts(&path, &layout);
    let (dock, messages) = Dock::load(path.clone(), &registry, &english());
    assert!(messages.is_empty(), "{messages:?}");
    assert!(!dock.is_visible(&p("pad.notes")));
    assert_eq!(dock.unit_overrides(), &UnitOverrides::default());
    assert_eq!(dock.save(), Ok(true));
    let file: Json = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(file["version"], LAYOUTS_VERSION);
    assert_eq!(file["current"]["units"], serde_json::json!({}));
}

/// A named layout keeps the unit overrides it was saved with, using it makes them the current
/// ones, and a reset clears them.
#[test]
fn a_named_layout_restores_its_unit_overrides() {
    let registry = registry_with(&[]);
    let mut dock = fresh_dock(&registry);
    let (scope, property) = ("shell.properties", "scene.shape");
    dock.set_unit_override(scope, property, Some(LengthUnit::Centimetre));
    dock.save_named("a");
    dock.set_unit_override(scope, property, Some(LengthUnit::Inch));
    assert_eq!(dock.use_named("a", &registry), Ok(()));
    assert_eq!(
        dock.unit_overrides().get(scope, property),
        Some(LengthUnit::Centimetre)
    );
    dock.reset(&registry);
    assert_eq!(dock.unit_overrides(), &UnitOverrides::default());
}

/// The current layout's unit overrides come back from the file, and so do a named layout's.
#[test]
fn unit_overrides_round_trip_through_the_layouts_file() {
    let registry = registry_with(&[]);
    let scratch = scratch_dir();
    let path = scratch.join(LAYOUTS_FILE);
    let (mut dock, _) = Dock::load(path.clone(), &registry, &english());
    dock.set_unit_override(
        "tool.pad.stamp",
        "seamwright.options",
        Some(LengthUnit::Inch),
    );
    dock.save_named("a");
    dock.set_unit_override("tool.pad.stamp", "seamwright.options", None);
    dock.set_unit_override(
        "shell.properties",
        "scene.shape",
        Some(LengthUnit::Centimetre),
    );
    assert_eq!(dock.save(), Ok(true));
    let (mut again, messages) = Dock::load(path, &registry, &english());
    assert!(messages.is_empty(), "{messages:?}");
    assert_eq!(again.unit_overrides(), dock.unit_overrides());
    assert_eq!(again.use_named("a", &registry), Ok(()));
    let stamp = again
        .unit_overrides()
        .get("tool.pad.stamp", "seamwright.options");
    assert_eq!(stamp, Some(LengthUnit::Inch));
}

/// A layouts file of a later version is not used: the load message names the file, the layout
/// is the default and the file is never written.
#[test]
fn a_layouts_file_of_a_later_version_is_refused() {
    let registry = registry_with(&[]);
    let (_scratch, path, layout) = saved_default(&registry);
    let file = serde_json::json!({
        "format": LAYOUTS_TAG,
        "version": LAYOUTS_VERSION + 1,
        "current": layout,
        "named": {},
    });
    let bytes = serde_json::to_vec(&file).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let (dock, messages) = Dock::load(path.clone(), &registry, &english());
    assert!(
        messages.iter().any(|m| m.contains(LAYOUTS_FILE)),
        "{messages:?}"
    );
    assert_eq!(
        dock.visible_panels(),
        fresh_dock(&registry).visible_panels()
    );
    assert_eq!(dock.save(), Ok(false));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}
