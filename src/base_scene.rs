//! Shows the moon base from astra-models in the 3D app.
//!
//! The same code that writes the .glb files builds the meshes here, so what
//! you see in the app is exactly what the exporter writes and what the tests
//! check. Edit designs/default.txt while the app is running and press R to
//! rebuild the base from the new numbers.

use astra_models::mesh::Mesh as ModelMesh;
use astra_models::{build_base, BaseDesign};
use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// The design file the app reads, relative to where you run `cargo run`.
pub const DESIGN_FILE: &str = "designs/default.txt";

pub struct BaseScenePlugin;

impl Plugin for BaseScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(BaseFocus(Vec3::new(0.0, 3.0, -6.0), 45.0))
            .add_systems(Startup, spawn_base)
            .add_systems(Update, (reload_on_r, aim_camera));
    }
}

/// Marks everything that belongs to the base, so a reload can remove it.
#[derive(Component)]
pub struct BaseEntity;

/// Where the camera should look, and from how far: the habitat, which is
/// 125 m down in the cave when the base is in a lava tube.
#[derive(Resource)]
pub struct BaseFocus(pub Vec3, pub f32);

/// The line of text in the top corner.
#[derive(Component)]
struct StatusText;

/// Reads the design file. If it's missing or has a mistake, says so and
/// uses the built-in defaults, so the app still opens.
fn load_design() -> (BaseDesign, String) {
    match std::fs::read_to_string(DESIGN_FILE) {
        Ok(text) => match BaseDesign::from_text(&text) {
            Ok(d) => (d, format!("Design: {DESIGN_FILE}")),
            Err(e) => {
                eprintln!("{DESIGN_FILE}: {e}");
                (BaseDesign::default(), format!("{DESIGN_FILE} has a mistake (see terminal), showing defaults"))
            }
        },
        Err(_) => (BaseDesign::default(), "Design: built-in defaults".to_string()),
    }
}

/// Turns an astra-models mesh (f64, metres) into a Bevy mesh (f32).
pub fn to_bevy_mesh(m: &ModelMesh) -> Mesh {
    let pos: Vec<[f32; 3]> = m.positions.iter().map(|p| p.map(|v| v as f32)).collect();
    let nor: Vec<[f32; 3]> = m.normals.iter().map(|n| n.map(|v| v as f32)).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_indices(Indices::U32(m.indices.clone()))
}

/// Turns a mesh into a physics collider with the exact same triangles.
fn to_collider(m: &ModelMesh) -> Collider {
    let verts = m.positions.iter().map(|p| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32)).collect();
    let tris = m.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    Collider::trimesh(verts, tris)
}

fn spawn_base(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (design, source) = load_design();
    let base = build_base(&design);

    for part in &base.parts {
        let [x, y, z] = part.position.map(|v| v as f32);
        for piece in &part.pieces {
            let [r, g, b, a] = piece.color.map(|v| v as f32);
            let see_through = a < 1.0;
            let mut material = StandardMaterial {
                base_color: Color::srgba(r, g, b, a),
                perceptual_roughness: 0.9,
                ..default()
            };
            if see_through {
                // Blend with what's behind, and draw the inside faces too.
                material.alpha_mode = AlphaMode::Blend;
                material.double_sided = true;
                material.cull_mode = None;
            }
            let mut e = commands.spawn((
                Mesh3d(meshes.add(to_bevy_mesh(&piece.mesh))),
                MeshMaterial3d(materials.add(material)),
                Transform::from_xyz(x, y, z),
                Name::new(format!("{} / {}", part.name, piece.name)),
                BaseEntity,
            ));
            // The ground, the regolith cover and the pit's rock are solid to
            // the physics, so the falling capsule lands on them.
            let solid = matches!(part.slug, "ground" | "regolith_cover")
                || (part.slug == "lava_pit" && piece.name != "cave space");
            if solid {
                e.insert((RigidBody::Static, to_collider(&piece.mesh)));
            }
        }
    }

    // Point the camera at the habitat (down in the cave for a lava tube).
    let hab = base.part("habitat").map(|p| p.position).unwrap_or([0.0; 3]).map(|v| v as f32);
    let in_tube = design.in_lava_tube();
    commands.insert_resource(BaseFocus(Vec3::new(hab[0], hab[1] + 3.0, hab[2] - if in_tube { 0.0 } else { 6.0 }), if in_tube { 70.0 } else { 45.0 }));

    let checks = base.all_checks();
    let passed = checks.iter().filter(|(_, c)| c.ok).count();
    for (part, c) in checks.iter().filter(|(_, c)| !c.ok) {
        eprintln!("FAILED  {part}: {} ({})", c.label, c.detail);
    }
    commands.spawn((
        Text::new(format!(
            "{source}\nChecks: {passed} of {} pass\nR: reload the design file   Drag: orbit   Right-drag: pan   Scroll: zoom",
            checks.len()
        )),
        TextFont { font_size: FontSize::Px(16.0), ..default() },
        Node { position_type: PositionType::Absolute, top: Val::Px(12.0), left: Val::Px(12.0), ..default() },
        StatusText,
        BaseEntity,
    ));
}

fn reload_on_r(
    keys: Res<ButtonInput<KeyCode>>,
    old: Query<Entity, With<BaseEntity>>,
    mut commands: Commands,
    meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<StandardMaterial>>,
) {
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    spawn_base(commands, meshes, materials);
}

/// Moves the orbit camera smoothly to the base whenever it is rebuilt.
fn aim_camera(focus: Res<BaseFocus>, mut cams: Query<&mut bevy_panorbit_camera::PanOrbitCamera>) {
    if !focus.is_changed() {
        return;
    }
    for mut cam in &mut cams {
        cam.target_focus = focus.0;
        cam.target_radius = focus.1;
    }
}
