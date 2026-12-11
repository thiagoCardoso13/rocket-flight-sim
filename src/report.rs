//! Runs the validation protocol and renders the markdown report.

use crate::catalog::{self, Group};
use crate::compare::{self, apogee_stats, FlightInputs, Row, BASELINE_CD};
use crate::rocket::DragCurve;
use anyhow::{bail, Result};
use std::fmt::Write;
use std::path::Path;

pub struct Outcome {
    pub scale: f64,
    pub markdown: String,
}

fn group_name(g: Group) -> &'static str {
    match g {
        Group::Calibration => "Calibration flights (the fit sees these)",
        Group::Validation => "Validation flights (not fitted)",
        Group::Final => "Final test flights (not fitted, not looked at before)",
    }
}

fn table(out: &mut String, title: &str, base: &[Row], cal: &[Row], wind: &[Option<f64>]) {
    let _ = writeln!(out, "### {title}\n");
    let _ = writeln!(
        out,
        "| Flight | Motor | Wind mph | Measured apogee m | Baseline m (err %) | Calibrated m | Err m | Err % | Measured t s | Calibrated t s | Err t s |"
    );
    let _ = writeln!(out, "|---|---|---|---|---|---|---|---|---|---|---|");
    for ((b, c), w) in base.iter().zip(cal).zip(wind) {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {:.0} | {:.0} ({:+.1}) | {:.0} | {:+.0} | {:+.1} | {:.1} | {:.1} | {:+.1} |",
            c.id,
            c.motor,
            w.map_or("?".to_string(), |w| format!("{w:.0}")),
            c.measured.apogee_m,
            b.simulated.apogee_m,
            b.apogee_err_pct(),
            c.simulated.apogee_m,
            c.apogee_err_m(),
            c.apogee_err_pct(),
            c.measured.time_to_apogee_s,
            c.simulated.time_to_apogee_s,
            c.time_err_s(),
        );
    }
    let (bm, bb) = apogee_stats(base);
    let (cm, cb) = apogee_stats(cal);
    let t_abs = cal.iter().map(|r| r.time_err_s().abs()).sum::<f64>() / cal.len() as f64;
    let _ = writeln!(
        out,
        "\nApogee, mean absolute error: baseline **{bm:.1}%** (bias {bb:+.1}%), calibrated **{cm:.1}%** (bias {cb:+.1}%). Time to apogee, mean absolute error (calibrated): {t_abs:.1} s.\n"
    );
}

/// Fits the drag scale on the calibration flights and evaluates `groups` against it.
pub fn run(data_dir: &Path, groups: &[Group]) -> Result<Outcome> {
    let cat = catalog::load()?;
    let load = |g: Group| -> Result<Vec<FlightInputs>> {
        cat.flights
            .iter()
            .filter(|f| f.group == g)
            .map(|f| compare::load_inputs(f, data_dir))
            .collect()
    };
    let calibration = load(Group::Calibration)?;
    let scale = compare::calibrate(&calibration, 0.2, 1.5)?;

    let mut md = String::new();
    let _ = writeln!(
        md,
        "Drag scale fitted on {} calibration flights: **k = {scale:.3}** (Cd = k x template; at low speed Cd = {scale:.2}). Baseline: constant Cd = {BASELINE_CD}.\n",
        calibration.len()
    );
    for &g in groups {
        let inputs = if g == Group::Calibration {
            &calibration
        } else {
            &load(g)?
        };
        let mut base = Vec::new();
        let mut cal = Vec::new();
        for inp in inputs {
            base.push(compare::run(inp, DragCurve::constant(BASELINE_CD))?);
            cal.push(compare::run(inp, compare::drag_template(scale))?);
        }
        if cal.is_empty() {
            bail!("no flights in group {g:?}");
        }
        let wind: Vec<_> = inputs.iter().map(|i| i.spec.wind_mph).collect();
        table(&mut md, group_name(g), &base, &cal, &wind);
    }
    Ok(Outcome {
        scale,
        markdown: md,
    })
}

