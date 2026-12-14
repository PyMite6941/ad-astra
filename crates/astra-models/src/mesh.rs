//! Triangle meshes, built from simple shapes.
//!
//! Units are metres. Y points up, like in Bevy, Blender's glTF importer and
//! the glTF file format. Triangles wind counter-clockwise seen from outside,
//! so every normal points out of the solid.
//!
//! Every shape here is closed (watertight). That lets us measure its volume
//! with the divergence theorem and check it against the design numbers.

use std::collections::HashMap;
use std::f64::consts::PI;

/// How many slices a round shape gets. 48 is smooth enough to look round and
/// keeps volumes within about 0.3% of a true circle.
pub const SEGMENTS: usize = 48;

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<[f64; 3]>,
    pub normals: Vec<[f64; 3]>,
    /// Three indices per triangle.
    pub indices: Vec<u32>,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn normalize(a: [f64; 3]) -> [f64; 3] {
    let l = dot(a, a).sqrt();
    if l == 0.0 { a } else { [a[0] / l, a[1] / l, a[2] / l] }
}

/// One piece of a lathe profile: a straight line from (r0, y0) to (r1, y1)
/// in the r-y plane, with the outward normal at each end. Spinning it
/// around the Y axis makes a band of the surface.
#[derive(Clone, Copy, Debug)]
pub struct ProfileSeg {
    pub p0: (f64, f64),
    pub n0: (f64, f64),
    pub p1: (f64, f64),
    pub n1: (f64, f64),
}

impl ProfileSeg {
    /// A straight piece with one normal (a flat or conical face).
    pub fn line(p0: (f64, f64), p1: (f64, f64)) -> Self {
        // Going from p0 to p1, the outside is on the right: n = (dy, -dr).
        let (dr, dy) = (p1.0 - p0.0, p1.1 - p0.1);
        let l = (dr * dr + dy * dy).sqrt();
        let n = (dy / l, -dr / l);
        Self { p0, n0: n, p1, n1: n }
    }
}

/// Points along a circular arc in the r-y plane, as smooth profile pieces.
/// Angles in radians, measured from +r toward +y.
pub fn arc(center: (f64, f64), radius: f64, from: f64, to: f64, steps: usize) -> Vec<ProfileSeg> {
    (0..steps)
        .map(|k| {
            let a0 = from + (to - from) * k as f64 / steps as f64;
            let a1 = from + (to - from) * (k + 1) as f64 / steps as f64;
            let p = |a: f64| (center.0 + radius * a.cos(), center.1 + radius * a.sin());
            ProfileSeg::seg_from_arc(p(a0), (a0.cos(), a0.sin()), p(a1), (a1.cos(), a1.sin()))
        })
        .collect()
}

impl ProfileSeg {
    fn seg_from_arc(p0: (f64, f64), n0: (f64, f64), p1: (f64, f64), n1: (f64, f64)) -> ProfileSeg {
        ProfileSeg { p0, n0, p1, n1 }
    }
}

impl Mesh {
    /// Spins a profile around the Y axis. The profile should run from the
    /// bottom of the axis, out and up, and back to the top of the axis.
    pub fn lathe(profile: &[ProfileSeg], segments: usize) -> Mesh {
        let mut m = Mesh::default();
        let ring = |r: f64, y: f64, nr: f64, ny: f64, t: f64| {
            // z = -r sin(t) makes the triangles below wind outward.
            ([r * t.cos(), y, -r * t.sin()], [nr * t.cos(), ny, -nr * t.sin()])
        };
        for s in profile {
            for j in 0..segments {
                let t0 = 2.0 * PI * j as f64 / segments as f64;
                let t1 = 2.0 * PI * (j + 1) as f64 / segments as f64;
                let a = ring(s.p0.0, s.p0.1, s.n0.0, s.n0.1, t0);
                let b = ring(s.p0.0, s.p0.1, s.n0.0, s.n0.1, t1);
                let c = ring(s.p1.0, s.p1.1, s.n1.0, s.n1.1, t1);
                let d = ring(s.p1.0, s.p1.1, s.n1.0, s.n1.1, t0);
                // At the axis two corners meet, so that end makes one triangle.
                if s.p0.0 > 1e-12 {
                    m.push_tri(a, b, c);
                }
                if s.p1.0 > 1e-12 {
                    m.push_tri(a, c, d);
                }
            }
        }
        m
    }

