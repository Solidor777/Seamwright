// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the seam kind.

use std::sync::Arc;

use glam::{DVec2, dvec2};

use super::{NAMESPACE, SECTION_VERSION, SeamView, SewingKinds, kind_schemas};
use crate::fixtures::{insert_rect_piece, label, pattern_catalog};
use crate::pattern::{ContourPlace, ContourView, PieceView, SeamSide};
use crate::{EditError, Editor, Namespace, SectionSchema};

#[test]
fn a_seam_reads_back_the_values_it_wrote() {
    let mut catalog = (*pattern_catalog()).clone();
    catalog
        .add_section(SectionSchema::new(
            Namespace::new(NAMESPACE).unwrap(),
            SECTION_VERSION,
        ))
        .unwrap();
    for kind in kind_schemas() {
        catalog.add_kind(kind).unwrap();
    }
    let mut editor = Editor::new(Arc::new(catalog));
    let (seam, view) = editor
        .edit(&label(), None, |tx| {
            let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 60.0), "Front");
            let outline = PieceView::read(tx.document().object(piece).unwrap())
                .unwrap()
                .outline;
            let segments = ContourView::read(tx.document().object(outline).unwrap())
                .unwrap()
                .segments;
            let side = |segment, from, to, forward| SeamSide {
                contour: outline,
                from: ContourPlace {
                    segment,
                    fraction: from,
                },
                to: ContourPlace {
                    segment,
                    fraction: to,
                },
                forward,
            };
            let view = SeamView {
                sides: [
                    side(segments[0], 0.25, 0.75, true),
                    side(segments[2], 1.0, 0.0, false),
                ],
                locked: false,
                sewn: true,
                pulls_n: vec![1.5, 0.0],
            };
            let seam = tx.insert(&SewingKinds::new().seam, view.values())?;
            Ok::<_, EditError>((seam, view))
        })
        .unwrap();
    let object = editor.document().object(seam).unwrap();
    assert_eq!(SeamView::read(object).unwrap(), view);
}
