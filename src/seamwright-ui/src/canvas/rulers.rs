// SPDX-License-Identifier: GPL-3.0-only
//! The rulers along the top and left edges of the canvas: their tick layout, their drawing and
//! the gestures on them.
//!
//! A strip is `RULER_POINTS` wide. Labels read in display units relative to the ruler origin, a
//! pattern position the user can move by dragging the square where the strips meet. Pressing on a
//! strip and dragging into the canvas places a guide (see `guides`).

use egui::epaint::TextShape;
use egui::{Align2, Color32, FontId, Key, Painter, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use glam::{DVec2, dvec2};
use seamwright_doc::Unit;
use seamwright_render::canvas::{CanvasPalette, Rgba, Viewport};
use std::f32::consts::FRAC_PI_2;

use crate::DisplayUnits;
use crate::shortcuts::claim_escape;

/// The width of a ruler strip and the side of the corner square, in points.
pub(super) const RULER_POINTS: f32 = 20.0;

/// The least distance between two major ticks, in points.
const MIN_MAJOR_POINTS: f64 = 60.0;

/// The number of parts a major interval is divided into, except for a spacing that starts with 2.
const MINOR_PARTS: i64 = 5;

/// The number of parts of a major interval whose spacing is 2 times a power of ten.
const TWO_PARTS: i64 = 2;

/// The length of a major tick, in points.
const MAJOR_TICK_POINTS: f32 = 10.0;

/// The length of a minor tick, in points.
const MINOR_TICK_POINTS: f32 = 5.0;

/// The size of the label font, in points.
const LABEL_POINTS: f32 = 9.0;

/// One tick of a ruler.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Tick {
    /// The position along the ruler, in display units from the ruler origin.
    pub at: f64,
    /// Whether the tick is a major tick, which carries a label.
    pub major: bool,
}

/// The major spacing in display units and the number of parts it is divided into: the smallest of
/// 1, 2 or 5 times a power of ten that is at least `MIN_MAJOR_POINTS` points long at
/// `points_per_unit`.
fn major_spacing(points_per_unit: f64) -> (f64, i64) {
    let least = MIN_MAJOR_POINTS / points_per_unit;
    let decade = 10f64.powi(least.log10().floor() as i32);
    for (factor, parts) in [
        (1.0, MINOR_PARTS),
        (2.0, TWO_PARTS),
        (5.0, MINOR_PARTS),
        (10.0, MINOR_PARTS),
    ] {
        if factor * decade * points_per_unit >= MIN_MAJOR_POINTS * (1.0 - 1e-9) {
            return (factor * decade, parts);
        }
    }
    (10.0 * decade, MINOR_PARTS)
}

/// The ticks of a ruler that shows the display-unit range `view_start` to `view_end` at
/// `points_per_unit`, in ascending order. A range or scale that is not finite and positive has no
/// ticks.
pub(super) fn ruler_ticks(view_start: f64, view_end: f64, points_per_unit: f64) -> Vec<Tick> {
    let valid = view_start.is_finite()
        && view_end.is_finite()
        && points_per_unit.is_finite()
        && points_per_unit > 0.0
        && view_end > view_start;
    if !valid {
        return Vec::new();
    }
    let (spacing, parts) = major_spacing(points_per_unit);
    let step = spacing / parts as f64;
    let first = (view_start / step).ceil() as i64;
    let last = (view_end / step).floor() as i64;
    (first..=last)
        .map(|index| Tick {
            at: index as f64 * step,
            major: index.rem_euclid(parts) == 0,
        })
        .collect()
}

/// The label of a major tick on the left ruler, rotated a quarter turn so that it reads upwards.
/// Its extent across the strip is one line of text whatever its length; a horizontal label of
/// four or five characters would be wider than the strip. The label starts at `foot` and runs
/// up the strip.
fn left_label(painter: &Painter, label: String, foot: Pos2, colour: Color32) -> TextShape {
    let galley = painter.layout_no_wrap(label, FontId::proportional(LABEL_POINTS), colour);
    TextShape::new(foot, galley, colour).with_angle(-FRAC_PI_2)
}

