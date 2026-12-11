# Rocket Flight Simulator

A rocket flight simulator in Rust (thrust, drag, atmosphere, gravity), validated against real
flight logs from open sources. The goal is a stated, measured error against real flights, not a
pretty trajectory.

**Status:** complete. [Report](https://thiagocardoso13.github.io/rocket-flight-sim/). A simulator that reproduces real flights to about 10% on rockets it
has not seen (11.1% mean apogee error on six untouched flights, against 19.1% for a constant Cd of
0.5), and to about 2% to 5% once the drag of the specific rocket is fitted. See the
[final test](docs/final.md), the [validation](docs/validation.md), why 3D was skipped
([wind](docs/wind.md)), the [model](docs/MODEL.md), the [plan](docs/PLAN.md) and the
[data notes](docs/DATA.md).

```bash
cargo run -- simulate examples/synthetic-j-motor.json --csv flight.csv

cargo run -- fetch                              # models and a GPS log into data/
cargo run -- fetch --group calibration          # logs of one validation group
cargo run --release -- validate                 # fit, compare, write docs/validation_tables.md
cargo run --release -- wind-check               # could a tilted launch explain the errors?
cargo run --release -- final-test               # the six final flights; runs once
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
