//! Drawing space: Sun, planets, moons, Saturn's rings, Earth's clouds, the star
//! sky, orbit lines, and markers for deployed objects.
//!
//! COORDINATES. The simulation uses ecliptic J2000 with +Z = north (metres, f64).
//! Bevy uses +Y = up (f32). `to_bevy` converts (x, y, z) → (x, z, −y), a proper
//! rotation, and `ROT` is the same rotation as a quaternion for orientations.
//! Planet meshes are built in the body-fixed frame (pole on +Z, 0° longitude on +X),
//! so a planet's Bevy rotation is simply ROT × (sim orientation).
//!
//! DISPLAY SCALE never feeds back into physics. Three mappings:
//!   Solar/Compressed  distance → 40·√(d / 1 AU) units, radius → 0.35·√(R / 1000 km)
//!   Solar/True        1 unit = 10⁶ km for both (bodies become dots)
//!   Local(body)       1 unit = 1 km, true scale, origin at the body (or followed craft)

use super::retro::{RetroAssets, load_retro_texture, ring};
use super::{MainCamera, SimWorld, SolarScale, SunLight, View, ViewState};
use ad_astra::sim::bodies::{BodyId, body};
use ad_astra::sim::craft::FlightStatus;
use ad_astra::sim::design::DesignKind;
use ad_astra::sim::ephemeris::{self, heliocentric, orientation, orbit_path, surface_unit_body_fixed};
use ad_astra::sim::orbit::conic_points;
use ad_astra::sim::units::AU;
use ad_astra::sim::world::Object;
use bevy::light::GlobalAmbientLight;
use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use bevy_egui::{EguiContexts, egui};
use std::collections::HashMap;

pub fn to_bevy(v: DVec3) -> Vec3 {
    Vec3::new(v.x as f32, v.z as f32, -v.y as f32)
}
pub fn rot() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}
pub fn rot_to_bevy(q: DQuat) -> Quat {
    rot() * q.as_quat()
}

#[derive(Component)]
pub struct BodyVisual(pub BodyId);
#[derive(Component)]
pub struct Clouds;
#[derive(Component)]
pub struct Sky;
#[derive(Component)]
pub struct PointSun;
#[derive(Component)]
pub struct ObjectMarker(pub u32);

/// Where things were drawn this frame (render units), for labels and orbit lines.
#[derive(Resource, Default)]
pub struct DisplayCache {
    pub bodies: HashMap<BodyId, (Vec3, f32)>,
    pub objects: HashMap<u32, Vec3>,
    /// Sim-space origin of the Local view (heliocentric, m).
    pub origin: DVec3,
}

pub fn setup_space(
    mut commands: Commands,
    retro: Res<RetroAssets>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    commands.insert_resource(DisplayCache::default());
    commands.insert_resource(GlobalAmbientLight { color: Color::WHITE, brightness: 60.0, affects_lightmapped_meshes: true });
    for id in BodyId::ALL {
        let b = body(id);
        let tex = b.texture.and_then(|p| load_retro_texture(p, 256, 128)).map(|i| images.add(i));
        let is_sun = id == BodyId::Sun;
        let base = if tex.is_some() { Color::WHITE } else { Color::srgb(b.color[0], b.color[1], b.color[2]) };
        let mat = materials.add(StandardMaterial {
            base_color: base,
            base_color_texture: tex.or_else(|| retro.patterns.get(&super::retro::Pattern::Regolith).cloned()),
            unlit: is_sun,
            perceptual_roughness: 1.0,
            metallic: 0.0,
            reflectance: 0.1,
            ..default()
        });
        let mut e = commands.spawn((BodyVisual(id), Mesh3d(retro.planet_mesh.clone()), MeshMaterial3d(mat), Transform::default(), Visibility::Visible));
        if id == BodyId::Earth {
            if let Some(clouds) = load_retro_texture("textures/2k_earth_clouds.jpg", 256, 128) {
                let cm = materials.add(StandardMaterial {
                    base_color_texture: Some(images.add(clouds)),
                    alpha_mode: AlphaMode::Add,
                    perceptual_roughness: 1.0,
                    ..default()
                });
                e.with_child((Clouds, Mesh3d(retro.planet_mesh.clone()), MeshMaterial3d(cm), Transform::from_scale(Vec3::splat(1.015))));
            }
        }
        if let Some((inner, outer)) = b.rings_m {
            let tex = load_retro_texture("textures/2k_saturn_ring_alpha.png", 256, 8).map(|i| images.add(i));
            let rm = materials.add(StandardMaterial {
                base_color_texture: tex,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                unlit: true,
                base_color: Color::srgb(0.85, 0.8, 0.7),
                ..default()
            });
            let mesh = meshes.add(ring((inner / b.radius_m) as f32, (outer / b.radius_m) as f32, 48));
            e.with_child((Mesh3d(mesh), MeshMaterial3d(rm), Transform::default()));
        }
        if is_sun {
            e.with_child((
                PointSun,
                PointLight { intensity: 3.0e8, range: 1.0e5, radius: 0.0, shadow_maps_enabled: false, ..default() },
                Transform::default(),
            ));
        }
    }
    // Star sky: a huge inward-facing sphere centred on the camera.
    let stars = load_retro_texture("textures/2k_stars_milky_way.jpg", 512, 256).map(|i| images.add(i));
    let sky = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.55, 0.6),
        base_color_texture: stars,
        unlit: true,
        cull_mode: Some(Face::Front),
        ..default()
    });
    commands.spawn((Sky, Mesh3d(retro.planet_mesh.clone()), MeshMaterial3d(sky), Transform::from_scale(Vec3::splat(4.0e8))));
    commands.spawn((
        SunLight,
        DirectionalLight { illuminance: 12_000.0, shadow_maps_enabled: false, ..default() },
        Transform::default().looking_to(Vec3::new(-1.0, -0.5, -0.3), Vec3::Y),
    ));
}

