// SPDX-License-Identifier: GPL-3.0-only
//! Display units: the units the interface shows lengths and angles in.
//!
//! A document stores lengths in millimetres and angles in radians. The interface converts a
//! stored value to the user's display unit to show it, and back when the user types one.

use seamwright_doc::Unit;

#[cfg(test)]
mod tests;

/// A unit lengths are shown in.
///
/// # Examples
///
/// ```
/// use seamwright_ui::LengthUnit;
///
/// assert_eq!(LengthUnit::default(), LengthUnit::Millimetre);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LengthUnit {
    /// Millimetres.
    #[default]
    Millimetre,
    /// Centimetres: 10 mm each.
    Centimetre,
    /// Inches: 25.4 mm each.
    Inch,
}

impl LengthUnit {
    /// Every length unit, in the order a list shows them.
    pub const ALL: [LengthUnit; 3] = [
        LengthUnit::Millimetre,
        LengthUnit::Centimetre,
        LengthUnit::Inch,
    ];

    /// The unit's name in a settings file: `mm`, `cm` or `in`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::LengthUnit;
    ///
    /// assert_eq!(LengthUnit::Inch.id(), "in");
    /// ```
    pub fn id(self) -> &'static str {
        match self {
            LengthUnit::Millimetre => "mm",
            LengthUnit::Centimetre => "cm",
            LengthUnit::Inch => "in",
        }
    }

    /// The unit a settings file names `id`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::LengthUnit;
    ///
    /// assert_eq!(LengthUnit::from_id("cm"), Some(LengthUnit::Centimetre));
    /// assert_eq!(LengthUnit::from_id("yard"), None);
    /// ```
    pub fn from_id(id: &str) -> Option<LengthUnit> {
        LengthUnit::ALL.into_iter().find(|unit| unit.id() == id)
    }

    /// The length of one of this unit, in millimetres.
    fn millimetres(self) -> f64 {
        match self {
            LengthUnit::Millimetre => 1.0,
            LengthUnit::Centimetre => 10.0,
            LengthUnit::Inch => 25.4,
        }
    }
}

/// A unit angles are shown in.
///
/// # Examples
///
/// ```
/// use seamwright_ui::AngleUnit;
///
/// assert_eq!(AngleUnit::default(), AngleUnit::Degree);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AngleUnit {
    /// Degrees: 180 to a half turn.
    #[default]
    Degree,
    /// Radians.
    Radian,
}

impl AngleUnit {
    /// Every angle unit, in the order a list shows them.
    pub const ALL: [AngleUnit; 2] = [AngleUnit::Degree, AngleUnit::Radian];

    /// The unit's name in a settings file: `deg` or `rad`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::AngleUnit;
    ///
    /// assert_eq!(AngleUnit::Degree.id(), "deg");
    /// ```
    pub fn id(self) -> &'static str {
        match self {
            AngleUnit::Degree => "deg",
            AngleUnit::Radian => "rad",
        }
    }

    /// The unit a settings file names `id`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_ui::AngleUnit;
    ///
    /// assert_eq!(AngleUnit::from_id("rad"), Some(AngleUnit::Radian));
    /// assert_eq!(AngleUnit::from_id("grad"), None);
    /// ```
    pub fn from_id(id: &str) -> Option<AngleUnit> {
        AngleUnit::ALL.into_iter().find(|unit| unit.id() == id)
    }
}

/// The units the interface shows values in.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Unit;
/// use seamwright_ui::{AngleUnit, DisplayUnits, LengthUnit};
///
/// let units = DisplayUnits { length: LengthUnit::Centimetre, angle: AngleUnit::Degree };
/// assert_eq!(units.to_display(Unit::Millimetre, 250.0), 25.0);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisplayUnits {
    /// The unit lengths are shown in.
    pub length: LengthUnit,
    /// The unit angles are shown in.
    pub angle: AngleUnit,
}

