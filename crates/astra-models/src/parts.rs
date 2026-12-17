//! Every part of the base, sized from the design numbers.
//!
//! Each builder works out the part's size with the physics or the
//! spreadsheet rule behind it, writes those steps down as `Spec` lines, and
//! runs `Check`s that say whether the part actually works (does the tank fit,
//! do the racks fit under the ceiling, does the blanket fit on the mast).

use crate::design::BaseDesign;
use crate::mesh::{polygon_area_ratio, Mesh, SEGMENTS};
use std::f64::consts::PI;

pub type Rgba = [f32; 4];
pub const WHITE: Rgba = [0.92, 0.92, 0.90, 1.0];
pub const HAB_SHELL: Rgba = [0.95, 0.95, 0.92, 0.45];
pub const REGOLITH: Rgba = [0.42, 0.41, 0.39, 1.0];
pub const BERM: Rgba = [0.50, 0.48, 0.45, 0.30];
pub const METAL: Rgba = [0.55, 0.57, 0.60, 1.0];
pub const DARK: Rgba = [0.15, 0.16, 0.18, 1.0];
pub const SOLAR: Rgba = [0.07, 0.12, 0.38, 1.0];
pub const GOLD: Rgba = [0.85, 0.66, 0.25, 1.0];
pub const PLANT: Rgba = [0.22, 0.62, 0.28, 1.0];
pub const O2_BLUE: Rgba = [0.55, 0.72, 0.90, 1.0];
pub const HULL: Rgba = [0.75, 0.76, 0.78, 1.0];
/// Rock around a lava tube pit, see-through so the cave shows.
pub const ROCK: Rgba = [0.38, 0.36, 0.34, 0.35];
/// The open space inside a lava tube, a faint blue haze.
pub const CAVE_AIR: Rgba = [0.55, 0.70, 0.95, 0.20];
/// The tube beyond what radar has seen: a fainter haze.
pub const UNMAPPED_AIR: Rgba = [0.70, 0.62, 0.95, 0.10];
/// Boulders and fallen blocks.
pub const ROCK_SOLID: Rgba = [0.33, 0.32, 0.30, 1.0];
/// Ground over a lava tube, see-through so the cave shows.
pub const REGOLITH_SEE_THROUGH: Rgba = [0.42, 0.41, 0.39, 0.35];

/// One coloured mesh inside a part.
#[derive(Clone, Debug)]
pub struct Piece {
    pub name: String,
    pub mesh: Mesh,
    pub color: Rgba,
}

/// A number worked out for a part, and how.
#[derive(Clone, Debug)]
pub struct Spec {
    pub label: String,
    pub value: f64,
    pub unit: &'static str,
    pub how: String,
}

/// A yes/no engineering check on a part.
#[derive(Clone, Debug)]
pub struct Check {
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub name: &'static str,
    /// Short file-safe name, used for the exported file of this part alone.
    pub slug: &'static str,
    pub pieces: Vec<Piece>,
    /// Where the part's origin sits in the base (x east, y up, z south).
    pub position: [f64; 3],
    pub specs: Vec<Spec>,
    pub checks: Vec<Check>,
    /// False for parts that sit inside or around the habitat on purpose,
    /// so the "nothing overlaps" check skips them.
    pub own_footprint: bool,
}

impl Part {
    pub(crate) fn new(name: &'static str, slug: &'static str, position: [f64; 3]) -> Self {
        Self { name, slug, pieces: vec![], position, specs: vec![], checks: vec![], own_footprint: true }
    }
    pub(crate) fn piece(&mut self, name: &str, mesh: Mesh, color: Rgba) {
        self.pieces.push(Piece { name: name.into(), mesh, color });
    }
    pub(crate) fn spec(&mut self, label: &str, value: f64, unit: &'static str, how: &str) {
        self.specs.push(Spec { label: label.into(), value, unit, how: how.into() });
    }
    pub(crate) fn check(&mut self, label: &str, ok: bool, detail: String) {
        self.checks.push(Check { label: label.into(), ok, detail });
    }
    pub fn spec_value(&self, label: &str) -> Option<f64> {
        self.specs.iter().find(|s| s.label == label).map(|s| s.value)
    }
    pub fn triangle_count(&self) -> usize {
        self.pieces.iter().map(|p| p.mesh.triangle_count()).sum()
    }
    /// Footprint on the ground (x and z ranges) in base coordinates.
    pub fn footprint(&self) -> ([f64; 2], [f64; 2]) {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for p in &self.pieces {
            let (a, b) = p.mesh.bounds();
            lo = [lo[0].min(a[0] + self.position[0]), lo[1].min(a[2] + self.position[2])];
            hi = [hi[0].max(b[0] + self.position[0]), hi[1].max(b[2] + self.position[2])];
        }
        (lo, hi)
    }
}

