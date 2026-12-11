use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use rocketsim::config::RocketSpec;
use rocketsim::logs::{read_gps_csv, summarize};
use rocketsim::sim::{simulate, SimConfig};
use rocketsim::{fetch, ork, teensy, thrustcurve};
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about = "Rocket flight simulator and flight-log tools")]
struct Cli {
    /// Where downloaded data and caches live (never committed).
    #[arg(long, global = true, default_value = "data")]
    data_dir: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Download the open flight data and OpenRocket models into the data directory.
    Fetch {
        /// Also download the large Teensy logs (tens of MB).
        #[arg(long)]
        all: bool,
    },
    /// Apogee and timing of a Featherweight GPS CSV log.
    Gps { file: PathBuf },
    /// Barometric apogee, liftoff and peak acceleration of a Teensy logger text file.
    Teensy { file: PathBuf },
    /// Mass, diameter and motors of an OpenRocket model.
    Ork { file: PathBuf },
    /// Look up a motor on ThrustCurve.org (cached): `motor AeroTech HP-J270W`.
    Motor {
        manufacturer: String,
        designation: String,
    },
    /// Simulate a vertical flight of a rocket described in JSON.
    Simulate {
        config: PathBuf,
        /// Integration step in seconds.
        #[arg(long, default_value_t = 0.001)]
        dt: f64,
        /// Write the trajectory (time, altitude, velocity, proper acceleration) as CSV.
        #[arg(long)]
        csv: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Fetch { all } => fetch::run(&cli.data_dir, all)?,
        Command::Gps { file } => {
            let samples = read_gps_csv(&file)?;
            let s = summarize(&samples).context("empty log")?;
            println!("samples:            {}", s.samples);
            println!("apogee (AGL):       {:.0} m", s.apogee_m);
            println!("max vertical speed: {:.0} m/s", s.max_vertical_speed_ms);
            if let Some(r) = s.reference {
                println!("time to apogee:     {:.1} s (from 5 m)", r.time_to_apogee_s);
            }
        }
        Command::Teensy { file } => {
            let log = teensy::read_file(&file)?;
            let s = log.summarize()?;
            println!(
                "samples:            {} baro, {} accel",
                log.baro.len(),
                log.accel.len()
            );
            println!("apogee (baro, AGL): {:.0} m", s.reference.apogee_m);
            println!(
                "time to apogee:     {:.1} s (from 5 m)",
                s.reference.time_to_apogee_s
            );
            println!(
                "peak acceleration:  {:.1} g{}",
                s.max_accel_g,
                if s.accel_saturated {
                    " (sensor saturated)"
                } else {
                    ""
                }
            );
        }
        Command::Ork { file } => {
            let r = ork::read_file(&file)?;
            println!("{}", r.name);
            println!("mass (no motor): {:.4} kg", r.mass_kg);
            println!("diameter:        {:.1} mm", r.diameter_m * 1000.0);
            for m in &r.motors {
                println!("motor:           {} {}", m.manufacturer, m.designation);
            }
        }
        Command::Motor {
            manufacturer,
            designation,
        } => {
            let m = thrustcurve::motor(
                &cli.data_dir.join("cache/thrustcurve"),
                &manufacturer,
                &designation,
            )?;
            println!(
                "{} {} ({}, licence {})",
                m.manufacturer, m.designation, m.source, m.license
            );
            println!(
                "total {:.0} g, propellant {:.0} g, case {:.0} g",
                m.total_mass_kg * 1000.0,
                m.propellant_mass_kg * 1000.0,
                m.case_mass_kg() * 1000.0
            );
            println!(
                "impulse {:.0} N s, burn {:.2} s, {} curve points",
                m.total_impulse_ns,
                m.burn_time_s,
                m.curve.len()
            );
        }
        Command::Simulate { config, dt, csv } => {
            let spec = RocketSpec::from_file(&config)?;
            let rocket = spec.build()?;
            let cfg = SimConfig {
                dt,
                elevation: spec.launch_elevation_m,
                ..SimConfig::default()
            };
            let f = simulate(&rocket, &cfg)?;
            println!("{}", rocket.name);
            println!("apogee (AGL):       {:.0} m", f.apogee);
            println!("time to apogee:     {:.1} s", f.time_to_apogee);
            println!(
                "burnout:            {:.1} s, {:.0} m, {:.0} m/s",
                f.burnout_time, f.burnout_altitude, f.burnout_velocity
            );
            println!(
                "max velocity:       {:.0} m/s (Mach {:.2})",
                f.max_velocity, f.max_mach
            );
            println!("max acceleration:   {:.1} g", f.max_proper_accel / 9.80665);
            if let Some(path) = csv {
                let mut w = csv::Writer::from_path(&path)?;
                w.write_record(["t_s", "altitude_m", "velocity_ms", "proper_accel_ms2"])?;
                for p in &f.trajectory {
                    w.write_record(
                        [p.t, p.altitude, p.velocity, p.proper_accel].map(|x| format!("{x:.4}")),
                    )?;
                }
                w.flush()?;
            }
        }
    }
    Ok(())
}
