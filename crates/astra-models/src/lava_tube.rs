//! Real lunar lava tubes.
//!
//! Lava tubes are tunnels left behind when the outside of a lava river
//! cooled into a roof and the molten rock inside drained away. Where part
//! of a roof fell in, there is a "pit": a hole you can see from orbit. NASA's
//! Lunar Reconnaissance Orbiter camera team has mapped over 200 pits, and a
//! few open sideways into caves under overhangs.
//!
//! The sizes below are measured, not made up:
//!
//! - Pit sizes: LROC Pits Atlas (https://lroc.im-ldi.com/atlases/pits).
//! - The cave under the Mare Tranquillitatis pit: Carrer et al. 2024,
//!   "Radar evidence of an accessible cave conduit on the Moon below the
//!   Mare Tranquillitatis pit", Nature Astronomy 8, 1119. Orbital radar
//!   shows a conduit at least 45 m wide running 30 to 80 m from the pit.
//! - How wide a tube can be and still stand: Blair et al. 2017, "The
//!   structural stability of lunar lava tubes", Icarus 282. With a 3:1
//!   width-to-height shape, even a 2 m roof can hold up tubes a kilometre
//!   or more wide.
//!
//! Only the Mare Tranquillitatis cave has been measured. For the other two
//! pits the cave settings are a guess based on it.

use crate::design::BaseDesign;
use crate::mesh::Mesh;
use crate::parts::{Check, Part, CAVE_AIR, DARK, METAL, REGOLITH, ROCK, WHITE};
use astra_core::body::CelestialBody;
use std::f64::consts::PI;

/// One measured pit. Lengths in metres, latitude north positive,
/// longitude east positive.
#[derive(Clone, Copy, Debug)]
pub struct Pit {
    pub name: &'static str,
    pub lat_deg: f64,
    pub lon_deg: f64,
    /// Inner (vertical-walled) pit, average of the atlas's smallest and
    /// largest width.
    pub diameter_m: f64,
    /// The sloping funnel around it.
    pub funnel_diameter_m: f64,
    pub funnel_depth_m: f64,
    /// Inner pit depth, from the bottom of the funnel to the floor.
    pub inner_depth_m: f64,
    /// True only where a cave beyond the pit has been measured.
    pub cave_measured: bool,
    pub source: &'static str,
}

impl Pit {
    pub fn radius(&self) -> f64 { self.diameter_m / 2.0 }
    pub fn funnel_radius(&self) -> f64 { self.funnel_diameter_m / 2.0 }
    /// Surface to floor.
    pub fn floor_depth(&self) -> f64 { self.funnel_depth_m + self.inner_depth_m }
}

pub const PITS: [Pit; 3] = [
    Pit {
        name: "Mare Tranquillitatis pit",
        lat_deg: 8.3355,
        lon_deg: 33.222,
        diameter_m: 94.0,         // 88 to 100 m
        funnel_diameter_m: 143.0, // 140 to 146 m
        funnel_depth_m: 20.0,
        inner_depth_m: 105.0,
        cave_measured: true,
        source: "LROC Pits Atlas no. 3; cave from Carrer et al. 2024",
    },
    Pit {
        name: "Marius Hills pit",
        lat_deg: 14.0917,
        lon_deg: 303.2299,
        diameter_m: 52.0,        // 49 to 55 m
        funnel_diameter_m: 85.5, // 79 to 92 m
        funnel_depth_m: 10.0,
        inner_depth_m: 40.0, // stereo model
        cave_measured: false,
        source: "LROC Pits Atlas no. 1",
    },
    Pit {
        name: "Mare Ingenii pit",
        lat_deg: -35.9494,
        lon_deg: 166.0559,
        diameter_m: 87.5,         // 71 to 104 m
        funnel_diameter_m: 168.5, // 157 to 180 m
        funnel_depth_m: 30.0,     // 20 to 40 m around the rim
        inner_depth_m: 35.0,      // rim to floor is up to 65 m
        cave_measured: false,
        source: "LROC Pits Atlas no. 6",
    },
];

/// Hours from one sunrise to the next anywhere away from the poles: one
/// synodic month, 29.53 days.
pub const SYNODIC_MONTH_H: f64 = 29.530_589 * 24.0;

/// Mean radius of the Moon (km).
const MOON_RADIUS_KM: f64 = 1_737.4;

/// The pit the design names, and a failed check if the number is not 1-3.
pub fn pit_for(d: &BaseDesign) -> (Pit, Option<Check>) {
    let k = d.pit.round() as i64;
    if (1..=3).contains(&k) && (d.pit - k as f64).abs() < 1e-9 {
        (PITS[k as usize - 1], None)
    } else {
        let c = Check {
            label: "Pit number is 1, 2 or 3".into(),
            ok: false,
            detail: format!("pit = {} is not in the list; showing pit 1", d.pit),
        };
        (PITS[0], Some(c))
    }
}

/// Longest darkness at the base: half a synodic month away from the poles.
pub fn night_hours(d: &BaseDesign) -> f64 {
    if d.in_lava_tube() { SYNODIC_MONTH_H / 2.0 } else { d.site_darkness_h }
}

