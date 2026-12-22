//! Starter designs, built from parts exactly like a user would in the builder.
//! They are generic illustrations (not copies of any real vehicle); numbers are
//! chosen to be physically plausible so the simulations have something to do.

use super::design::{Design, DesignKind};
use super::resources::Resource;
use super::structure::{Fill, PanelMount, Part, PartFunction, Shape};

struct B {
    d: Design,
}

impl B {
    fn new(name: &str, kind: DesignKind) -> B {
        B { d: Design::new(name, kind) }
    }
    #[allow(clippy::too_many_arguments)]
    fn part(&mut self, name: &str, shape: Shape, size: [f64; 3], pos: [f64; 3], color: [u8; 3], material: &str, fill: Fill, f: PartFunction) -> &mut Part {
        let id = self.d.next_part_id();
        let mut p = Part::new(id, shape);
        p.name = name.into();
        p.size = size;
        p.position = pos;
        p.color = color;
        p.material = material.into();
        p.fill = fill;
        p.function = f;
        self.d.parts.push(p);
        self.d.parts.last_mut().unwrap()
    }
}

fn shell(t: f64) -> Fill {
    Fill::Shell { thickness_m: t }
}

const WHITE: [u8; 3] = [230, 230, 225];
const GREY: [u8; 3] = [120, 120, 125];
const DARK: [u8; 3] = [45, 45, 50];
const GOLD: [u8; 3] = [200, 160, 60];
const BLUE: [u8; 3] = [40, 60, 140];
const REGOLITH: [u8; 3] = [140, 135, 125];

/// Two-stage kerosene/LOX launcher, ~540 t at lift-off, ~10 t to low orbit.
pub fn launcher() -> Design {
    let mut b = B::new("TSL-2 launcher", DesignKind::Spacecraft);
    let r = 3.7;
    // Stage 1 (fires first → highest stage number).
    b.part("S1 engines (9×)", Shape::Cylinder, [r, 2.0, r], [0.0, 1.0, 0.0], DARK, "inconel718", shell(0.01),
        PartFunction::Engine { thrust_vac_n: 9.0 * 914e3, isp_vac_s: 311.0, isp_sl_s: 282.0, min_throttle: 0.4, propellant: Resource::Propellant })
        .equipment_kg = 9.0 * 470.0 + 6_000.0;
    b.part("S1 tank", Shape::Cylinder, [r, 37.0, r], [0.0, 20.5, 0.0], WHITE, "al2219", shell(0.006),
        PartFunction::Tank { resource: Resource::Propellant, capacity_kg: 395_000.0, min_kg: 4_000.0, initial_kg: 395_000.0 })
        .equipment_kg = 3_000.0;
    for p in b.d.parts.iter_mut() {
        p.stage = 1;
        p.group = "Stage 1".into();
    }
    // Stage 2.
    let s2 = [
        b.part("S2 engine", Shape::Cone, [2.5, 2.0, 2.5], [0.0, 40.0, 0.0], DARK, "inconel718", shell(0.008),
            PartFunction::Engine { thrust_vac_n: 981e3, isp_vac_s: 348.0, isp_sl_s: 200.0, min_throttle: 0.4, propellant: Resource::Propellant }).id,
        b.part("Interstage", Shape::Cylinder, [r, 2.0, r], [0.0, 40.0, 0.0], GREY, "cfrp", shell(0.01), PartFunction::Structure).id,
        b.part("S2 tank", Shape::Cylinder, [r, 10.0, r], [0.0, 46.0, 0.0], WHITE, "al2219", shell(0.005),
            PartFunction::Tank { resource: Resource::Propellant, capacity_kg: 100_000.0, min_kg: 1_000.0, initial_kg: 100_000.0 }).id,
        b.part("Payload + fairing", Shape::Cone, [r, 11.0, r], [0.0, 56.5, 0.0], WHITE, "cfrp", shell(0.006),
            PartFunction::Payload { crew: 0 }).id,
    ];
    for p in b.d.parts.iter_mut().filter(|p| s2.contains(&p.id)) {
        p.group = "Stage 2".into();
    }
    b.d.part_mut(s2[0]).unwrap().equipment_kg = 470.0;
    b.d.part_mut(s2[3]).unwrap().equipment_kg = 9_000.0;
    b.d.drag_coefficient = 0.5;
    b.d.notes = "Generic two-stage launcher. Stage 1 (stage 1) burns first and is dropped when empty.".into();
    b.d
}

