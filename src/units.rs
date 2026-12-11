//! Unit conversions. Internally everything is SI; hobby altimeters log in feet.

pub const FT_TO_M: f64 = 0.3048;

pub fn ft_to_m(ft: f64) -> f64 {
    ft * FT_TO_M
}
