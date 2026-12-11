//! Readers for real flight logs.
//!
//! First format: Featherweight GPS ground-station CSV (`UNIXTIME,ALT,VERTV,...`), altitude in
//! feet above mean sea level and vertical speed in ft/s. Rows can arrive out of order, so they
//! are sorted by time and de-duplicated.

use crate::reference::{self, Reference};
use crate::units::ft_to_m;
use anyhow::{bail, Context, Result};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// Seconds since the first sample.
    pub t: f64,
    /// Altitude above the launch point, metres.
    pub altitude: f64,
    /// Vertical speed, m/s.
    pub vertical_speed: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlightSummary {
    pub samples: usize,
    pub apogee_m: f64,
    pub time_to_apogee_s: f64,
    pub max_vertical_speed_ms: f64,
    pub reference: Option<Reference>,
}

/// Reads a Featherweight GPS CSV. Altitude is made relative to the median of the first 20 samples
/// (the rocket on the pad).
pub fn read_gps_csv(path: &Path) -> Result<Vec<Sample>> {
    let mut rdr = csv::Reader::from_path(path).with_context(|| format!("opening {path:?}"))?;
    let headers = rdr.headers()?.clone();
    let col = |name: &str| {
        headers
            .iter()
            .position(|h| h == name)
            .with_context(|| format!("missing column {name}"))
    };
    let (ct, ca, cv) = (col("UNIXTIME")?, col("ALT")?, col("VERTV")?);

    let mut rows: Vec<(f64, f64, f64)> = Vec::new();
    for rec in rdr.records() {
        let rec = rec?;
        let parse = |i: usize| rec.get(i).and_then(|s| s.trim().parse::<f64>().ok());
        if let (Some(t), Some(a), Some(v)) = (parse(ct), parse(ca), parse(cv)) {
            rows.push((t, a, v));
        }
    }
    samples_from_rows(rows)
}

fn samples_from_rows(mut rows: Vec<(f64, f64, f64)>) -> Result<Vec<Sample>> {
    if rows.len() < 20 {
        bail!("only {} usable rows", rows.len());
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.dedup_by(|a, b| a.0 == b.0);
    let t0 = rows[0].0;
    let mut pad: Vec<f64> = rows.iter().take(20).map(|r| r.1).collect();
    pad.sort_by(f64::total_cmp);
    let ground = pad[pad.len() / 2];
    Ok(rows
        .into_iter()
        .map(|(t, a, v)| Sample {
            t: t - t0,
            altitude: ft_to_m(a - ground),
            vertical_speed: ft_to_m(v),
        })
        .collect())
}

pub fn summarize(samples: &[Sample]) -> Option<FlightSummary> {
    let top = samples
        .iter()
        .max_by(|a, b| a.altitude.total_cmp(&b.altitude))?;
    let vmax = samples
        .iter()
        .map(|s| s.vertical_speed)
        .fold(f64::MIN, f64::max);
    Some(FlightSummary {
        samples: samples.len(),
        apogee_m: top.altitude,
        time_to_apogee_s: top.t,
        max_vertical_speed_ms: vmax,
        reference: reference::from_series(
            &samples
                .iter()
                .map(|s| (s.t, s.altitude))
                .collect::<Vec<_>>(),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_dedups_and_zeroes_ground() {
        let mut rows: Vec<(f64, f64, f64)> = (0..30)
            .map(|i| (100.0 + f64::from(i) * 0.1, 1000.0, 0.0))
            .collect();
        rows.push((103.5, 1100.0, 50.0));
        rows.push((103.0, 1050.0, 40.0));
        rows.push((103.0, 1050.0, 40.0)); // duplicate
        rows.reverse();
        let s = samples_from_rows(rows).unwrap();
        assert!(s.windows(2).all(|w| w[0].t < w[1].t));
        assert_eq!(s.len(), 32);
        assert_eq!(s[0].altitude, 0.0);
        let sum = summarize(&s).unwrap();
        assert!((sum.apogee_m - ft_to_m(100.0)).abs() < 1e-9);
        assert!((sum.max_vertical_speed_ms - ft_to_m(50.0)).abs() < 1e-9);
    }

    #[test]
    fn rejects_tiny_logs() {
        assert!(samples_from_rows(vec![(0.0, 0.0, 0.0)]).is_err());
    }
}
