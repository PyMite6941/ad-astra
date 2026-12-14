//! Checks the rocket physics against answers we can work out on paper.
//! If one of these fails after you change the code, the physics broke.

use astra_core::body::CelestialBody;
use astra_core::orbit;
use astra_core::rocket::*;
use astra_core::Vec3;

fn lander() -> VehicleSpecs {
    // Made-up small lander, roughly Apollo LM ascent stage sized.
    VehicleSpecs { dry_mass_kg: 2_000.0, max_thrust_n: 16_000.0, isp_s: 311.0, drag_coefficient: 0.6, frontal_area_m2: 10.0 }
}

#[test]
fn burn_in_empty_space_matches_the_rocket_equation() {
    let specs = lander();
    let body = CelestialBody::moon();
    let no_gravity = ForceToggles { gravity: false, thrust: true, drag: false, j2: false };
    let mut s = CraftState {
        pos: Vec3::new(1.0e9, 0.0, 0.0), vel: Vec3::ZERO, fuel_kg: 2_350.0,
        time_s: 0.0, landed: false, last_impact_speed: 0.0,
    };
    let full = Controls { throttle: 1.0, pitch_deg: 0.0 };
    // Uneven step on purpose so the tank runs dry in the middle of a step.
    for _ in 0..200 {
        advance(&Rk4, &mut s, &specs, &body, full, no_gravity, 3.7);
    }
    let expected = specs.delta_v(2_350.0);
    let got = s.vel.length();
    assert_eq!(s.fuel_kg, 0.0);
    assert!((got - expected).abs() / expected < 1e-9, "got {got}, rocket equation says {expected}");
}

#[test]
fn moon_drop_from_100_m_matches_free_fall() {
    let specs = lander();
    let body = CelestialBody::moon();
    let g = body.surface_gravity();
    let mut s = CraftState::on_surface(&body, -89.9, 0.0);
    s.pos = s.pos.normalize_or_zero() * (body.radius_m + 100.0);
    s.vel = Vec3::ZERO;
    s.landed = false;
    let forces = ForceToggles { j2: false, ..Default::default() };
    let off = Controls { throttle: 0.0, pitch_deg: 0.0 };
    let dt = 0.001;
    while !s.landed {
        advance(&Rk4, &mut s, &specs, &body, off, forces, dt);
    }
    let expected_t = (2.0 * 100.0 / g).sqrt(); // h = g t^2 / 2
    let expected_v = (2.0 * g * 100.0).sqrt(); // v^2 = 2 g h
    assert!((s.time_s - expected_t).abs() < 0.01, "fell in {} s, expected {expected_t}", s.time_s);
    assert!((s.last_impact_speed - expected_v).abs() < 0.05, "hit at {} m/s, expected {expected_v}", s.last_impact_speed);
}

#[test]
fn rk4_keeps_a_lunar_orbit_far_better_than_euler() {
    let specs = lander();
    let body = CelestialBody::moon();
    let r = body.radius_m + 100_000.0;
    let v = orbit::circular_speed(body.mu, r);
    let start = CraftState {
        pos: Vec3::new(r, 0.0, 0.0), vel: Vec3::new(0.0, v, 0.0), fuel_kg: 0.0,
        time_s: 0.0, landed: false, last_impact_speed: 0.0,
    };
    let coast = Controls { throttle: 0.0, pitch_deg: 0.0 };
    let gravity_only = ForceToggles { gravity: true, thrust: false, drag: false, j2: false };
    let period = orbit::period(body.mu, r);
    let steps = 1_000;
    let dt = period / steps as f64;
    let e0 = orbit::specific_energy(body.mu, start.pos, start.vel);

    let mut errors = vec![];
    for integrator in [&Rk4 as &dyn Integrator, &SemiImplicitEuler] {
        let mut s = start;
        for _ in 0..steps {
            advance(integrator, &mut s, &specs, &body, coast, gravity_only, dt);
        }
        // After exactly one orbit it should be back where it started.
        errors.push((s.pos - start.pos).length());
        let e = orbit::specific_energy(body.mu, s.pos, s.vel);
        if integrator.name() == "Runge-Kutta 4" {
            assert!(((e - e0) / e0).abs() < 1e-8, "RK4 energy drifted");
        }
    }
    assert!(errors[0] < 5.0, "RK4 ended {} m from its start", errors[0]);
    assert!(errors[0] * 100.0 < errors[1], "RK4 {} m vs Euler {} m", errors[0], errors[1]);
}

