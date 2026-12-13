// SPDX-License-Identifier: GPL-3.0-only
//! Finding where a point of the pattern, the world or a piece's cloth shows in the window.

use glam::{DVec2, DVec3, dvec2};
use seamwright_cmd::control::{ControlError, FindPlace, FoundPlace, FoundState};
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::PieceView;
use seamwright_doc::scene::solid_of;
use seamwright_render::view3d::Camera;

use crate::app::ShellApp;
use crate::strings::Text;
use crate::view3d::ClothLayer;

/// How far, in millimetres, something on the ray may lie in front of the point before it covers
/// the point. The tolerance absorbs the rounding of a hit on the surface the point lies on.
const COVER_MM: f64 = 1.0;

/// Where a view drew last: its rectangle in egui points, its window layer and the number of the
/// pass that drew it.
struct Shown {
    /// The screen rectangle of the view, in points.
    rect: egui::Rect,
    /// The window layer the view is drawn in.
    layer: egui::LayerId,
    /// The number of the pass that drew the view.
    frame: u64,
}

impl Shown {
    /// Whether the view was not drawn in the last pass before the pass `ctx` is in.
    fn hidden(&self, ctx: &egui::Context) -> bool {
        self.frame + 1 < ctx.cumulative_pass_nr()
    }

    /// Whether a person could see the screen position `pos`: the view is drawn, the position
    /// lies inside its rectangle and no other layer is over it.
    fn state(&self, ctx: &egui::Context, pos: egui::Pos2) -> FoundState {
        if self.hidden(ctx) {
            FoundState::Hidden
        } else if !self.rect.contains(pos) {
            FoundState::Outside
        } else if ctx.layer_id_at(pos) != Some(self.layer) {
            FoundState::Covered
        } else {
            FoundState::Visible
        }
    }
}

/// Where `place` shows in the window now.
///
/// A pattern point goes through the canvas's viewport, a world point through the active camera of
/// the 3D view, and a cloth point is the drawn cloth vertex nearest the pattern point, the rule
/// pins use. Refused when the place is a cloth point of a piece that is not in the active project,
/// or when no project is open for a 3D place.
pub(super) fn find(
    ctx: &egui::Context,
    app: &ShellApp,
    place: &FindPlace,
) -> Result<FoundPlace, ControlError> {
    match place {
        FindPlace::Pattern(at) => Ok(pattern(ctx, app, dvec2(at[0], at[1]))),
        FindPlace::World(at) => world(ctx, app, &Spot::World(DVec3::from_array(*at))),
        FindPlace::Cloth { piece, at } => {
            world(ctx, app, &Spot::Cloth(*piece, dvec2(at[0], at[1])))
        }
    }
}

/// A point of the 3D scene as the caller named it.
enum Spot {
    /// A world position in millimetres.
    World(DVec3),
    /// A piece and a pattern-plane position on it, in millimetres.
    Cloth(ObjectId, DVec2),
}

/// A screen position as the answer holds it, in egui points.
fn point(pos: egui::Pos2) -> [f64; 2] {
    [f64::from(pos.x), f64::from(pos.y)]
}

/// Where the pattern point `at`, in millimetres, shows on the canvas.
fn pattern(ctx: &egui::Context, app: &ShellApp, at: DVec2) -> FoundPlace {
    let Some(status) = app.canvas_status() else {
        return FoundPlace {
            at: None,
            state: FoundState::Hidden,
        };
    };
    let local = status.view.to_screen(at);
    let pos = status.rect.min + egui::vec2(local.x as f32, local.y as f32);
    let shown = Shown {
        rect: status.rect,
        layer: status.layer,
        frame: status.frame,
    };
    FoundPlace {
        at: Some(point(pos)),
        state: shown.state(ctx, pos),
    }
}

/// Where `spot` shows in the 3D view. When nothing covers a cloth spot but a click at its vertex
/// misses the piece, as it can at the edge of the cloth, the place is one just inside a triangle at
/// the vertex.
fn world(ctx: &egui::Context, app: &ShellApp, spot: &Spot) -> Result<FoundPlace, ControlError> {
    let session = app.session();
    let (Some(handle), Some(open)) = (session.active(), session.active_document()) else {
        return Err(ControlError::Refused(
            app.strings().text(Text::ControlNoOpenProject).to_owned(),
        ));
    };
    let document = open.editor().document();
    let snapshot = app.sim().snapshot(handle);
    let mut cloth = ClothLayer::new();
    cloth.build(document, open.selection(), snapshot.as_deref());
    let (targets, piece) = match spot {
        Spot::World(at) => (vec![*at], None),
        Spot::Cloth(piece, anchor) => document
            .object(*piece)
            .and_then(|object| PieceView::read(object).ok())
            .and_then(|_| cloth.spots(*piece, *anchor))
            .map(|spots| (spots, Some(*piece)))
            .ok_or_else(|| {
                let id = piece.to_string();
                ControlError::Refused(
                    app.strings()
                        .format(Text::ControlNoPiece, &[("id", id.as_str())]),
                )
            })?,
    };
    let Some((rect, layer, frame)) = app.view3d().shown() else {
        return Ok(FoundPlace {
            at: None,
            state: FoundState::Hidden,
        });
    };
    let shown = Shown { rect, layer, frame };
    let camera = Camera::from_pose(open.view_state().active_pose());
    let viewport = dvec2(f64::from(rect.width()), f64::from(rect.height()));
    let solids: Vec<_> = document
        .objects()
        .filter_map(|object| Some((object.id(), solid_of(object)?)))
        .collect();
    // Where `target` shows and the object a click there meets.
    let show = |target: DVec3| {
        let Some(local) = camera.project(target, viewport) else {
            let state = if shown.hidden(ctx) {
                FoundState::Hidden
            } else {
                FoundState::Outside
            };
            return (FoundPlace { at: None, state }, None);
        };
        let pos = rect.min + egui::vec2(local.x as f32, local.y as f32);
        let mut state = shown.state(ctx, pos);
        let mut met = None;
        if state == FoundState::Visible {
            let ray = camera.ray(local, viewport);
            let along = (target - ray.origin).dot(ray.dir);
            let nearest = cloth.pick_nearest(&solids, &ray, false);
            if nearest.is_some_and(|(_, nearest)| nearest < along - COVER_MM) {
                state = FoundState::Covered;
            }
            met = nearest.map(|(id, _)| id);
        }
        let at = Some(point(pos));
        (FoundPlace { at, state }, met)
    };
    let (first, met) = show(targets[0]);
    if first.state == FoundState::Visible && piece.is_some() && met != piece {
        let inner = targets[1..]
            .iter()
            .map(|target| show(*target))
            .find(|(found, met)| found.state == FoundState::Visible && *met == piece);
        if let Some((inner, _)) = inner {
            return Ok(inner);
        }
    }
    Ok(first)
}
