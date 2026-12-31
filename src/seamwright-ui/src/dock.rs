// SPDX-License-Identifier: GPL-3.0-only
//! The dock: the tree of tabbed, resizable panes that fills the window between the menu bar
//! and the status bar, the named layouts of that tree, and the file they are kept in.
//!
//! Each pane shows one registered panel. A tree is used only when its panes name every
//! expected panel exactly once, so a layout saved with other mods installed is never shown
//! with a panel missing or doubled.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use egui_tiles::{
    Behavior, Linear, LinearDir, SimplificationOptions, Tile, TileId, Tiles, Tree, UiResponse,
};
use seamwright_cmd::{Action, CommandId, DockSide, PanelId, Registry};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};

use crate::button_row;
use crate::generic_panel::draw_content;
use crate::panel_context::{PaneFocus, PanelEffect, PanelEnv};
use crate::settings_file::{SettingsError, SettingsFile, SettingsLoad};
use crate::shell_mod::{CMD_RESET_LAYOUT, PANEL_DOCUMENT, toggle_panel_command};
use crate::top_bar::{self, BarGroup};
use crate::unit_overrides::UnitOverrides;
use crate::{LengthUnit, PanelContext, PanelEdge, PanelView, Strings, Text, UiRegistry};

#[cfg(test)]
mod tests;

/// The name of the layouts file in the config folder.
pub(crate) const LAYOUTS_FILE: &str = "layouts.json";

/// The newest version of the layouts file this program reads, and the one it writes. Version 1
/// layouts hold no unit overrides.
pub(crate) const LAYOUTS_VERSION: u32 = 2;

/// The value of the `format` field of the layouts file.
pub(crate) const LAYOUTS_TAG: &str = "seamwright-layouts";

/// The empty space between the bottom of a panel's top bar and its view, in points.
const BAR_MARGIN: f32 = 2.0;

/// The source of the tree's interface id, which is the same in every run.
const TREE_ID: &str = "seamwright_dock";

/// The share of the window's width each side column takes by default.
const SIDE_SHARE: f32 = 0.2;

/// The share of the window's width the middle column takes by default.
const MIDDLE_SHARE: f32 = 0.6;

/// The share of the middle column's height the centre panels take by default.
const CENTRE_SHARE: f32 = 0.75;

/// The share of the middle column's height the bottom panels take by default.
const BOTTOM_SHARE: f32 = 0.25;

/// The most containers a pane of a tree read from a file may sit inside. The docking library
/// walks a tree by recursion, so a deeper tree is refused before it can exhaust the stack.
const MAX_TREE_DEPTH: usize = 32;

/// One pane of the dock: the panel it shows.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Pane {
    /// The text of the panel's id.
    pub(crate) panel: String,
}

/// Why a named layout was not made the current one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayoutProblem {
    /// No layout has the name.
    Unknown,
    /// The layout does not name every installed panel exactly once.
    Mismatch,
}

/// One layout as the layouts file holds it.
#[derive(Deserialize)]
struct SavedLayout {
    /// The tree of panes.
    tree: Tree<Pane>,
    /// The id text of each hidden panel.
    hidden: Vec<String>,
    /// The length units the user picked in this layout. A layout without the field has none.
    #[serde(default, deserialize_with = "units_from_json")]
    units: UnitOverrides,
}

/// Reads the `units` field of a layout.
fn units_from_json<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<UnitOverrides, D::Error> {
    let json = Json::deserialize(deserializer)?;
    UnitOverrides::from_json(&json).map_err(serde::de::Error::custom)
}

/// One layout as it is written to the layouts file.
#[derive(Serialize)]
struct LayoutToSave<'a> {
    /// The tree of panes.
    tree: &'a Tree<Pane>,
    /// The id text of each hidden panel, in layout order.
    hidden: Vec<&'a str>,
    /// The length units the user picked in this layout.
    units: Json,
}

/// The body of the layouts file.
struct SavedFile {
    /// The layout the window had when the file was written.
    current: SavedLayout,
    /// Each named layout as raw JSON, checked only when it is used.
    named: BTreeMap<String, Json>,
}

