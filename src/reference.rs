//! What a real flight and a simulated one are compared on.
//!
//! A log's time axis starts when logging starts, not at liftoff, so "time to apogee" is measured
//! from the moment the rocket first climbs through [`LIFTOFF_HEIGHT`] metres. The same rule is
//! applied to logs and to simulated trajectories.

/// Height above the pad that marks the start of the flight for timing purposes, m.
pub const LIFTOFF_HEIGHT: f64 = 5.0;

/// Samples this close to the maximum (m) count as being at apogee, to find its time.
const APOGEE_BAND: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reference {
    /// Highest altitude above the pad, m.
    pub apogee_m: f64,
    /// Seconds from crossing [`LIFTOFF_HEIGHT`] to apogee.
    pub time_to_apogee_s: f64,
}

/// `series` is (time s, altitude above the pad m), in time order. Returns `None` when the rocket
/// never rises through [`LIFTOFF_HEIGHT`].
pub fn from_series(series: &[(f64, f64)]) -> Option<Reference> {
    let i_top = (0..series.len()).max_by(|&a, &b| series[a].1.total_cmp(&series[b].1))?;
    let apogee = series[i_top].1;
    // The top of a trajectory is flat, so the single highest sample moves with sensor noise.
    // Use the middle of the contiguous stretch within `APOGEE_BAND` of the maximum instead.
    let mut lo = i_top;
    while lo > 0 && series[lo - 1].1 >= apogee - APOGEE_BAND {
        lo -= 1;
    }
    let mut hi = i_top;
    while hi + 1 < series.len() && series[hi + 1].1 >= apogee - APOGEE_BAND {
        hi += 1;
    }
    let t_top = 0.5 * (series[lo].0 + series[hi].0);
    let t_up = series.windows(2).find_map(|w| {
        let ((t0, h0), (t1, h1)) = (w[0], w[1]);
        (h0 < LIFTOFF_HEIGHT && h1 >= LIFTOFF_HEIGHT)
            .then(|| t0 + (t1 - t0) * (LIFTOFF_HEIGHT - h0) / (h1 - h0))
    })?;
    (t_top > t_up).then_some(Reference {
        apogee_m: apogee,
        time_to_apogee_s: t_top - t_up,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_from_the_crossing_not_from_the_first_sample() {
        let s = [
            (0.0, 0.0),
            (10.0, 0.0),
            (11.0, 10.0),
            (12.0, 30.0),
            (14.0, 20.0),
        ];
        let r = from_series(&s).unwrap();
        assert_eq!(r.apogee_m, 30.0);
        // crossing 5 m happens at t = 10.5; apogee at t = 12
        assert!((r.time_to_apogee_s - 1.5).abs() < 1e-12);
    }

    #[test]
    fn none_when_it_never_lifts_off() {
        assert!(from_series(&[(0.0, 0.0), (1.0, 2.0)]).is_none());
        assert!(from_series(&[]).is_none());
    }
}
