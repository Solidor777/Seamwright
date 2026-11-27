// SPDX-License-Identifier: GPL-3.0-only
//! The canvas panel view: it follows the active document, applies the view requests and the
//! navigation gestures, builds and caches the scenes, and draws them.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use egui::{Align, Event, Layout, PointerButton as EguiButton, Pos2, Rect, Sense, Ui, UiBuilder};
use glam::{DVec2, dvec2};
use seamwright_doc::{ObjectId, pattern::PatternGeometry};
use seamwright_geom::Aabb;
use seamwright_render::canvas::{
    CanvasPalette, CanvasScene, DisplayOptions, SceneKey, Viewport, build_scene, grid_lines,
    scene_key,
};

use super::navigation::{ACTUAL_ZOOM, ZOOM_STEP, autopan_delta, wheel_factor, wheel_pan};
use super::paint::{LabelText, Layers, paint_cpu, paint_gpu, paint_labels};
use super::settings::CanvasSettings;
use super::shared::{Backend, CanvasMode, CanvasRequest, CanvasShared, CanvasStatus};
use super::{CMD_ZOOM_FIT, CMD_ZOOM_SELECTION, command_id, zoom_percent_text, zoom_to_params};
use crate::document_area::show_context_menu;
use crate::navigation::{PointerButton, WheelAction};
use crate::shortcuts::{key_of, modifiers_of};
use crate::{PanelContext, PanelView, Text};

/// The fraction of the canvas left empty around the pieces when the view fits them.
const FIT_MARGIN: f64 = 0.05;

/// The zoom percentages the zoom field offers besides the two fitting entries.
const ZOOM_CHOICES: [f64; 5] = [25.0, 50.0, 100.0, 200.0, 400.0];

/// The time between frames while a drag pans at the edge, in milliseconds.
const AUTOPAN_FRAME_MS: u64 = 16;

/// The distance of the zoom field from the corner of the canvas, in points.
const ZOOM_FIELD_INSET: f32 = 8.0;

/// The next id of a view, so each view keeps its own renderer.
static NEXT_VIEW: AtomicU64 = AtomicU64::new(1);

/// The document scene and what it was built for.
struct DocumentCache {
    /// The key of the scene, or `None` when no document is shown.
    key: Option<SceneKey>,
    /// Whether the scene was built with the dark palette.
    dark: bool,
    /// The scene.
    scene: Arc<CanvasScene>,
    /// The generation of the scene.
    generation: u64,
}

/// What the grid scene depends on.
#[derive(Clone, Debug, PartialEq)]
struct OverlayKey {
    /// The view the grid was built for.
    view: Viewport,
    /// Whether the grid is shown.
    show: bool,
    /// The grid spacing in millimetres.
    spacing: f64,
    /// Whether the spacing follows the zoom.
    auto: bool,
    /// Whether the dark palette was used.
    dark: bool,
}

/// The grid scene and what it was built for.
struct OverlayCache {
    /// What the scene was built for.
    key: OverlayKey,
    /// The scene.
    scene: Arc<CanvasScene>,
    /// The generation of the scene.
    generation: u64,
}

/// The view of the canvas panel.
pub(super) struct CanvasView {
    /// What the view shares with the canvas commands and the shell.
    shared: CanvasShared,
    /// The id that picks this view's renderer.
    id: u64,
    /// The part of the pattern plane shown.
    view: Viewport,
    /// What a click picks.
    mode: CanvasMode,
    /// The document the view shows, as its raw handle.
    handle: Option<u64>,
    /// Whether the view has fitted the pieces of the document it shows.
    fitted: bool,
    /// The revision of the document at the last frame.
    revision: Option<u64>,
    /// The geometry of the document, by handle and revision.
    geometry: Option<((u64, u64), Arc<PatternGeometry>)>,
    /// The document scene.
    document: Option<DocumentCache>,
    /// The grid scene.
    overlay: Option<OverlayCache>,
    /// The generation the next rebuilt scene takes.
    generation: u64,
    /// Where the last pan step ended while a pan gesture is held.
    pan_from: Option<Pos2>,
    /// Whether the backend has been logged.
    logged: bool,
}

impl CanvasView {
    /// A view that reports to `shared`.
    pub(super) fn new(shared: CanvasShared) -> CanvasView {
        CanvasView {
            shared,
            id: NEXT_VIEW.fetch_add(1, Ordering::Relaxed),
            view: Viewport::new(DVec2::ZERO),
            mode: CanvasMode::Pieces,
            handle: None,
            fitted: false,
            revision: None,
            geometry: None,
            document: None,
            overlay: None,
            generation: 0,
            pan_from: None,
            logged: false,
        }
    }

