//! Orbit formulas. All take GM (mu) in m^3/s^2 and distances from the centre in m.

use crate::constants::SPEED_OF_LIGHT;
use crate::vec3::Vec3;
use std::f64::consts::PI;

/// Speed for a circular orbit: v = sqrt(mu / r).
pub fn circular_speed(mu: f64, r: f64) -> f64 {
    (mu / r).sqrt()
}

/// Speed needed to escape for good: v = sqrt(2 mu / r).
pub fn escape_speed(mu: f64, r: f64) -> f64 {
    (2.0 * mu / r).sqrt()
}

/// Time for one orbit (Kepler's third law): T = 2 pi sqrt(a^3 / mu).
pub fn period(mu: f64, semi_major_axis: f64) -> f64 {
    2.0 * PI * (semi_major_axis.powi(3) / mu).sqrt()
}

/// Orbital energy per kg: E = v^2 / 2 - mu / r. Stays constant in a pure
/// gravity orbit, which makes it a great test for an integrator.
pub fn specific_energy(mu: f64, pos: Vec3, vel: Vec3) -> f64 {
    0.5 * vel.dot(vel) - mu / pos.length()
}

/// Result of a Hohmann transfer between two circular orbits.
#[derive(Clone, Copy, Debug)]
pub struct Hohmann {
    /// First burn, to leave the inner orbit (m/s).
    pub dv1: f64,
    /// Second burn, to circularise at the outer orbit (m/s).
    pub dv2: f64,
    /// Coasting time between the burns (s).
    pub transfer_time_s: f64,
}

pub fn hohmann(mu: f64, r1: f64, r2: f64) -> Hohmann {
    let a = 0.5 * (r1 + r2);
    let dv1 = circular_speed(mu, r1) * ((2.0 * r2 / (r1 + r2)).sqrt() - 1.0);
    let dv2 = circular_speed(mu, r2) * (1.0 - (2.0 * r1 / (r1 + r2)).sqrt());
    Hohmann { dv1: dv1.abs(), dv2: dv2.abs(), transfer_time_s: 0.5 * period(mu, a) }
}

/// How far ahead the target must be (degrees) when you start a Hohmann
/// transfer, so it arrives at the meeting point at the same time you do.
/// Works for any pair of circular orbits, not only Earth to Moon.
pub fn hohmann_phase_angle_deg(mu: f64, r1: f64, r2: f64) -> f64 {
    let t = hohmann(mu, r1, r2).transfer_time_s;
    let target_rate = (mu / r2.powi(3)).sqrt();
    (PI - target_rate * t).to_degrees()
}

/// One-way radio delay over a distance (s). This is Matt G's comms link:
/// at the mean Earth-Moon distance it is about 1.28 s.
pub fn light_time_s(distance_m: f64) -> f64 {
    distance_m / SPEED_OF_LIGHT
}