/// Small Earth-observation satellite for low polar orbit.
pub fn weather_sat() -> Design {
    let mut b = B::new("EO-1 weather sat", DesignKind::Satellite);
    b.part("Bus", Shape::Block, [1.5, 2.0, 1.5], [0.0, 1.0, 0.0], GOLD, "kapton", shell(0.003), PartFunction::Structure).equipment_kg = 650.0;
    b.part("Panel L", Shape::Block, [5.0, 0.05, 1.5], [-3.3, 1.2, 0.0], BLUE, "cfrp", Fill::Solid,
        PartFunction::SolarPanel { efficiency: 0.30, mount: PanelMount::SunTracking, degradation_per_year: 0.01 });
    b.part("Panel R", Shape::Block, [5.0, 0.05, 1.5], [3.3, 1.2, 0.0], BLUE, "cfrp", Fill::Solid,
        PartFunction::SolarPanel { efficiency: 0.30, mount: PanelMount::SunTracking, degradation_per_year: 0.01 });
    b.part("Hydrazine tank", Shape::Sphere, [0.8, 0.8, 0.8], [0.0, 1.0, 0.0], GREY, "ti64", shell(0.002),
        PartFunction::Tank { resource: Resource::MonoPropellant, capacity_kg: 200.0, min_kg: 5.0, initial_kg: 180.0 });
    b.part("Thruster", Shape::Cone, [0.3, 0.4, 0.3], [0.0, -0.2, 0.0], DARK, "inconel718", shell(0.002),
        PartFunction::Engine { thrust_vac_n: 22.0, isp_vac_s: 220.0, isp_sl_s: 100.0, min_throttle: 1.0, propellant: Resource::MonoPropellant })
        .rotation_deg = [180.0, 0.0, 0.0];
    b.part("Battery", Shape::Block, [0.4, 0.3, 0.4], [0.0, 1.8, 0.4], DARK, "al6061", shell(0.003),
        PartFunction::Battery { capacity_kwh: 3.0, round_trip_efficiency: 0.92, min_soc: 0.3 });
    b.part("Antenna", Shape::Dome, [1.0, 0.3, 1.0], [0.0, 2.15, 0.0], WHITE, "cfrp", shell(0.002), PartFunction::Structure);
    b.d.power_load_w = 900.0;
    b.d.notes = "Sun-synchronous-style LEO satellite. Kapton blanket bus shows UV dose ageing.".into();
    b.d
}

/// Large geostationary communications satellite.
pub fn comsat() -> Design {
    let mut b = B::new("GEO comsat", DesignKind::Satellite);
    b.part("Bus", Shape::Block, [2.5, 3.5, 2.5], [0.0, 1.75, 0.0], GOLD, "kapton", shell(0.004), PartFunction::Structure).equipment_kg = 2_000.0;
    for (n, x) in [("Wing L", -9.0), ("Wing R", 9.0)] {
        b.part(n, Shape::Block, [14.0, 0.05, 2.5], [x, 2.0, 0.0], BLUE, "cfrp", Fill::Solid,
            PartFunction::SolarPanel { efficiency: 0.30, mount: PanelMount::SunTracking, degradation_per_year: 0.007 });
    }
    b.part("Propellant tank", Shape::Cylinder, [1.2, 2.2, 1.2], [0.0, 1.75, 0.0], GREY, "ti64", shell(0.003),
        PartFunction::Tank { resource: Resource::MonoPropellant, capacity_kg: 1_800.0, min_kg: 20.0, initial_kg: 1_500.0 });
    b.part("Apogee engine", Shape::Cone, [0.8, 1.0, 0.8], [0.0, -0.5, 0.0], DARK, "inconel718", shell(0.003),
        PartFunction::Engine { thrust_vac_n: 445.0, isp_vac_s: 318.0, isp_sl_s: 150.0, min_throttle: 1.0, propellant: Resource::MonoPropellant })
        .rotation_deg = [180.0, 0.0, 0.0];
    b.part("Battery", Shape::Block, [0.8, 0.5, 0.8], [0.8, 3.0, 0.8], DARK, "al6061", shell(0.003),
        PartFunction::Battery { capacity_kwh: 20.0, round_trip_efficiency: 0.92, min_soc: 0.3 });
    b.part("Dish", Shape::Dome, [2.5, 0.6, 2.5], [0.0, 3.8, 0.0], WHITE, "cfrp", shell(0.003), PartFunction::Structure);
    b.d.power_load_w = 12_000.0;
    b.d
}

