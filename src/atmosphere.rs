//! International Standard Atmosphere, troposphere and lower stratosphere (0 to 20 km).

pub const G0: f64 = 9.806_65;
const R: f64 = 287.052_87;
const GAMMA: f64 = 1.4;
const T0: f64 = 288.15;
const P0: f64 = 101_325.0;
const LAPSE: f64 = -0.006_5;
const H_TROPOPAUSE: f64 = 11_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Air {
    pub temperature: f64,
    pub pressure: f64,
    pub density: f64,
    pub speed_of_sound: f64,
}

/// Air state at a geopotential altitude in metres above mean sea level.
pub fn isa(h: f64) -> Air {
    let h = h.clamp(-500.0, 20_000.0);
    let (temperature, pressure) = if h <= H_TROPOPAUSE {
        let t = T0 + LAPSE * h;
        (t, P0 * (t / T0).powf(-G0 / (LAPSE * R)))
    } else {
        let t11 = T0 + LAPSE * H_TROPOPAUSE;
        let p11 = P0 * (t11 / T0).powf(-G0 / (LAPSE * R));
        (t11, p11 * (-G0 * (h - H_TROPOPAUSE) / (R * t11)).exp())
    };
    Air {
        temperature,
        pressure,
        density: pressure / (R * temperature),
        speed_of_sound: (GAMMA * R * temperature).sqrt(),
    }
}

/// Inverse of [`isa`]: altitude in metres for a static pressure in pascals (pressure altitude).
pub fn pressure_altitude(pressure: f64) -> f64 {
    let p11 = isa(H_TROPOPAUSE).pressure;
    if pressure >= p11 {
        T0 / LAPSE * ((pressure / P0).powf(-LAPSE * R / G0) - 1.0)
    } else {
        let t11 = T0 + LAPSE * H_TROPOPAUSE;
        H_TROPOPAUSE - R * t11 / G0 * (pressure / p11).ln()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) -> bool {
        (a - b).abs() <= rel * b.abs()
    }

    #[test]
    fn sea_level_matches_standard() {
        let a = isa(0.0);
        assert!(close(a.density, 1.225, 1e-3));
        assert!(close(a.speed_of_sound, 340.29, 1e-3));
    }

    #[test]
    fn known_reference_points() {
        // ISA tables: 5 km 54 019 Pa, 11 km 22 632 Pa, 15 km 12 045 Pa.
        assert!(close(isa(5_000.0).pressure, 54_019.0, 2e-3));
        assert!(close(isa(11_000.0).pressure, 22_632.0, 2e-3));
        assert!(close(isa(15_000.0).pressure, 12_045.0, 3e-3));
        assert!(close(isa(11_000.0).temperature, 216.65, 1e-4));
    }

    #[test]
    fn pressure_altitude_inverts_isa() {
        for h in (-400..19_000).step_by(350) {
            let h = f64::from(h);
            assert!((pressure_altitude(isa(h).pressure) - h).abs() < 1e-6, "{h}");
        }
    }

    #[test]
    fn density_decreases_with_altitude() {
        let mut last = f64::MAX;
        for h in (0..20_000).step_by(500) {
            let d = isa(h as f64).density;
            assert!(d < last);
            last = d;
        }
    }
}