/// Latitude of the base.
pub fn latitude(d: &BaseDesign) -> f64 {
    if d.in_lava_tube() { pit_for(d).0.lat_deg } else { d.site_latitude_deg }
}

/// Half an ellipse, `w` wide and `h` high, as (z, y) points from one side
/// over the top to the other: the inside of a lava tube.
pub fn cave_outline(w: f64, h: f64, steps: usize) -> Vec<(f64, f64)> {
    (0..=steps)
        .map(|k| {
            let a = PI * k as f64 / steps as f64;
            (w / 2.0 * a.cos(), h * a.sin())
        })
        .collect()
}

/// Where the cave starts: the pit wall, at the cave's edges.
fn cave_mouth_x(pit: &Pit, w: f64) -> f64 {
    let r = pit.radius();
    -(r * r - (w / 2.0).powi(2)).max(0.0).sqrt()
}

/// The pit, the cave beyond it to the west, and the floor.
/// The pit's centre is the origin; the floor is at y = -floor depth.
pub fn pit_part(d: &BaseDesign, pit: &Pit) -> Part {
    let mut p = Part::new("Lava tube pit and cave", "lava_pit", [0.0, 0.0, 0.0]);
    p.own_footprint = false;
    let (r, rf) = (pit.radius(), pit.funnel_radius());
    let floor = pit.floor_depth();
    let (w, h, len) = (d.cave_width_m, d.cave_height_m, d.cave_length_m);
    let roof = floor - h;

    p.spec("Pit", PITS.iter().position(|x| x.name == pit.name).unwrap() as f64 + 1.0, "", pit.name);
    p.spec("Latitude", pit.lat_deg, "deg", pit.source);
    p.spec("Longitude (east)", pit.lon_deg, "deg", pit.source);
    p.spec("Pit diameter", pit.diameter_m, "m", "average of the atlas's smallest and largest width");
    p.spec("Funnel diameter", pit.funnel_diameter_m, "m", "the sloping rim around the pit");
    p.spec("Depth to floor", floor, "m", "funnel depth + inner pit depth");
    p.spec(
        "Distance from the south pole",
        (90.0 + pit.lat_deg).to_radians() * MOON_RADIUS_KM,
        "km",
        "arc along the surface: (90 + latitude) x pi/180 x 1737.4 km. The team's site is at the pole",
    );
    p.spec("Cave width", w, "m", if pit.cave_measured { "cave_width_m (radar: at least 45 m)" } else { "cave_width_m (not measured for this pit)" });
    p.spec("Cave height", h, "m", "cave_height_m (not measured anywhere yet)");
    p.spec("Cave length", len, "m", "cave_length_m, from the pit's west wall");
    p.spec("Cave floor area", w * len, "m2", "width x length (flat floor)");
    p.spec("Roof thickness", roof, "m", "depth to floor - cave height");
    p.spec(
        "Roof shielding",
        roof * d.basalt_density_kg_m3 / 10.0,
        "g/cm2",
        "roof thickness x basalt density; compare with the regolith cover in the surface design",
    );
    p.spec("Night length", SYNODIC_MONTH_H / 2.0, "h", "half a synodic month (29.53 days); only the poles have short nights");
    p.spec(
        "Cave temperature",
        17.0,
        "deg C",
        "about 290 K in the shaded part of the Mare Tranquillitatis pit all month (Horvath et al. 2022, from LRO Diviner data)",
    );

    p.check(
        "Roof is thick enough to stay up",
        roof >= 2.0,
        format!("{roof:.0} m of basalt; Blair et al. 2017 found 2 m holds tubes over a kilometre wide"),
    );
    p.check(
        "Cave is no wider than lunar tubes can stand",
        w <= 5_000.0 && h > 0.0 && w > 0.0,
        format!("{w:.0} m wide; Blair et al. 2017 put the limit near 5 km"),
    );

    // Rock around the pit: a funnel sloping down to the vertical inner wall.
    // Drawn see-through so you can look into the cave from outside.
    // A 4 m skin of rock that follows the pit wall and the funnel.
    let f = pit.funnel_depth_m;
    let walls = Mesh::ring(&[(r, -floor - 1.0), (r + 4.0, -floor - 1.0), (r + 4.0, -f - 4.0), (rf + 4.0, -0.2), (rf, 0.0), (r, -f)]);
    p.piece("rock walls", walls, ROCK);

    // The floor of the pit and the cave.
    let x0 = -(r + len) - 2.0;
    let x1 = r + 2.0;
    let half_z = r.max(w / 2.0) + 2.0;
    let slab = Mesh::cuboid(x1 - x0, 1.0, 2.0 * half_z).translated([(x0 + x1) / 2.0, -floor - 0.5, 0.0]);
    p.piece("floor", slab, REGOLITH);

    // The open space inside the tube, from the pit wall westward.
    let mouth = cave_mouth_x(pit, w);
    let start = -(r + len);
    let mut outline = cave_outline(w, h, 48);
    outline.reverse();
    let space = Mesh::extrude(&outline, mouth - start).translated([start, -floor, 0.0]);
    p.piece("cave space", space, CAVE_AIR);
    p
}

