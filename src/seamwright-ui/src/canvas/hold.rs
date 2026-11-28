// SPDX-License-Identifier: GPL-3.0-only
//! The held primary button shared by object drags and the transform frame: where it went down,
//! where the pointer is, whether it moved beyond the click slop, the gesture its runs share and
//! whether Escape ended it, together with the reading of the press, move, release and Escape
//! events that maintains that state.

use egui::{Event, Key, PointerButton, Pos2, Rect};
use seamwright_doc::GestureId;

use super::drag::Effect;
use super::select::CLICK_SLOP_POINTS;

/// The conditions under which a primary press may start a hold.
pub(super) struct PressGate {
    /// The canvas area on screen.
    pub(super) rect: Rect,
    /// The pointer position, when the pointer is over the canvas and nothing covers it.
    pub(super) pointer: Option<Pos2>,
    /// Whether a press may start a gesture: no pan gesture is held and no handle took the press.
    pub(super) active: bool,
    /// Whether a tool runs. A running tool owns the primary button.
    pub(super) tool_running: bool,
}

/// A held primary button that went down on something that `T` describes.
pub(super) struct Hold<T> {
    /// Where the button went down, on screen.
    start: Pos2,
    /// Where the pointer is now, on screen.
    pub(super) current: Pos2,
    /// Whether the pointer has moved beyond the click slop.
    moved: bool,
    /// The gesture of the drag, once it has started.
    pub(super) gesture: Option<GestureId>,
    /// Whether Escape ended the drag. The button stays held until its release.
    cancelled: bool,
    /// What the press took, and what the gesture has done so far.
    pub(super) data: T,
}

impl<T> Hold<T> {
    /// The hold of a press at `pos` that took `data`.
    fn new(pos: Pos2, data: T) -> Self {
        Self {
            start: pos,
            current: pos,
            moved: false,
            gesture: None,
            cancelled: false,
            data,
        }
    }

    /// Whether the drag runs: the pointer moved beyond the click slop and Escape has not ended it.
    pub(super) fn is_running(&self) -> bool {
        self.moved && !self.cancelled
    }

    /// The gesture of this hold, started on first use.
    pub(super) fn gesture(&mut self) -> GestureId {
        *self.gesture.get_or_insert_with(GestureId::fresh)
    }

    /// Moves the pointer to `pos` and notes whether it left the click slop.
    fn track(&mut self, pos: Pos2) {
        self.current = pos;
        self.moved |= (pos - self.start).length() >= CLICK_SLOP_POINTS;
    }
}

/// Reads `events` into `slot`, oldest first, and returns whether the primary button was
/// released.
///
/// A primary press inside the gate calls `press` with its position; the hold it returns replaces
/// `slot`, and `None` leaves no hold. A move or a release tracks the pointer. Escape ends the
/// hold and queues `Effect::Cancel` on `effects` when its gesture has started. The caller drops
/// the hold after it has acted on a release.
pub(super) fn read_events<T>(
    slot: &mut Option<Hold<T>>,
    events: &[Event],
    gate: &PressGate,
    effects: &mut Vec<Effect>,
    mut press: impl FnMut(Pos2) -> Option<T>,
) -> bool {
    let mut released = false;
    for event in events {
        match event {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers,
            } if gate.active
                && gate.pointer.is_some()
                && gate.rect.contains(*pos)
                && !gate.tool_running
                && !modifiers.alt =>
            {
                *slot = press(*pos).map(|data| Hold::new(*pos, data));
            }
            Event::PointerMoved(pos) => {
                if let Some(hold) = slot {
                    hold.track(*pos);
                }
            }
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                ..
            } => {
                if let Some(hold) = slot {
                    hold.track(*pos);
                    released = true;
                }
            }
            Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            } => {
                if let Some(hold) = slot
                    && !hold.cancelled
                {
                    hold.cancelled = true;
                    if let Some(gesture) = hold.gesture {
                        effects.push(Effect::Cancel(gesture));
                    }
                }
            }
            _ => {}
        }
    }
    released
}
