# Model (phase 1): 1D vertical flight

State `(h, v)`: height above the pad and vertical speed. Integrated with fixed-step RK4 (default
1 ms) from ignition to apogee.

```
m(t)   = dry_mass + propellant * (1 - I(t) / I_total)      propellant burns with impulse
a(t)   = (T(t) - D) / m(t) - g(h)                           D = 1/2 rho(h) v|v| Cd(Mach) A
rho(h) = ISA at launch_elevation + h
g(h)   = g0 (R / (R + elevation + h))^2
```

- **Thrust:** piecewise-linear curve, zero from burnout on (as manufacturer data are published).
- **Drag:** Cd as a table over Mach (linear, clamped), reference area from the body diameter.
- **Pad:** the rocket does not sink; it leaves when thrust beats weight. If it never does the
  flight is returned with zero apogee instead of an error.
- **Outputs:** apogee, time to apogee, burnout state, max speed and Mach, and the largest *proper
  acceleration* `(T - D) / m`, which is what an on-board accelerometer reads. The trajectory is
  sampled every 10 ms.
- **Dry mass** means everything but propellant, so it includes the motor case.

## What the tests check (`tests/analytic.rs`, `src/*`)

| Test | Against |
|---|---|
| Burnout speed, height, apogee and time with no air, constant thrust | Tsiolkovsky with gravity, closed form, within 0.1% |
| Coast height and time with constant air density and quadratic drag | `m/(2k) ln(1 + k v^2 / (m g))` and the matching arctan time, within 0.2% |
| Halving the step | apogee changes by less than 0.01% |
| Thrust below weight | stays on the pad |
| Drag, elevation | apogee falls with drag, rises with launch elevation |

Not modelled yet: wind, tilt, weathercocking, rail friction, parachutes, mass of the motor
casing changing, Mach-dependent base drag effects beyond the Cd table.

## First contact with a real flight (not a validation)

LOC DD Vulcanite with Aerotech HP-J270W (ThrustCurve.org curve, public-domain licence,
703 N s, 381 g propellant, 261 g case), 1316 g dry, 57.6 mm, launched from 870 m. The altimeter
apogee was 6438 ft AGL = 1962 m. With a constant Cd the model needs Cd of about 0.8 to match
that, and the speed it reaches (about Mach 1.0 to 1.1) is above the 264 m/s the GPS log reports.
Something is off in the inputs (mass of avionics and recovery, effective drag, or the GPS
speed). This is why phase 3 calibrates on some flights and tests on others.

Also learned: a GPS log's time axis starts when logging starts, not at liftoff, so
"time to apogee" can only be compared after detecting liftoff in the log.
