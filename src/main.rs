mod base_scene;
mod physics;
mod setup_data;

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_panorbit_camera::{PanOrbitCamera, PanOrbitCameraPlugin};
use bevy::window::{MonitorSelection, VideoModeSelection, WindowMode, WindowPlugin};

#[derive(Component)]
struct MyCameraMarker;

fn setup_camera(mut commands: Commands) {
    // An orbit camera: drag to turn around the base, right-drag to pan,
    // scroll to zoom. It starts looking at the habitat from the south-east.
    commands.spawn((
        PanOrbitCamera { focus: Vec3::new(0.0, 3.0, -6.0), ..default() },
        Transform::from_xyz(30.0, 20.0, 28.0).looking_at(Vec3::new(0.0, 3.0, -6.0), Vec3::Y),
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
            PanOrbitCameraPlugin,
            physics::MoonScenePlugin,
            base_scene::BaseScenePlugin,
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