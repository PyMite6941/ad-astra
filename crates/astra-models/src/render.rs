//! A tiny software renderer, so the exporter can save a preview picture
//! without a graphics card or any library. Good for checking a design
//! change at a glance, and a readable example of how 3D rendering works:
//!
//! 1. Move every corner into the camera's view (a change of basis).
//! 2. Cut off anything behind the camera, then project onto the screen:
//!    divide x and y by the distance (perspective).
//! 3. Fill each triangle pixel by pixel, keeping only the nearest surface
//!    (the z-buffer), shaded by how much it faces the light.
//! 4. Draw see-through pieces last and blend them over what is behind.
//! 5. Shrink the picture 2x for smooth edges, and save it as a PNG.

use crate::parts::Part;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: [f64; 3],
    pub target: [f64; 3],
    /// Field of view across the picture's height, in degrees.
    pub fov_deg: f64,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: [f64; 3]) -> [f64; 3] {
    let l = dot(a, a).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}

/// Renders the parts and returns a PNG file's bytes.
pub fn render_png(parts: &[&Part], cam: Camera, width: usize, height: usize) -> Vec<u8> {
    let (w, h) = (width * 2, height * 2); // draw at double size, shrink later
    let mut color = vec![[0.0f64; 3]; w * h]; // black sky: no air on the Moon
    let mut depth = vec![f64::INFINITY; w * h];

    // Camera basis: forward, right and up vectors.
    let f = norm(sub(cam.target, cam.eye));
    let r = norm(cross(f, [0.0, 1.0, 0.0]));
    let u = cross(r, f);
    let scale = (h as f64 / 2.0) / (cam.fov_deg.to_radians() / 2.0).tan();
    let light = norm([-0.5, 0.55, 0.65]);

    const NEAR: f64 = 0.1;
    // Camera space: x right, y up, z = distance in front of the camera.
    let to_cam = |p: [f64; 3]| {
        let d = sub(p, cam.eye);
        [dot(d, r), dot(d, u), dot(d, f)]
    };
    let to_screen = |c: [f64; 3]| [w as f64 / 2.0 + scale * c[0] / c[2], h as f64 / 2.0 - scale * c[1] / c[2], c[2]];

    for pass_transparent in [false, true] {
        for part in parts {
            for piece in &part.pieces {
                let see_through = piece.color[3] < 1.0;
                if see_through != pass_transparent {
                    continue;
                }
                let base = [piece.color[0] as f64, piece.color[1] as f64, piece.color[2] as f64];
                let alpha = piece.color[3] as f64;
                let m = &piece.mesh;
                for t in m.indices.chunks(3) {
                    let wp: Vec<[f64; 3]> = t
                        .iter()
                        .map(|&i| {
                            let p = m.positions[i as usize];
                            [p[0] + part.position[0], p[1] + part.position[1], p[2] + part.position[2]]
                        })
                        .collect();
                    let n = cross(sub(wp[1], wp[0]), sub(wp[2], wp[0]));
                    if dot(n, n) == 0.0 {
                        continue;
                    }
                    let n = norm(n);
                    // Skip faces turned away from the camera (solid parts only).
                    if !see_through && dot(n, sub(wp[0], cam.eye)) > 0.0 {
                        continue;
                    }
                    let lit = 0.22 + 0.78 * dot(n, light).abs().max(0.0) * if dot(n, light) > 0.0 || see_through { 1.0 } else { 0.25 };
                    let shade = [base[0] * lit, base[1] * lit, base[2] * lit];
                    // Cut off the part of the triangle behind the camera
                    // (clipping), which can leave a four-cornered shape.
                    let cs: Vec<[f64; 3]> = wp.iter().map(|&p| to_cam(p)).collect();
                    let mut poly: Vec<[f64; 3]> = vec![];
                    for k in 0..3 {
                        let (p, q) = (cs[k], cs[(k + 1) % 3]);
                        if p[2] >= NEAR {
                            poly.push(p);
                        }
                        if (p[2] >= NEAR) != (q[2] >= NEAR) {
                            let t = (NEAR - p[2]) / (q[2] - p[2]);
                            poly.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1]), NEAR]);
                        }
                    }
                    for k in 1..poly.len().saturating_sub(1) {
                        let (a, b, c) = (to_screen(poly[0]), to_screen(poly[k]), to_screen(poly[k + 1]));
                        fill(&mut color, &mut depth, w, h, a, b, c, shade, alpha, !see_through);
                    }
                }
            }
        }
    }

    // Shrink 2x by averaging each 2x2 block, then gamma-correct to 8 bits.
    let mut rgb = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            let mut s = [0.0; 3];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let c = color[(2 * y + dy) * w + 2 * x + dx];
                for k in 0..3 {
                    s[k] += c[k] / 4.0;
                }
            }
            for k in 0..3 {
                rgb.push((s[k].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8);
            }
        }
    }
    png(width, height, &rgb)
}

#[allow(clippy::too_many_arguments)]
fn fill(color: &mut [[f64; 3]], depth: &mut [f64], w: usize, h: usize, a: [f64; 3], b: [f64; 3], c: [f64; 3], shade: [f64; 3], alpha: f64, write_depth: bool) {
    let edge = |p: [f64; 3], q: [f64; 3], x: f64, y: f64| (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
    let area = edge(a, b, c[0], c[1]);
    if area.abs() < 1e-12 {
        return;
    }
    let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
    let x1 = (a[0].max(b[0]).max(c[0]).ceil() as i64).min(w as i64 - 1);
    let y0 = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
    let y1 = (a[1].max(b[1]).max(c[1]).ceil() as i64).min(h as i64 - 1);
    if x1 < 0 || y1 < 0 {
        return;
    }
    for y in y0..=y1 as usize {
        for x in x0..=x1 as usize {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            // Barycentric weights: how much each corner counts at this pixel.
            let wa = edge(b, c, px, py) / area;
            let wb = edge(c, a, px, py) / area;
            let wc = edge(a, b, px, py) / area;
            if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                continue;
            }
            // 1/z changes evenly across the screen, so interpolate that.
            let z = 1.0 / (wa / a[2] + wb / b[2] + wc / c[2]);
            let i = y * w + x;
            if z >= depth[i] {
                continue;
            }
            if write_depth {
                depth[i] = z;
            }
            for k in 0..3 {
                color[i][k] = color[i][k] * (1.0 - alpha) + shade[k] * alpha;
            }
        }
    }
}

// ---- a minimal PNG writer (uncompressed deflate blocks) --------------------

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn png(width: usize, height: usize, rgb: &[u8]) -> Vec<u8> {
    // Raw image: each row starts with filter type 0 (none).
    let mut raw = Vec::with_capacity((width * 3 + 1) * height);
    for row in rgb.chunks(width * 3) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    // zlib stream made of "stored" (uncompressed) deflate blocks.
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, blk) in blocks.iter().enumerate() {
        z.push(if i + 1 == blocks.len() { 1 } else { 0 });
        let len = blk.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(blk);
    }
    let (mut s1, mut s2) = (1u32, 0u32);
    for &b in &raw {
        s1 = (s1 + b as u32) % 65_521;
        s2 = (s2 + s1) % 65_521;
    }
    z.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());

    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut ihdr = vec![];
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit RGB
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn png_has_the_right_signature_and_size_fields() {
        let p = png(2, 1, &[255, 0, 0, 0, 255, 0]);
        assert_eq!(&p[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&p[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
    }
}
