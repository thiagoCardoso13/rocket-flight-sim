//! The integrator against closed-form solutions.

use rocketsim::motor::Motor;
use rocketsim::rocket::{DragCurve, Rocket};
use rocketsim::sim::{simulate, Atmosphere, Gravity, SimConfig};

const G: f64 = 9.806_65;

fn rocket(dry: f64, d: f64, cd: f64, thrust: f64, burn: f64, prop: f64) -> Rocket {
    let motor = Motor::new(vec![(0.0, thrust), (burn, thrust)], prop).unwrap();
    Rocket::new("test", dry, d, DragCurve::constant(cd), motor).unwrap()
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

fn vacuum() -> SimConfig {
    SimConfig {
        atmosphere: Atmosphere::Constant {
            density: 0.0,
            speed_of_sound: 340.0,
        },
        gravity: Gravity::Constant,
        ..SimConfig::default()
    }
}

#[test]
fn vacuum_burn_follows_the_rocket_equation() {
    let (dry, prop, thrust, burn) = (2.0, 1.0, 100.0, 4.0);
    let r = rocket(dry, 0.06, 0.5, thrust, burn, prop);
    let f = simulate(&r, &vacuum()).unwrap();

    let m0 = dry + prop;
    let mdot = prop / burn;
    let ve = thrust / mdot;
    let ratio = 1.0 - mdot * burn / m0;
    let v_bo = -ve * ratio.ln() - G * burn;
    let h_bo = ve * (burn + (m0 - mdot * burn) / mdot * ratio.ln()) - 0.5 * G * burn * burn;
    let apogee = h_bo + v_bo * v_bo / (2.0 * G);

    assert!(
        rel(f.burnout_velocity, v_bo) < 1e-3,
        "{} vs {}",
        f.burnout_velocity,
        v_bo
    );
    assert!(
        rel(f.burnout_altitude, h_bo) < 1e-3,
        "{} vs {}",
        f.burnout_altitude,
        h_bo
    );
    assert!(rel(f.apogee, apogee) < 1e-3, "{} vs {}", f.apogee, apogee);
    assert!(rel(f.time_to_apogee, burn + v_bo / G) < 1e-3);
}

#[test]
fn coast_with_constant_density_follows_the_drag_solution() {
    let (rho, cd, d) = (1.2, 0.6, 0.08);
    let r = rocket(1.5, d, cd, 80.0, 2.0, 0.3);
    let cfg = SimConfig {
        atmosphere: Atmosphere::Constant {
            density: rho,
            speed_of_sound: 340.0,
        },
        gravity: Gravity::Constant,
        ..SimConfig::default()
    };
    let f = simulate(&r, &cfg).unwrap();

    // Coast mass is constant (propellant gone): rise = m/(2k) ln(1 + k v^2 / (m g)).
    let k = 0.5 * rho * cd * r.area();
    let m = r.dry_mass;
    let v0 = f.burnout_velocity;
    let rise = m / (2.0 * k) * (1.0 + k * v0 * v0 / (m * G)).ln();
    assert!(rel(f.apogee - f.burnout_altitude, rise) < 2e-3);

    let t_coast = (m / (k * G)).sqrt() * ((k / (m * G)).sqrt() * v0).atan();
    assert!(rel(f.time_to_apogee - f.burnout_time, t_coast) < 2e-3);
}

#[test]
fn halving_the_step_barely_moves_the_answer() {
    let r = rocket(1.0, 0.05, 0.5, 120.0, 1.5, 0.2);
    let coarse = simulate(&r, &SimConfig::default()).unwrap();
    let fine = simulate(
        &r,
        &SimConfig {
            dt: 0.0005,
            ..SimConfig::default()
        },
    )
    .unwrap();
    assert!(rel(coarse.apogee, fine.apogee) < 1e-4);
}

#[test]
fn thrust_below_weight_never_leaves_the_pad() {
    let r = rocket(2.0, 0.05, 0.5, 5.0, 2.0, 0.1);
    let f = simulate(&r, &SimConfig::default()).unwrap();
    assert_eq!(f.apogee, 0.0);
    assert!(f.trajectory.iter().all(|p| p.altitude == 0.0));
}

#[test]
fn drag_lowers_apogee_and_isa_beats_denser_constant_air() {
    let r = rocket(1.0, 0.06, 0.6, 150.0, 2.0, 0.2);
    let isa = simulate(&r, &SimConfig::default()).unwrap();
    let vac = simulate(&r, &vacuum()).unwrap();
    assert!(isa.apogee < vac.apogee);
    let dense = simulate(
        &r,
        &SimConfig {
            atmosphere: Atmosphere::Constant {
                density: 1.225,
                speed_of_sound: 340.0,
            },
            ..SimConfig::default()
        },
    )
    .unwrap();
    // Sea-level density everywhere is the thickest air the rocket could meet.
    assert!(dense.apogee < isa.apogee);
}

#[test]
fn launching_from_altitude_helps() {
    let r = rocket(1.0, 0.06, 0.6, 150.0, 2.0, 0.2);
    let sea = simulate(&r, &SimConfig::default()).unwrap();
    let high = simulate(
        &r,
        &SimConfig {
            elevation: 2_000.0,
            ..SimConfig::default()
        },
    )
    .unwrap();
    assert!(high.apogee > sea.apogee);
}
