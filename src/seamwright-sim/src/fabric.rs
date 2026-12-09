// SPDX-License-Identifier: GPL-3.0-only
//! The fabric parameters the cloth solver reads, in SI units.

/// The material of a draped piece. Warp runs along the pattern x axis and weft along the pattern
/// y axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fabric {
    /// Mass per area, kilograms per square metre.
    pub density_kg_m2: f64,
    /// Stretch stiffness along the warp, newtons per metre.
    pub warp_n_m: f64,
    /// Stretch stiffness along the weft, newtons per metre.
    pub weft_n_m: f64,
    /// Shear stiffness, newtons per metre.
    pub shear_n_m: f64,
    /// Bending stiffness, newton metres.
    pub bending_n_m: f64,
    /// Collision thickness, metres.
    pub thickness_m: f64,
    /// Coulomb friction coefficient, dimensionless.
    pub friction: f64,
}

/// A cotton-like woven fabric of 120 grams per square metre. Source: Luible 2008 thesis,
/// Annex G, "Cotton shirt woven (120 g/m2)", with the thesis simulator's default collision
/// thickness of 2 mm. The friction value 0.41 is the fabric-against-body friction of that row. The bending value is the mean of the
/// two printed values (3.3 and 5.7 micro newton metres). The source prints the tensile values as
/// weft then warp; that order is unconfirmed, so the warp and weft values here may be swapped.
pub const COTTON: Fabric = Fabric {
    density_kg_m2: 0.120,
    warp_n_m: 2000.0,
    weft_n_m: 3000.0,
    shear_n_m: 20.0,
    bending_n_m: 4.5e-6,
    thickness_m: 0.002,
    friction: 0.41,
};
