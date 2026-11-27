// SPDX-License-Identifier: GPL-3.0-only
//! Axis-aligned bounding boxes.

use glam::{DAffine2, DVec2};

/// An axis-aligned box in millimetres. The box is closed: points on its edge are inside.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::Aabb;
///
/// let b = Aabb { min: dvec2(0.0, 0.0), max: dvec2(4.0, 2.0) };
/// assert_eq!(b.size(), dvec2(4.0, 2.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// Corner with the smallest coordinates, in millimetres.
    pub min: DVec2,
    /// Corner with the largest coordinates, in millimetres.
    pub max: DVec2,
}

impl Aabb {
    /// The smallest box holding every point, or `None` when there are none.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::Aabb;
    ///
    /// let b = Aabb::from_points([dvec2(1.0, 5.0), dvec2(3.0, 2.0)]).unwrap();
    /// assert_eq!(b.min, dvec2(1.0, 2.0));
    /// assert_eq!(b.max, dvec2(3.0, 5.0));
    /// assert!(Aabb::from_points(std::iter::empty()).is_none());
    /// ```
    pub fn from_points(points: impl IntoIterator<Item = DVec2>) -> Option<Aabb> {
        let mut iter = points.into_iter();
        let first = iter.next()?;
        Some(iter.fold(
            Aabb {
                min: first,
                max: first,
            },
            Aabb::include,
        ))
    }

    /// The smallest box holding both boxes.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::Aabb;
    ///
    /// let a = Aabb::from_points([dvec2(0.0, 0.0)]).unwrap();
    /// let b = Aabb::from_points([dvec2(2.0, 3.0)]).unwrap();
    /// assert_eq!(a.union(b).max, dvec2(2.0, 3.0));
    /// ```
    pub fn union(self, other: Aabb) -> Aabb {
        Aabb {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// The smallest box holding this box and `point`.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::Aabb;
    ///
    /// let a = Aabb::from_points([dvec2(0.0, 0.0)]).unwrap();
    /// assert_eq!(a.include(dvec2(-1.0, 4.0)).min, dvec2(-1.0, 0.0));
    /// ```
    pub fn include(self, point: DVec2) -> Aabb {
        Aabb {
            min: self.min.min(point),
            max: self.max.max(point),
        }
    }

    /// Width and height, in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::Aabb;
    ///
    /// let b = Aabb { min: dvec2(1.0, 1.0), max: dvec2(4.0, 3.0) };
    /// assert_eq!(b.size(), dvec2(3.0, 2.0));
    /// ```
    pub fn size(self) -> DVec2 {
        self.max - self.min
    }

    /// The midpoint of the box.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::Aabb;
    ///
    /// let b = Aabb { min: dvec2(0.0, 0.0), max: dvec2(4.0, 2.0) };
    /// assert_eq!(b.centre(), dvec2(2.0, 1.0));
    /// ```
    pub fn centre(self) -> DVec2 {
        (self.min + self.max) * 0.5
    }

    /// Whether `point` is inside the closed box.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::Aabb;
    ///
    /// let b = Aabb { min: dvec2(0.0, 0.0), max: dvec2(4.0, 2.0) };
    /// assert!(b.contains(dvec2(4.0, 2.0)));
    /// assert!(!b.contains(dvec2(4.1, 2.0)));
    /// ```
    pub fn contains(self, point: DVec2) -> bool {
        point.cmpge(self.min).all() && point.cmple(self.max).all()
    }

    /// Whether `other` lies entirely inside this closed box.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::Aabb;
    ///
    /// let big = Aabb { min: dvec2(0.0, 0.0), max: dvec2(4.0, 4.0) };
    /// let small = Aabb { min: dvec2(1.0, 1.0), max: dvec2(2.0, 2.0) };
    /// assert!(big.contains_box(small));
    /// assert!(!small.contains_box(big));
    /// ```
    pub fn contains_box(self, other: Aabb) -> bool {
        self.contains(other.min) && self.contains(other.max)
    }

    /// Whether the two closed boxes share at least one point.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::Aabb;
    ///
    /// let a = Aabb { min: dvec2(0.0, 0.0), max: dvec2(2.0, 2.0) };
    /// let b = Aabb { min: dvec2(2.0, 2.0), max: dvec2(3.0, 3.0) };
    /// assert!(a.intersects(b));
    /// ```
    pub fn intersects(self, other: Aabb) -> bool {
        self.min.cmple(other.max).all() && other.min.cmple(self.max).all()
    }

    /// The box grown by `margin` millimetres on every side (shrunk when negative).
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_geom::Aabb;
    ///
    /// let b = Aabb { min: dvec2(0.0, 0.0), max: dvec2(2.0, 2.0) };
    /// assert_eq!(b.expanded(1.0).min, dvec2(-1.0, -1.0));
    /// ```
    pub fn expanded(self, margin: f64) -> Aabb {
        let m = DVec2::splat(margin);
        Aabb {
            min: self.min - m,
            max: self.max + m,
        }
    }

    /// The box of the four transformed corners. It holds every transformed point of the original
    /// box, and is the tightest axis-aligned box that does so.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DAffine2, dvec2};
    /// use seamwright_geom::Aabb;
    ///
    /// let b = Aabb { min: dvec2(0.0, 0.0), max: dvec2(1.0, 1.0) };
    /// let moved = b.transformed(&DAffine2::from_translation(dvec2(5.0, 0.0)));
    /// assert_eq!(moved.min, dvec2(5.0, 0.0));
    /// ```
    pub fn transformed(self, transform: &DAffine2) -> Aabb {
        let corners = [
            self.min,
            DVec2::new(self.max.x, self.min.y),
            self.max,
            DVec2::new(self.min.x, self.max.y),
        ];
        let first = transform.transform_point2(corners[0]);
        corners[1..].iter().fold(
            Aabb {
                min: first,
                max: first,
            },
            |acc, c| acc.include(transform.transform_point2(*c)),
        )
    }
}

#[cfg(test)]
mod tests;
