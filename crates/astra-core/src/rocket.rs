//! A rocket: thrust, fuel, gravity, drag, and two ways to step it through time.
//!
//! Changes from the first version of ad-astra (commit 526aac3), to make it
//! more realistic:
//! 1. Fuel mass is part of the state that RK4 integrates. Before, mass stayed
//!    fixed during a step and fuel was taken off afterwards, so RK4's four
//!    sub-steps all used the wrong mass.
//! 2. When the tank runs dry in the middle of a step, the step is split at the
//!    exact burnout moment. Before, the engine kept full thrust for the whole
//!    step. With this fix the final speed matches the rocket equation.
//! 3. Landing keeps the craft moving with the ground (the body spins) instead
//!    of freezing it, and records how hard it hit.
//! 4. "East" still works at the poles, where the base is. Before, the east
//!    direction was zero at the poles, so thrust pointed straight up whatever
//!    the pitch was.

use crate::body::CelestialBody;
use crate::constants::G0;
use crate::vec3::Vec3;

/// Fixed facts about the vehicle.
#[derive(Clone, Debug)]
pub struct VehicleSpecs {
    pub dry_mass_kg: f64,
    pub max_thrust_n: f64,
    /// Specific impulse in seconds. Higher means less fuel for the same push.
    pub isp_s: f64,
    /// Drag coefficient (about 0.5 to 0.8 for a rocket body).
    pub drag_coefficient: f64,
    /// Area facing the air flow in m^2.
    pub frontal_area_m2: f64,
}

impl VehicleSpecs {
    /// Exhaust speed in m/s: v_e = Isp * g0.
    pub fn exhaust_velocity(&self) -> f64 {
        self.isp_s * G0
    }

    /// Fuel burned per second at full throttle (kg/s): mdot = F / v_e.
    pub fn max_mass_flow(&self) -> f64 {
        self.max_thrust_n / self.exhaust_velocity()
    }

    /// Ideal speed change from burning `fuel_kg` (Tsiolkovsky rocket equation):
    /// dv = v_e * ln(m_start / m_end).
    pub fn delta_v(&self, fuel_kg: f64) -> f64 {
        self.exhaust_velocity() * ((self.dry_mass_kg + fuel_kg) / self.dry_mass_kg).ln()
    }

    /// Thrust needed to lift off with a thrust-to-weight ratio of `twr`.
    pub fn liftoff_thrust_needed(&self, fuel_kg: f64, body: &CelestialBody, twr: f64) -> f64 {
        (self.dry_mass_kg + fuel_kg) * body.surface_gravity() * twr
    }
}

/// What the pilot sets. Kept constant during one step.
#[derive(Clone, Copy, Debug)]
pub struct Controls {
    /// 0 = off, 1 = full thrust.
    pub throttle: f64,
    /// Tilt from straight up toward east, in degrees (0 = vertical, 90 = flat).
    pub pitch_deg: f64,
}

/// Which forces are switched on.
#[derive(Clone, Copy, Debug)]
pub struct ForceToggles {
    pub gravity: bool,
    pub thrust: bool,
    pub drag: bool,
    pub j2: bool,
}

impl Default for ForceToggles {
    fn default() -> Self {
        Self { gravity: true, thrust: true, drag: true, j2: true }
    }
}

/// Everything that changes over time.
#[derive(Clone, Copy, Debug)]
pub struct CraftState {
    /// Position from the body's centre in m.
    pub pos: Vec3,
    pub vel: Vec3,
    pub fuel_kg: f64,
    pub time_s: f64,
    /// True while resting on the surface.
    pub landed: bool,
    /// Speed relative to the ground at the last touchdown (m/s).
    pub last_impact_speed: f64,
}

impl CraftState {
    /// A craft sitting on the surface at a latitude (degrees, -90 = south pole).
    pub fn on_surface(body: &CelestialBody, latitude_deg: f64, fuel_kg: f64) -> Self {
        let lat = latitude_deg.to_radians();
        let pos = Vec3::new(lat.cos(), 0.0, lat.sin()) * body.radius_m;
        Self {
            pos,
            vel: body.air_velocity_at(pos), // moving with the spinning ground
            fuel_kg,
            time_s: 0.0,
            landed: true,
            last_impact_speed: 0.0,
        }
    }