/// Reads the body of the layouts file from the fields of its JSON object.
fn parse_file(object: &Map<String, Json>) -> Result<SavedFile, String> {
    let current = object.get("current").cloned();
    let current = current.ok_or("the `current` field is missing")?;
    let current = serde_json::from_value(current)
        .map_err(|error| format!("the `current` field is not a layout: {error}"))?;
    let named = object.get("named").and_then(Json::as_object);
    let named = named.ok_or("the `named` field is not an object")?;
    let named = named
        .iter()
        .map(|(name, layout)| (name.clone(), layout.clone()))
        .collect();
    Ok(SavedFile { current, named })
}

/// The panels a layout must hold, by where each goes in the default layout.
struct Slots {
    /// The panels of the left column.
    left: Vec<PanelId>,
    /// The panels of the middle of the window: every centre panel but the document host, or
    /// the document host alone when no other panel asks for the centre.
    centre: Vec<PanelId>,
    /// The panels under the centre.
    bottom: Vec<PanelId>,
    /// The panels of the right column.
    right: Vec<PanelId>,
}

impl Slots {
    /// The slots of the panels of `registry`, each in registration order.
    fn of(registry: &Registry) -> Slots {
        let mut slots = Slots {
            left: Vec::new(),
            centre: Vec::new(),
            bottom: Vec::new(),
            right: Vec::new(),
        };
        let mut document = None;
        for panel in registry.panels() {
            let id = panel.id.clone();
            match panel.default_dock {
                DockSide::Left => slots.left.push(id),
                DockSide::Bottom => slots.bottom.push(id),
                DockSide::Right => slots.right.push(id),
                DockSide::Center if id.to_string() == PANEL_DOCUMENT => document = Some(id),
                DockSide::Center => slots.centre.push(id),
            }
        }
        if slots.centre.is_empty() {
            slots.centre.extend(document);
        }
        slots
    }

    /// The panels the user can hide: those outside the centre.
    fn side(&self) -> BTreeSet<PanelId> {
        let side = self.left.iter().chain(&self.bottom).chain(&self.right);
        side.cloned().collect()
    }

    /// The id text of every panel a usable tree names, sorted.
    fn expected(&self) -> Vec<String> {
        let all = self.left.iter().chain(&self.centre);
        let all = all.chain(&self.bottom).chain(&self.right);
        let mut expected: Vec<String> = all.map(ToString::to_string).collect();
        expected.sort();
        expected
    }
}

/// The interface id of the dock's tree.
fn tree_id() -> egui::Id {
    egui::Id::unique(TREE_ID)
}

/// Adds one tab container holding a pane for each of `panels`, and returns its tile. `None`,
/// and no tile, when there are no panels.
fn add_tabs(tiles: &mut Tiles<Pane>, panels: &[PanelId]) -> Option<TileId> {
    if panels.is_empty() {
        return None;
    }
    let pane = |panel: &PanelId| Pane {
        panel: panel.to_string(),
    };
    let panes = panels.iter().map(|panel| tiles.insert_pane(pane(panel)));
    let panes = panes.collect();
    Some(tiles.insert_tab_tile(panes))
}

/// Adds one container that lays the present tiles of `parts` out along `dir`, each with its
/// share of the space, and returns its tile. `None`, and no tile, when no part is present.
fn add_linear(
    tiles: &mut Tiles<Pane>,
    dir: LinearDir,
    parts: &[(Option<TileId>, f32)],
) -> Option<TileId> {
    let present = parts
        .iter()
        .filter_map(|(tile, share)| Some(((*tile)?, *share)));
    let present: Vec<(TileId, f32)> = present.collect();
    if present.is_empty() {
        return None;
    }
    let mut linear = Linear::new(dir, present.iter().map(|(tile, _)| *tile).collect());
    for (tile, share) in present {
        linear.shares.set_share(tile, share);
    }
    Some(tiles.insert_container(linear))
}

