// SPDX-License-Identifier: GPL-3.0-only
//! The pattern model: the kinds that describe sewing-pattern pieces, typed views over their
//! objects, and the errors the pattern code reports.
//!
//! A piece owns one outline contour and any number of internal contours. A contour is a chain of
//! segments, and a segment joins two point objects. Lengths are millimetres, the pattern plane is
//! y up, and every handle is an offset from its own end point.

mod error;
mod geometry;
mod kinds;
pub mod measure;
mod placement;
mod side;
mod views;

pub use error::{ERROR_KEYS, PatternError, PatternIssue, Severity};
pub use geometry::{ContourGeom, EdgeGeom, Owner, PatternGeometry, PieceGeom};
pub use kinds::{
    ContourRole, DEFAULT_PARTICLE_DISTANCE_MM, GROUP_SIMULATION, KIND_CONTOUR, KIND_GUIDE,
    KIND_PIECE, KIND_POINT, KIND_SEGMENT, MAX_PARTICLE_DISTANCE_MM, MIN_PARTICLE_DISTANCE_MM,
    NAMESPACE, PatternKinds, SECTION_VERSION, SegmentShape, kind_schemas,
};
pub use placement::{DEFAULT_PLACEMENT_DISTANCE_MM, GROUP_PLACEMENT, Placement};
pub use side::{ContourPlace, MIN_SIDE_MM, SeamSide, SideGeom, SidePoint, nearest_place, place_at};
pub use views::{ContourView, GuideView, PieceView, PointView, SegmentView, segment_curves};
