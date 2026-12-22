//! Orbital mechanics: the RK4 integrator and orbit-element calculations.
//!
//! The state of anything that flies is (r, v, m):
//!   r — position relative to the central body's centre, m (ecliptic axes)
//!   v — velocity, m/s (inertial, NOT relative to the rotating surface)
//!   m — mass, kg (changes while engines burn)
//! and its derivative is (dr/dt, dv/dt, dm/dt) = (v, F/m, −ṁ).
//!
//! RK4 ("classic fourth-order Runge–Kutta") samples that derivative four times
//! per step and blends them:
//!   k1 = f(y)            k2 = f(y + dt·k1/2)
//!   k3 = f(y + dt·k2/2)  k4 = f(y + dt·k3)
//!   y_next = y + dt·(k1 + 2k2 + 2k3 + k4)/6
//! Its error per step shrinks like dt⁵ (global error like dt⁴): halve dt and the
//! final error drops ~16×. `tests::rk4_is_fourth_order` checks exactly that.

use bevy::math::DVec3;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub r: DVec3,
    pub v: DVec3,
    pub m: f64,
}

/// The time-derivative of a `State`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rate {
    pub dr: DVec3,
    pub dv: DVec3,
    pub dm: f64,
}

impl State {
    fn advanced(&self, k: &Rate, h: f64) -> State {
        State { r: self.r + k.dr * h, v: self.v + k.dv * h, m: self.m + k.dm * h }
    }
}

/// One RK4 step. `f(t, state)` must return the derivative; it is evaluated at
/// the four trial states, so forces like gravity are re-computed at each.
pub fn rk4_step(t: f64, y: &State, dt: f64, mut f: impl FnMut(f64, &State) -> Rate) -> State {
    let k1 = f(t, y);
    let k2 = f(t + dt / 2.0, &y.advanced(&k1, dt / 2.0));
    let k3 = f(t + dt / 2.0, &y.advanced(&k2, dt / 2.0));
    let k4 = f(t + dt, &y.advanced(&k3, dt));
    State {
        r: y.r + (k1.dr + 2.0 * k2.dr + 2.0 * k3.dr + k4.dr) * (dt / 6.0),
        v: y.v + (k1.dv + 2.0 * k2.dv + 2.0 * k3.dv + k4.dv) * (dt / 6.0),
        m: y.m + (k1.dm + 2.0 * k2.dm + 2.0 * k3.dm + k4.dm) * (dt / 6.0),
    }
}

/// Point-mass gravity acceleration a = −μ·r/|r|³ (m/s²).
pub fn point_gravity(mu: f64, r: DVec3) -> DVec3 {
    let d = r.length();
    -r * (mu / (d * d * d))
}

/// Third-body ("tidal") acceleration from a body at `r_body` (relative to our
/// central body) on a craft at `r` (also relative to the central body):
///   a = μ₃·[ (r₃ − r)/|r₃ − r|³ − r₃/|r₃|³ ]
/// The second term is there because the central body itself is also being
/// pulled by the third body — our frame accelerates with it.
pub fn third_body_gravity(mu3: f64, r_body: DVec3, r: DVec3) -> DVec3 {
    let d = r_body - r;
    let dl = d.length();
    let rl = r_body.length();
    mu3 * (d / (dl * dl * dl) - r_body / (rl * rl * rl))
}

/// Classical orbit description computed from a state vector.
#[derive(Clone, Copy, Debug, Default)]
pub struct Elements {
    /// Specific orbital energy ε = v²/2 − μ/r, J/kg. Negative ⇒ bound orbit.
    pub energy: f64,
    /// Specific angular momentum h = r × v, m²/s.
    pub h: DVec3,
    /// Eccentricity (0 circle, <1 ellipse, 1 parabola, >1 hyperbola).
    pub e: f64,
    /// Semi-major axis a = −μ/(2ε), m. Negative for hyperbolas.
    pub a: f64,
    /// Periapsis radius r_p = h²/μ/(1+e), m (valid for all conics).
    pub periapsis_r: f64,
    /// Apoapsis radius, m. `None` when the orbit is not closed.
    pub apoapsis_r: Option<f64>,
    /// Orbital period T = 2π·√(a³/μ), s. `None` when not closed.
    pub period: Option<f64>,
    /// Inclination relative to the given reference pole, rad.
    pub inclination: f64,
    /// True anomaly ν (angle from periapsis), rad.
    pub true_anomaly: f64,
    /// Eccentricity vector (points to periapsis).
    pub e_vec: DVec3,
}

