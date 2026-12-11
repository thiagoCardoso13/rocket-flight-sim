# Validation protocol

Written and committed **before** any simulated flight was compared with a real one. Changing it
afterwards is allowed only if the change and the reason are appended at the bottom.

## Question

How far off is the 1D simulator on apogee and time to apogee, for rockets it has not been tuned
on, using the page's measured masses and ThrustCurve.org motors?

## Flights and groups

The list is `flights/catalog.json`. Groups are assigned by **rocket**, because drag belongs to the
airframe: splitting one rocket's flights across groups would let a fitted value leak.

| Group | Flights | Use |
|---|---|---|
| calibration | Mini DX3 (G77R, G79W, H128W) and Precision Vulcanite (G78G/L, H128W): 5 flights, 2 rockets | fit the single drag-scale parameter |
| validation | Weasel G80T 2023-02-11, DD Vulcanite J270W 2023-07-08 | report in phase 3; both had been run informally with a constant Cd in phase 2, which is disclosed |
| final | Adventurer J825R, J570W, J530 x2 (2022), DD Vulcanite I140W (2023-02), Weasel H128W (2023-07): 6 flights | not compared until phase 5; the code refuses unless told otherwise; run once |

Exclusions, fixed from the page's own notes before looking at any data: flights described as
weathercocking or shredding, wind of 15 mph or more, logs in formats not yet supported. They are
listed in the catalog with the reason.

## Model under test

1D simulator (`docs/MODEL.md`), ISA atmosphere from the pad pressure altitude, ThrustCurve motor
(manufacturer curve preferred), dry mass = page mass without motor + motor case mass, diameter
from the page. Drag: `Cd(Mach) = k * template(Mach)`, with a fixed template (1.0 up to Mach 0.7,
rising linearly to 1.4 at Mach 1.1, falling linearly to 1.0 at Mach 2) and one fitted scalar `k`.
The template shape is not fitted: there is no data here to fit a shape.

## Baseline

Constant `Cd = 0.5`, a common hobby-rocket rule of thumb, chosen now. The calibrated model has to
beat it on the validation flights to be worth anything.

## Fit

`k` minimises the sum of squared relative apogee errors over the calibration flights (golden-section
search on `k`). Time to apogee is not in the objective, so it is an independent check.

## Metrics, per flight

- Apogee error in metres and as a percentage of the measured apogee (signed: positive means the
  simulation flew too high).
- Time-to-apogee error in seconds (both counted from the 5 m crossing, see `docs/DATA.md`).
- Aggregates: mean absolute percentage error and the signed mean (bias), by group.

## Reference

Apogee from the barometer in the Teensy log (pressure altitude above the pad pressure measured
before liftoff). For the one GPS-only flight, the altimeter value quoted on the page.

## Known limits, stated up front

No wind, tilt or weathercocking; temperature is ISA; masses are the page's; the user-contributed
motor curves (G77R, G79W) are less reliable than manufacturer ones. Baro apogee is itself good to
a few metres.

## Amendments

Each entry says what changed, when, and whether any comparison had been seen.

- **2026-12-11, before the first comparison.** Reading the calibration logs showed barometer
  glitches (pressures near zero, and one-sample spikes that created a false early climb: a
  38 s "time to apogee" on a 13 s flight). The reference now drops pressures under 20 kPa and
  applies a 5-sample median to the barometric altitude. Reference apogees fell by 1% to 2% where
  a spike had been the maximum (for example Weasel 973 m to 961 m). Only the measured side
  changed; no simulation had been compared yet.
- **2026-12-11, same time.** Liftoff is detected on the magnitude of the three accelerometer axes
  instead of one axis, so the board orientation does not matter. Peak acceleration is therefore
  not reported as a result (the magnitude is dominated by saturated spikes).
