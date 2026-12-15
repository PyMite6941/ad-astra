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
use crate::mesh::{Mesh, ProfileSeg, SEGMENTS};
use crate::parts::{Check, Part, CAVE_AIR, DARK, METAL, REGOLITH, ROCK, ROCK_SOLID, UNMAPPED_AIR, WHITE};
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
    /// How far the floor-level wall reaches back under the rim, so the pit
    /// is bell-shaped. Zero where none has been measured.
    pub overhang_m: f64,
    /// True only where a cave beyond the pit has been measured.
    pub cave_measured: bool,
    pub source: &'static str,
}

impl Pit {
    pub fn radius(&self) -> f64 { self.diameter_m / 2.0 }
    pub fn funnel_radius(&self) -> f64 { self.funnel_diameter_m / 2.0 }
    /// Surface to floor.
    pub fn floor_depth(&self) -> f64 { self.funnel_depth_m + self.inner_depth_m }
    /// Radius of the pit at floor level, under the overhang.
    pub fn floor_radius(&self) -> f64 { self.radius() + self.overhang_m }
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
        overhang_m: 12.5, // 10 to 15 m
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
        overhang_m: 0.0,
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
        overhang_m: 0.0,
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

// ---------------------------------------------------------------------------
// The shape of a drained lava tube.
//
// What a drained tube looks like comes from tubes on Earth that people have
// walked through (in Hawaii, Iceland and the Canary Islands) and from the
// Moon's sinuous rilles, which are thought to be tubes and channels whose
// roofs fell in:
//
// - The floor is flat: it is the top of the last lava that cooled in place
//   as the rest drained away.
// - Along the walls are ledges ("lava benches") left where the lava stood
//   for a while at one level, and the roof is an arch.
// - The tube is not a straight pipe. It winds like a river, and its width
//   and height change along the way.
// - The floor runs downhill, the way the lava flowed.
// - Where the roof fell in (the pit), its broken blocks lie in a pile on
//   the floor, and loose blocks lie along the walls.

/// The arch springs from this fraction of the height; the flat floor is
/// this fraction of the width; the ledges stick out this far.
const SPRING: f64 = 0.28;
const FLOOR_FRACTION: f64 = 0.84;
const BENCH: f64 = 0.03;
/// Sections are drawn this far apart along the tube (m).
const SECTION_STEP: f64 = 2.0;

/// The tube's shape along its length. `s` is the distance west from the
/// pit's wall (m): 0 at the cave mouth, the radar-measured part runs to
/// `measured`, and the drawn guess continues to `measured + unmapped`.
#[derive(Clone, Debug)]
pub struct Tube {
    /// x of the pit wall at floor level, where s = 0.
    pub mouth_x: f64,
    /// Floor height at the mouth.
    pub floor0: f64,
    pub width: f64,
    pub height: f64,
    pub measured: f64,
    pub unmapped: f64,
    pub meander: f64,
    pub wavelength: f64,
    pub slope: f64,
    phases: [f64; 6],
}

impl Tube {
    pub fn new(d: &BaseDesign, pit: &Pit) -> Tube {
        let mut rng = crate::terrain::Rng::new(d.terrain_seed + 100.0);
        let phases = [0; 6].map(|_| rng.between(0.0, 2.0 * PI));
        Tube {
            mouth_x: -pit.floor_radius(),
            floor0: -pit.floor_depth(),
            width: d.cave_width_m,
            height: d.cave_height_m,
            measured: d.cave_length_m,
            unmapped: d.tube_unmapped_m.max(0.0),
            meander: d.tube_meander_m,
            wavelength: d.tube_meander_wavelength_m.max(1.0),
            slope: d.tube_slope_deg.to_radians().tan(),
            phases,
        }
    }

    /// A smooth wobble from 0 to 1 along the tube (three waves mixed).
    fn wobble(&self, s: f64, k: usize) -> f64 {
        let p = &self.phases[3 * k..3 * k + 3];
        let w = 0.5 * (2.0 * PI * s / 37.0 + p[0]).sin() + 0.3 * (2.0 * PI * s / 61.0 + p[1]).sin() + 0.2 * (2.0 * PI * s / 97.0 + p[2]).sin();
        0.5 + 0.5 * w
    }