/// The default tree: the left panels, then the centre panels over the bottom panels, then the
/// right panels, side by side. A group with no panel is left out.
fn default_tree(slots: &Slots) -> Tree<Pane> {
    let mut tiles = Tiles::default();
    let left = add_tabs(&mut tiles, &slots.left);
    let centre = add_tabs(&mut tiles, &slots.centre);
    let bottom = add_tabs(&mut tiles, &slots.bottom);
    let right = add_tabs(&mut tiles, &slots.right);
    let rows = [(centre, CENTRE_SHARE), (bottom, BOTTOM_SHARE)];
    let middle = add_linear(&mut tiles, LinearDir::Vertical, &rows);
    let columns = [
        (left, SIDE_SHARE),
        (middle, MIDDLE_SHARE),
        (right, SIDE_SHARE),
    ];
    match add_linear(&mut tiles, LinearDir::Horizontal, &columns) {
        Some(root) => Tree::new(tree_id(), root, tiles),
        None => Tree::empty(tree_id()),
    }
}

/// The panes of `tree` in layout order: left to right and top to bottom, with the tabs of one
/// group in tab order. `None` when the tree is not a tree no deeper than `MAX_TREE_DEPTH`: a
/// tile is reached twice, a container names a tile that does not exist, or a pane sits inside
/// too many containers.
fn panes_in_order(tree: &Tree<Pane>) -> Option<Vec<(TileId, &Pane)>> {
    let mut panes = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending: Vec<(TileId, usize)> = tree.root.map(|root| (root, 0)).into_iter().collect();
    while let Some((id, depth)) = pending.pop() {
        if !seen.insert(id.0) || depth > MAX_TREE_DEPTH {
            return None;
        }
        match tree.tiles.get(id)? {
            Tile::Pane(pane) => panes.push((id, pane)),
            Tile::Container(container) => {
                let children = container.children_vec().into_iter().rev();
                pending.extend(children.map(|child| (child, depth + 1)));
            }
        }
    }
    Some(panes)
}

/// The tree of `layout` and its unit overrides, with the panels of its hidden list hidden, when
/// the tree is usable:
/// its panes name each expected panel of `slots` exactly once and nothing else.
///
/// Visibility comes from the hidden list alone, whatever the tree's own record of it says, and
/// only a panel outside the centre is hidden.
fn usable_tree(layout: SavedLayout, slots: &Slots) -> Option<(Tree<Pane>, UnitOverrides)> {
    let SavedLayout {
        mut tree,
        hidden,
        units,
    } = layout;
    let panes = panes_in_order(&tree)?;
    let mut named: Vec<String> = panes.iter().map(|(_, pane)| pane.panel.clone()).collect();
    named.sort();
    if named != slots.expected() {
        return None;
    }
    let side = slots.side();
    let is_hidden = |pane: &Pane| {
        let can_hide = side.iter().any(|panel| panel.to_string() == pane.panel);
        can_hide && hidden.contains(&pane.panel)
    };
    let to_hide: Vec<TileId> = panes
        .iter()
        .filter(|(_, pane)| is_hidden(pane))
        .map(|(tile, _)| *tile)
        .collect();
    let all: Vec<TileId> = tree.tiles.tile_ids().collect();
    for tile in all {
        tree.tiles.set_visible(tile, true);
    }
    for tile in to_hide {
        tree.tiles.set_visible(tile, false);
    }
    Some((tree, units))
}

/// The dock of one window.
pub(crate) struct Dock {
    /// The layouts file.
    file: SettingsFile,
    /// The message the load gave for a layouts file it could not use, kept to show again when a
    /// save finds nothing can be written. `None` when the file was usable or missing.
    unusable: Option<String>,
    /// What the load's message leaves unsaid, for its tooltip; empty without a message.
    load_tip: String,
    /// The current layout.
    tree: Tree<Pane>,
    /// The length units the user picked in the current layout.
    units: UnitOverrides,
    /// Each named layout as raw JSON. A layout is checked when it is used, so one saved for
    /// other panels stays in the file for the day those panels are back.
    named: BTreeMap<String, Json>,
    /// The panels the user can hide: those outside the centre.
    side: BTreeSet<PanelId>,
    /// The panel the keyboard chose or the pointer last pressed in.
    focused: Option<PanelId>,
    /// Whether the focused pane has yet to be told that the keyboard chose it.
    focus_requested: bool,
    /// The panel asked to frame its content in the next frame.
    frame_request: Option<PanelId>,
    /// The rectangle each pane was drawn in during the last frame, in screen points.
    rects: Vec<(PanelId, egui::Rect)>,
    /// The view of each panel drawn so far, by the panel's id text. `None` for a panel with no
    /// registered view.
    views: BTreeMap<String, Option<Box<dyn PanelView>>>,
}

