# Rocket Flight Simulator: Plan

A rocket flight simulator in Rust (thrust, drag, atmosphere, gravity), validated against real flight logs from open sources. The point is not a pretty trajectory: it is a stated, measured error against real flights, with the model's limits shown.

**Constraint:** everything free, no service that asks for a card.

## Goal

Given a rocket description (mass, diameter, drag, motor) and launch conditions, simulate the flight and report apogee, max velocity, max acceleration and time to apogee. Compare with real altimeter/GPS logs of the same rocket and motor, and report the error per flight.

Skills it demonstrates: systems Rust, numerical integration, aerospace physics (ISA atmosphere, drag, thrust curves), validation against real data, honest error reporting. Aligned with the PLD Space target.

## Real data (checked 2026-12-11)

| Source | What it gives | Status |
|---|---|---|
| Harvey Mudd E178 flight data page (pages.hmc.edu/spjut/AdvRoc) | Real flights of 6+ rockets: Teensy logger / Raven / GPS files, rocket mass, diameter, centre of mass, motor, temperature, wind, and OpenRocket `.ork` models | No licence stated on the page: **do not commit copies**, download at run time, cite the source, ask the author if we want to redistribute |
| ThrustCurve.org API v1 (`/api/v1/search.json`, `download.json`) | Motor thrust curves, total impulse, propellant and case mass | Public API, no key. Respond 200 when checked |
| Open Rocket `.ork` files | Geometry and mass for each rocket | Same page, same caveat |

Candidate flights (known rocket, known motor, known mass): LOC Weasel G80T, LOC Dual Deploy Vulcanite J270W (apogee 6438 ft AGL from a Quark altimeter), Madcow Adventurer J510W/J530/J825R/J570, Mini DX3 F67 (8 flights, same motor), Vulcanite G78/H128/J270.

### What this cannot do

Hobby rockets, not orbital launchers. Mass and drag are estimates; weathercocking and wind are not in the data for most flights. Phase 0 must check that logs contain enough signal (altitude or acceleration over time).

## Model

1. **1D vertical** (phase 1): thrust, gravity, quadratic drag with Cd(Mach), ISA atmosphere, mass loss, RK4.
2. **3D, 3 degrees of freedom** (phase 4): wind, launch rail angle, weathercocking approximated. Only if phase 3 shows the 1D error is dominated by what 3D would fix.
3. Parachute deployment events (apogee, fixed altitude) for the descent comparison.

## Phases

| # | Phase | Done when |
|---|---|---|
| 0 | Feasibility: install Rust, download 2 flights + motors, read the file formats, check signal. Repo, CI (fmt, clippy, test), licence | Log parsers read real files; decision on which flights are usable |
| 1 | Core 1D simulator: atmosphere (ISA), motor curves, drag, RK4, CLI. Tests against analytic cases (vacuum, constant thrust) | Tests pass; one rocket flies end to end |
| 2 | Data ingest: ThrustCurve client with cache, log readers, `.ork` reader for mass and geometry | Every candidate flight loads reproducibly |
| 3 | Comparator: simulated vs real apogee, max speed, time to apogee; calibrate Cd on a subset, test on the rest; error table | docs/validation.md with per-flight errors, split fixed before looking at results |
| 4 | 3D (3 DoF) with wind, if warranted | Error change measured, kept only if it helps |
| 5 | Final test: untouched flights, run once | docs/final_test.md |
| 6 | Report on Pages, demo GIF, portfolio card, Obsidian note, LinkedIn entry | Same closing routine as earlier projects |

## Validation rules

- The set of flights used to calibrate drag is chosen before looking at the error, and the held-out flights are run once at the end.
- Baseline to beat: constant-Cd model with the manufacturer's numbers and no calibration. Also report OpenRocket's own predicted apogee from the `.ork` where it can be read.
- Report the error as a percentage of apogee and in metres, per flight, with the flights where the model fails.

## Stack

Rust (stable), `cargo` workspace: `sim` library, `cli` binary. `serde`, `csv`, `reqwest` (blocking) or `ureq` for ThrustCurve, `clap`. Plots with Python only in report scripts, not in the core.

## Risks

- Data licence unclear: mitigated by download-at-run-time and citation.
- Log formats are ad hoc (Teensy TXT, Raven CSV, AIM): start with the formats that need the least parsing.
- Hobby altimeters sample at modest rates and saturate: use apogee and burnout windows, not raw acceleration peaks.
