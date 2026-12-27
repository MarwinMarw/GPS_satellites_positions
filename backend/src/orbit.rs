//! Satellite positions from broadcast ephemerides, following the user
//! algorithm in the GPS interface specification (IS-GPS-200, 20.3.3.4.3).

use std::collections::BTreeMap;

use crate::parser::Ephemeris;

/// Earth's gravitational constant [m^3/s^2].
const GM: f64 = 3.986_005e14;
/// Earth's rotation rate [rad/s].
const OMEGA_E_DOT: f64 = 7.292_115_146_7e-5;

/// Time between two points of a track [s].
const TRACK_STEP: f64 = 300.0;
/// Track points on each side of the snapshot. Together the two sides cover
/// 12 hours, about one GPS orbit.
const TRACK_STEPS_PER_SIDE: i32 = 72;

/// ECEF position in meters.
pub type Position = [f64; 3];

/// Position of a satellite at `time`, in seconds since the GPS epoch.
pub fn position_at(eph: &Ephemeris, time: f64) -> Position {
    let dt = time - eph.toe;
    let a = eph.sqrt_a.powi(2);

    let mean_motion = (GM / a.powi(3)).sqrt() + eph.delta_n;
    let ecc_anomaly = eccentric_anomaly(eph.m0 + mean_motion * dt, eph.e);
    let (sin_e, cos_e) = ecc_anomaly.sin_cos();
    let true_anomaly = ((1.0 - eph.e.powi(2)).sqrt() * sin_e).atan2(cos_e - eph.e);

    let phi = true_anomaly + eph.omega;
    let (sin_2phi, cos_2phi) = (2.0 * phi).sin_cos();
    let latitude_arg = phi + eph.cus * sin_2phi + eph.cuc * cos_2phi;
    let radius = a * (1.0 - eph.e * cos_e) + eph.crs * sin_2phi + eph.crc * cos_2phi;
    let inclination = eph.i0 + eph.i_dot * dt + eph.cis * sin_2phi + eph.cic * cos_2phi;
    let node = eph.omega0 + (eph.omega_dot - OMEGA_E_DOT) * dt - OMEGA_E_DOT * eph.toe_of_week;

    let (sin_u, cos_u) = latitude_arg.sin_cos();
    let (x, y) = (radius * cos_u, radius * sin_u);
    let (sin_i, cos_i) = inclination.sin_cos();
    let (sin_node, cos_node) = node.sin_cos();
    [
        x * cos_node - y * cos_i * sin_node,
        x * sin_node + y * cos_i * cos_node,
        y * sin_i,
    ]
}

/// Solve Kepler's equation `E - e sin E = M` with Newton's method.
fn eccentric_anomaly(mean_anomaly: f64, e: f64) -> f64 {
    let mut ecc_anomaly = mean_anomaly;
    // GPS orbits are nearly circular and converge in a few steps. The bound
    // guarantees an end even if rounding keeps the step above the tolerance.
    for _ in 0..20 {
        let step =
            (ecc_anomaly - e * ecc_anomaly.sin() - mean_anomaly) / (1.0 - e * ecc_anomaly.cos());
        ecc_anomaly -= step;
        if step.abs() < 1e-12 {
            break;
        }
    }
    ecc_anomaly
}

/// The most recent ephemeris of each satellite, and the instant to show them
/// at: the latest reference time in `ephemerides`.
fn latest_ephemerides(ephemerides: &[Ephemeris]) -> (BTreeMap<u32, &Ephemeris>, f64) {
    let mut latest: BTreeMap<u32, &Ephemeris> = BTreeMap::new();
    for eph in ephemerides {
        let current = latest.entry(eph.prn).or_insert(eph);
        if eph.toe >= current.toe {
            *current = eph;
        }
    }
    let time = latest
        .values()
        .map(|eph| eph.toe)
        .fold(f64::NEG_INFINITY, f64::max);
    (latest, time)
}

/// Positions of all satellites at one shared instant: the latest reference
/// time in `ephemerides`. Each satellite uses its own most recent ephemeris.
pub fn snapshot(ephemerides: &[Ephemeris]) -> BTreeMap<u32, Position> {
    let (latest, time) = latest_ephemerides(ephemerides);
    latest
        .into_iter()
        .map(|(prn, eph)| (prn, position_at(eph, time)))
        .collect()
}

/// Path of each satellite around the instant of [`snapshot`], oldest point
/// first. The middle point is the satellite's position in the snapshot.
///
/// The whole path comes from one ephemeris. Those are meant for a few hours, so
/// the ends are approximate: fine for a map, not for navigation.
pub fn tracks(ephemerides: &[Ephemeris]) -> BTreeMap<u32, Vec<Position>> {
    let (latest, time) = latest_ephemerides(ephemerides);
    latest
        .into_iter()
        .map(|(prn, eph)| {
            let track = (-TRACK_STEPS_PER_SIDE..=TRACK_STEPS_PER_SIDE)
                .map(|step| position_at(eph, time + f64::from(step) * TRACK_STEP))
                .collect();
            (prn, track)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eccentric_anomaly_solves_keplers_equation() {
        for e in [0.0, 0.001, 0.02, 0.1] {
            for step in -100..100 {
                let m = f64::from(step) * 0.1;
                let ecc = eccentric_anomaly(m, e);
                assert!((ecc - e * ecc.sin() - m).abs() < 1e-12, "e={e} m={m}");
            }
        }
    }
}
