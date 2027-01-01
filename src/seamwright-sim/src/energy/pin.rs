// SPDX-License-Identifier: GPL-3.0-only
//! The pull of a pin on the cloth it holds.
//!
//! A pin holds a point of its piece's cloth ([`ClothSpot`]): x = sum of w_i x_i over the three
//! corners of a mesh triangle, with w the barycentric weights. A force on x goes to the corners in
//! proportion to the weights.
//!
//! Every pin is one spring of strength k on a gap vector g, metres, whose pull is capped by the
//! gap's length l = |g| alone ([`PullLaw`]). With F the far pull in newtons and D = [`NEAR_M`]:
//!
//! cap(l) = F + max(0, k D - F) clamp((2 D - l) / D, 0, 1), and the pull is min(k l, cap(l))
//! along g.
//!
//! So a gap up to D is a plain spring, a strong spring's pull then falls on a straight line to F at
//! 2 D, and farther off it is F. A spring whose pull at D is not above F is the plain spring until
//! it reaches F. Nothing is kept between steps. A plain spring ([`PullLaw::plain`], F infinite)
//! has a constant, positive semi-definite Hessian, which keeps the step a single minimisation
//! (Martin et al. 2011, "Example-based elastic materials"; the same form as the grab spring of the
//! solver). With a finite F the matrix is the secant stiffness ([`PullLaw::matrix`]).
//!
//! The pull of a pin also has a damping coefficient c, N s/m, on the speed at which the gap's length
//! changes (Baraff and Witkin 1998, "Large Steps in Cloth Simulation": damping along the derivative
//! of the condition, here the length l). Over a step of h seconds that starts at the length l0 it
//! adds c (l - l0) / h along g, the derivative of the energy c (l - l0)^2 / (2 h). With P the pull
//! above, m the mass the pin moves and v = `CLOSING_M_S`, c is the larger of two:
//!
//! - P(l0) / v: a damper c balances a constant force P at the speed P / c, so the pin's own pull
//!   closes a far gap at v at most, whatever the strength is and however many pins pull at once, since
//!   each brings its own (gravity or another force that helps the pin can take it faster);
//! - 2 sqrt(s m), critical damping of the secant stiffness s = P(l0) / l0: it calms the last
//!   millimetres, where P(l0) / v goes to 0.
//!
//! c is fixed during a step, so the step stays a minimisation, and it is never negative, so its
//! matrix c / h along g is positive semi-definite. The step in which a strong pin's gap falls below
//! 2 D still has the damping of the far pull while the pull has risen, so that step can close the
//! rest at once, faster than v. [`PullLaw::begin_step`] works c out from the step about to run, so
//! nothing is carried between steps. The damping is not part of the pull that the split shares, so
//! between two cloths its two sides feel equal and opposite forces at any split. The tie of a seam
//! never begins a step and has no damping.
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
//! 2006, "Numerical Optimization", section 10.3), with H the matrix of the pull law, which is
//! symmetric and positive semi-definite.
//!
//! A split s shares the pull of a [`ClothPull`] between its two sides, in whatever direction the gap
//! points. With F the force the spring gives each side, the held side feels (1 + (2 s - 1) c) F and
//! the target side (1 - (2 s - 1) c) F, where c rises from 0 at `UNEVEN_FREE_M` from the aim to 1
//! at `UNEVEN_FULL_M`. Far from the aim the two sides so feel 2 s F and 2 (1 - s) F, and near it
//! equal forces, so two touching spots have no force left that pushes the pair along. Of a pull above
//! [`ClothPull::uneven_limit_n`] the part above is shared equally at any distance. The part above the
//! spring, [`ClothPull::uneven`], does not sum to zero over the two sides, so it is the
//! derivative of no energy: the solver works it out once per step and holds it for that step, a
//! constant force with a linear energy.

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

    /// The blocks (row vertex, column vertex, block) in newtons per metre of an energy whose second
    /// derivative by the point is `matrix`, newtons per metre. Only one of each mirrored pair is
    /// listed.
    fn spring_blocks(&self, matrix: DMat3) -> impl Iterator<Item = (u32, u32, DMat3)> {
        let (vertices, weights) = (self.vertices, self.weights.to_array());
        (0..3).flat_map(move |a| {
            (a..3).map(move |b| {
                let block = matrix * (weights[a] * weights[b]);
                (vertices[a], vertices[b], block)
            })
        })
    }
}

/// The distance up to which a pull is a plain spring, metres; at twice this it is the far pull.
pub(crate) const NEAR_M: f64 = 0.005;

