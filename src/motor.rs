//! Solid motor: thrust curve and propellant burn.

use anyhow::{bail, Result};

#[derive(Debug, Clone)]
pub struct Motor {
    /// (time s, thrust N), strictly increasing in time, starting at t >= 0.
    curve: Vec<(f64, f64)>,
    /// Propellant mass, kg. Burns in proportion to the impulse delivered.
    pub propellant_mass: f64,
    /// Cumulative impulse at each curve point, N s.
    cumulative: Vec<f64>,
}

impl Motor {
    pub fn new(mut curve: Vec<(f64, f64)>, propellant_mass: f64) -> Result<Self> {
        if curve.len() < 2 {
            bail!("thrust curve needs at least 2 points");
        }
        if propellant_mass < 0.0 {
            bail!("propellant mass must not be negative");
        }
        if curve
            .iter()
            .any(|&(t, f)| !t.is_finite() || !f.is_finite() || f < 0.0)
        {
            bail!("thrust curve has non-finite or negative values");
        }
        if curve[0].0 > 0.0 {
            curve.insert(0, (0.0, 0.0));
        }
        if curve.windows(2).any(|w| w[1].0 <= w[0].0) {
            bail!("thrust curve times must be strictly increasing");
        }
        let mut cumulative = vec![0.0];
        for w in curve.windows(2) {
            let last = cumulative[cumulative.len() - 1];
            cumulative.push(last + 0.5 * (w[0].1 + w[1].1) * (w[1].0 - w[0].0));
        }
        if cumulative[cumulative.len() - 1] <= 0.0 {
            bail!("thrust curve has no impulse");
        }
        Ok(Self {
            curve,
            propellant_mass,
            cumulative,
        })
    }

    pub fn burn_time(&self) -> f64 {
        self.curve[self.curve.len() - 1].0
    }

    pub fn total_impulse(&self) -> f64 {
        self.cumulative[self.cumulative.len() - 1]
    }

    fn segment(&self, t: f64) -> usize {
        self.curve.partition_point(|p| p.0 <= t) - 1
    }

    /// Thrust in newtons. Zero before ignition and from burnout on.
    pub fn thrust(&self, t: f64) -> f64 {
        if t < 0.0 || t >= self.burn_time() {
            return 0.0;
        }
        let i = self.segment(t);
        let (t0, f0) = self.curve[i];
        let (t1, f1) = self.curve[i + 1];
        f0 + (f1 - f0) * (t - t0) / (t1 - t0)
    }

    /// Impulse delivered up to time t, N s.
    pub fn impulse_until(&self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        if t >= self.burn_time() {
            return self.total_impulse();
        }
        let i = self.segment(t);
        let (t0, f0) = self.curve[i];
        let f = self.thrust(t);
        self.cumulative[i] + 0.5 * (f0 + f) * (t - t0)
    }

    /// Propellant still in the motor at time t, kg.
    pub fn propellant_remaining(&self, t: f64) -> f64 {
        self.propellant_mass * (1.0 - self.impulse_until(t) / self.total_impulse())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle() -> Motor {
        Motor::new(vec![(0.0, 0.0), (1.0, 100.0), (2.0, 0.0)], 0.1).unwrap()
    }

    #[test]
    fn impulse_and_burn_time() {
        let m = triangle();
        assert_eq!(m.burn_time(), 2.0);
        assert!((m.total_impulse() - 100.0).abs() < 1e-12);
        assert!((m.impulse_until(1.0) - 50.0).abs() < 1e-12);
        assert!((m.impulse_until(0.5) - 12.5).abs() < 1e-12);
    }

    #[test]
    fn thrust_interpolates_and_stops() {
        let m = triangle();
        assert_eq!(m.thrust(0.5), 50.0);
        assert_eq!(m.thrust(1.5), 50.0);
        assert_eq!(m.thrust(2.0), 0.0);
        assert_eq!(m.thrust(9.0), 0.0);
        assert_eq!(m.thrust(-1.0), 0.0);
    }

    #[test]
    fn propellant_burns_with_impulse() {
        let m = triangle();
        assert!((m.propellant_remaining(0.0) - 0.1).abs() < 1e-12);
        assert!((m.propellant_remaining(1.0) - 0.05).abs() < 1e-12);
        assert!(m.propellant_remaining(5.0).abs() < 1e-12);
    }

    #[test]
    fn curve_starting_after_zero_gets_a_zero_point() {
        let m = Motor::new(vec![(0.1, 10.0), (1.0, 10.0)], 0.05).unwrap();
        assert_eq!(m.thrust(0.0), 0.0);
        assert!(m.total_impulse() > 9.0);
    }

    #[test]
    fn rejects_bad_curves() {
        assert!(Motor::new(vec![(0.0, 1.0)], 0.1).is_err());
        assert!(Motor::new(vec![(1.0, 1.0), (0.5, 1.0)], 0.1).is_err());
        assert!(Motor::new(vec![(0.0, 0.0), (1.0, 0.0)], 0.1).is_err());
        assert!(Motor::new(vec![(0.0, -1.0), (1.0, 1.0)], 0.1).is_err());
    }
}