    /// The geometry of the shown document, if any.
    fn geometry(&self) -> Option<Arc<PatternGeometry>> {
        self.geometry
            .as_ref()
            .map(|(_, geometry)| Arc::clone(geometry))
    }

    /// Follows the active document: resets the view when another document became active,
    /// rebuilds the geometry when the revision changed, fits the pieces on the first frame that
    /// has some, and brings a selection that is off screen into view after an edit.
    fn follow_document(&mut self, cx: &PanelContext<'_>, size: DVec2) {
        let session = cx.session();
        let handle = session.active().map(|handle| handle.raw());
        self.view.size = size;
        if handle != self.handle {
            self.handle = handle;
            self.view = Viewport::new(size);
            self.fitted = false;
            self.revision = None;
            self.geometry = None;
        }
        let (Some(handle), Some(open)) = (handle, session.active_document()) else {
            self.geometry = None;
            return;
        };
        let document = open.editor().document();
        let revision = document.revision();
        if self.geometry.as_ref().map(|(key, _)| *key) != Some((handle, revision)) {
            let geometry = Arc::new(PatternGeometry::build(document));
            self.geometry = Some(((handle, revision), geometry));
        }
        let changed = self.revision.is_some_and(|last| last != revision);
        self.revision = Some(revision);
        let Some(geometry) = self.geometry() else {
            return;
        };
        let has_room = size.x >= 1.0 && size.y >= 1.0;
        if !self.fitted && has_room && geometry.bounds().is_some() {
            self.view.fit(geometry.bounds(), FIT_MARGIN);
            self.fitted = true;
        } else if changed
            && let Some(bounds) = selection_bounds(&geometry, open.selection().ids())
            && !self.view.visible().intersects(bounds)
        {
            self.view.centre = bounds.centre();
        }
    }

    /// Applies the requests the commands posted since the last frame.
    fn apply_requests(&mut self, cx: &PanelContext<'_>) {
        let geometry = self.geometry();
        let centre = self.view.size / 2.0;
        for request in self.shared.take_requests() {
            match request {
                CanvasRequest::ZoomIn => self.view.zoom_about(centre, ZOOM_STEP),
                CanvasRequest::ZoomOut => self.view.zoom_about(centre, 1.0 / ZOOM_STEP),
                CanvasRequest::ZoomFit => {
                    let bounds = geometry.as_ref().and_then(|geometry| geometry.bounds());
                    self.view.fit(bounds, FIT_MARGIN);
                }
                CanvasRequest::ZoomSelection => {
                    let selected = cx
                        .session()
                        .active_document()
                        .zip(geometry.as_ref())
                        .and_then(|(open, geometry)| {
                            selection_bounds(geometry, open.selection().ids())
                        });
                    let bounds = selected
                        .or_else(|| geometry.as_ref().and_then(|geometry| geometry.bounds()));
                    self.view.fit(bounds, FIT_MARGIN);
                }
                CanvasRequest::ZoomActual => {
                    self.view.zoom_about(centre, ACTUAL_ZOOM / self.view.zoom);
                }
                CanvasRequest::ZoomTo(percent) => {
                    let factor = ACTUAL_ZOOM * percent / 100.0 / self.view.zoom;
                    self.view.zoom_about(centre, factor);
                }
                CanvasRequest::SetMode(mode) => self.mode = mode,
                _ => {}
            }
        }
    }