/// Display radius for a body in the current solar mapping.
fn solar_radius(id: BodyId, scale: SolarScale) -> f32 {
    let r_km = body(id).radius_m / 1000.0;
    match scale {
        SolarScale::Compressed => (0.35 * (r_km / 1000.0).sqrt()) as f32,
        SolarScale::True => (r_km / 1.0e6) as f32,
    }
}

/// Display position of a heliocentric point that belongs to `parent`'s system.
fn solar_position(id: BodyId, t: f64, scale: SolarScale) -> Vec3 {
    match scale {
        SolarScale::True => to_bevy(heliocentric(id, t).pos / 1.0e9),
        SolarScale::Compressed => {
            let b = body(id);
            match b.parent {
                None => Vec3::ZERO,
                Some(BodyId::Sun) => {
                    let p = heliocentric(id, t).pos;
                    to_bevy(p.normalize_or_zero() * 40.0 * (p.length() / AU).sqrt())
                }
                Some(parent) => {
                    let rel = ephemeris::state_relative(id, parent, t).pos;
                    solar_position(parent, t, scale) + to_bevy(rel.normalize_or_zero()) * compressed_moon_distance(parent, rel.length(), scale)
                }
            }
        }
    }
}

fn compressed_moon_distance(parent: BodyId, d: f64, scale: SolarScale) -> f32 {
    let pr = solar_radius(parent, scale);
    pr * (1.6 + 1.5 * (d / body(parent).radius_m).log10().max(0.0) as f32)
}

/// Where a point given relative to `body_id` (metres, sim frame) is drawn in the current view.
pub fn place(vs: &ViewState, cache: &DisplayCache, body_id: BodyId, rel: DVec3, t: f64) -> Vec3 {
    match vs.view {
        View::Local(_) => to_bevy((heliocentric(body_id, t).pos + rel - cache.origin) / 1000.0),
        View::Solar => {
            let (c, r) = cache.bodies.get(&body_id).copied().unwrap_or((Vec3::ZERO, 1.0));
            let br = body(body_id).radius_m;
            let k = rel.length() / br;
            // Keep craft just outside the planet sphere, a little further for higher orbits.
            c + to_bevy(rel.normalize_or_zero()) * r * (1.0 + 0.15 * (k.max(1.0)).log10() as f32 * 3.0 + 0.05)
        }
        _ => Vec3::ZERO,
    }
}

