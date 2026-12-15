//! The builder's part catalog and placement helpers.
//!
//! A catalog item is a ready-made [`Part`]: shape, size, material, wall and
//! function already chosen, so "add an engine" is one click instead of
//! "add a cone, resize it, pick Inconel, set the function to Engine".
//! Every number here is either copied from `presets.rs` / `PartFunction::templates()`
//! (where the sources are noted) or is a plain size choice you are expected to edit.
//! Tank capacities are not typed in: they are computed from the tank's interior
//! volume, so a catalog tank is always exactly full-size and valid.
//!
//! Placement works on axis-aligned bounding boxes in the builder frame
//! (metres, +Y up, ground at y = 0).

use super::design::Design;
use super::resources::Resource;
use super::structure::{Fill, PanelMount, Part, PartFunction, Shape};
use bevy::math::DVec3;

pub struct CatalogItem {
    pub name: &'static str,
    pub category: &'static str,
    /// One line shown when hovering the button.
    pub hint: &'static str,
    make: fn() -> Part,
}

impl CatalogItem {
    /// A new part with the given id, positioned with its base at the origin.
    pub fn build(&self, id: u32) -> Part {
        let mut p = (self.make)();
        p.id = id;
        p.name = self.name.to_string();
        let bb = p.aabb();
        p.position[1] -= bb.min.y; // base on y = 0
        p
    }
}

pub const CATEGORIES: [&str; 6] = ["Basic", "Structure", "Propulsion", "Power", "Life support", "Storage"];

const WHITE: [u8; 3] = [230, 230, 225];
const GREY: [u8; 3] = [120, 120, 125];
const DARK: [u8; 3] = [45, 45, 50];
const BLUE: [u8; 3] = [40, 60, 140];
const REGOLITH: [u8; 3] = [140, 135, 125];
const GREEN: [u8; 3] = [60, 140, 60];

#[allow(clippy::too_many_arguments)]
fn part(shape: Shape, size: [f64; 3], color: [u8; 3], material: &str, fill: Fill, function: PartFunction, equipment_kg: f64) -> Part {
    let mut p = Part::new(0, shape);
    p.size = size;
    p.position = [0.0; 3];
    p.color = color;
    p.material = material.into();
    p.fill = fill;
    p.function = function;
    p.equipment_kg = equipment_kg;
    p
}

fn shell(t: f64) -> Fill {
    Fill::Shell { thickness_m: t }
}

/// A tank of `resource` whose capacity is whatever its interior holds.
/// `initial` is the starting fill fraction; 1 % is kept as unusable residual.
fn tank(shape: Shape, size: [f64; 3], resource: Resource, initial: f64) -> Part {
    let mut p = part(shape, size, GREY, "al2219", shell(0.004), PartFunction::Structure, 0.0);
    let cap = (p.interior_volume() * resource.storage_density()).floor();
    p.function = PartFunction::Tank { resource, capacity_kg: cap, min_kg: (cap * 0.01).floor(), initial_kg: (cap * initial).floor() };
    p
}

fn shape_item(name: &'static str, s: Shape) -> CatalogItem {
    // Plain shapes: same defaults as Part::new (2 m, aluminium shell).
    let make: fn() -> Part = match s {
        Shape::Block => || Part::new(0, Shape::Block),
        Shape::Wedge => || Part::new(0, Shape::Wedge),
        Shape::Cylinder => || Part::new(0, Shape::Cylinder),
        Shape::Sphere => || Part::new(0, Shape::Sphere),
        Shape::Cone => || Part::new(0, Shape::Cone),
        Shape::Dome => || Part::new(0, Shape::Dome),
    };
    CatalogItem { name, category: "Basic", hint: "Plain 2 m aluminium shape; set material and function yourself", make }
}