    /// Applies the pan gesture, the wheel and the pan at the edge to the view.
    fn navigate(
        &mut self,
        ui: &Ui,
        cx: &PanelContext<'_>,
        rect: Rect,
        response: &egui::Response,
        settings: &CanvasSettings,
    ) {
        let navigation = *cx.navigation();
        let platform = cx.platform();
        let (events, held) = ui.input(|input| (input.events.clone(), input.keys_down.clone()));
        let hover = ui.input(|input| input.pointer.hover_pos());
        for event in events {
            match event {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if rect.contains(pos) => {
                    let wanted = navigation.pan.is_some_and(|gesture| {
                        gesture.button == nav_button(button)
                            && gesture.modifiers == modifiers_of(modifiers, platform)
                            && gesture.held_key.is_none_or(|key| {
                                held.iter().any(|down| key_of(*down) == Some(key))
                            })
                    });
                    if wanted {
                        self.pan_from = Some(pos);
                    }
                }
                Event::PointerButton {
                    button,
                    pressed: false,
                    ..
                } if navigation
                    .pan
                    .is_some_and(|gesture| gesture.button == nav_button(button)) =>
                {
                    self.pan_from = None;
                }
                Event::PointerMoved(pos) => {
                    if let Some(from) = self.pan_from {
                        let moved = pos - from;
                        self.view
                            .pan_pixels(dvec2(f64::from(moved.x), f64::from(moved.y)));
                        self.pan_from = Some(pos);
                    }
                }
                Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } if response.contains_pointer() => {
                    let zooms = match navigation.wheel {
                        WheelAction::Zoom => true,
                        WheelAction::Pan => modifiers.command,
                    };
                    if zooms {
                        let at = hover.unwrap_or(rect.center()) - rect.min;
                        let at = dvec2(f64::from(at.x), f64::from(at.y));
                        self.view
                            .zoom_about(at, wheel_factor(unit, f64::from(delta.y)));
                    } else {
                        let step = wheel_pan(unit, delta, rect.height());
                        self.view
                            .pan_pixels(dvec2(f64::from(step.x), f64::from(step.y)));
                    }
                }
                _ => {}
            }
        }
        if settings.autopan && response.dragged_by(EguiButton::Primary) {
            if let Some(pos) = ui.input(|input| input.pointer.interact_pos()) {
                let step = autopan_delta(rect, pos);
                self.view
                    .pan_pixels(dvec2(f64::from(step.x), f64::from(step.y)));
            }
            ui.ctx()
                .request_repaint_after(Duration::from_millis(AUTOPAN_FRAME_MS));
        }
    }

    /// The layers to draw: the document scene and the grid, rebuilt when what they depend on
    /// changed.
    fn layers(&mut self, settings: &CanvasSettings, dark: bool) -> Layers {
        let palette = palette_of(dark);
        let options = DisplayOptions {
            style: settings.piece_style,
            show_vertices: self.mode == CanvasMode::Points,
            show_names: settings.show_names,
            show_lengths: settings.show_lengths,
        };
        let wanted = self
            .geometry
            .as_ref()
            .zip(self.revision)
            .map(|(_, revision)| scene_key(revision, &self.view, &options));
        let stale = self
            .document
            .as_ref()
            .is_none_or(|cache| cache.key != wanted || cache.dark != dark);
        if stale {
            let scene = match self.geometry() {
                Some(geometry) => build_scene(&geometry, &self.view, &options, &palette),
                None => CanvasScene::default(),
            };
            self.generation += 1;
            self.document = Some(DocumentCache {
                key: wanted,
                dark,
                scene: Arc::new(scene),
                generation: self.generation,
            });
        }
        let key = OverlayKey {
            view: self.view,
            show: settings.show_grid,
            spacing: settings.grid_spacing,
            auto: settings.grid_auto,
            dark,
        };
        if self.overlay.as_ref().is_none_or(|cache| cache.key != key) {
            let origin = self.view.centre;
            let lines = if key.show {
                grid_lines(&self.view, key.spacing, key.auto, origin, &palette)
            } else {
                Vec::new()
            };
            let scene = CanvasScene {
                origin,
                lines,
                ..CanvasScene::default()
            };
            self.generation += 1;
            self.overlay = Some(OverlayCache {
                key,
                scene: Arc::new(scene),
                generation: self.generation,
            });
        }
        let (Some(document), Some(overlay)) = (&self.document, &self.overlay) else {
            unreachable!("both caches were filled above");
        };
        Layers {
            document: Arc::clone(&document.scene),
            document_generation: document.generation,
            overlay: Arc::clone(&overlay.scene),
            overlay_generation: overlay.generation,
        }
    }

    /// The zoom field in the bottom-right corner of the canvas.
    fn zoom_field(&self, ui: &mut Ui, cx: &mut PanelContext<'_>, rect: Rect) {
        let area = rect.shrink(ZOOM_FIELD_INSET);
        let layout = Layout::bottom_up(Align::Max);
        let mut field = ui.new_child(UiBuilder::new().max_rect(area).layout(layout));
        let shown = zoom_percent_text(cx.strings(), self.view.zoom);
        let combo = egui::ComboBox::from_id_salt(("canvas_zoom", self.id))
            .selected_text(shown.clone())
            .width(90.0)
            .show_ui(&mut field, |ui| {
                let fit_all = cx.strings().text(Text::CanvasFitAll).to_owned();
                if ui.button(fit_all).clicked() {
                    cx.invoke(command_id(CMD_ZOOM_FIT));
                }
                let fit_selection = cx.strings().text(Text::CanvasFitSelection).to_owned();
                if ui.button(fit_selection).clicked() {
                    cx.invoke(command_id(CMD_ZOOM_SELECTION));
                }
                for percent in ZOOM_CHOICES {
                    let text = zoom_percent_text(cx.strings(), ACTUAL_ZOOM * percent / 100.0);
                    if ui.button(text).clicked() {
                        cx.run_command(
                            command_id(super::CMD_ZOOM_TO),
                            zoom_to_params(percent),
                            None,
                        );
                    }
                }
            });
        combo.response.accessible_name(shown);
    }
}

