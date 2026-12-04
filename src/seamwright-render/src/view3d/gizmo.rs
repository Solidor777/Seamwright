// SPDX-License-Identifier: GPL-3.0-only
//! The transform gizmo: hit testing, the drawing description and the drag maths.
//!
//! Every handle has a fixed size in points; it is converted to millimetres at the gizmo centre
//! with [Camera::pixel_size_at], so the gizmo keeps its size on screen at any distance. Drag
//! maths: closest points of two lines and ray-plane intersection (Ericson 2005, "Real-Time
//! Collision Detection", 5.1.8 and 5.3.1).

use std::f64::consts::PI;

use glam::{DMat3, DVec2, DVec3};
use seamwright_geom::{Ray3, Solid, SolidShape, rotation_angles, rotation_matrix};

use super::camera::Camera;
use crate::canvas::Rgba;

/// Arrow length from the gizmo centre, in points.
const ARROW_LENGTH: f64 = 90.0;
/// Arrow head length along the arrow, in points.
const ARROW_HEAD_LENGTH: f64 = 14.0;
/// Arrow head half width, in points.
const ARROW_HEAD_HALF: f64 = 5.0;
/// Distance of a plane square's near corner from the centre along each of its axes, in points.
const PLANE_OFFSET: f64 = 25.0;
/// Side of a plane square, in points.
const PLANE_SIDE: f64 = 20.0;
/// Ring radius, in points.
const RING_RADIUS: f64 = 80.0;
/// Number of segments a ring is drawn and hit tested with.
const RING_SEGMENTS: usize = 64;
/// Distance of a scale box centre from the gizmo centre along its axis, in points.
const SCALE_BOX_DISTANCE: f64 = 90.0;
/// Half side of a scale box, in points.
const SCALE_BOX_HALF: f64 = 6.0;
/// Half side of the centre box, in points.
const CENTRE_BOX_HALF: f64 = 8.0;
/// Distance from a handle within which the pointer hits it, in points.
const HIT_TOLERANCE: f64 = 8.0;
/// Move step, in millimetres.
const MOVE_STEP: f64 = 10.0;
/// Rotation step, in radians (15 degrees).
const ROTATE_STEP: f64 = PI / 12.0;
/// Scale factor step.
const SCALE_STEP: f64 = 0.1;
/// Smallest primitive size, in millimetres.
const MIN_SIZE: f64 = 1.0;
/// Largest primitive size, in millimetres.
const MAX_SIZE: f64 = 100_000.0;
/// Smallest primitive scale ratio.
const MIN_SCALE: f64 = 0.01;
/// Largest primitive scale ratio.
const MAX_SCALE: f64 = 100.0;
/// Smallest factor of one drag.
const MIN_FACTOR: f64 = 0.01;
/// Largest factor of one drag.
const MAX_FACTOR: f64 = 100.0;
/// Sine (cosine, for a plane) of the angle below which a ray counts as parallel.
const PARALLEL: f64 = 1e-9;
/// Smallest absolute cosine between a pointer ray and a plane square's normal for the square to
/// take a press; a flatter square is seen nearly edge on and its drag would be erratic.
const PLANE_MIN_COSINE: f64 = 0.1;
/// Smallest absolute cosine between the press ray and a ring's normal for the drag to read the
/// angle from the pointer's position in the ring plane; a flatter ring is dragged along its
/// screen tangent.
const RING_PLANE_MIN_COSINE: f64 = 0.25;
/// Number of ring points searched for the one nearest the press when dragging along the tangent.
const RING_SEARCH_POINTS: usize = 720;
/// Distance in points within which a ring point counts as equally near the press; the one nearest
/// the camera wins.
const RING_SEARCH_TIE: f64 = 1.0;
/// Step of the central difference that measures a ring point's screen speed, in radians.
const RING_SPEED_STEP: f64 = 1e-4;
/// Smallest screen speed of a ring point, as a fraction of the ring radius in points per radian;
/// a slower point (the ring seen edge on, at its ends) turns less than the pointer moves.
const RING_MIN_SPEED: f64 = 0.25;

/// What the gizmo does to the selection.
///
/// # Examples
///
/// ```
/// use seamwright_render::view3d::GizmoMode;
///
/// assert_ne!(GizmoMode::Move, GizmoMode::Rotate);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GizmoMode {
    /// Arrows and plane squares that translate.
    Move,
    /// Rings that rotate about a world axis.
    Rotate,
    /// Boxes that resize and a centre box that changes the scale ratio.
    Scale,
}