pub fn update_bodies(
    vs: Res<ViewState>,
    world: Res<SimWorld>,
    mut cache: ResMut<DisplayCache>,
    mut q: Query<(&BodyVisual, &mut Transform, &mut Visibility), Without<Clouds>>,
    mut clouds: Query<(&mut Transform, &mut Visibility), (With<Clouds>, Without<BodyVisual>)>,
    mut sky: Query<&mut Transform, (With<Sky>, Without<BodyVisual>, Without<Clouds>, Without<MainCamera>)>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
) {
    let t = world.t;
    let space = matches!(vs.view, View::Solar | View::Local(_));
    // Local-view origin: the body centre, or the followed craft.
    if let View::Local(b) = vs.view {
        let mut origin = heliocentric(b, t).pos;
        if let Some(Object::Craft(c)) = vs.follow.and_then(|id| world.get(id)) {
            origin = heliocentric(c.body, t).pos + c.state.r;
        }
        cache.origin = origin;
    }
    cache.bodies.clear();
    for (bv, mut tf, mut vis) in &mut q {
        let id = bv.0;
        let (pos, r) = match vs.view {
            View::Solar => (solar_position(id, t, vs.solar_scale), solar_radius(id, vs.solar_scale)),
            View::Local(_) => (to_bevy((heliocentric(id, t).pos - cache.origin) / 1000.0), (body(id).radius_m / 1000.0) as f32),
            _ => (Vec3::ZERO, 1.0),
        };
        cache.bodies.insert(id, (pos, r));
        tf.translation = pos;
        tf.scale = Vec3::splat(r);
        tf.rotation = rot_to_bevy(orientation(id, t));
        *vis = if space { Visibility::Visible } else { Visibility::Hidden };
    }
    // Clouds drift slowly relative to the ground (purely visual).
    // Hide the cloud shell when the camera is close to Earth: seen from below or
    // edge-on, one translucent low-poly shell just looks like a grey wall.
    let cam_pos = cam.single().map(|c| c.translation()).unwrap_or(Vec3::splat(f32::MAX));
    let near_earth = cache.bodies.get(&BodyId::Earth).is_some_and(|&(c, r)| cam_pos.distance(c) < r * 1.6);
    for (mut tf, mut vis) in &mut clouds {
        tf.rotation = Quat::from_rotation_z((t / 86_400.0 * 0.05) as f32 % std::f32::consts::TAU);
        *vis = if near_earth { Visibility::Hidden } else { Visibility::Inherited };
    }
    if let (Ok(mut s), Ok(c)) = (sky.single_mut(), cam.single()) {
        s.translation = c.translation();
    }
}

pub fn update_lights(
    vs: Res<ViewState>,
    world: Res<SimWorld>,
    mut dir: Query<(&mut DirectionalLight, &mut Transform), With<SunLight>>,
    mut point: Query<&mut PointLight, With<PointSun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    let Ok((mut light, mut tf)) = dir.single_mut() else { return };
    // Ambient is NOT physical (space has none); it just keeps shadowed sides readable.
    // At a base during local night it is raised so you can still see the layout.
    ambient.brightness = 60.0;
    let solar = vs.view == View::Solar;
    for mut p in &mut point {
        p.intensity = if solar { if vs.solar_scale == SolarScale::True { 3.0e11 } else { 3.0e8 } } else { 0.0 };
        p.range = if solar { 1.0e5 } else { 0.0 };
    }
    let t = world.t;
    match vs.view {
        View::Solar => light.illuminance = 0.0,
        View::Local(b) => {
            light.illuminance = 12_000.0;
            let to_sun = to_bevy(ephemeris::sun_direction(b, t));
            *tf = Transform::default().looking_to(-to_sun, Vec3::Y);
        }
        View::Base(id) => {
            light.illuminance = 12_000.0;
            if let Some(Object::Base(bs)) = world.get(id) {
                let dir = super::parts::sun_in_base_frame(bs.body, bs.lat_deg, bs.lon_deg, t);
                light.illuminance = if dir.y > 0.0 { 12_000.0 } else { 0.0 };
                if dir.y <= 0.0 {
                    ambient.brightness = 600.0;
                }
                *tf = Transform::default().looking_to(-dir, if dir.abs().y > 0.99 { Vec3::X } else { Vec3::Y });
            }
        }
        View::Builder => {
            light.illuminance = 12_000.0;
            *tf = Transform::default().looking_to(Vec3::new(-0.5, -1.0, -0.35), Vec3::Y);
        }
    }
}