/// Sizes of the habitat that other parts need.
#[derive(Clone, Copy, Debug)]
pub struct HabitatSize {
    pub radius: f64,
    pub wall_height: f64,
    pub berm_thickness: f64,
}

/// Inside volume of a cylinder with a half-sphere on top.
fn domed_volume(r: f64, wall: f64) -> f64 {
    PI * r * r * wall + 2.0 / 3.0 * PI * r.powi(3)
}

/// Solves f(x) = 0 for x in [lo, hi] by halving (f must change sign).
fn bisect(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if (f(lo) < 0.0) == (f(mid) < 0.0) { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

// ---------------------------------------------------------------------------

pub fn habitat(d: &BaseDesign) -> (Part, HabitatSize) {
    let mut p = Part::new("Inflatable habitat", "habitat", [0.0, 0.0, 0.0]);
    p.own_footprint = false;
    let free = d.crew * d.habitable_volume_per_crew_m3;
    let pressurised = free / d.habitable_fraction;
    let r = d.habitat_diameter_m / 2.0;
    let dome = 2.0 / 3.0 * PI * r.powi(3);
    let wall_needed = (pressurised - dome) / (PI * r * r);
    p.spec("Free living space", free, "m3", "crew x habitable_volume_per_crew_m3");
    p.spec("Pressurised volume", pressurised, "m3", "free space / habitable_fraction");
    p.spec("Diameter", d.habitat_diameter_m, "m", "habitat_diameter_m");
    p.check(
        "Dome alone is not bigger than needed",
        wall_needed >= 0.0,
        format!("a {:.1} m dome holds {dome:.0} m3; {pressurised:.0} m3 is needed", d.habitat_diameter_m),
    );
    let wall = wall_needed.max(0.5);
    p.spec("Wall height", wall, "m", "(pressurised - (2/3) pi r^3) / (pi r^2)");
    p.spec("Total height", wall + r, "m", "wall height + dome radius");
    let floor_area = PI * r * r;
    p.spec("Floor area per deck", floor_area, "m2", "pi r^2");
    let decks = ((wall + 0.5 * r) / 2.5).floor().max(1.0);
    p.spec("Decks (2.5 m each)", decks, "", "floor((wall + r/2) / 2.5)");
    p.piece("shell", Mesh::domed_cylinder(r, wall), HAB_SHELL);
    for k in 1..decks as usize {
        let y = 2.5 * k as f64;
        p.piece(&format!("deck {}", k + 1), Mesh::cylinder(r - 0.05, 0.08).translated([0.0, y, 0.0]), METAL);
    }

    // Regolith cover: find the thickness t whose shell holds the sheet's volume.
    let berm_volume = d.berm_mass_kg / d.regolith_density_kg_m3;
    let t = bisect(0.0, 20.0, |t| domed_volume(r + t, wall) - domed_volume(r, wall) - berm_volume);
    let size = HabitatSize { radius: r, wall_height: wall, berm_thickness: t };
    (p, size)
}

pub fn berm(d: &BaseDesign, h: HabitatSize) -> Part {
    let mut p = Part::new("Regolith radiation cover", "regolith_cover", [0.0, 0.0, 0.0]);
    p.own_footprint = false;
    let volume = d.berm_mass_kg / d.regolith_density_kg_m3;
    let areal = h.berm_thickness * d.regolith_density_kg_m3 / 10.0; // kg/m2 -> g/cm2
    p.spec("Regolith volume", volume, "m3", "berm_mass_kg / regolith_density_kg_m3");
    p.spec("Thickness", h.berm_thickness, "m", "solved so the shell over wall and dome holds that volume");
    p.spec("Shielding", areal, "g/cm2", "thickness x density (how radiation shielding is usually compared)");
    p.check(
        "Cover thickness is buildable",
        h.berm_thickness > 0.1,
        format!("{:.2} m of piled regolith", h.berm_thickness),
    );
    p.piece("cover", Mesh::domed_cylinder(h.radius + h.berm_thickness, h.wall_height), BERM);
    p
}

pub fn airlock(d: &BaseDesign, h: HabitatSize) -> Part {
    let r = d.airlock_diameter_m / 2.0;
    let len = h.berm_thickness + d.airlock_length_m;
    let x0 = h.radius - 0.1;
    let mut p = Part::new("Airlock", "airlock", [x0 + len / 2.0, r + 0.05, 0.0]);
    p.own_footprint = false;
    p.spec("Length", len, "m", "cover thickness (tunnel) + airlock_length_m (chamber)");
    p.spec("Chamber volume", PI * r * r * d.airlock_length_m, "m3", "pi r^2 x chamber length");
    p.piece("tube", Mesh::cylinder(r, len).rotated('z', 90.0), WHITE);
    p.piece("hatch", Mesh::cylinder(r * 0.6, 0.1).rotated('z', 90.0).translated([len / 2.0, 0.0, 0.0]), DARK);
    p
}

pub fn greenhouse(d: &BaseDesign, h: HabitatSize) -> Part {
    let mut p = Part::new("Greenhouse racks", "greenhouse", [0.0, 0.0, 0.0]);
    p.own_footprint = false;
    let tray = d.tray_length_m * d.tray_width_m;
    let trays = (d.grow_area_m2 / tray - 1e-9).ceil();
    let racks = (trays / d.tiers_per_rack).ceil();
    let rack_h = d.tiers_per_rack * d.tier_spacing_m;
    p.spec("Trays", trays, "", "ceil(grow_area_m2 / tray area)");
    p.spec("Racks", racks, "", "ceil(trays / tiers_per_rack)");
    p.spec("Growing area built", racks * d.tiers_per_rack * tray, "m2", "racks x tiers x tray area");
    p.spec("Rack height", rack_h, "m", "tiers x tier spacing");

    // Try spots on a grid across the ground floor, with and without a
    // half-step shift (an even number of racks fits best around the centre,
    // an odd number best on it). Keep the layout that fits the most racks.
    let (l, w) = (d.tray_length_m, d.tray_width_m);
    let inner = h.radius - 0.25; // leave room for the wall and its padding
    let (step_x, step_z) = (w + 1.0, l + 0.1); // 1 m aisle between racks
    let mut spots: Vec<(f64, f64, f64, f64)> = vec![];
    for (ox, oz) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)] {
        let mut here = vec![];
        for i in -6i32..=6 {
            for j in -6i32..=6 {
                let x = (i as f64 + ox) * step_x;
                let z = (j as f64 + oz) * step_z;
                let far = (x.abs() + w / 2.0).hypot(z.abs() + l / 2.0);
                if far <= inner {
                    here.push((x.hypot(z), x, z, far));
                }
            }
        }
        if here.len() > spots.len() {
            spots = here;
        }
    }
    spots.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let placed = spots.len().min(racks as usize);
    p.check(
        "Racks fit on the ground floor",
        placed as f64 >= racks,
        format!("{placed} of {racks} racks fit inside a {:.1} m floor", 2.0 * h.radius),
    );
    let mut worst_headroom = f64::INFINITY;
    for &(_, x, z, far) in spots.iter().take(placed) {
        // Ceiling height at the rack's outer corner (under the dome).
        let ceiling = h.wall_height + (h.radius * h.radius - far * far).max(0.0).sqrt();
        let deck = if h.wall_height + 0.5 * h.radius >= 5.0 { 2.5 } else { ceiling };
        worst_headroom = worst_headroom.min(deck.min(ceiling) - rack_h);
        for k in 0..d.tiers_per_rack as usize {
            let y = 0.1 + k as f64 * d.tier_spacing_m;
            p.piece("tray", Mesh::cuboid(w, 0.05, l).translated([x, y, z]), WHITE);
            p.piece("plants", Mesh::cuboid(w * 0.9, 0.18, l * 0.95).translated([x, y + 0.115, z]), PLANT);
        }
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let post = Mesh::cuboid(0.04, rack_h, 0.04).translated([x + sx * (w / 2.0 - 0.02), rack_h / 2.0, z + sz * (l / 2.0 - 0.02)]);
            p.piece("post", post, METAL);
        }
    }
    p.check(
        "Racks fit under the first deck",
        worst_headroom >= 0.0,
        format!("{worst_headroom:.2} m to spare at the tightest rack"),
    );
    p
}