    pub fn x(&self, s: f64) -> f64 { self.mouth_x - s }
    /// The middle line swings sideways, starting straight out of the pit.
    pub fn centre_z(&self, s: f64) -> f64 { self.meander * (1.0 - (2.0 * PI * s / self.wavelength).cos()) }
    fn centre_dz(&self, s: f64) -> f64 { self.meander * 2.0 * PI / self.wavelength * (2.0 * PI * s / self.wavelength).sin() }
    pub fn floor_y(&self, s: f64) -> f64 { self.floor0 - s.max(0.0) * self.slope }
    /// Width never drops below the setting (the radar's "at least 45 m");
    /// it widens by up to 15% in places.
    pub fn width_at(&self, s: f64) -> f64 { self.width * (1.0 + 0.15 * self.wobble(s, 0)) }
    /// Height wanders 10% either side of the setting.
    pub fn height_at(&self, s: f64) -> f64 { self.height * (0.9 + 0.2 * self.wobble(s, 1)) }
    /// Half the width of the flat floor.
    pub fn floor_half(&self, s: f64) -> f64 { FLOOR_FRACTION * self.width_at(s) / 2.0 }

    /// Room above the floor at a sideways distance `lateral` from the middle.
    pub fn headroom(&self, s: f64, lateral: f64) -> f64 {
        let (w, h) = (self.width_at(s), self.height_at(s));
        let q = 1.0 - (2.0 * lateral / w).powi(2);
        if q <= 0.0 {
            return 0.0;
        }
        SPRING * h + (1.0 - SPRING) * h * q.sqrt()
    }

    /// The tube's cross-section at `s`, as (sideways, up) points going
    /// round: floor edge, lower wall, ledge, upper wall, arch, and down the
    /// other side.
    pub fn outline(&self, s: f64) -> Vec<(f64, f64)> {
        let (w, h) = (self.width_at(s), self.height_at(s));
        let fh = self.floor_half(s);
        let mut right = vec![(fh, 0.0), (fh + BENCH * w, 0.2 * h), (w / 2.0, 0.22 * h)];
        let arch: Vec<(f64, f64)> = (0..=24)
            .map(|k| {
                let a = PI * k as f64 / 24.0;
                (w / 2.0 * a.cos(), SPRING * h + (1.0 - SPRING) * h * a.sin())
            })
            .collect();
        let left: Vec<(f64, f64)> = right.iter().rev().map(|&(l, u)| (-l, u)).collect();
        right.extend(arch);
        right.extend(left);
        right
    }

    /// Area of the cross-section (shoelace formula).
    pub fn area_at(&self, s: f64) -> f64 {
        let o = self.outline(s);
        let n = o.len();
        (0..n).map(|i| o[i].0 * o[(i + 1) % n].1 - o[(i + 1) % n].0 * o[i].1).sum::<f64>().abs() / 2.0
    }

    /// Turns a (sideways, up) point of the section at `s` into a 3D point.
    pub fn point(&self, s: f64, lateral: f64, up: f64) -> [f64; 3] {
        let dz = self.centre_dz(s);
        let len = (1.0 + dz * dz).sqrt();
        // Sideways is level and square to the direction the tube runs.
        [self.x(s) + lateral * dz / len, self.floor_y(s) + up, self.centre_z(s) + lateral / len]
    }

    /// Distances along the tube from `a` to `b`, about SECTION_STEP apart.
    fn stations(a: f64, b: f64) -> Vec<f64> {
        let n = ((b - a) / SECTION_STEP).ceil().max(1.0) as usize;
        (0..=n).map(|k| a + (b - a) * k as f64 / n as f64).collect()
    }