/// A world axis.
///
/// # Examples
///
/// ```
/// use seamwright_render::view3d::Axis;
///
/// assert_ne!(Axis::X, Axis::Z);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// World X.
    X,
    /// World Y, up.
    Y,
    /// World Z.
    Z,
}

impl Axis {
    /// The unit vector of the axis.
    fn dir(self) -> DVec3 {
        match self {
            Axis::X => DVec3::X,
            Axis::Y => DVec3::Y,
            Axis::Z => DVec3::Z,
        }
    }

    /// The two other axes, as unit vectors.
    fn others(self) -> (DVec3, DVec3) {
        match self {
            Axis::X => (DVec3::Y, DVec3::Z),
            Axis::Y => (DVec3::Z, DVec3::X),
            Axis::Z => (DVec3::X, DVec3::Y),
        }
    }

    /// The colour of the axis.
    fn colour(self) -> Rgba {
        match self {
            Axis::X => colour(0.90, 0.25, 0.25),
            Axis::Y => colour(0.35, 0.80, 0.30),
            Axis::Z => colour(0.25, 0.45, 0.95),
        }
    }
}

/// A part of the gizmo the pointer can grab.
///
/// # Examples
///
/// ```
/// use seamwright_render::view3d::{Axis, Handle};
///
/// assert_ne!(Handle::Arrow(Axis::X), Handle::Plane(Axis::X));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// The move arrow along an axis.
    Arrow(Axis),
    /// The move square in the plane normal to the axis.
    Plane(Axis),
    /// The rotation ring about an axis.
    Ring(Axis),
    /// The resize box on an axis.
    ScaleBox(Axis),
    /// The centre box that changes the scale ratio.
    ScaleCentre,
}

impl Handle {
    /// The colour of the handle when it is not highlighted.
    fn colour(self) -> Rgba {
        match self {
            Handle::Arrow(a) | Handle::Plane(a) | Handle::Ring(a) | Handle::ScaleBox(a) => {
                a.colour()
            }
            Handle::ScaleCentre => colour(0.85, 0.85, 0.85),
        }
    }
}

impl GizmoMode {
    /// The handles of the mode, in hit priority order: on equal distance the first wins.
    fn handles(self) -> Vec<Handle> {
        let axes = [Axis::X, Axis::Y, Axis::Z];
        match self {
            GizmoMode::Move => axes
                .into_iter()
                .map(Handle::Plane)
                .chain(axes.into_iter().map(Handle::Arrow))
                .collect(),
            GizmoMode::Rotate => axes.into_iter().map(Handle::Ring).collect(),
            GizmoMode::Scale => std::iter::once(Handle::ScaleCentre)
                .chain(axes.into_iter().map(Handle::ScaleBox))
                .collect(),
        }
    }
}

/// An opaque colour from channels in 0 to 1.
fn colour(r: f64, g: f64, b: f64) -> Rgba {
    let byte = |v: f64| (v * 255.0).round() as u8;
    Rgba([byte(r), byte(g), byte(b), 255])
}

/// The colour of the highlighted handle.
fn highlight_colour() -> Rgba {
    colour(1.0, 0.85, 0.20)
}

/// The gizmo: a mode and the point, in world millimetres, it is drawn at.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_render::view3d::{Gizmo, GizmoMode};
///
/// let gizmo = Gizmo { mode: GizmoMode::Move, centre: DVec3::ZERO };
/// assert_eq!(gizmo.mode, GizmoMode::Move);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gizmo {
    /// The active mode.
    pub mode: GizmoMode,
    /// The gizmo centre, in world millimetres.
    pub centre: DVec3,
}

/// A line of the gizmo drawing, in world millimetres.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_render::canvas::Rgba;
/// use seamwright_render::view3d::GizmoLine;
///
/// let line = GizmoLine { from: DVec3::ZERO, to: DVec3::X, colour: Rgba([255; 4]) };
/// assert_eq!(line.to, DVec3::X);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GizmoLine {
    /// Start, in world millimetres.
    pub from: DVec3,
    /// End, in world millimetres.
    pub to: DVec3,
    /// Line colour.
    pub colour: Rgba,
}