pub fn solar_tower(d: &BaseDesign) -> Part {
    let mut p = Part::new("Vertical solar array tower", "solar_tower", [0.0, 0.0, -d.tower_distance_m]);
    let area = d.solar_w / (d.solar_constant_w_m2 * d.cell_efficiency * d.cell_packing);
    let per_mast = area / d.mast_count;
    let blanket_h = per_mast / d.blanket_width_m;
    p.spec("Blanket area (all masts)", area, "m2", "solar_w / (solar constant x cell efficiency x packing)");
    p.spec("Blanket height per mast", blanket_h, "m", "area per mast / blanket_width_m");
    p.spec(
        "Power check",
        area * d.solar_constant_w_m2 * d.cell_efficiency * d.cell_packing,
        "W",
        "area x 1361 x efficiency x packing; the Sun is near the horizon at the pole, so a vertical blanket turned toward it gets full sunlight",
    );
    p.check(
        "Blanket fits on the mast above the dust",
        blanket_h + d.blanket_ground_clearance_m <= d.mast_height_m,
        format!("{blanket_h:.1} m blanket + {:.1} m clearance on a {:.0} m mast", d.blanket_ground_clearance_m, d.mast_height_m),
    );
    // Vertical blankets only work where the Sun stays low. At the equinox
    // the noon Sun is (90 - |latitude|) degrees above the horizon.
    let lat = crate::lava_tube::latitude(d);
    let noon_sun = 90.0 - lat.abs();
    p.spec("Highest Sun at the site", noon_sun, "deg", "90 - |latitude| (at the equinox)");
    p.check(
        "Vertical blankets suit the site",
        noon_sun <= 10.0,
        if noon_sun <= 10.0 {
            format!("the Sun stays within {noon_sun:.1} deg of the horizon, so it shines straight onto a vertical blanket")
        } else {
            format!("at {lat:.1} deg latitude the noon Sun is {noon_sun:.0} deg up, so a vertical blanket catches little light; use flat arrays that track the Sun")
        },
    );
    let n = d.mast_count as usize;
    for k in 0..n {
        let z = (k as f64 - (n as f64 - 1.0) / 2.0) * (d.blanket_width_m + 4.0);
        let h = d.mast_height_m;
        p.piece("mast", Mesh::cylinder(0.15, h).translated([0.0, h / 2.0, z]), METAL);
        p.piece("footing", Mesh::cuboid(1.6, 0.3, 1.6).translated([0.0, 0.15, z]), DARK);
        let blanket = Mesh::cuboid(0.03, blanket_h, d.blanket_width_m).translated([0.3, h - blanket_h / 2.0 - 0.2, z]);
        p.piece("solar blanket", blanket, SOLAR);
    }
    p
}

