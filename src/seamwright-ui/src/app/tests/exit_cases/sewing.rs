// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the sewing commands.

use glam::dvec2;
use seamwright_doc::Value;
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::sewing::{SeamView, SewingKinds};

use super::{Before, Case};
use crate::fixtures::Shell;

/// The one seam of the active document, if it has one.
fn seam(shell: &Shell) -> Option<SeamView> {
    let open = shell.app().session().active_document()?;
    let kind = SewingKinds::new().seam;
    let object = open.editor().document().objects_of_kind(&kind).next()?;
    SeamView::read(object).ok()
}

/// Creates two rectangles and sews the bottom edge of one to the bottom edge of the other, which
/// leaves the seam selected.
fn sewn_rectangles(shell: &mut Shell) {
    for x in [0.0, 200.0] {
        let params = [
            ("corner", Value::Point(dvec2(x, 0.0))),
            ("width", Value::mm(100.0)),
            ("height", Value::mm(50.0)),
        ];
        shell.run_pattern("pattern.create_rectangle", &params);
    }
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    let params: Vec<(String, Value)> = ["a", "b"]
        .into_iter()
        .zip(geometry.pieces())
        .flat_map(|(side, piece)| {
            let segment = Value::Ref(Some(piece.outline.edges[0].segment));
            [
                ("contour", Value::Ref(Some(piece.outline.id))),
                ("from", segment.clone()),
                ("to", segment),
                ("from_at", Value::number(0.0)),
                ("to_at", Value::number(1.0)),
                ("forward", Value::Bool(true)),
            ]
            .map(|(name, value)| (format!("{name}_{side}"), value))
        })
        .collect();
    let params: Vec<(&str, Value)> = params
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    shell.run_pattern("sewing.sew", &params);
}

/// Whether the command turned side 1 of the seam round in one undo step.
fn seam_reversed(shell: &Shell, before: &Before) -> bool {
    seam(shell).is_some_and(|seam| seam.sides[0].forward && !seam.sides[1].forward)
        && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
}

/// The rows of the sewing commands.
pub(super) fn cases() -> Vec<Case> {
    vec![
        Case::new("sewing.reverse")
            .setup(|shell, _| sewn_rectangles(shell))
            .check(seam_reversed),
    ]
}
