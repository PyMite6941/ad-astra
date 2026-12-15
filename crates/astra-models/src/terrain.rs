//! Craters and boulders on the ground around the base.
//!
//! Almost every bit of the Moon is covered in craters, from a few
//! centimetres to hundreds of kilometres wide. This module draws the ones big
//! enough to matter at the scale of the base, with three measured rules:
//!
//! 1. **Shape.** Fresh simple craters (under about 15 km wide) are bowls.
//!    Pike 1977 measured them: the floor is 0.196 x the diameter below the
//!    rim crest, and the rim stands 0.036 x the diameter above the ground
//!    around it. Outside the rim, the ejecta blanket thins with the cube of
//!    the distance (McGetchin et al. 1973) and fades out by about 3 crater
//!    radii.
//! 2. **How many.** Old ground has as many small craters as it can hold:
//!    each new impact wipes out older craters as fast as it adds one. In
//!    this "equilibrium" state the number of craters at least D metres wide
//!    is about 10^-1.1 / D^2 per square metre (Trask 1966; Shoemaker et al.
//!    1970, from Ranger and Surveyor images). That is about 790 craters
//!    10 m or wider in every square kilometre.
//! 3. **Wear.** Small impacts slowly sand craters down, so most craters are
//!    old and shallow. A crater keeps between a quarter and all of its fresh
//!    depth here, and only about 1 in 10 is still fresh (over 80% of its
//!    first depth).
//!
//! Fresh craters that dug down through the loose regolith into solid rock
//! threw out boulders. A crater digs to about a tenth of its width, so only
//! craters wider than 10 x the regolith depth scatter blocks; the biggest
//! block is about 0.25 x D^(2/3) metres (Moore 1971).
//!
//! Craters are left out where the base stands, as if the team had picked a
//! flat spot and graded it.

use crate::mesh::Mesh;
use crate::parts::{Part, Rgba};
use std::f64::consts::PI;

/// Equilibrium crater count: N(at least D) = K / D^2 craters per m^2.
pub const EQUILIBRIUM_K: f64 = 0.079_4; // 10^-1.1
/// Pike 1977, fresh simple craters: rim crest to floor, and rim height.
pub const DEPTH_PER_DIAMETER: f64 = 0.196;
pub const RIM_PER_DIAMETER: f64 = 0.036;
/// Ejecta fades out at this many crater radii.
pub const EJECTA_REACH: f64 = 3.0;
/// The largest crater drawn (m). Bigger ones are rarer than the
/// equilibrium rule says, and would not fit around the base.
pub const MAX_DIAMETER: f64 = 250.0;
/// How finely the ground is drawn: around each ring there are this many
/// slices, and rings get further apart away from the middle.
const SLICES: usize = 360;
const MIN_STEP: f64 = 1.0;
const STEP_PER_M: f64 = 2.0 * PI / SLICES as f64;