pub fn power_cable(d: &BaseDesign, h: HabitatSize) -> Part {
    let start = h.radius + h.berm_thickness;
    let len = (d.tower_distance_m - start).max(0.1);
    let mut p = Part::new("HVDC power cable", "power_cable", [0.0, 0.06, -(start + len / 2.0)]);
    p.own_footprint = false;
    p.spec("Cable run", len, "m", "habitat cover to solar tower, straight along the ground");
    p.check(
        "Cable is long enough",
        len <= d.tether_length_m,
        format!("{len:.0} m run, {:.0} m cable (sheet 02)", d.tether_length_m),
    );
    p.piece("cable", Mesh::cylinder(0.05, len).rotated('x', 90.0), DARK);
    p
}

/// A pressure tank: inside volume `v`, inside radius `r`.
/// Returns (mesh, cylinder length, wall thickness, wall mass).
fn tank(d: &BaseDesign, v: f64, r: f64) -> (Mesh, f64, f64, f64) {
    let sphere = 4.0 / 3.0 * PI * r.powi(3);
    let len = ((v - sphere) / (PI * r * r)).max(0.0);
    // Thin-wall hoop stress: sigma = P r / t, so t = P_burst r / sigma.
    let t = d.tank_pressure_pa * d.tank_burst_factor * r / d.tank_wall_stress_pa;
    let ro = r + t;
    let wall_v = (PI * ro * ro * len + 4.0 / 3.0 * PI * ro.powi(3)) - (PI * r * r * len + sphere);
    (Mesh::capsule(ro, len), len, t, wall_v * d.tank_wall_density_kg_m3)
}

