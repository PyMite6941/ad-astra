use crate::environment::CelestialBody;
use crate::mesh_loader::AeroMesh;
use glam::DVec3;

#[derive(Clone, Debug)]
pub struct VehicleSpecs {
    pub dry_mass_kg: f64,
    pub max_thrust_n: f64,
    pub isp_s: f64,
    pub mesh: AeroMesh,
}

impl VehicleSpecs {
    pub fn min_liftoff_thrust(&self, fuel_mass_kg: f64, body: &CelestialBody) -> f64 {
        let surface_g = body.mu / body.radius_m.powi(2);
        (self.dry_mass_kg + fuel_mass_kg) * surface_g * 1.2
    }

    pub fn mass_flow_rate(&self) -> f64 {
        const G0: f64 = 9.80665;
        self.max_thrust_n / (self.isp_s * G0)
    }
}

/// Dynamic state of a craft (cloned for each parallel solver track)
#[derive(Clone, Debug)]
pub struct CraftState {
    pub pos_m: DVec3,
    pub vel_m_s: DVec3,
    pub fuel_mass_kg: f64,
    pub dry_mass_kg: f64,
    pub throttle: f64,
    pub pitch_deg: f64,
    pub time_s: f64,
}

impl CraftState {
    pub fn total_mass(&self) -> f64 {
        self.dry_mass_kg + self.fuel_mass_kg
    }
}

/// TRAIT 1: Individual physical forces (stack as many as you want)
pub trait ForceModel: Send + Sync {
    fn name(&self) -> &str;
    fn compute_force(&self, state: &CraftState, specs: &VehicleSpecs, body: &CelestialBody) -> DVec3;
}

/// TRAIT 2: Numerical integration methods (run side-by-side to compare accuracy)
pub trait IntegratorMethod: Send + Sync {
    fn name(&self) -> &str;
    fn step(
        &self,
        state: &mut CraftState,
        specs: &VehicleSpecs,
        body: &CelestialBody,
        forces: &[&dyn ForceModel],
        dt: f64,
    );
}

// ========================
// IMPLEMENTED FORCE MODELS
// ========================

pub struct PointMassGravity;
impl ForceModel for PointMassGravity {
    fn name(&self) -> &str {
        "Inverse-Square Gravity"
    }
    fn compute_force(&self, state: &CraftState, _specs: &VehicleSpecs, body: &CelestialBody) -> DVec3 {
        body.gravity_at(state.pos_m) * state.total_mass()
    }
}

pub struct AtmosphericDrag;
impl ForceModel for AtmosphericDrag {
    fn name(&self) -> &str {
        "Aerodynamic Drag"
    }
    fn compute_force(&self, state: &CraftState, specs: &VehicleSpecs, body: &CelestialBody) -> DVec3 {
        let alt = state.pos_m.length() - body.radius_m;
        let rho = body.air_density(alt);
        if rho <= 0.0 {
            return DVec3::ZERO;
        }
        let atm_vel = DVec3::new(-state.pos_m.y, state.pos_m.x, 0.0) * body.rotation_rate_rad_s;
        let rel_vel = state.vel_m_s - atm_vel;
        specs.mesh.compute_drag(rel_vel, rho)
    }
}

pub struct EngineThrust;
impl ForceModel for EngineThrust {
    fn name(&self) -> &str {
        "Main Engine Thrust"
    }
    fn compute_force(&self, state: &CraftState, specs: &VehicleSpecs, _body: &CelestialBody) -> DVec3 {
        if state.fuel_mass_kg <= 0.0 || state.throttle <= 0.0 {
            return DVec3::ZERO;
        }
        let up = state.pos_m.normalize();
        let east = DVec3::new(-up.y, up.x, 0.0).normalize();
        let pitch = state.pitch_deg.to_radians();
        let dir = (up * pitch.cos() + east * pitch.sin()).normalize();
        dir * (specs.max_thrust_n * state.throttle.clamp(0.0, 1.0))
    }
}

pub struct EarthJ2Perturbation;
impl ForceModel for EarthJ2Perturbation {
    fn name(&self) -> &str {
        "Earth J2 Oblateness"
    }
    fn compute_force(&self, state: &CraftState, _specs: &VehicleSpecs, body: &CelestialBody) -> DVec3 {
        if body.name != "Earth" {
            return DVec3::ZERO;
        }
        let j2 = 1.082_63e-3;
        let r = state.pos_m.length();
        if r == 0.0 {
            return DVec3::ZERO;
        }
        let z2 = state.pos_m.z.powi(2);
        let r2 = r.powi(2);
        let factor = (1.5 * j2 * body.mu * body.radius_m.powi(2)) / r.powi(5);
        DVec3::new(
            factor * state.pos_m.x * (5.0 * z2 / r2 - 1.0),
            factor * state.pos_m.y * (5.0 * z2 / r2 - 1.0),
            factor * state.pos_m.z * (5.0 * z2 / r2 - 3.0),
        ) * state.total_mass()
    }
}