    /// The open space from `a` to `b`, as a closed solid.
    pub fn space(&self, a: f64, b: f64) -> Mesh {
        let secs: Vec<Vec<[f64; 3]>> =
            Tube::stations(a, b).iter().map(|&s| self.outline(s).iter().map(|&(l, u)| self.point(s, l, u)).collect()).collect();
        Mesh::sweep(&secs)
    }

    /// A 1 m thick slab under the floor, from `a` to `b` (what you stand on).
    pub fn floor_slab(&self, a: f64, b: f64) -> Mesh {
        let secs: Vec<Vec<[f64; 3]>> = Tube::stations(a, b)
            .iter()
            .map(|&s| {
                let hw = self.width_at(s) / 2.0;
                vec![self.point(s, -hw, -1.0), self.point(s, hw, -1.0), self.point(s, hw, 0.0), self.point(s, -hw, 0.0)]
            })
            .collect();
        Mesh::sweep(&secs)
    }

    /// Adds up a quantity along the tube from `a` to `b` (trapezoid rule).
    pub fn integrate(&self, a: f64, b: f64, f: impl Fn(f64) -> f64) -> f64 {
        let n = 2_000;
        let ds = (b - a) / n as f64;
        (0..n).map(|k| 0.5 * (f(a + k as f64 * ds) + f(a + (k + 1) as f64 * ds)) * ds).sum()
    }

    /// Where the pit's round wall leaves an opening to the tube: the tube
    /// starts this far back into the pit so it opens fully onto it.
    pub fn start(&self) -> f64 {
        let r = -self.mouth_x;
        let hw = self.width_at(0.0) / 2.0;
        -(r - (r * r - hw * hw).max(0.0).sqrt())
    }
}

/// Places a part's origin on the cave floor at distance `s`, following the
/// tube's bends. Returns the new position.
pub fn place_in_tube(tube: &Tube, position: [f64; 3], s: f64) -> [f64; 3] {
    [position[0], tube.floor_y(s) + position[1], position[2] + tube.centre_z(s)]
}

/// The pit, the cave beyond it to the west, the floors, and the fallen
/// blocks. The pit's centre is the origin; its floor is at y = -floor depth.
/// `keep_clear` lists the footprints of the parts in the cave, so no block
/// is drawn under one.
pub fn pit_part(d: &BaseDesign, pit: &Pit, tube: &Tube, keep_clear: &[([f64; 2], [f64; 2])]) -> Part {
    let mut p = Part::new("Lava tube pit and cave", "lava_pit", [0.0, 0.0, 0.0]);
    p.own_footprint = false;
    let (r, rf, rb) = (pit.radius(), pit.funnel_radius(), pit.floor_radius());
    let floor = pit.floor_depth();
    let (w, h, len) = (d.cave_width_m, d.cave_height_m, d.cave_length_m);
    let roof = floor - h;
    let end = len + tube.unmapped;

    p.spec("Pit", PITS.iter().position(|x| x.name == pit.name).unwrap() as f64 + 1.0, "", pit.name);
    p.spec("Latitude", pit.lat_deg, "deg", pit.source);
    p.spec("Longitude (east)", pit.lon_deg, "deg", pit.source);
    p.spec("Pit diameter", pit.diameter_m, "m", "average of the atlas's smallest and largest width");
    p.spec("Funnel diameter", pit.funnel_diameter_m, "m", "the sloping rim around the pit");
    p.spec("Depth to floor", floor, "m", "funnel depth + inner pit depth");
    p.spec("Overhang", pit.overhang_m, "m", if pit.overhang_m > 0.0 { "how far the wall reaches back under the rim (atlas: 10 to 15 m)" } else { "none measured for this pit" });
    p.spec(
        "Distance from the south pole",
        (90.0 + pit.lat_deg).to_radians() * MOON_RADIUS_KM,
        "km",
        "arc along the surface: (90 + latitude) x pi/180 x 1737.4 km. The team's site is at the pole",
    );
    p.spec("Cave width (narrowest)", w, "m", if pit.cave_measured { "cave_width_m (radar: at least 45 m); widens by up to 15% along the way" } else { "cave_width_m (not measured for this pit)" });
    p.spec("Cave height (typical)", h, "m", "cave_height_m (not measured anywhere yet); varies 10% either way");
    p.spec("Cave length (measured)", len, "m", "cave_length_m, from the pit's west wall");
    p.spec("Tube drawn past that", tube.unmapped, "m", "tube_unmapped_m, a guess, drawn fainter");
    p.spec("Cave floor area", tube.integrate(0.0, len, |s| 2.0 * tube.floor_half(s)), "m2", "flat floor width added up along the measured length");
    p.spec("Cave volume", tube.integrate(0.0, len, |s| tube.area_at(s)), "m3", "cross-section area added up along the measured length");
    p.spec("Floor drop over the measured cave", len * tube.slope, "m", "length x tan(tube_slope_deg)");
    p.spec("Bend in the measured cave", tube.centre_z(len), "m", "sideways shift of the middle line at its end (tube_meander_m)");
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
        format!("{:.0} m at its widest; Blair et al. 2017 put the limit near 5 km", w * 1.15),
    );

