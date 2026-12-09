// SPDX-License-Identifier: GPL-3.0-only
//! Exact solids: cone, cuboid, capsule and sphere placed in world space.
//!
//! A solid is a shape with sizes in millimetres plus a placement: a position in millimetres, three
//! rotation angles in radians and a uniform scale. The same exact shape serves drawing (a
//! triangle mesh at a stated tolerance), picking (a closed-form ray hit) and extent queries (a
//! bounding box). World space is right-handed with Y up.

mod distance;
mod hit;
mod mesh;
#[cfg(test)]
mod tests;

use crate::error::GeomError;
pub use distance::SignedDistance;
use glam::{DMat3, DMat4, DVec3, EulerRot};

/// A half-line in world space.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_geom::Ray3;
///
/// let ray = Ray3::new(DVec3::ZERO, DVec3::new(0.0, 0.0, 2.0)).unwrap();
/// assert_eq!(ray.dir, DVec3::Z);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray3 {
    /// Start point, in millimetres.
    pub origin: DVec3,
    /// Direction; its length is 1.
    pub dir: DVec3,
}

impl Ray3 {
    /// A ray from `origin` along `dir`, which is normalised.
    ///
    /// # Errors
    ///
    /// `GeomError::NonFinite` for a non-finite input, and
    /// `GeomError::InvalidParameter { what: "direction" }` for a zero direction.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::Ray3;
    ///
    /// assert!(Ray3::new(DVec3::ZERO, DVec3::X).is_ok());
    /// assert!(Ray3::new(DVec3::ZERO, DVec3::ZERO).is_err());
    /// ```
    pub fn new(origin: DVec3, dir: DVec3) -> Result<Ray3, GeomError> {
        if !(origin.is_finite() && dir.is_finite()) {
            return Err(GeomError::NonFinite);
        }
        let length = dir.length();
        if length == 0.0 || !length.is_finite() {
            return Err(GeomError::InvalidParameter { what: "direction" });
        }
        Ok(Ray3 {
            origin,
            dir: dir / length,
        })
    }

    /// The point `origin + t * dir`, for `t` in millimetres along the ray.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::Ray3;
    ///
    /// let ray = Ray3::new(DVec3::new(1.0, 0.0, 0.0), DVec3::Y).unwrap();
    /// assert_eq!(ray.at(5.0), DVec3::new(1.0, 5.0, 0.0));
    /// ```
    pub fn at(&self, t: f64) -> DVec3 {
        self.origin + t * self.dir
    }
}

/// An axis-aligned box in world space, in millimetres. The box is closed.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_geom::Aabb3;
///
/// let b = Aabb3 { min: DVec3::ZERO, max: DVec3::new(2.0, 4.0, 6.0) };
/// assert_eq!(b.centre(), DVec3::new(1.0, 2.0, 3.0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb3 {
    /// Corner with the smallest coordinates, in millimetres.
    pub min: DVec3,
    /// Corner with the largest coordinates, in millimetres.
    pub max: DVec3,
}

impl Aabb3 {
    /// The middle of the box, in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::Aabb3;
    ///
    /// let b = Aabb3 { min: DVec3::splat(-2.0), max: DVec3::splat(4.0) };
    /// assert_eq!(b.centre(), DVec3::splat(1.0));
    /// ```
    pub fn centre(&self) -> DVec3 {
        0.5 * (self.min + self.max)
    }