impl Elements {
    pub fn is_bound(&self) -> bool {
        self.energy < 0.0 && self.e < 1.0
    }
}

/// r, v → orbital elements around a body with parameter μ. `pole` is the
/// reference axis for inclination (usually the body's spin axis).
pub fn elements(mu: f64, r: DVec3, v: DVec3, pole: DVec3) -> Elements {
    let rl = r.length();
    let energy = v.length_squared() / 2.0 - mu / rl;
    let h = r.cross(v);
    let e_vec = v.cross(h) / mu - r / rl;
    let e = e_vec.length();
    let hl = h.length();
    let periapsis_r = if hl > 0.0 { hl * hl / mu / (1.0 + e) } else { 0.0 };
    let a = if energy.abs() > 1e-12 { -mu / (2.0 * energy) } else { f64::INFINITY };
    let bound = energy < 0.0 && e < 1.0;
    let true_anomaly = if e > 1e-10 {
        let c = (e_vec.dot(r) / (e * rl)).clamp(-1.0, 1.0);
        let nu = c.acos();
        if r.dot(v) < 0.0 { TAU - nu } else { nu }
    } else {
        0.0
    };
    Elements {
        energy,
        h,
        e,
        a,
        periapsis_r,
        apoapsis_r: bound.then(|| a * (1.0 + e)),
        period: bound.then(|| TAU * (a * a * a / mu).sqrt()),
        inclination: if hl > 0.0 { (h.dot(pole) / hl).clamp(-1.0, 1.0).acos() } else { 0.0 },
        true_anomaly,
        e_vec,
    }
}

/// Circular-orbit speed √(μ/r).
pub fn circular_speed(mu: f64, r: f64) -> f64 {
    (mu / r).sqrt()
}

/// Escape speed √(2μ/r).
pub fn escape_speed(mu: f64, r: f64) -> f64 {
    (2.0 * mu / r).sqrt()
}

/// Build a state from classical elements in a reference frame given by an
/// orthonormal basis (x̂ = node reference, ẑ = pole). Angles in radians.
/// `periapsis_r` and `apoapsis_r` in metres (apoapsis ≥ periapsis).
pub fn state_from_apsides(
    mu: f64,
    periapsis_r: f64,
    apoapsis_r: f64,
    inclination: f64,
    raan: f64,
    arg_periapsis: f64,
    true_anomaly: f64,
    basis: (DVec3, DVec3, DVec3),
) -> (DVec3, DVec3) {
    let a = (periapsis_r + apoapsis_r) / 2.0;
    let e = (apoapsis_r - periapsis_r) / (apoapsis_r + periapsis_r);
    let p = a * (1.0 - e * e);
    let (s, c) = true_anomaly.sin_cos();
    let rl = p / (1.0 + e * c);
    let r_pf = DVec3::new(rl * c, rl * s, 0.0);
    let k = (mu / p).sqrt();
    let v_pf = DVec3::new(-k * s, k * (e + c), 0.0);
    let to_frame = |v: DVec3| {
        let local = super::ephemeris::orbit_plane_to_frame(v, raan, inclination, arg_periapsis);
        basis.0 * local.x + basis.1 * local.y + basis.2 * local.z
    };
    (to_frame(r_pf), to_frame(v_pf))
}