impl Dock {
    /// The dock over the panels of `registry`, with the layouts of the file at `path`, and the
    /// status messages the load gave.
    ///
    /// A missing file gives the default layout. A file that cannot be used gives the default
    /// layout and a message that names it, and is not written in this run. A file whose
    /// current layout is not usable with these panels gives the default layout and a message,
    /// and stays writable.
    ///
    /// The messages are formatted with `strings`, so they follow its active language.
    pub(crate) fn load(
        path: PathBuf,
        registry: &Registry,
        strings: &Strings,
    ) -> (Dock, Vec<String>) {
        let slots = Slots::of(registry);
        let mut dock = Dock {
            file: SettingsFile::new(path, LAYOUTS_TAG, LAYOUTS_VERSION),
            unusable: None,
            load_tip: String::new(),
            tree: default_tree(&slots),
            units: UnitOverrides::default(),
            named: BTreeMap::new(),
            side: slots.side(),
            focused: None,
            focus_requested: false,
            frame_request: None,
            rects: Vec::new(),
            views: BTreeMap::new(),
        };
        let mut messages = Vec::new();
        match dock.file.load(parse_file) {
            SettingsLoad::Missing => {}
            SettingsLoad::Loaded(saved) => {
                dock.named = saved.named;
                match usable_tree(saved.current, &slots) {
                    Some((tree, units)) => {
                        dock.tree = tree;
                        dock.units = units;
                    }
                    None => {
                        messages.push(strings.text(Text::StatusLayoutDefault).to_owned());
                        dock.load_tip = strings.text(Text::StatusLayoutDefaultTip).to_owned();
                    }
                }
            }
            SettingsLoad::Unusable { message } => {
                let file = dock.file.path().display().to_string();
                let text = strings.format(Text::StatusSettingsUnusable, &[("file", &file)]);
                dock.load_tip = message;
                dock.unusable = Some(text.clone());
                messages.push(text);
            }
        }
        (dock, messages)
    }

    /// The message the load gave for a layouts file it could not use, if it could not.
    pub(crate) fn unusable_message(&self) -> Option<&str> {
        self.unusable.as_deref()
    }

    /// What the message of the load leaves unsaid, for its tooltip; empty when the load gave
    /// no message.
    pub(crate) fn load_tip(&self) -> &str {
        &self.load_tip
    }

    /// Makes the default layout for the panels of `registry` the current one, with no unit
    /// overrides.
    pub(crate) fn reset(&mut self, registry: &Registry) {
        let slots = Slots::of(registry);
        self.tree = default_tree(&slots);
        self.units = UnitOverrides::default();
        self.side = slots.side();
    }

    /// The panes of the current layout, in layout order.
    fn panes(&self) -> Vec<(TileId, &Pane)> {
        panes_in_order(&self.tree).unwrap_or_default()
    }

    /// The tile of the pane that shows `panel`.
    fn pane_tile(&self, panel: &PanelId) -> Option<TileId> {
        let text = panel.to_string();
        let mut panes = self.panes().into_iter();
        panes
            .find(|(_, pane)| pane.panel == text)
            .map(|(tile, _)| tile)
    }

    /// Makes the pane `tile` the open tab of each tab group it sits in.
    fn bring_forward(&mut self, tile: TileId) {
        self.tree.make_active(|id, _| id == tile);
    }

