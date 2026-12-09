//! Part scenes and the builder's direct manipulation.
//!
//! RENDERING: each part is one entity using a UNIT mesh of its shape (1 m
//! bounding box) with Transform.scale = part size, rotation = part rotation and
//! translation = part position. Builder frame = Bevy frame (metres, +Y up), so
//! no conversion is needed. The same renderer shows the design being edited
//! (Builder view) and a deployed base (Base view).
//!
//! PICKING (Rust only, no picking plugin): the mouse ray is moved into each
//! part's local frame (undo translation, rotation, then divide by half-size) so
//! the part becomes the box [−1, 1]³; a slab test gives the hit distance. The
//! nearest hit wins. (Picks use the bounding box, so clicking just beside a
//! sphere's curve can still select it.)
//!
//! HANDLES: Move = arrows along world X/Y/Z; Scale = stubs on the part's own
//! face normals (the opposite face stays put); Rotate = rings around world axes.
//! Dragging projects the mouse ray onto the handle's axis (closest point between
//! two lines) and snaps the change to the grid.

use super::retro::{Pattern, RetroAssets, pattern_for};
use super::{Editor, MainCamera, SimWorld, Tool, View, ViewState};
use ad_astra::sim::bodies::{BodyId, body};
use ad_astra::sim::design::Design;
use ad_astra::sim::ephemeris::{self, orientation, surface_unit_body_fixed};
use ad_astra::sim::structure::Part;
use ad_astra::sim::world::Object;
use bevy::math::{DQuat, DVec3, EulerRot};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiContexts;
use bevy_panorbit_camera::PanOrbitCamera;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    Editor,
    Base(u32),
}

#[derive(Component)]
/// Marks a part entity; the id is kept for debugging (inspect it in a debugger).
#[allow(dead_code)]
pub struct PartEntity(pub u32);
#[derive(Component)]
pub struct Ground;

#[derive(Clone, PartialEq)]
struct LookKey {
    shape: ad_astra::sim::structure::Shape,
    color: [u8; 3],
    pattern: Pattern,
    selected: bool,
}

#[derive(Resource, Default)]
pub struct PartScene {
    source: Option<Source>,
    entities: HashMap<u32, (Entity, Handle<StandardMaterial>, Option<LookKey>)>,
}

pub fn setup_parts(mut commands: Commands, retro: Res<RetroAssets>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(PartScene::default());
    let mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.35, 0.35, 0.37),
        base_color_texture: retro.patterns.get(&Pattern::Regolith).cloned(),
        perceptual_roughness: 1.0,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(400.0)),
        ..default()
    });
    commands.spawn((
        Ground,
        Mesh3d(retro.cube.clone()),
        MeshMaterial3d(mat),
        Transform::from_xyz(0.0, -0.25, 0.0).with_scale(Vec3::new(4000.0, 0.5, 4000.0)),
        Visibility::Hidden,
    ));
}

/// Unit vector toward the Sun in a base's local frame (x = east, y = up, z = south).
pub fn sun_in_base_frame(b: BodyId, lat_deg: f64, lon_deg: f64, t: f64) -> Vec3 {
    let up = orientation(b, t) * surface_unit_body_fixed(lat_deg.to_radians(), lon_deg.to_radians());
    let pole = ephemeris::pole(b);
    let east = pole.cross(up).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
    let north = up.cross(east);
    let s = ephemeris::sun_direction(b, t);
    Vec3::new(s.dot(east) as f32, s.dot(up) as f32, -s.dot(north) as f32).normalize_or_zero()
}

