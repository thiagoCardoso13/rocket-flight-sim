# Final test

Six flights nobody had compared with the simulator, run once with the drag scale fitted in phase 3
(`k = 0.724`, nothing retuned). Generated, unedited output: [final_test.md](final_test.md). The
command refuses to overwrite that file. The tooling was committed (`0aad916`) before the run.
All six logs were readable; no flight was dropped.

## Result

| | Baseline (constant Cd 0.5) | Calibrated |
|---|---|---|
| Six final flights | 19.1% mean absolute apogee error, always too high | **11.1%**, bias -4.9% |

| Rocket | Flights | Calibrated apogee error | Time to apogee |
|---|---|---|---|
| DD Vulcanite (I140W) | 1 | +1.4% | -2.0 s |
| Weasel (H128W) | 1 | +17.3% | +1.5 s |
| Adventurer (J825R, J570W, J530 x2) | 4 | -12.2%, -9.2%, -15.5%, -11.0% | -2.7 to -4.3 s |

The calibrated model beat the constant-Cd baseline on average (11.1% against 19.1%), but not
everywhere: on the Adventurer the baseline's errors (+8.8% to +15.1%) are as large as the
calibrated ones (-9.2% to -15.5%), only with the opposite sign.

## What this says

**On a rocket it has not seen, expect roughly 10% on apogee, not 3.5%.** The 3.5% of phase 3 came
from two validation flights, one of them partly seen before. The final test is the honest number.

**The error is by rocket, not by flight.** All four Adventurer flights, with three different motors,
miss the same way (the simulation flies 9% to 15% low). A single drag scale fitted on two small
rockets does not carry over to a heavier, different airframe.

## Post-hoc diagnostic (not a result)

After seeing the final test, one drag scale was fitted per rocket on all of its flights
(`rocketsim per-rocket`). This was looked at afterwards and is not used to select anything.

| Rocket | Flights | Own k | Error with the global k | Error with its own k |
|---|---|---|---|---|
| DD Vulcanite | 2 | 0.736 | 0.9% | 0.6% |
| Precision Vulcanite | 2 | 0.850 | 6.7% | 5.2% |
| Weasel | 2 | 0.890 | 11.9% | 4.3% |
| Adventurer | 4 | 0.570 | 12.0% | 2.1% |
| Mini DX3 | 3 | 0.675 | 4.3% | 3.1% |

Fitted per rocket, the Adventurer's four flights agree to 2.1% across three motors. So the
simulator reproduces the effect of changing the motor on one airframe, which exercises thrust,
mass loss and Mach dependence, and what differs between airframes is the drag scale, from 0.57 to
0.89. That is a physically reasonable spread (length, fins, finish, launch hardware) and means the
drag of a new rocket has to be estimated or measured; it cannot be borrowed from other rockets.

## Limits

Six flights on three rockets. The Weasel H128W log is the one the page says needs pruning, and
the same rocket on a G80T was +6.6% in validation, so its +17% mixes a rocket-level offset with
something specific to that flight. No wind was recorded for the Adventurer flights. Drag and mass
remain confounded (see [validation.md](validation.md)).
