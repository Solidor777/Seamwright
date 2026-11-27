// SPDX-License-Identifier: GPL-3.0-only
//! Pointer gestures for the running tool: a press, a drag and a release on the canvas become one
//! whole-gesture tool input in millimetres.
//!
//! While a tool's prompt accepts a pointer pick, primary presses belong to the tool and never
//! reach selection. A drag samples the pointer whenever it has moved `SAMPLE_STEP_POINTS` since
//! the last sample, so a stroke keeps its shape at every zoom. Shift constrains the pointer to
//! the nearest 45 degree direction from the prompt's anchor; the tool applies every other
//! modifier.

use egui::{Event, PointerButton, Pos2, Rect};
use glam::DVec2;
use seamwright_cmd::{Modifiers, PickKind, PointerInput, Prompt, ToolInput};
use seamwright_render::canvas::Viewport;

use super::select::{CLICK_SLOP_POINTS, tolerance_mm, world_of};

/// The distance the pointer moves between two samples of a stroke, in screen points.
const SAMPLE_STEP_POINTS: f32 = 0.5;

/// The sector of a constrained direction, in radians: a quarter of a right angle.
const CONSTRAIN_STEP: f64 = std::f64::consts::FRAC_PI_4;

/// What one frame of the canvas gives the tool gesture logic.
pub(super) struct ToolFrame<'a> {
    /// The input events of the frame, oldest first.
    pub(super) events: &'a [Event],
    /// The canvas area on screen.
    pub(super) rect: Rect,
    /// The part of the pattern plane shown.
    pub(super) view: &'a Viewport,
    /// What the running tool asks for, or `None` when no tool runs.
    pub(super) prompt: Option<&'a Prompt>,
    /// The pointer position, when the pointer is over the canvas and nothing covers it.
    pub(super) pointer: Option<Pos2>,
    /// Whether a press may start a gesture: no pan gesture is held.
    pub(super) active: bool,
}

/// A held primary button.
struct Press {
    /// Where the button went down, on screen. The click slop is measured from it.
    start: Pos2,
    /// The pattern point under the press, in millimetres. It stays fixed while the view moves.
    start_world: DVec2,
    /// Where the pointer is now.
    current: Pos2,
    /// Where the last sample was taken.
    last_sample: Pos2,
    /// Every sampled position, in millimetres. Empty unless the prompt asked for a stream.
    samples: Vec<DVec2>,
    /// Whether the pointer has moved beyond the click slop.
    moved: bool,
    /// Whether the prompt asked for every sampled position.
    stream: bool,
    /// The position that Shift constrains against, in millimetres.
    anchor: Option<DVec2>,
}

/// What the canvas remembers between frames about a tool gesture.
#[derive(Default)]
pub(super) struct ToolState {
    /// The held primary button, if any.
    press: Option<Press>,
}

/// The stream flag and the anchor of the first pointer pick of `prompt`, or `None` when the
/// prompt takes no pointer input.
pub(super) fn pointer_pick(prompt: &Prompt) -> Option<(bool, Option<DVec2>)> {
    prompt.accepts.iter().find_map(|pick| match pick {
        PickKind::Pointer { stream, anchor } => Some((*stream, *anchor)),
        _ => None,
    })
}

/// The point at the distance of `point` from `anchor` along the nearest multiple of 45 degrees to
/// the direction from `anchor` to `point`, in millimetres.
fn constrained(anchor: DVec2, point: DVec2) -> DVec2 {
    let offset = point - anchor;
    let steps = (offset.y.atan2(offset.x) / CONSTRAIN_STEP).round();
    let angle = steps * CONSTRAIN_STEP;
    anchor + DVec2::new(angle.cos(), angle.sin()) * offset.length()
}

/// `point` in millimetres, moved to the nearest 45 degree direction from `anchor` when Shift is
/// held and the anchor is known.
pub(super) fn constrain(anchor: Option<DVec2>, shift: bool, point: DVec2) -> DVec2 {
    match anchor {
        Some(anchor) if shift => constrained(anchor, point),
        _ => point,
    }
}

impl ToolState {
    /// Reads the events of `frame` and returns the tool inputs they complete, oldest first.
    ///
    /// A press that moves less than the click slop before its release is a click: both of its
    /// positions are the press. Anything else is a drag.
    pub(super) fn update(&mut self, frame: &ToolFrame<'_>) -> Vec<ToolInput> {
        let Some((stream, anchor)) = frame.prompt.and_then(pointer_pick) else {
            self.press = None;
            return Vec::new();
        };
        let mut inputs = Vec::new();
        for event in frame.events {
            match event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } if frame.active && frame.pointer.is_some() && frame.rect.contains(*pos) => {
                    let first = world_of(frame.view, frame.rect, *pos);
                    self.press = Some(Press {
                        start: *pos,
                        start_world: first,
                        current: *pos,
                        last_sample: *pos,
                        samples: if stream { vec![first] } else { Vec::new() },
                        moved: false,
                        stream,
                        anchor,
                    });
                }
                Event::PointerMoved(pos) => {
                    if let Some(press) = &mut self.press {
                        press.current = *pos;
                        press.moved |= (*pos - press.start).length() >= CLICK_SLOP_POINTS;
                        if press.stream && (*pos - press.last_sample).length() >= SAMPLE_STEP_POINTS
                        {
                            press.samples.push(world_of(frame.view, frame.rect, *pos));
                            press.last_sample = *pos;
                        }
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers,
                } => {
                    if let Some(press) = self.press.take() {
                        let modifiers = Modifiers {
                            alt: modifiers.alt,
                            shift: modifiers.shift,
                            ..Modifiers::default()
                        };
                        inputs.push(ToolInput::Pointer(finish(frame, press, *pos, modifiers)));
                    }
                }
                _ => {}
            }
        }
        inputs
    }

    /// The line the pointer is drawing, in millimetres, or `None` while no drag is in
    /// progress: the sampled stroke for a stream, else a line from the press to the pointer.
    pub(super) fn drag_line(&self, rect: Rect, view: &Viewport) -> Option<Vec<DVec2>> {
        let press = self.press.as_ref().filter(|press| press.moved)?;
        if press.stream {
            return Some(press.samples.clone());
        }
        Some(vec![press.start_world, world_of(view, rect, press.current)])
    }
}

/// The gesture of `press` released at the screen position `at` with `modifiers` held.
fn finish(frame: &ToolFrame<'_>, mut press: Press, at: Pos2, modifiers: Modifiers) -> PointerInput {
    let dragged = press.moved;
    let first = press.start_world;
    let last = world_of(frame.view, frame.rect, at);
    let (press_mm, release_mm) = if dragged {
        (first, constrain(press.anchor, modifiers.shift, last))
    } else {
        let click = constrain(press.anchor, modifiers.shift, first);
        (click, click)
    };
    if press.stream && press.samples.last() != Some(&last) {
        press.samples.push(last);
    }
    PointerInput {
        press: press_mm,
        release: release_mm,
        samples: press.samples,
        dragged,
        modifiers,
        tolerance: tolerance_mm(frame.view),
    }
}
