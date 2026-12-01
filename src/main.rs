mod environment;
mod mesh_loader;
mod physics_pipeline;

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPlugin};
use environment::CelestialBody;
use glam::DVec3;
use mesh_loader::AeroMesh;
use physics_pipeline::{
    optimal_lunar_phase_angle_deg, CraftState, SimulationRunner, VehicleSpecs,
};
use bevy_panorbit_camera::{PanOrbitCamera, PanOrbitCameraPlugin};
use bevy_rapier3d::prelude::*;

#[derive(Resource)]
struct SimWorkspace {
    body: CelestialBody,
    specs: VehicleSpecs,
    runner: SimulationRunner,
    throttle: f64,
    pitch_deg: f64,
    running: bool,
    time_warp: usize,
    mesh_path_input: String,
    mesh_status: String,
}

impl Default for SimWorkspace {
    fn default() -> Self {
        let body = CelestialBody::earth();
        let default_path = "assets/rocket.glb".to_string();
        let (mesh, status) = load_or_fallback_mesh(&default_path);

        let specs = VehicleSpecs {
            dry_mass_kg: 25_000.0,
            max_thrust_n: 7_600_000.0,
            isp_s: 311.0,
            mesh,
        };

        let init_state = make_launchpad_state(&body, specs.dry_mass_kg, 400_000.0);

        Self {
            body,
            specs,
            runner: SimulationRunner::new(init_state),
            throttle: 1.0,
            pitch_deg: 0.0,
            running: false,
            time_warp: 1,
            mesh_path_input: default_path,
            mesh_status: status,
        }
    }
}

fn load_or_fallback_mesh(path: &str) -> (AeroMesh, String) {
    match AeroMesh::from_gltf(path, 0.35) {
        Ok(m) => {
            let msg = format!("Loaded {} ({} tris, {:.2} m²)", path, m.triangle_count, m.frontal_area_m2);
            (m, msg)
        }
        Err(_) => (
            AeroMesh {
                triangle_count: 0,
                frontal_area_m2: 10.75,
                drag_coefficient: 0.35,
            },
            "Using default 3.7m cylinder (drop a .glb in assets/)".into(),
        ),
    }
}

fn make_launchpad_state(body: &CelestialBody, dry_mass: f64, fuel_mass: f64) -> CraftState {
    CraftState {
        pos_m: DVec3::new(0.0, body.radius_m + 1.0, 0.0),
        vel_m_s: DVec3::ZERO,
        fuel_mass_kg: fuel_mass,
        dry_mass_kg: dry_mass,
        throttle: 1.0,
        pitch_deg: 0.0,
        time_s: 0.0,
    }
}

#[derive(Component)]
struct PrimaryCraftVisual;

#[derive(Component)]
struct GhostCraftVisual;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(EguiPlugin)
        .add_plugins(PanOrbitCameraPlugin)
        .add_plugins(RapierPhysicsPlugin::<NoUserData>::default())
        .init_resource::<SimWorkspace>()
        .add_systems(Startup, setup_scene)
        .add_systems(Update, (ui_panel, step_simulation, sync_visuals))
        .run();
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    sim: Res<SimWorkspace>,
) {
    // 1. Interactive Orbit Camera (Drag to rotate, Scroll to zoom)
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 20.0, 70.0).looking_at(Vec3::ZERO, Vec3::Y),
        PanOrbitCamera::default(),
    ));

    // 2. Sunlight
    commands.spawn((
        DirectionalLight {
            illuminance: 20_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.8, 0.4, 0.0)),
    ));

    // 3. Visible Launchpad / Ground Plane with Physical Collider
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(150.0, 2.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.35, 0.37, 0.4))),
        Transform::from_xyz(0.0, -16.0, 0.0),
        RigidBody::Fixed,
        Collider::cylinder(1.0, 150.0),
    ));

    // 4. Primary Craft with Convex Hull Collider generated from imported .glb
    let collider = Collider::convex_hull(&sim.specs.mesh.collider_vertices)
        .unwrap_or_else(|| Collider::capsule_y(15.0, 1.85));

    let mut primary = commands.spawn((
        Mesh3d(meshes.add(Capsule3d::new(1.85, 30.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.92, 0.92, 0.95))),
        Transform::from_xyz(0.0, 2.0, 0.0),
        RigidBody::KinematicPositionBased,
        collider,
        PrimaryCraftVisual,
    ));

    if std::path::Path::new("assets/rocket.glb").exists() {
        primary.with_child(SceneRoot(
            asset_server.load(GltfAssetLabel::Scene(0).from_asset("rocket.glb")),
        ));
    }
}