    pub fn altitude(&self, body: &CelestialBody) -> f64 {
        self.pos.length() - body.radius_m
    }
}

/// How fast each part of the state is changing right now.
#[derive(Clone, Copy, Debug)]
pub struct Derivative {
    pub dpos: Vec3, // = velocity
    pub dvel: Vec3, // = acceleration
    pub dfuel: f64, // = minus the fuel flow
}

/// Local "east" for a position. At the poles every direction is south (or
/// north), so we pick the x axis to keep the pitch control working.
pub fn local_east(up: Vec3) -> Vec3 {
    let east = Vec3::Z.cross(up);
    if east.length() < 1e-9 { Vec3::X } else { east.normalize_or_zero() }
}

/// Newton's second law with changing mass: a = F_total / m.
/// The engine is lit when there is fuel.
pub fn derivative(
    s: &CraftState,
    specs: &VehicleSpecs,
    body: &CelestialBody,
    controls: Controls,
    forces: ForceToggles,
) -> Derivative {
    derivative_with_engine(s, specs, body, controls, forces, s.fuel_kg > 0.0)
}

/// Same as [`derivative`], but the caller says whether the engine is lit.
/// `advance` decides this once per step. Otherwise RK4's last sample, taken
/// right at burnout, would see an empty tank and leave thrust out.
pub fn derivative_with_engine(
    s: &CraftState,
    specs: &VehicleSpecs,
    body: &CelestialBody,
    controls: Controls,
    forces: ForceToggles,
    engine_lit: bool,
) -> Derivative {
    let mass = specs.dry_mass_kg + s.fuel_kg.max(0.0);
    let mut accel = Vec3::ZERO;
    let mut dfuel = 0.0;

    if forces.gravity {
        accel += body.gravity_at(s.pos);
    }
    if forces.j2 {
        accel += body.j2_acceleration_at(s.pos);
    }
    let throttle = controls.throttle.clamp(0.0, 1.0);
    if forces.thrust && throttle > 0.0 && engine_lit {
        let up = s.pos.normalize_or_zero();
        let pitch = controls.pitch_deg.to_radians();
        let dir = (up * pitch.cos() + local_east(up) * pitch.sin()).normalize_or_zero();
        accel += dir * (specs.max_thrust_n * throttle / mass);
        dfuel = -specs.max_mass_flow() * throttle;
    }
    if forces.drag {
        let rho = body.air_density(s.altitude(body));
        if rho > 0.0 {
            // Drag pushes against motion through the air: F = 1/2 rho v^2 Cd A.
            let v_air = s.vel - body.air_velocity_at(s.pos);
            let speed = v_air.length();
            let f = 0.5 * rho * speed * speed * specs.drag_coefficient * specs.frontal_area_m2;
            accel += -v_air.normalize_or_zero() * (f / mass);
        }
    }
    Derivative { dpos: s.vel, dvel: accel, dfuel }
}

/// A way of stepping the state forward by `dt` seconds.
pub trait Integrator {
    fn name(&self) -> &str;
    fn step(&self, s: &mut CraftState, f: &dyn Fn(&CraftState) -> Derivative, dt: f64);
}

/// Semi-implicit Euler: update speed first, then position with the new speed.
/// Cheap, and keeps orbits from spiralling out the way plain Euler does,
/// but it is only first-order accurate.
pub struct SemiImplicitEuler;
impl Integrator for SemiImplicitEuler {
    fn name(&self) -> &str { "Semi-implicit Euler" }
    fn step(&self, s: &mut CraftState, f: &dyn Fn(&CraftState) -> Derivative, dt: f64) {
        let d = f(s);
        s.vel += d.dvel * dt;
        s.pos += s.vel * dt;
        s.fuel_kg += d.dfuel * dt;
        s.time_s += dt;
    }
}

