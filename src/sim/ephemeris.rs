//! Where every body is, and which way it is facing, at simulation time `t`.
//!
//! FRAME: heliocentric, ecliptic & equinox of J2000 ("ecliptic J2000").
//!   +X → vernal equinox, +Z → north ecliptic pole, +Y completes a right-handed set.
//! UNITS: metres, metres/second.
//!
//! Planet positions come from mean Keplerian elements (see `bodies.rs`). For a
//! set of elements at time t the steps are:
//!   1. M = L − ϖ                              (mean anomaly)
//!   2. solve Kepler's equation M = E − e·sin E (eccentric anomaly E)
//!   3. x' = a(cos E − e),  y' = a·√(1−e²)·sin E  (position in the orbit plane)
//!   4. rotate by ω = ϖ − Ω, inclination i, node Ω into the ecliptic frame.
//! Expected accuracy (Standish, Table 1, 1800–2050): a few arc-minutes for
//! inner planets — plenty for a visualiser, NOT for mission design.

use super::bodies::{BodyId, MeanElements, OrbitModel, body};
use super::time::{centuries_since_j2000, days_since_j2000};
use super::units::{AU, SECONDS_PER_DAY};
use bevy::math::{DMat3, DQuat, DVec3};
use std::f64::consts::{PI, TAU};

/// Mean obliquity of the ecliptic at J2000 (IAU 1976), degrees.
pub const OBLIQUITY_J2000_DEG: f64 = 23.439_291_1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StateVector {
    pub pos: DVec3,
    pub vel: DVec3,
}

impl std::ops::Add for StateVector {
    type Output = StateVector;
    fn add(self, o: StateVector) -> StateVector {
        StateVector { pos: self.pos + o.pos, vel: self.vel + o.vel }
    }
}
impl std::ops::Sub for StateVector {
    type Output = StateVector;
    fn sub(self, o: StateVector) -> StateVector {
        StateVector { pos: self.pos - o.pos, vel: self.vel - o.vel }
    }
}
impl std::ops::Mul<f64> for StateVector {
    type Output = StateVector;
    fn mul(self, k: f64) -> StateVector {
        StateVector { pos: self.pos * k, vel: self.vel * k }
    }
}

/// Wrap an angle to (−π, π].
pub fn wrap_pi(x: f64) -> f64 {
    let y = (x + PI).rem_euclid(TAU) - PI;
    if y == -PI { PI } else { y }
}

/// Solve Kepler's equation M = E − e·sin E for E (elliptic orbits, 0 ≤ e < 1)
/// with Newton's method: E ← E − (E − e sin E − M)/(1 − e cos E).
pub fn solve_kepler(mean_anomaly: f64, e: f64) -> f64 {
    let m = wrap_pi(mean_anomaly);
    let mut ecc_anom = if e < 0.8 { m } else { PI.copysign(m) };
    for _ in 0..50 {
        let f = ecc_anom - e * ecc_anom.sin() - m;
        let step = f / (1.0 - e * ecc_anom.cos());
        ecc_anom -= step;
        if step.abs() < 1e-14 {
            break;
        }
    }
    ecc_anom
}

/// Rotate an orbit-plane vector (x', y', 0) into the reference frame:
/// R = Rz(Ω)·Rx(i)·Rz(ω).
pub fn orbit_plane_to_frame(v: DVec3, node: f64, incl: f64, argp: f64) -> DVec3 {
    DQuat::from_rotation_z(node) * DQuat::from_rotation_x(incl) * DQuat::from_rotation_z(argp) * v
}

/// Mean elements evaluated at time t: (a [m], e, i, Ω, ω, M, n [rad/s]).
struct Osculating {
    a: f64,
    e: f64,
    i: f64,
    node: f64,
    argp: f64,
    mean_anom: f64,
    n: f64,
}

fn evaluate(el: &MeanElements, t: f64) -> Osculating {
    let cy = centuries_since_j2000(t);
    let unit = if el.a_in_metres { 1.0 } else { AU };
    let a = (el.a + el.a_rate * cy) * unit;
    let e = el.e + el.e_rate * cy;
    let i = (el.i_deg + el.i_rate * cy).to_radians();
    let l = (el.l_deg + el.l_rate * cy).to_radians();
    let peri = (el.peri_deg + el.peri_rate * cy).to_radians();
    let node = (el.node_deg + el.node_rate * cy).to_radians();
    // dM/dt = dL/dt − dϖ/dt, converted from degrees/century to rad/s.
    let n = (el.l_rate - el.peri_rate).to_radians() / (36_525.0 * SECONDS_PER_DAY);
    Osculating { a, e, i, node, argp: peri - node, mean_anom: l - peri, n }
}

fn state_from_osculating(o: &Osculating, ecc_anom: f64) -> StateVector {
    let (s, c) = ecc_anom.sin_cos();
    let b = (1.0 - o.e * o.e).sqrt();
    let pos = DVec3::new(o.a * (c - o.e), o.a * b * s, 0.0);
    let e_dot = o.n / (1.0 - o.e * c);
    let vel = DVec3::new(-o.a * s * e_dot, o.a * b * c * e_dot, 0.0);
    StateVector {
        pos: orbit_plane_to_frame(pos, o.node, o.i, o.argp),
        vel: orbit_plane_to_frame(vel, o.node, o.i, o.argp),
    }
}

