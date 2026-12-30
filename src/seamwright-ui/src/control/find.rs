// SPDX-License-Identifier: GPL-3.0-only
//! Finding where a point of the pattern, the world, a piece's cloth or a seam shows in the window.

use glam::{DVec2, DVec3, dvec2};
use seamwright_cmd::control::{ControlError, FindPlace, FoundPlace, FoundState};
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::{PatternGeometry, PieceView, SideGeom};
use seamwright_doc::scene::solid_of;
use seamwright_doc::sewing::SeamView;
use seamwright_render::canvas::seam_point;
use seamwright_render::view3d::Camera;

use crate::app::ShellApp;
use crate::strings::Text;
use crate::view3d::{ClothLayer, SeamLook};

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
/// A pattern point goes through the canvas's viewport, as a point on the line the canvas draws
/// beside a seam does, a world point through the active camera of the 3D view, a cloth point is
/// the drawn cloth at the pattern point, the point a pin anchored there holds, and a point of a
/// seam on the cloth is on the line the 3D view draws along its side. Refused when the place is on
/// a seam that the active project does not have, or is a cloth point of a piece that is not in the
/// active project, or when no project is open for a 3D place.
pub(super) fn find(
    ctx: &egui::Context,
    app: &ShellApp,
    place: &FindPlace,
) -> Result<FoundPlace, ControlError> {
    match place {
        FindPlace::Pattern(at) => Ok(pattern(ctx, app, dvec2(at[0], at[1]))),
        FindPlace::World(at) => world(ctx, app, &Spot::World(DVec3::from_array(*at))),
        FindPlace::Seam { seam, side, at } => seam_point_shown(ctx, app, *seam, *side, *at),
        FindPlace::Cloth { piece, at } => {
            world(ctx, app, &Spot::Cloth(*piece, dvec2(at[0], at[1])))
        }
        FindPlace::ClothSeam { seam, side, at } => world(ctx, app, &Spot::Seam(*seam, *side, *at)),
    }
}

/// A point of the 3D scene as the caller named it.
enum Spot {
    /// A world position in millimetres.
    World(DVec3),
    /// A piece and a pattern-plane position on it, in millimetres.
    Cloth(ObjectId, DVec2),
    /// A seam, a side of it and a share of the side's length, on the cloth.
    Seam(ObjectId, usize, f64),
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

/// The refusal of a place on a seam that the active project does not have.
fn no_seam(app: &ShellApp, seam: ObjectId) -> ControlError {
    let id = seam.to_string();
    ControlError::Refused(
        app.strings()
            .format(Text::ControlNoSeam, &[("id", id.as_str())]),
    )
}

/// Where the point at `share` of side `side` of the seam `seam` shows on the canvas, on the line
/// drawn beside that side. While seams are hidden the answer is hidden. Refused when the active
/// project has no such seam, or a side of it cannot be read.
fn seam_point_shown(
    ctx: &egui::Context,
    app: &ShellApp,
    seam: ObjectId,
    side: usize,
    share: f64,
) -> Result<FoundPlace, ControlError> {
    let refused = || no_seam(app, seam);
    let open = app.session().active_document().ok_or_else(refused)?;
    let document = open.editor().document();
    let view = document
        .object(seam)
        .and_then(|object| SeamView::read(object).ok())
        .ok_or_else(refused)?;
    let geometry = PatternGeometry::build(document);
    // A seam is drawn only when both of its sides can be read.
    if view
        .sides
        .iter()
        .any(|side| SideGeom::read(&geometry, side).is_none())
    {
        return Err(refused());
    }
    let side = view.sides.get(side).ok_or_else(refused)?;
    let Some(status) = app.canvas_status() else {
        return Ok(FoundPlace {
            at: None,
            state: FoundState::Hidden,
        });
    };
    let at = seam_point(&geometry, side, share, &status.view).ok_or_else(refused)?;
    let found = pattern(ctx, app, at);
    if app.canvas_settings().show_seams {
        Ok(found)
    } else {
        Ok(FoundPlace {
            state: FoundState::Hidden,
            ..found
        })
    }
}

/// Where `spot` shows in the 3D view. A cloth spot is looked for just inside the cloth
/// (`ClothLayer::spot_inside`), so a click at the answer meets the piece at its edge too. A place
/// on a seam is hidden while seams are hidden.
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
    let settings = app.canvas_settings();
    cloth.build(
        (handle.raw(), document),
        open.selection(),
        snapshot.as_ref(),
        SeamLook::of(&settings, ctx.global_style().visuals.dark_mode),
    );
    let camera = Camera::from_pose(open.view_state().active_pose());
    let target = match spot {
        Spot::World(at) => *at,
        Spot::Cloth(piece, anchor) => document
            .object(*piece)
            .and_then(|object| PieceView::read(object).ok())
            .and_then(|_| cloth.spot_inside(*piece, *anchor))
            .ok_or_else(|| {
                let id = piece.to_string();
                ControlError::Refused(
                    app.strings()
                        .format(Text::ControlNoPiece, &[("id", id.as_str())]),
                )
            })?,
        Spot::Seam(seam, side, share) => {
            let view = (camera.target - camera.eye).normalize();
            cloth
                .seam_spot(*seam, *side, *share, view)
                .ok_or_else(|| no_seam(app, *seam))?
        }
    };
    let Some((rect, layer, frame)) = app.view3d().shown() else {
        return Ok(FoundPlace {
            at: None,
            state: FoundState::Hidden,
        });
    };
    let shown = Shown { rect, layer, frame };
    let viewport = dvec2(f64::from(rect.width()), f64::from(rect.height()));
    let Some(local) = camera.project(target, viewport) else {
        let state = if shown.hidden(ctx) {
            FoundState::Hidden
        } else {
            FoundState::Outside
        };
        return Ok(FoundPlace { at: None, state });
    };
    let pos = rect.min + egui::vec2(local.x as f32, local.y as f32);
    let mut state = shown.state(ctx, pos);
    if state == FoundState::Visible {
        let ray = camera.ray(local, viewport);
        let solids: Vec<_> = document
            .objects()
            .filter_map(|object| Some((object.id(), solid_of(object)?)))
            .collect();
        let along = (target - ray.origin).dot(ray.dir);
        if cloth
            .pick_nearest(&solids, &ray, false)
            .is_some_and(|(_, nearest)| nearest < along - COVER_MM)
        {
            state = FoundState::Covered;
        }
    }
    if matches!(spot, Spot::Seam(..)) && !settings.show_seams {
        state = FoundState::Hidden;
    }
    Ok(FoundPlace {
        at: Some(point(pos)),
        state,
    })
}
