// SPDX-License-Identifier: GPL-3.0-only
//! Pointer gestures for the running tool: a press, a drag and a release on the canvas become one
//! whole-gesture tool input in millimetres.
//!
//! While a tool's prompt accepts a pointer pick, primary presses belong to the tool and never
//! reach selection. A drag samples the pointer whenever it has moved `SAMPLE_STEP_POINTS` since
//! the last sample, so a stroke keeps its shape at every zoom. Shift constrains the pointer to
//! the nearest 45 degree direction from the prompt's anchor; the tool applies every other
//! modifier. The press and release positions are then snapped, unless Mod is held or the prompt
//! asks for no snapping; a freehand stroke's samples are not snapped.
//!
//! The second click of a double-click is no pointer input: it is reported as a double-click, so
//! the two clicks give the tool one position.
//!
//! While the prompt accepts an object pick instead, a primary click picks the nearest object of
//! the asked kinds, whatever the canvas mode, and sends it as one object input; a click that
//! finds nothing sends nothing.

use std::collections::BTreeSet;

use egui::{Event, PointerButton, Pos2, Rect};
use glam::DVec2;
use seamwright_cmd::{Modifiers, PickKind, PointerInput, Prompt, ToolInput};
use seamwright_doc::KindId;
use seamwright_doc::pattern::{PatternGeometry, PatternKinds};
use seamwright_render::canvas::snap::constrain_angle;
use seamwright_render::canvas::{PickFilter, Viewport, pick, target_id};

use super::select::{CLICK_SLOP_POINTS, ClickPairs, tolerance_mm, world_of};
use super::snapping::Snapper;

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
    /// The geometry of the shown document, which object picks read.
    pub(super) geometry: Option<&'a PatternGeometry>,
    /// What the running tool asks for, or `None` when no tool runs.
    pub(super) prompt: Option<&'a Prompt>,
    /// The pointer position, when the pointer is over the canvas and nothing covers it.
    pub(super) pointer: Option<Pos2>,
    /// Whether a press may start a gesture: no pan gesture is held.
    pub(super) active: bool,
    /// Snaps the positions the gesture sends.
    pub(super) snap: Snapper<'a>,
    /// The time of the frame, in seconds.
    pub(super) time: f64,
}

/// One thing a frame's pointer events ask of the running tool.
pub(super) enum ToolPick {
    /// An input for the tool.
    Input(ToolInput),
    /// The second click of a double-click, which ends an action that has any number of picks.
    DoubleClick,
}

/// A held primary button.
#[derive(Clone)]
struct Press {
    /// Where the button went down, on screen. The click slop is measured from it.
    start: Pos2,
    /// The pattern point under the press, in millimetres. It stays fixed while the view moves.
    start_world: DVec2,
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
    /// Whether the prompt lets the positions be snapped.
    snap: bool,
}

/// What the canvas remembers between frames about a tool gesture.
#[derive(Default)]
pub(super) struct ToolState {
    /// The held primary button, if any.
    press: Option<Press>,
    /// Where the primary button went down while the prompt asks for an object, on screen.
    object_press: Option<Pos2>,
    /// Tells a double-click from two clicks of a pointer pick.
    clicks: ClickPairs,
}

/// The kinds of the first object pick of `prompt`, or `None` when the prompt takes no object.
fn object_pick(prompt: &Prompt) -> Option<&[KindId]> {
    prompt.accepts.iter().find_map(|pick| match pick {
        PickKind::Object { kinds } => Some(kinds.as_slice()),
        _ => None,
    })
}

/// The filter that reaches the pattern kinds in `kinds`; an empty list reaches every kind.
fn filter_of(kinds: &[KindId]) -> PickFilter {
    let known = PatternKinds::new();
    let any = kinds.is_empty();
    let has = |kind: &KindId| any || kinds.contains(kind);
    PickFilter {
        pieces: has(&known.piece),
        contours: has(&known.contour),
        points: has(&known.point),
        segments: has(&known.segment),
        guides: has(&known.guide),
        ..PickFilter::default()
    }
}

/// The stream flag, the anchor and the snap flag of the first pointer pick of `prompt`, or
/// `None` when the prompt takes no pointer input.
pub(super) fn pointer_pick(prompt: &Prompt) -> Option<(bool, Option<DVec2>, bool)> {
    prompt.accepts.iter().find_map(|pick| match pick {
        PickKind::Pointer {
            stream,
            anchor,
            snap,
        } => Some((*stream, *anchor, *snap)),
        _ => None,
    })
}