/// Equatorial (ICRF) → ecliptic J2000: rotate about +X by −ε.
pub fn equatorial_to_ecliptic(v: DVec3) -> DVec3 {
    let (s, c) = OBLIQUITY_J2000_DEG.to_radians().sin_cos();
    DVec3::new(v.x, c * v.y + s * v.z, -s * v.y + c * v.z)
}

/// Unit vector of the body's north (IAU) pole, ecliptic J2000.
pub fn pole(id: BodyId) -> DVec3 {
    let r = body(id).rotation;
    let (ra, dec) = (r.pole_ra_deg.to_radians(), r.pole_dec_deg.to_radians());
    equatorial_to_ecliptic(DVec3::new(dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()))
}

/// Orthonormal basis of the body's equator: (e1, e2, pole). e1 points to the
/// ascending node of the body equator on the ecliptic. Used as the reference
/// plane for inclinations of satellites and for circular moon orbits.
pub fn equatorial_basis(id: BodyId) -> (DVec3, DVec3, DVec3) {
    let p = pole(id);
    let n = p.cross(DVec3::Z);
    let e1 = if n.length() < 1e-9 { DVec3::X } else { n.normalize() };
    (e1, p.cross(e1), p)
}

/// Angle of the prime meridian measured from e1 in the body's equatorial plane, rad.
/// Converts the IAU angle W (measured from the node on the ICRF equator) to our e1.
pub fn prime_meridian_angle(id: BodyId, t: f64) -> f64 {
    let r = body(id).rotation;
    let (e1, _, p) = equatorial_basis(id);
    let ra = r.pole_ra_deg.to_radians();
    // IAU node Q: RA = α0 + 90°, Dec = 0 on the ICRF equator.
    let q = equatorial_to_ecliptic(DVec3::new(-ra.sin(), ra.cos(), 0.0));
    let offset = e1.cross(q).dot(p).atan2(e1.dot(q));
    let w = (r.w0_deg + r.w_rate_deg_per_day * days_since_j2000(t)).to_radians();
    (w + offset).rem_euclid(TAU)
}

/// Orientation of the body-fixed frame (X → lon 0°, Z → north pole) in ecliptic J2000.
/// `orientation * v_body_fixed = v_ecliptic`.
pub fn orientation(id: BodyId, t: f64) -> DQuat {
    let (e1, e2, p) = equatorial_basis(id);
    let w = prime_meridian_angle(id, t);
    let x = e1 * w.cos() + e2 * w.sin();
    let y = p.cross(x);
    DQuat::from_mat3(&DMat3::from_cols(x, y, p)).normalize()
}

/// Spin angular-velocity vector ω (rad/s), ecliptic frame.
pub fn spin_vector(id: BodyId) -> DVec3 {
    pole(id) * body(id).rotation.w_rate_deg_per_day.to_radians() / SECONDS_PER_DAY
}

/// Unit vector in the body-fixed frame for planetocentric latitude/longitude (radians, east-positive).
pub fn surface_unit_body_fixed(lat: f64, lon: f64) -> DVec3 {
    DVec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin())
}

/// State of a body relative to its parent (zero for the Sun).
/// Earth's catalog elements are for the Earth–Moon barycentre; see `heliocentric`.
pub fn relative_state(id: BodyId, t: f64) -> StateVector {
    let b = body(id);
    match b.orbit {
        OrbitModel::Fixed => StateVector::default(),
        OrbitModel::Mean(ref el) => {
            let o = evaluate(el, t);
            state_from_osculating(&o, solve_kepler(o.mean_anom, o.e))
        }
        OrbitModel::Circular { a_m, period_s, phase0_deg } => {
            let parent = b.parent.expect("circular orbit needs a parent");
            let (e1, e2, _) = equatorial_basis(parent);
            let w = TAU / period_s; // negative period → retrograde
            let th = phase0_deg.to_radians() + w * t;
            StateVector {
                pos: (e1 * th.cos() + e2 * th.sin()) * a_m,
                vel: (-e1 * th.sin() + e2 * th.cos()) * (a_m * w),
            }
        }
    }
}

/// Moon mass fraction of the Earth–Moon system, μ_moon / (μ_earth + μ_moon).
fn moon_mass_fraction() -> f64 {
    let (me, mm) = (body(BodyId::Earth).mu, body(BodyId::Moon).mu);
    mm / (me + mm)
}

/// Heliocentric ecliptic-J2000 state of any body.
pub fn heliocentric(id: BodyId, t: f64) -> StateVector {
    match id {
        BodyId::Sun => StateVector::default(),
        BodyId::Earth => {
            // Barycentre minus the Earth's small wobble around it.
            relative_state(BodyId::Earth, t) - relative_state(BodyId::Moon, t) * moon_mass_fraction()
        }
        _ => {
            let parent = body(id).parent.expect("non-Sun bodies have parents");
            heliocentric(parent, t) + relative_state(id, t)
        }
    }
}