pub fn catalog() -> Vec<CatalogItem> {
    let mut v: Vec<CatalogItem> = Shape::ALL.iter().map(|s| shape_item(s.name(), *s)).collect();
    v.extend([
        // ---- Structure
        CatalogItem {
            name: "Beam",
            category: "Structure",
            hint: "3 m solid aluminium column, 20 cm square",
            make: || part(Shape::Block, [0.2, 3.0, 0.2], GREY, "al6061", Fill::Solid, PartFunction::Structure, 0.0),
        },
        CatalogItem {
            name: "Floor plate",
            category: "Structure",
            hint: "4 × 4 m deck, 10 cm solid aluminium",
            make: || part(Shape::Block, [4.0, 0.1, 4.0], GREY, "al6061", Fill::Solid, PartFunction::Structure, 0.0),
        },
        CatalogItem {
            name: "Landing leg",
            category: "Structure",
            hint: "1.5 m titanium strut",
            make: || part(Shape::Cylinder, [0.15, 1.5, 0.15], GREY, "ti64", Fill::Solid, PartFunction::Structure, 0.0),
        },
        CatalogItem {
            name: "Nose cone",
            category: "Structure",
            hint: "Aerodynamic cap, 3.7 m wide (CFRP shell)",
            make: || part(Shape::Cone, [3.7, 3.0, 3.7], WHITE, "cfrp", shell(0.004), PartFunction::Structure, 0.0),
        },
        CatalogItem {
            name: "Regolith berm",
            category: "Structure",
            hint: "1.5 m of loose soil: radiation shielding to pile on a habitat",
            make: || part(Shape::Block, [10.0, 1.5, 4.5], REGOLITH, "regolith_loose", Fill::Solid, PartFunction::Structure, 0.0),
        },
        // ---- Propulsion
        CatalogItem {
            name: "Engine",
            category: "Propulsion",
            hint: "~0.9 MN kerosene/LOX engine, Isp 282 s SL / 311 s vac (same as the Function default)",
            make: || {
                let mut p = part(Shape::Cone, [1.5, 2.0, 1.5], DARK, "inconel718", shell(0.01), PartFunction::Structure, 470.0);
                p.function = PartFunction::templates().into_iter().find(|f| matches!(f, PartFunction::Engine { .. })).unwrap();
                p
            },
        },
        CatalogItem {
            name: "Propellant tank",
            category: "Propulsion",
            hint: "3.7 m wide, 4 m tall, filled (~44 t): one Engine lifts it with a capsule on top",
            make: || {
                let mut p = tank(Shape::Cylinder, [3.7, 4.0, 3.7], Resource::Propellant, 1.0);
                p.color = WHITE;
                p
            },
        },
        CatalogItem {
            name: "Small propellant tank",
            category: "Propulsion",
            hint: "1.2 m sphere, filled; for satellites and landers",
            make: || tank(Shape::Sphere, [1.2, 1.2, 1.2], Resource::Propellant, 1.0),
        },
        // ---- Power
        CatalogItem {
            name: "Solar panel",
            category: "Power",
            hint: "4 × 2 m flat panel, 30 % cells, fixed",
            make: || {
                part(Shape::Block, [4.0, 0.05, 2.0], BLUE, "cfrp", Fill::Solid,
                    PartFunction::SolarPanel { efficiency: 0.30, mount: PanelMount::Fixed, degradation_per_year: 0.01 }, 0.0)
            },
        },
        CatalogItem {
            name: "Sun-tracking solar tower",
            category: "Power",
            hint: "4 × 12 m vertical panel that turns to follow the Sun (good near the poles)",
            make: || {
                let mut p = part(Shape::Block, [4.0, 0.06, 12.0], BLUE, "cfrp", Fill::Solid,
                    PartFunction::SolarPanel { efficiency: 0.30, mount: PanelMount::VerticalTracking, degradation_per_year: 0.01 }, 0.0);
                p.rotation_deg = [90.0, 0.0, 0.0];
                p.anchored = true;
                p
            },
        },
        CatalogItem {
            name: "Battery",
            category: "Power",
            hint: "100 kWh pack",
            make: || {
                part(Shape::Block, [1.5, 1.0, 1.5], DARK, "al6061", shell(0.005),
                    PartFunction::Battery { capacity_kwh: 100.0, round_trip_efficiency: 0.92, min_soc: 0.2 }, 650.0)
            },
        },
        CatalogItem {
            name: "Fission reactor",
            category: "Power",
            hint: "10 kWe Kilopower-class",
            make: || part(Shape::Cylinder, [1.5, 3.0, 1.5], GREY, "ss304", shell(0.02), PartFunction::FissionReactor { power_kwe: 10.0 }, 1500.0),
        },
        CatalogItem {
            name: "RTG",
            category: "Power",
            hint: "110 We MMRTG-class",
            make: || part(Shape::Cylinder, [0.65, 0.7, 0.65], DARK, "al6061", shell(0.005), PartFunction::Rtg { power_we: 110.0 }, 45.0),
        },
        // ---- Life support
        CatalogItem {
            name: "Habitat module",
            category: "Life support",
            hint: "10 m long, 4.5 m wide pressurised cylinder lying on its side, 2 crew, 70.3 kPa",
            make: || {
                let mut p = part(Shape::Cylinder, [4.5, 10.0, 4.5], WHITE, "al2219", shell(0.0045),
                    PartFunction::Habitat { pressure_kpa: 70.3, crew: 2 }, 5000.0);
                p.rotation_deg = [0.0, 0.0, 90.0];
                p
            },
        },
        CatalogItem {
            name: "Crew capsule",
            category: "Life support",
            hint: "Seats for 4 (no pressure-vessel analysis)",
            make: || part(Shape::Cone, [4.0, 3.0, 4.0], WHITE, "al2219", shell(0.004), PartFunction::Payload { crew: 4 }, 6000.0),
        },
        CatalogItem {
            name: "Greenhouse dome",
            category: "Life support",
            hint: "10 m inflatable dome; put grow beds inside",
            make: || part(Shape::Dome, [10.0, 4.0, 10.0], [200, 220, 210], "vectran", shell(0.012), PartFunction::Habitat { pressure_kpa: 70.3, crew: 0 }, 0.0),
        },
        CatalogItem {
            name: "Grow bed",
            category: "Life support",
            hint: "5 × 5 m of lettuce under LEDs",
            make: || part(Shape::Block, [5.0, 0.4, 5.0], GREEN, "hdpe", Fill::Solid, PartFunction::Farm { crop: "lettuce".into(), led_efficacy_umol_per_j: 2.7 }, 0.0),
        },
        CatalogItem {
            name: "Algae photobioreactor",
            category: "Life support",
            hint: "10 m² of algae under LEDs: makes O₂ and food, removes CO₂",
            // 500 kg: culture water + LEDs + pumps (ASSUMPTION).
            make: || part(
                Shape::Block,
                [4.0, 2.0, 2.5],
                [70, 160, 90],
                "polycarbonate",
                shell(0.01),
                PartFunction::Photobioreactor {
                    ppfd: super::bio::DEFAULT_PPFD,
                    photoperiod_h: super::bio::DEFAULT_PHOTOPERIOD_H,
                    led_efficacy_umol_per_j: 2.7,
                    photons_per_o2: super::bio::DEFAULT_PHOTONS_PER_O2,
                    absorbed_fraction: super::bio::DEFAULT_ABSORBED,
                },
                500.0,
            ),
        },
        CatalogItem {
            name: "Waste bioreactor",
            category: "Life support",
            hint: "Bacteria turn crop waste back into CO₂ and water (uses O₂)",
            make: || part(
                Shape::Cylinder,
                [2.0, 2.5, 2.0],
                GREY,
                "ss304",
                shell(0.004),
                PartFunction::WasteBioreactor { kg_per_day: 2.0, degradable_fraction: super::bio::DEFAULT_DEGRADABLE, kwh_per_kg: super::bio::DEFAULT_BIOREACTOR_KWH_PER_KG },
                300.0,
            ),
        },
        CatalogItem {
            name: "CO₂ scrubber",
            category: "Life support",
            hint: "Removes 6 kg CO₂/day from cabin air",
            make: || part(Shape::Block, [2.0, 1.5, 2.0], GREY, "al6061", shell(0.004), PartFunction::CO2Scrubber { kg_co2_per_day: 6.0, kwh_per_kg_co2: 1.0 }, 400.0),
        },
        CatalogItem {
            name: "Electrolyzer",
            category: "Life support",
            hint: "Splits water into O₂ + H₂, 6 kg O₂/day",
            make: || part(Shape::Block, [2.0, 1.5, 2.0], GREY, "al6061", shell(0.004), PartFunction::Electrolyzer { kg_o2_per_day: 6.0, kwh_per_kg_o2: 6.9 }, 400.0),
        },
        CatalogItem {
            name: "Sabatier reactor",
            category: "Life support",
            hint: "CO₂ + H₂ → CH₄ + water",
            make: || part(Shape::Block, [2.0, 1.5, 2.0], GREY, "al6061", shell(0.004), PartFunction::Sabatier { kg_co2_per_day: 5.0, kwh_per_kg_co2: 0.5 }, 400.0),
        },
        CatalogItem {
            name: "MOXIE O₂ maker",
            category: "Life support",
            hint: "Makes O₂ from a CO₂ atmosphere (Mars)",
            make: || part(Shape::Block, [2.0, 1.5, 2.0], GREY, "al6061", shell(0.004), PartFunction::Moxie { kg_o2_per_day: 2.0, kwh_per_kg_o2: 30.0 }, 400.0),
        },
        CatalogItem {
            name: "Ice miner",
            category: "Life support",
            hint: "Heats icy regolith and collects the water",
            make: || part(Shape::Block, [2.0, 1.5, 2.0], GREY, "al6061", shell(0.004), PartFunction::IceMiner { kg_regolith_per_day: 200.0, water_fraction: 0.056, kwh_per_kg_water: 1.0 }, 400.0),
        },
        // ---- Storage (base consumables)
        CatalogItem { name: "O₂ tank", category: "Storage", hint: "1.4 m sphere, half full", make: || tank(Shape::Sphere, [1.4, 1.4, 1.4], Resource::Oxygen, 0.5) },
        CatalogItem { name: "N₂ tank", category: "Storage", hint: "1.6 m sphere, two-thirds full", make: || tank(Shape::Sphere, [1.6, 1.6, 1.6], Resource::Nitrogen, 0.66) },
        CatalogItem { name: "Water tank", category: "Storage", hint: "3 m sphere, two-thirds full", make: || tank(Shape::Sphere, [3.0, 3.0, 3.0], Resource::Water, 0.66) },
        CatalogItem { name: "H₂ tank", category: "Storage", hint: "2.2 m sphere, empty", make: || tank(Shape::Sphere, [2.2, 2.2, 2.2], Resource::Hydrogen, 0.0) },
        CatalogItem { name: "CH₄ tank", category: "Storage", hint: "2 m sphere, empty", make: || tank(Shape::Sphere, [2.0, 2.0, 2.0], Resource::Methane, 0.0) },
        CatalogItem { name: "CO₂ buffer", category: "Storage", hint: "1.4 m sphere, empty", make: || tank(Shape::Sphere, [1.4, 1.4, 1.4], Resource::CarbonDioxide, 0.0) },
        CatalogItem { name: "Food store", category: "Storage", hint: "3 m crate, two-thirds full", make: || tank(Shape::Block, [3.0, 3.0, 3.0], Resource::Food, 0.66) },
    ]);
    v
}

