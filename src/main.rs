use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use rocketsim::config::RocketSpec;
use rocketsim::logs::{read_gps_csv, summarize};
use rocketsim::sim::{simulate, SimConfig};
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about = "Rocket flight simulator and flight-log tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print apogee, time to apogee and max vertical speed of a Featherweight GPS CSV log.
    Summarize { file: PathBuf },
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
    match Cli::parse().command {
        Command::Summarize { file } => {
            let samples = read_gps_csv(&file)?;
            let s = summarize(&samples).context("empty log")?;
            println!("samples:           {}", s.samples);
            println!("apogee (AGL):      {:.0} m", s.apogee_m);
            println!("time to apogee:    {:.1} s", s.time_to_apogee_s);
            println!("max vertical speed: {:.0} m/s", s.max_vertical_speed_ms);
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
