# Rocket Flight Simulator

A rocket flight simulator in Rust (thrust, drag, atmosphere, gravity), validated against real
flight logs from open sources. The goal is a stated, measured error against real flights, not a
pretty trajectory.

**Status:** phase 4 done (a 3D model with wind was evaluated and judged not worth building,
see [wind.md](docs/wind.md)). Phase 3: simulator compared with real flights, one drag scale fitted on 5 flights
and checked on 2 others (3.5% apogee error against 31% for a constant Cd of 0.5). See the
[validation](docs/validation.md). A final test on 6 untouched flights is still to run. See the [plan](docs/PLAN.md), the [model](docs/MODEL.md) and the
[data notes](docs/DATA.md).

```bash
cargo run -- simulate examples/synthetic-j-motor.json --csv flight.csv

cargo run -- fetch                              # models and a GPS log into data/
cargo run -- fetch --group calibration          # logs of one validation group
cargo run --release -- validate                 # fit, compare, write docs/validation_tables.md
cargo run --release -- wind-check               # could a tilted launch explain the errors?
cargo run -- ork data/ork/DDVulcanite.ork       # mass, diameter, motors
cargo run -- motor AeroTech HP-J270W            # thrust curve from ThrustCurve.org (cached)
cargo run -- gps data/flights/ddvulcanite_j270w_2023-07-08_gps.csv
cargo run --release -- teensy data/flights/weasel_g80t_2023-02-11_teensy.txt   # needs fetch --all
```

The example rocket and motor are made up; they only show the tool running.

## Data

Real flights come from the Harvey Mudd E178 course page and motor curves from ThrustCurve.org.
The course page states no licence, so no data is committed: files are downloaded at run time and
the source is cited.

## Licence

MIT. See [LICENSE](LICENSE).