#[allow(clippy::too_many_arguments)]
pub fn sync_part_scene(
    mut commands: Commands,
    mut scene: ResMut<PartScene>,
    vs: Res<ViewState>,
    editor: Res<Editor>,
    world: Res<SimWorld>,
    retro: Res<RetroAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut parts_q: Query<(&mut Transform, &mut Mesh3d), (With<PartEntity>, Without<Ground>)>,
    mut ground: Query<(&mut Visibility, &MeshMaterial3d<StandardMaterial>), With<Ground>>,
    mut clear: ResMut<ClearColor>,
    cam: Query<Entity, With<MainCamera>>,
) {
    let (source, design, ground_color, fog): (Option<Source>, Option<&Design>, Color, Option<Color>) = match vs.view {
        View::Builder => (Some(Source::Editor), Some(&editor.design), Color::srgb(0.32, 0.33, 0.36), None),
        View::Base(id) => match world.get(id) {
            Some(Object::Base(b)) => {
                let c = body(b.body).color;
                let fog = body(b.body).atmosphere.map(|_| Color::srgb(c[0] * 0.8, c[1] * 0.7, c[2] * 0.7));
                (Some(Source::Base(id)), Some(&b.design), Color::srgb(c[0] * 0.6, c[1] * 0.6, c[2] * 0.6), fog)
            }
            _ => (None, None, Color::BLACK, None),
        },
        _ => (None, None, Color::BLACK, None),
    };
    // Sky colour & N64-style distance fog (only where there is air).
    clear.0 = fog.unwrap_or(if source == Some(Source::Editor) { Color::srgb(0.05, 0.06, 0.1) } else { Color::srgb(0.0, 0.0, 0.02) });
    if let Ok(c) = cam.single() {
        match fog {
            Some(col) => {
                commands.entity(c).insert(DistanceFog { color: col, falloff: FogFalloff::Linear { start: 40.0, end: 400.0 }, ..default() });
            }
            None => {
                commands.entity(c).remove::<DistanceFog>();
            }
        }
    }
    if let Ok((mut v, gm)) = ground.single_mut() {
        *v = if source.is_some() { Visibility::Visible } else { Visibility::Hidden };
        if let Some(mut m) = materials.get_mut(&gm.0) {
            if m.base_color != ground_color {
                m.base_color = ground_color;
            }
        }
    }
    if source != scene.source {
        for (_, (e, _, _)) in scene.entities.drain() {
            commands.entity(e).despawn();
        }
        scene.source = source;
    }
    let Some(design) = design else { return };
    let selected = if source == Some(Source::Editor) { editor.selected } else { None };
    let mut alive = Vec::with_capacity(design.parts.len());
    for p in &design.parts {
        alive.push(p.id);
        let key = LookKey { shape: p.shape, color: p.color, pattern: pattern_for(&p.material, &p.function), selected: selected == Some(p.id) };
        let tf = part_transform(p);
        let entry = scene.entities.entry(p.id).or_insert_with(|| {
            let mat = materials.add(StandardMaterial::default());
            let e = commands.spawn((PartEntity(p.id), Mesh3d(retro.shapes[&p.shape].clone()), MeshMaterial3d(mat.clone()), tf)).id();
            (e, mat, None)
        });
        if let Ok((mut t, mut mesh)) = parts_q.get_mut(entry.0) {
            *t = tf;
            if mesh.0 != retro.shapes[&p.shape] {
                mesh.0 = retro.shapes[&p.shape].clone();
            }
        }
        if entry.2.as_ref() != Some(&key) {
            if let Some(mut m) = materials.get_mut(&entry.1) {
                let [r, g, b] = p.color;
                m.base_color = Color::srgb_u8(r, g, b);
                m.base_color_texture = retro.patterns.get(&key.pattern).cloned();
                m.perceptual_roughness = 1.0;
                m.metallic = 0.0;
                m.alpha_mode = if key.pattern == Pattern::Glass { AlphaMode::Blend } else { AlphaMode::Opaque };
                m.emissive = if key.selected { LinearRgba::rgb(0.15, 0.12, 0.0) } else { LinearRgba::BLACK };
            }
            entry.2 = Some(key);
        }
    }
    let gone: Vec<u32> = scene.entities.keys().filter(|id| !alive.contains(id)).copied().collect();
    for id in gone {
        if let Some((e, _, _)) = scene.entities.remove(&id) {
            commands.entity(e).despawn();
        }
    }
}

