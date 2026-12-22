//! Flight simulation for spaceships AND satellites (they share one force model;
//! a satellite is just a craft that usually starts in orbit and rarely thrusts).
//!
//! FRAME: centred on the craft's central body, axes parallel to ecliptic J2000,
//! not rotating. The craft is a point mass with an attitude (the direction its
//! builder +Y axis — nose / thrust axis — points).
//!
//! FORCES (each can be switched off in `ForceToggles`):
//!   gravity        F = −m·μ·r/|r|³                         (central body)
//!   third body     F = m·μ₃·[(r₃−r)/|r₃−r|³ − r₃/|r₃|³]    (Sun, and the Moon/Earth pair)
//!   thrust         F = ṁ·Isp(p)·g₀ along the nose,  ṁ = throttle·Σ F_vac/(Isp_vac·g₀)
//!                  Isp(p) = Isp_vac − (Isp_vac − Isp_sl)·p/101 325 Pa
//!   drag           F = −½·ρ·Cd·A·|v_rel|·v_rel             (v_rel = velocity through the air)
//!   aero normal    |F| = q·A·C_Nα·|sin α cos α|, ⟂ to the nose, opposing the cross-flow
//!                  (slender-body theory, C_Nα = 2 per radian; q = ½ρ|v_rel|²)
//!   ground normal  while resting on the surface: whatever push is needed to stop
//!                  the craft sinking: N = −(F_other·û) − m·ω²·R·cos²(lat)
//!                  (û = local up; the second term is the centripetal need of a
//!                  point riding the spinning surface). Lift-off when N would be < 0.
//!
//! ASSUMPTIONS: attitude changes instantly (no rotational dynamics);
//! exponential atmosphere; no Mach-dependent Cd; touchdown faster than
//! `CRASH_SPEED` is a crash.

use super::bodies::{BodyId, body};
use super::design::{Design, DesignKind};
use super::environment::{self, air_density, air_pressure, airspeed_vector};
use super::ephemeris;
use super::life_support::{CREW_FOOD_KG_DAY, CREW_O2_KG_DAY, CREW_WATER_KG_DAY};
use super::orbit::{self, Elements, Rate, State, point_gravity, rk4_step, third_body_gravity};
use super::power::{Battery, constant_sources_w, panel_in_space};
use super::resources::{Resource, Store};
use super::structure::{Part, PartFunction, Shape};
use super::units::{G0, SECONDS_PER_DAY};
use bevy::math::{DQuat, DVec3};
use std::collections::VecDeque;

pub const CRASH_SPEED: f64 = 12.0;
const SEA_LEVEL_PA: f64 = 101_325.0;
const CN_ALPHA: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ForceToggles {
    pub gravity: bool,
    pub third_body: bool,
    pub thrust: bool,
    pub drag: bool,
    pub aero_normal: bool,
}

impl Default for ForceToggles {
    fn default() -> Self {
        ForceToggles { gravity: true, third_body: true, thrust: true, drag: true, aero_normal: true }
    }
}

/// Where a craft starts.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Placement {
    /// On the ground at planetocentric latitude/longitude (degrees).
    Surface { body: BodyId, lat_deg: f64, lon_deg: f64 },
    /// In orbit: altitudes (km) above the mean radius, angles (degrees) relative
    /// to the body's equator.
    Orbit { body: BodyId, periapsis_km: f64, apoapsis_km: f64, inclination_deg: f64, raan_deg: f64, arg_periapsis_deg: f64, true_anomaly_deg: f64 },
}

