//! 1D vertical flight: thrust, quadratic drag, gravity, variable mass, RK4.

use crate::atmosphere::{isa, Air, G0};
use crate::rocket::Rocket;
use anyhow::{bail, Result};

const EARTH_RADIUS: f64 = 6_371_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Atmosphere {
    /// International Standard Atmosphere at the current altitude.
    Isa,
    /// Fixed air, for analytic tests.
    Constant { density: f64, speed_of_sound: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gravity {
    /// g falls with the square of the distance to the Earth's centre.
    InverseSquare,
    /// g = 9.80665 m/s^2 everywhere, for analytic tests.
    Constant,
}

#[derive(Debug, Clone, Copy)]
pub struct SimConfig {
    /// Integration step, s.
    pub dt: f64,
    /// Launch site elevation above mean sea level, m.
    pub elevation: f64,
    pub atmosphere: Atmosphere,
    pub gravity: Gravity,
    /// Give up if apogee is not reached by then, s.
    pub max_time: f64,
    /// Trajectory sampling interval, s.
    pub record_interval: f64,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            dt: 0.001,
            elevation: 0.0,
            atmosphere: Atmosphere::Isa,
            gravity: Gravity::InverseSquare,
            max_time: 600.0,
            record_interval: 0.01,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub t: f64,
    /// Height above the launch point, m.
    pub altitude: f64,
    pub velocity: f64,
    /// Acceleration an on-board accelerometer would read (thrust minus drag over mass), m/s^2.
    pub proper_accel: f64,
}

#[derive(Debug, Clone)]
pub struct Flight {
    pub apogee: f64,
    pub time_to_apogee: f64,
    pub burnout_time: f64,
    pub burnout_altitude: f64,
    pub burnout_velocity: f64,
    pub max_velocity: f64,
    pub max_mach: f64,
    /// Largest proper acceleration, m/s^2.
    pub max_proper_accel: f64,
    pub trajectory: Vec<Point>,
}

struct Forces {
    accel: f64,
    proper: f64,
    mach: f64,
}

pub(crate) fn air(cfg: &SimConfig, h: f64) -> Air {
    match cfg.atmosphere {
        Atmosphere::Isa => isa(cfg.elevation + h),
        Atmosphere::Constant {
            density,
            speed_of_sound,
        } => Air {
            temperature: 288.15,
            pressure: 0.0,
            density,
            speed_of_sound,
        },
    }
}

pub(crate) fn gravity(cfg: &SimConfig, h: f64) -> f64 {
    match cfg.gravity {
        Gravity::Constant => G0,
        Gravity::InverseSquare => {
            let r = EARTH_RADIUS / (EARTH_RADIUS + cfg.elevation + h);
            G0 * r * r
        }
    }
}

fn forces(rocket: &Rocket, cfg: &SimConfig, t: f64, h: f64, v: f64) -> Forces {
    let a = air(cfg, h);
    let mach = v.abs() / a.speed_of_sound;
    let drag = 0.5 * a.density * v * v.abs() * rocket.drag.cd(mach) * rocket.area();
    let m = rocket.mass_at(t);
    let proper = (rocket.motor.thrust(t) - drag) / m;
    let mut accel = proper - gravity(cfg, h);
    // The pad holds the rocket until thrust beats its weight.
    if h <= 0.0 && v <= 0.0 && accel < 0.0 {
        accel = 0.0;
    }
    Forces {
        accel,
        proper,
        mach,
    }
}

/// One RK4 step of (h, v).
fn step(rocket: &Rocket, cfg: &SimConfig, t: f64, h: f64, v: f64) -> (f64, f64) {
    let dt = cfg.dt;
    let f = |t: f64, h: f64, v: f64| forces(rocket, cfg, t, h, v).accel;
    let (k1h, k1v) = (v, f(t, h, v));
    let (k2h, k2v) = (
        v + 0.5 * dt * k1v,
        f(t + 0.5 * dt, h + 0.5 * dt * k1h, v + 0.5 * dt * k1v),
    );
    let (k3h, k3v) = (
        v + 0.5 * dt * k2v,
        f(t + 0.5 * dt, h + 0.5 * dt * k2h, v + 0.5 * dt * k2v),
    );
    let (k4h, k4v) = (v + dt * k3v, f(t + dt, h + dt * k3h, v + dt * k3v));
    (
        h + dt / 6.0 * (k1h + 2.0 * k2h + 2.0 * k3h + k4h),
        v + dt / 6.0 * (k1v + 2.0 * k2v + 2.0 * k3v + k4v),
    )
}

/// Flies the rocket from the pad to apogee.
pub fn simulate(rocket: &Rocket, cfg: &SimConfig) -> Result<Flight> {
    if !(cfg.dt.is_finite()
        && cfg.dt > 0.0
        && cfg.record_interval.is_finite()
        && cfg.record_interval > 0.0)
    {
        bail!("dt and record interval must be positive");
    }
    let burn = rocket.motor.burn_time();
    let record_every = (cfg.record_interval / cfg.dt).round().max(1.0) as u64;

    let (mut t, mut h, mut v) = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut n: u64 = 0;
    let mut flight = Flight {
        apogee: 0.0,
        time_to_apogee: 0.0,
        burnout_time: burn,
        burnout_altitude: 0.0,
        burnout_velocity: 0.0,
        max_velocity: 0.0,
        max_mach: 0.0,
        max_proper_accel: 0.0,
        trajectory: Vec::new(),
    };
    let mut burnout_seen = false;
    let mut left_pad = false;

    while t < cfg.max_time {
        let fo = forces(rocket, cfg, t, h, v);
        if n.is_multiple_of(record_every) {
            flight.trajectory.push(Point {
                t,
                altitude: h,
                velocity: v,
                proper_accel: fo.proper,
            });
        }
        flight.max_proper_accel = flight.max_proper_accel.max(fo.proper);
        flight.max_mach = flight.max_mach.max(fo.mach);
        flight.max_velocity = flight.max_velocity.max(v);

        let (h_new, v_new) = step(rocket, cfg, t, h, v);
        let t_new = t + cfg.dt;
        n += 1;

        if !burnout_seen && t_new >= burn {
            burnout_seen = true;
            flight.burnout_altitude = h_new;
            flight.burnout_velocity = v_new;
        }
        if h_new > 0.0 {
            left_pad = true;
        }
        if left_pad && v_new <= 0.0 {
            // Apogee lies inside this step: solve with the mean deceleration over it.
            let tau = cfg.dt * v / (v - v_new);
            let a = (v_new - v) / cfg.dt;
            flight.apogee = h + v * tau + 0.5 * a * tau * tau;
            flight.time_to_apogee = t + tau;
            flight.trajectory.push(Point {
                t: flight.time_to_apogee,
                altitude: flight.apogee,
                velocity: 0.0,
                proper_accel: fo.proper,
            });
            return Ok(flight);
        }
        // A rocket that never gets off the pad is a valid (failed) flight.
        if !left_pad && t_new > burn {
            return Ok(flight);
        }
        t = t_new;
        h = h_new.max(0.0);
        v = if h_new < 0.0 { v_new.max(0.0) } else { v_new };
    }
    bail!("apogee not reached within {} s", cfg.max_time)
}
