//! Rocket body: mass, reference area and drag coefficient.

use crate::motor::Motor;
use anyhow::{bail, Result};

/// Drag coefficient as a function of Mach number: linear interpolation, clamped at the ends.
#[derive(Debug, Clone, PartialEq)]
pub struct DragCurve(Vec<(f64, f64)>);

impl DragCurve {
    pub fn constant(cd: f64) -> Self {
        Self(vec![(0.0, cd)])
    }

    pub fn from_points(points: Vec<(f64, f64)>) -> Result<Self> {
        if points.is_empty() {
            bail!("drag curve needs at least one point");
        }
        if points
            .iter()
            .any(|&(m, c)| !m.is_finite() || !c.is_finite() || m < 0.0 || c < 0.0)
        {
            bail!("drag curve has invalid values");
        }
        if points.windows(2).any(|w| w[1].0 <= w[0].0) {
            bail!("drag curve Mach numbers must be strictly increasing");
        }
        Ok(Self(points))
    }

    pub fn cd(&self, mach: f64) -> f64 {
        let p = &self.0;
        if mach <= p[0].0 {
            return p[0].1;
        }
        if mach >= p[p.len() - 1].0 {
            return p[p.len() - 1].1;
        }
        let i = p.partition_point(|q| q.0 <= mach) - 1;
        let (m0, c0) = p[i];
        let (m1, c1) = p[i + 1];
        c0 + (c1 - c0) * (mach - m0) / (m1 - m0)
    }
}

#[derive(Debug, Clone)]
pub struct Rocket {
    pub name: String,
    /// Mass with the motor installed but without propellant (airframe, avionics, motor case), kg.
    pub dry_mass: f64,
    /// Reference diameter, m.
    pub diameter: f64,
    pub drag: DragCurve,
    pub motor: Motor,
}

impl Rocket {
    pub fn new(
        name: impl Into<String>,
        dry_mass: f64,
        diameter: f64,
        drag: DragCurve,
        motor: Motor,
    ) -> Result<Self> {
        if !(dry_mass.is_finite() && dry_mass > 0.0 && diameter.is_finite() && diameter > 0.0) {
            bail!("dry mass and diameter must be positive");
        }
        Ok(Self {
            name: name.into(),
            dry_mass,
            diameter,
            drag,
            motor,
        })
    }

    pub fn area(&self) -> f64 {
        std::f64::consts::PI * self.diameter * self.diameter / 4.0
    }

    pub fn mass_at(&self, t: f64) -> f64 {
        self.dry_mass + self.motor.propellant_remaining(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_curve_interpolates_and_clamps() {
        let c = DragCurve::from_points(vec![(0.0, 0.4), (1.0, 0.8), (2.0, 0.6)]).unwrap();
        assert_eq!(c.cd(0.0), 0.4);
        assert!((c.cd(0.5) - 0.6).abs() < 1e-12);
        assert!((c.cd(1.5) - 0.7).abs() < 1e-12);
        assert_eq!(c.cd(5.0), 0.6);
        assert_eq!(DragCurve::constant(0.5).cd(3.0), 0.5);
    }

    #[test]
    fn drag_curve_rejects_bad_input() {
        assert!(DragCurve::from_points(vec![]).is_err());
        assert!(DragCurve::from_points(vec![(1.0, 0.5), (0.5, 0.5)]).is_err());
        assert!(DragCurve::from_points(vec![(0.0, -0.1)]).is_err());
    }

    #[test]
    fn rocket_rejects_non_positive_mass() {
        let m = Motor::new(vec![(0.0, 1.0), (1.0, 1.0)], 0.1).unwrap();
        assert!(Rocket::new("x", 0.0, 0.05, DragCurve::constant(0.5), m).is_err());
    }
}
