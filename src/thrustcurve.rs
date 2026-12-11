//! ThrustCurve.org client (API v1, no key): motor masses and thrust curves, cached on disk.

use crate::motor::Motor;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

const API: &str = "https://www.thrustcurve.org/api/v1";

/// A motor as ThrustCurve.org describes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotorData {
    pub manufacturer: String,
    pub designation: String,
    pub simfile_id: String,
    /// `mfr` (manufacturer), `cert` (certification body) or `user`.
    pub source: String,
    pub license: String,
    pub total_mass_kg: f64,
    pub propellant_mass_kg: f64,
    pub total_impulse_ns: f64,
    pub burn_time_s: f64,
    /// (time s, thrust N)
    pub curve: Vec<(f64, f64)>,
}

impl MotorData {
    /// Mass of everything that stays on the rocket after burnout (case, nozzle, closures), kg.
    pub fn case_mass_kg(&self) -> f64 {
        self.total_mass_kg - self.propellant_mass_kg
    }

    pub fn to_motor(&self) -> Result<Motor> {
        Motor::new(self.curve.clone(), self.propellant_mass_kg)
    }
}

#[derive(Deserialize)]
struct SearchResponse {
    results: Vec<SearchMotor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchMotor {
    motor_id: String,
    designation: String,
    #[serde(default)]
    manufacturer_abbrev: String,
    total_weight_g: Option<f64>,
    prop_weight_g: Option<f64>,
    tot_impulse_ns: Option<f64>,
    burn_time_s: Option<f64>,
}

#[derive(Deserialize)]
struct DownloadResponse {
    results: Vec<Simfile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Simfile {
    simfile_id: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    license: String,
    #[serde(default)]
    samples: Vec<Sample>,
}

#[derive(Deserialize)]
struct Sample {
    time: f64,
    thrust: f64,
}

fn source_rank(s: &str) -> u8 {
    match s {
        "mfr" => 0,
        "cert" => 1,
        _ => 2,
    }
}

/// Picks the search hit whose designation is `designation` (ignoring case).
fn pick_motor<'a>(hits: &'a [SearchMotor], designation: &str) -> Option<&'a SearchMotor> {
    hits.iter()
        .find(|m| m.designation.eq_ignore_ascii_case(designation))
}

/// Picks the best simulation file: manufacturer data first, then certification, then users'.
fn pick_simfile(files: Vec<Simfile>) -> Option<Simfile> {
    files
        .into_iter()
        .filter(|f| f.samples.len() >= 2)
        .min_by_key(|f| source_rank(&f.source))
}

fn build(hit: &SearchMotor, manufacturer: &str, file: Simfile) -> Result<MotorData> {
    let total_g = hit
        .total_weight_g
        .context("no total weight in the listing")?;
    let prop_g = hit
        .prop_weight_g
        .context("no propellant weight in the listing")?;
    if prop_g <= 0.0 || total_g < prop_g {
        bail!("inconsistent masses: total {total_g} g, propellant {prop_g} g");
    }
    Ok(MotorData {
        manufacturer: if hit.manufacturer_abbrev.is_empty() {
            manufacturer.to_string()
        } else {
            hit.manufacturer_abbrev.clone()
        },
        designation: hit.designation.clone(),
        simfile_id: file.simfile_id,
        source: file.source,
        license: file.license,
        total_mass_kg: total_g / 1000.0,
        propellant_mass_kg: prop_g / 1000.0,
        total_impulse_ns: hit.tot_impulse_ns.unwrap_or(0.0),
        burn_time_s: hit.burn_time_s.unwrap_or(0.0),
        curve: file.samples.iter().map(|s| (s.time, s.thrust)).collect(),
    })
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .user_agent("rocketsim (open-source flight simulator)")
        .timeout(Duration::from_secs(30))
        .build()
}

/// POSTs JSON, waiting and retrying when the server says it is rate limiting (HTTP 429).
fn post_json<T: serde::de::DeserializeOwned>(
    agent: &ureq::Agent,
    url: &str,
    body: serde_json::Value,
) -> Result<T> {
    let mut wait = 5;
    for attempt in 0..5 {
        match agent.post(url).send_json(body.clone()) {
            Ok(resp) => return Ok(resp.into_json()?),
            Err(ureq::Error::Status(429, resp)) if attempt < 4 => {
                let hinted = resp
                    .header("Retry-After")
                    .and_then(|v| v.parse::<u64>().ok());
                std::thread::sleep(Duration::from_secs(hinted.unwrap_or(wait).min(60)));
                wait *= 2;
            }
            Err(e) => return Err(e).with_context(|| format!("POST {url}")),
        }
    }
    bail!("ThrustCurve kept answering 429")
}