// TODO (Rust Practice): Create a `SolarRadiationPressure` struct here,
// implement `ForceModel` for it, and add it to `SimulationRunner::new()`!

// ===========================
// IMPLEMENTED SOLVER METHODS
// ===========================

pub struct EulerSolver;
impl IntegratorMethod for EulerSolver {
    fn name(&self) -> &str {
        "Semi-Implicit Euler"
    }
    fn step(
        &self,
        state: &mut CraftState,
        specs: &VehicleSpecs,
        body: &CelestialBody,
        forces: &[&dyn ForceModel],
        dt: f64,
    ) {
        let total_force: DVec3 = forces.iter().map(|f| f.compute_force(state, specs, body)).sum();
        let accel = total_force / state.total_mass();
        state.vel_m_s += accel * dt;
        state.pos_m += state.vel_m_s * dt;
        consume_fuel(state, specs, dt);
    }
}

pub struct Rk4Solver;
impl IntegratorMethod for Rk4Solver {
    fn name(&self) -> &str {
        "Runge-Kutta 4 (RK4)"
    }
    fn step(
        &self,
        state: &mut CraftState,
        specs: &VehicleSpecs,
        body: &CelestialBody,
        forces: &[&dyn ForceModel],
        dt: f64,
    ) {
        let eval_accel = |s: &CraftState| -> DVec3 {
            let f: DVec3 = forces.iter().map(|m| m.compute_force(s, specs, body)).sum();
            f / s.total_mass()
        };

        let k1_v = eval_accel(state);
        let k1_p = state.vel_m_s;

        let mut s2 = state.clone();
        s2.pos_m += k1_p * (0.5 * dt);
        s2.vel_m_s += k1_v * (0.5 * dt);
        let k2_v = eval_accel(&s2);
        let k2_p = s2.vel_m_s;

        let mut s3 = state.clone();
        s3.pos_m += k2_p * (0.5 * dt);
        s3.vel_m_s += k2_v * (0.5 * dt);
        let k3_v = eval_accel(&s3);
        let k3_p = s3.vel_m_s;

        let mut s4 = state.clone();
        s4.pos_m += k3_p * dt;
        s4.vel_m_s += k3_v * dt;
        let k4_v = eval_accel(&s4);
        let k4_p = s4.vel_m_s;

        state.pos_m += (dt / 6.0) * (k1_p + 2.0 * k2_p + 2.0 * k3_p + k4_p);
        state.vel_m_s += (dt / 6.0) * (k1_v + 2.0 * k2_v + 2.0 * k3_v + k4_v);
        consume_fuel(state, specs, dt);
    }
}

fn consume_fuel(state: &mut CraftState, specs: &VehicleSpecs, dt: f64) {
    if state.fuel_mass_kg > 0.0 && state.throttle > 0.0 {
        let burned = specs.mass_flow_rate() * state.throttle.clamp(0.0, 1.0) * dt;
        state.fuel_mass_kg = (state.fuel_mass_kg - burned).max(0.0);
    }
    state.time_s += dt;
}

/// Manages multiple active force models and parallel solver tracks
pub struct SimulationRunner {
    pub force_models: Vec<(bool, Box<dyn ForceModel>)>,
    pub tracks: Vec<(Box<dyn IntegratorMethod>, CraftState)>,
}

impl SimulationRunner {
    pub fn new(initial_state: CraftState) -> Self {
        Self {
            force_models: vec![
                (true, Box::new(PointMassGravity)),
                (true, Box::new(EngineThrust)),
                (true, Box::new(AtmosphericDrag)),
                (true, Box::new(EarthJ2Perturbation)),
            ],
            tracks: vec![
                (Box::new(Rk4Solver), initial_state.clone()),
                (Box::new(EulerSolver), initial_state),
            ],
        }
    }

    pub fn step_all(&mut self, specs: &VehicleSpecs, body: &CelestialBody, dt: f64) {
        // Collect references to all enabled force models (zero heap allocation!)
        let active: Vec<&dyn ForceModel> = self
            .force_models
            .iter()
            .filter(|(enabled, _)| *enabled)
            .map(|(_, model)| model.as_ref())
            .collect();

        for (solver, state) in &mut self.tracks {
            solver.step(state, specs, body, &active, dt);

            // Ground collision clamp
            if state.pos_m.length() < body.radius_m {
                state.pos_m = state.pos_m.normalize() * body.radius_m;
                state.vel_m_s = DVec3::ZERO;
            }
        }
    }
}

pub fn optimal_lunar_phase_angle_deg(parking_orbit_alt_m: f64) -> f64 {
    let earth = CelestialBody::earth();
    let r1 = earth.radius_m + parking_orbit_alt_m;
    let r2 = 384_400_000.0;
    let a_trans = 0.5 * (r1 + r2);
    let t_trans = std::f64::consts::PI * (a_trans.powi(3) / earth.mu).sqrt();
    let omega_moon = (earth.mu / r2.powi(3)).sqrt();
    (std::f64::consts::PI - (omega_moon * t_trans)).to_degrees()
}