/// A filled triangle of the gizmo drawing, in world millimetres.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_render::canvas::Rgba;
/// use seamwright_render::view3d::GizmoTriangle;
///
/// let triangle = GizmoTriangle {
///     corners: [DVec3::ZERO, DVec3::X, DVec3::Y],
///     colour: Rgba([255; 4]),
/// };
/// assert_eq!(triangle.corners[1], DVec3::X);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GizmoTriangle {
    /// Corners, in world millimetres.
    pub corners: [DVec3; 3],
    /// Fill colour.
    pub colour: Rgba,
}

/// Everything the gizmo draws: lines and filled triangles.
///
/// # Examples
///
/// ```
/// use seamwright_render::view3d::GizmoDrawing;
///
/// assert!(GizmoDrawing::default().lines.is_empty());
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GizmoDrawing {
    /// The lines.
    pub lines: Vec<GizmoLine>,
    /// The filled triangles.
    pub triangles: Vec<GizmoTriangle>,
}

/// The pointer movement of one drag step: from the press point to the current point, in points
/// from the top-left corner of the viewport, and whether Ctrl stepping is on.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_render::view3d::GizmoPointer;
///
/// let pointer = GizmoPointer { from: DVec2::ZERO, to: DVec2::X, step: false };
/// assert!(!pointer.step);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GizmoPointer {
    /// The press point, in points.
    pub from: DVec2,
    /// The current point, in points.
    pub to: DVec2,
    /// Whether the result snaps to steps.
    pub step: bool,
}

/// The effect of one drag on every solid.
#[derive(Clone, Copy, Debug)]
enum Change {
    /// Translate by a vector, in millimetres.
    Move(DVec3),
    /// Turn about a world axis through the gizmo centre by an angle, in radians.
    Turn(Axis, f64),
    /// Multiply the size along an axis by a factor.
    Resize(Axis, f64),
    /// Multiply the scale ratio by a factor.
    Rescale(f64),
}

impl Gizmo {
    /// The handle under the pointer, or `None`. The pointer is in points from the top-left corner
    /// of a viewport of `viewport` points. The nearest handle within 8 points wins; on equal
    /// distance a plane square wins over an arrow. A plane square seen nearly edge on (the cosine
    /// between the pointer ray and its normal below 0.1) is never hit.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, DVec3};
    /// use seamwright_render::view3d::{Axis, Camera, Gizmo, GizmoMode, Handle};
    ///
    /// let gizmo = Gizmo { mode: GizmoMode::Move, centre: DVec3::ZERO };
    /// let hit = gizmo.hit(&Camera::fixed(), DVec2::new(800.0, 600.0), DVec2::new(460.0, 300.0));
    /// assert_eq!(hit, Some(Handle::Arrow(Axis::X)));
    /// ```
    pub fn hit(&self, camera: &Camera, viewport: DVec2, pointer: DVec2) -> Option<Handle> {
        let unit = camera.pixel_size_at(self.centre, viewport);
        let mut best: Option<(f64, Handle)> = None;
        let ray = camera.ray(pointer, viewport);
        for handle in self.mode.handles() {
            if let Handle::Plane(a) = handle
                && a.dir().dot(ray.dir).abs() < PLANE_MIN_COSINE
            {
                continue;
            }
            if let Some(distance) = self.screen_distance(handle, unit, camera, viewport, pointer)
                && distance <= HIT_TOLERANCE
                && best.is_none_or(|(nearest, _)| distance < nearest)
            {
                best = Some((distance, handle));
            }
        }
        best.map(|(_, handle)| handle)
    }

    /// The distance in points from the pointer to a handle on screen, or `None` when part of the
    /// handle is behind the camera. `unit` is millimetres per point at the gizmo centre.
    fn screen_distance(
        &self,
        handle: Handle,
        unit: f64,
        camera: &Camera,
        viewport: DVec2,
        pointer: DVec2,
    ) -> Option<f64> {
        let project = |p: DVec3| camera.project(p, viewport);
        let c = self.centre;
        match handle {
            Handle::Arrow(a) => {
                let tip = project(c + a.dir() * ARROW_LENGTH * unit)?;
                Some(segment_distance(pointer, project(c)?, tip))
            }
            Handle::Plane(a) => {
                let corners = plane_corners(a, c, unit);
                let screen = [
                    project(corners[0])?,
                    project(corners[1])?,
                    project(corners[2])?,
                    project(corners[3])?,
                ];
                Some(quad_distance(pointer, &screen))
            }
            Handle::Ring(a) => {
                let ring: Option<Vec<DVec2>> =
                    ring_points(a, c, unit).into_iter().map(project).collect();
                let ring = ring?;
                ring.iter()
                    .zip(ring.iter().cycle().skip(1))
                    .map(|(p, q)| segment_distance(pointer, *p, *q))
                    .reduce(f64::min)
            }
            Handle::ScaleBox(a) => {
                let at = project(c + a.dir() * SCALE_BOX_DISTANCE * unit)?;
                Some(square_distance(pointer, at, SCALE_BOX_HALF))
            }
            Handle::ScaleCentre => Some(square_distance(pointer, project(c)?, CENTRE_BOX_HALF)),
        }
    }