    /// The smallest box holding both boxes.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::Aabb3;
    ///
    /// let a = Aabb3 { min: DVec3::ZERO, max: DVec3::ONE };
    /// let b = Aabb3 { min: DVec3::splat(2.0), max: DVec3::splat(3.0) };
    /// assert_eq!(a.union(&b).max, DVec3::splat(3.0));
    /// ```
    pub fn union(&self, other: &Aabb3) -> Aabb3 {
        Aabb3 {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// Whether `point` lies inside the box grown by `tolerance` millimetres on every side.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::Aabb3;
    ///
    /// let b = Aabb3 { min: DVec3::ZERO, max: DVec3::ONE };
    /// assert!(b.contains(DVec3::new(1.05, 0.5, 0.5), 0.1));
    /// assert!(!b.contains(DVec3::new(1.5, 0.5, 0.5), 0.1));
    /// ```
    pub fn contains(&self, point: DVec3, tolerance: f64) -> bool {
        point.cmpge(self.min - DVec3::splat(tolerance)).all()
            && point.cmple(self.max + DVec3::splat(tolerance)).all()
    }

    /// The smallest box holding every point; an empty iterator gives an inverted infinite box.
    fn from_points(points: impl IntoIterator<Item = DVec3>) -> Aabb3 {
        points.into_iter().fold(
            Aabb3 {
                min: DVec3::splat(f64::INFINITY),
                max: DVec3::splat(f64::NEG_INFINITY),
            },
            |b, p| Aabb3 {
                min: b.min.min(p),
                max: b.max.max(p),
            },
        )
    }
}

/// The shape of a solid and its sizes, in millimetres, before placement.
///
/// # Examples
///
/// ```
/// use seamwright_geom::SolidShape;
///
/// let shape = SolidShape::Sphere { radius: 150.0 };
/// assert_eq!(shape, SolidShape::Sphere { radius: 150.0 });
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SolidShape {
    /// A cone: the base disc is centred on the local origin in the plane y = 0 and the apex is at
    /// (0, `height`, 0).
    Cone {
        /// Base radius, in millimetres.
        radius: f64,
        /// Base to apex, in millimetres.
        height: f64,
    },
    /// A box: x in [-`width`/2, `width`/2], y in [0, `height`], z in [-`depth`/2, `depth`/2].
    Cuboid {
        /// Size along x, in millimetres.
        width: f64,
        /// Size along y, in millimetres.
        height: f64,
        /// Size along z, in millimetres.
        depth: f64,
    },
    /// A cylinder with a hemisphere on each end, centred on the local origin with its axis along
    /// y.
    ///
    /// `height` is the length end to end. A `height` below twice the `radius` is accepted, and
    /// the geometry (mesh, ray hit and bounds) then uses the height `max(height, 2 * radius)`,
    /// which is a sphere of that radius.
    Capsule {
        /// Radius of the cylinder and of the end hemispheres, in millimetres.
        radius: f64,
        /// Length end to end, in millimetres.
        height: f64,
    },
    /// A sphere centred on the local origin.
    Sphere {
        /// Radius, in millimetres.
        radius: f64,
    },
}

impl SolidShape {
    /// The sizes that must be positive, padded with 1.
    fn sizes(&self) -> [f64; 3] {
        match *self {
            SolidShape::Cone { radius, height } | SolidShape::Capsule { radius, height } => {
                [radius, height, 1.0]
            }
            SolidShape::Cuboid {
                width,
                height,
                depth,
            } => [width, height, depth],
            SolidShape::Sphere { radius } => [radius, 1.0, 1.0],
        }
    }
}

/// Half the length of the cylinder part of a capsule, in local millimetres.
///
/// A capsule shorter than twice its radius has none: it is a sphere.
fn capsule_half_axis(radius: f64, height: f64) -> f64 {
    height.max(2.0 * radius) / 2.0 - radius
}

/// A shape with a placement: position, rotation and a uniform scale.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_geom::{Solid, SolidShape};
///
/// let ball = Solid::new(
///     SolidShape::Sphere { radius: 150.0 },
///     DVec3::new(0.0, 150.0, 0.0),
///     DVec3::ZERO,
///     1.0,
/// )
/// .unwrap();
/// assert_eq!(ball.position(), DVec3::new(0.0, 150.0, 0.0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    /// The unplaced shape.
    shape: SolidShape,
    /// World position of the local origin, in millimetres.
    position: DVec3,
    /// Rotation angles about world X, then Y, then Z, in radians.
    rotation: DVec3,
    /// Uniform scale ratio.
    scale: f64,
}

impl Solid {
    /// A solid of `shape` at `position` (millimetres), turned by `rotation` (radians about world
    /// X, then Y, then Z) and scaled by the ratio `scale`.
    ///
    /// # Errors
    ///
    /// `GeomError::NonFinite` for a non-finite number, and `GeomError::InvalidParameter` with
    /// `what` `size` or `scale` for a size or scale that is not positive.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::{Solid, SolidShape};
    ///
    /// let cone = SolidShape::Cone { radius: 100.0, height: 200.0 };
    /// assert!(Solid::new(cone, DVec3::ZERO, DVec3::ZERO, 1.0).is_ok());
    /// assert!(Solid::new(cone, DVec3::ZERO, DVec3::ZERO, 0.0).is_err());
    /// ```
    pub fn new(
        shape: SolidShape,
        position: DVec3,
        rotation: DVec3,
        scale: f64,
    ) -> Result<Solid, GeomError> {
        let sizes = shape.sizes();
        if !(sizes.iter().all(|s| s.is_finite())
            && position.is_finite()
            && rotation.is_finite()
            && scale.is_finite())
        {
            return Err(GeomError::NonFinite);
        }
        if sizes.iter().any(|s| *s <= 0.0) {
            return Err(GeomError::InvalidParameter { what: "size" });
        }
        if scale <= 0.0 {
            return Err(GeomError::InvalidParameter { what: "scale" });
        }
        Ok(Solid {
            shape,
            position,
            rotation,
            scale,
        })
    }

