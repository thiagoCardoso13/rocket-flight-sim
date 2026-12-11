# Rocket Flight Simulator

A rocket flight simulator in Rust (thrust, drag, atmosphere, gravity), validated against real
flight logs from open sources. The goal is a stated, measured error against real flights, not a
pretty trajectory.

**Status:** phase 2 done (data ingest: ThrustCurve client, OpenRocket and flight-log readers).
The comparison with real flights is next. See the [plan](docs/PLAN.md), the [model](docs/MODEL.md) and the
[data notes](docs/DATA.md).

```bash
cargo run -- simulate examples/synthetic-j-motor.json --csv flight.csv

cargo run -- fetch                              # models and a GPS log into data/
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