// ---------------------------------------------------------------------------
// Placement
// ---------------------------------------------------------------------------

/// Where a newly added part goes, relative to the selected part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attach {
    /// Stacked on top, centred.
    Top,
    /// Hanging underneath, centred (rockets are built top-down this way too).
    Below,
    /// Touching its +X side, bottoms level.
    Beside,
    /// On the ground next to the whole design.
    Ground,
}

impl Attach {
    pub const ALL: [Attach; 4] = [Attach::Top, Attach::Below, Attach::Beside, Attach::Ground];
    pub fn name(self) -> &'static str {
        match self {
            Attach::Top => "On top",
            Attach::Below => "Below",
            Attach::Beside => "Beside",
            Attach::Ground => "On the ground",
        }
    }
}

fn design_bounds(d: &Design) -> Option<(DVec3, DVec3)> {
    d.parts.iter().map(|p| p.aabb()).fold(None, |acc, b| match acc {
        None => Some((b.min, b.max)),
        Some((lo, hi)) => Some((lo.min(b.min), hi.max(b.max))),
    })
}

/// Move `p` so it sits against `anchor` (a part id in `d`) as `attach` says.
/// With no anchor, or `Attach::Ground`, it goes on the ground beside the design.
pub fn place(d: &Design, p: &mut Part, anchor: Option<u32>, attach: Attach) {
    // Offsets from the part's position to its box, independent of where it is now.
    let bb = p.aabb();
    let pos = DVec3::from_array(p.position);
    let (lo, hi) = (bb.min - pos, bb.max - pos);
    let a = anchor.and_then(|id| d.part(id)).map(|q| (q.aabb(), q.center()));
    let target = match (a, attach) {
        (Some((ab, c)), Attach::Top) => DVec3::new(c.x, ab.max.y - lo.y, c.z),
        (Some((ab, c)), Attach::Below) => DVec3::new(c.x, ab.min.y - hi.y, c.z),
        (Some((ab, c)), Attach::Beside) => DVec3::new(ab.max.x - lo.x, ab.min.y - lo.y, c.z),
        _ => match design_bounds(d) {
            Some((_, dhi)) => DVec3::new(dhi.x + 1.0 - lo.x, -lo.y, 0.0),
            None => DVec3::new(0.0, -lo.y, 0.0),
        },
    };
    p.position = target.to_array();
}

