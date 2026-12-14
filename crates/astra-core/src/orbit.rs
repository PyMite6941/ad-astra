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

/// How fast the orbit's tilt line (the "node") swings around because of the
/// planet's bulge, in rad/s. Negative means it drifts west, which is what
/// happens for orbits tilted less than 90 degrees.
///
/// dOmega/dt = -1.5 * n * J2 * (R / p)^2 * cos(i), with n = sqrt(mu / a^3)
/// and p = a (1 - e^2). R is the radius J2 is referenced to.
/// Source: Vallado, *Fundamentals of Astrodynamics and Applications*, eq. 9-41.
pub fn j2_nodal_rate_rad_s(mu: f64, j2: f64, r_ref: f64, a: f64, e: f64, incl_rad: f64) -> f64 {
    let n = (mu / a.powi(3)).sqrt();
    let p = a * (1.0 - e * e);
    -1.5 * n * j2 * (r_ref / p).powi(2) * incl_rad.cos()
}

/// Direction of the ascending node (radians, measured from +x toward +y),
/// worked out from a position and velocity. Used to check the J2 drift.
pub fn node_longitude_rad(pos: Vec3, vel: Vec3) -> f64 {
    let h = pos.cross(vel);
    let n = Vec3::new(0.0, 0.0, 1.0).cross(h);
    n.y.atan2(n.x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::*;

    #[test]
    fn iss_like_orbit_node_drifts_about_5_degrees_west_per_day() {
        let a = EARTH_EQUATORIAL_RADIUS + 400_000.0;
        let rate = j2_nodal_rate_rad_s(EARTH_MU, EARTH_J2, EARTH_EQUATORIAL_RADIUS, a, 0.0, 51.6_f64.to_radians());
        let deg_per_day = rate.to_degrees() * 86_400.0;
        assert!((deg_per_day + 5.0).abs() < 0.1, "got {deg_per_day}");
    }

    #[test]
    fn polar_orbit_node_does_not_drift() {
        let a = EARTH_EQUATORIAL_RADIUS + 800_000.0;
        let rate = j2_nodal_rate_rad_s(EARTH_MU, EARTH_J2, EARTH_EQUATORIAL_RADIUS, a, 0.0, 90_f64.to_radians());
        assert!(rate.abs() < 1e-15);
    }

    #[test]
    fn node_longitude_reads_back_a_known_orbit() {
        // Node on the +y axis: start there, moving with some +z tilt.
        let pos = Vec3::new(0.0, 7.0e6, 0.0);
        let vel = Vec3::new(-5_000.0, 0.0, 5_000.0);
        assert!((node_longitude_rad(pos, vel) - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    }
}
