//! Writes parts to files other programs can open.
//!
//! - `.glb` (binary glTF 2.0): opens in Blender (File > Import > glTF),
//!   in Bevy, in three.js, and in Windows 3D Viewer. One file holds every
//!   mesh, colour and name.
//! - `.obj` + `.mtl`: the oldest common format, opens almost anywhere.
//!
//! Both are written by hand here (no libraries), so you can read exactly
//! what goes into the file. Coordinates are metres with Y up, which is what
//! glTF requires.

use crate::parts::{Part, Rgba};
use std::fmt::Write as _;

fn esc(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).map(|c| if c == '"' || c == '\\' { '_' } else { c }).collect()
}

/// Builds a binary glTF file holding `parts`, each as a named node at its
/// position. Returns the file's bytes.
pub fn to_glb(parts: &[&Part]) -> Vec<u8> {
    let mut bin: Vec<u8> = vec![];
    let mut views = String::new();
    let mut accessors = String::new();
    let mut meshes = String::new();
    let mut nodes = String::new();
    let mut materials: Vec<Rgba> = vec![];
    let (mut n_view, mut n_acc) = (0usize, 0usize);

    // Adds raw bytes as a buffer view, 4-byte aligned as glTF requires.
    let mut push_view = |bin: &mut Vec<u8>, bytes: &[u8], target: u32, views: &mut String| -> usize {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let _ = write!(
            views,
            "{}{{\"buffer\":0,\"byteOffset\":{},\"byteLength\":{},\"target\":{}}}",
            if n_view > 0 { "," } else { "" },
            bin.len(),
            bytes.len(),
            target
        );
        bin.extend_from_slice(bytes);
        n_view += 1;
        n_view - 1
    };

    for (pi, part) in parts.iter().enumerate() {
        let mut prims = String::new();
        for (k, piece) in part.pieces.iter().enumerate() {
            let m = &piece.mesh;
            let mut pos = Vec::with_capacity(m.positions.len() * 12);
            let mut nor = Vec::with_capacity(m.normals.len() * 12);
            let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            for (p, n) in m.positions.iter().zip(&m.normals) {
                for a in 0..3 {
                    let v = p[a] as f32;
                    lo[a] = lo[a].min(v);
                    hi[a] = hi[a].max(v);
                    pos.extend_from_slice(&v.to_le_bytes());
                    nor.extend_from_slice(&(n[a] as f32).to_le_bytes());
                }
            }
            let idx: Vec<u8> = m.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            let vp = push_view(&mut bin, &pos, 34962, &mut views);
            let vn = push_view(&mut bin, &nor, 34962, &mut views);
            let vi = push_view(&mut bin, &idx, 34963, &mut views);
            let count = m.positions.len();
            let sep = if n_acc > 0 { "," } else { "" };
            let _ = write!(
                accessors,
                "{sep}{{\"bufferView\":{vp},\"componentType\":5126,\"count\":{count},\"type\":\"VEC3\",\"min\":[{},{},{}],\"max\":[{},{},{}]}}\
                 ,{{\"bufferView\":{vn},\"componentType\":5126,\"count\":{count},\"type\":\"VEC3\"}}\
                 ,{{\"bufferView\":{vi},\"componentType\":5125,\"count\":{},\"type\":\"SCALAR\"}}",
                lo[0], lo[1], lo[2], hi[0], hi[1], hi[2], m.indices.len()
            );
            let mat = match materials.iter().position(|c| c == &piece.color) {
                Some(i) => i,
                None => {
                    materials.push(piece.color);
                    materials.len() - 1
                }
            };
            let _ = write!(
                prims,
                "{}{{\"attributes\":{{\"POSITION\":{},\"NORMAL\":{}}},\"indices\":{},\"material\":{mat}}}",
                if k > 0 { "," } else { "" },
                n_acc,
                n_acc + 1,
                n_acc + 2
            );
            n_acc += 3;
        }
        let sep = if pi > 0 { "," } else { "" };
        let _ = write!(meshes, "{sep}{{\"name\":\"{}\",\"primitives\":[{prims}]}}", esc(part.name));
        let [x, y, z] = part.position;
        let _ = write!(nodes, "{sep}{{\"name\":\"{}\",\"mesh\":{pi},\"translation\":[{x},{y},{z}]}}", esc(part.name));
    }
    while bin.len() % 4 != 0 {
        bin.push(0);
    }

    let mats: Vec<String> = materials
        .iter()
        .map(|c| {
            let blend = if c[3] < 1.0 { ",\"alphaMode\":\"BLEND\",\"doubleSided\":true" } else { "" };
            format!(
                "{{\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},{}],\"metallicFactor\":0.0,\"roughnessFactor\":0.8}}{blend}}}",
                c[0], c[1], c[2], c[3]
            )
        })
        .collect();
    let scene_nodes: Vec<String> = (0..parts.len()).map(|i| i.to_string()).collect();
    let json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"ad-astra astra-models\"}},\"scene\":0,\
         \"scenes\":[{{\"name\":\"Moon base\",\"nodes\":[{}]}}],\"nodes\":[{nodes}],\"meshes\":[{meshes}],\
         \"materials\":[{}],\"accessors\":[{accessors}],\"bufferViews\":[{views}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        scene_nodes.join(","),
        mats.join(","),
        bin.len()
    );
    let mut json = json.into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }

    // GLB layout: 12-byte header, then a JSON chunk, then a binary chunk.
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}

/// Builds an `.obj` file and its `.mtl` colour file. `mtl_name` is the
/// colour file's name as the .obj should refer to it.
pub fn to_obj(parts: &[&Part], mtl_name: &str) -> (String, String) {
    let mut obj = format!("# Moon base from ad-astra astra-models. Metres, Y up.\nmtllib {mtl_name}\n");
    let mut mtl = String::new();
    let mut colors: Vec<Rgba> = vec![];
    let mut base = 1usize; // .obj counts from 1
    for part in parts {
        let _ = writeln!(obj, "o {}", part.slug);
        for piece in &part.pieces {
            let ci = match colors.iter().position(|c| c == &piece.color) {
                Some(i) => i,
                None => {
                    let c = piece.color;
                    let _ = writeln!(mtl, "newmtl color{}\nKd {} {} {}\nd {}\n", colors.len(), c[0], c[1], c[2], c[3]);
                    colors.push(c);
                    colors.len() - 1
                }
            };
            let _ = writeln!(obj, "g {}_{}\nusemtl color{ci}", part.slug, piece.name.replace(' ', "_"));
            let [ox, oy, oz] = part.position;
            for p in &piece.mesh.positions {
                let _ = writeln!(obj, "v {:.5} {:.5} {:.5}", p[0] + ox, p[1] + oy, p[2] + oz);
            }
            for n in &piece.mesh.normals {
                let _ = writeln!(obj, "vn {:.5} {:.5} {:.5}", n[0], n[1], n[2]);
            }
            for t in piece.mesh.indices.chunks(3) {
                let (a, b, c) = (t[0] as usize + base, t[1] as usize + base, t[2] as usize + base);
                let _ = writeln!(obj, "f {a}//{a} {b}//{b} {c}//{c}");
            }
            base += piece.mesh.positions.len();
        }
    }
    (obj, mtl)
}
