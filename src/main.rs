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
        ))
        .add_systems(Startup, (setup_camera, test))
        .run();
}

fn test() {
    println!("Hello World!");
}