    fn push_tri(&mut self, a: ([f64; 3], [f64; 3]), b: ([f64; 3], [f64; 3]), c: ([f64; 3], [f64; 3])) {
        let base = self.positions.len() as u32;
        for (p, n) in [a, b, c] {
            self.positions.push(p);
            self.normals.push(normalize(n));
        }
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// A box centred on the origin, `sx` by `sy` by `sz` metres.
    pub fn cuboid(sx: f64, sy: f64, sz: f64) -> Mesh {
        let (hx, hy, hz) = (sx / 2.0, sy / 2.0, sz / 2.0);
        let mut m = Mesh::default();
        // Each face: normal, then four corners counter-clockwise from outside.
        let faces: [([f64; 3], [[f64; 3]; 4]); 6] = [
            ([1.0, 0.0, 0.0], [[hx, -hy, hz], [hx, -hy, -hz], [hx, hy, -hz], [hx, hy, hz]]),
            ([-1.0, 0.0, 0.0], [[-hx, -hy, -hz], [-hx, -hy, hz], [-hx, hy, hz], [-hx, hy, -hz]]),
            ([0.0, 1.0, 0.0], [[-hx, hy, hz], [hx, hy, hz], [hx, hy, -hz], [-hx, hy, -hz]]),
            ([0.0, -1.0, 0.0], [[-hx, -hy, -hz], [hx, -hy, -hz], [hx, -hy, hz], [-hx, -hy, hz]]),
            ([0.0, 0.0, 1.0], [[-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz], [-hx, hy, hz]]),
            ([0.0, 0.0, -1.0], [[hx, -hy, -hz], [-hx, -hy, -hz], [-hx, hy, -hz], [hx, hy, -hz]]),
        ];
        for (n, c) in faces {
            let base = m.positions.len() as u32;
            for p in c {
                m.positions.push(p);
                m.normals.push(n);
            }
            m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        m
    }

    /// A solid cylinder along Y, centred on the origin.
    pub fn cylinder(radius: f64, height: f64) -> Mesh {
        let h = height / 2.0;
        Mesh::lathe(
            &[
                ProfileSeg::line((0.0, -h), (radius, -h)),
                ProfileSeg::line((radius, -h), (radius, h)),
                ProfileSeg::line((radius, h), (0.0, h)),
            ],
            SEGMENTS,
        )
    }

    /// A solid cone along Y with its flat base at y = 0 and tip at y = height.
    pub fn cone(radius: f64, height: f64) -> Mesh {
        Mesh::lathe(
            &[ProfileSeg::line((0.0, 0.0), (radius, 0.0)), ProfileSeg::line((radius, 0.0), (0.0, height))],
            SEGMENTS,
        )
    }

    /// A pressure-tank shape along Y: a cylinder `length` long with a
    /// half-sphere on each end. Centred on the origin.
    pub fn capsule(radius: f64, length: f64) -> Mesh {
        let h = length / 2.0;
        let mut p = arc((0.0, -h), radius, -PI / 2.0, 0.0, 12);
        if length > 0.0 {
            p.push(ProfileSeg::line((radius, -h), (radius, h)));
        }
        p.extend(arc((0.0, h), radius, 0.0, PI / 2.0, 12));
        Mesh::lathe(&p, SEGMENTS)
    }

    /// A cylinder standing on y = 0 with a half-sphere dome on top
    /// (the habitat and its regolith cover).
    pub fn domed_cylinder(radius: f64, wall_height: f64) -> Mesh {
        let mut p = vec![
            ProfileSeg::line((0.0, 0.0), (radius, 0.0)),
            ProfileSeg::line((radius, 0.0), (radius, wall_height)),
        ];
        p.extend(arc((0.0, wall_height), radius, 0.0, PI / 2.0, 16));
        Mesh::lathe(&p, SEGMENTS)
    }

    /// A prism: the convex polygon `outline` (given as (z, y) points, in
    /// order around the edge) pushed along +x from x = 0 to x = `length`.
    /// Used for the lava tube: a half-ellipse outline makes a tunnel.
    /// Faces are flat, and each one is turned so it faces away from the
    /// middle of the solid (which is right for any convex shape).
    pub fn extrude(outline: &[(f64, f64)], length: f64) -> Mesh {
        let n = outline.len();
        assert!(n >= 3, "an outline needs at least 3 points");
        let at = |k: usize, x: f64| [x, outline[k % n].1, outline[k % n].0];
        let mut tris: Vec<[[f64; 3]; 3]> = vec![];
        for k in 1..n - 1 {
            tris.push([at(0, 0.0), at(k, 0.0), at(k + 1, 0.0)]); // end at x = 0
            tris.push([at(0, length), at(k, length), at(k + 1, length)]); // end at x = length
        }
        for k in 0..n {
            let (a0, b0, a1, b1) = (at(k, 0.0), at(k + 1, 0.0), at(k, length), at(k + 1, length));
            tris.push([a0, b0, b1]);
            tris.push([a0, b1, a1]);
        }
        let mut mid = [0.0; 3];
        for t in &tris {
            for v in t {
                for i in 0..3 {
                    mid[i] += v[i] / (3.0 * tris.len() as f64);
                }
            }
        }
        let mut m = Mesh::default();
        for mut t in tris {
            let mut nrm = normalize(cross(sub(t[1], t[0]), sub(t[2], t[0])));
            let c = [(t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][1] + t[1][1] + t[2][1]) / 3.0, (t[0][2] + t[1][2] + t[2][2]) / 3.0];
            if dot(nrm, sub(c, mid)) < 0.0 {
                t.swap(1, 2);
                nrm = [-nrm[0], -nrm[1], -nrm[2]];
            }
            let base = m.positions.len() as u32;
            m.positions.extend(t);
            m.normals.extend([nrm; 3]);
            m.indices.extend([base, base + 1, base + 2]);
        }
        m
    }

    /// A thick ring spun around the Y axis from a closed outline of (r, y)
    /// points, listed counter-clockwise (r to the right, y up). Used for the
    /// pit's rock walls and for ground with a hole in it.
    pub fn ring(outline: &[(f64, f64)]) -> Mesh {
        let n = outline.len();
        let segs: Vec<ProfileSeg> = (0..n).map(|k| ProfileSeg::line(outline[k], outline[(k + 1) % n])).collect();
        Mesh::lathe(&segs, SEGMENTS)
    }

    /// A tube swept through cross-sections. Each section is a closed loop of
    /// points in 3D, all with the same number of points, listed in the same
    /// order around the loop. Neighbouring sections are joined by bands of
    /// triangles, and both ends are closed with a fan from the middle of the
    /// end loop (fine for any loop that can "see" its middle from every
    /// point, like a tunnel's outline). Used for the winding lava tube, whose
    /// width and height change along its length.
    pub fn sweep(sections: &[Vec<[f64; 3]>]) -> Mesh {
        let k = sections.len();
        assert!(k >= 2, "a sweep needs at least 2 sections");
        let n = sections[0].len();
        assert!(n >= 3 && sections.iter().all(|s| s.len() == n), "every section needs the same number of points");
        let mut tris: Vec<[[f64; 3]; 3]> = vec![];
        for j in 0..k - 1 {
            let (s0, s1) = (&sections[j], &sections[j + 1]);
            for i in 0..n {
                let (a, b, c, d) = (s0[i], s0[(i + 1) % n], s1[i], s1[(i + 1) % n]);
                tris.push([a, b, d]);
                tris.push([a, d, c]);
            }
        }
        let middle = |s: &Vec<[f64; 3]>| {
            let mut c = [0.0; 3];
            for p in s {
                for a in 0..3 {
                    c[a] += p[a] / n as f64;
                }
            }
            c
        };
        // The start cap runs each edge backwards and the end cap forwards,
        // so every edge is shared by exactly two triangles going opposite ways.
        let (first, last) = (&sections[0], &sections[k - 1]);
        let (c0, c1) = (middle(first), middle(last));
        for i in 0..n {
            tris.push([c0, first[(i + 1) % n], first[i]]);
            tris.push([c1, last[i], last[(i + 1) % n]]);
        }
        let mut m = Mesh::default();
        for t in &tris {
            let nrm = normalize(cross(sub(t[1], t[0]), sub(t[2], t[0])));
            let base = m.positions.len() as u32;
            m.positions.extend(t);
            m.normals.extend([nrm; 3]);
            m.indices.extend([base, base + 1, base + 2]);
        }
        // If the loops were listed the other way round, every face points
        // inwards and the volume comes out negative: turn them all over.
        if m.volume() < 0.0 {
            m.flip();
        }
        m
    }

    /// A round rod of `radius` from point `a` to point `b` (cables).
    pub fn rod(a: [f64; 3], b: [f64; 3], radius: f64) -> Mesh {
        let d = sub(b, a);
        let len = dot(d, d).sqrt().max(0.01);
        let tilt = (d[1] / len).clamp(-1.0, 1.0).acos().to_degrees(); // away from straight up
        let heading = d[2].atan2(d[0]).to_degrees(); // direction on the ground
        Mesh::cylinder(radius, len)
            .rotated('z', -tilt)
            .rotated('y', -heading)
            .translated([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0])
    }

    /// Turns every face inside out.
    pub fn flip(&mut self) {
        for t in self.indices.chunks_mut(3) {
            t.swap(1, 2);
        }
        for n in &mut self.normals {
            *n = [-n[0], -n[1], -n[2]];
        }
    }

    // ---- moving shapes around -------------------------------------------

    pub fn translated(mut self, d: [f64; 3]) -> Mesh {
        for p in &mut self.positions {
            *p = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
        }
        self
    }

    /// Turns the shape by `deg` degrees around the X, Y or Z axis
    /// (right-hand rule: thumb along the axis, fingers show the turn).
    pub fn rotated(mut self, axis: char, deg: f64) -> Mesh {
        let (s, c) = deg.to_radians().sin_cos();
        let rot = |v: [f64; 3]| match axis {
            'x' => [v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]],
            'y' => [c * v[0] + s * v[2], v[1], -s * v[0] + c * v[2]],
            'z' => [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]],
            _ => panic!("axis must be 'x', 'y' or 'z'"),
        };
        for p in &mut self.positions {
            *p = rot(*p);
        }
        for n in &mut self.normals {
            *n = rot(*n);
        }
        self
    }

    /// Adds another mesh's triangles to this one.
    pub fn merge(&mut self, other: Mesh) {
        let base = self.positions.len() as u32;
        self.positions.extend(other.positions);
        self.normals.extend(other.normals);
        self.indices.extend(other.indices.into_iter().map(|i| i + base));
    }

    // ---- measuring --------------------------------------------------------

    pub fn triangle_count(&self) -> usize { self.indices.len() / 3 }

    /// Enclosed volume in m^3, by the divergence theorem: add up the signed
    /// volume of the tetrahedron from the origin to each triangle. Only
    /// correct for closed meshes; positive when normals point out.
    pub fn volume(&self) -> f64 {
        self.tris().map(|[a, b, c]| dot(a, cross(b, c)) / 6.0).sum()
    }

    /// Surface area in m^2.
    pub fn area(&self) -> f64 {
        self.tris().map(|[a, b, c]| 0.5 * dot(cross(sub(b, a), sub(c, a)), cross(sub(b, a), sub(c, a))).sqrt()).sum()
    }

    /// Smallest and largest corner of the box around the mesh.
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &self.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    }

    fn tris(&self) -> impl Iterator<Item = [[f64; 3]; 3]> + '_ {
        self.indices.chunks(3).map(|t| [self.positions[t[0] as usize], self.positions[t[1] as usize], self.positions[t[2] as usize]])
    }

    /// True when the surface has no holes and every triangle faces the same
    /// way: after joining corners at the same spot, each edge a->b must be
    /// used exactly once, and b->a exactly once by the triangle next door.
    pub fn is_watertight(&self) -> bool {
        let key = |p: [f64; 3]| [(p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64, (p[2] * 1e6).round() as i64];
        let mut id: HashMap<[i64; 3], usize> = HashMap::new();
        let welded: Vec<usize> = self
            .positions
            .iter()
            .map(|p| {
                let n = id.len();
                *id.entry(key(*p)).or_insert(n)
            })
            .collect();
        let mut edges: HashMap<(usize, usize), i32> = HashMap::new();
        for t in self.indices.chunks(3) {
            let v = [welded[t[0] as usize], welded[t[1] as usize], welded[t[2] as usize]];
            if v[0] == v[1] || v[1] == v[2] || v[0] == v[2] {
                return false;
            }
            for k in 0..3 {
                *edges.entry((v[k], v[(k + 1) % 3])).or_insert(0) += 1;
            }
        }
        edges.iter().all(|(&(a, b), &n)| n == 1 && edges.get(&(b, a)) == Some(&1))
    }
}