/// The speed, metres per second, at which the far pull of a pin and the damping made from it balance.
/// At this speed a pin closes 60 mm in under 0.2 s and pins that close at once do not throw a pair
/// off a cube.
const CLOSING_M_S: f64 = 1.0;

/// How hard a spring pulls at a gap of each length: `strength_n_m` times the length, but never more
/// than a cap that is the far pull `far_n` from 2 [`NEAR_M`] on, the larger of the far pull and
/// the spring's pull at [`NEAR_M`] up to [`NEAR_M`], and on a straight line between.
///
/// The pull falls between [`NEAR_M`] and twice that for a strong spring, so the second derivative
/// of the energy along the gap is negative there. The matrix is the secant stiffness, pull over
/// length, in every direction. It never rises with the length, so the quadratic it gives lies above
/// the energy and a step stays a descent: a weight equal to the derivative over the residual is how
/// iteratively reweighted least squares minimises such a function (Abolmasoumi, Netto and Mili 2021,
/// "Robust Dynamic Mode Decomposition", which prefers it to Newton's method for its convergence and
/// stability).
#[derive(Clone, Copy)]
pub(crate) struct PullLaw {
    /// The stiffness, newtons per metre.
    pub(crate) strength_n_m: f64,
    /// The cap on the pull of a gap of 2 [`NEAR_M`] or longer, newtons.
    pub(crate) far_n: f64,
    /// The mass the pull moves, kilograms, which the damping reads.
    pub(crate) mass_kg: f64,
    /// The damping of the speed at which the gap's length changes, N s/m; 0 until
    /// [`PullLaw::begin_step`] sets it.
    pub(crate) damping_ns_m: f64,
    /// The length of the gap at the start of the step, metres.
    pub(crate) start_m: f64,
    /// The time the step covers, seconds.
    pub(crate) step_s: f64,
}

impl PullLaw {
    /// A spring with no far pull, so `far_n` is infinite, and no damping.
    pub(crate) fn plain(strength_n_m: f64) -> PullLaw {
        PullLaw {
            strength_n_m,
            far_n: f64::INFINITY,
            mass_kg: 0.0,
            damping_ns_m: 0.0,
            start_m: 0.0,
            step_s: 1.0,
        }
    }

    /// Sets the damping of the step about to run from the length of `gap` (metres) at its start and
    /// the time `step_s` (seconds) it covers: the larger of the pull there over [`CLOSING_M_S`]
    /// and critical damping of the secant stiffness there.
    pub(crate) fn begin_step(&mut self, gap: DVec3, step_s: f64) {
        self.start_m = gap.length();
        self.step_s = step_s;
        let limiting = self.size_n(self.start_m) / CLOSING_M_S;
        let critical = 2.0 * (self.secant_n_m(self.start_m) * self.mass_kg).sqrt();
        self.damping_ns_m = limiting.max(critical);
    }

    /// The secant stiffness at a gap of `length_m` metres, newtons per metre: the pull over the
    /// length, which is the strength while the spring is below its cap.
    fn secant_n_m(&self, length_m: f64) -> f64 {
        if self.is_spring(length_m) {
            return self.strength_n_m;
        }
        self.size_n(length_m) / length_m
    }

    /// The damping's stiffness over the step, c / h, newtons per metre.
    fn damping_n_m(&self) -> f64 {
        self.damping_ns_m / self.step_s
    }

    /// The cap on the pull at a gap of `length_m` metres, newtons.
    fn cap_n(&self, length_m: f64) -> f64 {
        let near_n = self.strength_n_m * NEAR_M;
        let fade = ((2.0 * NEAR_M - length_m) / NEAR_M).clamp(0.0, 1.0);
        self.far_n + (near_n - self.far_n).max(0.0) * fade
    }

    /// Whether the pull at a gap of `length_m` metres is the strength times the length.
    fn is_spring(&self, length_m: f64) -> bool {
        self.strength_n_m * length_m <= self.cap_n(length_m)
    }

    /// The size of the pull at a gap of `length_m` metres, without the damping, newtons.
    pub(crate) fn size_n(&self, length_m: f64) -> f64 {
        (self.strength_n_m * length_m).min(self.cap_n(length_m))
    }

    /// The energy at the gap `gap` (metres), joules: the integral over the length of the pull and
    /// the damping.
    pub(crate) fn energy(&self, gap: DVec3) -> f64 {
        let length = gap.length();
        let damping = 0.5 * self.damping_n_m() * (length - self.start_m).powi(2);
        self.pull_energy(length) + damping
    }

