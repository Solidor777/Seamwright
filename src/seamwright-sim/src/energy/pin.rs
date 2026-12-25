// SPDX-License-Identifier: GPL-3.0-only
//! The pull of a pin on the cloth it holds.
//!
//! A pin holds a point of its piece's cloth ([`ClothSpot`]): x = sum of w_i x_i over the three
//! corners of a mesh triangle, with w the barycentric weights. A force on x goes to the corners in
//! proportion to the weights.
//!
//! Every pin is one spring of strength k on a gap vector g with a rest length L, metres:
//! E = k (|g| - L)^2 / 2. A rest length above 0 lets a pin whose spot starts away from its aim
//! close gradually as the solver shrinks L; at L = 0 the energy is k |g|^2 / 2, a plain quadratic
//! spring with a constant, positive semi-definite Hessian, which keeps the step a single
//! minimisation (Martin et al. 2011, "Example-based elastic materials"; the same form as the grab
//! spring of the solver). The second derivative by g is k (n n^T + (1 - L / |g|) (I - n n^T)) with
//! n the unit gap; its part across the gap is dropped when the gap is shorter than the rest length,
//! where it would be negative, so the matrix stays positive semi-definite (the projection of Choi
//! and Ko 2002, "Stable but responsive cloth").
//!
//! A pin to a place that is not cloth (a point in space or a primitive) is [`PinSpring`]: g is the
//! held point less its place, which is constant.
//!
//! A pin to another spot of cloth, another piece or the same one, is [`ClothPull`]: g is
//! x_h - c(x) - s t n(x) at the positions being solved, with x_h the held point, c the target
//! corners weighted by the barycentric weights, n the target triangle's unit front normal, t the
//! collision thickness in metres and s the side of the target the held point is aimed at (1 in
//! front, -1 behind; the solver keeps it between steps). The held triangle and the target triangle
//! may share vertices. A rigid motion of the whole cloth leaves it unchanged (the normal turns with
//! the triangle), so its forces sum to zero and so do their moments. Its gradient is exact (the
//! normal's derivative included); its matrix is the Gauss-Newton form J^T H J (Nocedal and Wright
//! 2006, "Numerical Optimization", section 10.3), with H the second derivative by g, which is
//! symmetric and positive semi-definite.
//!
//! A pull that is closing may have a [`Guide`], which fixes where along one level direction d the
//! two points meet: with a the held point, b the target point and s the split, it holds
//! c = (1 - s) a + s b at its first value c0 along d, E = k_g ((c - c0) . d)^2 / 2. The held point
//! then travels the share s of the gap along d. It is a force from outside the two spots, so it
//! does not sum to zero over them.

use glam::{DMat3, DVec3};

use crate::place::cloth_point;

/// A point of the cloth: a triangle of mesh vertices and the barycentric weights of the point in it.
#[derive(Clone, Copy)]
pub(crate) struct ClothSpot {
    /// The corners of the triangle, as indices into the positions of all pieces.
    pub(crate) vertices: [u32; 3],
    /// The barycentric weights of the point in those corners.
    pub(crate) weights: DVec3,
}

impl ClothSpot {
    /// The point at the positions `x`, in their unit.
    pub(crate) fn point(&self, x: &[DVec3]) -> DVec3 {
        cloth_point(self.vertices.map(|v| x[v as usize]), self.weights, 0.0)
    }

    /// The derivative `force` of an energy with respect to the point, as each corner's share of it.
    fn shares(&self, force: DVec3) -> [(u32, DVec3); 3] {
        let weights = self.weights.to_array();
        std::array::from_fn(|i| (self.vertices[i], weights[i] * force))
    }

    /// The blocks (row vertex, column vertex, block) in newtons per metre of a spring of
    /// `strength_n_m` on the point, whose second derivative by the point over its strength is
    /// `matrix`. Only one of each mirrored pair is listed.
    fn spring_blocks(
        &self,
        matrix: DMat3,
        strength_n_m: f64,
    ) -> impl Iterator<Item = (u32, u32, DMat3)> {
        let (vertices, weights) = (self.vertices, self.weights.to_array());
        (0..3).flat_map(move |a| {
            (a..3).map(move |b| {
                let block = matrix * (strength_n_m * weights[a] * weights[b]);
                (vertices[a], vertices[b], block)
            })
        })
    }
}

/// The energy of a spring of rest length `rest_m` at the gap `gap` (both metres) over its strength,
/// square metres: |g|^2 / 2, or (|g| - rest)^2 / 2.
fn spring_energy(gap: DVec3, rest_m: f64) -> f64 {
    if rest_m == 0.0 {
        return 0.5 * gap.length_squared();
    }
    let over = gap.length() - rest_m;
    0.5 * over * over
}

/// The derivative of the spring's energy by its gap, over its strength, metres.
fn spring_pull(gap: DVec3, rest_m: f64) -> DVec3 {
    if rest_m == 0.0 {
        return gap;
    }
    gap - rest_m * gap.normalize_or_zero()
}

