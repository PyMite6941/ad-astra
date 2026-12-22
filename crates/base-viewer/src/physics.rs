//! Lunar gravity, sunlight, and a capsule dropped onto the habitat's
//! regolith cover. The base itself (and the ground it lands on) comes from
//! base_scene.rs.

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
        DirectionalLight { illuminance: 10_000.0, shadow_maps_enabled: true, ..default() },
        Transform::from_xyz(-50.0, 1.3, -10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // A capsule dropped from 12 m, a little off the top of the dome (which
    // is about 7.3 m high with its cover), so it lands and rolls off. Under
    // lunar gravity the 4.7 m fall takes about 2.4 s (t = sqrt(2h/g)),
    // instead of about 1 s on Earth. With the base in a lava tube there is a
    // pit here instead: the capsule falls 137 m to its floor in about 13 s.
    commands.spawn((
        RigidBody::Dynamic,
        Collider::capsule(0.5, 2.0),
        Mesh3d(meshes.add(Capsule3d::new(0.5, 2.0))),
        MeshMaterial3d(materials.add(Color::srgb_u8(230, 120, 60))),
        Transform::from_xyz(0.6, 12.0, 0.3),
    ));
}