/// Post-hoc diagnostic, run after the final test: one drag scale fitted per rocket on all of its
/// flights, against the single global scale. Not a result, and not for selecting a model.
pub fn per_rocket(data_dir: &Path) -> Result<String> {
    let cat = catalog::load()?;
    let all: Vec<FlightInputs> = cat
        .flights
        .iter()
        .map(|f| compare::load_inputs(f, data_dir))
        .collect::<Result<_>>()?;
    let global = compare::calibrate(
        &all.iter()
            .filter(|i| i.spec.group == Group::Calibration)
            .map(|i| compare::load_inputs(&i.spec, data_dir))
            .collect::<Result<Vec<_>>>()?,
        0.2,
        1.5,
    )?;
    let mut rockets: Vec<&str> = all.iter().map(|i| i.spec.rocket.as_str()).collect();
    rockets.sort();
    rockets.dedup();
    let mut md = String::from(
        "| Rocket | Flights | Own k | Error with the global k (mean abs %) | Error with its own k (mean abs %) |\n|---|---|---|---|---|\n",
    );
    for r in rockets {
        let mine: Vec<FlightInputs> = all
            .iter()
            .filter(|i| i.spec.rocket == r)
            .map(|i| compare::load_inputs(&i.spec, data_dir))
            .collect::<Result<_>>()?;
        let k = compare::calibrate(&mine, 0.2, 1.5)?;
        let stat = |scale: f64| -> Result<f64> {
            let rows = mine
                .iter()
                .map(|i| compare::run(i, compare::drag_template(scale)))
                .collect::<Result<Vec<_>>>()?;
            Ok(apogee_stats(&rows).0)
        };
        let _ = writeln!(
            md,
            "| {r} | {} | {k:.3} | {:.1} | {:.1} |",
            mine.len(),
            stat(global)?,
            stat(k)?
        );
    }
    let _ = writeln!(md, "\nGlobal k (calibration flights only): {global:.3}.");
    Ok(md)
}

/// The simulated trajectory of one catalog flight with the globally calibrated drag, as CSV with
/// time counted from liftoff (the 5 m crossing is not used here: t = 0 is ignition).
pub fn trajectory_csv(data_dir: &Path, id: &str) -> Result<String> {
    let cat = catalog::load()?;
    let spec = cat
        .flights
        .iter()
        .find(|f| f.id == id)
        .ok_or_else(|| anyhow::anyhow!("unknown flight {id}"))?;
    let cal: Vec<FlightInputs> = cat
        .flights
        .iter()
        .filter(|f| f.group == Group::Calibration)
        .map(|f| compare::load_inputs(f, data_dir))
        .collect::<Result<_>>()?;
    let k = compare::calibrate(&cal, 0.2, 1.5)?;
    let inp = compare::load_inputs(spec, data_dir)?;
    let f = compare::fly(&inp, compare::drag_template(k))?;
    let mut out = String::from("t_s,altitude_m,velocity_ms\n");
    for p in &f.trajectory {
        let _ = writeln!(out, "{:.3},{:.2},{:.2}", p.t, p.altitude, p.velocity);
    }
    Ok(out)
}

/// Spearman rank correlation (ties share the mean rank).
pub fn spearman(a: &[f64], b: &[f64]) -> f64 {
    fn ranks(v: &[f64]) -> Vec<f64> {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|&i, &j| v[i].total_cmp(&v[j]));
        let mut r = vec![0.0; v.len()];
        let mut i = 0;
        while i < idx.len() {
            let mut j = i;
            while j + 1 < idx.len() && v[idx[j + 1]] == v[idx[i]] {
                j += 1;
            }
            let mean = 0.5 * (i + j) as f64 + 1.0;
            for &k in &idx[i..=j] {
                r[k] = mean;
            }
            i = j + 1;
        }
        r
    }
    let (ra, rb) = (ranks(a), ranks(b));
    let n = a.len() as f64;
    let (ma, mb) = (ra.iter().sum::<f64>() / n, rb.iter().sum::<f64>() / n);
    let cov: f64 = ra.iter().zip(&rb).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let va: f64 = ra.iter().map(|x| (x - ma).powi(2)).sum();
    let vb: f64 = rb.iter().map(|y| (y - mb).powi(2)).sum();
    cov / (va * vb).sqrt()
}