/// Keep one marker entity per deployed object and move it each frame.
#[allow(clippy::too_many_arguments)]
pub fn sync_objects(
    mut commands: Commands,
    vs: Res<ViewState>,
    world: Res<SimWorld>,
    retro: Res<RetroAssets>,
    mut cache: ResMut<DisplayCache>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut markers: Query<(Entity, &ObjectMarker, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>)>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
) {
    let t = world.t;
    let cam_pos = cam.single().map(|c| c.translation()).unwrap_or(Vec3::ZERO);
    let space = matches!(vs.view, View::Solar | View::Local(_));
    let mut seen = Vec::new();
    cache.objects.clear();
    for (e, m, mut tf, mut vis, mat) in &mut markers {
        let Some(o) = world.get(m.0) else {
            commands.entity(e).despawn();
            continue;
        };
        seen.push(m.0);
        let pos = match o {
            Object::Craft(c) => place(&vs, &cache, c.body, c.state.r, t),
            Object::Base(b) => {
                let up = orientation(b.body, t) * surface_unit_body_fixed(b.lat_deg.to_radians(), b.lon_deg.to_radians());
                place(&vs, &cache, b.body, up * body(b.body).radius_m * 1.002, t)
            }
        };
        cache.objects.insert(m.0, pos);
        tf.translation = pos;
        tf.scale = Vec3::splat((pos.distance(cam_pos) * 0.005).max(1e-6));
        if let Object::Craft(c) = o {
            tf.rotation = rot_to_bevy(c.model_rotation());
        }
        *vis = if space { Visibility::Visible } else { Visibility::Hidden };
        let crashed = matches!(o, Object::Craft(c) if c.status == FlightStatus::Crashed);
        let selected = vs.selected_object == Some(m.0);
        if let Some(mut mm) = materials.get_mut(&mat.0) {
            let col = if crashed {
                Color::srgb(0.4, 0.1, 0.1)
            } else if selected {
                Color::srgb(1.0, 0.95, 0.2)
            } else {
                kind_color(o.kind())
            };
            if mm.base_color != col {
                mm.base_color = col;
                mm.emissive = col.to_linear() * 0.6;
            }
        }
    }
    for o in &world.objects {
        if !seen.contains(&o.id()) {
            let mat = materials.add(StandardMaterial { base_color: kind_color(o.kind()), unlit: true, ..default() });
            commands.spawn((ObjectMarker(o.id()), Mesh3d(retro.octahedron.clone()), MeshMaterial3d(mat), Transform::default(), Visibility::Hidden));
        }
    }
}

pub fn kind_color(k: DesignKind) -> Color {
    match k {
        DesignKind::Spacecraft => Color::srgb(1.0, 0.55, 0.15),
        DesignKind::Satellite => Color::srgb(0.3, 0.9, 1.0),
        DesignKind::Base => Color::srgb(0.4, 1.0, 0.4),
    }
}

/// Orbit lines (gizmos are redrawn every frame; nothing is cached).
pub fn draw_orbits(vs: Res<ViewState>, world: Res<SimWorld>, cache: Res<DisplayCache>, mut gizmos: Gizmos) {
    if !vs.show_orbits {
        return;
    }
    let t = world.t;
    match vs.view {
        View::Solar => {
            for id in BodyId::ALL {
                let b = body(id);
                let Some(parent) = b.parent else { continue };
                let pts = orbit_path(id, t, 128);
                let color = if parent == BodyId::Sun { Color::srgba(0.4, 0.5, 0.8, 0.5) } else { Color::srgba(0.5, 0.5, 0.5, 0.35) };
                let (pc, _) = cache.bodies.get(&parent).copied().unwrap_or((Vec3::ZERO, 1.0));
                let line = pts.iter().map(|p| match vs.solar_scale {
                    SolarScale::True => pc + to_bevy(*p / 1.0e9),
                    SolarScale::Compressed => {
                        if parent == BodyId::Sun {
                            to_bevy(p.normalize_or_zero() * 40.0 * (p.length() / AU).sqrt())
                        } else {
                            pc + to_bevy(p.normalize_or_zero()) * compressed_moon_distance(parent, p.length(), vs.solar_scale)
                        }
                    }
                });
                gizmos.linestrip(line, color);
            }
        }
        View::Local(center) => {
            // Moons of this body.
            for m in ad_astra::sim::bodies::children(center) {
                let pts = orbit_path(m.id, t, 128);
                gizmos.linestrip(pts.iter().map(|p| place(&vs, &cache, center, *p, t)), Color::srgba(0.5, 0.5, 0.6, 0.4));
            }
            for o in &world.objects {
                let Object::Craft(c) = o else { continue };
                if c.body != center {
                    continue;
                }
                let sel = vs.selected_object == Some(c.id);
                // Past trail.
                let trail_col = kind_color(c.design.kind).with_alpha(if sel { 0.9 } else { 0.45 });
                gizmos.linestrip(c.trail.iter().map(|p| place(&vs, &cache, c.body, *p, t)), trail_col);
                // Predicted path from the current orbital elements (two-body conic).
                let el = &c.telemetry.elements;
                if c.status == FlightStatus::Flying {
                    let max_r = body(center).radius_m * 200.0;
                    let pts = conic_points(el, body(center).mu, 180, max_r);
                    gizmos.linestrip(
                        pts.iter().map(|p| place(&vs, &cache, c.body, *p, t)),
                        Color::srgba(1.0, 1.0, 1.0, if sel { 0.6 } else { 0.2 }),
                    );
                }
            }
        }
        _ => {}
    }
}

