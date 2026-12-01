use glam::{DVec3, Vec3};
use std::path::Path;

#[derive(Clone, Debug)]
pub struct AeroMesh {
    pub triangle_count: usize,
    pub frontal_area_m2: f64,
    pub drag_coefficient: f64,
    pub collider_vertices: Vec<Vec3>, // Used by Rapier3D for physical mesh interaction
}

impl AeroMesh {
    pub fn from_gltf<P: AsRef<Path>>(path: P, drag_coefficient: f64) -> Result<Self, String> {
        let (document, buffers, _) = gltf::import(path).map_err(|e| e.to_string())?;
        let mut triangle_count = 0;
        let mut min = DVec3::splat(f64::INFINITY);
        let mut max = DVec3::splat(f64::NEG_INFINITY);
        let mut collider_vertices = Vec::new();

        for mesh in document.meshes() {
            for primitive in mesh.primitives() {
                let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
                if let (Some(positions), Some(indices)) =
                    (reader.read_positions(), reader.read_indices())
                {
                    for p in positions {
                        let v = DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
                        min = min.min(v);
                        max = max.max(v);
                        collider_vertices.push(Vec3::new(p[0], p[1], p[2]));
                    }
                    triangle_count += indices.into_u32().count() / 3;
                }
            }
        }

        let size = max - min;
        let frontal_area_m2 = (size.x * size.z).max(0.01);

        Ok(Self {
            triangle_count,
            frontal_area_m2,
            drag_coefficient,
            collider_vertices,
        })
    }

    pub fn compute_drag(&self, velocity: DVec3, air_density: f64) -> DVec3 {
        let speed = velocity.length();
        if speed < 1e-6 || air_density <= 0.0 {
            return DVec3::ZERO;
        }
        let drag_mag =
            0.5 * air_density * speed * speed * self.drag_coefficient * self.frontal_area_m2;
        -velocity.normalize() * drag_mag
    }
}