/// A small random number maker (SplitMix64). Not for secrets: it only has
/// to give the same "random" ground every time for the same seed.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: f64) -> Self {
        Rng(0x9E37_79B9_7F4A_7C15 ^ seed.to_bits())
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// A number from 0 up to (not including) 1.
    pub fn next(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Crater {
    pub x: f64,
    pub z: f64,
    pub diameter: f64,
    /// Rim crest to floor (m).
    pub depth: f64,
    /// Rim crest above the ground around it (m).
    pub rim: f64,
    pub fresh: bool,
}

impl Crater {
    /// A crater worn down to `keep` of its fresh shape (0.25 old to 1 fresh).
    pub fn new(x: f64, z: f64, diameter: f64, keep: f64) -> Self {
        Crater {
            x,
            z,
            diameter,
            depth: DEPTH_PER_DIAMETER * diameter * keep,
            rim: RIM_PER_DIAMETER * diameter * keep,
            fresh: keep > 0.8,
        }
    }
    pub fn radius(&self) -> f64 { self.diameter / 2.0 }
    /// How far out the crater changes the ground at all.
    pub fn reach(&self) -> f64 { EJECTA_REACH * self.radius() }

    /// How much this crater raises (+) or lowers (-) the ground at a
    /// distance `rho` from its centre.
    pub fn height_at(&self, rho: f64) -> f64 {
        let r = self.radius();
        if rho < r {
            // A bowl: a parabola from the rim crest down to the floor.
            self.rim - self.depth * (1.0 - (rho / r).powi(2))
        } else if rho < self.reach() {
            // The ejecta blanket, thinning with the cube of the distance and
            // shifted so it reaches exactly zero at the edge.
            let edge = EJECTA_REACH.powi(-3);
            self.rim * ((r / rho).powi(3) - edge) / (1.0 - edge)
        } else {
            0.0
        }
    }
}

/// A round area (x, z, radius) the craters must stay out of.
pub type Keepout = (f64, f64, f64);

/// What the crater generator was asked for, and what it made.
pub struct CraterField {
    pub craters: Vec<Crater>,
    /// Craters left out because the base or the pit is there.
    pub graded: usize,
    pub inner_r: f64,
    pub outer_r: f64,
    pub regolith_depth_m: f64,
}

impl CraterField {
    /// Ground height at (x, z), from every crater.
    pub fn height_at(&self, x: f64, z: f64) -> f64 {
        self.craters.iter().map(|c| c.height_at((x - c.x).hypot(z - c.z))).sum()
    }
    /// Craters wide enough to have dug into the rock under the regolith.
    pub fn boulder_craters(&self) -> impl Iterator<Item = &Crater> {
        self.craters.iter().filter(|c| c.fresh && c.diameter / 10.0 > self.regolith_depth_m)
    }
}

/// Distance between rings of the ground mesh at radius `r`.
fn step_at(r: f64) -> f64 { (r * STEP_PER_M).max(MIN_STEP) }

/// The smallest crater the ground mesh can show at radius `r`: about four
/// mesh cells across. Smaller ones are there on the real Moon too, just too
/// small to draw this far from the middle.
pub fn smallest_drawn(r: f64) -> f64 { (4.0 * step_at(r)).max(4.0) }

/// Places craters between `inner_r` and `outer_r` from the origin.
pub fn crater_field(inner_r: f64, outer_r: f64, keepouts: &[Keepout], regolith_depth_m: f64, seed: f64) -> CraterField {
    let mut rng = Rng::new(seed);
    let mut craters = vec![];
    let mut graded = 0;
    let d_max = MAX_DIAMETER.min(outer_r / 3.0);
    // Work outwards in rings, each with the smallest crater it can draw.
    let mut r0 = inner_r;
    while r0 < outer_r {
        let r1 = (r0 * 1.6).max(r0 + 40.0).min(outer_r);
        let d_min = smallest_drawn(r1);
        if d_min < d_max {
            let area = PI * (r1 * r1 - r0 * r0);
            // Expected number from the equilibrium rule, rounded at random so
            // the average is exact.
            let mean = EQUILIBRIUM_K * area * (d_min.powi(-2) - d_max.powi(-2));
            let count = mean.floor() as usize + (rng.next() < mean.fract()) as usize;
            for _ in 0..count {
                // Pick a size with the right odds (inverse of N(D) ~ 1/D^2),
                // and a spot spread evenly over the ring's area.
                let u = rng.next();
                let d = (d_min.powi(-2) - u * (d_min.powi(-2) - d_max.powi(-2))).powf(-0.5);
                let rho = (r0 * r0 + rng.next() * (r1 * r1 - r0 * r0)).sqrt();
                let th = rng.between(0.0, 2.0 * PI);
                let keep = 0.25 + 0.75 * rng.next().powi(3);
                let c = Crater::new(rho * th.cos(), rho * th.sin(), d, keep);
                if inner_r > 0.0 && rho - c.reach() < inner_r {
                    continue; // would cut into the pit's rim
                }
                if keepouts.iter().any(|&(x, z, r)| (c.x - x).hypot(c.z - z) < r + c.reach()) {
                    graded += 1;
                    continue;
                }
                craters.push(c);
            }
        }
        r0 = r1;
    }
    CraterField { craters, graded, inner_r, outer_r, regolith_depth_m }
}

/// The ground as one closed solid: a cratered top drawn on rings around the
/// origin, straight sides, and a flat bottom. With `inner_r` above zero
/// there is a round hole in the middle (for a pit).
pub fn ground_mesh(field: &CraterField) -> Mesh {
    let (inner, outer) = (field.inner_r, field.outer_r);
    // Ring radii.
    let mut radii = vec![];
    let mut r = if inner > 0.0 { inner } else { MIN_STEP };
    while r < outer {
        radii.push(r);
        r += step_at(r);
    }
    radii.push(outer);
    let (nr, ns) = (radii.len(), SLICES);
    let angle = |k: usize| 2.0 * PI * k as f64 / ns as f64;

    // Heights: add each crater only where it reaches, ring by ring.
    let mut h = vec![0.0; nr * ns];
    let mut centre_h = 0.0;
    for c in &field.craters {
        let (rc, tc, reach) = (c.x.hypot(c.z), c.z.atan2(c.x), c.reach());
        if inner == 0.0 {
            centre_h += c.height_at(rc);
        }
        let lo = radii.partition_point(|&q| q < rc - reach);
        let hi = radii.partition_point(|&q| q <= rc + reach);
        for (i, &q) in radii.iter().enumerate().take(hi).skip(lo) {
            // The arc of this ring that lies within reach of the crater.
            let half = if rc + q <= reach || rc == 0.0 {
                PI
            } else {
                ((q * q + rc * rc - reach * reach) / (2.0 * q * rc)).clamp(-1.0, 1.0).acos()
            };
            let (k0, k1) = if half >= PI {
                (0i64, ns as i64 - 1)
            } else {
                (((tc - half) / (2.0 * PI) * ns as f64).floor() as i64, ((tc + half) / (2.0 * PI) * ns as f64).ceil() as i64)
            };
            for kk in k0..=k1 {
                let k = kk.rem_euclid(ns as i64) as usize;
                let a = angle(k);
                h[i * ns + k] += c.height_at((q * a.cos() - c.x).hypot(q * a.sin() - c.z));
            }
        }
    }
    let lowest = h.iter().copied().fold(centre_h, f64::min);
    let bottom = lowest - 2.0;

    let mut m = Mesh::default();
    // Top surface, with smooth normals added up from the faces around each corner.
    for i in 0..nr {
        for k in 0..ns {
            let a = angle(k);
            m.positions.push([radii[i] * a.cos(), h[i * ns + k], radii[i] * a.sin()]);
            m.normals.push([0.0; 3]);
        }
    }
    let at = |i: usize, k: usize| (i * ns + k % ns) as u32;
    let tri = |m: &mut Mesh, mut t: [u32; 3], up: bool| {
        let p = t.map(|v| m.positions[v as usize]);
        let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let mut n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        if (n[1] > 0.0) != up {
            t.swap(1, 2);
            n = [-n[0], -n[1], -n[2]];
        }
        if up {
            for v in t {
                let q = &mut m.normals[v as usize];
                *q = [q[0] + n[0], q[1] + n[1], q[2] + n[2]];
            }
        }
        m.indices.extend(t);
    };
    for i in 0..nr - 1 {
        for k in 0..ns {
            tri(&mut m, [at(i, k), at(i, k + 1), at(i + 1, k + 1)], true);
            tri(&mut m, [at(i, k), at(i + 1, k + 1), at(i + 1, k)], true);
        }
    }
    if inner == 0.0 {
        let c = m.positions.len() as u32;
        m.positions.push([0.0, centre_h, 0.0]);
        m.normals.push([0.0; 3]);
        for k in 0..ns {
            tri(&mut m, [c, at(0, k), at(0, k + 1)], true);
        }
    }
    for n in &mut m.normals {
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        *n = [n[0] / l, n[1] / l, n[2] / l];
    }

    // Sides and bottom, with flat normals: a wall down from the outer ring
    // (and the inner ring, around a hole), and a flat floor between them.
    let flat = |m: &mut Mesh, p: [[f64; 3]; 3], outward: [f64; 3]| {
        let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let mut n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let mut p = p;
        if n[0] * outward[0] + n[1] * outward[1] + n[2] * outward[2] < 0.0 {
            p.swap(1, 2);
            n = [-n[0], -n[1], -n[2]];
        }
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        let n = [n[0] / l, n[1] / l, n[2] / l];
        let base = m.positions.len() as u32;
        m.positions.extend(p);
        m.normals.extend([n; 3]);
        m.indices.extend([base, base + 1, base + 2]);
    };
    let top = |i: usize, k: usize| {
        let a = angle(k % ns);
        [radii[i] * a.cos(), h[i * ns + k % ns], radii[i] * a.sin()]
    };
    let low = |r: f64, k: usize| {
        let a = angle(k % ns);
        [r * a.cos(), bottom, r * a.sin()]
    };
    for k in 0..ns {
        let a = angle(k) + PI / ns as f64; // middle of the slice
        let out = [a.cos(), 0.0, a.sin()];
        let o = nr - 1;
        flat(&mut m, [top(o, k), top(o, k + 1), low(outer, k + 1)], out);
        flat(&mut m, [top(o, k), low(outer, k + 1), low(outer, k)], out);
        if inner > 0.0 {
            let inw = [-out[0], 0.0, -out[2]];
            flat(&mut m, [top(0, k), top(0, k + 1), low(inner, k + 1)], inw);
            flat(&mut m, [top(0, k), low(inner, k + 1), low(inner, k)], inw);
            flat(&mut m, [low(inner, k), low(inner, k + 1), low(outer, k + 1)], [0.0, -1.0, 0.0]);
            flat(&mut m, [low(inner, k), low(outer, k + 1), low(outer, k)], [0.0, -1.0, 0.0]);
        } else {
            flat(&mut m, [[0.0, bottom, 0.0], low(outer, k), low(outer, k + 1)], [0.0, -1.0, 0.0]);
        }
    }
    m
}

/// One boulder: a lumpy block `size` metres across, turned at random.
pub fn boulder(rng: &mut Rng, size: f64) -> Mesh {
    let (a, b, c) = (rng.between(0.7, 1.2), rng.between(0.5, 0.9), rng.between(0.7, 1.2));
    Mesh::cuboid(size * a, size * b, size * c)
        .rotated('x', rng.between(-20.0, 20.0))
        .rotated('z', rng.between(-20.0, 20.0))
        .rotated('y', rng.between(0.0, 360.0))
}

/// Boulders thrown out by the fresh craters that reached solid rock.
pub fn crater_boulders(field: &CraterField, seed: f64) -> (Mesh, usize) {
    let mut rng = Rng::new(seed + 0.5);
    let mut m = Mesh::default();
    let mut n = 0;
    for c in field.boulder_craters() {
        let biggest = 0.25 * c.diameter.powf(2.0 / 3.0);
        let count = ((c.diameter / 4.0) as usize).clamp(6, 60);
        for _ in 0..count {
            // Most land on the rim and just beyond it; more small than big.
            let rho = c.radius() * rng.between(0.9, 2.0);
            let th = rng.between(0.0, 2.0 * PI);
            let (x, z) = (c.x + rho * th.cos(), c.z + rho * th.sin());
            if (field.inner_r > 0.0 && x.hypot(z) < field.inner_r + 3.0) || x.hypot(z) > field.outer_r - 3.0 {
                continue;
            }
            let size = (biggest * rng.next().powi(2)).max(0.3);
            let y = field.height_at(x, z) + 0.2 * size;
            m.merge(boulder(&mut rng, size).translated([x, y, z]));
            n += 1;
        }
    }
    (m, n)
}

/// The ground part: cratered, with boulders, and with the numbers behind it.
pub fn cratered_ground(field: &CraterField, seed: f64, ground: Rgba, rock: Rgba, where_: &str) -> Part {
    let mut p = Part::new("Ground", "ground", [0.0, 0.0, 0.0]);
    p.own_footprint = false;
    p.piece("regolith", ground_mesh(field), ground);
    let (rocks, n_rocks) = crater_boulders(field, seed);
    if n_rocks > 0 {
        p.piece("boulders", rocks, rock);
    }
    let km2 = PI * (field.outer_r.powi(2) - field.inner_r.powi(2)) / 1e6;
    let big = field.craters.iter().map(|c| c.diameter).fold(0.0, f64::max);
    p.spec("Ground radius", field.outer_r, "m", "out to the lander");
    p.spec("Craters drawn", field.craters.len() as f64, "", &format!("over {km2:.2} km2, sizes and numbers from the equilibrium rule N(>=D) = 0.0794 / D^2 per m2"));
    p.spec("Largest crater", big, "m", "random, from the same rule; the biggest drawn is 250 m");
    p.spec("Smallest crater drawn near the base", smallest_drawn(50.0), "m", "smaller craters exist everywhere, but are too small to draw");
    p.spec("Craters left out where the base stands", field.graded as f64, "", "as if the team picked a flat spot and graded it");
    p.spec("Regolith depth", field.regolith_depth_m, "m", where_);
    p.spec("Boulder-throwing craters", field.boulder_craters().count() as f64, "", "fresh craters more than 10 x the regolith depth wide dug into solid rock");
    p.spec("Boulders", n_rocks as f64, "", "biggest block about 0.25 x D^(2/3) m (Moore 1971)");
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_crater_has_pikes_shape() {
        let c = Crater::new(0.0, 0.0, 100.0, 1.0);
        assert!((c.height_at(50.0) - 3.6).abs() < 1e-9); // rim crest 0.036 D up
        assert!((c.height_at(0.0) - (3.6 - 19.6)).abs() < 1e-9); // floor 0.196 D below the crest
        assert!(c.height_at(150.0).abs() < 1e-9); // ejecta gone at 3 radii
        assert!(c.height_at(75.0) > 0.0 && c.height_at(75.0) < 3.6);
        // A worn crater is shallower.
        assert!(Crater::new(0.0, 0.0, 100.0, 0.3).depth < c.depth);
    }

    #[test]
    fn crater_counts_follow_the_equilibrium_rule() {
        // Count craters 25 m and up between 60 and 320 m out, over many seeds,
        // and compare with K / D^2 x area. Every ring out to 320 m draws
        // craters that small, so the count should match.
        let (r0, r1, d) = (60.0, 320.0, 25.0);
        let mut got = 0;
        let seeds = 20;
        for s in 0..seeds {
            let f = crater_field(0.0, 800.0, &[], 5.0, s as f64);
            got += f.craters.iter().filter(|c| c.diameter >= d && (r0..r1).contains(&c.x.hypot(c.z))).count();
        }
        assert!(smallest_drawn(r1) < d);
        let area = PI * (r1 * r1 - r0 * r0);
        let want = EQUILIBRIUM_K * area * (d.powi(-2) - MAX_DIAMETER.powi(-2)) * seeds as f64;
        let ratio = got as f64 / want;
        assert!((0.85..1.15).contains(&ratio), "got {got}, expected about {want:.0}");
    }

    #[test]
    fn the_same_seed_gives_the_same_ground() {
        let a = crater_field(0.0, 500.0, &[], 5.0, 7.0);
        let b = crater_field(0.0, 500.0, &[], 5.0, 7.0);
        let c = crater_field(0.0, 500.0, &[], 5.0, 8.0);
        assert_eq!(a.craters.len(), b.craters.len());
        assert!(a.craters.iter().zip(&b.craters).all(|(p, q)| p.x == q.x && p.diameter == q.diameter));
        assert!(a.craters.len() != c.craters.len() || a.craters[0].x != c.craters[0].x);
    }

    #[test]
    fn craters_stay_out_of_keepouts_and_the_hole() {
        let keep = [(100.0, -40.0, 30.0)];
        let f = crater_field(70.0, 600.0, &keep, 5.0, 3.0);
        assert!(f.graded > 0);
        for c in &f.craters {
            assert!((c.x - 100.0).hypot(c.z + 40.0) >= 30.0 + c.reach());
            assert!(c.x.hypot(c.z) - c.reach() >= 70.0);
        }
        assert!(f.height_at(100.0, -40.0).abs() < 1e-12);
    }

    #[test]
    fn the_ground_is_one_closed_solid_with_or_without_a_hole() {
        for inner in [0.0, 70.0] {
            let f = crater_field(inner, 400.0, &[], 5.0, 2.0);
            let m = ground_mesh(&f);
            assert!(m.is_watertight(), "inner radius {inner}");
            assert!(m.volume() > 0.0);
            // The top follows the crater heights at its corners.
            let p = m.positions[(m.positions.len() / 3) % (SLICES * 10)];
            assert!((p[1] - f.height_at(p[0], p[2])).abs() < 1e-6);
        }
    }
}