fn step_simulation(time: Res<Time>, mut sim: ResMut<SimWorkspace>) {
    if !sim.running {
        return;
    }
    let dt = 1.0 / 60.0;
    let base_steps = (time.delta_secs_f64() / dt).ceil().min(5.0) as usize;
    let total_steps = base_steps * sim.time_warp;

    let throttle = sim.throttle;
    let pitch = sim.pitch_deg;
    let specs = sim.specs.clone();
    let body = sim.body.clone();

    for _ in 0..total_steps {
        for (_, state) in &mut sim.runner.tracks {
            state.throttle = throttle;
            state.pitch_deg = pitch;
        }
        sim.runner.step_all(&specs, &body, dt);
    }
}

fn sync_visuals(
    sim: Res<SimWorkspace>,
    mut primary_q: Query<&mut Transform, (With<PrimaryCraftVisual>, Without<GhostCraftVisual>)>,
    mut ghost_q: Query<&mut Transform, (With<GhostCraftVisual>, Without<PrimaryCraftVisual>)>,
) {
    let rk4_pos = sim.runner.tracks[0].1.pos_m;
    let euler_pos = sim.runner.tracks[1].1.pos_m;

    for mut tf in &mut primary_q {
        tf.translation = Vec3::ZERO; // Floating origin centered on primary craft
        tf.rotation = Quat::from_rotation_z(-(sim.pitch_deg as f32).to_radians());
    }

    // Ghost craft shows real-time spatial drift between Euler and RK4 solvers!
    for mut tf in &mut ghost_q {
        let diff = (euler_pos - rk4_pos).as_vec3();
        tf.translation = diff;
        tf.rotation = Quat::from_rotation_z(-(sim.pitch_deg as f32).to_radians());
    }
}

fn ui_panel(mut contexts: EguiContexts, mut sim: ResMut<SimWorkspace>) {
    egui::Window::new("AstraSim Multi-Method Workbench").show(contexts.ctx_mut(), |ui| {
        // 1. Planet Selection
        ui.horizontal(|ui| {
            if ui.button("Earth").clicked() {
                sim.body = CelestialBody::earth();
                let s = make_launchpad_state(&sim.body, sim.specs.dry_mass_kg, 400_000.0);
                sim.runner = SimulationRunner::new(s);
                sim.running = false;
            }
            if ui.button("Moon").clicked() {
                sim.body = CelestialBody::moon();
                let s = make_launchpad_state(&sim.body, sim.specs.dry_mass_kg, 400_000.0);
                sim.runner = SimulationRunner::new(s);
                sim.running = false;
            }
        });

        ui.separator();

        // 2. Mesh Importer
        ui.label("Mesh (.glb) Aero Analyzer:");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut sim.mesh_path_input);
            if ui.button("Reload Mesh").clicked() {
                let (m, status) = load_or_fallback_mesh(&sim.mesh_path_input);
                sim.specs.mesh = m;
                sim.mesh_status = status;
            }
        });
        ui.small(&sim.mesh_status);

        ui.separator();

        // 3. Active Force Models (Toggle multiple methods on/off live!)
        ui.label("Active Physics Methods:");
        for (enabled, model) in &mut sim.runner.force_models {
            ui.checkbox(enabled, model.name());
        }

        ui.separator();

        // 4. Parallel Solver Comparison (RK4 vs Euler)
        let rk4 = &sim.runner.tracks[0].1;
        let euler = &sim.runner.tracks[1].1;
        let drift_m = (rk4.pos_m - euler.pos_m).length();
        let alt_km = (rk4.pos_m.length() - sim.body.radius_m) / 1_000.0;

        ui.label(format!("Planet: {} | Time: {:.1} s", sim.body.name, rk4.time_s));
        ui.label(format!("RK4 Altitude: {:.2} km | Speed: {:.1} m/s", alt_km, rk4.vel_m_s.length()));
        ui.label(format!("Solver Drift (RK4 vs Euler): {:.3} m", drift_m));
        ui.label(format!(
            "Min Liftoff Thrust (TWR 1.2): {:.0} kN",
            sim.specs.min_liftoff_thrust(rk4.fuel_mass_kg, &sim.body) / 1_000.0
        ));
        ui.label(format!(
            "Earth->Moon Optimal Phase Angle: {:.1}°",
            optimal_lunar_phase_angle_deg(200_000.0)
        ));

        ui.separator();

        // 5. Flight Controls & Time Warp
        ui.add(egui::Slider::new(&mut sim.throttle, 0.0..=1.0).text("Throttle"));
        ui.add(egui::Slider::new(&mut sim.pitch_deg, 0.0..=90.0).text("Pitch (deg)"));
        ui.add(egui::Slider::new(&mut sim.time_warp, 1..=50).text("Time Warp (x)"));

        ui.horizontal(|ui| {
            if ui.button(if sim.running { "Pause" } else { "Launch / Run" }).clicked() {
                sim.running = !sim.running;
            }
            if ui.button("Reset").clicked() {
                let s = make_launchpad_state(&sim.body, sim.specs.dry_mass_kg, 400_000.0);
                sim.runner = SimulationRunner::new(s);
                sim.running = false;
            }
        });
    });
}