    /// Hides `panel` if it is shown and shows it if it is hidden, in place. A panel that
    /// comes back is the open tab of its group. Hiding the focused panel leaves no panel
    /// focused.
    ///
    /// Returns false, and changes nothing, for a centre panel or a panel the layout lacks.
    pub(crate) fn toggle(&mut self, panel: &PanelId) -> bool {
        if !self.side.contains(panel) {
            return false;
        }
        let Some(tile) = self.pane_tile(panel) else {
            return false;
        };
        let show = !self.tree.tiles.is_visible(tile);
        self.tree.tiles.set_visible(tile, show);
        if show {
            self.bring_forward(tile);
        } else if self.focused.as_ref() == Some(panel) {
            self.focused = None;
            self.focus_requested = false;
        }
        true
    }

    /// Whether `panel` is in the layout and not hidden.
    #[cfg(test)]
    pub(crate) fn is_visible(&self, panel: &PanelId) -> bool {
        let tile = self.pane_tile(panel);
        tile.is_some_and(|tile| self.tree.tiles.is_visible(tile))
    }

    /// The panels that are not hidden, in layout order. A panel behind another tab of its
    /// group is not hidden.
    pub(crate) fn visible_panels(&self) -> Vec<PanelId> {
        let shown = self.panes().into_iter();
        let shown = shown.filter(|(tile, _)| self.tree.tiles.is_visible(*tile));
        shown
            .filter_map(|(_, pane)| PanelId::parse(&pane.panel).ok())
            .collect()
    }

    /// The current layout as the layouts file holds a layout.
    fn layout_json(&self) -> Result<Json, serde_json::Error> {
        let hidden = self.panes().into_iter();
        let hidden = hidden.filter(|(tile, _)| !self.tree.tiles.is_visible(*tile));
        serde_json::to_value(LayoutToSave {
            tree: &self.tree,
            hidden: hidden.map(|(_, pane)| pane.panel.as_str()).collect(),
            units: self.units.to_json(),
        })
    }

    /// Keeps the current layout and its unit overrides under `name`, in place of a layout that
    /// had the name.
    pub(crate) fn save_named(&mut self, name: &str) {
        match self.layout_json() {
            Ok(layout) => {
                self.named.insert(name.to_owned(), layout);
            }
            Err(error) => tracing::warn!(%error, "the layout could not be made into JSON"),
        }
    }

    /// Makes the layout named `name`, with its unit overrides, the current one, if it is usable with the panels of
    /// `registry`. On a failure the current layout stays as it is.
    pub(crate) fn use_named(
        &mut self,
        name: &str,
        registry: &Registry,
    ) -> Result<(), LayoutProblem> {
        let layout = self.named.get(name).ok_or(LayoutProblem::Unknown)?;
        let layout = serde_json::from_value(layout.clone());
        let layout: SavedLayout = layout.map_err(|_| LayoutProblem::Mismatch)?;
        let slots = Slots::of(registry);
        let (tree, units) = usable_tree(layout, &slots).ok_or(LayoutProblem::Mismatch)?;
        self.tree = tree;
        self.units = units;
        self.side = slots.side();
        let focus_shown = self
            .focused
            .as_ref()
            .and_then(|panel| self.pane_tile(panel));
        if !focus_shown.is_some_and(|tile| self.tree.tiles.is_visible(tile)) {
            self.focused = None;
            self.focus_requested = false;
        }
        Ok(())
    }

    /// The length units the user picked in the current layout.
    pub(crate) fn unit_overrides(&self) -> &UnitOverrides {
        &self.units
    }

    /// Keeps `unit` as the length unit of `property` in `scope` for the current layout. `None`
    /// removes the choice.
    pub(crate) fn set_unit_override(
        &mut self,
        scope: &str,
        property: &str,
        unit: Option<LengthUnit>,
    ) {
        self.units.set(scope, property, unit);
    }

    /// The names of the named layouts, sorted.
    pub(crate) fn names(&self) -> Vec<String> {
        self.named.keys().cloned().collect()
    }

    /// Gives the panel focus to the next panel that is not hidden, in layout order, going
    /// round to the first after the last. With no panel focused, the first one gets it.
    ///
    /// The pane becomes the open tab of its group, and is told once that the keyboard chose
    /// it.
    pub(crate) fn focus_next(&mut self) {
        let shown = self.visible_panels();
        let at = self.focused.as_ref();
        let at = at.and_then(|focused| shown.iter().position(|panel| panel == focused));
        let next = at.map_or(0, |at| (at + 1) % shown.len().max(1));
        let Some(panel) = shown.get(next) else {
            return;
        };
        if let Some(tile) = self.pane_tile(panel) {
            self.bring_forward(tile);
        }
        self.focused = Some(panel.clone());
        self.focus_requested = true;
    }