fn habitat_cylinder(b: &mut B, name: &str, x: f64, z: f64, len: f64, crew: u32) {
    // Axis rotated to lie along world X; radius 2.25 m so it rests on the ground at y = 0.
    let p = b.part(name, Shape::Cylinder, [4.5, len, 4.5], [x, 2.25, z], WHITE, "al2219", shell(0.0045),
        PartFunction::Habitat { pressure_kpa: 70.3, crew });
    p.rotation_deg = [0.0, 0.0, 90.0];
    p.equipment_kg = 5_000.0;
    p.group = "Habitat".into();
}

/// Lunar south-pole outpost: ice mining → electrolysis, Sabatier loop, vertical solar towers.
pub fn moon_base() -> Design {
    let mut b = B::new("Shackleton Outpost", DesignKind::Base);
    habitat_cylinder(&mut b, "Hab module A", 0.0, 0.0, 10.0, 2);
    habitat_cylinder(&mut b, "Hab module B", 0.0, 6.0, 10.0, 2);
    // 1.5 m of loose regolith over each module (≈ the commonly quoted radiation-shielding depth).
    for z in [0.0, 6.0] {
        b.part("Regolith berm", Shape::Block, [10.0, 1.5, 4.5], [0.0, 5.25, z], REGOLITH, "regolith_loose", Fill::Solid, PartFunction::Structure)
            .group = "Shielding".into();
    }
    // Greenhouse: inflatable dome + grow beds inside.
    b.part("Greenhouse dome", Shape::Dome, [10.0, 4.0, 10.0], [14.0, 2.0, 3.0], [200, 220, 210], "vectran", shell(0.012),
        PartFunction::Habitat { pressure_kpa: 70.3, crew: 0 }).group = "Farm".into();
    b.part("Grow beds (lettuce)", Shape::Block, [5.0, 0.4, 5.0], [14.0, 0.2, 3.0], [60, 140, 60], "hdpe", Fill::Solid,
        PartFunction::Farm { crop: "lettuce".into(), led_efficacy_umol_per_j: 2.7 }).group = "Farm".into();
    // Power.
    for (i, x) in [-20.0, -26.0, -32.0].iter().enumerate() {
        let p = b.part(&format!("Solar tower {}", i + 1), Shape::Block, [4.0, 0.06, 12.0], [*x, 6.0, 0.0], BLUE, "cfrp", Fill::Solid,
            PartFunction::SolarPanel { efficiency: 0.30, mount: PanelMount::VerticalTracking, degradation_per_year: 0.01 });
        p.rotation_deg = [90.0, 0.0, 0.0];
        p.anchored = true;
        p.group = "Power".into();
    }
    b.part("Fission reactor", Shape::Cylinder, [1.5, 3.0, 1.5], [-45.0, 1.5, 10.0], GREY, "ss304", shell(0.02),
        PartFunction::FissionReactor { power_kwe: 10.0 }).equipment_kg = 1_500.0;
    b.part("Battery bank", Shape::Block, [2.0, 1.5, 2.0], [-10.0, 0.75, 8.0], DARK, "al6061", shell(0.005),
        PartFunction::Battery { capacity_kwh: 400.0, round_trip_efficiency: 0.92, min_soc: 0.2 }).equipment_kg = 2_500.0;
    for p in b.d.parts.iter_mut().filter(|p| p.name.contains("reactor") || p.name.contains("Battery")) {
        p.group = "Power".into();
    }
    // Life support / ISRU.
    let isru: Vec<(&str, PartFunction, [f64; 3])> = vec![
        ("Electrolyzer", PartFunction::Electrolyzer { kg_o2_per_day: 6.0, kwh_per_kg_o2: 6.9 }, [8.0, 0.75, -6.0]),
        ("Sabatier reactor", PartFunction::Sabatier { kg_co2_per_day: 5.0, kwh_per_kg_co2: 0.5 }, [11.0, 0.75, -6.0]),
        ("CO₂ scrubber", PartFunction::CO2Scrubber { kg_co2_per_day: 6.0, kwh_per_kg_co2: 1.0 }, [5.0, 0.75, -6.0]),
        ("Ice miner", PartFunction::IceMiner { kg_regolith_per_day: 200.0, water_fraction: 0.056, kwh_per_kg_water: 1.0 }, [20.0, 0.75, -12.0]),
    ];
    for (n, f, pos) in isru {
        let p = b.part(n, Shape::Block, [2.0, 1.5, 2.0], pos, GREY, "al6061", shell(0.004), f);
        p.equipment_kg = 400.0;
        p.group = "Life support".into();
    }
    let tanks = [
        ("Water tank", Resource::Water, 3_000.0, 100.0, 2_000.0, [3.0, 3.0, 3.0]),
        ("O₂ tank", Resource::Oxygen, 600.0, 20.0, 300.0, [1.4, 1.4, 1.4]),
        ("H₂ tank", Resource::Hydrogen, 50.0, 1.0, 0.0, [2.2, 2.2, 2.2]),
        ("CO₂ buffer", Resource::CarbonDioxide, 200.0, 0.0, 0.0, [1.4, 1.4, 1.4]),
        ("CH₄ tank", Resource::Methane, 300.0, 0.0, 0.0, [2.0, 2.0, 2.0]),
        ("N₂ tank", Resource::Nitrogen, 300.0, 10.0, 200.0, [1.6, 1.6, 1.6]),
        ("Food store", Resource::Food, 1_500.0, 0.0, 1_000.0, [3.0, 3.0, 3.0]),
    ];
    let mut x = -6.0;
    for (n, r, cap, min, init, s) in tanks {
        let shape = if r == Resource::Food { Shape::Block } else { Shape::Sphere };
        let p = b.part(n, shape, s, [x, s[1] / 2.0, -12.0], GREY, "al2219", shell(0.004),
            PartFunction::Tank { resource: r, capacity_kg: cap, min_kg: min, initial_kg: init });
        p.group = "Storage".into();
        x += s[0] + 1.0;
    }
    b.d.power_load_w = 6_000.0;
    b.d.cabin_o2_fraction = 0.34 * 56.5 / 70.3; // keeps ppO₂ ≈ 19 kPa at 70.3 kPa
    b.d.notes = "Crew of 4 near the lunar south pole. Vertical sun-tracking towers catch the low Sun.".into();
    b.d
}