/// The second derivative of the spring's energy by its gap over its strength, made positive
/// semi-definite, dimensionless.
fn spring_matrix(gap: DVec3, rest_m: f64) -> DMat3 {
    if rest_m == 0.0 {
        return DMat3::IDENTITY;
    }
    let n = gap.normalize_or_zero();
    let along = outer(n);
    along + (DMat3::IDENTITY - along) * (1.0 - rest_m / gap.length()).max(0.0)
}

/// The outer product `a a^T`.
fn outer(a: DVec3) -> DMat3 {
    DMat3::from_cols(a * a.x, a * a.y, a * a.z)
}

/// The spring of one pin to a place.
pub(crate) struct PinSpring {
    /// The held point.
    pub(crate) held: ClothSpot,
    /// The place the held point is pulled to, metres.
    pub(crate) place_m: DVec3,
    /// The spring stiffness, newtons per metre.
    pub(crate) strength_n_m: f64,
    /// The rest length, metres.
    pub(crate) rest_m: f64,
}

impl PinSpring {
    /// The held point less its place at the positions `x` (metres), metres.
    pub(crate) fn gap(&self, x: &[DVec3]) -> DVec3 {
        self.held.point(x) - self.place_m
    }

    /// The energy at the positions `x` (metres), joules.
    pub(crate) fn energy(&self, x: &[DVec3]) -> f64 {
        self.strength_n_m * spring_energy(self.gap(x), self.rest_m)
    }

    /// The derivative of the energy with respect to the positions `x` (metres) of the held
    /// triangle's corners, newtons: each corner and its share.
    pub(crate) fn gradient(&self, x: &[DVec3]) -> [(u32, DVec3); 3] {
        self.held
            .shares(self.strength_n_m * spring_pull(self.gap(x), self.rest_m))
    }

    /// The Newton matrix of the energy at the positions `x` (metres) as blocks (row vertex, column
    /// vertex, block) in newtons per metre. Only one of each mirrored pair is listed; the matrix is
    /// symmetric.
    pub(crate) fn hessian(&self, x: &[DVec3]) -> Vec<(u32, u32, DMat3)> {
        let matrix = spring_matrix(self.gap(x), self.rest_m);
        self.held.spring_blocks(matrix, self.strength_n_m).collect()
    }
}

/// The hold on where the two points of a closing [`ClothPull`] meet along one direction.
pub(crate) struct Guide {
    /// The unit direction it holds along.
    pub(crate) direction: DVec3,
    /// The share of the gap along the direction that the held point travels, 0 to 1.
    pub(crate) split: f64,
    /// The value it holds, metres: `ClothPull::guide_value` when it is made.
    pub(crate) start_m: f64,
    /// The spring stiffness, newtons per metre.
    pub(crate) strength_n_m: f64,
}

/// The pull between a held point of cloth and a point of another triangle, or of the same one.
pub(crate) struct ClothPull {
    /// The held point.
    pub(crate) held: ClothSpot,
    /// The target point. Its triangle may share vertices with the held one.
    pub(crate) target: ClothSpot,
    /// The spring stiffness, newtons per metre.
    pub(crate) strength_n_m: f64,
    /// The distance of the held side from the target, metres: the collision thickness.
    pub(crate) thickness_m: f64,
    /// The side of the target the held point is aimed at: 1 along the target triangle's front
    /// normal, -1 against it.
    pub(crate) side: f64,
    /// The rest length, metres.
    pub(crate) rest_m: f64,
    /// The guide, while the pull has one.
    pub(crate) guide: Option<Guide>,
}

/// The cross product matrix of `a`: `skew(a) * b == a.cross(b)`.
fn skew(a: DVec3) -> DMat3 {
    DMat3::from_cols(a.cross(DVec3::X), a.cross(DVec3::Y), a.cross(DVec3::Z))
}

/// The target triangle of a pull at some positions.
struct Triangle {
    /// The weighted corner point, metres.
    point: DVec3,
    /// The unit front normal, zero for a degenerate triangle.
    normal: DVec3,
    /// The length of the cross product of the first two edges, square metres.
    area2: f64,
    /// The first and second edge from the first corner, metres.
    edges: [DVec3; 2],
}

impl ClothPull {
    /// The distance of the held side's aim along the target's front normal, metres: the thickness
    /// times the side.
    fn offset_m(&self) -> f64 {
        self.side * self.thickness_m
    }

    /// The target triangle at the positions `x`.
    fn triangle(&self, x: &[DVec3]) -> Triangle {
        let [a, b, c] = self.target.vertices.map(|v| x[v as usize]);
        let edges = [b - a, c - a];
        let cross = edges[0].cross(edges[1]);
        Triangle {
            point: self.target.point(x),
            normal: cross.normalize_or_zero(),
            area2: cross.length(),
            edges,
        }
    }

