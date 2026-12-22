//! The part-based structure model edited by the builder (think Roblox Studio
//! parts, but every part has a real material and an optional *function*).
//!
//! BUILDER FRAME: metres, +Y is "up" (for a rocket: the nose / thrust direction;
//! for a base: away from the ground, the ground is the plane y = 0).
//! Each part is a primitive shape centred on `position`, with bounding-box
//! `size` along its own local X/Y/Z axes, rotated by `rotation_deg`.
//!
//! Everything physical about a part is DERIVED from shape × size × material:
//!   material volume = solid volume            (Fill::Solid)
//!                   = surface area × thickness (Fill::Shell, thin-wall approximation)
//!   mass            = density × material volume + equipment mass + contents

use super::materials::{Material, material_or_default};
use super::resources::Resource;
use bevy::math::{DQuat, DVec3, EulerRot};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Shape {
    Block,
    /// Ramp: full height at local −Z, sloping to zero at +Z.
    Wedge,
    /// Axis along local Y.
    Cylinder,
    /// Ellipsoid filling the bounding box.
    Sphere,
    /// Base at −Y, point at +Y.
    Cone,
    /// Half-ellipsoid: flat base at −Y, top at +Y.
    Dome,
}

impl Shape {
    pub const ALL: [Shape; 6] = [Shape::Block, Shape::Wedge, Shape::Cylinder, Shape::Sphere, Shape::Cone, Shape::Dome];
    pub fn name(self) -> &'static str {
        match self {
            Shape::Block => "Block",
            Shape::Wedge => "Wedge",
            Shape::Cylinder => "Cylinder",
            Shape::Sphere => "Sphere",
            Shape::Cone => "Cone",
            Shape::Dome => "Dome",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fill {
    Solid,
    /// Hollow, with walls of this thickness (m).
    Shell { thickness_m: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanelMount {
    /// Lies flat (bases) / fixed to the body (craft).
    Fixed,
    /// Rotates to face the Sun (single-axis tracker on a base, gimbal on a satellite).
    SunTracking,
    /// Vertical, rotating about the vertical axis (good near lunar poles).
    VerticalTracking,
}

/// What a part DOES besides being structure. Function parameters are inputs
/// the user owns — defaults in `PartFunction::default_for` are labelled in the UI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PartFunction {
    Structure,
    Tank { resource: Resource, capacity_kg: f64, min_kg: f64, initial_kg: f64 },
    Engine { thrust_vac_n: f64, isp_vac_s: f64, isp_sl_s: f64, min_throttle: f64, propellant: Resource },
    /// Pressurised crew volume.
    Habitat { pressure_kpa: f64, crew: u32 },
    /// Panel area = the part's X × Z face.
    SolarPanel { efficiency: f64, mount: PanelMount, degradation_per_year: f64 },
    Battery { capacity_kwh: f64, round_trip_efficiency: f64, min_soc: f64 },
    FissionReactor { power_kwe: f64 },
    Rtg { power_we: f64 },
    /// Water electrolysis 2H₂O → 2H₂ + O₂.
    Electrolyzer { kg_o2_per_day: f64, kwh_per_kg_o2: f64 },
    /// Sabatier CO₂ + 4H₂ → CH₄ + 2H₂O.
    Sabatier { kg_co2_per_day: f64, kwh_per_kg_co2: f64 },
    /// Solid-oxide CO₂ electrolysis 2CO₂ → 2CO + O₂ (MOXIE-type; needs a CO₂ atmosphere).
    Moxie { kg_o2_per_day: f64, kwh_per_kg_o2: f64 },
    /// Ilmenite hydrogen reduction FeTiO₃ + H₂ → Fe + TiO₂ + H₂O.
    IlmeniteReactor { kg_regolith_per_day: f64, ilmenite_fraction: f64, conversion: f64, kwh_per_kg_regolith: f64 },
    /// Heats icy regolith and collects the water.
    IceMiner { kg_regolith_per_day: f64, water_fraction: f64, kwh_per_kg_water: f64 },
    /// CO₂ removal from cabin air (amine/zeolite bed).
    CO2Scrubber { kg_co2_per_day: f64, kwh_per_kg_co2: f64 },
    /// Grow area = the part's X × Z footprint.
    Farm { crop: String, led_efficacy_umol_per_j: f64 },
    /// Crew capsule / payload with seats but no pressure-vessel analysis.
    Payload { crew: u32 },
    /// Algae under LEDs: CO₂ + H₂O → biomass + O₂. Lit area = the X × Z footprint.
    /// See bio.rs for the light model.
    Photobioreactor { ppfd: f64, photoperiod_h: f64, led_efficacy_umol_per_j: f64, photons_per_o2: f64, absorbed_fraction: f64 },
    /// Aerobic bacteria break down inedible crop biomass: biomass + O₂ → CO₂ + H₂O.
    WasteBioreactor { kg_per_day: f64, degradable_fraction: f64, kwh_per_kg: f64 },
}

impl PartFunction {
    pub fn label(&self) -> &'static str {
        match self {
            PartFunction::Structure => "Structure",
            PartFunction::Tank { .. } => "Tank",
            PartFunction::Engine { .. } => "Engine",
            PartFunction::Habitat { .. } => "Habitat",
            PartFunction::SolarPanel { .. } => "Solar panel",
            PartFunction::Battery { .. } => "Battery",
            PartFunction::FissionReactor { .. } => "Fission reactor",
            PartFunction::Rtg { .. } => "RTG",
            PartFunction::Electrolyzer { .. } => "Electrolyzer",
            PartFunction::Sabatier { .. } => "Sabatier reactor",
            PartFunction::Moxie { .. } => "CO₂ electrolyzer (MOXIE-type)",
            PartFunction::IlmeniteReactor { .. } => "Ilmenite reactor",
            PartFunction::IceMiner { .. } => "Ice miner",
            PartFunction::CO2Scrubber { .. } => "CO₂ scrubber",
            PartFunction::Farm { .. } => "Farm",
            PartFunction::Payload { .. } => "Payload / capsule",
            PartFunction::Photobioreactor { .. } => "Algae photobioreactor",
            PartFunction::WasteBioreactor { .. } => "Waste bioreactor",
        }
    }

    /// Every function kind with a starting value, for the "Function" dropdown.
    /// Numbers marked ASSUMPTION in the UI; sources in docs/HOW-IT-WORKS.md.
    pub fn templates() -> Vec<PartFunction> {
        vec![
            PartFunction::Structure,
            PartFunction::Tank { resource: Resource::Propellant, capacity_kg: 1000.0, min_kg: 10.0, initial_kg: 1000.0 },
            // Defaults resemble a kerosene/LOX gas-generator engine: ~0.9 MN, Isp 282 s SL / 311 s vac.
            PartFunction::Engine { thrust_vac_n: 914e3, isp_vac_s: 311.0, isp_sl_s: 282.0, min_throttle: 0.4, propellant: Resource::Propellant },
            PartFunction::Habitat { pressure_kpa: 70.3, crew: 2 },
            PartFunction::SolarPanel { efficiency: 0.30, mount: PanelMount::Fixed, degradation_per_year: 0.01 },
            PartFunction::Battery { capacity_kwh: 100.0, round_trip_efficiency: 0.92, min_soc: 0.2 },
            // NASA Kilopower/FSP class: 10 kWe.
            PartFunction::FissionReactor { power_kwe: 10.0 },
            // MMRTG beginning-of-life ≈ 110 We.
            PartFunction::Rtg { power_we: 110.0 },
            // 55 kWh/kg H₂ (typical PEM system, IRENA 2020) ÷ 7.94 kg O₂ per kg H₂ ≈ 6.9 kWh/kg O₂.
            PartFunction::Electrolyzer { kg_o2_per_day: 5.0, kwh_per_kg_o2: 6.9 },
            PartFunction::Sabatier { kg_co2_per_day: 4.0, kwh_per_kg_co2: 0.5 },
            // MOXIE on Perseverance: ~6–12 g O₂/h at ~300 W ⇒ ~25–50 kWh/kg; 30 used here.
            PartFunction::Moxie { kg_o2_per_day: 2.0, kwh_per_kg_o2: 30.0 },
            PartFunction::IlmeniteReactor { kg_regolith_per_day: 500.0, ilmenite_fraction: 0.10, conversion: 0.75, kwh_per_kg_regolith: 0.25 },
            // LCROSS (Colaprete 2010): ~5.6 % water by mass in Cabeus ejecta.
            PartFunction::IceMiner { kg_regolith_per_day: 200.0, water_fraction: 0.056, kwh_per_kg_water: 1.0 },
            PartFunction::CO2Scrubber { kg_co2_per_day: 6.0, kwh_per_kg_co2: 1.0 },
            PartFunction::Farm { crop: "lettuce".into(), led_efficacy_umol_per_j: 2.7 },
            PartFunction::Payload { crew: 0 },
            // Light model and confidence of each default: see bio.rs.
            PartFunction::Photobioreactor {
                ppfd: super::bio::DEFAULT_PPFD,
                photoperiod_h: super::bio::DEFAULT_PHOTOPERIOD_H,
                led_efficacy_umol_per_j: 2.7,
                photons_per_o2: super::bio::DEFAULT_PHOTONS_PER_O2,
                absorbed_fraction: super::bio::DEFAULT_ABSORBED,
            },
            PartFunction::WasteBioreactor { kg_per_day: 2.0, degradable_fraction: super::bio::DEFAULT_DEGRADABLE, kwh_per_kg: super::bio::DEFAULT_BIOREACTOR_KWH_PER_KG },
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub id: u32,
    pub name: String,
    pub shape: Shape,
    /// Bounding-box size along local X, Y, Z (m).
    pub size: [f64; 3],
    /// Centre position in the builder frame (m).
    pub position: [f64; 3],
    /// Euler angles (degrees), applied yaw (Y) → pitch (X) → roll (Z).
    pub rotation_deg: [f64; 3],
    /// Display colour (sRGB bytes).
    pub color: [u8; 3],
    pub material: String,
    pub fill: Fill,
    /// Extra non-structural mass inside the part: equipment, machinery (kg).
    pub equipment_kg: f64,
    pub function: PartFunction,
    /// Rocket staging: highest number fires first and is dropped when empty.
    pub stage: u32,
    /// Builder folder name (Explorer tree grouping).
    pub group: String,
    /// Roblox-style "Anchored": held in place by something not modelled
    /// (bolts into bedrock, a launch clamp). Anchored parts never count as unsupported.
    pub anchored: bool,
}

impl Part {
    pub fn new(id: u32, shape: Shape) -> Part {
        Part {
            id,
            name: format!("{} {id}", shape.name()),
            shape,
            size: [2.0, 2.0, 2.0],
            position: [0.0, 1.0, 0.0],
            rotation_deg: [0.0; 3],
            color: [163, 162, 165],
            material: "al6061".into(),
            fill: Fill::Shell { thickness_m: 0.005 },
            equipment_kg: 0.0,
            function: PartFunction::Structure,
            stage: 0,
            group: String::new(),
            anchored: false,
        }
    }

    pub fn material(&self) -> &'static Material {
        material_or_default(&self.material)
    }
    pub fn rotation(&self) -> DQuat {
        let [x, y, z] = self.rotation_deg;
        DQuat::from_euler(EulerRot::YXZ, y.to_radians(), x.to_radians(), z.to_radians())
    }
    pub fn center(&self) -> DVec3 {
        DVec3::from_array(self.position)
    }
    pub fn half(&self) -> DVec3 {
        DVec3::from_array(self.size) / 2.0
    }

    /// Geometric volume enclosed by the outer surface, m³.
    pub fn volume(&self) -> f64 {
        let [sx, sy, sz] = self.size;
        let (a, b) = (sx / 2.0, sz / 2.0);
        match self.shape {
            Shape::Block => sx * sy * sz,
            Shape::Wedge => sx * sy * sz / 2.0,
            Shape::Cylinder => PI * a * b * sy,
            Shape::Cone => PI * a * b * sy / 3.0,
            Shape::Sphere => 4.0 / 3.0 * PI * a * b * (sy / 2.0),
            Shape::Dome => 2.0 / 3.0 * PI * a * b * sy,
        }
    }

    /// Outer surface area, m². Ellipse perimeter: Ramanujan; ellipsoid: Knud Thomsen (≤1.06 % error).
    pub fn surface_area(&self) -> f64 {
        let [sx, sy, sz] = self.size;
        let (a, b) = (sx / 2.0, sz / 2.0);
        let ellipse_perimeter = PI * (3.0 * (a + b) - ((3.0 * a + b) * (a + 3.0 * b)).sqrt());
        let ellipsoid = |a: f64, b: f64, c: f64| {
            let p = 1.6075;
            4.0 * PI * ((a.powf(p) * b.powf(p) + a.powf(p) * c.powf(p) + b.powf(p) * c.powf(p)) / 3.0).powf(1.0 / p)
        };
        match self.shape {
            Shape::Block => 2.0 * (sx * sy + sy * sz + sx * sz),
            Shape::Wedge => sx * sz + sx * sy + sx * (sy * sy + sz * sz).sqrt() + sy * sz,
            Shape::Cylinder => ellipse_perimeter * sy + 2.0 * PI * a * b,
            Shape::Cone => {
                let r = (a + b) / 2.0;
                PI * r * (r * r + sy * sy).sqrt() + PI * a * b
            }
            Shape::Sphere => ellipsoid(a, b, sy / 2.0),
            Shape::Dome => ellipsoid(a, b, sy) / 2.0 + PI * a * b,
        }
    }

    /// Volume of actual material, m³.
    pub fn material_volume(&self) -> f64 {
        match self.fill {
            Fill::Solid => self.volume(),
            Fill::Shell { thickness_m } => (self.surface_area() * thickness_m).min(self.volume()),
        }
    }
    /// Usable inside volume, m³ (0 for solid parts).
    pub fn interior_volume(&self) -> f64 {
        match self.fill {
            Fill::Solid => 0.0,
            Fill::Shell { .. } => (self.volume() - self.material_volume()).max(0.0),
        }
    }
    pub fn structural_mass(&self) -> f64 {
        self.material().density * self.material_volume()
    }
    /// Mass of what the part holds right now (tank contents).
    pub fn contents_mass(&self) -> f64 {
        match &self.function {
            PartFunction::Tank { initial_kg, .. } => *initial_kg,
            _ => 0.0,
        }
    }
    /// Total mass at design time: structure + equipment + contents.
    pub fn mass(&self) -> f64 {
        self.structural_mass() + self.equipment_kg + self.contents_mass()
    }
    pub fn wall_thickness(&self) -> Option<f64> {
        match self.fill {
            Fill::Shell { thickness_m } => Some(thickness_m),
            Fill::Solid => None,
        }
    }

    /// Footprint area of the shape's base (m²) — ground contact / grow area.
    pub fn footprint_area(&self) -> f64 {
        let [sx, _, sz] = self.size;
        match self.shape {
            Shape::Block | Shape::Wedge => sx * sz,
            Shape::Cylinder | Shape::Cone | Shape::Dome => PI * sx * sz / 4.0,
            Shape::Sphere => 0.0, // point contact
        }
    }
    /// Flat face area used by solar panels (X × Z).
    pub fn panel_area(&self) -> f64 {
        self.size[0] * self.size[2]
    }

    /// World-space axis-aligned bounding box of the rotated part.
    pub fn aabb(&self) -> Aabb {
        let q = self.rotation();
        let h = self.half();
        let c = self.center();
        let mut min = DVec3::splat(f64::INFINITY);
        let mut max = DVec3::splat(f64::NEG_INFINITY);
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    let p = c + q * DVec3::new(h.x * sx, h.y * sy, h.z * sz);
                    min = min.min(p);
                    max = max.max(p);
                }
            }
        }
        Aabb { min, max }
    }

