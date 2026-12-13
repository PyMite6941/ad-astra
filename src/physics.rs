//! The 3D test scene: a base module on the ground and a capsule that falls
//! onto it under lunar gravity.

use astra_core::body::CelestialBody;
use avian3d::prelude::*;
use bevy::prelude::*;

pub struct MoonScenePlugin;

impl Plugin for MoonScenePlugin {
    fn build(&self, app: &mut App) {
        // Avian's default gravity is Earth's 9.81 m/s^2. On the Moon it is
        // about 1.62 m/s^2, so things should fall about six times slower.
        let g = CelestialBody::moon().surface_gravity() as f32;
        app.insert_resource(Gravity(Vec3::NEG_Y * g))
            .add_systems(Startup, setup_physics);
    }
}

fn setup_physics(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Sunlight. At the south pole the Sun stays low, so the light comes in
    // almost sideways (about 1.5 degrees above the horizon).
    commands.spawn((
        DirectionalLight { illuminance: 10_000.0, ..default() },
        Transform::from_xyz(-50.0, 1.3, -10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Static base module
    commands.spawn((
        RigidBody::Static,
        Collider::cuboid(4.0, 2.0, 4.0),
        Mesh3d(meshes.add(Cuboid::new(4.0, 2.0, 4.0))),
        MeshMaterial3d(materials.add(Color::srgb_u8(124, 144, 255))),
    ));

    // Dynamic capsule dropped from 5 m. Under lunar gravity it takes about
    // 2.5 s to land (t = sqrt(2h/g)) instead of 1 s on Earth.
    commands.spawn((
        RigidBody::Dynamic,
        Collider::capsule(0.5, 2.0),
        Mesh3d(meshes.add(Capsule3d::new(0.5, 2.0))),
        MeshMaterial3d(materials.add(Color::srgb_u8(230, 230, 230))),
        Transform::from_xyz(0.0, 5.0, 0.0),
    ));
}