    /// Asks one pane to frame its content in the next frame: the pane drawn under `pointer` in the
    /// last frame, else the pane that has the panel focus. The request lasts one frame whether or
    /// not the pane reads it.
    pub(crate) fn request_frame(&mut self, pointer: Option<egui::Pos2>) {
        self.frame_request = self.key_panel(pointer);
    }

    /// The key panel: the panel whose pane, as drawn in the last frame, holds `pointer`, else the
    /// panel that has the panel focus. A pane is the whole area the dock gives its panel, grid and
    /// top bar included.
    pub(crate) fn key_panel(&self, pointer: Option<egui::Pos2>) -> Option<PanelId> {
        let under = pointer.and_then(|at| {
            let found = self.rects.iter().find(|(_, rect)| rect.contains(at));
            found.map(|(panel, _)| panel.clone())
        });
        under.or_else(|| self.focused.clone())
    }

    /// Whether a pane has been asked to frame its content and has not yet been drawn.
    pub(crate) fn frame_pending(&self) -> bool {
        self.frame_request.is_some()
    }

    /// The panel that has the panel focus.
    #[cfg(test)]
    pub(crate) fn focused(&self) -> Option<&PanelId> {
        self.focused.as_ref()
    }

    /// Whether `a` and `b` are tabs of one group.
    #[cfg(test)]
    pub(crate) fn same_tab_group(&self, a: &PanelId, b: &PanelId) -> bool {
        let group = |panel| {
            let parent = self.tree.tiles.parent_of(self.pane_tile(panel)?)?;
            let container = self.tree.tiles.get_container(parent)?;
            matches!(container, egui_tiles::Container::Tabs(_)).then_some(parent)
        };
        group(a).is_some() && group(a) == group(b)
    }

    /// Writes the current layout and the named layouts to the layouts file. Returns
    /// `Ok(false)`, and writes nothing, when the file was found unusable in this run.
    pub(crate) fn save(&self) -> Result<bool, SettingsError> {
        let (file, body) = self.to_save()?;
        file.save(body)
    }

    /// The layouts file and the body `save` writes into it, for a write made elsewhere.
    pub(crate) fn to_save(&self) -> Result<(SettingsFile, Map<String, Json>), SettingsError> {
        let current = self.layout_json().map_err(|error| SettingsError::Io {
            path: self.file.path().to_path_buf(),
            message: error.to_string(),
        })?;
        let named: Map<String, Json> = self.named.clone().into_iter().collect();
        let mut body = Map::new();
        body.insert("current".to_owned(), current);
        body.insert("named".to_owned(), Json::Object(named));
        Ok((self.file.clone(), body))
    }

    /// The rectangle `panel` was drawn in during the last frame, in screen points from the
    /// content's top left, or `None` when the panel was not drawn.
    pub(crate) fn panel_rect(&self, panel: &PanelId) -> Option<egui::Rect> {
        self.rects
            .iter()
            .find(|(drawn, _)| drawn == panel)
            .map(|(_, rect)| *rect)
    }

    /// Draws the layout into all of `ui`.
    ///
    /// A pane draws the registered view of its panel, made once from the factory in `views`,
    /// or else the panel's content. What a pane asks for is added to `effects`.
    pub(crate) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        env: PanelEnv<'_>,
        views: &UiRegistry,
        effects: &mut Vec<PanelEffect>,
    ) {
        let frame_for = self.frame_request.take();
        self.rects.clear();
        let mut behavior = DockBehavior {
            env,
            factories: views,
            views: &mut self.views,
            side: &self.side,
            focused: &mut self.focused,
            focus_requested: &mut self.focus_requested,
            frame_for,
            rects: &mut self.rects,
            effects,
        };
        self.tree.ui(&mut behavior, ui);
    }
}