    // Rock around the pit: a funnel sloping down to the inner wall, which
    // leans back under the rim where there is an overhang (a bell shape).
    // A 4 m skin, drawn see-through so you can look into the cave.
    let f = pit.funnel_depth_m;
    let walls = Mesh::ring(&[(rb, -floor - 1.0), (rb + 4.0, -floor - 1.0), (r + 4.0, -f - 4.0), (rf + 4.0, -0.2), (rf, 0.0), (r, -f)]);
    p.piece("rock walls", walls, ROCK);

    // The pit floor (a disc) and the cave floor (following the tube).
    p.piece("floor", Mesh::cylinder(rb + 2.0, 1.0).translated([0.0, -floor - 0.5, 0.0]), REGOLITH);
    p.piece("floor", tube.floor_slab(tube.start(), end), REGOLITH);

    // The open space: the part radar has seen, then the guess beyond it.
    p.piece("cave space", tube.space(tube.start(), len), CAVE_AIR);
    if tube.unmapped > 0.0 {
        p.piece("unmapped tube", tube.space(len, end), UNMAPPED_AIR);
    }

    // Fallen roof: a low pile of blocks under the opening, set to the east
    // so the lift, the cable and the way into the cave stay clear.
    // ASSUMPTION: the pile's size; LRO images show the floor strewn with
    // blocks but nobody has measured the pile.
    let mut rng = crate::terrain::Rng::new(d.terrain_seed + 200.0);
    let (px, pz, pr, ph) = (0.35 * r, 0.1 * r, 0.45 * r, 0.08 * r);
    let pile = Mesh::lathe(
        &[ProfileSeg::line((0.0, 0.0), (pr, 0.0)), ProfileSeg::line((pr, 0.0), (0.35 * pr, 0.85 * ph)), ProfileSeg::line((0.35 * pr, 0.85 * ph), (0.0, ph))],
        SEGMENTS,
    )
    .translated([px, -floor, pz]);
    p.piece("fallen roof", pile, ROCK_SOLID);
    let mut blocks = Mesh::default();
    let mut n_blocks = 0;
    for _ in 0..45 {
        // On the pile: biggest near the middle, sitting on its slope.
        let (a, t) = (rng.between(0.0, 2.0 * PI), rng.next().sqrt());
        let rho = pr * t;
        let y = ph * (1.0 - t).min(0.85) + 0.0;
        let size = 1.0 + 4.0 * rng.next().powi(2);
        blocks.merge(crate::terrain::boulder(&mut rng, size).translated([px + rho * a.cos(), -floor + y, pz + rho * a.sin()]));
        n_blocks += 1;
    }
    // Loose blocks along the cave walls, fewer further in.
    let clear = |x: f64, z: f64, m: f64| keep_clear.iter().all(|(lo, hi)| x < lo[0] - m || x > hi[0] + m || z < lo[1] - m || z > hi[1] + m);
    for _ in 0..40 {
        let s = len * rng.next().powi(2);
        let side = if rng.next() < 0.5 { -1.0 } else { 1.0 };
        let l = side * tube.floor_half(s) * rng.between(0.8, 0.97);
        let size = 0.5 + 2.0 * rng.next().powi(2);
        let at = tube.point(s, l, 0.25 * size);
        if clear(at[0], at[2], size) {
            blocks.merge(crate::terrain::boulder(&mut rng, size).translated(at));
            n_blocks += 1;
        }
    }
    p.piece("fallen blocks", blocks, ROCK_SOLID);
    p.spec("Fallen blocks drawn", n_blocks as f64, "", "on the pile under the opening and along the walls (sizes a guess, up to 5 m)");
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
/// north wall, across the floor to the cave mouth, and along the winding
/// cave floor to the habitat's east side, at `hab_s` along the tube.
pub fn cable_route(d: &BaseDesign, pit: &Pit, tube: &Tube, hab_s: f64) -> Part {
    let mut p = Part::new("HVDC power cable", "power_cable", [0.0, 0.0, 0.0]);
    p.own_footprint = false;
    let (r, rf, f, floor) = (pit.radius(), pit.funnel_radius(), pit.funnel_depth_m, pit.floor_depth());
    let y = 0.06;
    let mut pts = vec![
        [0.0, y, -(rf + d.tower_distance_m)], // at the solar tower
        [0.0, y, -rf],                         // edge of the funnel
        [0.0, -f + y, -r],                     // lip of the inner pit
        [0.0, -floor + y, -r],                 // hanging down to the floor
    ];
    // Across the floor to the middle of the cave mouth, then along the cave.
    let ss = Tube::stations(0.0, hab_s.max(0.0));
    pts.extend(ss.iter().map(|&s| {
        let q = tube.point(s, 0.0, y);
        [q[0], q[1], q[2]]
    }));
    let mut total = 0.0;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        total += ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        p.piece("cable", Mesh::rod(a, b, 0.05), DARK);
    }
    p.spec("Cable run", total, "m", "surface + funnel slope + pit wall + pit floor + along the winding cave floor");
    p.check(
        "Cable is long enough",
        total <= d.tether_length_m,
        format!("{total:.0} m run, {:.0} m cable (sheet 02)", d.tether_length_m),
    );
    p
}