    /// The lines and triangles of the gizmo for `camera`, with `highlighted` drawn in the
    /// highlight colour. Positions are world millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, DVec3};
    /// use seamwright_render::view3d::{Camera, Gizmo, GizmoMode};
    ///
    /// let gizmo = Gizmo { mode: GizmoMode::Rotate, centre: DVec3::ZERO };
    /// let drawing = gizmo.drawing(&Camera::fixed(), DVec2::new(800.0, 600.0), None);
    /// assert_eq!(drawing.lines.len(), 3 * 64);
    /// ```
    pub fn drawing(
        &self,
        camera: &Camera,
        viewport: DVec2,
        highlighted: Option<Handle>,
    ) -> GizmoDrawing {
        let unit = camera.pixel_size_at(self.centre, viewport);
        let c = self.centre;
        let mut out = GizmoDrawing::default();
        for handle in self.mode.handles() {
            let colour = if highlighted == Some(handle) {
                highlight_colour()
            } else {
                handle.colour()
            };
            match handle {
                Handle::Arrow(a) => {
                    let tip = c + a.dir() * ARROW_LENGTH * unit;
                    out.lines.push(GizmoLine {
                        from: c,
                        to: tip,
                        colour,
                    });
                    let (u, v) = a.others();
                    let base = c + a.dir() * (ARROW_LENGTH - ARROW_HEAD_LENGTH) * unit;
                    let half = ARROW_HEAD_HALF * unit;
                    let ring = [
                        base + (u + v) * half,
                        base + (v - u) * half,
                        base - (u + v) * half,
                        base + (u - v) * half,
                    ];
                    for i in 0..4 {
                        out.triangles.push(GizmoTriangle {
                            corners: [tip, ring[i], ring[(i + 1) % 4]],
                            colour,
                        });
                    }
                    push_quad(&mut out, ring, colour);
                }
                Handle::Plane(a) => push_quad(&mut out, plane_corners(a, c, unit), colour),
                Handle::Ring(a) => {
                    let ring = ring_points(a, c, unit);
                    for (p, q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                        out.lines.push(GizmoLine {
                            from: *p,
                            to: *q,
                            colour,
                        });
                    }
                }
                Handle::ScaleBox(a) => {
                    let at = c + a.dir() * SCALE_BOX_DISTANCE * unit;
                    out.lines.push(GizmoLine {
                        from: c,
                        to: at,
                        colour,
                    });
                    push_cube(&mut out, at, SCALE_BOX_HALF * unit, colour);
                }
                Handle::ScaleCentre => push_cube(&mut out, c, CENTRE_BOX_HALF * unit, colour),
            }
        }
        out
    }

    /// The solids a drag of `handle` produces, one per solid of `start` in the same order. The
    /// result is computed from `start`, the solids as they were at the press, so repeated calls
    /// with a growing pointer movement do not accumulate error. A ray parallel to the plane or
    /// line the drag must meet changes nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, DVec3};
    /// use seamwright_geom::{Solid, SolidShape};
    /// use seamwright_render::view3d::{Axis, Camera, Gizmo, GizmoMode, GizmoPointer, Handle};
    ///
    /// let camera = Camera::fixed();
    /// let viewport = DVec2::new(800.0, 600.0);
    /// let ball = Solid::new(SolidShape::Sphere { radius: 50.0 }, DVec3::ZERO, DVec3::ZERO, 1.0)
    ///     .unwrap();
    /// let gizmo = Gizmo { mode: GizmoMode::Move, centre: DVec3::ZERO };
    /// let pointer = GizmoPointer {
    ///     from: camera.project(DVec3::new(100.0, 0.0, 0.0), viewport).unwrap(),
    ///     to: camera.project(DVec3::new(150.0, 0.0, 0.0), viewport).unwrap(),
    ///     step: false,
    /// };
    /// let moved = gizmo.drag(Handle::Arrow(Axis::X), &[ball], pointer, &camera, viewport);
    /// assert!((moved[0].position() - DVec3::new(50.0, 0.0, 0.0)).length() < 1e-6);
    /// ```
    pub fn drag(
        &self,
        handle: Handle,
        start: &[Solid],
        pointer: GizmoPointer,
        camera: &Camera,
        viewport: DVec2,
    ) -> Vec<Solid> {
        match self.change(handle, pointer, camera, viewport) {
            Some(change) => start
                .iter()
                .map(|solid| change.apply(solid, self.centre))
                .collect(),
            None => start.to_vec(),
        }
    }