/// The y position at which part `id` rests on whatever is directly below it
/// (another part whose footprint overlaps, or the ground at y = 0).
pub fn rest_y(d: &Design, id: u32) -> Option<f64> {
    let p = d.part(id)?;
    let b = p.aabb();
    let eps = 1e-6;
    let support = d
        .parts
        .iter()
        .filter(|q| q.id != id)
        .map(|q| q.aabb())
        .filter(|q| q.min.x < b.max.x - eps && q.max.x > b.min.x + eps && q.min.z < b.max.z - eps && q.max.z > b.min.z + eps)
        .filter(|q| q.max.y <= b.min.y + eps)
        .map(|q| q.max.y)
        .fold(0.0_f64, f64::max);
    Some(p.position[1] + support - b.min.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::design::{Design, DesignKind};

    #[test]
    fn every_catalog_part_is_valid_on_its_own() {
        for item in catalog() {
            let mut d = Design::new("t", DesignKind::Base);
            d.parts.push(item.build(1));
            let errs = d.validate();
            assert!(errs.is_empty(), "{}: {errs:?}", item.name);
            assert!(CATEGORIES.contains(&item.category), "{}", item.name);
            // Built with its base on the ground.
            assert!(d.parts[0].aabb().min.y.abs() < 1e-9, "{} not on the ground", item.name);
        }
    }

    #[test]
    fn catalog_tanks_are_exactly_full_size() {
        for item in catalog() {
            let p = item.build(1);
            if let PartFunction::Tank { resource, capacity_kg, .. } = p.function {
                let fits = p.interior_volume() * resource.storage_density();
                assert!(capacity_kg <= fits && capacity_kg > fits - 1.0, "{}", item.name);
            }
        }
    }

    #[test]
    fn attach_top_below_beside_touch_the_anchor() {
        let mut d = Design::new("t", DesignKind::Spacecraft);
        let mut base = Part::new(1, Shape::Cylinder);
        base.size = [3.0, 6.0, 3.0];
        base.position = [2.0, 10.0, -1.0];
        d.parts.push(base);
        let a = d.parts[0].aabb();
        let engine = catalog().into_iter().find(|i| i.name == "Engine").unwrap();
        for attach in [Attach::Top, Attach::Below, Attach::Beside] {
            let mut p = engine.build(2);
            place(&d, &mut p, Some(1), attach);
            let b = p.aabb();
            match attach {
                Attach::Top => assert!((b.min.y - a.max.y).abs() < 1e-9),
                Attach::Below => assert!((b.max.y - a.min.y).abs() < 1e-9),
                Attach::Beside => assert!((b.min.x - a.max.x).abs() < 1e-9 && (b.min.y - a.min.y).abs() < 1e-9),
                Attach::Ground => unreachable!(),
            }
        }
        // Rotated parts too: the habitat lies on its side.
        let hab = catalog().into_iter().find(|i| i.name == "Habitat module").unwrap();
        let mut p = hab.build(3);
        place(&d, &mut p, Some(1), Attach::Top);
        assert!((p.aabb().min.y - a.max.y).abs() < 1e-9);
        // Ground: clear of the design, base at y = 0.
        let mut g = engine.build(4);
        place(&d, &mut g, Some(1), Attach::Ground);
        assert!(g.aabb().min.x > a.max.x && g.aabb().min.y.abs() < 1e-9);
    }

    #[test]
    fn rest_drops_onto_the_part_below_or_the_ground() {
        let mut d = Design::new("t", DesignKind::Base);
        let mut floor = Part::new(1, Shape::Block);
        floor.size = [4.0, 1.0, 4.0];
        floor.position = [0.0, 0.5, 0.0];
        let mut floating = Part::new(2, Shape::Block);
        floating.position = [0.5, 9.0, 0.5]; // over the floor
        let mut off = Part::new(3, Shape::Block);
        off.position = [20.0, 9.0, 0.0]; // over nothing
        d.parts.extend([floor, floating, off]);
        assert!((rest_y(&d, 2).unwrap() - 2.0).abs() < 1e-9); // 1 m floor + 1 m half-height
        assert!((rest_y(&d, 3).unwrap() - 1.0).abs() < 1e-9); // ground
    }

    /// The rocket from docs/getting-started.md, built exactly as the steps say,
    /// is valid and actually climbs when launched.
    #[test]
    fn getting_started_rocket_is_valid_and_lifts_off() {
        use crate::sim::bodies::BodyId;
        use crate::sim::craft::{AscentPhase, Placement, Program};
        use crate::sim::world::{Object, World};
        let item = |n: &str| catalog().into_iter().find(|i| i.name == n).unwrap();
        let mut d = Design::new("Rocket", DesignKind::Spacecraft);
        d.parts.push(Part::new(1, Shape::Block));
        let add = |d: &mut Design, name: &str, anchor: u32, at: Attach| {
            let id = d.next_part_id();
            let mut p = item(name).build(id);
            place(d, &mut p, Some(anchor), at);
            d.parts.push(p);
            id
        };
        let tank = add(&mut d, "Propellant tank", 1, Attach::Top);
        add(&mut d, "Engine", tank, Attach::Below);
        let cap = add(&mut d, "Crew capsule", tank, Attach::Top);
        add(&mut d, "Nose cone", cap, Attach::Top);
        d.parts.retain(|p| p.id != 1);
        assert!(d.validate().is_empty(), "{:?}", d.validate());

        let mut w = World::default();
        let id = w.deploy_craft(d, Placement::Surface { body: BodyId::Earth, lat_deg: 28.5, lon_deg: -80.6 });
        if let Some(Object::Craft(c)) = w.objects.iter_mut().find(|o| o.id() == id) {
            c.program = Program::Ascent { target_alt_m: 200e3, heading_deg: 90.0, turn_start_m: 1_000.0, turn_end_m: 60_000.0, phase: AscentPhase::Vertical };
        }
        for _ in 0..240 {
            w.advance(0.25, 1.0); // advance caps each call at 0.25 s: 240 calls = 60 s
        }
        let Some(Object::Craft(c)) = w.objects.iter().find(|o| o.id() == id) else { panic!() };
        assert!(c.telemetry.altitude_m > 5_000.0, "only reached {} m; mass {} kg", c.telemetry.altitude_m, c.mass());
    }

    /// The base from docs/getting-started.md: valid, and nothing floats.
    #[test]
    fn getting_started_base_is_valid_and_grounded() {
        let item = |n: &str| catalog().into_iter().find(|i| i.name == n).unwrap();
        let mut d = Design::new("Base", DesignKind::Base);
        let add = |d: &mut Design, name: &str, anchor: Option<u32>, at: Attach| {
            let id = d.next_part_id();
            let mut p = item(name).build(id);
            place(d, &mut p, anchor, at);
            d.parts.push(p);
            id
        };
        let hab = add(&mut d, "Habitat module", None, Attach::Ground);
        add(&mut d, "Regolith berm", Some(hab), Attach::Top);
        let mut last = hab;
        for n in ["Solar panel", "Battery", "CO₂ scrubber", "Electrolyzer", "Water tank", "O₂ tank", "N₂ tank"] {
            last = add(&mut d, n, Some(last), Attach::Ground);
        }
        assert!(d.validate().is_empty(), "{:?}", d.validate());
        for p in &d.parts {
            let rest = rest_y(&d, p.id).unwrap();
            assert!((rest - p.position[1]).abs() < 1e-9, "{} floats", p.name);
        }
    }
}
