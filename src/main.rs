use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use rocketsim::logs::{read_gps_csv, summarize};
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
    }
    Ok(())
}