impl Placement {
    pub fn body(&self) -> BodyId {
        match *self {
            Placement::Surface { body, .. } | Placement::Orbit { body, .. } => body,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BurnDir {
    Prograde,
    Retrograde,
    RadialOut,
    RadialIn,
    Normal,
    AntiNormal,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum AscentPhase {
    Vertical,
    Turn,
    Coast,
    Circularize,
}

/// What the autopilot is doing. Every program only sets throttle + attitude;
/// physics is the same for all.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Program {
    /// Engines off, nose prograde.
    Idle,
    /// Pitch above the local horizon and compass heading (90° = east), degrees.
    Manual { throttle: f64, pitch_deg: f64, heading_deg: f64 },
    /// Point in an orbital direction and burn until `dv_left` m/s has been delivered.
    Burn { dir: BurnDir, throttle: f64, dv_left: f64 },
    /// Launch to a circular orbit: vertical climb, pitch-over, coast to apoapsis, circularise.
    Ascent { target_alt_m: f64, heading_deg: f64, turn_start_m: f64, turn_end_m: f64, phase: AscentPhase },
    /// Satellite station-keeping: if altitude drops `tol_m` below target, burn prograde.
    StationKeep { target_alt_m: f64, tol_m: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FlightStatus {
    Landed,
    Flying,
    Crashed,
}

/// Every force acting this instant, newtons, frame vectors.
#[derive(Clone, Copy, Debug, Default)]
pub struct Forces {
    pub gravity: DVec3,
    pub third_body: DVec3,
    pub thrust: DVec3,
    pub drag: DVec3,
    pub aero_normal: DVec3,
    pub ground_normal: DVec3,
}

impl Forces {
    pub fn total(&self) -> DVec3 {
        self.gravity + self.third_body + self.thrust + self.drag + self.aero_normal + self.ground_normal
    }
}

#[derive(Clone, Debug, Default)]
pub struct Telemetry {
    pub altitude_m: f64,
    pub speed_m_s: f64,
    pub airspeed_m_s: f64,
    pub vertical_speed_m_s: f64,
    pub mass_kg: f64,
    pub forces: Forces,
    pub dynamic_pressure_pa: f64,
    pub air_density: f64,
    pub angle_of_attack_deg: f64,
    pub acceleration_g: f64,
    pub throttle: f64,
    pub mass_flow_kg_s: f64,
    pub isp_s: f64,
    pub elements: Elements,
    pub delta_v_left_m_s: f64,
    pub sun_irradiance: f64,
    pub uv_irradiance: f64,
    pub in_shadow: bool,
    pub power_generated_w: f64,
    pub power_load_w: f64,
}

/// Resource store tagged with the stage it belongs to.
#[derive(Clone, Debug)]
pub struct StageStore {
    pub stage: u32,
    pub part_id: u32,
    pub store: Store,
}

/// UV exposure of one exposed part.
#[derive(Clone, Debug)]
pub struct UvExposure {
    pub part_id: u32,
    pub name: String,
    pub material: &'static str,
    pub limit_mj_m2: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct CraftSim {
    pub id: u32,
    pub name: String,
    pub design: Design,
    pub body: BodyId,
    pub state: State,
    /// Unit vector of the nose / thrust axis in the frame.
    pub nose: DVec3,
    pub status: FlightStatus,
    /// Body-fixed lat/lon (rad) while landed.
    pub landed_at: Option<(f64, f64)>,
    pub program: Program,
    pub forces: ForceToggles,
    pub active_stage: u32,
    pub stores: Vec<StageStore>,
    pub battery: Battery,
    pub telemetry: Telemetry,
    /// Cumulative UV dose on a sun-facing surface, J/m².
    pub uv_dose_j_m2: f64,
    pub uv_parts: Vec<UvExposure>,
    pub age_s: f64,
    pub trail: VecDeque<DVec3>,
    trail_timer: f64,
    pub events: Vec<(f64, String)>,
}

/// Saved state of a craft (see [`CraftSim::snapshot`]). Vectors are [x, y, z] in
/// metres / metres per second, in the central body's non-rotating ecliptic frame.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CraftSnapshot {
    pub name: String,
    pub design: Design,
    pub body: BodyId,
    pub r: [f64; 3],
    pub v: [f64; 3],
    pub nose: [f64; 3],
    pub status: FlightStatus,
    pub landed_at: Option<(f64, f64)>,
    pub program: Program,
    pub forces: ForceToggles,
    pub active_stage: u32,
    /// (tank part id, resource, kg)
    pub stores: Vec<(u32, Resource, f64)>,
    pub battery_energy_j: f64,
    pub uv_dose_j_m2: f64,
    pub age_s: f64,
    #[serde(default)]
    pub events: Vec<(f64, String)>,
}

/// Engine parameters summed over the active stage.
#[derive(Clone, Copy, Debug, Default)]
struct EngineSet {
    f_vac: f64,
    mdot_max: f64,
    /// Thrust lost per pascal of outside pressure (from Isp_sl < Isp_vac).
    loss_per_pa: f64,
    min_throttle: f64,
    propellant: Option<Resource>,
}

fn sea_level_loss(f_vac: f64, isp_vac: f64, isp_sl: f64) -> f64 {
    // F(p) = ṁ·g₀·Isp(p),  Isp(p) = Isp_vac − (Isp_vac−Isp_sl)·p/p₀  ⇒  dF/dp = −F_vac(1−Isp_sl/Isp_vac)/p₀
    f_vac * (1.0 - isp_sl / isp_vac) / SEA_LEVEL_PA
}

impl CraftSim {
    pub fn new(id: u32, name: &str, design: Design, placement: Placement, t: f64) -> CraftSim {
        let body_id = placement.body();
        let b = body(body_id);
        let stores: Vec<StageStore> = design
            .parts
            .iter()
            .filter_map(|p| match p.function {
                PartFunction::Tank { resource, capacity_kg, min_kg, initial_kg } => Some(StageStore {
                    stage: p.stage,
                    part_id: p.id,
                    store: Store::new(resource, initial_kg, min_kg, capacity_kg),
                }),
                _ => None,
            })
            .collect();
        let active_stage = design.stages().first().copied().unwrap_or(0);
        let (state, status, landed_at, nose) = match placement {
            Placement::Surface { lat_deg, lon_deg, .. } => {
                let (lat, lon) = (lat_deg.to_radians(), lon_deg.to_radians());
                let up = ephemeris::orientation(body_id, t) * ephemeris::surface_unit_body_fixed(lat, lon);
                let r = up * b.radius_m;
                let v = ephemeris::spin_vector(body_id).cross(r);
                (State { r, v, m: 0.0 }, FlightStatus::Landed, Some((lat, lon)), up)
            }
            Placement::Orbit { periapsis_km, apoapsis_km, inclination_deg, raan_deg, arg_periapsis_deg, true_anomaly_deg, .. } => {
                let (r, v) = orbit::state_from_apsides(
                    b.mu,
                    b.radius_m + periapsis_km * 1000.0,
                    b.radius_m + apoapsis_km.max(periapsis_km) * 1000.0,
                    inclination_deg.to_radians(),
                    raan_deg.to_radians(),
                    arg_periapsis_deg.to_radians(),
                    true_anomaly_deg.to_radians(),
                    ephemeris::equatorial_basis(body_id),
                );
                (State { r, v, m: 0.0 }, FlightStatus::Flying, None, v.normalize())
            }
        };
        let uv_parts = design
            .parts
            .iter()
            .map(|p| UvExposure {
                part_id: p.id,
                name: p.name.clone(),
                material: p.material().name,
                limit_mj_m2: p.material().uv_limit_mj_m2,
            })
            .collect();
        let program = match (design.kind, status) {
            (DesignKind::Satellite, FlightStatus::Flying) => Program::Idle,
            _ => Program::Idle,
        };
        let battery = Battery::from_parts(&design.parts);
        let mut sim = CraftSim {
            id,
            name: name.into(),
            design,
            body: body_id,
            state,
            nose,
            status,
            landed_at,
            program,
            forces: ForceToggles::default(),
            active_stage,
            stores,
            battery,
            telemetry: Telemetry::default(),
            uv_dose_j_m2: 0.0,
            uv_parts,
            age_s: 0.0,
            trail: VecDeque::new(),
            trail_timer: 0.0,
            events: Vec::new(),
        };
        sim.state.m = sim.mass();
        sim.update_telemetry(t, 0.0);
        sim.log(t, format!("Placed: {}", placement_text(&placement)));
        sim
    }

    /// Everything needed to continue this flight on another machine.
    /// (Telemetry and the drawn trail are recomputed, not stored.)
    pub fn snapshot(&self) -> CraftSnapshot {
        CraftSnapshot {
            name: self.name.clone(),
            design: self.design.clone(),
            body: self.body,
            r: self.state.r.to_array(),
            v: self.state.v.to_array(),
            nose: self.nose.to_array(),
            status: self.status,
            landed_at: self.landed_at,
            program: self.program,
            forces: self.forces,
            active_stage: self.active_stage,
            stores: self.stores.iter().map(|s| (s.part_id, s.store.resource, s.store.amount_kg)).collect(),
            battery_energy_j: self.battery.energy_j,
            uv_dose_j_m2: self.uv_dose_j_m2,
            age_s: self.age_s,
            events: self.events.clone(),
        }
    }

    /// Rebuild a craft from a snapshot at sim time `t`.
    pub fn from_snapshot(id: u32, s: CraftSnapshot, t: f64) -> CraftSim {
        // Build normally (sets up stores, battery, UV parts from the design)...
        let place = Placement::Orbit {
            body: s.body,
            periapsis_km: 1000.0,
            apoapsis_km: 1000.0,
            inclination_deg: 0.0,
            raan_deg: 0.0,
            arg_periapsis_deg: 0.0,
            true_anomaly_deg: 0.0,
        };
        let mut c = CraftSim::new(id, &s.name, s.design, place, t);
        // ...then overwrite the dynamic state with the saved one.
        c.events = s.events;
        c.state.r = DVec3::from_array(s.r);
        c.state.v = DVec3::from_array(s.v);
        c.nose = DVec3::from_array(s.nose).try_normalize().unwrap_or(c.state.r.normalize_or_zero());
        c.status = s.status;
        c.landed_at = s.landed_at;
        c.program = s.program;
        c.forces = s.forces;
        c.active_stage = s.active_stage;
        for (part, res, kg) in s.stores {
            if let Some(st) = c.stores.iter_mut().find(|x| x.part_id == part && x.store.resource == res) {
                st.store.amount_kg = kg.clamp(0.0, st.store.max_kg);
            }
        }
        c.battery.energy_j = s.battery_energy_j.clamp(0.0, c.battery.capacity_j);
        c.uv_dose_j_m2 = s.uv_dose_j_m2;
        c.age_s = s.age_s;
        c.state.m = c.mass();
        c.update_telemetry(t, 0.0);
        c.log(t, "Imported from another device".into());
        c
    }

    fn log(&mut self, t: f64, msg: String) {
        self.events.push((t, msg));
        if self.events.len() > 200 {
            self.events.remove(0);
        }
    }

    /// Parts still attached (stages above the active one have been dropped).
    pub fn attached_parts(&self) -> impl Iterator<Item = &Part> {
        let s = self.active_stage;
        self.design.parts.iter().filter(move |p| p.stage <= s)
    }

    /// Current mass: dry mass of attached parts + what their tanks hold now.
    pub fn mass(&self) -> f64 {
        let dry: f64 = self.attached_parts().map(|p| p.structural_mass() + p.equipment_kg).sum();
        let wet: f64 = self.stores.iter().filter(|s| s.stage <= self.active_stage).map(|s| s.store.amount_kg).sum();
        dry + wet
    }

    /// Reference area for drag: the largest cross-section ⟂ to the nose among attached parts.
    pub fn reference_area(&self) -> f64 {
        self.attached_parts()
            .map(|p| {
                let bb = p.aabb();
                let (dx, dz) = (bb.max.x - bb.min.x, bb.max.z - bb.min.z);
                match p.shape {
                    Shape::Block | Shape::Wedge => dx * dz,
                    _ => std::f64::consts::PI * dx * dz / 4.0,
                }
            })
            .fold(0.0, f64::max)
    }

    fn engines(&self) -> EngineSet {
        let mut e = EngineSet::default();
        for p in self.design.parts.iter().filter(|p| p.stage == self.active_stage) {
            if let PartFunction::Engine { thrust_vac_n, isp_vac_s, isp_sl_s, min_throttle, propellant } = p.function {
                e.f_vac += thrust_vac_n;
                e.mdot_max += thrust_vac_n / (isp_vac_s * G0);
                e.loss_per_pa += sea_level_loss(thrust_vac_n, isp_vac_s, isp_sl_s);
                e.min_throttle = e.min_throttle.max(min_throttle);
                e.propellant = Some(propellant);
            }
        }
        e
    }

    fn propellant_available(&self, r: Resource, dt: f64) -> f64 {
        self.stores
            .iter()
            .filter(|s| s.stage == self.active_stage && s.store.resource == r)
            .map(|s| s.store.available(dt))
            .sum()
    }

    fn draw_propellant(&mut self, r: Resource, kg: f64, dt: f64) {
        let total = self.propellant_available(r, dt);
        if total <= 0.0 {
            return;
        }
        let stage = self.active_stage;
        for s in self.stores.iter_mut().filter(|s| s.stage == stage && s.store.resource == r) {
            let share = s.store.available(dt) / total;
            s.store.take(kg * share, dt);
        }
    }

    /// Ideal Δv left across all stages (Tsiolkovsky, vacuum Isp): Σ Isp·g₀·ln(m₀/m₁).
    pub fn delta_v_left(&self) -> f64 {
        let mut dv = 0.0;
        let mut stages = self.design.stages();
        stages.retain(|&s| s <= self.active_stage);
        for (k, &s) in stages.iter().enumerate() {
            // Mass with this stage and everything above it still attached.
            let parts_above = |p: &Part| p.stage <= s;
            let dry: f64 = self.design.parts.iter().filter(|p| parts_above(p)).map(|p| p.structural_mass() + p.equipment_kg).sum();
            let wet_all: f64 = self.stores.iter().filter(|x| x.stage <= s).map(|x| x.store.amount_kg).sum();
            let usable: f64 = self.stores.iter().filter(|x| x.stage == s).map(|x| x.store.available(f64::INFINITY)).sum();
            let (mut fv, mut md) = (0.0, 0.0);
            for p in self.design.parts.iter().filter(|p| p.stage == s) {
                if let PartFunction::Engine { thrust_vac_n, isp_vac_s, .. } = p.function {
                    fv += thrust_vac_n;
                    md += thrust_vac_n / (isp_vac_s * G0);
                }
            }
            if md > 0.0 && usable > 0.0 {
                let isp_g0 = fv / md;
                let m0 = dry + wet_all;
                dv += isp_g0 * (m0 / (m0 - usable)).ln();
            }
            let _ = k;
        }
        dv
    }

    fn local_frame(&self, r: DVec3) -> (DVec3, DVec3, DVec3) {
        let up = r.normalize();
        let pole = ephemeris::pole(self.body);
        let east = pole.cross(up).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
        let north = up.cross(east);
        (up, east, north)
    }

    /// Autopilot: decide throttle and nose direction for this instant.
    fn guidance(&mut self, t: f64) -> f64 {
        let b = body(self.body);
        let r = self.state.r;
        let v = self.state.v;
        let alt = r.length() - b.radius_m;
        let (up, east, north) = self.local_frame(r);
        let v_surf = airspeed_vector(self.body, r, v);
        let el = orbit::elements(b.mu, r, v, ephemeris::pole(self.body));
        let point = |pitch_deg: f64, heading_deg: f64| {
            let (p, h) = (pitch_deg.to_radians(), heading_deg.to_radians());
            (up * p.sin() + (north * h.cos() + east * h.sin()) * p.cos()).normalize()
        };
        let dir = |d: BurnDir| {
            let pro = v.try_normalize().unwrap_or(up);
            let normal = r.cross(v).try_normalize().unwrap_or(DVec3::Z);
            match d {
                BurnDir::Prograde => pro,
                BurnDir::Retrograde => -pro,
                BurnDir::RadialOut => up,
                BurnDir::RadialIn => -up,
                BurnDir::Normal => normal,
                BurnDir::AntiNormal => -normal,
            }
        };
        match self.program {
            Program::Idle => {
                if self.status == FlightStatus::Flying {
                    self.nose = v.try_normalize().unwrap_or(self.nose);
                }
                0.0
            }
            Program::Manual { throttle, pitch_deg, heading_deg } => {
                self.nose = point(pitch_deg, heading_deg);
                throttle
            }
            Program::Burn { dir: d, throttle, dv_left } => {
                self.nose = dir(d);
                if dv_left <= 0.0 {
                    self.program = Program::Idle;
                    self.log(t, "Burn complete".into());
                    0.0
                } else {
                    throttle
                }
            }
            Program::StationKeep { target_alt_m, tol_m } => {
                // Watch the orbit's mean altitude (semi-major axis − R): drag lowers it
                // slowly; a short prograde burn raises it back above the band.
                self.nose = dir(BurnDir::Prograde);
                let mean_alt = if el.is_bound() { el.a - b.radius_m } else { alt };
                if mean_alt < target_alt_m - tol_m { 1.0 } else { 0.0 }
            }
            Program::Ascent { target_alt_m, heading_deg, turn_start_m, turn_end_m, phase } => {
                let apo_alt = el.apoapsis_r.map(|a| a - b.radius_m).unwrap_or(f64::INFINITY);
                let peri_alt = el.periapsis_r - b.radius_m;
                let mut phase = phase;
                let mut throttle = 1.0;
                match phase {
                    AscentPhase::Vertical => {
                        self.nose = up;
                        if alt > turn_start_m {
                            phase = AscentPhase::Turn;
                            self.log(t, format!("Pitch-over at {:.1} km", alt / 1000.0));
                        }
                    }
                    AscentPhase::Turn => {
                        let f = ((alt - turn_start_m) / (turn_end_m - turn_start_m)).clamp(0.0, 1.0);
                        let scheduled = 90.0 * (1.0 - f.sqrt());
                        // Never pitch below the current flight-path angle by more than 5° (stay near zero angle of attack).
                        let fpa = v_surf.normalize_or_zero().dot(up).clamp(-1.0, 1.0).asin().to_degrees();
                        let pitch = scheduled.max(fpa - 5.0).max(0.0);
                        self.nose = point(pitch, heading_deg);
                        if apo_alt >= target_alt_m {
                            phase = AscentPhase::Coast;
                            throttle = 0.0;
                            self.log(t, format!("MECO: apoapsis {:.1} km", apo_alt / 1000.0));
                        }
                    }
                    AscentPhase::Coast => {
                        throttle = 0.0;
                        self.nose = dir(BurnDir::Prograde);
                        // Top up if drag pulled the apoapsis down while still in the air.
                        if apo_alt < target_alt_m * 0.99 && air_density(b, alt) > 1e-7 {
                            throttle = 1.0;
                        }
                        // Start circularising when time-to-apoapsis ≈ half the burn time.
                        let e = self.engines();
                        if let (Some(ra), true) = (el.apoapsis_r, e.f_vac > 0.0) {
                            let v_apo = el.h.length() / ra;
                            let dv = orbit::circular_speed(b.mu, ra) - v_apo;
                            let burn_t = self.state.m * dv / e.f_vac;
                            if time_to_apoapsis(&el, b.mu) <= burn_t / 2.0 || r.dot(v) < 0.0 {
                                phase = AscentPhase::Circularize;
                                self.log(t, format!("Circularisation burn, Δv {:.0} m/s", dv));
                            }
                        }
                    }
                    AscentPhase::Circularize => {
                        // Burn horizontally (prograde, flattened).
                        let h_dir = (v - up * v.dot(up)).normalize_or_zero();
                        self.nose = h_dir;
                        if peri_alt >= target_alt_m * 0.97 || el.e < 0.002 || (r.dot(v) < 0.0 && peri_alt > 0.0 && apo_alt > target_alt_m * 1.1) {
                            self.log(t, format!("Orbit reached: {:.0} × {:.0} km", peri_alt / 1000.0, apo_alt / 1000.0));
                            self.program = Program::Idle;
                            return 0.0;
                        }
                    }
                }
                if let Program::Ascent { phase: ref mut p, .. } = self.program {
                    *p = phase;
                }
                throttle
            }
        }
    }

    /// Forces on a trial state (used inside RK4) — pure function of (t, state, throttle, nose).
    fn forces_at(&self, t: f64, s: &State, throttle: f64, eng: &EngineSet) -> (Forces, f64, f64) {
        let b = body(self.body);
        let mut f = Forces::default();
        let alt = s.r.length() - b.radius_m;
        if self.forces.gravity {
            f.gravity = point_gravity(b.mu, s.r) * s.m;
        }
        if self.forces.third_body {
            for other in third_bodies(self.body) {
                let r3 = ephemeris::state_relative(other, self.body, t).pos;
                f.third_body += third_body_gravity(body(other).mu, r3, s.r) * s.m;
            }
        }
        let mut mdot = 0.0;
        if self.forces.thrust && throttle > 0.0 && eng.f_vac > 0.0 {
            let thr = throttle.clamp(eng.min_throttle, 1.0);
            let p = air_pressure(b, alt);
            let thrust = (eng.f_vac - eng.loss_per_pa * p).max(0.0) * thr;
            mdot = eng.mdot_max * thr;
            f.thrust = self.nose * thrust;
        }
        let rho = air_density(b, alt);
        if rho > 0.0 {
            let v_rel = airspeed_vector(self.body, s.r, s.v);
            let speed = v_rel.length();
            let q = 0.5 * rho * speed * speed;
            let area = self.reference_area();
            if self.forces.drag && speed > 0.0 {
                f.drag = -v_rel * (0.5 * rho * self.design.drag_coefficient * area * speed);
            }
            if self.forces.aero_normal && speed > 1e-3 {
                let cross = v_rel - self.nose * v_rel.dot(self.nose);
                if let Some(cdir) = cross.try_normalize() {
                    let cos_a = (v_rel.dot(self.nose) / speed).clamp(-1.0, 1.0);
                    let sin_a = (1.0 - cos_a * cos_a).sqrt();
                    f.aero_normal = -cdir * (q * area * CN_ALPHA * (sin_a * cos_a).abs());
                }
            }
        }
        (f, mdot, rho)
    }

    /// Advance by `dt` seconds of simulation time, using as many RK4 sub-steps as needed.
    pub fn step(&mut self, t0: f64, dt: f64) {
        if self.status == FlightStatus::Crashed || dt <= 0.0 {
            return;
        }
        let mut t = t0;
        let end = t0 + dt;
        let mut guard = 0;
        while t < end - 1e-9 && guard < 100_000 {
            guard += 1;
            let h = self.substep_size().min(end - t);
            let used = self.substep(t, h);
            t += used;
            self.age_s += used;
            if self.status == FlightStatus::Crashed {
                break;
            }
        }
        self.update_telemetry(t, dt);
    }

    fn substep_size(&self) -> f64 {
        let b = body(self.body);
        let r = self.state.r.length();
        let alt = r - b.radius_m;
        let thrusting = !matches!(self.program, Program::Idle) || self.status == FlightStatus::Landed;
        if thrusting || air_density(b, alt) > 1e-9 {
            0.5
        } else {
            // ~1/2000 of an orbital period at this radius, between 1 s and 600 s.
            (std::f64::consts::TAU * (r * r * r / b.mu).sqrt() / 2000.0).clamp(1.0, 600.0)
        }
    }

    /// One RK4 sub-step. Returns the time actually advanced.
    fn substep(&mut self, t: f64, h: f64) -> f64 {
        let commanded = self.guidance(t);
        let mut eng = self.engines();
        let mut h = h;
        // Out of propellant in the active stage: drop it and light the next one
        // (possibly several in a row if a stage is empty). If none is left, the
        // craft coasts. Either way THIS step still integrates the motion — it must
        // never report time as passed without moving the craft.
        let mut throttle = 0.0;
        if commanded > 0.0 {
            for _ in 0..16 {
                if eng.f_vac <= 0.0 {
                    break;
                }
                let prop = eng.propellant.unwrap_or(Resource::Propellant);
                let avail = self.propellant_available(prop, f64::INFINITY);
                if avail > 1e-9 {
                    throttle = commanded;
                    // Don't let one step burn more propellant than is left.
                    let mdot = eng.mdot_max * throttle.clamp(eng.min_throttle, 1.0);
                    h = h.min(avail / mdot).max(1e-4);
                    break;
                }
                if !self.try_stage(t) {
                    break;
                }
                eng = self.engines();
            }
        }
        let body_id = self.body;
        let b = body(body_id);
        self.state.m = self.mass();

        if self.status == FlightStatus::Landed {
            let (lat, lon) = self.landed_at.unwrap_or((0.0, 0.0));
            let up = ephemeris::orientation(body_id, t) * ephemeris::surface_unit_body_fixed(lat, lon);
            let r = up * b.radius_m;
            let v = ephemeris::spin_vector(body_id).cross(r);
            let s = State { r, v, m: self.state.m };
            let (mut f, mdot, _) = self.forces_at(t, &s, throttle, &eng);
            let w = ephemeris::spin_vector(body_id).length();
            let centripetal_up = -s.m * w * w * b.radius_m * lat.cos().powi(2);
            let n = centripetal_up - f.total().dot(up);
            if n > 0.0 {
                // Ground holds the craft.
                f.ground_normal = up * n;
                self.telemetry.forces = f;
                self.consume(eng, throttle, mdot, h);
                let up2 = ephemeris::orientation(body_id, t + h) * ephemeris::surface_unit_body_fixed(lat, lon);
                self.state.r = up2 * b.radius_m;
                self.state.v = ephemeris::spin_vector(body_id).cross(self.state.r);
                return h;
            }
            self.status = FlightStatus::Flying;
            self.landed_at = None;
            self.state.r = r;
            self.state.v = v;
            self.log(t, "Lift-off".into());
        }

        let y0 = self.state;
        let mut forces0 = Forces::default();
        let mut mdot0 = 0.0;
        let y1 = rk4_step(t, &y0, h, |tt, s| {
            let (f, mdot, _) = self.forces_at(tt, s, throttle, &eng);
            if tt == t {
                forces0 = f;
                mdot0 = mdot;
            }
            Rate { dr: s.v, dv: f.total() / s.m, dm: -mdot }
        });
        self.telemetry.forces = forces0;
        self.state = y1;
        self.consume(eng, throttle, mdot0, h);
        if let Program::Burn { dir, throttle: thr, dv_left } = self.program {
            let dv = forces0.thrust.length() / y0.m * h;
            self.program = Program::Burn { dir, throttle: thr, dv_left: dv_left - dv };
        }

        // Ground contact?
        let r_len = self.state.r.length();
        if r_len <= b.radius_m {
            let v_rel = airspeed_vector(body_id, self.state.r, self.state.v);
            let body_fixed = ephemeris::orientation(body_id, t + h).inverse() * self.state.r.normalize();
            let (lat, lon) = (body_fixed.z.asin(), body_fixed.y.atan2(body_fixed.x));
            if v_rel.length() <= CRASH_SPEED {
                self.status = FlightStatus::Landed;
                self.landed_at = Some((lat, lon));
                self.program = Program::Idle;
                self.log(t, format!("Touchdown at {:.1} m/s ({:.2}°, {:.2}°)", v_rel.length(), lat.to_degrees(), lon.to_degrees()));
            } else {
                self.status = FlightStatus::Crashed;
                self.log(t, format!("CRASHED at {:.0} m/s", v_rel.length()));
            }
            self.state.r = self.state.r.normalize() * b.radius_m;
            self.state.v = ephemeris::spin_vector(body_id).cross(self.state.r);
        }
        if !self.state.r.is_finite() || !self.state.v.is_finite() {
            self.status = FlightStatus::Crashed;
            self.log(t, "Numerical failure (non-finite state) — stopped".into());
        }
        // Trail sample every ~1/500 orbit or 2 s in powered flight.
        self.trail_timer += h;
        let every = if throttle > 0.0 { 2.0 } else { self.substep_size() * 4.0 };
        if self.trail_timer >= every {
            self.trail_timer = 0.0;
            self.trail.push_back(self.state.r);
            if self.trail.len() > 3000 {
                self.trail.pop_front();
            }
        }
        h
    }

    fn consume(&mut self, eng: EngineSet, throttle: f64, mdot: f64, h: f64) {
        if throttle > 0.0 && mdot > 0.0 {
            let prop = eng.propellant.unwrap_or(Resource::Propellant);
            self.draw_propellant(prop, mdot * h, f64::INFINITY);
        }
        // Crew life support.
        let crew = self.design.crew() as f64;
        if crew > 0.0 {
            for (r, rate) in [
                (Resource::Oxygen, CREW_O2_KG_DAY),
                (Resource::Water, CREW_WATER_KG_DAY),
                (Resource::Food, CREW_FOOD_KG_DAY),
            ] {
                let mut need = crew * rate * h / SECONDS_PER_DAY;
                for s in self.stores.iter_mut().filter(|s| s.store.resource == r) {
                    need -= s.store.take(need, f64::INFINITY);
                }
            }
        }
        self.state.m = self.mass();
    }

    /// Drop the active stage if it is empty and another stage remains. Returns true if staged.
    fn try_stage(&mut self, t: f64) -> bool {
        let stages = self.design.stages();
        if let Some(&next) = stages.iter().find(|&&s| s < self.active_stage) {
            let dropped = self.active_stage;
            self.active_stage = next;
            self.state.m = self.mass();
            self.log(t, format!("Stage {dropped} separated; stage {next} active"));
            true
        } else {
            if !self.events.last().is_some_and(|e| e.1.starts_with("Flame-out")) {
                self.log(t, "Flame-out: no propellant left".into());
            }
            self.program = Program::Idle;
            false
        }
    }

    fn update_telemetry(&mut self, t: f64, dt: f64) {
        let b = body(self.body);
        let r = self.state.r;
        let v = self.state.v;
        let alt = r.length() - b.radius_m;
        let v_rel = airspeed_vector(self.body, r, v);
        let rho = air_density(b, alt);
        let eng = self.engines();
        let m = self.mass();
        let f = self.telemetry.forces;
        let sun = environment::sunlight_in_space(self.body, r, t);
        // UV inside an atmosphere: attenuate by the body's UV transmission, scaled by how much air is above.
        let uv = match b.atmosphere {
            Some(a) if rho > 0.0 => sun.uv_irradiance * a.uv_transmission.powf(rho / a.surface_density),
            _ => sun.uv_irradiance,
        };
        self.uv_dose_j_m2 += uv * dt;
        let gen_w: f64 = self
            .attached_parts()
            .map(|p| match p.function {
                PartFunction::SolarPanel { efficiency, mount, degradation_per_year } => {
                    panel_in_space(p.panel_area(), efficiency, mount, degradation_per_year, self.age_s, &sun)
                }
                _ => 0.0,
            })
            .sum::<f64>()
            + constant_sources_w(&self.design.parts);
        let load = self.design.power_load_w;
        if dt > 0.0 {
            self.battery.apply(gen_w - load, dt);
        }
        let speed = v_rel.length();
        let thrust_mag = f.thrust.length();
        self.telemetry = Telemetry {
            altitude_m: alt,
            speed_m_s: v.length(),
            airspeed_m_s: speed,
            vertical_speed_m_s: v_rel.dot(r.normalize()),
            mass_kg: m,
            forces: f,
            dynamic_pressure_pa: 0.5 * rho * speed * speed,
            air_density: rho,
            angle_of_attack_deg: if speed > 1.0 { v_rel.angle_between(self.nose).to_degrees() } else { 0.0 },
            acceleration_g: (f.total() - f.gravity - f.third_body).length() / m / G0,
            throttle: if thrust_mag > 0.0 { thrust_mag / eng.f_vac.max(1.0) } else { 0.0 },
            mass_flow_kg_s: if eng.f_vac > 0.0 { eng.mdot_max * thrust_mag / eng.f_vac.max(1.0) } else { 0.0 },
            isp_s: if eng.mdot_max > 0.0 && thrust_mag > 0.0 { thrust_mag / (eng.mdot_max * thrust_mag / eng.f_vac) / G0 } else { 0.0 },
            elements: orbit::elements(b.mu, r, v, ephemeris::pole(self.body)),
            delta_v_left_m_s: self.delta_v_left(),
            sun_irradiance: sun.irradiance,
            uv_irradiance: uv,
            in_shadow: sun.in_shadow,
            power_generated_w: gen_w,
            power_load_w: load,
        };
    }

    /// Store totals by resource for display: (resource, amount, min, max).
    pub fn resource_totals(&self) -> Vec<(Resource, f64, f64, f64)> {
        let mut out: Vec<(Resource, f64, f64, f64)> = Vec::new();
        for s in self.stores.iter().filter(|s| s.stage <= self.active_stage) {
            if let Some(e) = out.iter_mut().find(|e| e.0 == s.store.resource) {
                e.1 += s.store.amount_kg;
                e.2 += s.store.min_kg;
                e.3 += s.store.max_kg;
            } else {
                out.push((s.store.resource, s.store.amount_kg, s.store.min_kg, s.store.max_kg));
            }
        }
        out
    }

    /// Days of crew supplies left, per resource.
    pub fn crew_days_left(&self) -> Vec<(Resource, f64)> {
        let crew = self.design.crew() as f64;
        if crew == 0.0 {
            return Vec::new();
        }
        [(Resource::Oxygen, CREW_O2_KG_DAY), (Resource::Water, CREW_WATER_KG_DAY), (Resource::Food, CREW_FOOD_KG_DAY)]
            .iter()
            .map(|&(r, rate)| {
                let avail: f64 = self.stores.iter().filter(|s| s.store.resource == r && s.stage <= self.active_stage).map(|s| s.store.available(f64::INFINITY)).sum();
                (r, avail / (crew * rate))
            })
            .collect()
    }

    /// Orientation that maps builder +Y to the nose (for drawing the model).
    pub fn model_rotation(&self) -> DQuat {
        DQuat::from_rotation_arc(DVec3::Y, self.nose.normalize_or(DVec3::Y))
    }
}

/// Bodies whose pull we add as a perturbation when orbiting `id`.
fn third_bodies(id: BodyId) -> Vec<BodyId> {
    let mut v = Vec::new();
    if id != BodyId::Sun {
        v.push(BodyId::Sun);
    }
    match id {
        BodyId::Earth => v.push(BodyId::Moon),
        BodyId::Moon => v.push(BodyId::Earth),
        _ => {}
    }
    v
}

/// Seconds until apoapsis on a bound orbit (Kepler's equation).
pub fn time_to_apoapsis(el: &Elements, mu: f64) -> f64 {
    if !el.is_bound() {
        return f64::INFINITY;
    }
    let e = el.e;
    let nu = el.true_anomaly;
    let ecc_anom = 2.0 * (((1.0 - e) / (1.0 + e)).sqrt() * (nu / 2.0).tan()).atan();
    let m = ecc_anom - e * ecc_anom.sin();
    let n = (mu / el.a.powi(3)).sqrt();
    let to_apo = (std::f64::consts::PI - m).rem_euclid(std::f64::consts::TAU);
    to_apo / n
}

fn placement_text(p: &Placement) -> String {
    match *p {
        Placement::Surface { body, lat_deg, lon_deg } => format!("{} surface {lat_deg:.2}°, {lon_deg:.2}°", body.name()),
        Placement::Orbit { body, periapsis_km, apoapsis_km, inclination_deg, .. } => {
            format!("{} orbit {periapsis_km:.0} × {apoapsis_km:.0} km, i = {inclination_deg:.1}°", body.name())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::presets;

    #[test]
    fn rocket_sits_on_the_pad_with_normal_force_equal_to_weight() {
        let d = presets::launcher();
        let mut c = CraftSim::new(1, "t", d, Placement::Surface { body: BodyId::Moon, lat_deg: 0.0, lon_deg: 0.0 }, 0.0);
        c.forces.third_body = false;
        c.step(0.0, 10.0);
        assert_eq!(c.status, FlightStatus::Landed);
        let m = c.mass();
        let g = environment::surface_gravity_at(BodyId::Moon, 0.0);
        let n = c.telemetry.forces.ground_normal.length();
        assert!((n - m * g).abs() / (m * g) < 1e-3, "N = {n}, mg = {}", m * g);
    }

    #[test]
    fn satellite_orbit_is_stable_without_drag() {
        let d = presets::weather_sat();
        let mut c = CraftSim::new(1, "t", d, Placement::Orbit {
            body: BodyId::Earth, periapsis_km: 800.0, apoapsis_km: 800.0, inclination_deg: 98.6,
            raan_deg: 0.0, arg_periapsis_deg: 0.0, true_anomaly_deg: 0.0 }, 0.0);
        c.forces.third_body = false;
        let e0 = c.telemetry.elements.energy;
        for k in 0..100 {
            c.step(k as f64 * 60.0, 60.0);
        }
        let e1 = c.telemetry.elements.energy;
        assert!(((e1 - e0) / e0).abs() < 1e-6, "energy drift {}", (e1 - e0) / e0);
        assert_eq!(c.status, FlightStatus::Flying);
    }

    /// Regression: commanding a burn with empty tanks used to freeze the craft for a
    /// step while the clock moved on. It must flame out and keep coasting on the
    /// same orbit, exactly like an unpowered craft.
    #[test]
    fn burn_with_empty_tanks_coasts_instead_of_freezing() {
        let place = Placement::Orbit {
            body: BodyId::Earth, periapsis_km: 800.0, apoapsis_km: 800.0, inclination_deg: 98.6,
            raan_deg: 0.0, arg_periapsis_deg: 0.0, true_anomaly_deg: 0.0 };
        let mut empty = CraftSim::new(1, "empty", presets::weather_sat(), place, 0.0);
        let mut coast = CraftSim::new(2, "coast", presets::weather_sat(), place, 0.0);
        for c in [&mut empty, &mut coast] {
            c.forces.third_body = false;
        }
        for s in &mut empty.stores {
            s.store.amount_kg = s.store.min_kg;
        }
        empty.program = Program::Burn { dir: BurnDir::Prograde, throttle: 1.0, dv_left: 100.0 };
        for k in 0..10 {
            empty.step(k as f64 * 60.0, 60.0);
            coast.step(k as f64 * 60.0, 60.0);
        }
        let gap = (empty.state.r - coast.state.r).length();
        assert!(gap < 1.0, "empty-tank craft is {gap} m away from a coasting twin");
        assert!(empty.events.iter().any(|e| e.1.starts_with("Flame-out")));
        assert!(matches!(empty.program, Program::Idle));
    }

    #[test]
    fn ascent_reaches_orbit() {
        let d = presets::launcher();
        let mut c = CraftSim::new(1, "t", d, Placement::Surface { body: BodyId::Earth, lat_deg: 28.5, lon_deg: -80.6 }, 0.0);
        c.program = Program::Ascent { target_alt_m: 200e3, heading_deg: 90.0, turn_start_m: 1_000.0, turn_end_m: 60_000.0, phase: AscentPhase::Vertical };
        let mut t = 0.0;
        for _ in 0..1200 {
            c.step(t, 5.0);
            t += 5.0;
            if c.program == Program::Idle && c.status == FlightStatus::Flying {
                break;
            }
        }
        let el = c.telemetry.elements;
        let peri = (el.periapsis_r - body(BodyId::Earth).radius_m) / 1000.0;
        assert_eq!(c.status, FlightStatus::Flying, "{:?}", c.events);
        assert!(peri > 120.0, "periapsis only {peri} km; events {:?}", c.events);
    }
}