    /// The held point less its aim on the target, at the positions `x` (metres), metres.
    pub(crate) fn gap(&self, x: &[DVec3]) -> DVec3 {
        let triangle = self.triangle(x);
        self.held.point(x) - triangle.point - self.offset_m() * triangle.normal
    }

    /// direction . ((1 - split) a + split b) at the positions `x` (metres), with a the held point
    /// and b the target point, metres.
    pub(crate) fn guide_value(&self, x: &[DVec3], split: f64, direction: DVec3) -> f64 {
        direction.dot((1.0 - split) * self.held.point(x) + split * self.target.point(x))
    }

    /// The energy at the positions `x` (metres), joules.
    pub(crate) fn energy(&self, x: &[DVec3]) -> f64 {
        let mut energy = self.strength_n_m * spring_energy(self.gap(x), self.rest_m);
        if let Some(guide) = &self.guide {
            let value = self.guide_value(x, guide.split, guide.direction) - guide.start_m;
            energy += 0.5 * guide.strength_n_m * value * value;
        }
        energy
    }

    /// The gap of the held point from its place on the target and its derivative with respect to
    /// each vertex it depends on, merged so that a vertex appears once.
    fn gap_rows(&self, x: &[DVec3]) -> (DVec3, Vec<(u32, DMat3)>) {
        let triangle = self.triangle(x);
        let gap = self.gap(x);
        let [e1, e2] = triangle.edges;
        let project = DMat3::IDENTITY
            - DMat3::from_cols(
                triangle.normal * triangle.normal.x,
                triangle.normal * triangle.normal.y,
                triangle.normal * triangle.normal.z,
            );
        let turn = if triangle.area2 > 0.0 {
            self.offset_m() / triangle.area2
        } else {
            0.0
        };
        let cross_derivative = [skew(e2) - skew(e1), -skew(e2), skew(e1)];
        let held = self.held.weights.to_array().into_iter().enumerate();
        let mut rows: Vec<(u32, DMat3)> = held
            .map(|(corner, weight)| {
                let block = DMat3::from_diagonal(DVec3::splat(weight));
                (self.held.vertices[corner], block)
            })
            .collect();
        for (corner, weight) in self.target.weights.to_array().into_iter().enumerate() {
            let block = DMat3::from_diagonal(DVec3::splat(-weight))
                - project * cross_derivative[corner] * turn;
            let vertex = self.target.vertices[corner];
            match rows.iter_mut().find(|row| row.0 == vertex) {
                Some(row) => row.1 += block,
                None => rows.push((vertex, block)),
            }
        }
        (gap, rows)
    }

    /// The weight of `vertex` in the point the guide of split `split` holds.
    fn guide_weight(&self, vertex: u32, split: f64) -> f64 {
        let of = |spot: &ClothSpot| -> f64 {
            let corners = spot.vertices.iter().zip(spot.weights.to_array());
            corners.filter(|(v, _)| **v == vertex).map(|(_, w)| w).sum()
        };
        (1.0 - split) * of(&self.held) + split * of(&self.target)
    }

    /// The derivative of the energy with respect to the positions of the vertices it depends on,
    /// newtons: the vertex and its share. Each vertex appears once.
    pub(crate) fn gradient(&self, x: &[DVec3]) -> Vec<(u32, DVec3)> {
        let (gap, rows) = self.gap_rows(x);
        let pull = self.strength_n_m * spring_pull(gap, self.rest_m);
        let mut shares: Vec<(u32, DVec3)> = rows
            .iter()
            .map(|(vertex, jacobian)| (*vertex, jacobian.transpose() * pull))
            .collect();
        if let Some(guide) = &self.guide {
            let value = self.guide_value(x, guide.split, guide.direction) - guide.start_m;
            let force = guide.strength_n_m * value * guide.direction;
            for (vertex, share) in &mut shares {
                *share += self.guide_weight(*vertex, guide.split) * force;
            }
        }
        shares
    }

    /// The Newton matrix of the energy at the positions `x` (metres) as blocks (row vertex, column
    /// vertex, block) in newtons per metre: the Gauss-Newton form of the spring and the matrix of
    /// the guide, over the upper triangle of the rows of the gap's derivative. Only one of each
    /// mirrored pair is listed; the matrix is symmetric.
    pub(crate) fn hessian(&self, x: &[DVec3]) -> Vec<(u32, u32, DMat3)> {
        let (gap, rows) = self.gap_rows(x);
        let inner = spring_matrix(gap, self.rest_m) * self.strength_n_m;
        let mut blocks = Vec::new();
        for (a, (va, ja)) in rows.iter().enumerate() {
            for (vb, jb) in &rows[a..] {
                let mut block = ja.transpose() * inner * *jb;
                if let Some(guide) = &self.guide {
                    let weights =
                        self.guide_weight(*va, guide.split) * self.guide_weight(*vb, guide.split);
                    block += outer(guide.direction) * (guide.strength_n_m * weights);
                }
                blocks.push((*va, *vb, block));
            }
        }
        blocks
    }
}

#[cfg(test)]
mod tests;
