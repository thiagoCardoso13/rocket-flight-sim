//! Downloads the open flight data into `data/raw`. Nothing here is committed to the repository:
//! the source page states no licence, so files are fetched on demand and cited.

use crate::catalog::{self, Group};
use anyhow::{bail, Context, Result};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

const BASE: &str = "https://pages.hmc.edu/spjut/AdvRoc";

/// (path under BASE, local path under the data directory, large)
pub const FILES: &[(&str, &str, bool)] = &[
    ("SimModels/DDVulcanite.ork", "ork/DDVulcanite.ork", false),
    (
        "SimModels/LOC-Weasel-E178.ork",
        "ork/LOC-Weasel-E178.ork",
        false,
    ),
    (
        "SimModels/ClassAdventurer.ork",
        "ork/ClassAdventurer.ork",
        false,
    ),
    (
        "SimModels/StandardMiniDX3WAvionics.ork",
        "ork/StandardMiniDX3WAvionics.ork",
        false,
    ),
    (
        "SimModels/StandardVulcaniteWAvionics.ork",
        "ork/StandardVulcaniteWAvionics.ork",
        false,
    ),
    (
        "FlightData/DDVulcanite/2023-07-08_DDVulcanite_J270_14-37-34.csv",
        "flights/ddvulcanite_j270w_2023-07-08_gps.csv",
        false,
    ),
    (
        "FlightData/Weasel/20230211_1_weasel_G80T-12_Trimmed.TXT",
        "flights/weasel_g80t_2023-02-11_teensy.txt",
        true,
    ),
];

/// Fetches the logs of the catalog flights in `groups` that are not on disk yet.
pub fn run_catalog(data_dir: &Path, groups: &[Group]) -> Result<()> {
    let agent = ureq::AgentBuilder::new()
        .user_agent("rocketsim (open-source flight simulator)")
        .timeout(Duration::from_secs(300))
        .build();
    for f in catalog::load()?
        .flights
        .iter()
        .filter(|f| groups.contains(&f.group))
    {
        let dest = f.local_path(data_dir);
        if dest.exists() {
            println!("have     {}", f.id);
            continue;
        }
        let url = format!("{BASE}/FlightData/{}", f.remote);
        let resp = agent
            .get(&url)
            .call()
            .with_context(|| format!("GET {url}"))?;
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = dest.with_extension("part");
        let mut out = std::fs::File::create(&tmp)?;
        let n = std::io::copy(&mut resp.into_reader().take(300 << 20), &mut out)?;
        std::fs::rename(&tmp, &dest)?;
        println!("fetched  {} ({} MB)", f.id, n >> 20);
    }
    Ok(())
}

/// Fetches every file that is not already on disk. Large files only with `include_large`.
pub fn run(data_dir: &Path, include_large: bool) -> Result<()> {
    let agent = ureq::AgentBuilder::new()
        .user_agent("rocketsim (open-source flight simulator)")
        .timeout(Duration::from_secs(120))
        .build();
    for (remote, local, large) in FILES {
        let dest = data_dir.join(local);
        if dest.exists() {
            println!("have     {local}");
            continue;
        }
        if *large && !include_large {
            println!("skipped  {local} (large, use --all)");
            continue;
        }
        let url = format!("{BASE}/{remote}");
        let resp = agent
            .get(&url)
            .call()
            .with_context(|| format!("GET {url}"))?;
        let mut bytes = Vec::new();
        resp.into_reader().take(200 << 20).read_to_end(&mut bytes)?;
        if bytes.is_empty() {
            bail!("{url} returned no data");
        }
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&dest, &bytes)?;
        println!("fetched  {local} ({} KB)", bytes.len() / 1024);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_paths_are_unique_and_relative() {
        let mut seen = std::collections::HashSet::new();
        for (_, local, _) in FILES {
            assert!(!local.starts_with('/') && !local.contains(".."));
            assert!(seen.insert(*local), "duplicate {local}");
        }
    }
}