pub fn part_transform(p: &Part) -> Transform {
    Transform {
        translation: DVec3::from_array(p.position).as_vec3(),
        rotation: p.rotation().as_quat(),
        scale: DVec3::from_array(p.size).as_vec3(),
    }
}

// ---------------------------------------------------------------------------
// Picking & handles
// ---------------------------------------------------------------------------

/// Ray vs. a part's oriented bounding box. Returns the hit distance along the ray.
pub fn ray_part(origin: Vec3, dir: Vec3, p: &Part) -> Option<f32> {
    let q = p.rotation().as_quat().inverse();
    let half = (DVec3::from_array(p.size) / 2.0).as_vec3().max(Vec3::splat(1e-4));
    let o = q * (origin - DVec3::from_array(p.position).as_vec3()) / half;
    let d = q * dir / half;
    let (mut t0, mut t1) = (f32::NEG_INFINITY, f32::INFINITY);
    for i in 0..3 {
        if d[i].abs() < 1e-9 {
            if o[i].abs() > 1.0 {
                return None;
            }
            continue;
        }
        let (a, b) = ((-1.0 - o[i]) / d[i], (1.0 - o[i]) / d[i]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
    }
    (t1 >= t0 && t1 > 0.0).then_some(t0.max(0.0))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HandleKind {
    Move { axis: Vec3 },
    Scale { axis_local: usize, sign: f32 },
    Rotate { axis: Vec3 },
}

#[derive(Clone, Copy, Debug)]
struct Handle3 {
    kind: HandleKind,
    a: Vec3,
    b: Vec3,
    color: Color,
}

const AXES: [(Vec3, Color); 3] = [
    (Vec3::X, Color::srgb(1.0, 0.25, 0.25)),
    (Vec3::Y, Color::srgb(0.3, 1.0, 0.3)),
    (Vec3::Z, Color::srgb(0.3, 0.5, 1.0)),
];

fn handles(p: &Part, tool: Tool, cam_pos: Vec3) -> Vec<Handle3> {
    let c = DVec3::from_array(p.position).as_vec3();
    let bb = p.aabb();
    let half = ((bb.max - bb.min) / 2.0).as_vec3();
    let len = (c.distance(cam_pos) * 0.12).max(0.5);
    let mut v = Vec::new();
    match tool {
        Tool::Select => {}
        Tool::Move => {
            for (axis, color) in AXES {
                for s in [1.0, -1.0] {
                    let a = c + axis * s * (half.dot(axis) + 0.2);
                    v.push(Handle3 { kind: HandleKind::Move { axis: axis * s }, a, b: a + axis * s * len, color });
                }
            }
        }
        Tool::Scale => {
            let q = p.rotation().as_quat();
            let hs = (DVec3::from_array(p.size) / 2.0).as_vec3();
            for (i, (axis, color)) in AXES.iter().enumerate() {
                for s in [1.0, -1.0] {
                    let w = q * (*axis * s);
                    let a = c + w * hs[i];
                    v.push(Handle3 { kind: HandleKind::Scale { axis_local: i, sign: s }, a, b: a + w * len * 0.6, color: *color });
                }
            }
        }
        Tool::Rotate => {
            for (axis, color) in AXES {
                v.push(Handle3 { kind: HandleKind::Rotate { axis }, a: c, b: c + axis * (half.max_element() * 1.3 + 0.3), color });
            }
        }
    }
    v
}

fn ring_points(center: Vec3, axis: Vec3, radius: f32) -> Vec<Vec3> {
    let u = axis.any_orthonormal_vector();
    let w = axis.cross(u);
    (0..=32).map(|k| {
        let a = std::f32::consts::TAU * k as f32 / 32.0;
        center + (u * a.cos() + w * a.sin()) * radius
    }).collect()
}

fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Closest point parameter s on line c0 + s·a (|a| = 1) to the ray o + u·d (|d| = 1).
fn line_param(c0: Vec3, a: Vec3, o: Vec3, d: Vec3) -> Option<f32> {
    let w0 = c0 - o;
    let b = a.dot(d);
    let denom = 1.0 - b * b;
    (denom.abs() > 1e-5).then(|| (b * d.dot(w0) - a.dot(w0)) / denom)
}

fn snap(x: f64, step: f64) -> f64 {
    if step > 0.0 { (x / step).round() * step } else { x }
}

#[derive(Clone, Copy)]
pub struct Drag {
    kind: HandleKind,
    part: u32,
    start_s: f32,
    start_cursor: Vec2,
    start_pos: DVec3,
    start_size: DVec3,
    start_rot: DQuat,
}

#[allow(clippy::too_many_arguments)]
pub fn builder_input(
    mut editor: ResMut<Editor>,
    vs: Res<ViewState>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut cam: Query<(&Camera, &GlobalTransform, &mut PanOrbitCamera), With<MainCamera>>,
    mut contexts: EguiContexts,
    settings: Res<super::settings::Settings>,
    windows: Res<super::settings::Windows>,
    mut drag: Local<Option<Drag>>,
) {
    if vs.view != View::Builder {
        *drag = None;
        editor.dragging = false;
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let ui_pointer = ctx.is_pointer_over_egui() || ctx.egui_wants_pointer_input();
    let ui_keys = ctx.egui_wants_keyboard_input();
    let Ok(win) = window.single() else { return };
    let Ok((camera, ct, mut orbit)) = cam.single_mut() else { return };

    // ---- keyboard shortcuts (Roblox-like; rebindable in Settings) ----
    if !ui_keys && windows.rebinding.is_none() {
        use super::settings::{Action, Mods, just_pressed, tool_from_keys};
        let m = Mods::read(&keys);
        let jp = |a| just_pressed(&settings, a, &keys, m);
        if jp(Action::Undo) {
            editor.undo();
        }
        if jp(Action::Redo) {
            editor.redo();
        }
        if let Some(t) = tool_from_keys(&settings, &keys, m) {
            editor.tool = t;
        }
        if let Some(sel) = editor.selected {
            if jp(Action::DeletePart) {
                editor.design.parts.retain(|p| p.id != sel);
                editor.selected = None;
            } else if jp(Action::Duplicate) {
                duplicate(&mut editor, sel);
            } else if jp(Action::Rotate90Y) {
                rotate_part(&mut editor, sel, DVec3::Y, 90.0);
            } else if jp(Action::Rotate90X) {
                rotate_part(&mut editor, sel, DVec3::X, 90.0);
            } else if jp(Action::RestOnSupport) {
                rest_part(&mut editor, sel);
            } else if jp(Action::Mirror) {
                mirror_part(&mut editor, sel);
            }
        }
    }

    let Some(cursor) = win.cursor_position() else { return };
    let Ok(ray) = camera.viewport_to_world(ct, cursor) else { return };
    let (o, d) = (ray.origin, *ray.direction);
    let to_screen = |p: Vec3| camera.world_to_viewport(ct, p).ok();

    // ---- continue / end a drag ----
    if let Some(dr) = *drag {
        if mouse.pressed(MouseButton::Left) {
            let (snap_m, snap_deg) = (editor.snap_m, editor.snap_deg);
            if let Some(p) = editor.design.part_mut(dr.part) {
                apply_drag(p, &dr, o, d, cursor, snap_m, snap_deg);
            }
            return;
        }
        *drag = None;
        editor.dragging = false;
        orbit.enabled = true;
        return;
    }

    if !mouse.just_pressed(MouseButton::Left) || ui_pointer {
        return;
    }

    // ---- start a drag on a handle? ----
    if let Some(sel) = editor.selected.and_then(|id| editor.design.part(id)).cloned() {
        let mut best: Option<(f32, Handle3)> = None;
        for h in handles(&sel, editor.tool, ct.translation()) {
            let dist = match h.kind {
                HandleKind::Rotate { axis } => {
                    let pts: Vec<Vec2> = ring_points(h.a, axis, h.a.distance(h.b)).into_iter().filter_map(to_screen).collect();
                    pts.windows(2).map(|w| seg_dist(cursor, w[0], w[1])).fold(f32::INFINITY, f32::min)
                }
                _ => match (to_screen(h.a), to_screen(h.b)) {
                    (Some(a), Some(b)) => seg_dist(cursor, a, b),
                    _ => f32::INFINITY,
                },
            };
            if dist < 10.0 && best.as_ref().is_none_or(|b| dist < b.0) {
                best = Some((dist, h));
            }
        }
        if let Some((_, h)) = best {
            let axis = match h.kind {
                HandleKind::Move { axis } => axis,
                HandleKind::Scale { axis_local, sign } => sel.rotation().as_quat() * (AXES[axis_local].0 * sign),
                HandleKind::Rotate { axis } => axis,
            };
            let c0 = DVec3::from_array(sel.position).as_vec3();
            *drag = Some(Drag {
                kind: h.kind,
                part: sel.id,
                start_s: line_param(c0, axis, o, d).unwrap_or(0.0),
                start_cursor: cursor,
                start_pos: DVec3::from_array(sel.position),
                start_size: DVec3::from_array(sel.size),
                start_rot: sel.rotation(),
            });
            editor.dragging = true;
            orbit.enabled = false;
            return;
        }
    }

    // ---- otherwise: pick a part ----
    let hit = editor
        .design
        .parts
        .iter()
        .filter_map(|p| ray_part(o, d, p).map(|t| (t, p.id)))
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    editor.selected = hit.map(|h| h.1);
}

fn apply_drag(p: &mut Part, dr: &Drag, o: Vec3, d: Vec3, cursor: Vec2, snap_m: f64, snap_deg: f64) {
    let c0 = dr.start_pos.as_vec3();
    match dr.kind {
        HandleKind::Move { axis } => {
            if let Some(s) = line_param(c0, axis, o, d) {
                let delta = snap((s - dr.start_s) as f64, snap_m);
                p.position = (dr.start_pos + axis.as_dvec3() * delta).to_array();
            }
        }
        HandleKind::Scale { axis_local, sign } => {
            let axis = dr.start_rot.as_quat() * (AXES[axis_local].0 * sign);
            if let Some(s) = line_param(c0, axis, o, d) {
                let delta = snap((s - dr.start_s) as f64, snap_m);
                let mut size = dr.start_size;
                let new = (size[axis_local] + delta).max(0.05);
                let grow = new - size[axis_local];
                size[axis_local] = new;
                p.size = size.to_array();
                // Keep the opposite face fixed: move the centre by half the growth.
                p.position = (dr.start_pos + axis.as_dvec3() * (grow / 2.0)).to_array();
            }
        }
        HandleKind::Rotate { axis } => {
            let deg = snap(((cursor.x - dr.start_cursor.x) * 0.5) as f64, snap_deg);
            let q = DQuat::from_axis_angle(axis.as_dvec3(), deg.to_radians()) * dr.start_rot;
            set_rotation(p, q);
        }
    }
}

fn set_rotation(p: &mut Part, q: DQuat) {
    let (y, x, z) = q.to_euler(EulerRot::YXZ);
    let r = |v: f64| {
        let d = (v.to_degrees() * 1e6).round() / 1e6;
        if d == -0.0 { 0.0 } else { d }
    };
    p.rotation_deg = [r(x), r(y), r(z)];
}

pub fn rotate_part(editor: &mut Editor, id: u32, axis: DVec3, deg: f64) {
    if let Some(p) = editor.design.part_mut(id) {
        let q = DQuat::from_axis_angle(axis, deg.to_radians()) * p.rotation();
        set_rotation(p, q);
    }
}

pub fn duplicate(editor: &mut Editor, id: u32) {
    if let Some(mut p) = editor.design.part(id).cloned() {
        p.id = editor.design.next_part_id();
        p.name = format!("{} copy", p.name);
        p.position[0] += p.size[0].max(editor.snap_m);
        editor.selected = Some(p.id);
        editor.design.parts.push(p);
    }
}

/// Drop a part straight down onto the part below it (or the ground).
pub fn rest_part(editor: &mut Editor, id: u32) {
    if let Some(y) = ad_astra::sim::catalog::rest_y(&editor.design, id)
        && let Some(p) = editor.design.part_mut(id)
    {
        p.position[1] = y;
    }
}

/// Add a mirror image of a part on the other side of the X = 0 centre line
/// (for pairs: legs, panels, side tanks). Reflecting across X maps the rotation
/// quaternion (w, x, y, z) to (w, x, −y, −z).
pub fn mirror_part(editor: &mut Editor, id: u32) {
    if let Some(mut p) = editor.design.part(id).cloned() {
        let q = p.rotation();
        p.id = editor.design.next_part_id();
        p.name = format!("{} (mirror)", p.name);
        p.position[0] = -p.position[0];
        set_rotation(&mut p, DQuat::from_xyzw(q.x, -q.y, -q.z, q.w));
        editor.selected = Some(p.id);
        editor.design.parts.push(p);
    }
}

/// Selection box, handles and the ground grid.
pub fn draw_handles(editor: Res<Editor>, vs: Res<ViewState>, cam: Query<&GlobalTransform, With<MainCamera>>, mut gizmos: Gizmos) {
    if vs.view != View::Builder {
        return;
    }
    // Grid every `snap` metres (at least 1 m), 40 m around the origin.
    let step = editor.snap_m.max(1.0) as f32;
    let n = (40.0 / step) as i32;
    for i in -n..=n {
        let x = i as f32 * step;
        let col = if i == 0 { Color::srgba(1.0, 1.0, 1.0, 0.35) } else { Color::srgba(1.0, 1.0, 1.0, 0.08) };
        gizmos.line(Vec3::new(x, 0.01, -40.0), Vec3::new(x, 0.01, 40.0), col);
        gizmos.line(Vec3::new(-40.0, 0.01, x), Vec3::new(40.0, 0.01, x), col);
    }
    let Some(p) = editor.selected.and_then(|id| editor.design.part(id)) else { return };
    gizmos.cube(part_transform(p), Color::srgb(1.0, 0.9, 0.2));
    let cam_pos = cam.single().map(|c| c.translation()).unwrap_or(Vec3::ZERO);
    for h in handles(p, editor.tool, cam_pos) {
        match h.kind {
            HandleKind::Rotate { axis } => {
                gizmos.linestrip(ring_points(h.a, axis, h.a.distance(h.b)), h.color);
            }
            HandleKind::Move { .. } => {
                gizmos.arrow(h.a, h.b, h.color);
            }
            HandleKind::Scale { .. } => {
                gizmos.line(h.a, h.b, h.color);
                gizmos.sphere(Isometry3d::from_translation(h.b), 0.08 * h.a.distance(h.b), h.color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ad_astra::sim::structure::Shape;

    #[test]
    fn ray_hits_box() {
        let mut p = Part::new(1, Shape::Block);
        p.position = [0.0, 0.0, 0.0];
        p.size = [2.0, 2.0, 2.0];
        let t = ray_part(Vec3::new(0.0, 0.0, 10.0), Vec3::NEG_Z, &p).unwrap();
        assert!((t - 9.0).abs() < 1e-4);
        assert!(ray_part(Vec3::new(5.0, 0.0, 10.0), Vec3::NEG_Z, &p).is_none());
    }

    #[test]
    fn line_param_finds_closest_point() {
        // Line along X through origin; ray from (3, 5, 0) straight down.
        let s = line_param(Vec3::ZERO, Vec3::X, Vec3::new(3.0, 5.0, 0.0), Vec3::NEG_Y).unwrap();
        assert!((s - 3.0).abs() < 1e-5);
    }

    #[test]
    fn rotation_round_trip() {
        let mut p = Part::new(1, Shape::Block);
        set_rotation(&mut p, DQuat::from_euler(EulerRot::YXZ, 0.3, 0.2, 0.1));
        let q = p.rotation();
        assert!(q.angle_between(DQuat::from_euler(EulerRot::YXZ, 0.3, 0.2, 0.1)) < 1e-6);
    }
}