    /// The change a drag makes, or `None` when a pointer ray is parallel to what it must meet.
    fn change(
        &self,
        handle: Handle,
        pointer: GizmoPointer,
        camera: &Camera,
        viewport: DVec2,
    ) -> Option<Change> {
        let c = self.centre;
        let ray_from = camera.ray(pointer.from, viewport);
        let ray_to = camera.ray(pointer.to, viewport);
        match handle {
            Handle::Arrow(a) => {
                let d = a.dir();
                let t = line_parameter(c, d, &ray_to)? - line_parameter(c, d, &ray_from)?;
                Some(Change::Move(d * stepped(t, MOVE_STEP, pointer.step)))
            }
            Handle::Plane(a) => {
                let n = a.dir();
                let delta = plane_hit(c, n, &ray_to)? - plane_hit(c, n, &ray_from)?;
                Some(Change::Move(DVec3::new(
                    stepped(delta.x, MOVE_STEP, pointer.step),
                    stepped(delta.y, MOVE_STEP, pointer.step),
                    stepped(delta.z, MOVE_STEP, pointer.step),
                )))
            }
            Handle::Ring(a) => {
                let n = a.dir();
                let angle = if n.dot(ray_from.dir).abs() < RING_PLANE_MIN_COSINE {
                    let unit = camera.pixel_size_at(c, viewport);
                    ring_tangent_angle(a, c, unit, camera, viewport, pointer)?
                } else {
                    let u = plane_hit(c, n, &ray_from)? - c;
                    let v = plane_hit(c, n, &ray_to)? - c;
                    n.dot(u.cross(v)).atan2(u.dot(v))
                };
                Some(Change::Turn(a, stepped(angle, ROTATE_STEP, pointer.step)))
            }
            Handle::ScaleBox(a) => {
                let d = a.dir();
                let from = line_parameter(c, d, &ray_from)?;
                let to = line_parameter(c, d, &ray_to)?;
                let raw = if from.abs() < PARALLEL {
                    1.0
                } else {
                    to / from
                };
                Some(Change::Resize(a, drag_factor(raw, pointer.step)))
            }
            Handle::ScaleCentre => {
                let at = camera.project(c, viewport)?;
                let from = (pointer.from - at).length();
                let to = (pointer.to - at).length();
                let raw = if from < PARALLEL { 1.0 } else { to / from };
                Some(Change::Rescale(drag_factor(raw, pointer.step)))
            }
        }
    }
}

impl Change {
    /// The solid with the change applied; `centre` is the gizmo centre, in millimetres. A result
    /// that is not a valid solid is the solid unchanged.
    fn apply(self, solid: &Solid, centre: DVec3) -> Solid {
        let mut shape = solid.shape();
        let mut position = solid.position();
        let mut rotation = solid.rotation();
        let mut scale = solid.scale();
        match self {
            Change::Move(delta) => position += delta,
            Change::Turn(axis, angle) => {
                let turn = DMat3::from_axis_angle(axis.dir(), angle);
                position = centre + turn * (position - centre);
                rotation = rotation_angles(turn * rotation_matrix(rotation));
            }
            Change::Resize(axis, factor) => shape = resized(shape, axis, factor),
            Change::Rescale(factor) => scale = (scale * factor).clamp(MIN_SCALE, MAX_SCALE),
        }
        Solid::new(shape, position, rotation, scale).unwrap_or(*solid)
    }
}