/// Sample a bound orbit as points relative to the central body (for drawing).
pub fn conic_points(el: &Elements, mu: f64, samples: usize, max_radius: f64) -> Vec<DVec3> {
    if el.h.length() == 0.0 {
        return Vec::new();
    }
    let h_hat = el.h.normalize();
    let p_hat = if el.e > 1e-9 { el.e_vec / el.e } else { h_hat.any_orthonormal_vector() };
    let q_hat = h_hat.cross(p_hat);
    let p = el.h.length_squared() / mu;
    let max_nu = if el.e < 1.0 { std::f64::consts::PI } else { (-1.0 / el.e).acos() * 0.98 };
    (0..=samples)
        .filter_map(|k| {
            let nu = -max_nu + 2.0 * max_nu * k as f64 / samples as f64;
            let r = p / (1.0 + el.e * nu.cos());
            (r > 0.0 && r < max_radius).then(|| (p_hat * nu.cos() + q_hat * nu.sin()) * r)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MU: f64 = 3.986_004_418e14;
    const R_EARTH: f64 = 6_371_000.0;

    fn propagate(r0: DVec3, v0: DVec3, duration: f64, dt: f64) -> State {
        let mut y = State { r: r0, v: v0, m: 1.0 };
        let n = (duration / dt).round() as usize;
        for i in 0..n {
            y = rk4_step(i as f64 * dt, &y, dt, |_, s| Rate { dr: s.v, dv: point_gravity(MU, s.r), dm: 0.0 });
        }
        y
    }

    #[test]
    fn circular_speed_at_400_km() {
        let v = circular_speed(MU, R_EARTH + 400e3);
        assert!((v - 7672.6).abs() < 0.5, "{v}");
    }

    #[test]
    fn circular_orbit_closes_after_one_period() {
        let r = R_EARTH + 400e3;
        let v = circular_speed(MU, r);
        let period = TAU * (r * r * r / MU).sqrt();
        assert!((period - 5544.9).abs() < 1.0);
        // dt must divide the period exactly, or the final partial step overshoots by v·Δt.
        let dt = period / period.round();
        let end = propagate(DVec3::new(r, 0.0, 0.0), DVec3::new(0.0, v, 0.0), period, dt);
        let miss = (end.r - DVec3::new(r, 0.0, 0.0)).length();
        assert!(miss < 1.0, "missed start by {miss} m");
    }

    #[test]
    fn energy_and_angular_momentum_are_conserved() {
        let (r0, v0) = (DVec3::new(7.0e6, 0.0, 0.0), DVec3::new(0.0, 8_500.0, 1_000.0));
        let e0 = elements(MU, r0, v0, DVec3::Z);
        let end = propagate(r0, v0, 20_000.0, 2.0);
        let e1 = elements(MU, end.r, end.v, DVec3::Z);
        assert!(((e1.energy - e0.energy) / e0.energy).abs() < 1e-9);
        assert!((e1.h - e0.h).length() / e0.h.length() < 1e-9);
    }

    #[test]
    fn rk4_is_fourth_order() {
        // Compare against the exact Kepler answer for a circular orbit.
        let r = 7.0e6;
        let v = circular_speed(MU, r);
        let t = 3_000.0;
        let w = v / r;
        let exact = DVec3::new(r * (w * t).cos(), r * (w * t).sin(), 0.0);
        let err = |dt| (propagate(DVec3::new(r, 0.0, 0.0), DVec3::new(0.0, v, 0.0), t, dt).r - exact).length();
        let (e1, e2) = (err(60.0), err(30.0));
        let ratio = e1 / e2;
        assert!(ratio > 12.0 && ratio < 20.0, "error ratio {ratio} (expected ≈16)");
    }

    #[test]
    fn elements_round_trip() {
        let basis = (DVec3::X, DVec3::Y, DVec3::Z);
        let (rp, ra) = (R_EARTH + 300e3, R_EARTH + 35_786e3);
        let (r, v) = state_from_apsides(MU, rp, ra, 0.5, 1.0, 2.0, 0.7, basis);
        let el = elements(MU, r, v, DVec3::Z);
        assert!((el.periapsis_r - rp).abs() < 1e-3);
        assert!((el.apoapsis_r.unwrap() - ra).abs() < 1e-2);
        assert!((el.inclination - 0.5).abs() < 1e-12);
        assert!((el.true_anomaly - 0.7).abs() < 1e-9);
    }

    #[test]
    fn hyperbolic_is_not_bound() {
        let r = 7.0e6;
        let v = escape_speed(MU, r) * 1.1;
        let el = elements(MU, DVec3::new(r, 0.0, 0.0), DVec3::new(0.0, v, 0.0), DVec3::Z);
        assert!(!el.is_bound() && el.e > 1.0 && el.period.is_none());
    }
}