/// Mars equatorial base: MOXIE-type O₂ from the CO₂ air, potato greenhouse.
pub fn mars_base() -> Design {
    let mut b = B::new("Jezero Station", DesignKind::Base);
    habitat_cylinder(&mut b, "Hab module", 0.0, 0.0, 12.0, 4);
    b.part("Regolith berm", Shape::Block, [12.0, 1.0, 4.5], [0.0, 5.0, 0.0], [170, 90, 60], "regolith_loose", Fill::Solid, PartFunction::Structure)
        .group = "Shielding".into();
    b.part("Greenhouse", Shape::Cylinder, [6.0, 20.0, 6.0], [0.0, 3.0, 12.0], [210, 220, 220], "vectran", shell(0.012),
        PartFunction::Habitat { pressure_kpa: 70.3, crew: 0 }).rotation_deg = [0.0, 0.0, 90.0];
    b.part("Potato beds", Shape::Block, [18.0, 0.4, 4.0], [0.0, 0.2, 12.0], [90, 130, 60], "hdpe", Fill::Solid,
        PartFunction::Farm { crop: "potato".into(), led_efficacy_umol_per_j: 2.7 });
    for i in 0..4 {
        b.part(&format!("Solar array {}", i + 1), Shape::Block, [10.0, 0.1, 6.0], [-25.0, 0.05, -12.0 + i as f64 * 7.0], BLUE, "cfrp", Fill::Solid,
            PartFunction::SolarPanel { efficiency: 0.30, mount: PanelMount::Fixed, degradation_per_year: 0.01 }).group = "Power".into();
    }
    b.part("Fission reactor", Shape::Cylinder, [1.5, 3.0, 1.5], [-45.0, 1.5, 0.0], GREY, "ss304", shell(0.02),
        PartFunction::FissionReactor { power_kwe: 40.0 }).equipment_kg = 6_000.0;
    b.part("Battery bank", Shape::Block, [2.0, 1.5, 2.0], [-10.0, 0.75, 8.0], DARK, "al6061", shell(0.005),
        PartFunction::Battery { capacity_kwh: 300.0, round_trip_efficiency: 0.92, min_soc: 0.2 });
    let isru: Vec<(&str, PartFunction, [f64; 3])> = vec![
        ("MOXIE plant", PartFunction::Moxie { kg_o2_per_day: 4.0, kwh_per_kg_o2: 30.0 }, [8.0, 0.75, -6.0]),
        ("Electrolyzer", PartFunction::Electrolyzer { kg_o2_per_day: 2.0, kwh_per_kg_o2: 6.9 }, [11.0, 0.75, -6.0]),
        ("Sabatier reactor", PartFunction::Sabatier { kg_co2_per_day: 5.0, kwh_per_kg_co2: 0.5 }, [14.0, 0.75, -6.0]),
        ("CO₂ scrubber", PartFunction::CO2Scrubber { kg_co2_per_day: 6.0, kwh_per_kg_co2: 1.0 }, [5.0, 0.75, -6.0]),
        ("Ice miner", PartFunction::IceMiner { kg_regolith_per_day: 300.0, water_fraction: 0.03, kwh_per_kg_water: 1.0 }, [20.0, 0.75, -12.0]),
    ];
    for (n, f, pos) in isru {
        let p = b.part(n, Shape::Block, [2.0, 1.5, 2.0], pos, GREY, "al6061", shell(0.004), f);
        p.equipment_kg = 500.0;
        p.group = "Life support".into();
    }
    let tanks = [
        ("Water tank", Resource::Water, 4_000.0, 100.0, 2_500.0, [3.0, 3.0, 3.0]),
        ("O₂ tank", Resource::Oxygen, 800.0, 20.0, 400.0, [1.5, 1.5, 1.5]),
        ("H₂ tank", Resource::Hydrogen, 50.0, 1.0, 0.0, [2.2, 2.2, 2.2]),
        ("CO₂ buffer", Resource::CarbonDioxide, 200.0, 0.0, 0.0, [1.4, 1.4, 1.4]),
        ("CH₄ tank", Resource::Methane, 2_000.0, 0.0, 0.0, [3.0, 3.0, 3.0]),
        ("N₂ tank", Resource::Nitrogen, 400.0, 10.0, 250.0, [1.6, 1.6, 1.6]),
        ("Food store", Resource::Food, 3_000.0, 0.0, 2_000.0, [3.0, 3.0, 3.0]),
    ];
    let mut x = -6.0;
    for (n, r, cap, min, init, s) in tanks {
        let shape = if r == Resource::Food { Shape::Block } else { Shape::Sphere };
        let p = b.part(n, shape, s, [x, s[1] / 2.0, -14.0], GREY, "al2219", shell(0.004),
            PartFunction::Tank { resource: r, capacity_kg: cap, min_kg: min, initial_kg: init });
        p.group = "Storage".into();
        x += s[0] + 1.0;
    }
    b.d.power_load_w = 8_000.0;
    b.d.cabin_o2_fraction = 0.34 * 56.5 / 70.3;
    b.d
}

pub fn all() -> Vec<Design> {
    vec![launcher(), weather_sat(), comsat(), moon_base(), mars_base()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_validate() {
        for d in all() {
            let errs = d.validate();
            assert!(errs.is_empty(), "{}: {errs:?}", d.name);
        }
    }

    #[test]
    fn launcher_has_enough_thrust() {
        let d = launcher();
        let m = d.mass_properties().mass;
        let sl_thrust = 9.0 * 914e3 * 282.0 / 311.0;
        let twr = sl_thrust / (m * 9.80665);
        assert!(twr > 1.2 && twr < 1.8, "TWR {twr}, mass {m}");
    }
}