/// Classic 4th-order Runge-Kutta. Samples the slope four times per step.
/// Halving dt makes its error about 16 times smaller.
pub struct Rk4;
impl Integrator for Rk4 {
    fn name(&self) -> &str { "Runge-Kutta 4" }
    fn step(&self, s: &mut CraftState, f: &dyn Fn(&CraftState) -> Derivative, dt: f64) {
        let shifted = |d: &Derivative, h: f64| {
            let mut t = *s;
            t.pos += d.dpos * h;
            t.vel += d.dvel * h;
            t.fuel_kg += d.dfuel * h; // mass changes inside the step too
            t.time_s += h;
            t
        };
        let k1 = f(s);
        let k2 = f(&shifted(&k1, 0.5 * dt));
        let k3 = f(&shifted(&k2, 0.5 * dt));
        let k4 = f(&shifted(&k3, dt));
        s.pos += (k1.dpos + 2.0 * k2.dpos + 2.0 * k3.dpos + k4.dpos) * (dt / 6.0);
        s.vel += (k1.dvel + 2.0 * k2.dvel + 2.0 * k3.dvel + k4.dvel) * (dt / 6.0);
        s.fuel_kg += (k1.dfuel + 2.0 * k2.dfuel + 2.0 * k3.dfuel + k4.dfuel) * (dt / 6.0);
        s.time_s += dt;
    }
}

/// Steps one craft, handling burnout and touchdown.
pub fn advance(
    integrator: &dyn Integrator,
    s: &mut CraftState,
    specs: &VehicleSpecs,
    body: &CelestialBody,
    controls: Controls,
    forces: ForceToggles,
    dt: f64,
) {
    let burning = |st: &CraftState| derivative_with_engine(st, specs, body, controls, forces, true);
    let coasting = |st: &CraftState| derivative_with_engine(st, specs, body, controls, forces, false);
    let lit = s.fuel_kg > 0.0;

    // Split the step at burnout so the engine stops exactly when the tank is empty.
    let flow = -burning(s).dfuel;
    if lit && flow > 0.0 && s.fuel_kg - flow * dt < 0.0 {
        let t_burn = s.fuel_kg / flow;
        integrator.step(s, &burning, t_burn);
        s.fuel_kg = 0.0;
        integrator.step(s, &coasting, dt - t_burn);
    } else if lit {
        integrator.step(s, &burning, dt);
    } else {
        integrator.step(s, &coasting, dt);
    }
    s.fuel_kg = s.fuel_kg.max(0.0);

    // Touchdown: stop at the surface and move with the ground from then on.
    let r = s.pos.length();
    if r < body.radius_m {
        let ground_vel = body.air_velocity_at(s.pos);
        if !s.landed {
            s.last_impact_speed = (s.vel - ground_vel).length();
        }
        s.pos = s.pos.normalize_or_zero() * body.radius_m;
        s.vel = ground_vel;
        s.landed = true;
    } else if r > body.radius_m + 0.01 {
        s.landed = false;
    }
}

/// Runs the same flight with several integrators side by side, like the
/// original `SimulationRunner`, so you can see how far apart they drift.
pub struct Simulation {
    pub specs: VehicleSpecs,
    pub body: CelestialBody,
    pub controls: Controls,
    pub forces: ForceToggles,
    pub tracks: Vec<(Box<dyn Integrator>, CraftState)>,
}

impl Simulation {
    pub fn new(specs: VehicleSpecs, body: CelestialBody, start: CraftState) -> Self {
        Self {
            specs,
            body,
            controls: Controls { throttle: 0.0, pitch_deg: 0.0 },
            forces: ForceToggles::default(),
            tracks: vec![(Box::new(Rk4), start), (Box::new(SemiImplicitEuler), start)],
        }
    }

    pub fn step_all(&mut self, dt: f64) {
        for (integrator, state) in &mut self.tracks {
            advance(integrator.as_ref(), state, &self.specs, &self.body, self.controls, self.forces, dt);
        }
    }

    /// Distance between the first two tracks (RK4 and Euler) in metres.
    pub fn drift_m(&self) -> f64 {
        match self.tracks.as_slice() {
            [(_, a), (_, b), ..] => (a.pos - b.pos).length(),
            _ => 0.0,
        }
    }
}