/// A cargo lift down the pit's north wall.
pub fn lift_part(pit: &Pit) -> Part {
    let floor = pit.floor_depth();
    let z = -pit.radius() + 2.0;
    let mut p = Part::new("Cargo lift", "cargo_lift", [0.0, -floor, z]);
    p.own_footprint = false;
    let g = CelestialBody::moon().surface_gravity();
    p.spec("Lift height", floor, "m", "pit floor to surface");
    p.spec("Energy to lift 1 t", 1000.0 * g * floor / 3600.0, "Wh", "m g h = 1000 kg x 1.62 m/s2 x height, in Wh. Small: lunar gravity is one sixth of Earth's");
    p.spec("Ride time at 1 m/s", floor / 60.0, "min", "height / 1 m/s");
    let mast_h = floor + 4.0;
    p.piece("tower", Mesh::cuboid(0.8, mast_h, 0.8).translated([0.0, mast_h / 2.0, 0.0]), METAL);
    p.piece("platform", Mesh::cuboid(3.0, 0.2, 3.0).translated([0.0, 0.1, 1.9]), WHITE);
    p.piece("headframe", Mesh::cuboid(4.0, 0.5, 0.8).translated([0.0, mast_h - 0.25, 0.0]), METAL);
    p
}

/// The power cable from the solar tower on the surface, down the pit's
/// north wall, across the floor, and into the cave to the habitat.
pub fn cable_route(d: &BaseDesign, pit: &Pit, habitat_x: f64, habitat_r: f64) -> Part {
    let mut p = Part::new("HVDC power cable", "power_cable", [0.0, 0.0, 0.0]);
    p.own_footprint = false;
    let (r, rf, f, floor) = (pit.radius(), pit.funnel_radius(), pit.funnel_depth_m, pit.floor_depth());
    let y = 0.06;
    let cyl = |len: f64| Mesh::cylinder(0.05, len.max(0.01));
    // 1. Along the surface from the tower to the funnel's edge.
    let surface = d.tower_distance_m;
    p.piece("cable", cyl(surface).rotated('x', 90.0).translated([0.0, y, -(rf + surface / 2.0)]), DARK);
    // 2. Down the funnel slope.
    let slope = (rf - r).hypot(f);
    let tilt = (-(rf - r)).atan2(f).to_degrees();
    p.piece("cable", cyl(slope).rotated('x', tilt).translated([0.0, -f / 2.0 + y, -(r + rf) / 2.0]), DARK);
    // 3. Down the vertical wall.
    let drop = floor - f;
    p.piece("cable", cyl(drop).translated([0.0, -f - drop / 2.0, -r]), DARK);
    // 4. Across the pit floor to its middle, then 5. west into the cave.
    p.piece("cable", cyl(r).rotated('x', 90.0).translated([0.0, -floor + y, -r / 2.0]), DARK);
    let west = (habitat_x.abs() - habitat_r).max(0.01);
    p.piece("cable", cyl(west).rotated('z', 90.0).translated([-west / 2.0, -floor + y, 0.0]), DARK);
    let total = surface + slope + drop + r + west;
    p.spec("Cable run", total, "m", "surface + funnel slope + pit wall + pit floor + cave floor");
    p.check(
        "Cable is long enough",
        total <= d.tether_length_m,
        format!("{total:.0} m run, {:.0} m cable (sheet 02)", d.tether_length_m),
    );
    p
}

/// Checks that a part placed in the cave sits inside the tube: within its
/// length, and under the arched roof at its widest point.
pub fn fit_check(d: &BaseDesign, pit: &Pit, part: &Part) -> Check {
    let (w, h) = (d.cave_width_m, d.cave_height_m);
    let floor = -pit.floor_depth();
    let (start, end) = (-(pit.radius() + d.cave_length_m), cave_mouth_x(pit, w));
    let mut worst = f64::INFINITY; // smallest gap between the part and the rock
    for piece in &part.pieces {
        let (lo, hi) = piece.mesh.bounds();
        let lo = [lo[0] + part.position[0], lo[1] + part.position[1], lo[2] + part.position[2]];
        let hi = [hi[0] + part.position[0], hi[1] + part.position[1], hi[2] + part.position[2]];
        let z = lo[2].abs().max(hi[2].abs());
        let s = 1.0 - (2.0 * z / w).powi(2);
        let roof_here = if s > 0.0 { floor + h * s.sqrt() } else { f64::NEG_INFINITY };
        worst = worst.min(roof_here - hi[1]).min(lo[0] - start).min(end - hi[0]);
    }
    Check {
        label: format!("{} fits in the lava tube", part.name),
        ok: worst >= 0.0,
        detail: if worst.is_finite() { format!("{worst:.1} m to spare at the tightest point") } else { "sticks out past the cave walls".into() },
    }
}
