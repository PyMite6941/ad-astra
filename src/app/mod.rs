//! The Bevy app. It owns NO physics: each frame it
//!   1. advances `SimWorld` (the ad_astra::sim::world::World) by real time × warp,
//!   2. moves meshes to where the simulation says things are,
//!   3. draws the egui panels that read/edit simulation data.
//!
//! Modules:
//!   retro   — N64-style meshes and textures
//!   space   — Sun, planets, moons, orbits, craft markers (Solar + Local views)
//!   parts   — renders a part-built design; builder picking & move/scale/rotate handles
//!   ui      — all egui windows
//!   shot    — `--screenshot` command-line mode for automated visual checks
//!   settings — key bindings + camera tuning (settings.json) and keyboard navigation
//!   diagram — 2D structure diagram (load paths, forces, factor of safety)
//!   transfer — materials editor; export/import bundles between devices

pub mod diagram;
pub mod icon;
pub mod parts;
pub mod retro;
pub mod settings;
pub mod shot;
pub mod space;
pub mod transfer;
pub mod ui;

use ad_astra::sim::bodies::BodyId;
use ad_astra::sim::design::Design;
use ad_astra::sim::presets;
use ad_astra::sim::world::World;
use bevy::prelude::*;
use bevy::render::view::Msaa;
use bevy::window::{PresentMode, WindowPlugin};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use bevy_panorbit_camera::{PanOrbitCamera, PanOrbitCameraPlugin};

/// The single simulation world.
#[derive(Resource, Deref, DerefMut)]
pub struct SimWorld(pub World);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    /// Whole solar system, distances & sizes compressed for display.
    Solar,
    /// Around one body at true scale (1 render unit = 1 km).
    Local(BodyId),
    /// The part builder.
    Builder,
    /// A deployed base, at true scale in metres.
    Base(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolarScale {
    /// √distance and √radius compression so everything fits on screen.
    Compressed,
    /// Linear distances (1 unit = 1 million km); bodies are dots.
    True,
}

/// Everything about what the user is looking at (not physics).
#[derive(Resource)]
pub struct ViewState {
    pub view: View,
    pub solar_scale: SolarScale,
    /// Object to follow in the Local view (camera centres on it).
    pub follow: Option<u32>,
    pub selected_object: Option<u32>,
    pub show_orbits: bool,
    pub show_labels: bool,
    pub show_help: bool,
    /// Set when the view changes so the camera can jump to a sensible place.
    pub reframe: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        ViewState {
            view: View::Solar,
            solar_scale: SolarScale::Compressed,
            follow: None,
            selected_object: None,
            show_orbits: true,
            show_labels: true,
            show_help: false,
            reframe: true,
        }
    }
}

impl ViewState {
    pub fn set_view(&mut self, v: View) {
        if self.view != v {
            self.view = v;
            self.reframe = true;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Move,
    Scale,
    Rotate,
}

/// Builder (editor) state.
#[derive(Resource)]
pub struct Editor {
    pub design: Design,
    /// Last state pushed to the undo stack.
    pub committed: Design,
    pub undo: Vec<Design>,
    pub redo: Vec<Design>,
    pub selected: Option<u32>,
    pub tool: Tool,
    /// Grid snap for moving/scaling, m. 0 = off.
    pub snap_m: f64,
    /// Rotation snap, degrees.
    pub snap_deg: f64,
    /// A handle drag is in progress (UI shouldn't push undo mid-drag).
    pub dragging: bool,
    pub status: String,
}

impl Editor {
    pub fn new(design: Design) -> Editor {
        Editor {
            committed: design.clone(),
            design,
            undo: Vec::new(),
            redo: Vec::new(),
            selected: None,
            tool: Tool::Move,
            snap_m: 0.5,
            snap_deg: 15.0,
            dragging: false,
            status: String::new(),
        }
    }
    pub fn load(&mut self, design: Design) {
        self.undo.push(self.design.clone());
        self.design = design;
        self.committed = self.design.clone();
        self.selected = None;
    }
    /// Push the previous committed state if the design changed (called once per frame).
    pub fn commit_if_changed(&mut self) {
        if !self.dragging && self.design != self.committed {
            self.undo.push(std::mem::replace(&mut self.committed, self.design.clone()));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }
    pub fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.design, prev));
            self.committed = self.design.clone();
        }
    }
    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.design, next));
            self.committed = self.design.clone();
        }
    }
}

#[derive(Component)]
pub struct MainCamera;

#[derive(Component)]
pub struct SunLight;

