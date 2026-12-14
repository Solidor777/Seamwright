// SPDX-License-Identifier: GPL-3.0-only
//! The solver scene of a document: its cloth, its pins and its primitives.

use glam::DVec2;
use seamwright_doc::Document;
use seamwright_doc::cloth::{ClothKinds, PinView};
use seamwright_doc::scene::solid_of;

use crate::cloth::PieceCloth;
use crate::fabric::COTTON;
use crate::mesh::PieceMesh;
use crate::place::resolve;
use crate::solver::{SimPiece, SimPin, SimScene};

#[cfg(test)]
mod tests;

/// The index of the vertex of `mesh` nearest `anchor`, in pattern millimetres. The lower index
/// wins a tie.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_sim::mesh::PieceMesh;
/// use seamwright_sim::nearest_vertex;
///
/// let mesh = PieceMesh {
///     vertices: vec![DVec2::ZERO, DVec2::new(10.0, 0.0), DVec2::new(0.0, 10.0)],
///     triangles: vec![[0, 1, 2]],
///     boundary: 3,
/// };
/// assert_eq!(nearest_vertex(&mesh, DVec2::new(8.0, 1.0)), 1);
/// ```
pub fn nearest_vertex(mesh: &PieceMesh, anchor: DVec2) -> u32 {
    let mut best = (0, f64::INFINITY);
    for (index, vertex) in mesh.vertices.iter().enumerate() {
        let distance = vertex.distance_squared(anchor);
        if distance < best.1 {
            best = (index as u32, distance);
        }
    }
    best.0
}

/// The scene a run starts from: one piece per cloth with its pins bound to vertices, every
/// primitive of `document` as a solid in object order, and the cotton fabric.
///
/// A `sim.pin` pulls the vertex nearest its anchor ([`nearest_vertex`]) toward its place with a
/// spring of the pin's strength, and for a pin to another piece or spot of cloth the target
/// triangle is pulled back with the pin's target strength; two pins on one vertex both pull. A pin whose piece or target
/// piece has no cloth in `cloths` is left out.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Document;
/// use seamwright_sim::sim_scene;
///
/// let scene = sim_scene(&Document::new(), &[]);
/// assert!(scene.pieces.is_empty() && scene.solids.is_empty());
/// ```
pub fn sim_scene(document: &Document, cloths: &[PieceCloth]) -> SimScene {
    seamwright_prof::scope!(crate::prof::SIM, "sim.scene");
    let thickness_mm = COTTON.thickness_m * 1000.0;
    let mut pins: Vec<Vec<SimPin>> = vec![Vec::new(); cloths.len()];
    for object in document.objects_of_kind(&ClothKinds::new().pin) {
        let Ok(view) = PinView::read(object) else {
            continue;
        };
        if let Some((held, pin)) = resolve(&view, document, cloths, thickness_mm) {
            pins[held].push(pin);
        }
    }
    let pieces = cloths
        .iter()
        .zip(pins)
        .map(|(cloth, pins)| SimPiece {
            piece: cloth.piece,
            rest: cloth.mesh.vertices.clone(),
            triangles: cloth.mesh.triangles.clone(),
            positions: cloth.positions.clone(),
            pins,
        })
        .collect();
    SimScene {
        pieces,
        solids: document.objects().filter_map(solid_of).collect(),
        fabric: COTTON,
    }
}