/// The shape with the size along `axis` multiplied by `factor`, each size kept within 1 to
/// 100 000 mm. A capsule keeps its height at least twice its radius.
fn resized(shape: SolidShape, axis: Axis, factor: f64) -> SolidShape {
    let size = |v: f64| (v * factor).clamp(MIN_SIZE, MAX_SIZE);
    match (shape, axis) {
        (SolidShape::Cone { radius, height }, Axis::Y) => SolidShape::Cone {
            radius,
            height: size(height),
        },
        (SolidShape::Cone { radius, height }, _) => SolidShape::Cone {
            radius: size(radius),
            height,
        },
        (
            SolidShape::Cuboid {
                width,
                height,
                depth,
            },
            Axis::X,
        ) => SolidShape::Cuboid {
            width: size(width),
            height,
            depth,
        },
        (
            SolidShape::Cuboid {
                width,
                height,
                depth,
            },
            Axis::Y,
        ) => SolidShape::Cuboid {
            width,
            height: size(height),
            depth,
        },
        (
            SolidShape::Cuboid {
                width,
                height,
                depth,
            },
            Axis::Z,
        ) => SolidShape::Cuboid {
            width,
            height,
            depth: size(depth),
        },
        (SolidShape::Capsule { radius, height }, Axis::Y) => SolidShape::Capsule {
            radius,
            height: size(height).max(2.0 * radius),
        },
        (SolidShape::Capsule { radius, height }, _) => {
            let radius = size(radius);
            SolidShape::Capsule {
                radius,
                height: height.max(2.0 * radius),
            }
        }
        (SolidShape::Sphere { radius }, _) => SolidShape::Sphere {
            radius: size(radius),
        },
    }
}

/// `value` rounded to the nearest multiple of `step` when `on` is set.
fn stepped(value: f64, step: f64, on: bool) -> f64 {
    if on {
        (value / step).round() * step
    } else {
        value
    }
}

/// A drag factor kept within 0.01 to 100 and, when stepping, rounded to the nearest 0.1 and at
/// least 0.1.
fn drag_factor(raw: f64, step: bool) -> f64 {
    let factor = raw.clamp(MIN_FACTOR, MAX_FACTOR);
    if step {
        stepped(factor, SCALE_STEP, true).max(SCALE_STEP)
    } else {
        factor
    }
}

/// The parameter `s` of the point `origin + s * dir` on the line that is closest to the
/// ray, or `None` when the ray is parallel to the line. `dir` is a unit vector. Source:
/// closest points of two lines (Ericson 2005, 5.1.8).
fn line_parameter(origin: DVec3, dir: DVec3, ray: &Ray3) -> Option<f64> {
    if dir.cross(ray.dir).length() < PARALLEL {
        return None;
    }
    let b = dir.dot(ray.dir);
    let r = origin - ray.origin;
    Some((b * ray.dir.dot(r) - dir.dot(r)) / (1.0 - b * b))
}

/// Where the ray meets the plane through `point` with unit normal `normal`, or `None` when the
/// ray is parallel to it. Source: ray-plane intersection (Ericson 2005, 5.3.1).
fn plane_hit(point: DVec3, normal: DVec3, ray: &Ray3) -> Option<DVec3> {
    let cosine = normal.dot(ray.dir);
    if cosine.abs() < PARALLEL {
        return None;
    }
    Some(ray.at(normal.dot(point - ray.origin) / cosine))
}

/// The angle in radians, positive about the axis, that a pointer movement turns a ring seen
/// nearly edge on. The ring point nearest the press (the one nearest the camera among equals)
/// moves on screen at a speed `s` in points per radian; the angle is the pointer movement
/// projected on `s`, divided by the squared speed. Source: least-squares fit of a one-parameter
/// motion to a displacement (Golub and Van Loan 2013, ch. 5). `unit` is millimetres per point.
fn ring_tangent_angle(
    axis: Axis,
    c: DVec3,
    unit: f64,
    camera: &Camera,
    viewport: DVec2,
    pointer: GizmoPointer,
) -> Option<f64> {
    let (u, v) = axis.others();
    let radius = RING_RADIUS * unit;
    let at = |angle: f64| c + (u * angle.cos() + v * angle.sin()) * radius;
    let samples: Vec<(f64, DVec2)> = (0..RING_SEARCH_POINTS)
        .filter_map(|i| {
            let angle = 2.0 * PI * i as f64 / RING_SEARCH_POINTS as f64;
            Some((angle, camera.project(at(angle), viewport)?))
        })
        .collect();
    let nearest = samples
        .iter()
        .map(|(_, p)| (*p - pointer.from).length())
        .fold(f64::INFINITY, f64::min);
    let (angle, _) = samples
        .iter()
        .filter(|(_, p)| (*p - pointer.from).length() <= nearest + RING_SEARCH_TIE)
        .min_by(|(a, _), (b, _)| {
            let da = (at(*a) - camera.eye).length_squared();
            let db = (at(*b) - camera.eye).length_squared();
            da.total_cmp(&db)
        })?;
    let ahead = camera.project(at(angle + RING_SPEED_STEP), viewport)?;
    let behind = camera.project(at(angle - RING_SPEED_STEP), viewport)?;
    let speed = (ahead - behind) / (2.0 * RING_SPEED_STEP);
    let floor = RING_MIN_SPEED * RING_RADIUS;
    let divisor = speed.length().max(floor).powi(2);
    Some((pointer.to - pointer.from).dot(speed) / divisor)
}