/// How the dock's tree draws its panes and tabs in one frame.
struct DockBehavior<'a> {
    /// The session and the user's settings.
    env: PanelEnv<'a>,
    /// The view factory of each panel that has one.
    factories: &'a UiRegistry,
    /// The view of each panel drawn so far.
    views: &'a mut BTreeMap<String, Option<Box<dyn PanelView>>>,
    /// The panels the user can hide.
    side: &'a BTreeSet<PanelId>,
    /// The panel that has the panel focus.
    focused: &'a mut Option<PanelId>,
    /// Whether the focused pane has yet to be told that the keyboard chose it.
    focus_requested: &'a mut bool,
    /// The panel asked to frame its content in this frame.
    frame_for: Option<PanelId>,
    /// Where each pane's rectangle is recorded.
    rects: &'a mut Vec<(PanelId, egui::Rect)>,
    /// Where the panes queue what they ask for.
    effects: &'a mut Vec<PanelEffect>,
}

impl DockBehavior<'_> {
    /// Draws the view of `panel` into the part `rect` of `ui`, clipped to it.
    fn draw_view_in(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        panel: &PanelId,
        focus: PaneFocus,
    ) {
        let mut inner = ui.new_child(egui::UiBuilder::new().id_salt("view_area").max_rect(rect));
        inner.set_clip_rect(rect.intersect(ui.clip_rect()));
        self.draw_view(&mut inner, panel, focus);
    }

    /// Draws the registered view of `panel` into `ui`, made once from its factory, or else the
    /// panel's content.
    fn draw_view(&mut self, ui: &mut egui::Ui, panel: &PanelId, focus: PaneFocus) {
        let _panel_scope = crate::prof::panel_scope(panel);
        let factories = self.factories;
        let made = || factories.panel_view(panel).map(|make| make());
        let view = self.views.entry(panel.to_string()).or_insert_with(made);
        let mut context = PanelContext::new(self.env, panel, focus, self.effects);
        match view {
            Some(view) => view.ui(ui, &mut context),
            None => {
                if let Some(content) = self.env.session.panel_content(panel) {
                    draw_content(ui, &mut context, &content);
                }
            }
        }
    }
}

/// Splits the pane area `area` into the strip of `width` points for a panel's grid along `edge`
/// and the rest for its view.
fn split_for_grid(area: egui::Rect, width: f32, edge: PanelEdge) -> (egui::Rect, egui::Rect) {
    match edge {
        PanelEdge::Right => {
            let cut = (area.max.x - width).max(area.min.x);
            let view = egui::Rect::from_min_max(area.min, egui::pos2(cut, area.max.y));
            let grid = egui::Rect::from_min_max(egui::pos2(cut, area.min.y), area.max);
            (grid, view)
        }
        _ => {
            let cut = (area.min.x + width).min(area.max.x);
            let grid = egui::Rect::from_min_max(area.min, egui::pos2(cut, area.max.y));
            let view = egui::Rect::from_min_max(egui::pos2(cut, area.min.y), area.max);
            (grid, view)
        }
    }
}

