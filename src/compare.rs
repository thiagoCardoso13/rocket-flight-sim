//! Simulated versus real flights: inputs, the drag model under test, calibration and errors.

use crate::atmosphere::pressure_altitude;
use crate::catalog::{FlightSpec, Kind};
use crate::logs;
use crate::reference::{self, Reference};
use crate::rocket::{DragCurve, Rocket};
use crate::sim::{simulate, Flight, SimConfig};
use crate::sim2d::{self, Config2d};
use crate::teensy;
use crate::thrustcurve::{self, MotorData};
use anyhow::{bail, Context, Result};
use std::path::Path;

/// Baseline: a constant drag coefficient, a common hobby-rocket rule of thumb.
pub const BASELINE_CD: f64 = 0.5;

/// Shape of Cd against Mach, scaled by the fitted factor. Fixed, not fitted.
pub fn drag_template(scale: f64) -> DragCurve {
    let pts = [(0.0, 1.0), (0.7, 1.0), (1.1, 1.4), (2.0, 1.0)];
    DragCurve::from_points(pts.iter().map(|&(m, c)| (m, c * scale)).collect())
        .expect("template is valid")
}

/// Everything needed to simulate one flight and to judge the result.
pub struct FlightInputs {
    pub spec: FlightSpec,
    pub measured: Reference,
    /// Pad elevation, m (pressure altitude of the pad pressure, or the catalog value).
    pub elevation_m: f64,
    pub motor: MotorData,
}

pub fn load_inputs(spec: &FlightSpec, data_dir: &Path) -> Result<FlightInputs> {
    let path = spec.local_path(data_dir);
    if !path.exists() {
        bail!(
            "{} is missing: run `rocketsim fetch --group ...`",
            path.display()
        );
    }
    let (mut measured, elevation_m) = match spec.kind {
        Kind::Teensy => {
            let s = teensy::read_file(&path)?.summarize()?;
            (s.reference, pressure_altitude(s.pad_pressure_pa))
        }
        Kind::Gps => {
            let samples = logs::read_gps_csv(&path)?;
            let r = logs::summarize(&samples)
                .and_then(|s| s.reference)
                .context("GPS log never climbs")?;
            let h = spec
                .elevation_m
                .context("GPS flights need `elevation_m` in the catalog")?;
            (r, h)
        }
    };
    if let Some(a) = spec.reference_apogee_m {
        measured.apogee_m = a;
    }
    let motor = thrustcurve::motor(
        &data_dir.join("cache/thrustcurve"),
        &spec.motor.0,
        &spec.motor.1,
    )?;
    Ok(FlightInputs {
        spec: spec.clone(),
        measured,
        elevation_m,
        motor,
    })
}

fn build_rocket(inp: &FlightInputs, drag: DragCurve) -> Result<Rocket> {
    Rocket::new(
        inp.spec.id.clone(),
        inp.spec.dry_mass_kg + inp.motor.case_mass_kg(),
        inp.spec.diameter_m,
        drag,
        inp.motor.to_motor()?,
    )
}

/// Apogee of the flight launched at `launch_angle` radians from the vertical (2D model).
pub fn apogee_at_angle(inp: &FlightInputs, drag: DragCurve, launch_angle: f64) -> Result<f64> {
    let cfg = Config2d {
        base: SimConfig {
            elevation: inp.elevation_m,
            ..SimConfig::default()
        },
        launch_angle,
        rail_speed: 15.0,
    };
    sim2d::apogee(&build_rocket(inp, drag)?, &cfg)
}

/// Flies the flight with the given drag and returns the whole simulated flight.
pub fn fly(inp: &FlightInputs, drag: DragCurve) -> Result<Flight> {
    let rocket = build_rocket(inp, drag)?;
    let cfg = SimConfig {
        elevation: inp.elevation_m,
        ..SimConfig::default()
    };
    simulate(&rocket, &cfg)
}

/// Flies the flight with the given drag and returns its apogee and timing.
pub fn simulate_flight(inp: &FlightInputs, drag: DragCurve) -> Result<Reference> {
    let f = fly(inp, drag)?;
    let series: Vec<(f64, f64)> = f.trajectory.iter().map(|p| (p.t, p.altitude)).collect();
    let r = reference::from_series(&series).context("simulated rocket never climbed 5 m")?;
    Ok(Reference {
        apogee_m: f.apogee,
        time_to_apogee_s: r.time_to_apogee_s,
    })
}

#[derive(Debug, Clone)]
pub struct Row {
    pub id: String,
    pub rocket: String,
    pub motor: String,
    pub measured: Reference,
    pub simulated: Reference,
}

impl Row {
    pub fn apogee_err_m(&self) -> f64 {
        self.simulated.apogee_m - self.measured.apogee_m
    }

    pub fn apogee_err_pct(&self) -> f64 {
        100.0 * self.apogee_err_m() / self.measured.apogee_m
    }