fn cache_path(dir: &Path, manufacturer: &str, designation: &str) -> PathBuf {
    let clean = |s: &str| {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>()
    };
    dir.join(format!(
        "{}__{}.json",
        clean(manufacturer),
        clean(designation)
    ))
}

/// Returns the motor, from the cache directory when present, otherwise from ThrustCurve.org.
pub fn motor(cache_dir: &Path, manufacturer: &str, designation: &str) -> Result<MotorData> {
    let path = cache_path(cache_dir, manufacturer, designation);
    if let Ok(text) = std::fs::read_to_string(&path) {
        return serde_json::from_str(&text).with_context(|| format!("corrupt cache {path:?}"));
    }
    let agent = agent();
    let search: SearchResponse = post_json(
        &agent,
        &format!("{API}/search.json"),
        serde_json::json!({"manufacturer": manufacturer, "designation": designation, "maxResults": 20}),
    )?;
    let hit = pick_motor(&search.results, designation)
        .with_context(|| format!("{manufacturer} {designation} not found on ThrustCurve.org"))?;
    let dl: DownloadResponse = post_json(
        &agent,
        &format!("{API}/download.json"),
        serde_json::json!({"motorIds": [hit.motor_id], "format": "RASP", "data": "samples"}),
    )?;
    let file = pick_simfile(dl.results).context("no thrust curve available for this motor")?;
    let data = build(hit, manufacturer, file)?;
    std::fs::create_dir_all(cache_dir)?;
    std::fs::write(&path, serde_json::to_string_pretty(&data)?)?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH: &str = r#"{"criteria":[],"matches":2,"results":[
      {"motorId":"m1","designation":"J270","manufacturerAbbrev":"Ellis","totalWeightG":900,"propWeightG":500,"totImpulseNs":1000,"burnTimeS":3.0},
      {"motorId":"m2","designation":"HP-J270W","manufacturerAbbrev":"AeroTech","totalWeightG":642,"propWeightG":381,"totImpulseNs":703,"burnTimeS":2.6}]}"#;

    const DOWNLOAD: &str = r#"{"results":[
      {"motorId":"m2","simfileId":"user1","source":"user","license":"CC","samples":[{"time":0.1,"thrust":10},{"time":1,"thrust":0}]},
      {"motorId":"m2","simfileId":"mfr1","source":"mfr","license":"PD","samples":[{"time":0.007,"thrust":367.5},{"time":0.5,"thrust":300},{"time":2.563,"thrust":0}]}]}"#;

    #[test]
    fn builds_motor_data_from_api_json() {
        let s: SearchResponse = serde_json::from_str(SEARCH).unwrap();
        let hit = pick_motor(&s.results, "hp-j270w").unwrap();
        let d: DownloadResponse = serde_json::from_str(DOWNLOAD).unwrap();
        let file = pick_simfile(d.results).unwrap();
        assert_eq!(
            file.simfile_id, "mfr1",
            "manufacturer data wins over user data"
        );
        let m = build(hit, "AeroTech", file).unwrap();
        assert_eq!(m.manufacturer, "AeroTech");
        assert!((m.case_mass_kg() - 0.261).abs() < 1e-12);
        let motor = m.to_motor().unwrap();
        assert!((motor.burn_time() - 2.563).abs() < 1e-12);
        assert!((motor.propellant_mass - 0.381).abs() < 1e-12);
    }

    #[test]
    fn missing_designation_is_none() {
        let s: SearchResponse = serde_json::from_str(SEARCH).unwrap();
        assert!(pick_motor(&s.results, "J999").is_none());
    }

    #[test]
    fn inconsistent_masses_are_rejected() {
        let s: SearchResponse = serde_json::from_str(SEARCH).unwrap();
        let mut hit = pick_motor(&s.results, "J270").unwrap().motor_id.clone();
        hit.clear();
        let bad = SearchMotor {
            motor_id: "x".into(),
            designation: "X".into(),
            manufacturer_abbrev: String::new(),
            total_weight_g: Some(100.0),
            prop_weight_g: Some(200.0),
            tot_impulse_ns: None,
            burn_time_s: None,
        };
        let d: DownloadResponse = serde_json::from_str(DOWNLOAD).unwrap();
        let f = pick_simfile(d.results).unwrap();
        assert!(build(&bad, "X", f).is_err());
    }

    #[test]
    fn cache_file_names_are_filesystem_safe() {
        let p = cache_path(Path::new("c"), "Aero Tech/x", "HP-J270W");
        assert_eq!(p, Path::new("c/Aero_Tech_x__HP-J270W.json"));
    }
}
