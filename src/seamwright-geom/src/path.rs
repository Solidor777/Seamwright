// SPDX-License-Identifier: GPL-3.0-only
//! A chain of curves, open or closed, with length, area, containment and intersection queries.

use crate::aabb::Aabb;
use crate::curve::Curve;
use crate::curve_trait::ParamCurve;
use crate::error::GeomError;
use crate::quadrature::integrate;
use crate::tolerance::LENGTH_TOLERANCE;
use glam::{DAffine2, DVec2};

/// Flattening tolerance, in millimetres, of `Path::contains`.
const CONTAINS_TOLERANCE: f64 = 1e-4;

/// Crossings closer than this, in millimetres, are one crossing.
const CROSSING_MERGE_DISTANCE: f64 = 1e-3;

/// How far from a side of the path's bounds a piece of the path may reach short of the side and
/// still count as on it, as a multiple of the largest coordinate magnitude of the path (at least
/// 1 mm). Rounding in `split` and `bounds` grows with the coordinates, so an absolute tolerance
/// would prune every half of a curve laid out far from the origin.
const ON_SIDE_RELATIVE_TOLERANCE: f64 = 1e-12;

/// The deepest halving of a curve when it is searched for its stretch on a side.
const SIDE_SEARCH_DEPTH: u32 = 64;

/// Relative tolerance of the area integral, as a multiple of the squared coordinate extent.
const AREA_RELATIVE_TOLERANCE: f64 = 1e-12;

/// A point on a path with the curve it lies on.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{Curve, LineSeg, Path};
///
/// let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
/// let path = Path::new(vec![line], false).unwrap();
/// let p = path.point_at_length(4.0).unwrap();
/// assert_eq!((p.index, p.point), (0, dvec2(4.0, 0.0)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathPoint {
    /// Index of the curve in the path.
    pub index: usize,
    /// Parameter on that curve, in `[0, 1]`.
    pub t: f64,
    /// The point, in millimetres.
    pub point: DVec2,
    /// Unit tangent in the direction of travel.
    pub tangent: DVec2,
}

/// The point of a path nearest to a query point.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{Curve, LineSeg, Path};
///
/// let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
/// let n = Path::new(vec![line], false).unwrap().closest(dvec2(4.0, 3.0));
/// assert_eq!((n.index, n.distance), (0, 3.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathNearest {
    /// Index of the curve in the path.
    pub index: usize,
    /// Parameter on that curve, in `[0, 1]`.
    pub t: f64,
    /// The nearest point, in millimetres.
    pub point: DVec2,
    /// Distance from the query point, in millimetres.
    pub distance: f64,
}

/// A place where two curves meet, as curve index and parameter on each side.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{Curve, LineSeg, Path};
///
/// let a = Path::new(vec![Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 10.0)).unwrap())], false).unwrap();
/// let b = Path::new(vec![Curve::Line(LineSeg::new(dvec2(0.0, 10.0), dvec2(10.0, 0.0)).unwrap())], false).unwrap();
/// let x = a.intersections(&b);
/// assert_eq!((x[0].a.0, x[0].b.0), (0, 0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    /// Curve index and parameter on the first path (or the earlier curve of a self crossing).
    pub a: (usize, f64),
    /// Curve index and parameter on the second path (or the later curve of a self crossing).
    pub b: (usize, f64),
    /// The crossing point, in millimetres.
    pub point: DVec2,
}

/// A chain of curves where each ends at the start of the next, open or closed.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::{Curve, LineSeg, Path};
///
/// let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(3.0, 4.0)).unwrap());
/// assert_eq!(Path::new(vec![line], false).unwrap().length(), 5.0);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// The curves in order of travel; never empty.
    curves: Vec<Curve>,
    /// Whether the last curve ends at the first curve's start.
    closed: bool,
}

/// Adds `crossing` unless one within `CROSSING_MERGE_DISTANCE` is already in `list`.
fn push_merged(list: &mut Vec<Crossing>, crossing: Crossing) {
    if list
        .iter()
        .all(|c| c.point.distance(crossing.point) >= CROSSING_MERGE_DISTANCE)
    {
        list.push(crossing);
    }
}

