// SPDX-License-Identifier: GPL-3.0-only
//! The 3D view panel view: it builds the solids of the active document, draws them, and turns a
//! click into a selection.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use egui::{Event, Label, PointerButton, Sense, Ui, UiBuilder};
use glam::{DVec2, dvec2};
use seamwright_cmd::Selection;
use seamwright_doc::ObjectId;
use seamwright_doc::scene::solid_of;
use seamwright_geom::Solid;
use seamwright_render::view3d::{Camera, SceneSolid, View3dScene, pick};

use super::paint::paint_gpu;
use super::{View3dShared, after_click};
use crate::{PanelContext, PanelView, Text};

/// The next generation number. A generation is unique across every scene the process builds,
/// so a renderer never mistakes a new scene for the one it holds.
static GENERATION: AtomicU64 = AtomicU64::new(1);

/// What the scene was built from, so a frame rebuilds it only when one of these changed.
#[derive(PartialEq)]
struct SceneKey {
    /// The raw handle of the active document.
    handle: u64,
    /// The revision of the document.
    revision: u64,
    /// The selected objects.
    selection: Vec<ObjectId>,
}

/// The solids and scene built for one key.
struct Built {
    /// What they were built from.
    key: SceneKey,
    /// Every primitive of the document with its id, in document order.
    solids: Vec<(ObjectId, Solid)>,
    /// The scene the renderer draws.
    scene: Arc<View3dScene>,
    /// The generation of `scene`.
    generation: u64,
}

/// The view of the panel `view3d.main`.
pub(super) struct View3dView {
    /// Where the view reports what it drew.
    shared: View3dShared,
    /// The scene of the last frame, or `None` when no document was active.
    built: Option<Built>,
}

impl View3dView {
    /// A view that reports through `shared`.
    pub(super) fn new(shared: View3dShared) -> View3dView {
        View3dView {
            shared,
            built: None,
        }
    }

    /// Builds the solids and the scene of the active document when they differ from the last
    /// frame's, and drops them when no document is active.
    fn follow_document(&mut self, cx: &PanelContext<'_>) {
        let session = cx.session();
        let (Some(handle), Some(open)) = (session.active(), session.active_document()) else {
            self.built = None;
            return;
        };
        let key = SceneKey {
            handle: handle.raw(),
            revision: open.editor().document().revision(),
            selection: open.selection().ids().to_vec(),
        };
        if self.built.as_ref().is_some_and(|built| built.key == key) {
            return;
        }
        let solids: Vec<(ObjectId, Solid)> = open
            .editor()
            .document()
            .objects()
            .filter_map(|object| solid_of(object).map(|solid| (object.id(), solid)))
            .collect();
        let scene = View3dScene {
            solids: solids
                .iter()
                .map(|(id, solid)| SceneSolid {
                    solid: *solid,
                    selected: key.selection.contains(id),
                })
                .collect(),
            ..View3dScene::default()
        };
        self.built = Some(Built {
            key,
            solids,
            scene: Arc::new(scene),
            generation: GENERATION.fetch_add(1, Ordering::Relaxed),
        });
    }
}

impl PanelView for View3dView {
    fn ui(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let name = cx.strings().text(Text::View3dArea).to_owned();
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        let response = response.accessible_name(name);
        self.shared.set_rect(rect);
        self.follow_document(cx);
        let camera = Camera::fixed();
        let viewport = dvec2(f64::from(rect.width()), f64::from(rect.height()));

        if response.clicked()
            && let Some(at) = response.interact_pointer_pos()
            && let Some(built) = &self.built
        {
            let local = at - rect.min;
            let ray = camera.ray(DVec2::new(f64::from(local.x), f64::from(local.y)), viewport);
            let hit = pick(&built.solids, &ray);
            let toggle = ui.input(|input| {
                input.events.iter().any(|event| {
                    matches!(
                        event,
                        Event::PointerButton {
                            button: PointerButton::Primary,
                            pressed: false,
                            modifiers,
                            ..
                        } if modifiers.shift
                    )
                })
            });
            let selection = after_click(&built.key.selection, hit, toggle);
            cx.set_selection(Selection::from_ids(selection));
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
        if cx.gpu_available() {
            if let Some(built) = &self.built {
                paint_gpu(&painter, rect, &built.scene, built.generation, &camera);
            }
        } else {
            let message = cx.strings().text(Text::View3dNoGpu).to_owned();
            let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
            child.centered_and_justified(|ui| ui.add(Label::new(message).selectable(false)));
        }
    }
}