    /// Centre of mass in the builder frame. Uses the shape centroid (cone: ¼ height
    /// up from the base; dome: 3/8; wedge: ⅓ from the tall end).
    pub fn center_of_mass(&self) -> DVec3 {
        let h = self.half();
        let local = match self.shape {
            Shape::Cone => DVec3::new(0.0, -h.y + 2.0 * h.y / 4.0, 0.0),
            Shape::Dome => DVec3::new(0.0, -h.y + 2.0 * h.y * 3.0 / 8.0, 0.0),
            Shape::Wedge => DVec3::new(0.0, -h.y / 3.0, -h.z / 3.0),
            _ => DVec3::ZERO,
        };
        self.center() + self.rotation() * local
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: DVec3,
    pub max: DVec3,
}

impl Aabb {
    /// Overlap area of the two boxes' shadows on the ground (XZ plane), m².
    pub fn xz_overlap(&self, o: &Aabb) -> f64 {
        let dx = (self.max.x.min(o.max.x) - self.min.x.max(o.min.x)).max(0.0);
        let dz = (self.max.z.min(o.max.z) - self.min.z.max(o.min.z)).max(0.0);
        dx * dz
    }
}

/// Mass properties of a whole assembly.
#[derive(Clone, Copy, Debug, Default)]
pub struct MassProperties {
    pub mass: f64,
    pub center_of_mass: DVec3,
    pub bounds_min: DVec3,
    pub bounds_max: DVec3,
}

pub fn mass_properties<'a>(parts: impl IntoIterator<Item = &'a Part>) -> MassProperties {
    let mut mp = MassProperties {
        bounds_min: DVec3::splat(f64::INFINITY),
        bounds_max: DVec3::splat(f64::NEG_INFINITY),
        ..Default::default()
    };
    let mut moment = DVec3::ZERO;
    for p in parts {
        let m = p.mass();
        mp.mass += m;
        moment += p.center_of_mass() * m;
        let bb = p.aabb();
        mp.bounds_min = mp.bounds_min.min(bb.min);
        mp.bounds_max = mp.bounds_max.max(bb.max);
    }
    if mp.mass > 0.0 {
        mp.center_of_mass = moment / mp.mass;
    }
    mp
}

