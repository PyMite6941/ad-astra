//! Run with: cargo run -p astra-core --example liftoff
//! Lifts a small lander off the lunar south pole and shows RK4 vs Euler drift.
use astra_core::body::CelestialBody;
use astra_core::rocket::*;

fn main() {
    let body = CelestialBody::moon();
    let specs = VehicleSpecs { dry_mass_kg: 2_000.0, max_thrust_n: 16_000.0, isp_s: 311.0, drag_coefficient: 0.6, frontal_area_m2: 10.0 };
    let start = CraftState::on_surface(&body, -89.5, 2_350.0);
    let mut sim = Simulation::new(specs.clone(), body.clone(), start);
    sim.controls = Controls { throttle: 1.0, pitch_deg: 0.0 };

    println!("ideal delta-v: {:.0} m/s, lunar orbit needs about 1,700 m/s", specs.delta_v(2_350.0));
    println!("{:>6} {:>10} {:>10} {:>9} {:>10}", "t (s)", "alt (km)", "speed m/s", "fuel kg", "drift (m)");
    let dt = 0.5;
    for i in 0..=1_200 {
        let t = i as f64 * dt;
        // Simple gravity turn: tip over slowly after 10 s.
        sim.controls.pitch_deg = ((t - 10.0) * 0.5).clamp(0.0, 85.0);
        if i % 100 == 0 {
            let (_, rk4) = &sim.tracks[0];
            println!(
                "{:>6.0} {:>10.2} {:>10.1} {:>9.1} {:>10.3}",
                t, rk4.altitude(&body) / 1000.0, rk4.vel.length(), rk4.fuel_kg, sim.drift_m()
            );
        }
        sim.step_all(dt);
    }
}