impl DisplayUnits {
    /// The stored `value` in the display unit: a length in millimetres as the length unit, an
    /// angle in radians as the angle unit, and a plain number, a strength in newtons per metre or a
    /// force in newtons as it is.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Unit;
    /// use seamwright_ui::{AngleUnit, DisplayUnits, LengthUnit};
    ///
    /// let units = DisplayUnits { length: LengthUnit::Inch, angle: AngleUnit::Degree };
    /// assert_eq!(units.to_display(Unit::Millimetre, 50.8), 2.0);
    /// assert_eq!(units.to_display(Unit::Dimensionless, 0.5), 0.5);
    /// ```
    pub fn to_display(&self, unit: Unit, value: f64) -> f64 {
        match (unit, self.angle) {
            (Unit::Millimetre, _) => value / self.length.millimetres(),
            (Unit::Radian, AngleUnit::Degree) => value * 180.0 / std::f64::consts::PI,
            (Unit::Radian, AngleUnit::Radian)
            | (Unit::Dimensionless | Unit::NewtonPerMetre | Unit::Newton, _) => value,
        }
    }

    /// The displayed `value` in the stored unit: millimetres for a length, radians for an
    /// angle, and a plain number, a strength or a force as it is.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Unit;
    /// use seamwright_ui::{AngleUnit, DisplayUnits, LengthUnit};
    ///
    /// let units = DisplayUnits { length: LengthUnit::Centimetre, angle: AngleUnit::Degree };
    /// assert_eq!(units.from_display(Unit::Millimetre, 2.5), 25.0);
    /// ```
    pub fn from_display(&self, unit: Unit, value: f64) -> f64 {
        match (unit, self.angle) {
            (Unit::Millimetre, _) => value * self.length.millimetres(),
            (Unit::Radian, AngleUnit::Degree) => value * std::f64::consts::PI / 180.0,
            (Unit::Radian, AngleUnit::Radian)
            | (Unit::Dimensionless | Unit::NewtonPerMetre | Unit::Newton, _) => value,
        }
    }

    /// The number of decimal places a value of `unit` is shown with.
    ///
    /// Each count resolves about a hundredth of a millimetre or of a degree: 2 for millimetres
    /// and degrees, 3 for centimetres, plain numbers, strengths and forces, 4 for inches and radians.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Unit;
    /// use seamwright_ui::DisplayUnits;
    ///
    /// assert_eq!(DisplayUnits::default().decimals(Unit::Millimetre), 2);
    /// ```
    pub fn decimals(&self, unit: Unit) -> usize {
        match (unit, self.length, self.angle) {
            (Unit::Millimetre, LengthUnit::Millimetre, _) => 2,
            (Unit::Millimetre, LengthUnit::Centimetre, _) => 3,
            (Unit::Millimetre, LengthUnit::Inch, _) => 4,
            (Unit::Radian, _, AngleUnit::Degree) => 2,
            (Unit::Radian, _, AngleUnit::Radian) => 4,
            (Unit::Dimensionless | Unit::NewtonPerMetre | Unit::Newton, _, _) => 3,
        }
    }

    /// The symbol shown after a value of `unit`, empty for a plain number, `N/m` for a strength and `N`
    /// for a force.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Unit;
    /// use seamwright_ui::DisplayUnits;
    ///
    /// assert_eq!(DisplayUnits::default().suffix(Unit::Radian), "°");
    /// assert_eq!(DisplayUnits::default().suffix(Unit::Dimensionless), "");
    /// ```
    pub fn suffix(&self, unit: Unit) -> &'static str {
        match (unit, self.angle) {
            (Unit::Millimetre, _) => self.length.id(),
            (Unit::Radian, AngleUnit::Degree) => "°",
            (Unit::Radian, AngleUnit::Radian) => "rad",
            (Unit::Dimensionless, _) => "",
            (Unit::NewtonPerMetre, _) => "N/m",
            (Unit::Newton, _) => "N",
        }
    }
}

/// The stored `value` of `unit` as the interface shows it: converted to the display unit, with
/// that unit's decimals, then a space and the suffix when there is one.
pub(crate) fn display_number(units: &DisplayUnits, unit: Unit, value: f64) -> String {
    let shown = units.to_display(unit, value);
    let number = format!("{shown:.*}", units.decimals(unit));
    match units.suffix(unit) {
        "" => number,
        suffix => format!("{number} {suffix}"),
    }
}