pub fn fuel_cell_tanks(d: &BaseDesign) -> Part {
    let mut p = Part::new("Fuel cell gas tanks", "fuel_cell_tanks", [-2.0, 0.0, 9.0]);
    let r = d.tank_diameter_m / 2.0;
    let v_h2 = d.h2_kg / d.h2_density_kg_m3;
    let v_o2 = d.o2_kg / d.o2_density_kg_m3;
    p.spec("H2 gas volume", v_h2, "m3", "h2_kg / H2 density at storage pressure");
    p.spec("O2 gas volume", v_o2, "m3", "o2_kg / O2 density at storage pressure");
    p.spec("Total gas volume", v_h2 + v_o2, "m3", "sheet 07 has 2.61 m3 for its 17.27 kg of H2");
    let mut wall_mass = 0.0;
    let mut x = 0.0;
    let mut longest = 0.0_f64;
    for (gas, v_total, count, color) in [("H2", v_h2, d.h2_tank_count, WHITE), ("O2", v_o2, d.o2_tank_count, O2_BLUE)] {
        let (mesh, len, t, m) = tank(d, v_total / count, r);
        p.check(
            &format!("{gas} tanks are long enough to be capsules"),
            len > 0.0,
            format!("{len:.2} m of straight wall; 0 means the tank is too wide for its gas"),
        );
        p.spec(&format!("{gas} tank length"), len + 2.0 * (r + t), "m", "straight part + two half-sphere ends");
        p.spec(&format!("{gas} wall thickness"), t * 1000.0, "mm", "P x burst factor x r / allowed stress (hoop stress)");
        longest = longest.max(len + 2.0 * (r + t));
        for _ in 0..count as usize {
            // Lying flat on the ground, pointing along z.
            p.piece(&format!("{gas} tank"), mesh.clone().rotated('x', 90.0).translated([x, r + t + 0.1, 0.0]), color);
            x += 2.0 * (r + t) + 0.15;
            wall_mass += m;
        }
    }
    p.spec(
        "Tank wall mass",
        wall_mass,
        "kg",
        "wall volume x fibre density. Hoop stress only, so this is a lower bound (liners, end bosses and helical wraps add more)",
    );
    p.spec("Sheet 07 tank mass", 1.45 * (d.h2_kg + d.o2_kg), "kg", "1.45 x gas mass, the sheet's rule");
    // Hydrogen burned per hour of darkness at the sheet's life-safety load.
    let s = astra_core::base::BaseSpecs::spreadsheet_design();
    let kg_per_h = s.critical_load_w * s.h2_tank_kg / s.rfc_capacity_wh();
    let night = crate::lava_tube::night_hours(d);
    p.spec("Longest darkness at the site", night, "h", "site_darkness_h on the surface; half a synodic month in a lava tube");
    p.spec("H2 needed for that darkness", kg_per_h * night, "kg", "critical load x hours / (hydrogen energy x 65% fuel cell efficiency)");
    p.check(
        "Fuel cell lasts through the longest darkness",
        d.h2_kg * 1.005 >= kg_per_h * night,
        format!("{:.0} h of power from {:.2} kg of H2; the site's darkness is {night:.0} h", d.h2_kg / kg_per_h, d.h2_kg),
    );
    p.piece("tank cradle", Mesh::cuboid(x + 0.2, 0.1, longest * 0.8).translated([x / 2.0 - r - 0.1, 0.05, 0.0]), METAL);
    p.piece("RFC stacks (size not in sheet)", Mesh::cuboid(1.0, 0.8, 0.8).translated([x + 0.6, 0.4, 0.0]), GOLD);
    p
}

pub fn radiators(d: &BaseDesign) -> Part {
    let mut p = Part::new("Heat radiators", "radiators", [-9.0, 0.0, 0.0]);
    let area = d.heat_load_w / d.radiator_flux_w_m2;
    let len = area / (d.radiator_panel_count * d.radiator_height_m);
    p.spec("Radiator area", area, "m2", "heat_load_w / radiator_flux_w_m2");
    p.spec("Length per panel", len, "m", "area / (panels x panel height)");
    p.check("Radiators reject all the heat", area * d.radiator_flux_w_m2 >= d.heat_load_w - 1e-6, format!("{:.0} W", area * d.radiator_flux_w_m2));
    for k in 0..d.radiator_panel_count as usize {
        let x = k as f64 * 1.5;
        // Edge-on to the Sun, which is always near the horizon at the pole.
        p.piece("panel", Mesh::cuboid(0.05, d.radiator_height_m, len).translated([x, 0.6 + d.radiator_height_m / 2.0, 0.0]), WHITE);
        for s in [-1.0, 1.0] {
            p.piece("leg", Mesh::cuboid(0.08, 0.6, 0.08).translated([x, 0.3, s * len * 0.4]), METAL);
        }
    }
    p
}

fn box_part(name: &'static str, slug: &'static str, pos: [f64; 3], volume: f64, color: Rgba, how: &str) -> Part {
    let mut p = Part::new(name, slug, pos);
    let s = volume.cbrt();
    p.spec("Box side", s, "m", how);
    p.piece("body", Mesh::cuboid(s, s, s).translated([0.0, s / 2.0, 0.0]), color);
    p
}

pub fn battery(d: &BaseDesign) -> Part {
    box_part("Li-ion battery bank", "battery", [6.0, 0.0, 9.0], d.battery_volume_m3, DARK, "cube root of battery_volume_m3 (sheet 02)")
}

pub fn isru_plant(d: &BaseDesign) -> Part {
    let mut p = box_part("ISRU volatiles plant", "isru_plant", [16.0, 0.0, 10.0], d.isru_volume_m3, GOLD, "cube root of isru_volume_m3 (sheet 02)");
    p.piece("hopper", Mesh::cone(0.5, 0.6).rotated('x', 180.0).translated([0.0, d.isru_volume_m3.cbrt() + 0.6, 0.0]), METAL);
    p
}