/// Load-path result for one part.
#[derive(Clone, Debug, Default)]
pub struct PartLoad {
    pub part_id: u32,
    /// Weight of this part alone, N.
    pub own_weight_n: f64,
    /// Total vertical load this part carries (its own + everything resting on it), N.
    pub carried_n: f64,
    /// Ids of the parts (or ground = None in `on_ground`) it rests on.
    pub supported_by: Vec<u32>,
    pub on_ground: bool,
    /// Force this part presses into the ground with (= the ground's normal force on it), N.
    pub ground_normal_n: f64,
    /// Neither grounded, resting on anything, nor anchored.
    pub unsupported: bool,
}

/// Resolve how weight flows down through stacked parts to the ground.
///
/// Rule (simple, explainable, AABB-based): part B *rests on* part A when B's
/// bottom is within `tol` of A's top and their ground shadows overlap. Loads are
/// passed down from the highest part to the lowest; each part splits what it
/// carries among its supporters in proportion to overlap area. A part whose
/// bottom is at y ≤ tol touches the ground, and the ground pushes back with a
/// normal force equal to what it carries (Newton's 3rd law, static equilibrium).
/// `g` is the local gravitational acceleration (m/s²).
pub fn load_paths(parts: &[Part], g: f64, tol: f64) -> Vec<PartLoad> {
    let boxes: Vec<Aabb> = parts.iter().map(Part::aabb).collect();
    let mut loads: Vec<PartLoad> = parts
        .iter()
        .map(|p| PartLoad { part_id: p.id, own_weight_n: p.mass() * g, carried_n: p.mass() * g, ..Default::default() })
        .collect();
    // Highest top first.
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|&a, &b| boxes[b].min.y.partial_cmp(&boxes[a].min.y).unwrap_or(std::cmp::Ordering::Equal));
    for &i in &order {
        let bi = boxes[i];
        let on_ground = bi.min.y <= tol;
        let mut supporters: Vec<(usize, f64)> = Vec::new();
        if !on_ground {
            for (j, bj) in boxes.iter().enumerate() {
                if j != i && (bi.min.y - bj.max.y).abs() <= tol {
                    let ov = bi.xz_overlap(bj);
                    if ov > 1e-6 {
                        supporters.push((j, ov));
                    }
                }
            }
        }
        let carried = loads[i].carried_n;
        loads[i].on_ground = on_ground;
        if on_ground {
            loads[i].ground_normal_n = carried;
        } else if supporters.is_empty() {
            loads[i].unsupported = !parts[i].anchored;
        } else {
            let total: f64 = supporters.iter().map(|s| s.1).sum();
            for &(j, ov) in &supporters {
                loads[j].carried_n += carried * ov / total;
                loads[i].supported_by.push(parts[j].id);
            }
        }
    }
    loads
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(id: u32, size: [f64; 3], pos: [f64; 3]) -> Part {
        let mut p = Part::new(id, Shape::Block);
        p.size = size;
        p.position = pos;
        p.fill = Fill::Solid;
        p
    }

    #[test]
    fn solid_block_mass() {
        let p = block(1, [1.0, 2.0, 3.0], [0.0, 1.0, 0.0]);
        assert!((p.mass() - 6.0 * 2700.0).abs() < 1e-9);
    }

    #[test]
    fn sphere_and_cylinder_volumes() {
        let mut s = Part::new(1, Shape::Sphere);
        s.size = [2.0, 2.0, 2.0];
        assert!((s.volume() - 4.0 / 3.0 * PI).abs() < 1e-12);
        // Knud Thomsen is exact for a sphere.
        assert!((s.surface_area() - 4.0 * PI).abs() < 1e-9);
        let mut c = Part::new(2, Shape::Cylinder);
        c.size = [2.0, 3.0, 2.0];
        assert!((c.volume() - 3.0 * PI).abs() < 1e-12);
        assert!((c.surface_area() - (2.0 * PI * 3.0 + 2.0 * PI)).abs() < 1e-9);
    }

    #[test]
    fn shell_is_lighter_than_solid() {
        let mut p = block(1, [2.0, 2.0, 2.0], [0.0, 1.0, 0.0]);
        let solid = p.mass();
        p.fill = Fill::Shell { thickness_m: 0.01 };
        assert!((p.material_volume() - 24.0 * 0.01).abs() < 1e-12);
        assert!(p.mass() < solid / 10.0);
    }

    #[test]
    fn stacked_loads_reach_the_ground() {
        let g = 1.62;
        let base = block(1, [4.0, 1.0, 4.0], [0.0, 0.5, 0.0]);
        let top = block(2, [2.0, 1.0, 2.0], [0.0, 1.5, 0.0]);
        let floating = block(3, [1.0, 1.0, 1.0], [10.0, 5.0, 0.0]);
        let parts = vec![base.clone(), top.clone(), floating];
        let loads = load_paths(&parts, g, 0.01);
        let total = (base.mass() + top.mass()) * g;
        assert!((loads[0].ground_normal_n - total).abs() < 1e-6);
        assert_eq!(loads[1].supported_by, vec![1]);
        assert!(loads[2].unsupported);
    }

    #[test]
    fn rotated_aabb() {
        let mut p = block(1, [2.0, 1.0, 1.0], [0.0, 0.0, 0.0]);
        p.rotation_deg = [0.0, 90.0, 0.0];
        let bb = p.aabb();
        assert!((bb.max.z - 1.0).abs() < 1e-9 && (bb.max.x - 0.5).abs() < 1e-9);
    }
}