    pub fn time_err_s(&self) -> f64 {
        self.simulated.time_to_apogee_s - self.measured.time_to_apogee_s
    }
}

pub fn run(inp: &FlightInputs, drag: DragCurve) -> Result<Row> {
    Ok(Row {
        id: inp.spec.id.clone(),
        rocket: inp.spec.rocket.clone(),
        motor: inp.motor.designation.clone(),
        measured: inp.measured,
        simulated: simulate_flight(inp, drag)?,
    })
}

/// Sum of squared relative apogee errors for a drag scale.
fn objective(inputs: &[FlightInputs], scale: f64) -> Result<f64> {
    let mut total = 0.0;
    for inp in inputs {
        let sim = simulate_flight(inp, drag_template(scale))?;
        let e = (sim.apogee_m - inp.measured.apogee_m) / inp.measured.apogee_m;
        total += e * e;
    }
    Ok(total)
}

/// Fits the drag scale on `inputs` by golden-section search over `[lo, hi]`.
pub fn calibrate(inputs: &[FlightInputs], lo: f64, hi: f64) -> Result<f64> {
    if inputs.is_empty() {
        bail!("no calibration flights");
    }
    let phi = (5.0_f64.sqrt() - 1.0) / 2.0;
    let (mut a, mut b) = (lo, hi);
    let mut c = b - phi * (b - a);
    let mut d = a + phi * (b - a);
    let (mut fc, mut fd) = (objective(inputs, c)?, objective(inputs, d)?);
    while b - a > 1e-4 {
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - phi * (b - a);
            fc = objective(inputs, c)?;
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + phi * (b - a);
            fd = objective(inputs, d)?;
        }
    }
    Ok(0.5 * (a + b))
}

/// Mean absolute percentage error and signed mean (bias) of the apogee, percent.
pub fn apogee_stats(rows: &[Row]) -> (f64, f64) {
    let n = rows.len() as f64;
    let mape = rows.iter().map(|r| r.apogee_err_pct().abs()).sum::<f64>() / n;
    let bias = rows.iter().map(Row::apogee_err_pct).sum::<f64>() / n;
    (mape, bias)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Group;

    fn synthetic(apogee_scale: f64) -> FlightInputs {
        // A made-up flight, built so that a known drag scale reproduces its "measured" apogee.
        let motor = MotorData {
            manufacturer: "T".into(),
            designation: "T100".into(),
            simfile_id: "x".into(),
            source: "mfr".into(),
            license: "".into(),
            total_mass_kg: 0.3,
            propellant_mass_kg: 0.1,
            total_impulse_ns: 200.0,
            burn_time_s: 2.0,
            curve: vec![(0.0, 100.0), (2.0, 100.0)],
        };
        let spec = FlightSpec {
            id: "s".into(),
            rocket: "S".into(),
            date: "2020-01-01".into(),
            group: Group::Calibration,
            kind: Kind::Teensy,
            remote: String::new(),
            motor: ("T".into(), "T100".into()),
            dry_mass_kg: 0.8,
            diameter_m: 0.05,
            wind_mph: None,
            reference_apogee_m: None,
            elevation_m: None,
        };
        let mut inp = FlightInputs {
            spec,
            measured: Reference {
                apogee_m: 0.0,
                time_to_apogee_s: 0.0,
            },
            elevation_m: 500.0,
            motor,
        };
        inp.measured = simulate_flight(&inp, drag_template(apogee_scale)).unwrap();
        inp
    }

    #[test]
    fn calibration_recovers_a_known_drag_scale() {
        let flights = [synthetic(0.62), synthetic(0.62)];
        let k = calibrate(&flights, 0.2, 1.5).unwrap();
        assert!((k - 0.62).abs() < 2e-3, "{k}");
    }

    #[test]
    fn row_errors_are_signed() {
        let r = Row {
            id: "x".into(),
            rocket: "r".into(),
            motor: "m".into(),
            measured: Reference {
                apogee_m: 1000.0,
                time_to_apogee_s: 10.0,
            },
            simulated: Reference {
                apogee_m: 1100.0,
                time_to_apogee_s: 9.0,
            },
        };
        assert_eq!(r.apogee_err_m(), 100.0);
        assert!((r.apogee_err_pct() - 10.0).abs() < 1e-12);
        assert_eq!(r.time_err_s(), -1.0);
        let (mape, bias) = apogee_stats(&[
            r.clone(),
            Row {
                simulated: Reference {
                    apogee_m: 900.0,
                    ..r.simulated
                },
                ..r
            },
        ]);
        assert!((mape - 10.0).abs() < 1e-12 && bias.abs() < 1e-12);
    }

    #[test]
    fn more_drag_means_lower_apogee() {
        let inp = synthetic(0.5);
        let lo = simulate_flight(&inp, drag_template(0.4)).unwrap();
        let hi = simulate_flight(&inp, drag_template(0.9)).unwrap();
        assert!(hi.apogee_m < lo.apogee_m);
    }
}