/// The text of the label of a major tick at `at` display units on a ruler whose major spacing is
/// `spacing` display units: as many decimals as the spacing needs.
fn tick_label(at: f64, spacing: f64) -> String {
    let decimals = if spacing >= 1.0 {
        0
    } else {
        (-spacing.log10()).ceil() as usize
    };
    format!("{at:.decimals$}")
}

/// The areas of a canvas with rulers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Strips {
    /// The square where the strips meet.
    pub corner: Rect,
    /// The strip along the top edge, which places horizontal guides.
    pub top: Rect,
    /// The strip along the left edge, which places vertical guides.
    pub left: Rect,
    /// What is left of the canvas.
    pub inner: Rect,
}

/// The strips of the canvas area `rect`.
pub(super) fn strips(rect: Rect) -> Strips {
    let side = vec2(RULER_POINTS, RULER_POINTS);
    Strips {
        corner: Rect::from_min_size(rect.min, side),
        top: Rect::from_min_max(
            pos2(rect.min.x + RULER_POINTS, rect.min.y),
            pos2(rect.max.x, rect.min.y + RULER_POINTS),
        ),
        left: Rect::from_min_max(
            pos2(rect.min.x, rect.min.y + RULER_POINTS),
            pos2(rect.min.x + RULER_POINTS, rect.max.y),
        ),
        inner: Rect::from_min_max(rect.min + side, rect.max),
    }
}

/// What a gesture on the rulers asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum RulerEvent {
    /// The corner square is dragged: the ruler origin follows the pointer.
    SetOrigin(Pos2),
    /// The corner square was double-clicked: the ruler origin returns to the pattern origin.
    ResetOrigin,
    /// A strip is dragged or released.
    Guide {
        /// Whether the guide is vertical, placed from the left strip.
        vertical: bool,
        /// The pointer position.
        at: Pos2,
        /// Whether the button went up in this frame.
        released: bool,
    },
}

/// Registers the corner square and the two strips as widgets over the canvas `rect` and returns
/// what this frame's gestures on them ask for. A drag from a strip that an Escape press stops asks
/// for nothing. `corner_name` is the accessible name of the corner.
pub(super) fn interact(ui: &mut Ui, rect: Rect, corner_name: &str, salt: u64) -> Vec<RulerEvent> {
    let areas = strips(rect);
    let id = ui.scope_id().with(("canvas_rulers", salt));
    let pointer = ui.input(|input| input.pointer.latest_pos());
    let mut events = Vec::new();
    let corner = ui.interact(areas.corner, id.with("corner"), Sense::click_and_drag());
    let corner = corner.accessible_name(corner_name);
    if corner.double_clicked() {
        events.push(RulerEvent::ResetOrigin);
    } else if corner.dragged()
        && let Some(at) = pointer
    {
        events.push(RulerEvent::SetOrigin(at));
    }
    for (vertical, area) in [(false, areas.top), (true, areas.left)] {
        let strip = ui.interact(area, id.with(vertical), Sense::drag());
        let released = strip.drag_stopped();
        if strip.dragged() {
            claim_escape(ui.ctx());
        }
        // A drag that the toolkit stops with an Escape press places no guide.
        let cut_short = released && ui.input(|input| input.key_pressed(Key::Escape));
        if !cut_short
            && (strip.dragged() || released)
            && let Some(at) = pointer
        {
            events.push(RulerEvent::Guide {
                vertical,
                at,
                released,
            });
        }
    }
    events
}

#[cfg(test)]
mod tests;

/// The toolkit colour of `colour`, which holds premultiplied channels.
fn paint_colour(colour: Rgba) -> Color32 {
    let [r, g, b, a] = colour.0;
    Color32::from_rgba_premultiplied(r, g, b, a)
}

/// What the rulers are drawn from.
pub(super) struct RulerView<'a> {
    /// The canvas area on screen.
    pub rect: Rect,
    /// The part of the pattern plane shown.
    pub view: &'a Viewport,
    /// The pattern position the labels count from, in millimetres.
    pub origin: DVec2,
    /// The units the labels are shown in.
    pub units: &'a DisplayUnits,
    /// The colours.
    pub palette: &'a CanvasPalette,
}