/// `point` in millimetres, moved to the nearest 45 degree direction from `anchor` when Shift is
/// held and the anchor is known.
pub(super) fn constrain(anchor: Option<DVec2>, shift: bool, point: DVec2) -> DVec2 {
    match anchor {
        Some(anchor) if shift => constrain_angle(anchor, point, CONSTRAIN_STEP),
        _ => point,
    }
}

impl ToolState {
    /// Forgets the held button, so that its release sends nothing.
    pub(super) fn drop_gesture(&mut self) {
        self.press = None;
        self.object_press = None;
    }

    /// Reads the events of `frame` and returns what they ask of the tool, oldest first.
    ///
    /// A press that moves less than the click slop before its release is a click: both of its
    /// positions are the press. Anything else is a drag.
    pub(super) fn update(&mut self, frame: &ToolFrame<'_>) -> Vec<ToolPick> {
        let Some((stream, anchor, snap)) = frame.prompt.and_then(pointer_pick) else {
            self.press = None;
            let inputs = self.object_inputs(frame).into_iter();
            return inputs.map(ToolPick::Input).collect();
        };
        self.object_press = None;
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
                        last_sample: *pos,
                        samples: if stream { vec![first] } else { Vec::new() },
                        moved: false,
                        stream,
                        anchor,
                        snap,
                    });
                }
                Event::PointerMoved(pos) => {
                    if let Some(press) = &mut self.press {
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
                        let command = modifiers.command;
                        let modifiers = Modifiers {
                            alt: modifiers.alt,
                            shift: modifiers.shift,
                            ..Modifiers::default()
                        };
                        let gesture = (modifiers, command);
                        let snap = frame.snap;
                        let pointer = finish(frame.view, frame.rect, snap, press, *pos, gesture);
                        let double =
                            !pointer.dragged && self.clicks.completes_pair(*pos, frame.time);
                        inputs.push(if double {
                            ToolPick::DoubleClick
                        } else {
                            ToolPick::Input(ToolInput::Pointer(pointer))
                        });
                    }
                }
                _ => {}
            }
        }
        inputs
    }

    /// Reads the events of `frame` for an object pick: a primary press and release that stay
    /// within the click slop pick at the release position. Nothing is sent for an empty spot.
    fn object_inputs(&mut self, frame: &ToolFrame<'_>) -> Vec<ToolInput> {
        let Some(kinds) = frame.prompt.and_then(object_pick) else {
            self.object_press = None;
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
                    self.object_press = Some(*pos);
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    let Some(start) = self.object_press.take() else {
                        continue;
                    };
                    if (*pos - start).length() >= CLICK_SLOP_POINTS {
                        continue;
                    }
                    let at = world_of(frame.view, frame.rect, start);
                    let hit = frame.geometry.and_then(|geometry| {
                        pick(
                            geometry,
                            at,
                            tolerance_mm(frame.view),
                            &filter_of(kinds),
                            &[],
                        )
                    });
                    if let Some(hit) = hit {
                        inputs.push(ToolInput::Object(target_id(hit)));
                    }
                }
                _ => {}
            }
        }
        inputs
    }

    /// The gesture that releasing the held button at the screen position `at` with `keys` held
    /// would complete, built as the release builds it, or `None` while no button is held for a
    /// pointer pick.
    pub(super) fn pending(
        &self,
        (view, rect): (&Viewport, Rect),
        snap: Snapper<'_>,
        at: Pos2,
        keys: &egui::Modifiers,
    ) -> Option<PointerInput> {
        let press = self.press.clone()?;
        let modifiers = Modifiers {
            alt: keys.alt,
            shift: keys.shift,
            ..Modifiers::default()
        };
        Some(finish(
            view,
            rect,
            snap,
            press,
            at,
            (modifiers, keys.command),
        ))
    }
}

/// The gesture of `press` released at the screen position `at` with `modifiers` held, in the
/// part `rect` of the pattern plane that `view` shows, with positions snapped by `snap`.
fn finish(
    view: &Viewport,
    rect: Rect,
    snap: Snapper<'_>,
    mut press: Press,
    at: Pos2,
    (modifiers, command): (Modifiers, bool),
) -> PointerInput {
    let dragged = press.moved;
    let first = press.start_world;
    let last = world_of(view, rect, at);
    let snapper = snap.with_mod(command || !press.snap);
    let nothing = BTreeSet::new();
    let snapped = |point: DVec2| snapper.snap(point, &nothing).point;
    let (press_mm, release_mm) = if dragged {
        let release = constrain(press.anchor, modifiers.shift, last);
        (snapped(first), snapped(release))
    } else {
        let click = snapped(constrain(press.anchor, modifiers.shift, first));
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
        tolerance: tolerance_mm(view),
    }
}