/// Checks that a part placed in the cave stands inside the tube: on the
/// flat floor, under the arched roof, and within the part radar has seen.
pub fn fit_check(tube: &Tube, part: &Part) -> Check {
    let mut worst = (f64::INFINITY, "");
    let mut note = |gap: f64, why: &'static str| {
        if gap < worst.0 {
            worst = (gap, why);
        }
    };
    for piece in &part.pieces {
        let (lo, hi) = piece.mesh.bounds();
        let lo = [lo[0] + part.position[0], lo[1] + part.position[1], lo[2] + part.position[2]];
        let hi = [hi[0] + part.position[0], hi[1] + part.position[1], hi[2] + part.position[2]];
        let (s_lo, s_hi) = (tube.mouth_x - hi[0], tube.mouth_x - lo[0]);
        note(s_lo, "to the pit wall");
        note(tube.measured - s_hi, "to the end of the measured cave");
        for k in 0..=8 {
            let s = s_lo + (s_hi - s_lo) * k as f64 / 8.0;
            let c = tube.centre_z(s);
            let side = (lo[2] - c).abs().max((hi[2] - c).abs());
            note(tube.floor_half(s) - side, "to the edge of the flat floor");
            note(tube.floor_y(s) + tube.headroom(s, side) - hi[1], "to the roof");
        }
    }
    Check {
        label: format!("{} fits in the lava tube", part.name),
        ok: worst.0 >= 0.0,
        detail: if worst.0 >= 0.0 { format!("{:.1} m {} at the tightest point", worst.0, worst.1) } else { format!("{:.1} m too far: past the limit {}", -worst.0, worst.1.trim_start_matches("to ")) },
    }
}
