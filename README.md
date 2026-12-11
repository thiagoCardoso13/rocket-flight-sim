# Rocket Flight Simulator

A rocket flight simulator in Rust (thrust, drag, atmosphere, gravity), validated against real
flight logs from open sources. The goal is a stated, measured error against real flights, not a
pretty trajectory.

**Status:** phase 1 done (1D simulator checked against closed-form solutions). Comparison with
real flights is next. See the [plan](docs/PLAN.md), the [model](docs/MODEL.md) and the
[data notes](docs/DATA.md).

```bash
cargo run -- simulate examples/synthetic-j-motor.json --csv flight.csv
cargo run -- summarize path/to/gps_log.csv
```

The example rocket and motor are made up; they only show the tool running.

## Data

Real flights come from the Harvey Mudd E178 course page and motor curves from ThrustCurve.org.
The course page states no licence, so no data is committed: files are downloaded at run time and
the source is cited.

## Licence

MIT. See [LICENSE](LICENSE).
