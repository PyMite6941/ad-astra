//! Shows the moon base from astra-models in the 3D app.
//!
//! The same code that writes the .glb files builds the meshes here, so what
//! you see in the app is exactly what the exporter writes and what the tests
//! check. Edit designs/default.txt while the app is running and press R to
//! rebuild the base from the new numbers.
//!
//! Press T to step through the four scenarios (flat ground, craters, lava
//! tube, both), or 1 to 4 to pick one. A scenario only switches the lava
//! tube and the craters on or off; every other number stays the same.

use astra_models::mesh::Mesh as ModelMesh;
use astra_models::{build_base, BaseDesign, SCENARIOS};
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
            .insert_resource(Scenario(None))
            .add_systems(Startup, spawn_base)
            .add_systems(Update, (reload_on_key, aim_camera));
    }
}

/// Marks everything that belongs to the base, so a reload can remove it.
#[derive(Component)]
pub struct BaseEntity;

/// Where the camera should look, and from how far: the habitat, which is
/// 125 m down in the cave when the base is in a lava tube.
#[derive(Resource)]
pub struct BaseFocus(pub Vec3, pub f32);

/// The scenario picked with T or 1-4, or None to use the design file's own
/// `lava_tube` and `craters` settings.
#[derive(Resource)]
pub struct Scenario(pub Option<usize>);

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
    scenario: Res<Scenario>,
) {
    let (mut design, source) = load_design();
    if let Some(k) = scenario.0 {
        design = design.with_scenario(k);
    }
    let base = build_base(&design);
    let (scenario_name, scenario_what, _, _) = SCENARIOS[design.scenario()];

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
            // The ground, the regolith cover, the pit's rock and the fallen
            // blocks are solid to the physics, so the falling capsule lands
            // on them. The cave's open space is not.
            let solid = matches!(part.slug, "ground" | "regolith_cover")
                || (part.slug == "lava_pit" && !matches!(piece.name.as_str(), "cave space" | "unmapped tube"));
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
            "{source}\nScenario: {scenario_name} ({scenario_what})\nChecks: {passed} of {} pass\n\
             T: next scenario   1-4: neither / craters / tube / both   R: reload the design file\n\
             Drag: orbit   Right-drag: pan   Scroll: zoom",
            checks.len()
        )),
        TextFont { font_size: FontSize::Px(16.0), ..default() },
        Node { position_type: PositionType::Absolute, top: Val::Px(12.0), left: Val::Px(12.0), ..default() },
        StatusText,
        BaseEntity,
    ));
}

/// R reloads the design file; T and 1-4 switch the scenario. Either way
/// the old base is removed and a new one built.
fn reload_on_key(
    keys: Res<ButtonInput<KeyCode>>,
    old: Query<Entity, With<BaseEntity>>,
    mut commands: Commands,
    meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<StandardMaterial>>,
    mut scenario: ResMut<Scenario>,
) {
    let picks = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];
    if let Some(k) = picks.iter().position(|key| keys.just_pressed(*key)) {
        scenario.0 = Some(k);
    } else if keys.just_pressed(KeyCode::KeyT) {
        // Start from whatever is showing now, then go to the next one.
        let now = scenario.0.unwrap_or_else(|| load_design().0.scenario());
        scenario.0 = Some((now + 1) % SCENARIOS.len());
    } else if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    spawn_base(commands, meshes, materials, scenario.into());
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