#[test]
fn pitch_still_works_at_the_south_pole() {
    let specs = lander();
    let body = CelestialBody::moon();
    let mut s = CraftState::on_surface(&body, -90.0, 1_000.0);
    let tilted = Controls { throttle: 1.0, pitch_deg: 30.0 };
    for _ in 0..100 {
        advance(&Rk4, &mut s, &specs, &body, tilted, ForceToggles::default(), 0.1);
    }
    let up = s.pos.normalize_or_zero();
    let sideways = s.vel - up * s.vel.dot(up);
    assert!(sideways.length() > 10.0, "a 30 degree pitch should give sideways speed");
}

#[test]
fn lander_can_lift_off_the_moon_but_not_earth() {
    let specs = lander();
    let moon = CelestialBody::moon();
    let earth = CelestialBody::earth();
    assert!(specs.max_thrust_n > specs.liftoff_thrust_needed(2_350.0, &moon, 1.2));
    assert!(specs.max_thrust_n < specs.liftoff_thrust_needed(2_350.0, &earth, 1.0));
}

#[test]
fn earth_to_moon_numbers_are_textbook() {
    let earth = CelestialBody::earth();
    let r1 = earth.radius_m + 200_000.0;
    let r2 = astra_core::constants::EARTH_MOON_DISTANCE;
    let h = orbit::hohmann(earth.mu, r1, r2);
    // Trans-lunar injection from low Earth orbit is about 3.1 km/s and takes about 5 days.
    assert!((h.dv1 - 3_130.0).abs() < 50.0, "dv1 = {}", h.dv1);
    assert!((h.transfer_time_s / 86_400.0 - 5.0).abs() < 0.3);
    let phase = orbit::hohmann_phase_angle_deg(earth.mu, r1, r2);
    assert!((phase - 114.0).abs() < 2.0, "phase angle = {phase}");
    // Radio delay to the Moon is about 1.28 s each way.
    assert!((orbit::light_time_s(r2) - 1.282).abs() < 0.001);
}

#[test]
fn j2_swings_the_orbit_at_the_rate_the_formula_predicts() {
    // ISS-like orbit: 400 km up, tilted 51.6 degrees, starting at the node (+x).
    // With J2 on, the node should drift west about 5 degrees a day. This checks
    // that the J2 force in body.rs (with the equatorial reference radius) and
    // the RK4 stepper agree with the textbook formula in orbit.rs.
    use astra_core::constants::{EARTH_EQUATORIAL_RADIUS, EARTH_J2};
    let specs = lander();
    let body = CelestialBody::earth();
    let a = EARTH_EQUATORIAL_RADIUS + 400_000.0;
    let incl = 51.6_f64.to_radians();
    let v = orbit::circular_speed(body.mu, a);
    let mut s = CraftState {
        pos: Vec3::new(a, 0.0, 0.0), vel: Vec3::new(0.0, v * incl.cos(), v * incl.sin()),
        fuel_kg: 0.0, time_s: 0.0, landed: false, last_impact_speed: 0.0,
    };
    let forces = ForceToggles { gravity: true, thrust: false, drag: false, j2: true };
    let off = Controls { throttle: 0.0, pitch_deg: 0.0 };
    let dt = 10.0;
    // Read the node each time the craft crosses the equator going north, so
    // every reading is taken at the same point in the orbit. That cancels the
    // small wobble J2 adds within each orbit.
    let mut last = (0.0, 0.0);
    while s.time_s < 86_400.0 {
        let z_before = s.pos.z;
        advance(&Rk4, &mut s, &specs, &body, off, forces, dt);
        if z_before < 0.0 && s.pos.z >= 0.0 {
            last = (s.time_s, orbit::node_longitude_rad(s.pos, s.vel));
        }
    }
    let (t, node) = last;
    let predicted = orbit::j2_nodal_rate_rad_s(body.mu, EARTH_J2, EARTH_EQUATORIAL_RADIUS, a, 0.0, incl) * t;
    assert!(predicted < 0.0);
    let err = (node - predicted).abs() / predicted.abs();
    assert!(err < 0.03, "node moved {:.3} deg, formula says {:.3} deg", node.to_degrees(), predicted.to_degrees());
    assert!(!s.landed);
}