/// The four corners of the plane square for `axis` around centre `c`, in order around the
/// square. `unit` is millimetres per point.
fn plane_corners(axis: Axis, c: DVec3, unit: f64) -> [DVec3; 4] {
    let (u, v) = axis.others();
    let near = PLANE_OFFSET * unit;
    let far = (PLANE_OFFSET + PLANE_SIDE) * unit;
    [
        c + u * near + v * near,
        c + u * far + v * near,
        c + u * far + v * far,
        c + u * near + v * far,
    ]
}

/// The points of the ring about `axis` around centre `c`; consecutive points, and the last and
/// the first, are the ends of a segment. `unit` is millimetres per point.
fn ring_points(axis: Axis, c: DVec3, unit: f64) -> Vec<DVec3> {
    let (u, v) = axis.others();
    (0..RING_SEGMENTS)
        .map(|i| {
            let angle = 2.0 * PI * i as f64 / RING_SEGMENTS as f64;
            c + (u * angle.cos() + v * angle.sin()) * RING_RADIUS * unit
        })
        .collect()
}

/// Adds the two triangles of a quad given in order around its edge.
fn push_quad(out: &mut GizmoDrawing, q: [DVec3; 4], colour: Rgba) {
    out.triangles.push(GizmoTriangle {
        corners: [q[0], q[1], q[2]],
        colour,
    });
    out.triangles.push(GizmoTriangle {
        corners: [q[0], q[2], q[3]],
        colour,
    });
}

/// Adds the twelve triangles of an axis-aligned cube of half side `half` around `at`.
fn push_cube(out: &mut GizmoDrawing, at: DVec3, half: f64, colour: Rgba) {
    let corner = |i: usize| {
        at + DVec3::new(
            if i & 1 == 0 { -half } else { half },
            if i & 2 == 0 { -half } else { half },
            if i & 4 == 0 { -half } else { half },
        )
    };
    for face in [
        [0, 1, 3, 2],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 3, 7, 5],
    ] {
        push_quad(out, face.map(corner), colour);
    }
}

/// The distance from `p` to the segment from `a` to `b`.
fn segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let length_squared = ab.length_squared();
    let t = if length_squared == 0.0 {
        0.0
    } else {
        ((p - a).dot(ab) / length_squared).clamp(0.0, 1.0)
    };
    (p - (a + ab * t)).length()
}

/// The distance from `p` to a convex quad given in order around its edge; 0 inside. A quad seen edge on has no inside.
fn quad_distance(p: DVec2, q: &[DVec2; 4]) -> f64 {
    let sides: Vec<f64> = (0..4)
        .map(|i| (q[(i + 1) % 4] - q[i]).perp_dot(p - q[i]))
        .collect();
    if sides.iter().all(|s| *s > 0.0) || sides.iter().all(|s| *s < 0.0) {
        return 0.0;
    }
    (0..4)
        .map(|i| segment_distance(p, q[i], q[(i + 1) % 4]))
        .fold(f64::INFINITY, f64::min)
}

/// The distance from `p` to the axis-aligned square of half side `half` around `at`; 0 inside.
fn square_distance(p: DVec2, at: DVec2, half: f64) -> f64 {
    let outside = ((p - at).abs() - DVec2::splat(half)).max(DVec2::ZERO);
    outside.length()
}

#[cfg(test)]
mod tests;