    /// The integral of the pull over the length, up to `length` metres, joules.
    fn pull_energy(&self, length: f64) -> f64 {
        let (k, far) = (self.strength_n_m, self.far_n);
        if self.is_spring(length) {
            return 0.5 * k * length * length;
        }
        if k * NEAR_M <= far {
            // The spring up to the length F / k, then the far pull.
            return far * length - far * far / (2.0 * k);
        }
        let past = (length - NEAR_M).clamp(0.0, NEAR_M);
        0.5 * k * NEAR_M * NEAR_M
            + k * NEAR_M * past
            + (far - k * NEAR_M) * past * past / (2.0 * NEAR_M)
            + far * (length - 2.0 * NEAR_M).max(0.0)
    }

    /// The derivative of the energy by the gap, newtons.
    pub(crate) fn pull(&self, gap: DVec3) -> DVec3 {
        let length = gap.length();
        let change_m = length - self.start_m;
        let damping = gap.normalize_or_zero() * (self.damping_n_m() * change_m);
        gap * self.secant_n_m(length) + damping
    }

    /// The Newton matrix of the energy by the gap, newtons per metre: the secant stiffness, which
    /// is the strength while the spring is below its cap, and along the gap the damping's c / h.
    pub(crate) fn matrix(&self, gap: DVec3) -> DMat3 {
        let length = gap.length();
        let damping = outer(gap.normalize_or_zero()) * self.damping_n_m();
        DMat3::IDENTITY * self.secant_n_m(length) + damping
    }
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
    /// The spring.
    pub(crate) law: PullLaw,
}

impl PinSpring {
    /// The held point less its place at the positions `x` (metres), metres.
    pub(crate) fn gap(&self, x: &[DVec3]) -> DVec3 {
        self.held.point(x) - self.place_m
    }

    /// The energy at the positions `x` (metres), joules.
    pub(crate) fn energy(&self, x: &[DVec3]) -> f64 {
        self.law.energy(self.gap(x))
    }

    /// The derivative of the energy with respect to the positions `x` (metres) of the held
    /// triangle's corners, newtons: each corner and its share.
    pub(crate) fn gradient(&self, x: &[DVec3]) -> [(u32, DVec3); 3] {
        self.held.shares(self.law.pull(self.gap(x)))
    }

    /// The Newton matrix of the energy at the positions `x` (metres) as blocks (row vertex, column
    /// vertex, block) in newtons per metre. Only one of each mirrored pair is listed; the matrix is
    /// symmetric.
    pub(crate) fn hessian(&self, x: &[DVec3]) -> Vec<(u32, u32, DMat3)> {
        self.held
            .spring_blocks(self.law.matrix(self.gap(x)))
            .collect()
    }
}

/// The distance from its aim up to which a held point feels no uneven part of its pull, metres: the
/// distance at which the push between two cloths starts. That push can hold a spot off its aim, and
/// an uneven part that lasted there would push the pair along without end.
const UNEVEN_FREE_M: f64 = 0.002;

/// The distance from its aim from which a held point feels the whole uneven part of its pull,
/// metres.
const UNEVEN_FULL_M: f64 = 0.004;

