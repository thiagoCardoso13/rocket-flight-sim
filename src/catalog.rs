//! The list of flights used for validation (`flights/catalog.json`, metadata only).

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

const CATALOG: &str = include_str!("../flights/catalog.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Calibration,
    Validation,
    Final,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Teensy,
    Gps,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FlightSpec {
    pub id: String,
    pub rocket: String,
    pub date: String,
    pub group: Group,
    pub kind: Kind,
    /// Path under the source site's `FlightData/` folder.
    pub remote: String,
    /// (manufacturer, designation) as ThrustCurve.org knows the motor.
    pub motor: (String, String),
    /// Rocket mass without the motor, with avionics, kg.
    pub dry_mass_kg: f64,
    pub diameter_m: f64,
    pub wind_mph: Option<f64>,
    /// Apogee from another instrument, quoted on the source page, m AGL.
    pub reference_apogee_m: Option<f64>,
    /// Pad elevation for flights whose log has no barometer, m.
    pub elevation_m: Option<f64>,
}

impl FlightSpec {
    pub fn local_path(&self, data_dir: &Path) -> PathBuf {
        let ext = match self.kind {
            Kind::Teensy => "txt",
            Kind::Gps => "csv",
        };
        data_dir.join("flights").join(format!("{}.{ext}", self.id))
    }
}

#[derive(Debug, Deserialize)]
pub struct Excluded {
    pub flight: String,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct Catalog {
    pub flights: Vec<FlightSpec>,
    pub excluded: Vec<Excluded>,
}

pub fn load() -> Result<Catalog> {
    serde_json::from_str(CATALOG).context("flights/catalog.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_parses_and_ids_are_unique() {
        let c = load().unwrap();
        let mut ids: Vec<_> = c.flights.iter().map(|f| &f.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), c.flights.len());
        assert!(!c.excluded.is_empty());
    }

    #[test]
    fn calibration_rockets_never_appear_outside_calibration() {
        let c = load().unwrap();
        for a in c.flights.iter().filter(|f| f.group == Group::Calibration) {
            assert!(c
                .flights
                .iter()
                .filter(|f| f.rocket == a.rocket)
                .all(|f| f.group == Group::Calibration));
        }
    }

    #[test]
    fn masses_and_diameters_are_plausible() {
        for f in load().unwrap().flights {
            assert!((0.1..5.0).contains(&f.dry_mass_kg), "{}", f.id);
            assert!((0.03..0.1).contains(&f.diameter_m), "{}", f.id);
        }
    }
}