pub fn flywheel(d: &BaseDesign) -> Part {
    let mut p = Part::new("Flywheel energy store", "flywheel", [9.5, 0.0, 9.0]);
    // A drum as tall as it is wide: V = pi r^2 (2r), so r = (V / 2 pi)^(1/3).
    let r = (d.flywheel_volume_m3 / (2.0 * PI)).cbrt();
    p.spec("Drum diameter", 2.0 * r, "m", "drum as tall as wide holding flywheel_volume_m3");
    p.piece("drum", Mesh::cylinder(r, 2.0 * r).translated([0.0, r, 0.0]), METAL);
    p
}

pub fn comms(d: &BaseDesign) -> Part {
    let mut p = Part::new("Comms mast and laser terminal", "comms", [-7.0, 0.0, 8.0]);
    let mast = 4.0;
    p.spec("Dish diameter", d.dish_diameter_m, "m", "dish_diameter_m");
    // Earth hangs almost still in the lunar sky, over the point at 0 N 0 E.
    // Its height above the horizon is 90 deg minus the arc from that point.
    let (lat, lon) = if d.in_lava_tube() {
        let pit = crate::lava_tube::pit_for(d).0;
        (pit.lat_deg, pit.lon_deg)
    } else {
        (d.site_latitude_deg, 0.0)
    };
    let arc = (lat.to_radians().cos() * lon.to_radians().cos()).clamp(-1.0, 1.0).acos().to_degrees();
    let earth_up = 90.0 - arc;
    p.spec("Earth above the horizon", earth_up, "deg", "90 - arc from the point under Earth (0 N, 0 E); it wobbles about 7 deg (libration)");
    p.check(
        "Earth is in view for direct radio",
        earth_up > -6.0,
        if earth_up > 7.0 {
            format!("Earth is {earth_up:.0} deg up all month (it rocks by about 7 deg)")
        } else if earth_up > -6.0 {
            format!("Earth is {earth_up:.1} deg up and rocks by about 7 deg, so it dips below the horizon part of each month; plan a relay or a tall mast")
        } else {
            format!("Earth is {:.0} deg below the horizon: this is the far side, so every message needs a relay satellite", -earth_up)
        },
    );
    p.piece("mast", Mesh::cylinder(0.08, mast).translated([0.0, mast / 2.0, 0.0]), METAL);
    p.piece("dish", Mesh::cone(d.dish_diameter_m / 2.0, 0.25).rotated('x', -90.0).translated([0.0, mast, -0.1]), WHITE);
    p.piece("laser terminal", Mesh::cuboid(0.4, 0.4, 0.4).translated([0.0, mast - 0.8, 0.0]), GOLD);
    p.piece("footing", Mesh::cuboid(0.8, 0.2, 0.8).translated([0.0, 0.1, 0.0]), DARK);
    p
}

fn wheels(p: &mut Part, x_half: f64, z_half: f64, r: f64, wid: f64) {
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        p.piece("wheel", Mesh::cylinder(r, wid).rotated('x', 90.0).translated([sx * x_half, r, sz * z_half]), DARK);
    }
}

pub fn rover() -> Part {
    let mut p = Part::new("Utility rover (generic shape)", "rover", [12.0, 0.0, -6.0]);
    p.spec("Size", 3.0, "m long", "generic placeholder until the team picks a rover");
    p.piece("chassis", Mesh::cuboid(3.0, 0.35, 1.8).translated([0.0, 0.75, 0.0]), WHITE);
    p.piece("cargo bed", Mesh::cuboid(1.2, 0.4, 1.6).translated([-0.7, 1.12, 0.0]), METAL);
    wheels(&mut p, 1.1, 1.05, 0.4, 0.25);
    p
}

pub fn excavator() -> Part {
    let mut p = Part::new("ISRU excavator (drum-digger shape)", "excavator", [16.0, 0.0, 4.0]);
    p.spec("Size", 2.6, "m long", "generic counter-rotating drum digger, placeholder");
    p.piece("chassis", Mesh::cuboid(1.4, 0.4, 0.9).translated([0.0, 0.6, 0.0]), GOLD);
    for s in [-1.0, 1.0] {
        p.piece("digging drum", Mesh::cylinder(0.35, 0.9).rotated('x', 90.0).translated([s * 0.95, 0.35, 0.0]), METAL);
    }
    p
}

pub fn lander(d: &BaseDesign) -> Part {
    let mut p = Part::new("Starship HLS (outer size only)", "lander", [d.lander_distance_m, 0.0, 0.0]);
    let r = d.lander_diameter_m / 2.0;
    let nose = 0.2 * d.lander_height_m;
    let body = d.lander_height_m - nose;
    p.spec("Distance from habitat", d.lander_distance_m, "m", "lander_distance_m");
    p.spec("Height", d.lander_height_m, "m", "sheet 11");
    p.piece("body", Mesh::cylinder(r, body).translated([0.0, body / 2.0, 0.0]), HULL);
    p.piece("nose", Mesh::cone(r, nose).translated([0.0, body, 0.0]), HULL);
    p
}