const ANGLES_DEG: [f64; 5] = [5.0, 10.0, 15.0, 20.0, 30.0];

/// Could a tilted flight explain the apogee errors? Uses calibration and validation flights only.
pub fn wind_check(data_dir: &Path) -> Result<String> {
    let cat = catalog::load()?;
    let inputs: Vec<FlightInputs> = cat
        .flights
        .iter()
        .filter(|f| f.group != Group::Final)
        .map(|f| compare::load_inputs(f, data_dir))
        .collect::<Result<_>>()?;
    let cal: Vec<FlightInputs> = cat
        .flights
        .iter()
        .filter(|f| f.group == Group::Calibration)
        .map(|f| compare::load_inputs(f, data_dir))
        .collect::<Result<_>>()?;
    let k = compare::calibrate(&cal, 0.2, 1.5)?;

    let mut md = String::new();
    let _ = writeln!(md, "Drag scale k = {k:.3} (fitted on the calibration flights). Apogee loss from launching at an angle from the vertical, 2D model with thrust along the velocity, rail speed 15 m/s.\n");
    let _ = write!(md, "| Flight | Wind mph | Model error % |");
    for a in ANGLES_DEG {
        let _ = write!(md, " loss at {a:.0} deg % |");
    }
    let _ = writeln!(md, " Angle that removes the error |");
    let _ = writeln!(md, "|---|---|---|{}---|", "---|".repeat(ANGLES_DEG.len()));
    let (mut errs, mut winds) = (Vec::new(), Vec::new());
    for inp in &inputs {
        let drag = || compare::drag_template(k);
        let a0 = compare::apogee_at_angle(inp, drag(), 0.0)?;
        let err = 100.0 * (a0 - inp.measured.apogee_m) / inp.measured.apogee_m;
        let mut cells = String::new();
        for a in ANGLES_DEG {
            let ai = compare::apogee_at_angle(inp, drag(), a.to_radians())?;
            let _ = write!(cells, " {:.1} |", 100.0 * (a0 - ai) / a0);
        }
        let needed = if a0 <= inp.measured.apogee_m {
            "none: simulation already low".to_string()
        } else {
            let (mut lo, mut hi) = (0.0_f64, 70.0_f64.to_radians());
            if compare::apogee_at_angle(inp, drag(), hi)? > inp.measured.apogee_m {
                "more than 70 deg".to_string()
            } else {
                for _ in 0..40 {
                    let mid = 0.5 * (lo + hi);
                    if compare::apogee_at_angle(inp, drag(), mid)? > inp.measured.apogee_m {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                format!("{:.0} deg", (0.5 * (lo + hi)).to_degrees())
            }
        };
        let wind = inp.spec.wind_mph;
        let _ = writeln!(
            md,
            "| {} | {} | {err:+.1} |{cells} {needed} |",
            inp.spec.id,
            wind.map_or("?".into(), |w| format!("{w:.0}"))
        );
        if let Some(w) = wind {
            errs.push(err);
            winds.push(w);
        }
    }
    let _ = writeln!(
        md,
        "\nSpearman correlation between wind and model error over {} flights with a recorded wind: **{:+.2}**.",
        errs.len(),
        spearman(&winds, &errs)
    );
    Ok(md)
}

#[cfg(test)]
mod tests {
    use super::spearman;

    #[test]
    fn spearman_handles_order_and_ties() {
        assert!((spearman(&[1.0, 2.0, 3.0], &[10.0, 20.0, 30.0]) - 1.0).abs() < 1e-12);
        assert!((spearman(&[1.0, 2.0, 3.0], &[3.0, 2.0, 1.0]) + 1.0).abs() < 1e-12);
        let r = spearman(&[1.0, 1.0, 2.0, 3.0], &[1.0, 2.0, 3.0, 4.0]);
        assert!(r > 0.9 && r < 1.0);
    }
}