impl RulerView<'_> {
    /// The number of points that one display unit spans at the current zoom.
    fn points_per_unit(&self) -> f64 {
        self.view.zoom * self.units.from_display(Unit::Millimetre, 1.0)
    }

    /// The display-unit range, from the ruler origin, that the visible box spans on the x axis,
    /// or on the y axis when `vertical` is set.
    fn range(&self, vertical: bool) -> (f64, f64) {
        let visible = self.view.visible();
        let (low, high, origin) = if vertical {
            (visible.min.y, visible.max.y, self.origin.y)
        } else {
            (visible.min.x, visible.max.x, self.origin.x)
        };
        (
            self.units.to_display(Unit::Millimetre, low - origin),
            self.units.to_display(Unit::Millimetre, high - origin),
        )
    }

    /// The screen position along the axis of the tick at `at` display units.
    fn screen_along(&self, vertical: bool, at: f64) -> f32 {
        let millimetres = self.units.from_display(Unit::Millimetre, at);
        if vertical {
            let screen = self.view.to_screen(dvec2(0.0, self.origin.y + millimetres));
            self.rect.min.y + screen.y as f32
        } else {
            let screen = self.view.to_screen(dvec2(self.origin.x + millimetres, 0.0));
            self.rect.min.x + screen.x as f32
        }
    }

    /// Draws the strips and the corner square.
    pub(super) fn paint(&self, painter: &Painter) {
        let areas = strips(self.rect);
        let fill = paint_colour(self.palette.background);
        let line = Stroke::new(1.0, paint_colour(self.palette.grid_major));
        let text = paint_colour(self.palette.text);
        for area in [areas.corner, areas.top, areas.left] {
            painter.rect_filled(area, 0.0, fill);
        }
        painter.line_segment([areas.top.left_bottom(), areas.top.right_bottom()], line);
        painter.line_segment([areas.left.right_top(), areas.left.right_bottom()], line);
        let scale = self.points_per_unit();
        let (spacing, _) = major_spacing(scale);
        for vertical in [false, true] {
            let clip = if vertical { areas.left } else { areas.top };
            let painter = painter.with_clip_rect(clip);
            let (start, end) = self.range(vertical);
            for tick in ruler_ticks(start, end, scale) {
                let along = self.screen_along(vertical, tick.at);
                let length = if tick.major {
                    MAJOR_TICK_POINTS
                } else {
                    MINOR_TICK_POINTS
                };
                let (from, to) = if vertical {
                    let edge = clip.max.x;
                    (pos2(edge, along), pos2(edge - length, along))
                } else {
                    let edge = clip.max.y;
                    (pos2(along, edge), pos2(along, edge - length))
                };
                painter.line_segment([from, to], line);
                if tick.major {
                    let label = tick_label(tick.at, spacing);
                    if vertical {
                        let foot = pos2(clip.min.x + 1.0, along - 1.0);
                        painter.add(left_label(&painter, label, foot, text));
                    } else {
                        painter.text(
                            pos2(along + 2.0, clip.min.y + 1.0),
                            Align2::LEFT_TOP,
                            label,
                            FontId::proportional(LABEL_POINTS),
                            text,
                        );
                    }
                }
            }
        }
    }
}

/// The pattern coordinate, in millimetres, of the tick nearest to `world` on one axis of rulers
/// whose origin on that axis is `origin` millimetres, at `zoom` points per millimetre.
pub(super) fn snap_to_tick(world: f64, origin: f64, units: &DisplayUnits, zoom: f64) -> f64 {
    let scale = zoom * units.from_display(Unit::Millimetre, 1.0);
    let relative = units.to_display(Unit::Millimetre, world - origin);
    let reach = MIN_MAJOR_POINTS / scale;
    ruler_ticks(relative - reach, relative + reach, scale)
        .into_iter()
        .min_by(|a, b| (a.at - relative).abs().total_cmp(&(b.at - relative).abs()))
        .map_or(world, |tick| {
            origin + units.from_display(Unit::Millimetre, tick.at)
        })
}