pub fn ground(size: f64) -> Part {
    let mut p = Part::new("Ground", "ground", [0.0, 0.0, 0.0]);
    p.own_footprint = false;
    p.piece("regolith", Mesh::cuboid(size, 0.2, size).translated([0.0, -0.1, 0.0]), REGOLITH);
    p
}

/// Round ground with a hole for a pit, see-through so the cave shows.
pub fn ground_with_pit(size: f64, hole_radius: f64) -> Part {
    let mut p = Part::new("Ground", "ground", [0.0, 0.0, 0.0]);
    p.own_footprint = false;
    let outer = size / 2.0;
    let ring = Mesh::ring(&[(hole_radius, -0.2), (outer, -0.2), (outer, 0.0), (hole_radius, 0.0)]);
    p.piece("regolith", ring, REGOLITH_SEE_THROUGH);
    p
}

/// The whole base, every part placed.
pub struct Base {
    pub design: BaseDesign,
    pub habitat: HabitatSize,
    pub parts: Vec<Part>,
    /// Checks that involve more than one part.
    pub site_checks: Vec<Check>,
}

pub fn build_base(d: &BaseDesign) -> Base {
    use crate::lava_tube;
    let tube = d.in_lava_tube();
    let (mut hab, mut h) = habitat(d);
    if tube {
        // The cave roof does the shielding, so there is no regolith cover.
        h.berm_thickness = 0.0;
    }
    crate::shelter::habitat_wall(d, h, &mut hab);
    let mut parts = vec![hab];
    if !tube {
        parts.push(berm(d, h));
    }
    parts.extend([
        airlock(d, h),
        greenhouse(d, h),
        solar_tower(d),
        power_cable(d, h),
        fuel_cell_tanks(d),
        radiators(d),
        battery(d),
        flywheel(d),
        isru_plant(d),
        excavator(),
        comms(d),
        rover(),
        lander(d),
        crate::shelter::emergency_tent(d),
        crate::shelter::wall_panels(d, h),
    ]);
    let mut site_checks = vec![];

    let (pit, pit_check) = lava_tube::pit_for(d);
    let tube_shape = lava_tube::Tube::new(d, &pit);
    if tube {
        site_checks.extend(pit_check);
        // Living, storage and power parts go into the cave; parts that need
        // the sky (sunlight, cold space for radiators, Earth for the dish) or
        // that work the regolith stay on the surface beside the pit.
        const CAVE: [&str; 7] = ["habitat", "airlock", "greenhouse", "fuel_cell_tanks", "battery", "flywheel", "isru_plant"];
        let max_x = parts
            .iter()
            .filter(|p| CAVE.contains(&p.slug))
            .map(|p| p.footprint().1[0])
            .fold(f64::NEG_INFINITY, f64::max);
        // The east end of the base starts 5 m inside the cave mouth.
        let shift_x = tube_shape.mouth_x - 5.0 - max_x;
        let beside = pit.funnel_radius() + 20.0;
        for p in parts.iter_mut() {
            if CAVE.contains(&p.slug) {
                // Each part sits on the floor where it is, following the
                // tube's bend and its downhill slope.
                let x = p.position[0] + shift_x;
                let s = tube_shape.mouth_x - x;
                p.position = lava_tube::place_in_tube(&tube_shape, [x, p.position[1], p.position[2]], s);
            } else if p.slug == "solar_tower" {
                p.position[2] = -(pit.funnel_radius() + d.tower_distance_m);
            } else if ["radiators", "comms", "rover", "excavator", "emergency_tent", "wall_panels"].contains(&p.slug) {
                p.position[2] += beside;
            }
        }
        let fits: Vec<Check> = parts.iter().filter(|p| CAVE.contains(&p.slug)).map(|p| lava_tube::fit_check(&tube_shape, p)).collect();
        site_checks.extend(fits);
        let hab_east = parts[0].position[0] + h.radius;
        let cave_parts: Vec<_> = parts.iter().filter(|p| CAVE.contains(&p.slug)).map(|p| p.footprint()).collect();
        parts.retain(|p| p.slug != "power_cable");
        parts.push(lava_tube::cable_route(d, &pit, &tube_shape, tube_shape.mouth_x - hab_east));
        parts.push(lava_tube::pit_part(d, &pit, &tube_shape, &cave_parts));
        parts.push(lava_tube::lift_part(&pit));
    }

    // Every free-standing part must clear the habitat (and its regolith
    // cover), and no two parts on the same level may overlap.
    let centre = parts[0].position;
    let fp: Vec<_> = parts.iter().map(|p| (p.name, p.own_footprint, p.footprint(), p.position[1])).collect();
    for (name, own, (lo, hi), y) in &fp {
        if !own || (y - centre[1]).abs() > 5.0 {
            continue;
        }
        let nearest_x = centre[0].clamp(lo[0], hi[0]) - centre[0];
        let nearest_z = centre[2].clamp(lo[1], hi[1]) - centre[2];
        let gap = nearest_x.hypot(nearest_z) - (h.radius + h.berm_thickness);
        site_checks.push(Check {
            label: if tube { format!("{name} clears the habitat") } else { format!("{name} clears the regolith cover") },
            ok: gap >= 1.0,
            detail: format!("{gap:.1} m gap"),
        });
    }
    for i in 0..fp.len() {
        for j in i + 1..fp.len() {
            let (a, b) = (&fp[i], &fp[j]);
            if !a.1 || !b.1 || (a.3 - b.3).abs() > 5.0 {
                continue;
            }
            let overlap = a.2 .0[0] < b.2 .1[0] && b.2 .0[0] < a.2 .1[0] && a.2 .0[1] < b.2 .1[1] && b.2 .0[1] < a.2 .1[1];
            if overlap {
                site_checks.push(Check { label: format!("{} and {} overlap", a.0, b.0), ok: false, detail: "move one of them".into() });
            }
        }
    }
    let span = 2.0 * (d.lander_distance_m.max(d.tower_distance_m) + 60.0);
    let ground_part = if d.has_craters() {
        // Craters everywhere except where something stands on the surface
        // (a circle round each part's footprint, 5 m wider).
        let keep: Vec<crate::terrain::Keepout> = parts
            .iter()
            .filter(|p| p.position[1].abs() < 5.0 && !matches!(p.slug, "lava_pit" | "cargo_lift"))
            .flat_map(|p| {
                // Long thin parts (the cable) get a row of circles.
                let (lo, hi) = p.footprint();
                let (dx, dz) = (hi[0] - lo[0], hi[1] - lo[1]);
                let n = (dx.max(dz) / dx.min(dz).max(4.0)).ceil().max(1.0) as usize;
                (0..n).map(move |k| {
                    let t = (k as f64 + 0.5) / n as f64;
                    let (x, z) = if dx >= dz { (lo[0] + t * dx, (lo[1] + hi[1]) / 2.0) } else { ((lo[0] + hi[0]) / 2.0, lo[1] + t * dz) };
                    let half = if dx >= dz { (dx / n as f64).hypot(dz) / 2.0 } else { dx.hypot(dz / n as f64) / 2.0 };
                    (x, z, half + 5.0)
                })
            })
            .collect();
        let inner = if tube { pit.funnel_radius() } else { 0.0 };
        let keep_pit: Vec<_> = if tube { keep.into_iter().chain([(0.0, 0.0, pit.funnel_radius() + 10.0)]).collect() } else { keep };
        // Regolith is about 4-5 m deep on the maria (where the pits are) and
        // about 10-15 m in the highlands (the polar site). Seismic and radar
        // results summed up in the Lunar Sourcebook (Heiken et al. 1991).
        let (depth, why) = if tube { (5.0, "mare (lava plain): about 4 to 5 m (Lunar Sourcebook)") } else { (10.0, "highlands, like the polar site: about 10 to 15 m (Lunar Sourcebook)") };
        let field = crate::terrain::crater_field(inner, span / 2.0, &keep_pit, depth, d.terrain_seed);
        crate::terrain::cratered_ground(&field, d.terrain_seed, if tube { REGOLITH_SEE_THROUGH } else { REGOLITH }, ROCK_SOLID, why)
    } else if tube {
        ground_with_pit(span, pit.funnel_radius())
    } else {
        ground(span)
    };
    parts.insert(0, ground_part);
    Base { design: d.clone(), habitat: h, parts, site_checks }
}

impl Base {
    /// Every check, part by part, then the site checks.
    pub fn all_checks(&self) -> Vec<(&str, &Check)> {
        let mut v: Vec<(&str, &Check)> = vec![];
        for p in &self.parts {
            for c in &p.checks {
                v.push((p.name, c));
            }
        }
        for c in &self.site_checks {
            v.push(("Site layout", c));
        }
        v
    }

    pub fn part(&self, slug: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.slug == slug)
    }
}

/// Mesh volumes are a little smaller than true round shapes; this factor
/// is how much (for comparing them with formulas in tests).
pub fn round_mesh_factor() -> f64 {
    polygon_area_ratio(SEGMENTS)
}
