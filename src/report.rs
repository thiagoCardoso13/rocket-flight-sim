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
