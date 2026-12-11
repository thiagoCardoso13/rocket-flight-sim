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
