//! JSON description of a rocket, so flights can be run without writing Rust.

use crate::motor::Motor;
use crate::rocket::{DragCurve, Rocket};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum DragSpec {
    Constant(f64),
    /// [[mach, cd], ...]
    Table(Vec<(f64, f64)>),
}

#[derive(Debug, Deserialize)]
struct MotorSpec {
    /// [[time s, thrust N], ...]
    thrust_curve: Vec<(f64, f64)>,
    propellant_mass_kg: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RocketSpec {
    name: String,
    /// Mass with the motor installed but without propellant, kg.
    dry_mass_kg: f64,
    diameter_m: f64,
    cd: DragSpec,
    motor: MotorSpec,
    #[serde(default)]
    pub launch_elevation_m: f64,
}

impl RocketSpec {
    pub fn from_json(text: &str) -> Result<Self> {
        serde_json::from_str(text).context("invalid rocket JSON")
    }

    pub fn from_file(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {path:?}"))?;
        Self::from_json(&text)
    }

    pub fn build(&self) -> Result<Rocket> {
        let drag = match &self.cd {
            DragSpec::Constant(c) => DragCurve::constant(*c),
            DragSpec::Table(p) => DragCurve::from_points(p.clone())?,
        };
        let motor = Motor::new(
            self.motor.thrust_curve.clone(),
            self.motor.propellant_mass_kg,
        )?;
        Rocket::new(&self.name, self.dry_mass_kg, self.diameter_m, drag, motor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = r#"{"name":"t","dry_mass_kg":1.0,"diameter_m":0.05,"cd":0.5,
        "motor":{"thrust_curve":[[0,10],[1,10]],"propellant_mass_kg":0.1}}"#;

    #[test]
    fn parses_constant_and_table_cd() {
        let r = RocketSpec::from_json(OK).unwrap().build().unwrap();
        assert_eq!(r.drag.cd(2.0), 0.5);
        let t = OK.replace("\"cd\":0.5", "\"cd\":[[0,0.4],[1,0.8]]");
        let r = RocketSpec::from_json(&t).unwrap().build().unwrap();
        assert!((r.drag.cd(0.5) - 0.6).abs() < 1e-12);
    }

    #[test]
    fn rejects_unknown_fields_and_bad_values() {
        assert!(RocketSpec::from_json(&OK.replace("\"name\"", "\"nmae\"")).is_err());
        let bad = OK.replace("\"dry_mass_kg\":1.0", "\"dry_mass_kg\":-1.0");
        assert!(RocketSpec::from_json(&bad).unwrap().build().is_err());
    }
}
