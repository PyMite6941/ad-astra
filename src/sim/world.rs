//! The simulation world: one clock + every deployed object.
//! The app calls `World::advance(real_dt)` each frame; nothing else moves time.

use super::base::BaseSim;
use super::bodies::BodyId;
use super::craft::{CraftSim, Placement};
use super::design::{Design, DesignKind};
use super::time::seconds_since_j2000;

#[derive(Clone, Debug)]
pub enum Object {
    Craft(CraftSim),
    Base(BaseSim),
}

impl Object {
    pub fn id(&self) -> u32 {
        match self {
            Object::Craft(c) => c.id,
            Object::Base(b) => b.id,
        }
    }
    pub fn name(&self) -> &str {
        match self {
            Object::Craft(c) => &c.name,
            Object::Base(b) => &b.name,
        }
    }
    pub fn body(&self) -> BodyId {
        match self {
            Object::Craft(c) => c.body,
            Object::Base(b) => b.body,
        }
    }
    pub fn kind(&self) -> DesignKind {
        match self {
            Object::Craft(c) => c.design.kind,
            Object::Base(b) => b.design.kind,
        }
    }
}

#[derive(Clone, Debug)]
pub struct World {
    /// Seconds since J2000.
    pub t: f64,
    /// Simulated seconds per real second.
    pub warp: f64,
    pub paused: bool,
    pub objects: Vec<Object>,
    next_id: u32,
    /// Wall-clock budget hit last frame → the sim ran slower than the requested warp.
    pub warp_limited: bool,
}

impl Default for World {
    fn default() -> Self {
        World {
            t: seconds_since_j2000(2026, 12, 6, 12, 0, 0.0),
            warp: 1.0,
            paused: false,
            objects: Vec::new(),
            next_id: 1,
            warp_limited: false,
        }
    }
}

impl World {
    /// Hand out the next unused object id.
    pub fn allocate_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn deploy_craft(&mut self, design: Design, placement: Placement) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let name = format!("{} #{id}", design.name);
        self.objects.push(Object::Craft(CraftSim::new(id, &name, design, placement, self.t)));
        id
    }

    pub fn deploy_base(&mut self, design: Design, body: BodyId, lat_deg: f64, lon_deg: f64) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let name = format!("{} #{id}", design.name);
        self.objects.push(Object::Base(BaseSim::new(id, &name, design, body, lat_deg, lon_deg, self.t)));
        id
    }

    pub fn remove(&mut self, id: u32) {
        self.objects.retain(|o| o.id() != id);
    }

    pub fn get(&self, id: u32) -> Option<&Object> {
        self.objects.iter().find(|o| o.id() == id)
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id() == id)
    }

    /// Advance by `real_dt` wall-clock seconds × warp. Objects are stepped in
    /// chunks; if a frame's work exceeds `budget_s` of wall-clock time the rest
    /// is skipped and `warp_limited` is set (the clock never jumps ahead of the physics).
    pub fn advance(&mut self, real_dt: f64, budget_s: f64) {
        if self.paused {
            return;
        }
        let total = real_dt.min(0.25) * self.warp;
        // std's Instant panics in a browser; web_time's is the same thing on desktops.
        let start = web_time::Instant::now();
        let chunk = (total / 8.0).max(1e-3);
        let mut done = 0.0;
        self.warp_limited = false;
        while done < total - 1e-12 {
            let h = chunk.min(total - done);
            for o in &mut self.objects {
                match o {
                    Object::Craft(c) => c.step(self.t, h),
                    Object::Base(b) => b.step(self.t, h),
                }
            }
            self.t += h;
            done += h;
            if start.elapsed().as_secs_f64() > budget_s {
                self.warp_limited = done < total - 1e-12;
                break;
            }
        }
    }

    /// A world with one of every preset, so the app opens with things to watch.
    pub fn demo() -> World {
        use super::craft::{AscentPhase, Program};
        use super::presets;
        let mut w = World::default();
        let pad = w.deploy_craft(presets::launcher(), Placement::Surface { body: BodyId::Earth, lat_deg: 28.5, lon_deg: -80.6 });
        if let Some(Object::Craft(c)) = w.get_mut(pad) {
            c.program = Program::Ascent { target_alt_m: 200e3, heading_deg: 90.0, turn_start_m: 1_000.0, turn_end_m: 60_000.0, phase: AscentPhase::Vertical };
        }
        w.deploy_craft(presets::weather_sat(), Placement::Orbit {
            body: BodyId::Earth, periapsis_km: 800.0, apoapsis_km: 800.0, inclination_deg: 98.6,
            raan_deg: 30.0, arg_periapsis_deg: 0.0, true_anomaly_deg: 0.0,
        });
        w.deploy_craft(presets::comsat(), Placement::Orbit {
            body: BodyId::Earth, periapsis_km: 35_786.0, apoapsis_km: 35_786.0, inclination_deg: 0.0,
            raan_deg: 0.0, arg_periapsis_deg: 0.0, true_anomaly_deg: 120.0,
        });
        w.deploy_base(presets::moon_base(), BodyId::Moon, -89.4, 0.0);
        w.deploy_base(presets::mars_base(), BodyId::Mars, 18.4, 77.5);
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Latitude/longitude (degrees) of a sim-frame vector, in the body's own frame.
    fn lat_lon(body: crate::sim::bodies::BodyId, v: bevy::math::DVec3, t: f64) -> (f64, f64) {
        let f = crate::sim::ephemeris::orientation(body, t).inverse() * v.normalize();
        (f.z.asin().to_degrees(), f.y.atan2(f.x).to_degrees())
    }

    #[test]
    fn demo_launcher_sits_at_cape_canaveral() {
        let w = World::demo();
        let c = w.objects.iter().find_map(|o| if let Object::Craft(c) = o { Some(c) } else { None }).unwrap();
        let (lat, lon) = lat_lon(c.body, c.state.r, w.t);
        assert!((lat - 28.5).abs() < 0.01 && (lon + 80.6).abs() < 0.01, "launcher at {lat}, {lon}");
    }

    #[test]
    fn subsolar_point_at_noon_utc_in_december() {
        // 2026-12-06 12:00 UTC: solar declination ≈ −22.5°; the equation of time is
        // ≈ +9 min (sundial ahead of the clock): local apparent noon at Greenwich came
        // ~9 min before 12:00 UTC, so the Sun is already west, over longitude ≈ −2.3°.
        let t = crate::sim::time::seconds_since_j2000(2026, 12, 6, 12, 0, 0.0);
        let s = crate::sim::ephemeris::sun_direction(crate::sim::bodies::BodyId::Earth, t);
        let (lat, lon) = lat_lon(crate::sim::bodies::BodyId::Earth, s, t);
        assert!((lat + 22.5).abs() < 0.3, "subsolar latitude {lat}");
        assert!((lon + 2.3).abs() < 0.5, "subsolar longitude {lon}");
    }

    #[test]
    fn clock_advances_with_warp() {
        let mut w = World::demo();
        let t0 = w.t;
        w.warp = 10.0;
        w.advance(0.1, 10.0);
        assert!((w.t - t0 - 1.0).abs() < 1e-9);
        w.paused = true;
        w.advance(0.1, 10.0);
        assert!((w.t - t0 - 1.0).abs() < 1e-9);
    }
}