impl Path {
    /// A path of `curves`, open or `closed`.
    ///
    /// # Errors
    ///
    /// `GeomError::Degenerate { what: "too_few_points" }` for no curves, and
    /// `GeomError::Discontinuous { index }` when curve `index` ends more than
    /// `LENGTH_TOLERANCE` from the start of curve `index + 1`. For a closed path the last
    /// curve's end must meet the first curve's start, reported with the last index.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, GeomError, LineSeg, Path};
    ///
    /// let a = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    /// let b = Curve::Line(LineSeg::new(dvec2(10.0, 1.0), dvec2(10.0, 10.0)).unwrap());
    /// assert_eq!(Path::new(vec![a, b], false), Err(GeomError::Discontinuous { index: 0 }));
    /// ```
    pub fn new(curves: Vec<Curve>, closed: bool) -> Result<Path, GeomError> {
        if curves.is_empty() {
            return Err(GeomError::Degenerate {
                what: "too_few_points",
            });
        }
        let gap = |index: usize, next: usize| {
            let distance = curves[index].end().distance(curves[next].start());
            // A NaN distance fails the comparison and so counts as a gap.
            if distance <= LENGTH_TOLERANCE {
                Ok(())
            } else {
                Err(GeomError::Discontinuous { index })
            }
        };
        for index in 0..curves.len() - 1 {
            gap(index, index + 1)?;
        }
        if closed {
            gap(curves.len() - 1, 0)?;
        }
        Ok(Path { curves, closed })
    }

    /// The curves in order of travel.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(1.0, 0.0)).unwrap());
    /// assert_eq!(Path::new(vec![line], false).unwrap().curves().len(), 1);
    /// ```
    pub fn curves(&self) -> &[Curve] {
        &self.curves
    }

    /// Whether the path is closed.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(1.0, 0.0)).unwrap());
    /// assert!(!Path::new(vec![line], false).unwrap().is_closed());
    /// ```
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// The total arc length, in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(3.0, 4.0)).unwrap());
    /// assert_eq!(Path::new(vec![line], false).unwrap().length(), 5.0);
    /// ```
    pub fn length(&self) -> f64 {
        self.curves.iter().map(Curve::length).sum()
    }

    /// The arc length from the path start to parameter `t` of curve `index`, in millimetres.
    /// An `index` past the last curve counts the whole path.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let a = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    /// let b = Curve::Line(LineSeg::new(dvec2(10.0, 0.0), dvec2(10.0, 10.0)).unwrap());
    /// let path = Path::new(vec![a, b], false).unwrap();
    /// assert!((path.length_at(1, 0.5) - 15.0).abs() < 1e-12);
    /// ```
    pub fn length_at(&self, index: usize, t: f64) -> f64 {
        let before: f64 = self.curves.iter().take(index).map(Curve::length).sum();
        match self.curves.get(index) {
            Some(curve) => before + curve.length_between(0.0, t),
            None => before,
        }
    }

    /// The point at arc length `s` from the start. At a curve boundary the later curve is
    /// returned (`t = 0`), except at the very end of the path.
    ///
    /// # Errors
    ///
    /// `GeomError::OutOfRange { what: "length" }` when `s` is not in `[0, length]` (a
    /// surplus up to `LENGTH_TOLERANCE` is clamped), `GeomError::Degenerate` when the curve has
    /// no tangent there, and any error of `Curve::t_at_length`.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let a = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    /// let b = Curve::Line(LineSeg::new(dvec2(10.0, 0.0), dvec2(10.0, 10.0)).unwrap());
    /// let path = Path::new(vec![a, b], false).unwrap();
    /// assert_eq!(path.point_at_length(10.0).unwrap().index, 1);
    /// assert!(path.point_at_length(21.0).is_err());
    /// ```
    pub fn point_at_length(&self, s: f64) -> Result<PathPoint, GeomError> {
        let total = self.length();
        if s.is_nan() || s < 0.0 || s > total + LENGTH_TOLERANCE {
            return Err(GeomError::OutOfRange { what: "length" });
        }
        let s = s.min(total);
        let last = self.curves.len() - 1;
        let mut start = 0.0;
        for (index, curve) in self.curves.iter().enumerate() {
            let length = curve.length();
            if s < start + length || index == last {
                let t = curve.t_at_length((s - start).clamp(0.0, length))?;
                let tangent = curve.tangent(t).ok_or(GeomError::Degenerate {
                    what: "zero_length",
                })?;
                return Ok(PathPoint {
                    index,
                    t,
                    point: curve.eval(t),
                    tangent,
                });
            }
            start += length;
        }
        Err(GeomError::OutOfRange { what: "length" })
    }