/// Clickable labels for bodies and objects, drawn by egui on top of the 3D view.
pub fn draw_labels(
    mut contexts: EguiContexts,
    mut vs: ResMut<ViewState>,
    world: Res<SimWorld>,
    cache: Res<DisplayCache>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) -> Result {
    if !vs.show_labels || !matches!(vs.view, View::Solar | View::Local(_)) {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let Ok((camera, ct)) = cam.single() else { return Ok(()) };
    let forward = ct.forward();
    let mut clicked_body = None;
    let mut clicked_obj = None;
    let label = |id: egui::Id, world_pos: Vec3, text: &str, color: egui::Color32| -> bool {
        let eye = ct.translation();
        if (world_pos - eye).dot(*forward) <= 0.0 {
            return false;
        }
        // Hide the label if a planet's sphere is between the camera and the point.
        // Spheres are shrunk 1 % so a point sitting ON the near side of a planet (a base,
        // a landed craft) stays visible; on the far side the sight line enters first.
        let to = world_pos - eye;
        let dist = to.length();
        let dir = to / dist;
        let hidden = cache.bodies.values().any(|&(c, r)| {
            let r = r * 0.99;
            if c.distance(world_pos) < r * 0.5 {
                return false; // this is the body's own centre label
            }
            let t = (c - eye).dot(dir); // closest approach of the sight line to the centre
            let d2 = (eye + dir * t).distance_squared(c);
            if d2 >= r * r {
                return false;
            }
            let entry = t - (r * r - d2).sqrt(); // where the sight line enters the sphere
            entry > 0.0 && entry < dist
        });
        if hidden {
            return false;
        }
        let Ok(p) = camera.world_to_viewport(ct, world_pos) else { return false };
        // world_to_viewport already returns logical pixels, which equal egui points.
        let pos = egui::pos2(p.x + 6.0, p.y - 8.0);
        let mut hit = false;
        egui::Area::new(id).fixed_pos(pos).order(egui::Order::Background).interactable(true).show(ctx, |ui| {
            let r = ui.add(egui::Label::new(egui::RichText::new(text).color(color).size(12.0).monospace()).sense(egui::Sense::click()));
            hit = r.clicked();
        });
        hit
    };
    for id in BodyId::ALL {
        let Some(&(pos, _)) = cache.bodies.get(&id) else { continue };
        // In the Local view, only label this body's family to avoid clutter.
        if let View::Local(c) = vs.view {
            let b = body(id);
            if !(id == c || b.parent == Some(c) || body(c).parent == Some(id) || id == BodyId::Sun) {
                continue;
            }
        }
        if label(egui::Id::new(("body", id as u32)), pos, body(id).name, egui::Color32::from_rgb(200, 210, 255)) {
            clicked_body = Some(id);
        }
    }
    for o in &world.objects {
        let Some(&pos) = cache.objects.get(&o.id()) else { continue };
        if let View::Local(c) = vs.view {
            if o.body() != c {
                continue;
            }
        }
        let c = kind_color(o.kind()).to_srgba();
        let col = egui::Color32::from_rgb((c.red * 255.0) as u8, (c.green * 255.0) as u8, (c.blue * 255.0) as u8);
        if label(egui::Id::new(("obj", o.id())), pos, &format!("• {}", o.name()), col) {
            clicked_obj = Some(o.id());
        }
    }
    if let Some(b) = clicked_body {
        vs.follow = None;
        vs.set_view(View::Local(b));
    }
    if let Some(id) = clicked_obj {
        vs.selected_object = Some(id);
        if let Some(o) = world.get(id) {
            if let View::Local(_) = vs.view {
                if matches!(o, Object::Craft(_)) {
                    vs.follow = Some(id);
                    vs.reframe = true;
                }
            } else {
                vs.set_view(View::Local(o.body()));
            }
        }
    }
    Ok(())
}
