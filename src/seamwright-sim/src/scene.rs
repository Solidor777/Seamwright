// SPDX-License-Identifier: GPL-3.0-only
//! The solver scene of a document: its cloth, its pins and its primitives.

use seamwright_doc::Document;
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::scene::solid_of;

use crate::cloth::PieceCloth;
use crate::fabric::COTTON;
use crate::place::resolve_pins;
use crate::seams::{ripple, sim_seams};
use crate::solver::{SimPiece, SimScene};

#[cfg(test)]
mod tests;

/// The scene a run starts from: one piece per cloth with its pins bound to points of the cloth, every
/// primitive of `document` as a solid in object order, the cotton fabric, and the ties of each seam of
/// `document` along the cloth, read against `geometry`. A seam with a piece that has no cloth in
/// `cloths` is left out. A flat piece of a group of seamed pieces that has a tie longer than
/// 5 millimetres starts with a ripple of at most 1 mm out of its plane.
///
/// A `sim.pin` pulls the point of its piece's cloth at its anchor toward its place with a
/// spring of the pin's one strength. For a pin to another piece or spot of cloth the same spring
/// pulls the target triangle back with an equal and opposite force, and a split other than one half
/// adds to that: once the held point is more than 2 mm from its aim (in full from 4 mm) it moves
/// pull from one side to the other, up to a limit. Two pins on one point both pull. A pin whose piece or target piece has no cloth in `cloths` is left out.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_sim::sim_scene;
///
/// let document = Document::new();
/// let scene = sim_scene(&document, &PatternGeometry::build(&document), &[]);
/// assert!(scene.pieces.is_empty() && scene.solids.is_empty());
/// ```
pub fn sim_scene(
    document: &Document,
    geometry: &PatternGeometry,
    cloths: &[PieceCloth],
) -> SimScene {
    seamwright_prof::scope!(crate::prof::SIM, "sim.scene");
    let thickness_mm = COTTON.thickness_m * 1000.0;
    let pins = resolve_pins(document, cloths, thickness_mm);
    let mut pieces: Vec<SimPiece> = cloths
        .iter()
        .zip(pins)
        .map(|(cloth, pins)| SimPiece {
            piece: cloth.piece,
            rest: cloth.mesh.vertices.clone(),
            triangles: cloth.mesh.triangles.clone(),
            positions: cloth.positions.clone(),
            pins: pins.into_iter().map(|(_, pin)| pin).collect(),
        })
        .collect();
    let seams = sim_seams(document, geometry, cloths);
    ripple(&mut pieces, &seams);
    SimScene {
        pieces,
        solids: document.objects().filter_map(solid_of).collect(),
        fabric: COTTON,
        seams,
    }
}