/// State of `id` relative to `origin`, ecliptic axes.
pub fn state_relative(id: BodyId, origin: BodyId, t: f64) -> StateVector {
    heliocentric(id, t) - heliocentric(origin, t)
}

/// Points along the body's orbit around its parent (relative to parent), elements frozen at t.
pub fn orbit_path(id: BodyId, t: f64, samples: usize) -> Vec<DVec3> {
    let b = body(id);
    match b.orbit {
        OrbitModel::Fixed => Vec::new(),
        OrbitModel::Mean(ref el) => {
            let o = evaluate(el, t);
            (0..=samples)
                .map(|k| state_from_osculating(&o, TAU * k as f64 / samples as f64).pos)
                .collect()
        }
        OrbitModel::Circular { a_m, .. } => {
            let (e1, e2, _) = equatorial_basis(b.parent.unwrap());
            (0..=samples)
                .map(|k| {
                    let th = TAU * k as f64 / samples as f64;
                    (e1 * th.cos() + e2 * th.sin()) * a_m
                })
                .collect()
        }
    }
}

/// Unit vector from a body's centre toward the Sun.
pub fn sun_direction(id: BodyId, t: f64) -> DVec3 {
    (-heliocentric(id, t).pos).normalize_or_zero()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::time::seconds_since_j2000;

    #[test]
    fn kepler_equation_is_satisfied() {
        for &e in &[0.0, 0.0167, 0.2, 0.6, 0.95] {
            for k in 0..36 {
                let m = wrap_pi(k as f64 * 0.17 - 3.0);
                let ea = solve_kepler(m, e);
                assert!((ea - e * ea.sin() - m).abs() < 1e-12, "e={e} M={m}");
            }
        }
    }

    #[test]
    fn earth_perihelion_and_equinox() {
        // 2026 perihelion: Jan 3 → r ≈ 0.98330 AU.
        let t = seconds_since_j2000(2026, 1, 3, 17, 0, 0.0);
        let r = heliocentric(BodyId::Earth, t).pos.length() / AU;
        assert!((r - 0.98330).abs() < 3e-4, "perihelion distance {r}");
        // 2026 March equinox, Mar 20 14:46 UTC: the Sun is at longitude 0° measured from
        // the equinox OF DATE. Our frame is fixed at J2000 and the equinox has precessed
        // 50.29″/yr × 26.2 yr ≈ 0.366° since then, so here Earth sits at 180° − 0.366°.
        let t = seconds_since_j2000(2026, 3, 20, 14, 46, 0.0);
        let p = heliocentric(BodyId::Earth, t).pos;
        let lon = p.y.atan2(p.x).to_degrees().rem_euclid(360.0);
        assert!((lon - (180.0 - 0.366)).abs() < 0.05, "Earth longitude at equinox {lon}");
    }

    #[test]
    fn moon_distance_stays_in_range() {
        let t0 = seconds_since_j2000(2026, 12, 1, 0, 0, 0.0);
        for k in 0..60 {
            let t = t0 + k as f64 * 0.5 * SECONDS_PER_DAY;
            let d = state_relative(BodyId::Moon, BodyId::Earth, t).pos.length() / 1000.0;
            assert!((362_000.0..=406_000.0).contains(&d), "Moon distance {d} km");
        }
    }

    #[test]
    fn earth_pole_is_tilted_by_obliquity() {
        let p = pole(BodyId::Earth);
        let eps = OBLIQUITY_J2000_DEG.to_radians();
        assert!((p - DVec3::new(0.0, eps.sin(), eps.cos())).length() < 1e-12);
    }

    #[test]
    fn greenwich_angle_matches_sidereal_time() {
        // GMST at J2000.0 = 280.46°. IAU W model gives 280.15°; allow 0.5°.
        let w = prime_meridian_angle(BodyId::Earth, 0.0).to_degrees();
        assert!((w - 280.46).abs() < 0.5, "W = {w}");
    }

    #[test]
    fn moon_keeps_its_near_side_toward_earth() {
        // Body-fixed +X (0° lon) is the mean sub-Earth point; libration is ≤ ~8°.
        let t0 = seconds_since_j2000(2026, 12, 1, 0, 0, 0.0);
        for k in 0..30 {
            let t = t0 + k as f64 * SECONDS_PER_DAY;
            let to_earth = -state_relative(BodyId::Moon, BodyId::Earth, t).pos.normalize();
            let lon0 = orientation(BodyId::Moon, t) * DVec3::X;
            let ang = lon0.angle_between(to_earth).to_degrees();
            assert!(ang < 10.0, "day {k}: near side off by {ang}°");
        }
    }

    #[test]
    fn circular_moon_velocity_is_consistent() {
        let t = 1.0e6;
        let s = relative_state(BodyId::Io, t);
        let dt = 1.0;
        let s2 = relative_state(BodyId::Io, t + dt);
        let fd = (s2.pos - s.pos) / dt;
        assert!((fd - s.vel).length() / s.vel.length() < 1e-4);
    }
}