/// Area of a regular polygon with `n` corners on a circle of radius 1,
/// divided by the circle's area. Round meshes are this much smaller than
/// true circles (0.997 for 48 slices).
pub fn polygon_area_ratio(n: usize) -> f64 {
    let a = 2.0 * PI / n as f64;
    a.sin() / a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extruded_half_ellipse_is_closed_with_the_right_volume() {
        // Half an ellipse 10 wide and 3 high, 20 long: (pi/4) w h L.
        let n = 64;
        let mut pts: Vec<(f64, f64)> = (0..=n).map(|k| {
            let a = PI * k as f64 / n as f64;
            (5.0 * a.cos(), 3.0 * a.sin())
        }).collect();
        pts.reverse();
        let m = Mesh::extrude(&pts, 20.0);
        assert!(m.is_watertight());
        let want = PI / 4.0 * 10.0 * 3.0 * 20.0;
        assert!(m.volume() > 0.0 && (m.volume() - want).abs() / want < 0.002, "{}", m.volume());
    }

    #[test]
    fn ring_is_a_closed_thick_washer() {
        // A washer: inner radius 1, outer 2, height 1. Volume pi (4 - 1).
        let m = Mesh::ring(&[(1.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0)]);
        assert!(m.is_watertight());
        let want = 3.0 * PI * polygon_area_ratio(SEGMENTS);
        assert!((m.volume() - want).abs() / want < 1e-9, "{}", m.volume());
    }

    #[test]
    fn box_volume_and_area() {
        let b = Mesh::cuboid(2.0, 3.0, 4.0);
        assert!((b.volume() - 24.0).abs() < 1e-12);
        assert!((b.area() - 52.0).abs() < 1e-12);
        assert!(b.is_watertight());
    }

    #[test]
    fn cylinder_volume_matches_pi_r2_h_for_a_polygon() {
        let c = Mesh::cylinder(1.5, 2.0);
        let expected = PI * 1.5 * 1.5 * 2.0 * polygon_area_ratio(SEGMENTS);
        assert!((c.volume() - expected).abs() < 1e-9);
        assert!(c.is_watertight());
    }

    #[test]
    fn capsule_is_close_to_cylinder_plus_sphere() {
        let (r, l) = (0.4, 1.2);
        let exact = PI * r * r * l + 4.0 / 3.0 * PI * r.powi(3);
        let got = Mesh::capsule(r, l).volume();
        assert!((got - exact).abs() / exact < 0.01, "{got} vs {exact}");
        assert!(Mesh::capsule(r, l).is_watertight());
    }

    #[test]
    fn turning_and_moving_keep_the_volume() {
        let m = Mesh::capsule(0.5, 2.0);
        let v = m.volume();
        let moved = m.rotated('z', 90.0).rotated('x', 33.0).translated([5.0, -2.0, 7.0]);
        assert!((moved.volume() - v).abs() < 1e-9);
        assert!(moved.is_watertight());
    }

    #[test]
    fn a_box_with_a_missing_face_is_not_watertight() {
        let mut b = Mesh::cuboid(1.0, 1.0, 1.0);
        b.indices.truncate(b.indices.len() - 6);
        assert!(!b.is_watertight());
    }

    #[test]
    fn normals_point_outward() {
        // On a sphere-ish capsule every normal should point away from the centre.
        let m = Mesh::capsule(1.0, 0.0);
        for (p, n) in m.positions.iter().zip(&m.normals) {
            assert!(dot(*p, *n) > 0.0);
        }
    }
    #[test]
    fn a_swept_square_is_a_closed_box_whichever_way_it_is_listed() {
        // Squares 2 x 2 at x = 0, 1, 2, 3 make a 3 x 2 x 2 box: 12 m^3.
        let sq = |x: f64| vec![[x, -1.0, -1.0], [x, 1.0, -1.0], [x, 1.0, 1.0], [x, -1.0, 1.0]];
        let m = Mesh::sweep(&[sq(0.0), sq(1.0), sq(2.0), sq(3.0)]);
        assert!((m.volume() - 12.0).abs() < 1e-9);
        assert!(m.is_watertight());
        let backwards = |x: f64| sq(x).into_iter().rev().collect::<Vec<_>>();
        let m = Mesh::sweep(&[backwards(0.0), backwards(3.0)]);
        assert!((m.volume() - 12.0).abs() < 1e-9);
        assert!(m.is_watertight());
    }

    #[test]
    fn a_rod_joins_its_two_ends() {
        let (a, b) = ([1.0, 2.0, 3.0], [-4.0, 7.0, 0.5]);
        let m = Mesh::rod(a, b, 0.1);
        let len = (25.0f64 + 25.0 + 6.25).sqrt();
        let exact = PI * 0.01 * len * polygon_area_ratio(SEGMENTS);
        assert!((m.volume() - exact).abs() / exact < 1e-6);
        // Every corner lies within the radius of the line from a to b.
        for p in &m.positions {
            let ap = sub(*p, a);
            let ab = sub(b, a);
            let t = (dot(ap, ab) / dot(ab, ab)).clamp(0.0, 1.0);
            let q = [a[0] + t * ab[0], a[1] + t * ab[1], a[2] + t * ab[2]];
            assert!(dot(sub(*p, q), sub(*p, q)).sqrt() < 0.1 + 1e-9);
        }
    }
}
