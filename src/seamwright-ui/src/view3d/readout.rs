// SPDX-License-Identifier: GPL-3.0-only
//! The text beside the pointer during a drag in the 3D view.

use seamwright_doc::Unit;
use seamwright_render::view3d::DragAmount;

use crate::strings::{Strings, Text};
use crate::units::{DisplayUnits, display_number};

#[cfg(test)]
mod tests;

/// The text for the amount a drag applied: a length or an angle in the display units, or a
/// factor as `× 1.250`. An arrow's length keeps its sign, except that an amount which shows as zero
/// has none.
pub(super) fn readout_text(strings: &Strings, units: &DisplayUnits, amount: DragAmount) -> String {
    match amount {
        DragAmount::Along(length) | DragAmount::Moved(length) => {
            without_zero_sign(display_number(units, Unit::Millimetre, length))
        }
        DragAmount::Turned(angle) => without_zero_sign(display_number(units, Unit::Radian, angle)),
        DragAmount::Factor(factor) => {
            let number = display_number(units, Unit::Dimensionless, factor);
            strings.format(Text::View3dReadoutFactor, &[("factor", &number)])
        }
    }
}

/// `text` without its leading minus sign when the number in it shows only zeros, so a drag that
/// changed nothing reads `0.00 mm`, not `-0.00 mm`.
fn without_zero_sign(text: String) -> String {
    match text.strip_prefix('-') {
        Some(rest)
            if rest
                .chars()
                .take_while(|c| !c.is_whitespace())
                .all(|c| matches!(c, '0' | '.')) =>
        {
            rest.to_owned()
        }
        _ => text,
    }
}
