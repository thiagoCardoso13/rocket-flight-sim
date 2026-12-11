//! Flight in the vertical plane: point mass, thrust and drag along the velocity (a rocket that
//! weathercocks perfectly), launched at an angle from the vertical.
//!
//! It exists to answer one question: how much apogee can a tilted launch cost? The 1D model has
//! no way to say.

use crate::rocket::Rocket;
use crate::sim::{air, gravity, SimConfig};
use anyhow::{bail, Result};

#[derive(Debug, Clone, Copy)]
pub struct Config2d {
    pub base: SimConfig,
    /// Launch angle from the vertical, radians.
    pub launch_angle: f64,
    /// Below this speed the rocket is on the rail and thrusts along the launch axis, m/s.
    pub rail_speed: f64,
}

#[derive(Debug, Clone, Copy)]
struct State {
    x: f64,
    z: f64,
    vx: f64,
    vz: f64,
}

fn deriv(rocket: &Rocket, cfg: &Config2d, t: f64, s: State) -> [f64; 4] {
    let speed = s.vx.hypot(s.vz);
    let axis = (cfg.launch_angle.sin(), cfg.launch_angle.cos());
    let dir = if speed < cfg.rail_speed {
        axis
    } else {
        (s.vx / speed, s.vz / speed)
    };
    let a = air(&cfg.base, s.z);
    let mach = speed / a.speed_of_sound;
    let drag = 0.5 * a.density * speed * speed * rocket.drag.cd(mach) * rocket.area();
    let m = rocket.mass_at(t);
    let thrust = rocket.motor.thrust(t);
    let along = (thrust - drag) / m;
    let (ax, mut az) = (along * dir.0, along * dir.1 - gravity(&cfg.base, s.z));
    let (mut ax, mut vx, mut vz) = (ax, s.vx, s.vz);
    if s.z <= 0.0 && s.vz <= 0.0 && az < 0.0 {
        // held by the pad
        (ax, az, vx, vz) = (0.0, 0.0, 0.0, 0.0);
    }
    [vx, vz, ax, az]
}

fn advance(s: State, d: [f64; 4], h: f64) -> State {
    State {
        x: s.x + h * d[0],
        z: s.z + h * d[1],
        vx: s.vx + h * d[2],
        vz: s.vz + h * d[3],
    }
}

/// Apogee (m above the pad) of a flight launched at `cfg.launch_angle`.
pub fn apogee(rocket: &Rocket, cfg: &Config2d) -> Result<f64> {
    let dt = cfg.base.dt;
    if !(dt.is_finite() && dt > 0.0) {
        bail!("dt must be positive");
    }
    let (mut t, mut s) = (
        0.0,
        State {
            x: 0.0,
            z: 0.0,
            vx: 0.0,
            vz: 0.0,
        },
    );
    let burn = rocket.motor.burn_time();
    let mut left_pad = false;
    while t < cfg.base.max_time {
        let k1 = deriv(rocket, cfg, t, s);
        let k2 = deriv(rocket, cfg, t + 0.5 * dt, advance(s, k1, 0.5 * dt));
        let k3 = deriv(rocket, cfg, t + 0.5 * dt, advance(s, k2, 0.5 * dt));
        let k4 = deriv(rocket, cfg, t + dt, advance(s, k3, dt));
        let mut n = s;
        n.x += dt / 6.0 * (k1[0] + 2.0 * k2[0] + 2.0 * k3[0] + k4[0]);
        n.z += dt / 6.0 * (k1[1] + 2.0 * k2[1] + 2.0 * k3[1] + k4[1]);
        n.vx += dt / 6.0 * (k1[2] + 2.0 * k2[2] + 2.0 * k3[2] + k4[2]);
        n.vz += dt / 6.0 * (k1[3] + 2.0 * k2[3] + 2.0 * k3[3] + k4[3]);
        if n.z < 0.0 {
            n.z = 0.0;
            n.vz = n.vz.max(0.0);
        }
        if n.z > 0.0 {
            left_pad = true;
        }
        if left_pad && n.vz <= 0.0 {
            let tau = dt * s.vz / (s.vz - n.vz);
            let a = (n.vz - s.vz) / dt;
            return Ok(s.z + s.vz * tau + 0.5 * a * tau * tau);
        }
        if !left_pad && t > burn {
            return Ok(0.0);
        }
        t += dt;
        s = n;
    }
    bail!("apogee not reached within {} s", cfg.base.max_time)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motor::Motor;
    use crate::rocket::DragCurve;
    use crate::sim::simulate;

    fn rocket() -> Rocket {
        let m = Motor::new(vec![(0.0, 150.0), (2.0, 150.0)], 0.25).unwrap();
        Rocket::new("t", 1.2, 0.06, DragCurve::constant(0.6), m).unwrap()
    }

    fn cfg(angle_deg: f64) -> Config2d {
        Config2d {
            base: SimConfig::default(),
            launch_angle: angle_deg.to_radians(),
            rail_speed: 15.0,
        }
    }

    #[test]
    fn vertical_launch_equals_the_1d_simulator() {
        let r = rocket();
        let one = simulate(&r, &SimConfig::default()).unwrap().apogee;
        let two = apogee(&r, &cfg(0.0)).unwrap();
        assert!((one - two).abs() / one < 1e-4, "{one} vs {two}");
    }

    #[test]
    fn more_tilt_means_less_height() {
        let r = rocket();
        let a: Vec<f64> = [0.0, 5.0, 10.0, 20.0, 40.0]
            .iter()
            .map(|&d| apogee(&r, &cfg(d)).unwrap())
            .collect();
        assert!(a.windows(2).all(|w| w[1] < w[0]), "{a:?}");
    }

    #[test]
    fn in_a_vacuum_the_tilted_climb_keeps_cos_squared_of_the_burnout_energy() {
        // No air, thrust along a fixed axis (rail_speed huge keeps the axis): the vertical motion
        // is exactly the 1D motion with thrust scaled by cos(angle) and the same gravity.
        let angle = 25.0_f64.to_radians();
        let m = Motor::new(vec![(0.0, 100.0), (3.0, 100.0)], 0.4).unwrap();
        let r = Rocket::new("v", 1.0, 0.05, DragCurve::constant(0.0), m).unwrap();
        let base = SimConfig {
            gravity: crate::sim::Gravity::Constant,
            ..SimConfig::default()
        };
        let tilted = apogee(
            &r,
            &Config2d {
                base,
                launch_angle: angle,
                rail_speed: 1e9,
            },
        )
        .unwrap();
        let m2 = Motor::new(
            vec![(0.0, 100.0 * angle.cos()), (3.0, 100.0 * angle.cos())],
            0.4,
        )
        .unwrap();
        let r2 = Rocket::new("v", 1.0, 0.05, DragCurve::constant(0.0), m2).unwrap();
        let vertical = simulate(&r2, &base).unwrap().apogee;
        assert!(
            (tilted - vertical).abs() / vertical < 1e-3,
            "{tilted} vs {vertical}"
        );
    }
}
