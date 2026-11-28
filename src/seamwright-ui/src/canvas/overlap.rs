// SPDX-License-Identifier: GPL-3.0-only
//! The overlap list: the popup an Alt-click opens with every object under the pointer, so an
//! object hidden under another can be chosen.

use egui::{Area, Context, Frame, Id, Key, Order, Pos2};
use seamwright_doc::ObjectId;
use seamwright_render::canvas::{PickTarget, target_id};

/// The objects under the pointer at an Alt-click, best hit first.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct OverlapList {
    /// Where the pointer was, on screen; the popup opens here.
    pub(super) at: Pos2,
    /// The hits, in the order of `pick_all`.
    pub(super) hits: Vec<PickTarget>,
}

/// What the user did with the overlap list in one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OverlapOutcome {
    /// The list stays open.
    Open,
    /// Escape or a click elsewhere closed the list.
    Closed,
    /// An entry was chosen: `object` is its object and `add` says Shift was held, so the
    /// object joins the selection instead of replacing it.
    Chosen {
        /// The chosen object.
        object: ObjectId,
        /// Whether the object is added to the selection.
        add: bool,
    },
}

/// Shows `list` as a popup of one button per entry of `labels` (one label per hit, in order)
/// and reports what the user did. `id_salt` keeps the popups of two views apart.
pub(super) fn show(
    ctx: &Context,
    id_salt: u64,
    list: &OverlapList,
    labels: &[String],
) -> OverlapOutcome {
    let mut outcome = OverlapOutcome::Open;
    let area = Area::new(Id::unique(("canvas_overlap_list", id_salt)))
        .order(Order::Foreground)
        .fixed_pos(list.at)
        .show(ctx, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                for (target, label) in list.hits.iter().zip(labels) {
                    if ui.button(label).clicked() {
                        let add = ui.input(|input| input.modifiers.shift);
                        let object = target_id(*target);
                        outcome = OverlapOutcome::Chosen { object, add };
                    }
                }
            });
        });
    if outcome == OverlapOutcome::Open
        && ctx.input(|input| {
            let pressed_elsewhere = input.pointer.any_pressed()
                && input
                    .pointer
                    .interact_pos()
                    .is_some_and(|at| at != list.at && !area.response.rect.contains(at));
            input.key_pressed(Key::Escape) || pressed_elsewhere
        })
    {
        outcome = OverlapOutcome::Closed;
    }
    outcome
}
