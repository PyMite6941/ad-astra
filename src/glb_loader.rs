use bevy::prelude::*;

fn spawn_ship(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((
        SceneRoot(
            asset_server.load(
                GltfAssetLabel::Scene(0).from_asset("models/ship.glb")
            )
        ),
        Transform::from_xyz(0.0, 0.0, -5.0),
    ));
}