impl PanelView for CanvasView {
    fn ui(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let name = cx.strings().text(Text::CanvasArea).to_owned();
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let response = response.accessible_name(name);
        let size = dvec2(f64::from(rect.width()), f64::from(rect.height()));
        let dark = ui.visuals().dark_mode;
        let palette = palette_of(dark);
        let settings = self.shared.settings();

        self.follow_document(cx, size);
        self.apply_requests(cx);
        self.navigate(ui, cx, rect, &response, &settings);

        let layers = self.layers(&settings, dark);
        let painter = ui.painter_at(rect);
        let background = palette.background.0;
        painter.rect_filled(
            rect,
            0.0,
            egui::Color32::from_rgba_premultiplied(
                background[0],
                background[1],
                background[2],
                background[3],
            ),
        );
        let backend = if cx.gpu_available() {
            paint_gpu(&painter, rect, self.id, &self.view, &layers);
            Backend::Gpu
        } else {
            paint_cpu(&painter, rect, &self.view, &layers);
            Backend::Cpu
        };
        if !self.logged {
            tracing::info!(?backend, "the pattern canvas is drawing");
            self.logged = true;
        }
        let unnamed = cx.strings().text(Text::CanvasUnnamedPiece).to_owned();
        let text = LabelText {
            unnamed: &unnamed,
            units: cx.units(),
        };
        paint_labels(
            &painter,
            rect,
            &self.view,
            &layers.document,
            &palette,
            &text,
        );

        let cursor = response.hover_pos().map(|pos| {
            let local = pos - rect.min;
            self.view
                .to_world(dvec2(f64::from(local.x), f64::from(local.y)))
        });
        let drawn_pieces = self
            .geometry()
            .map_or(0, |geometry| geometry.pieces().len());
        self.shared.set_status(CanvasStatus {
            mode: self.mode,
            view: self.view,
            cursor,
            backend,
            drawn_pieces,
        });
        self.zoom_field(ui, cx, rect);
        show_context_menu(&response, cx);
    }
}

/// The palette of the dark or the light theme.
fn palette_of(dark: bool) -> CanvasPalette {
    if dark {
        CanvasPalette::dark()
    } else {
        CanvasPalette::light()
    }
}

/// The gesture button that `button` of the toolkit is, or `Primary` for a button the gestures
/// do not name.
fn nav_button(button: EguiButton) -> PointerButton {
    match button {
        EguiButton::Middle => PointerButton::Middle,
        EguiButton::Secondary => PointerButton::Secondary,
        _ => PointerButton::Primary,
    }
}

/// The box that holds the objects `ids` of `geometry`, or `None` when none of them has a
/// position. A piece counts by its bounds; a contour, a segment and a point by the points they
/// pass through.
fn selection_bounds(geometry: &PatternGeometry, ids: &[ObjectId]) -> Option<Aabb> {
    let mut found: Option<Aabb> = None;
    let mut add = |bounds: Aabb| {
        found = Some(found.map_or(bounds, |so_far| so_far.union(bounds)));
    };
    for &id in ids {
        if let Some(piece) = geometry.piece(id) {
            add(piece.bounds);
            continue;
        }
        let points: Vec<DVec2> = if let Some(contour) = geometry.contour(id) {
            contour
                .edges
                .iter()
                .flat_map(|edge| {
                    [edge.start, edge.end]
                        .into_iter()
                        .chain(edge.via.iter().copied())
                })
                .filter_map(|point| geometry.point(point))
                .collect()
        } else if let Some(edge) = geometry.edge(id) {
            [edge.start, edge.end]
                .into_iter()
                .chain(edge.via.iter().copied())
                .filter_map(|point| geometry.point(point))
                .collect()
        } else {
            geometry.point(id).into_iter().collect()
        };
        if let Some(bounds) = Aabb::from_points(points) {
            add(bounds);
        }
    }
    found
}
