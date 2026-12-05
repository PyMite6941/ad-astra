use bevy::prelude::*;
use avian3d::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(PhysicsPlugins::default())
        .add_systems(Startup, setup_physics)
        .run();
}

fn setup_physics(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Static space station module
    commands.spawn((
        RigidBody::Static,
        Collider::cuboid(2.0, 1.0, 2.0),
        Mesh3d(meshes.add(Cuboid::new(4.0, 2.0, 4.0))),
        MeshMaterial3d(materials.add(Color::srgb_u8(124, 144, 255))),
    ));

    // Dynamic ship
    commands.spawn((
        RigidBody::Dynamic,
        Collider::capsule(0.5, 2.0),
        Transform::from_xyz(0.0, 5.0, 0.0),
    ));
}