    /// The point of the path nearest to `p`.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap());
    /// let n = Path::new(vec![line], false).unwrap().closest(dvec2(20.0, 0.0));
    /// assert_eq!(n.point, dvec2(10.0, 0.0));
    /// ```
    pub fn closest(&self, p: DVec2) -> PathNearest {
        let nearest = |index: usize, curve: &Curve| {
            let n = curve.closest(p);
            PathNearest {
                index,
                t: n.t,
                point: n.point,
                distance: n.distance,
            }
        };
        let mut best = nearest(0, &self.curves[0]);
        for (index, curve) in self.curves.iter().enumerate().skip(1) {
            let n = nearest(index, curve);
            if n.distance < best.distance {
                best = n;
            }
        }
        best
    }

    /// The exact bounding box of the path.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let line = Curve::Line(LineSeg::new(dvec2(0.0, 0.0), dvec2(3.0, 4.0)).unwrap());
    /// assert_eq!(Path::new(vec![line], false).unwrap().bounds().max, dvec2(3.0, 4.0));
    /// ```
    pub fn bounds(&self) -> Aabb {
        self.curves[1..]
            .iter()
            .fold(self.curves[0].bounds(), |all, c| all.union(c.bounds()))
    }

    /// The point on the side of this path that `direction` faces, where a measurement from that side
    /// starts. `direction`
    /// is a unit axis vector pointing out of the bounds: `-X` for the left side, `X` for the
    /// right, `Y` for the top and `-Y` for the bottom.
    ///
    /// The coordinate across the side is the exact bound of the path on that side. The coordinate
    /// along the side is the middle of the stretch of the path that lies on the side: a single
    /// extreme point is its own stretch, and a straight edge on the side gives the middle of the
    /// edge. When several separate stretches lie on the side, the middle is that of the span from
    /// the first to the last of them.
    ///
    /// Algorithm: each curve is halved by parameter, keeping a half only while its exact bounds
    /// reach the side to within `1e-12 L` mm and stopping at a half that lies on the side, where
    /// `L` is the largest coordinate magnitude of the path (at least 1 mm). The along range of the
    /// kept halves is the stretch. Pruning by bounds is used because the bounds of a curve are
    /// exact and a half that holds the extreme always reaches the side, so no extreme is missed
    /// and no curve kind needs its own extreme formula. The tolerance is relative because rounding
    /// in the split and the bounds grows with the coordinates; an absolute one prunes every half
    /// of a curved path laid out a metre or more from the origin. The across coordinate is the
    /// exact bound. A curved extreme is found to about `sqrt(2 R 1e-12 L)` mm along the side for a
    /// radius of curvature of `R` mm.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, dvec2};
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let p = [dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 4.0), dvec2(0.0, 4.0)];
    /// let rectangle = Path::new(
    ///     (0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(),
    ///     true,
    /// )
    /// .unwrap();
    /// assert_eq!(rectangle.side_start(DVec2::NEG_X), dvec2(0.0, 2.0));
    /// ```
    pub fn side_start(&self, direction: DVec2) -> DVec2 {
        let bounds = self.bounds();
        let corner = DVec2::select(direction.cmpgt(DVec2::ZERO), bounds.max, bounds.min);
        let reach = corner.dot(direction);
        let along = direction.perp();
        let extent = bounds
            .min
            .abs()
            .max(bounds.max.abs())
            .max_element()
            .max(1.0);
        let tolerance = ON_SIDE_RELATIVE_TOLERANCE * extent;
        let mut stretch = (f64::INFINITY, f64::NEG_INFINITY);
        for curve in &self.curves {
            Self::stretch_on_side(
                curve,
                direction,
                (reach, tolerance),
                SIDE_SEARCH_DEPTH,
                &mut stretch,
            );
        }
        direction * reach + along * ((stretch.0 + stretch.1) / 2.0)
    }

    /// Widens `stretch`, the lowest and highest coordinate along the side, by the part of `curve`
    /// that lies on the side of the path's bounds at `reach` in `direction`, within `tolerance`
    /// millimetres.
    fn stretch_on_side(
        curve: &Curve,
        direction: DVec2,
        (reach, tolerance): (f64, f64),
        depth: u32,
        stretch: &mut (f64, f64),
    ) {
        let bounds = curve.bounds();
        let positive = direction.cmpgt(DVec2::ZERO);
        let far = DVec2::select(positive, bounds.max, bounds.min).dot(direction);
        let near = DVec2::select(positive, bounds.min, bounds.max).dot(direction);
        if reach - far > tolerance {
            return;
        }
        if far - near <= tolerance || depth == 0 {
            let along = direction.perp();
            let (low, high) = (bounds.min.dot(along), bounds.max.dot(along));
            stretch.0 = stretch.0.min(low.min(high));
            stretch.1 = stretch.1.max(low.max(high));
            return;
        }
        let (first, second) = curve.split(0.5);
        Self::stretch_on_side(&first, direction, (reach, tolerance), depth - 1, stretch);
        Self::stretch_on_side(&second, direction, (reach, tolerance), depth - 1, stretch);
    }

    /// The enclosed area in square millimetres, counter-clockwise positive; `None` for an
    /// open path.
    ///
    /// Algorithm: Green's theorem, the sum over curves of the integral of `(x y' - y x') / 2`
    /// by adaptive Gauss-Legendre quadrature, with tolerance `1e-12` times the squared
    /// largest coordinate magnitude so the recursion ends on large coordinates.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let p = [dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0), dvec2(0.0, 10.0)];
    /// let square = Path::new(
    ///     (0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(),
    ///     true,
    /// )
    /// .unwrap();
    /// assert!((square.signed_area().unwrap() - 100.0).abs() < 1e-9);
    /// ```
    pub fn signed_area(&self) -> Option<f64> {
        if !self.closed {
            return None;
        }
        let b = self.bounds();
        let extent = b.min.abs().max(b.max.abs()).max_element().max(1.0);
        let tolerance = AREA_RELATIVE_TOLERANCE * extent * extent;
        let area = self
            .curves
            .iter()
            .map(|c| {
                integrate(
                    |t| {
                        let (p, d) = (c.eval(t), c.deriv(t));
                        0.5 * (p.x * d.y - p.y * d.x)
                    },
                    0.0,
                    1.0,
                    tolerance,
                )
            })
            .sum();
        Some(area)
    }

    /// Whether `p` is inside the closed path by the non-zero winding rule; always false for an
    /// open path. The outline is flattened at 1e-4 mm first, so a point closer than that to the
    /// outline may fall either way.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let p = [dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0), dvec2(0.0, 10.0)];
    /// let square = Path::new(
    ///     (0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(),
    ///     true,
    /// )
    /// .unwrap();
    /// assert!(square.contains(dvec2(5.0, 5.0)));
    /// assert!(!square.contains(dvec2(15.0, 5.0)));
    /// ```
    pub fn contains(&self, p: DVec2) -> bool {
        if !self.closed {
            return false;
        }
        let ring = self.flatten(CONTAINS_TOLERANCE);
        let mut winding = 0_i32;
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let side = (b - a).perp_dot(p - a);
            if a.y <= p.y {
                if b.y > p.y && side > 0.0 {
                    winding += 1;
                }
            } else if b.y <= p.y && side < 0.0 {
                winding -= 1;
            }
        }
        winding != 0
    }

    /// A polyline within `tolerance` millimetres of the path. A closed path does not repeat
    /// its first point at the end.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let p = [dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0), dvec2(0.0, 10.0)];
    /// let square = Path::new(
    ///     (0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(),
    ///     true,
    /// )
    /// .unwrap();
    /// assert_eq!(square.flatten(0.01).len(), 4);
    /// ```
    pub fn flatten(&self, tolerance: f64) -> Vec<DVec2> {
        let mut points = vec![self.curves[0].start()];
        for curve in &self.curves {
            curve.flatten_into(tolerance, &mut points);
        }
        if self.closed && points.len() > 1 {
            points.pop();
        }
        points
    }

    /// The path with every control point mapped by `m`. The result is not revalidated, so a
    /// singular map can collapse it.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let p = [dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0), dvec2(0.0, 10.0)];
    /// let square = Path::new(
    ///     (0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(),
    ///     true,
    /// )
    /// .unwrap();
    /// let moved = square.transformed(&glam::DAffine2::from_translation(dvec2(5.0, 0.0)));
    /// assert_eq!(moved.bounds().min, dvec2(5.0, 0.0));
    /// ```
    pub fn transformed(&self, m: &DAffine2) -> Path {
        Path {
            curves: self.curves.iter().map(|c| c.transformed(m)).collect(),
            closed: self.closed,
        }
    }

    /// The same path traversed from end to start.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let p = [dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0), dvec2(0.0, 10.0)];
    /// let square = Path::new(
    ///     (0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(),
    ///     true,
    /// )
    /// .unwrap();
    /// assert!((square.reversed().signed_area().unwrap() + 100.0).abs() < 1e-9);
    /// ```
    pub fn reversed(&self) -> Path {
        Path {
            curves: self.curves.iter().rev().map(Curve::reversed).collect(),
            closed: self.closed,
        }
    }

    /// The places where this path crosses `other`, with crossings closer than 1e-3 mm merged.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let p = [dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0), dvec2(0.0, 10.0)];
    /// let square = Path::new(
    ///     (0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(),
    ///     true,
    /// )
    /// .unwrap();
    /// let line = Path::new(vec![Curve::Line(LineSeg::new(dvec2(-5.0, 5.0), dvec2(15.0, 5.0)).unwrap())], false).unwrap();
    /// assert_eq!(square.intersections(&line).len(), 2);
    /// ```
    pub fn intersections(&self, other: &Path) -> Vec<Crossing> {
        let mut found = Vec::new();
        for (i, a) in self.curves.iter().enumerate() {
            for (j, b) in other.curves.iter().enumerate() {
                for (s, t) in a.intersect(b) {
                    push_merged(
                        &mut found,
                        Crossing {
                            a: (i, s),
                            b: (j, t),
                            point: a.eval(s),
                        },
                    );
                }
            }
        }
        found
    }

    /// The places where the path crosses itself, with crossings closer than 1e-3 mm merged. The
    /// shared end point of adjacent curves (and of the last and first curve of a closed path)
    /// is not a crossing. A curve is not tested against itself.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let p = [dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0), dvec2(0.0, 10.0)];
    /// let square = Path::new(
    ///     (0..4).map(|i| Curve::Line(LineSeg::new(p[i], p[(i + 1) % 4]).unwrap())).collect(),
    ///     true,
    /// )
    /// .unwrap();
    /// assert!(square.self_intersections().is_empty());
    /// ```
    pub fn self_intersections(&self) -> Vec<Crossing> {
        let n = self.curves.len();
        let mut found = Vec::new();
        for i in 0..n {
            for j in i + 1..n {
                let mut joints = Vec::new();
                if j == i + 1 {
                    joints.push(self.curves[i].end());
                }
                if self.closed && i == 0 && j == n - 1 {
                    joints.push(self.curves[0].start());
                }
                for (s, t) in self.curves[i].intersect(&self.curves[j]) {
                    let point = self.curves[i].eval(s);
                    if joints
                        .iter()
                        .any(|q| q.distance(point) < CROSSING_MERGE_DISTANCE)
                    {
                        continue;
                    }
                    push_merged(
                        &mut found,
                        Crossing {
                            a: (i, s),
                            b: (j, t),
                            point,
                        },
                    );
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests;