pub fn run() {
    // User materials must exist before anything looks a material up.
    transfer::load_user_materials();
    let shot = shot::ShotConfig::from_args();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Ad Astra — solar system, spacecraft & base workbench".into(),
            // Linux: the app id / WM_CLASS. Must match packaging/linux/register.sh, so a
            // pinned dock icon and the running window are treated as the same app.
            name: Some("ad-astra".into()),
            resolution: (1600, 900).into(),
            present_mode: PresentMode::AutoVsync,
            // Web: draw into the page's <canvas id="bevy"> and follow its size, and
            // keep keys like F6, Tab and Backspace for the app instead of the browser.
            canvas: Some("#bevy".into()),
            fit_canvas_to_parent: true,
            prevent_default_event_handling: true,
            ..default()
        }),
        ..default()
    }))
    .add_plugins(EguiPlugin::default())
    .add_plugins(PanOrbitCameraPlugin)
    .insert_resource(ClearColor(Color::srgb(0.0, 0.0, 0.02)))
    .insert_resource(SimWorld(World::demo()))
    .insert_resource(ViewState::default())
    .insert_resource(Editor::new(presets::moon_base()))
    .insert_resource(settings::Settings::load())
    .init_resource::<settings::Windows>()
    .init_resource::<diagram::DiagramState>()
    .init_resource::<transfer::TransferState>()
    .add_systems(Update, transfer::file_drop)
    .add_systems(Startup, (retro::setup_retro_assets, setup_camera).chain())
    .add_systems(Startup, (space::setup_space, parts::setup_parts).after(retro::setup_retro_assets))
    .add_systems(Update, step_simulation)
    .add_systems(Update, icon::set_window_icon)
    .add_systems(
        Update,
        (
            // update_bodies first: it sets this frame's view origin (the body or the
            // followed craft). Anything reading DisplayCache before it would place
            // objects at the previous frame's origin — hundreds of km off at 1000× warp.
            (space::update_bodies, (space::sync_objects, space::update_lights, space::draw_orbits)).chain(),
            parts::sync_part_scene,
            settings::capture_rebind,
            settings::camera_controls,
            parts::builder_input,
            parts::draw_handles,
            frame_camera,
        )
            .after(step_simulation),
    )
    .add_systems(EguiPrimaryContextPass, (ui::setup_fonts, ui::ui_root, ui::nav_window, ui::settings_window, diagram::diagram_window, transfer::materials_window, transfer::transfer_window, space::draw_labels).chain());
    if shot.is_none() && !cfg!(target_arch = "wasm32") {
        app.add_systems(Update, icon::fit_small_screen);
    }
    if let Some(cfg) = shot {
        app.insert_resource(cfg).add_systems(Update, shot::screenshot_driver);
    }
    app.run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { near: 0.001, far: 1.0e9, fov: 50f32.to_radians(), ..default() }),
        // No anti-aliasing: hard pixel edges are part of the retro look.
        Msaa::Off,
        Transform::from_xyz(0.0, 200.0, 300.0).looking_at(Vec3::ZERO, Vec3::Y),
        PanOrbitCamera { zoom_lower_limit: 0.0001, ..default() },
    ));
}

/// Advance the physics. Budget: at most ~12 ms of compute per frame.
fn step_simulation(time: Res<Time>, mut world: ResMut<SimWorld>) {
    world.advance(time.delta_secs_f64(), 0.012);
}