    /// The unplaced shape.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::{Solid, SolidShape};
    ///
    /// let shape = SolidShape::Sphere { radius: 5.0 };
    /// let solid = Solid::new(shape, DVec3::ZERO, DVec3::ZERO, 1.0).unwrap();
    /// assert_eq!(solid.shape(), shape);
    /// ```
    pub fn shape(&self) -> SolidShape {
        self.shape
    }

    /// The world position of the local origin, in millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::{Solid, SolidShape};
    ///
    /// let at = DVec3::new(1.0, 2.0, 3.0);
    /// let solid = Solid::new(SolidShape::Sphere { radius: 5.0 }, at, DVec3::ZERO, 1.0).unwrap();
    /// assert_eq!(solid.position(), at);
    /// ```
    pub fn position(&self) -> DVec3 {
        self.position
    }

    /// The rotation angles about world X, then Y, then Z, in radians.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::{Solid, SolidShape};
    ///
    /// let turn = DVec3::new(0.1, 0.2, 0.3);
    /// let solid = Solid::new(SolidShape::Sphere { radius: 5.0 }, DVec3::ZERO, turn, 1.0).unwrap();
    /// assert_eq!(solid.rotation(), turn);
    /// ```
    pub fn rotation(&self) -> DVec3 {
        self.rotation
    }

    /// The uniform scale ratio.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::{Solid, SolidShape};
    ///
    /// let solid = Solid::new(SolidShape::Sphere { radius: 5.0 }, DVec3::ZERO, DVec3::ZERO, 2.0)
    ///     .unwrap();
    /// assert_eq!(solid.scale(), 2.0);
    /// ```
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// The matrix from local to world space: translation by the position, then the rotation, then
    /// the uniform scale applied first to a local point.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::{Solid, SolidShape};
    ///
    /// let solid = Solid::new(
    ///     SolidShape::Sphere { radius: 5.0 },
    ///     DVec3::new(10.0, 0.0, 0.0),
    ///     DVec3::ZERO,
    ///     2.0,
    /// )
    /// .unwrap();
    /// let p = solid.to_world().transform_point3(DVec3::new(1.0, 0.0, 0.0));
    /// assert_eq!(p, DVec3::new(12.0, 0.0, 0.0));
    /// ```
    pub fn to_world(&self) -> DMat4 {
        let mut m = DMat4::from_mat3(rotation_matrix(self.rotation) * self.scale);
        m.w_axis = self.position.extend(1.0);
        m
    }

    /// A triangle mesh of the surface in world space; see [`TriMesh`].
    ///
    /// Every vertex lies on the exact surface and no point of a triangle is farther from it than
    /// `tolerance` world millimetres. Each circle of the shape is cut into the smallest number of
    /// segments, at least 8, that keeps this true: for the cone, whose triangles curve in one
    /// direction, the gap between a chord and its arc (the chord sagitta); for the sphere and the
    /// capsule, whose triangles curve in two, the distance from a triangle's circumcentre to the
    /// sphere. The rings of the sphere and of the capsule ends use the same angular step. A
    /// `tolerance` below `LENGTH_TOLERANCE` is raised to it.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::{Solid, SolidShape};
    ///
    /// let cube = SolidShape::Cuboid { width: 10.0, height: 10.0, depth: 10.0 };
    /// let mesh = Solid::new(cube, DVec3::ZERO, DVec3::ZERO, 1.0).unwrap().mesh(0.5);
    /// assert_eq!(mesh.indices.len(), 36);
    /// ```
    pub fn mesh(&self, tolerance: f64) -> TriMesh {
        mesh::build(self, tolerance)
    }

    /// The smallest distance `t >= 0`, in the units of the ray (millimetres), at which the ray
    /// meets the surface, or `None` when it never does.
    ///
    /// From outside this is the entry point; from inside it is the exit point. Algorithm: the ray
    /// is taken into the local frame and intersected in closed form with the exact shape (ray and
    /// quadric intersection; slab test, Kay and Kajiya 1986).
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::{Ray3, Solid, SolidShape};
    ///
    /// let ball = Solid::new(SolidShape::Sphere { radius: 100.0 }, DVec3::ZERO, DVec3::ZERO, 1.0)
    ///     .unwrap();
    /// let ray = Ray3::new(DVec3::new(0.0, 0.0, 1000.0), DVec3::NEG_Z).unwrap();
    /// assert!((ball.ray_hit(&ray).unwrap() - 900.0).abs() < 1e-9);
    /// ```
    pub fn ray_hit(&self, ray: &Ray3) -> Option<f64> {
        hit::ray_hit(self, ray)
    }

