# Data notes (phase 0, checked 2026-12-11)

## Harvey Mudd E178 flight data

Source: https://pages.hmc.edu/spjut/AdvRoc/FlightData.md.html. No licence is stated, so the repo
**does not contain copies**: files are downloaded at run time into `data/` (git-ignored) and cited.
Redistribution would need the author's permission.

Two files read in phase 0:

| Flight | File | Format | Finding |
|---|---|---|---|
| LOC Dual Deploy Vulcanite, J270W, 2023-07-08 | `FlightData/DDVulcanite/2023-07-08_DDVulcanite_J270_14-37-34.csv` (36 KB) | Featherweight GPS CSV, 10 Hz, altitude in feet MSL, vertical speed in ft/s | Rows are out of order (sorted by the reader). GPS apogee 6660 ft AGL (2030 m), at 21.0 s, max vertical speed 264 m/s. The page quotes 6438 ft AGL from a Quark altimeter, so GPS reads 3.4% high: **the barometric figure is the reference**. |
| LOC Weasel, G80T, 2023-02-11 | `FlightData/Weasel/20230211_1_weasel_G80T-12_Trimmed.TXT` (**53 MB**, not a few KB) | Teensy logger: tagged lines `ICM` (accelerometer, gyro, magnetometer, temperature), `LIS` (high-g accelerometer), `MS5` (barometer), `ADC`, `VOL` | 274k IMU lines, 242k high-g lines, 12k barometer lines. Rich signal, but needs a real parser and unit calibration. Phase 2. |

Rocket data per flight (mass without motor, diameter, centre of mass, temperature, wind) is in
tables on the page; OpenRocket models are at `SimModels/*.ork`.

## ThrustCurve.org

`POST https://www.thrustcurve.org/api/v1/search.json` answers with no key (checked with
`commonName: J270`). Used for motor thrust curves, total impulse and masses.

## Consequences for the plan

- The validation reference is the **barometric apogee** when the page gives one, otherwise the
  barometer in the Teensy log; GPS altitude is a fallback with a known high bias.
- The first usable flight is the DDVulcanite J270W (known rocket mass 1055 g without motor, 57.6 mm
  diameter, apogee 6438 ft AGL). Peak speed 264 m/s (about Mach 0.8) means Cd(Mach) matters.

## Phase 2: readers and what the real files gave (2026-12-11)

`rocketsim fetch` downloads the OpenRocket models and the DD Vulcanite GPS log into `data/`
(git-ignored); `--all` adds the 53 MB Weasel Teensy log. `rocketsim motor <maker> <designation>`
pulls a motor from ThrustCurve.org and caches it in `data/cache/thrustcurve/`.

| Reader | Input | Notes |
|---|---|---|
| `ork` | `.ork` (zip of XML) | Stage mass comes from the stage's mass override ("with avionics, no motor"); diameter is the largest body, nose or transition radius times two; motors are listed with maker, designation and delay. All five models read. The files hold no simulation results, so OpenRocket's own apogee is not available as a baseline; only the mass, geometry and motor list. |
| `teensy` | Teensy logger text | `MS5` barometer (50 Hz, Pa) and `ICM` vertical accelerometer (about 1.1 kHz, milli-g, saturates at 16 g). Liftoff = 50 consecutive samples above 2 g. Barometric altitude from the pad pressure before liftoff. |
| `gps` | Featherweight GPS CSV | Rows out of order; sorted and de-duplicated. |
| `thrustcurve` | ThrustCurve.org API v1 | Prefers manufacturer data, then certification, then user data. Licence is stored with each motor (`PD` for AeroTech HP-J270W; the G80T certification curve has none stated, so cached curves stay local like the flight logs). |

**Timing rule for every comparison:** time to apogee is counted from the moment the rocket climbs
through 5 m, in logs and simulations alike, because logs start before liftoff. The apogee time is
the middle of the stretch within 1 m of the highest point, since the top of a trajectory is flat
and the single highest sample moves with sensor noise (a synthetic test showed 0.12 s of drift).

### Reference values read from the logs

| Flight | Apogee AGL | Time to apogee (from 5 m) | Source |
|---|---|---|---|
| LOC Weasel, G80T, 2023-02-11 | 961 m (973 m before barometer glitches were filtered, see the protocol amendments) | 11.2 s | barometer in the Teensy log |
| LOC DD Vulcanite, J270W, 2023-07-08 | 1962 m (6438 ft, from the page) | 17.6 s (GPS) | the page's Quark altimeter; GPS says 2030 m, 3.4% high |

### Exploratory simulation, not a validation

Running both rockets with the ork mass, the motor's case mass added, and a constant Cd needs
Cd of about 0.75 to 0.8 (referenced to the body cross-section) to land near the measured apogee,
and then the time to apogee is close too. Two unrelated flights pointing to the same value
suggests the missing piece is mostly drag from fins, lug and rail buttons rather than something
wrong in the integrator. This was looked at before any calibration split exists, so it is a
hint for phase 3, not a result.
