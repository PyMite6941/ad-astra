mod physics;
mod setup_data;

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, VideoModeSelection, WindowMode, WindowPlugin};

#[derive(Component)]
struct MyCameraMarker;

fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(10.0, 12.0, 16.0).looking_at(Vec3::ZERO, Vec3::Y),
        MyCameraMarker,
    ));
}

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    mode: WindowMode::Fullscreen(
                        MonitorSelection::Primary,
                        VideoModeSelection::Current,
                    ),
                    ..default()
                }),
                ..default()
            }),
            PhysicsPlugins::default(),
            physics::MoonScenePlugin,
        ))
        .add_systems(Startup, (setup_camera, print_moon_facts))
        .run();
}

/// Prints a few numbers from astra-core so you can see the two crates are connected.
fn print_moon_facts() {
    use astra_core::{body::CelestialBody, constants::EARTH_MOON_DISTANCE, orbit};
    let moon = CelestialBody::moon();
    println!("Moon surface gravity: {:.3} m/s^2", moon.surface_gravity());
    println!("Radio delay to Earth: {:.2} s each way", orbit::light_time_s(EARTH_MOON_DISTANCE));
}