    /// The exact axis-aligned box of the placed solid, in world millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec3;
    /// use seamwright_geom::{Solid, SolidShape};
    ///
    /// let ball = Solid::new(
    ///     SolidShape::Sphere { radius: 150.0 },
    ///     DVec3::new(0.0, 150.0, 0.0),
    ///     DVec3::ZERO,
    ///     1.0,
    /// )
    /// .unwrap();
    /// assert_eq!(ball.bounds().max, DVec3::new(150.0, 300.0, 150.0));
    /// ```
    pub fn bounds(&self) -> Aabb3 {
        let rot = rotation_matrix(self.rotation);
        let scale = self.scale;
        match self.shape {
            SolidShape::Cuboid {
                width,
                height,
                depth,
            } => {
                let world = self.to_world();
                let (hx, hz) = (width / 2.0, depth / 2.0);
                Aabb3::from_points((0..8).map(|i| {
                    let corner = DVec3::new(
                        if i & 1 == 0 { -hx } else { hx },
                        if i & 2 == 0 { 0.0 } else { height },
                        if i & 4 == 0 { -hz } else { hz },
                    );
                    world.transform_point3(corner)
                }))
            }
            SolidShape::Sphere { radius } => {
                let extent = DVec3::splat(radius * scale);
                Aabb3 {
                    min: self.position - extent,
                    max: self.position + extent,
                }
            }
            SolidShape::Capsule { radius, height } => {
                let axis = rot * DVec3::Y * (capsule_half_axis(radius, height) * scale);
                let extent = axis.abs() + DVec3::splat(radius * scale);
                Aabb3 {
                    min: self.position - extent,
                    max: self.position + extent,
                }
            }
            SolidShape::Cone { radius, height } => {
                // The base circle's box has half extent r * sqrt(1 - n_i^2) along world axis i
                // for the world base normal n; the apex is the only other extreme candidate.
                let normal = rot * DVec3::Y;
                let half = DVec3::new(
                    (1.0 - normal.x * normal.x).max(0.0).sqrt(),
                    (1.0 - normal.y * normal.y).max(0.0).sqrt(),
                    (1.0 - normal.z * normal.z).max(0.0).sqrt(),
                ) * (radius * scale);
                let apex = self.position + normal * (height * scale);
                Aabb3 {
                    min: (self.position - half).min(apex),
                    max: (self.position + half).max(apex),
                }
            }
        }
    }
}

/// A triangle mesh in world space, in millimetres.
///
/// `normals` holds one unit outward normal per position. Triangles are counter-clockwise seen
/// from outside; `indices` lists three position indices per triangle.
///
/// # Examples
///
/// ```
/// use seamwright_geom::TriMesh;
///
/// assert!(TriMesh::default().indices.is_empty());
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriMesh {
    /// Vertex positions, in world millimetres.
    pub positions: Vec<DVec3>,
    /// Unit outward normal of the surface at each position.
    pub normals: Vec<DVec3>,
    /// Triangle corner indices into `positions`, three per triangle.
    pub indices: Vec<u32>,
}

/// The rotation about world X by `angles.x`, then Y by `angles.y`, then Z by `angles.z` (all in
/// radians): the matrix `Rz(z) * Ry(y) * Rx(x)`.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_geom::rotation_matrix;
///
/// let m = rotation_matrix(DVec3::new(std::f64::consts::FRAC_PI_2, 0.0, 0.0));
/// assert!((m * DVec3::Y - DVec3::Z).length() < 1e-12);
/// ```
pub fn rotation_matrix(angles: DVec3) -> DMat3 {
    DMat3::from_euler(EulerRot::ZYX, angles.z, angles.y, angles.x)
}

/// The angles, in radians, whose `rotation_matrix` is `matrix`: y in [-pi/2, pi/2], x and z in
/// (-pi, pi].
///
/// At |y| = pi/2 the split between x and z is not unique; the result is one of the angle sets
/// whose matrix equals `matrix`.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_geom::{rotation_angles, rotation_matrix};
///
/// let angles = DVec3::new(0.3, -0.5, 1.1);
/// let back = rotation_angles(rotation_matrix(angles));
/// assert!((back - angles).length() < 1e-12);
/// ```
pub fn rotation_angles(matrix: DMat3) -> DVec3 {
    let (z, y, x) = matrix.to_euler(EulerRot::ZYX);
    DVec3::new(x, y, z)
}