/// When the view changes, point the camera somewhere useful.
fn frame_camera(mut vs: ResMut<ViewState>, mut cam: Query<&mut PanOrbitCamera, With<MainCamera>>, editor: Res<Editor>, world: Res<SimWorld>) {
    if !vs.reframe {
        return;
    }
    let Ok(mut c) = cam.single_mut() else { return };
    vs.reframe = false;
    let (focus, radius) = match vs.view {
        View::Solar => (Vec3::ZERO, if vs.solar_scale == SolarScale::True { 3000.0 } else { 260.0 }),
        // Following a craft: the origin is the craft itself, so frame it from 400 km away
        // (close enough to see it and its trail, far enough to see the planet curve).
        View::Local(_) if vs.follow.is_some() => (Vec3::ZERO, 400.0),
        View::Local(b) => (Vec3::ZERO, (ad_astra::sim::bodies::body(b).radius_m / 1000.0 * 4.0) as f32),
        View::Builder => {
            let mp = editor.design.mass_properties();
            let size = (mp.bounds_max - mp.bounds_min).max_element().max(4.0);
            let c = (mp.bounds_max + mp.bounds_min) / 2.0;
            (if c.is_finite() { c.as_vec3() } else { Vec3::ZERO }, (size * 1.6) as f32)
        }
        View::Base(id) => {
            let d = match world.get(id) {
                Some(ad_astra::sim::world::Object::Base(b)) => Some(b.design.mass_properties()),
                _ => None,
            };
            d.map(|mp| {
                let size = (mp.bounds_max - mp.bounds_min).max_element().max(4.0);
                (((mp.bounds_max + mp.bounds_min) / 2.0).as_vec3(), (size * 1.2) as f32)
            })
            .unwrap_or((Vec3::ZERO, 60.0))
        }
    };
    c.target_focus = focus;
    c.target_radius = radius;
    c.target_pitch = 0.45;
    c.target_yaw = 0.6;
    // Following a craft: put the camera behind the craft (opposite its motion) and
    // somewhat above it (away from the planet centre), so the planet is in view.
    // The orbit camera sits at focus + radius·(sin yaw·cos pitch, sin pitch, cos yaw·cos pitch),
    // so we pick that direction d and solve for yaw and pitch.
    // (bevy_panorbit_camera's `axis` field can't express an arbitrary "up": it still
    // offsets along world Z, which put the camera inside the planet.)
    if let (View::Local(_), Some(ad_astra::sim::world::Object::Craft(cr))) = (vs.view, vs.follow.and_then(|id| world.get(id))) {
        let up = space::to_bevy(cr.state.r).normalize_or(Vec3::Y);
        let vel = space::to_bevy(cr.state.v);
        let back = (-(vel - up * vel.dot(up))).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
        let d = (back + up * 0.5).normalize();
        c.target_yaw = d.x.atan2(d.z);
        c.target_pitch = d.y.clamp(-0.999, 0.999).asin();
    }
    c.force_update = true;
}

/// The folder that holds bundled `assets/`.
///
/// Found once, in this order:
///   1. the current directory, if it has `assets/` (true under `cargo run`);
///   2. the executable's folder or one of its parents, if one has `assets/`
///      (a copied/installed build that ships `assets/` next to it), or the
///      `Resources` folder of a macOS .app;
///   3. the source folder this binary was compiled from (CARGO_MANIFEST_DIR),
///      so a double-clicked exe in C:/cargo-target/... still finds everything.
/// Falls back to the current directory (textures then fail with a logged warning).
pub fn project_dir() -> &'static std::path::Path {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        // Look for our own files, not just any "assets" folder: launchers start apps in
        // the home folder or "/", which may hold an unrelated one.
        let has_assets = |p: &std::path::Path| p.join("assets/textures/2k_earth_daymap.jpg").is_file();
        let cwd = std::env::current_dir().unwrap_or_default();
        if has_assets(&cwd) {
            return cwd;
        }
        if let Ok(exe) = std::env::current_exe() {
            // macOS bundle: Ad Astra.app/Contents/MacOS/ad-astra + Contents/Resources/assets
            if let Some(res) = exe.ancestors().nth(2).map(|p| p.join("Resources")) {
                if has_assets(&res) {
                    return res;
                }
            }
            if let Some(found) = exe.ancestors().skip(1).take(4).find(|p| has_assets(p)) {
                return found.to_path_buf();
            }
        }
        let src = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        if has_assets(&src) {
            return src;
        }
        cwd
    })
}

/// Writable user data stays outside the install directory for packaged apps.
pub fn data_dir() -> &'static std::path::Path {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        // Browser: these are localStorage keys (see ad_astra::files).
        if cfg!(target_arch = "wasm32") {
            return std::path::PathBuf::from("/ad-astra");
        }
        // Explicit override: a portable copy on a USB stick, or two "devices" on one machine.
        if let Some(dir) = std::env::var_os("AD_ASTRA_DATA_DIR").filter(|d| !d.is_empty()) {
            return std::path::PathBuf::from(dir);
        }
        let project = project_dir();
        if project.join("Cargo.toml").is_file() {
            return project.to_path_buf();
        }

        #[cfg(target_os = "windows")]
        let base = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(std::path::PathBuf::from);
        #[cfg(target_os = "macos")]
        let base = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .map(|home| home.join("Library").join("Application Support"));
        #[cfg(all(unix, not(target_os = "macos")))]
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".local").join("share")));
        #[cfg(not(any(windows, unix)))]
        let base: Option<std::path::PathBuf> = None;

        base.map(|path| path.join("Ad Astra"))
            .unwrap_or_else(|| project.to_path_buf())
    })
}
