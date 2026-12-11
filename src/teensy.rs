//! Reader for the Teensy flight-logger text format used by the Harvey Mudd rockets.
//!
//! Each line is `TAG, t, <microseconds>, key, value, key, value, ...`. Tags used here:
//! `MS5` barometer (`T` in degrees C, `P` in Pa, about 50 Hz) and `ICM` IMU (`xa`, `ya`, `za` in milli-g,
//! about 1.1 kHz, each axis saturating at 16 g). The other tags are ignored.

use crate::atmosphere::pressure_altitude;
use crate::reference::{self, Reference};
use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BaroSample {
    /// Seconds on the logger's clock.
    pub t: f64,
    pub pressure_pa: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AccelSample {
    pub t: f64,
    /// Magnitude of the acceleration vector in g, 1 g at rest on the pad.
    pub g: f64,
}

#[derive(Debug, Default, Clone)]
pub struct TeensyLog {
    pub baro: Vec<BaroSample>,
    pub accel: Vec<AccelSample>,
}

/// Accelerometer range limit: readings at or above this are clipped.
pub const ACCEL_SATURATION_G: f64 = 15.9;

fn field(parts: &[&str], key: &str) -> Option<f64> {
    let i = parts.iter().position(|p| *p == key)?;
    parts.get(i + 1)?.parse().ok()
}

pub fn read_file(path: &Path) -> Result<TeensyLog> {
    let f = std::fs::File::open(path).with_context(|| format!("opening {path:?}"))?;
    parse(BufReader::new(f))
}

pub fn parse(reader: impl BufRead) -> Result<TeensyLog> {
    let mut log = TeensyLog::default();
    for line in reader.lines() {
        let line = line?;
        let tag = line.get(..3).unwrap_or("");
        if tag != "MS5" && tag != "ICM" {
            continue;
        }
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        // Truncated lines (log cut mid-write) are skipped, not fatal.
        let Some(t_us) = field(&parts, "t") else {
            continue;
        };
        let t = t_us / 1e6;
        if tag == "MS5" {
            // Pressures under 20 kPa (above 11 km) are bus glitches, not flights.
            if let Some(p) = field(&parts, "P").filter(|p| *p > 20_000.0) {
                log.baro.push(BaroSample { t, pressure_pa: p });
            }
        } else if let (Some(x), Some(y), Some(z)) = (
            field(&parts, "xa"),
            field(&parts, "ya"),
            field(&parts, "za"),
        ) {
            // Magnitude, so the result does not depend on how the board was mounted.
            let g = (x * x + y * y + z * z).sqrt() / 1000.0;
            log.accel.push(AccelSample { t, g });
        }
    }
    if log.baro.len() < 10 || log.accel.len() < 100 {
        bail!(
            "not enough data ({} baro, {} accel samples)",
            log.baro.len(),
            log.accel.len()
        );
    }
    Ok(log)
}

impl TeensyLog {
    /// Time of liftoff: the start of the first run of `run` consecutive samples above `threshold` g.
    pub fn liftoff_time(&self, threshold: f64, run: usize) -> Option<f64> {
        let mut count = 0;
        for (i, s) in self.accel.iter().enumerate() {
            if s.g > threshold {
                count += 1;
                if count == run {
                    return Some(self.accel[i + 1 - run].t);
                }
            } else {
                count = 0;
            }
        }
        None
    }

    /// Static pressure on the pad, Pa: the median of the barometer readings before liftoff.
    pub fn pad_pressure(&self, liftoff: f64) -> Result<f64> {
        let mut pad: Vec<f64> = self
            .baro
            .iter()
            .filter(|b| b.t < liftoff - 0.5)
            .map(|b| b.pressure_pa)
            .collect();
        if pad.len() < 10 {
            bail!("fewer than 10 barometer samples before liftoff");
        }
        pad.sort_by(f64::total_cmp);
        Ok(pad[pad.len() / 2])
    }

    /// Barometric altitude above the pad, from the pressure measured before liftoff. A 5-sample
    /// median removes the one- and two-sample spikes these sensors produce.
    pub fn baro_altitude(&self, liftoff: f64) -> Result<Vec<(f64, f64)>> {
        let h_pad = pressure_altitude(self.pad_pressure(liftoff)?);
        let raw: Vec<f64> = self
            .baro
            .iter()
            .map(|b| pressure_altitude(b.pressure_pa) - h_pad)
            .collect();
        Ok(self
            .baro
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let lo = i.saturating_sub(2);
                let hi = (i + 3).min(raw.len());
                let mut w = raw[lo..hi].to_vec();
                w.sort_by(f64::total_cmp);
                (b.t, w[w.len() / 2])
            })
            .collect())
    }

    pub fn max_accel_g(&self) -> f64 {
        self.accel.iter().map(|a| a.g).fold(f64::MIN, f64::max)
    }

    pub fn summarize(&self) -> Result<TeensySummary> {
        let liftoff = self
            .liftoff_time(2.0, 50)
            .context("no liftoff found (50 samples above 2 g)")?;
        let series = self.baro_altitude(liftoff)?;
        let reference = reference::from_series(&series).context("barometer never shows a climb")?;
        Ok(TeensySummary {
            reference,
            pad_pressure_pa: self.pad_pressure(liftoff)?,
            liftoff_t: liftoff,
            max_accel_g: self.max_accel_g(),
            accel_saturated: self.max_accel_g() >= ACCEL_SATURATION_G,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TeensySummary {
    pub reference: Reference,
    pub pad_pressure_pa: f64,
    pub liftoff_t: f64,
    pub max_accel_g: f64,
    pub accel_saturated: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atmosphere::isa;

    /// A made-up flight: 20 s on the pad, 3 g for 1 s, then a 300 m climb over 8 s.
    fn synthetic() -> String {
        let mut s = String::from("LIS, t, 5, xh, 0, yh, 0, zh, 0\ngarbage line\n");
        let t0: u64 = 1_000_000_000;
        for k in 0..30_000u64 {
            let t = t0 + k * 1000; // 1 kHz, 30 s
            let sec = k as f64 / 1000.0;
            let g = if (20.0..21.0).contains(&sec) {
                3.0
            } else {
                1.0
            };
            s += &format!("ICM, t, {t}, xa, 0, ya, {}, za, 0, T, 20\n", g * 1000.0);
        }
        for k in 0..1500u64 {
            let t = t0 + k * 20_000; // 50 Hz
            let sec = k as f64 / 50.0;
            let h = if sec < 21.0 {
                0.0
            } else {
                (300.0 * (1.0 - ((sec - 29.0) / 8.0).powi(2))).max(0.0)
            };
            let p = isa(870.0 + h).pressure;
            s += &format!("MS5, t, {t}, T, 20, P, {}\n", p.round());
        }
        s += "MS5, t, 99\n"; // truncated, skipped
        s
    }

    #[test]
    fn parses_and_ignores_other_tags_and_truncated_lines() {
        let log = parse(synthetic().as_bytes()).unwrap();
        assert_eq!(log.accel.len(), 30_000);
        assert_eq!(log.baro.len(), 1500);
        assert!((log.accel[0].g - 1.0).abs() < 1e-12);
    }

    #[test]
    fn finds_liftoff_and_barometric_apogee() {
        let log = parse(synthetic().as_bytes()).unwrap();
        let s = log.summarize().unwrap();
        assert!((s.liftoff_t - 1020.0).abs() < 0.01, "{}", s.liftoff_t);
        assert!(
            (s.reference.apogee_m - 300.0).abs() < 1.5,
            "{}",
            s.reference.apogee_m
        );
        // 5 m is crossed at sec 29 - 8*sqrt(1-5/300) ~ 21.07, apogee at 29
        assert!(
            (s.reference.time_to_apogee_s - 7.93).abs() < 0.1,
            "{:?}",
            s.reference
        );
        assert!((s.max_accel_g - 3.0).abs() < 1e-9);
        assert!(!s.accel_saturated);
    }

    #[test]
    fn baro_glitches_do_not_create_a_false_climb() {
        let mut log = parse(synthetic().as_bytes()).unwrap();
        // two bad samples on the pad: a spike up (low pressure) and one down
        log.baro[100].pressure_pa = 90_000.0;
        log.baro[200].pressure_pa = 150_000.0;
        let s = log.summarize().unwrap();
        assert!(
            (s.reference.time_to_apogee_s - 7.93).abs() < 0.2,
            "{:?}",
            s.reference
        );
    }

    #[test]
    fn a_single_noise_spike_is_not_liftoff() {
        let mut log = parse(synthetic().as_bytes()).unwrap();
        log.accel[100].g = 9.0;
        assert!((log.liftoff_time(2.0, 50).unwrap() - 1020.0).abs() < 0.01);
    }

    #[test]
    fn rejects_files_with_no_data() {
        assert!(parse("hello\nworld\n".as_bytes()).is_err());
    }
}