/// The share of the uneven part of a pull that acts at `distance_m` metres from the aim: 0 up to
/// `UNEVEN_FREE_M`, 1 from `UNEVEN_FULL_M`, and the cubic with level ends between them.
fn uneven_share(distance_m: f64) -> f64 {
    let t = ((distance_m - UNEVEN_FREE_M) / (UNEVEN_FULL_M - UNEVEN_FREE_M)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The pull between a held point of cloth and a point of another triangle, or of the same one.
pub(crate) struct ClothPull {
    /// The held point.
    pub(crate) held: ClothSpot,
    /// The target point. Its triangle may share vertices with the held one.
    pub(crate) target: ClothSpot,
    /// The spring.
    pub(crate) law: PullLaw,
    /// The distance of the held side from the target, metres: the collision thickness.
    pub(crate) thickness_m: f64,
    /// The side of the target the held point is aimed at: 1 along the target triangle's front
    /// normal, -1 against it.
    pub(crate) side: f64,
    /// The share of the pull that goes to the held side, 0 to 1; the target side gets the rest.
    pub(crate) split: f64,
    /// The most of the pull that the split shares unevenly, newtons; what is above it is shared
    /// equally. The uneven part pushes the pair as a whole, and without this limit pins that cannot
    /// close can throw it.
    pub(crate) uneven_limit_n: f64,
}

/// The cross product matrix of `a`: `skew(a) * b == a.cross(b)`.
fn skew(a: DVec3) -> DMat3 {
    DMat3::from_cols(a.cross(DVec3::X), a.cross(DVec3::Y), a.cross(DVec3::Z))
}

/// The force `pull` (newtons) on a gap mapped to the vertices through the rows `rows` of the gap's
/// derivative: each vertex and its share, newtons.
fn row_shares(rows: &[(u32, DMat3)], pull: DVec3) -> Vec<(u32, DVec3)> {
    rows.iter()
        .map(|(vertex, jacobian)| (*vertex, jacobian.transpose() * pull))
        .collect()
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

    /// The energy of the spring at the positions `x` (metres), joules.
    pub(crate) fn energy(&self, x: &[DVec3]) -> f64 {
        self.law.energy(self.gap(x))
    }

    /// The gap of the held point from its place on the target and its derivative with respect to
    /// each vertex it depends on, merged so that a vertex appears once. The part of the derivative
    /// that comes from the held point is multiplied by `held_factor` and the part that comes from
    /// the target triangle by `target_factor`.
    fn gap_rows(
        &self,
        x: &[DVec3],
        held_factor: f64,
        target_factor: f64,
    ) -> (DVec3, Vec<(u32, DMat3)>) {
        let triangle = self.triangle(x);
        let gap = self.gap(x);
        let [e1, e2] = triangle.edges;
        let project = DMat3::IDENTITY - outer(triangle.normal);
        let turn = if triangle.area2 > 0.0 {
            self.offset_m() / triangle.area2
        } else {
            0.0
        };
        let cross_derivative = [skew(e2) - skew(e1), -skew(e2), skew(e1)];
        let held = self.held.weights.to_array().into_iter().enumerate();
        let mut rows: Vec<(u32, DMat3)> = held
            .map(|(corner, weight)| {
                let block = DMat3::from_diagonal(DVec3::splat(held_factor * weight));
                (self.held.vertices[corner], block)
            })
            .collect();
        for (corner, weight) in self.target.weights.to_array().into_iter().enumerate() {
            let block = (DMat3::from_diagonal(DVec3::splat(-weight))
                - project * cross_derivative[corner] * turn)
                * target_factor;
            let vertex = self.target.vertices[corner];
            match rows.iter_mut().find(|row| row.0 == vertex) {
                Some(row) => row.1 += block,
                None => rows.push((vertex, block)),
            }
        }
        (gap, rows)
    }

    /// The derivative of the energy with respect to the positions of the vertices it depends on,
    /// newtons: the vertex and its share. Each vertex appears once.
    pub(crate) fn gradient(&self, x: &[DVec3]) -> Vec<(u32, DVec3)> {
        let (gap, rows) = self.gap_rows(x, 1.0, 1.0);
        row_shares(&rows, self.law.pull(gap))
    }

    /// The part of the pull that the split adds to the spring's equal forces, at the positions `x`
    /// (metres), as the negated force on each vertex it acts on, newtons: the vertex and its share.
    /// Each vertex appears once. It follows the pull up to `uneven_limit_n`. Empty at a split of 0.5,
    /// where the spring's forces are the whole pull.
    pub(crate) fn uneven(&self, x: &[DVec3]) -> Vec<(u32, DVec3)> {
        let excess = 2.0 * self.split - 1.0;
        if excess == 0.0 {
            return Vec::new();
        }
        let (gap, rows) = self.gap_rows(x, excess, -excess);
        let distance_m = gap.length();
        let pull_n = self.law.size_n(distance_m);
        let size_n = uneven_share(distance_m) * pull_n.min(self.uneven_limit_n);
        row_shares(&rows, size_n * gap.normalize_or_zero())
    }

    /// The Newton matrix of the energy at the positions `x` (metres) as blocks (row vertex, column
    /// vertex, block) in newtons per metre: the Gauss-Newton form of the spring over the upper
    /// triangle of the rows of the gap's derivative. Only one of each mirrored pair is listed; the
    /// matrix is symmetric.
    pub(crate) fn hessian(&self, x: &[DVec3]) -> Vec<(u32, u32, DMat3)> {
        let (gap, rows) = self.gap_rows(x, 1.0, 1.0);
        let inner = self.law.matrix(gap);
        let mut blocks = Vec::new();
        for (a, (va, ja)) in rows.iter().enumerate() {
            for (vb, jb) in &rows[a..] {
                blocks.push((*va, *vb, ja.transpose() * inner * *jb));
            }
        }
        blocks
    }
}

#[cfg(test)]
mod tests;