impl Behavior<Pane> for DockBehavior<'_> {
    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile_id: TileId, pane: &mut Pane) -> UiResponse {
        let Ok(panel) = PanelId::parse(&pane.panel) else {
            return UiResponse::None;
        };
        let area = ui.max_rect();
        self.rects.push((panel.clone(), area));
        if let Some(def) = self.env.session.registry().panel(&panel) {
            let name = self.env.strings.panel_label(def);
            let id = egui::Id::unique(("pane_node", panel.to_string()));
            crate::control::name_panel(ui.ctx(), id, area, &name);
        }
        let pressed = ui.input(|input| {
            input.pointer.primary_pressed()
                || input.pointer.button_pressed(egui::PointerButton::Secondary)
        });
        if pressed && ui.rect_contains_pointer(area) {
            *self.focused = Some(panel.clone());
        }
        let focused = self.focused.as_ref() == Some(&panel);
        let focus = PaneFocus {
            focused,
            requested: focused && std::mem::take(self.focus_requested),
            frame: self.frame_for.as_ref() == Some(&panel),
        };
        let (start, end) = (
            self.factories.bar_items(&panel, BarGroup::Start),
            self.factories.bar_items(&panel, BarGroup::End),
        );
        let has_bar = !start.is_empty() || !end.is_empty();
        let rest = if has_bar {
            seamwright_prof::scope!(crate::prof::UI, "panel.top_bar");
            let mut bar = ui.new_child(egui::UiBuilder::new().id_salt("top_bar").max_rect(area));
            let mut context = PanelContext::new(self.env, &panel, focus, self.effects);
            top_bar::show(&mut bar, &mut context, start, end);
            let below = bar.min_rect().max.y + BAR_MARGIN;
            let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
            ui.painter().hline(area.x_range(), below, stroke);
            egui::Rect::from_min_max(egui::pos2(area.min.x, below), area.max)
        } else {
            area
        };
        let items = self.factories.panel_toolbar_items(&panel);
        if items.is_empty() {
            if has_bar {
                self.draw_view_in(ui, rest, &panel, focus);
            } else {
                self.draw_view(ui, &panel, focus);
            }
        } else {
            let width = button_row::grid_width(ui);
            let edge = self.factories.panel_toolbar_edge(&panel);
            let (grid_rect, view_rect) = split_for_grid(rest, width, edge);
            let mut grid = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("tool_grid_area")
                    .max_rect(button_row::grid_inset(grid_rect)),
            );
            let (env, factories) = (self.env, self.factories);
            let clicked = {
                seamwright_prof::scope!(crate::prof::UI, "panel.tool_grid");
                egui::ScrollArea::vertical()
                    .id_salt("tool_grid_scroll")
                    .auto_shrink([false, false])
                    .show(&mut grid, |ui| {
                        button_row::show_grid(ui, env, items, factories)
                    })
                    .inner
            };
            for action in clicked {
                self.effects.push(match action {
                    Action::Command(command) => PanelEffect::Invoke(command),
                    Action::Tool(tool) => PanelEffect::StartTool(tool),
                });
            }
            let edge_x = match edge {
                PanelEdge::Right => grid_rect.min.x,
                _ => grid_rect.max.x,
            };
            let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
            ui.painter().vline(edge_x, rest.y_range(), stroke);
            self.draw_view_in(ui, view_rect, &panel, focus);
        }
        if focused {
            let stroke = ui.visuals().widgets.active.bg_stroke;
            ui.painter()
                .rect_stroke(area, 0.0, stroke, egui::StrokeKind::Inside);
        }
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        let panel = PanelId::parse(&pane.panel).ok();
        let def = panel.and_then(|panel| self.env.session.registry().panel(&panel));
        match def {
            Some(def) => self.env.strings.panel_label(def).into(),
            None => pane.panel.as_str().into(),
        }
    }

    /// A secondary click on a tab opens a menu: the show-or-hide command of the tab's panel,
    /// for a panel that can be hidden, and the command that resets the layout.
    fn on_tab_button(
        &mut self,
        tiles: &mut Tiles<Pane>,
        tile_id: TileId,
        button_response: egui::Response,
    ) -> egui::Response {
        let pane = tiles.get_pane(&tile_id);
        let Some(panel) = pane.and_then(|pane| PanelId::parse(&pane.panel).ok()) else {
            return button_response;
        };
        button_response.context_menu(|ui| {
            let focus = PaneFocus::default();
            let mut context = PanelContext::new(self.env, &panel, focus, self.effects);
            if self.side.contains(&panel) {
                context.command_menu_item(ui, &toggle_panel_command(&panel));
            }
            let reset = CommandId::parse(CMD_RESET_LAYOUT)
                .expect("the id constants of the shell are qualified names");
            context.command_menu_item(ui, &reset);
        });
        button_response
    }

    /// Every pane keeps a tab, so every panel has a title and a tab menu.
    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            all_panes_must_have_tabs: true,
            ..SimplificationOptions::default()
        }
    }

    /// The library's own tab-cycling chords are off, so the dock handles no chord of its own.
    /// Command and tool shortcuts are keymap bindings, where the user can see and change them.
    fn cycle_tabs_with_keyboard(&self) -> bool {
        false
    }
}
