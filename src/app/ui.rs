//! All egui windows. UI code only READS simulation results or EDITS inputs
//! (designs, autopilot programs, view settings) — it never computes physics.

use super::parts::{duplicate, mirror_part, rest_part, rotate_part};
use super::{Editor, SimWorld, SolarScale, Tool, View, ViewState};
use ad_astra::sim::base::{BaseReport, BaseSim, PPCO2_WARN_PA, PPO2_MIN_PA};
use ad_astra::sim::bodies::{BodyId, body};
use ad_astra::sim::catalog::{Attach, CATEGORIES, catalog, place};
use ad_astra::sim::craft::{AscentPhase, BurnDir, CraftSim, FlightStatus, Placement, Program};
use ad_astra::sim::design::{Design, DesignKind, list_designs};
use ad_astra::sim::farm::{self, CROPS};
use ad_astra::sim::materials::{all_materials, material};
use ad_astra::sim::presets;
use ad_astra::sim::resources::{Limit, Resource};
use ad_astra::sim::structure::{Fill, PanelMount, Part, PartFunction, Shape};
use ad_astra::sim::time::fmt_date;
use ad_astra::sim::units::{Confidence, fmt_duration, fmt_si};
use ad_astra::sim::world::Object;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

pub const DESIGN_DIR: &str = "designs";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BaseTab {
    Overview,
    Structure,
    Oxygen,
    Power,
    Farm,
    Plan,
    Log,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DeployMode {
    Surface,
    Orbit,
}

/// UI-only inputs remembered between frames.
pub struct UiMemory {
    base_tab: BaseTab,
    manual: (f64, f64, f64),
    burn_dir: BurnDir,
    burn_dv: f64,
    ascent_km: f64,
    station_km: f64,
    crop: String,
    crop_target: f64,
    deploy_body: BodyId,
    deploy_mode: DeployMode,
    lat: f64,
    lon: f64,
    peri_km: f64,
    apo_km: f64,
    inc_deg: f64,
    load_msg: String,
    attach: Attach,
    add_category: usize,
    /// Planner tab: share of the crew's food to grow, %.
    plan_food_pct: f64,
    /// Planner tab: grow area allowed, m² (None = what the design has).
    plan_area: Option<f64>,
    plan_min_water: bool,
}

impl Default for UiMemory {
    fn default() -> Self {
        UiMemory {
            base_tab: BaseTab::Overview,
            manual: (1.0, 90.0, 90.0),
            burn_dir: BurnDir::Prograde,
            burn_dv: 100.0,
            ascent_km: 200.0,
            station_km: 800.0,
            crop: "lettuce".into(),
            crop_target: 1.0,
            deploy_body: BodyId::Earth,
            deploy_mode: DeployMode::Orbit,
            lat: 0.0,
            lon: 0.0,
            peri_km: 400.0,
            apo_km: 400.0,
            inc_deg: 51.6,
            load_msg: String::new(),
            attach: Attach::Top,
            add_category: 1,
            plan_food_pct: 0.0,
            plan_area: None,
            plan_min_water: false,
        }
    }
}

/// Add system fonts as fallbacks so symbols like ₂, Δ, σ, μ, ° render. Missing
/// files are skipped (in a browser none exist and egui's built-in font is used).
pub fn setup_fonts(mut contexts: EguiContexts, mut done: Local<bool>) -> Result {
    if *done {
        return Ok(());
    }
    *done = true;
    let ctx = contexts.ctx_mut()?;
    let mut fonts = egui::FontDefinitions::default();
    for (name, path) in [
        ("segoe", "C:/Windows/Fonts/segoeui.ttf"),
        ("segoe_sym", "C:/Windows/Fonts/seguisym.ttf"),
        ("helvetica", "/System/Library/Fonts/Helvetica.ttc"),
        ("arial_unicode", "/Library/Fonts/Arial Unicode.ttf"),
        ("dejavu", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        ("dejavu_fedora", "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf"),
        ("dejavu_arch", "/usr/share/fonts/TTF/DejaVuSans.ttf"),
        ("noto", "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(fam).or_default().push(name.into());
            }
        }
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| s.visuals.window_corner_radius = egui::CornerRadius::ZERO);
    Ok(())
}

fn conf_badge(ui: &mut egui::Ui, c: Confidence) {
    let col = match c {
        Confidence::Standard => egui::Color32::from_rgb(120, 200, 120),
        Confidence::Handbook => egui::Color32::from_rgb(160, 190, 230),
        Confidence::Approximate => egui::Color32::from_rgb(230, 190, 90),
        Confidence::Assumption => egui::Color32::from_rgb(240, 120, 90),
    };
    ui.label(egui::RichText::new(format!("[{}]", c.label())).color(col).small());
}

fn kn(n: f64) -> String {
    fmt_si(n, "N")
}

fn warn(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(format!("⚠ {text}")).color(egui::Color32::from_rgb(255, 170, 60)));
}

/// Tiny line chart.
fn sparkline(ui: &mut egui::Ui, label: &str, values: &[f64], unit: &str, color: egui::Color32) {
    ui.label(label);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(380.0), 60.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, egui::Color32::from_gray(20));
    if values.len() < 2 {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, "collecting data…", egui::FontId::monospace(10.0), egui::Color32::GRAY);
        return;
    }
    let (mn, mx) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
    let span = if (mx - mn).abs() < 1e-12 { 1.0 } else { mx - mn };
    let pts: Vec<egui::Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            egui::pos2(
                rect.left() + rect.width() * i as f32 / (values.len() - 1) as f32,
                rect.bottom() - 4.0 - (rect.height() - 8.0) * ((v - mn) / span) as f32,
            )
        })
        .collect();
    p.add(egui::Shape::line(pts, egui::Stroke::new(1.5, color)));
    p.text(rect.left_top() + egui::vec2(3.0, 2.0), egui::Align2::LEFT_TOP, format!("{mx:.3} {unit}"), egui::FontId::monospace(10.0), egui::Color32::GRAY);
    p.text(rect.left_bottom() + egui::vec2(3.0, -2.0), egui::Align2::LEFT_BOTTOM, format!("{mn:.3} {unit}"), egui::FontId::monospace(10.0), egui::Color32::GRAY);
}

fn store_bar(ui: &mut egui::Ui, r: Resource, amount: f64, min: f64, max: f64) {
    ui.label(r.name());
    let frac = if max > 0.0 { (amount / max) as f32 } else { 0.0 };
    let bar = egui::ProgressBar::new(frac).desired_width(170.0).text(format!("{amount:.1} / {max:.0} kg"));
    ui.add(bar).on_hover_text(format!("min reserve {min:.1} kg · max {max:.1} kg"));
    if amount <= min + 1e-6 {
        ui.label(egui::RichText::new("at reserve").color(egui::Color32::from_rgb(255, 120, 80)));
    } else {
        ui.label("");
    }
    ui.end_row();
}

#[allow(clippy::too_many_arguments)]
pub fn ui_root(
    mut contexts: EguiContexts,
    mut world: ResMut<SimWorld>,
    mut vs: ResMut<ViewState>,
    mut editor: ResMut<Editor>,
    settings: Res<Settings>,
    mut mem: Local<UiMemory>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    top_bar(&ctx, &mut world, &mut vs, &mut editor);
    if vs.view != View::Builder {
        objects_window(&ctx, &mut world, &mut vs);
        inspector(&ctx, &mut world, &mut vs, &mut mem);
    } else {
        builder_windows(&ctx, &mut world, &mut vs, &mut editor, &mut mem, &settings);
    }
    if vs.show_help {
        help_window(&ctx, &mut vs, &settings);
    }
    editor.commit_if_changed();
    Ok(())
}

fn top_bar(ctx: &egui::Context, world: &mut SimWorld, vs: &mut ViewState, editor: &mut Editor) {
    egui::Window::new("AD ASTRA")
        .anchor(egui::Align2::CENTER_TOP, [0.0, 4.0])
        .resizable(false)
        .collapsible(false)
        .title_bar(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("AD ASTRA").strong().color(egui::Color32::from_rgb(255, 200, 80)));
                ui.separator();
                if ui.selectable_label(vs.view == View::Solar, "☉ Solar system").clicked() {
                    vs.follow = None;
                    vs.set_view(View::Solar);
                }
                let local_body = if let View::Local(b) = vs.view { Some(b) } else { None };
                egui::ComboBox::from_id_salt("local")
                    .selected_text(local_body.map_or("◎ Near a body…".to_string(), |b| format!("◎ {}", b.name())))
                    .show_ui(ui, |ui| {
                        for id in BodyId::ALL {
                            if ui.selectable_label(local_body == Some(id), id.name()).clicked() {
                                vs.follow = None;
                                vs.set_view(View::Local(id));
                            }
                        }
                    });
                if ui.selectable_label(vs.view == View::Builder, "🔧 Builder").clicked() {
                    vs.set_view(View::Builder);
                }
                if let View::Base(_) = vs.view {
                    let _ = ui.selectable_label(true, "⌂ Base view");
                    if let View::Base(id) = vs.view {
                        if let Some(Object::Base(b)) = world.get(id) {
                            let el = b.last.sun_elevation_deg;
                            let txt = if el > 0.0 { format!("☀ sun {el:.1}° up") } else { format!("☾ local night: sun {el:.1}° (lit by fill light)") };
                            ui.label(txt);
                        }
                    }
                }
                ui.separator();
                if vs.view == View::Solar {
                    ui.selectable_value(&mut vs.solar_scale, SolarScale::Compressed, "compressed").on_hover_text("√distance, √radius — fits on screen");
                    if ui.selectable_value(&mut vs.solar_scale, SolarScale::True, "true scale").on_hover_text("linear: 1 unit = 1 million km").clicked() {
                        vs.reframe = true;
                    }
                    ui.separator();
                }
                ui.checkbox(&mut vs.show_orbits, "orbits");
                ui.checkbox(&mut vs.show_labels, "labels");
                if ui.button("? Help").clicked() {
                    vs.show_help = !vs.show_help;
                }
            });
            ui.horizontal(|ui| {
                ui.monospace(format!("{} (TT≈UTC)", fmt_date(world.t)));
                let label = if world.paused { "▶ Run" } else { "⏸ Pause" };
                if ui.button(label).clicked() {
                    world.paused = !world.paused;
                }
                for (w, name) in [(1.0, "1×"), (10.0, "10×"), (100.0, "100×"), (1e3, "1k×"), (1e4, "10k×"), (1e5, "100k×"), (1e6, "1M×")] {
                    if ui.selectable_label(world.warp == w, name).clicked() {
                        world.warp = w;
                    }
                }
                if world.warp_limited {
                    ui.label(egui::RichText::new("CPU-limited: sim running slower than requested").color(egui::Color32::YELLOW))
                        .on_hover_text("Physics never skips steps; at very high warp it just can't keep up in real time.");
                }
                if vs.view == View::Builder {
                    ui.separator();
                    ui.label(format!("Editing: {} ({})", editor.design.name, editor.design.kind.name()));
                }
            });
        });
}

fn objects_window(ctx: &egui::Context, world: &mut SimWorld, vs: &mut ViewState) {
    egui::Window::new("Objects").default_pos([8.0, 90.0]).default_width(260.0).show(ctx, |ui| {
        let mut remove = None;
        for o in &world.objects {
            ui.horizontal(|ui| {
                let c = super::space::kind_color(o.kind()).to_srgba();
                let col = egui::Color32::from_rgb((c.red * 255.0) as u8, (c.green * 255.0) as u8, (c.blue * 255.0) as u8);
                let status = match o {
                    Object::Craft(c) => match c.status {
                        FlightStatus::Landed => "landed",
                        FlightStatus::Flying => "flying",
                        FlightStatus::Crashed => "CRASHED",
                    },
                    Object::Base(_) => "base",
                };
                if ui
                    .selectable_label(vs.selected_object == Some(o.id()), egui::RichText::new(format!("◆ {}", o.name())).color(col))
                    .on_hover_text(format!("{} · {} · {}", o.kind().name(), o.body().name(), status))
                    .clicked()
                {
                    vs.selected_object = Some(o.id());
                }
                match o {
                    Object::Craft(_) => {
                        if ui.small_button("follow").clicked() {
                            vs.selected_object = Some(o.id());
                            vs.follow = Some(o.id());
                            vs.set_view(View::Local(o.body()));
                            vs.reframe = true;
                        }
                    }
                    Object::Base(_) => {
                        if ui.small_button("visit").clicked() {
                            vs.selected_object = Some(o.id());
                            vs.set_view(View::Base(o.id()));
                        }
                    }
                }
                if ui.small_button("✖").on_hover_text("remove").clicked() {
                    remove = Some(o.id());
                }
            });
        }
        if let Some(id) = remove {
            world.remove(id);
            if vs.selected_object == Some(id) {
                vs.selected_object = None;
            }
            if vs.follow == Some(id) {
                vs.follow = None;
            }
            if vs.view == View::Base(id) {
                vs.set_view(View::Solar);
            }
        }
        if world.objects.is_empty() {
            ui.label("Nothing deployed. Build something in the Builder and press Deploy.");
        }
        ui.separator();
        if ui.button("Reset to demo scenario").clicked() {
            **world = ad_astra::sim::world::World::demo();
            vs.selected_object = None;
            vs.follow = None;
        }
    });
}

fn inspector(ctx: &egui::Context, world: &mut SimWorld, vs: &mut ViewState, mem: &mut UiMemory) {
    let Some(id) = vs.selected_object else { return };
    let t = world.t;
    let Some(obj) = world.get_mut(id) else { return };
    let title = format!("Inspector — {}", obj.name());
    let mut open = true;
    egui::Window::new(title)
        .id(egui::Id::new("inspector"))
        .open(&mut open)
        .default_pos([1180.0, 90.0])
        .default_width(400.0)
        .default_height(720.0)
        .vscroll(true)
        .show(ctx, |ui| match obj {
            Object::Craft(c) => craft_panel(ui, c, mem, t),
            Object::Base(b) => base_panel(ui, b, mem, t, vs),
        });
    if !open {
        vs.selected_object = None;
    }
}

fn craft_panel(ui: &mut egui::Ui, c: &mut CraftSim, mem: &mut UiMemory, t: f64) {
    let tm = c.telemetry.clone();
    let b = body(c.body);
    ui.label(format!("{} around {} · {:?} · stage {}", c.design.kind.name(), b.name, c.status, c.active_stage));
    egui::Grid::new("craft_state").num_columns(2).striped(true).show(ui, |ui| {
        let rows = [
            ("Altitude", format!("{:.3} km", tm.altitude_m / 1000.0)),
            ("Speed (inertial)", format!("{:.1} m/s", tm.speed_m_s)),
            ("Airspeed", format!("{:.1} m/s", tm.airspeed_m_s)),
            ("Vertical speed", format!("{:.1} m/s", tm.vertical_speed_m_s)),
            ("Mass", format!("{:.0} kg", tm.mass_kg)),
            ("Non-gravity accel.", format!("{:.2} g", tm.acceleration_g)),
            ("Air density", format!("{:.3e} kg/m³", tm.air_density)),
            ("Dynamic pressure q", format!("{:.2} kPa", tm.dynamic_pressure_pa / 1000.0)),
            ("Angle of attack", format!("{:.1}°", tm.angle_of_attack_deg)),
        ];
        for (k, v) in rows {
            ui.label(k);
            ui.monospace(v);
            ui.end_row();
        }
    });
    ui.collapsing("Forces (this instant)", |ui| {
        egui::Grid::new("forces").num_columns(3).striped(true).show(ui, |ui| {
            let f = tm.forces;
            let row = |ui: &mut egui::Ui, name: &str, v: bevy::math::DVec3, toggle: Option<&mut bool>, tip: &str| {
                match toggle {
                    Some(on) => ui.checkbox(on, name).on_hover_text(tip),
                    None => ui.label(name).on_hover_text(tip),
                };
                ui.monospace(kn(v.length()));
                ui.end_row();
            };
            row(ui, "Gravity", f.gravity, Some(&mut c.forces.gravity), "F = −m·μ·r/|r|³");
            row(ui, "Third-body", f.third_body, Some(&mut c.forces.third_body), "Sun (and Moon/Earth) tidal pull");
            row(ui, "Thrust", f.thrust, Some(&mut c.forces.thrust), "F = ṁ·Isp(p)·g₀ along the nose");
            row(ui, "Drag", f.drag, Some(&mut c.forces.drag), "F = −½ρ·Cd·A·|v|v");
            row(ui, "Aero normal", f.aero_normal, Some(&mut c.forces.aero_normal), "q·A·C_Nα·|sin α cos α|, ⟂ to nose");
            row(ui, "Ground normal", f.ground_normal, None, "Contact force from the surface while landed");
            row(ui, "Net", f.total(), None, "Sum of all forces");
        });
    });
    ui.collapsing("Orbit", |ui| {
        let el = tm.elements;
        egui::Grid::new("orbit").num_columns(2).striped(true).show(ui, |ui| {
            let mut row = |k: &str, v: String| {
                ui.label(k);
                ui.monospace(v);
                ui.end_row();
            };
            row("Periapsis alt.", format!("{:.1} km", (el.periapsis_r - b.radius_m) / 1000.0));
            row("Apoapsis alt.", el.apoapsis_r.map_or("— (escape)".into(), |a| format!("{:.1} km", (a - b.radius_m) / 1000.0)));
            row("Eccentricity", format!("{:.5}", el.e));
            row("Inclination", format!("{:.2}°", el.inclination.to_degrees()));
            row("Period", el.period.map_or("—".into(), fmt_duration));
            row("Specific energy", format!("{:.3} MJ/kg", el.energy / 1e6));
        });
    });
    ui.collapsing("Engines & Δv", |ui| {
        ui.monospace(format!("Throttle {:.0} %  ·  ṁ {:.2} kg/s  ·  Isp {:.0} s", tm.throttle * 100.0, tm.mass_flow_kg_s, tm.isp_s));
        ui.monospace(format!("Δv left (ideal, vacuum): {:.0} m/s", tm.delta_v_left_m_s));
    });
    ui.collapsing("Storage", |ui| {
        egui::Grid::new("stores").num_columns(3).show(ui, |ui| {
            for (r, a, mn, mx) in c.resource_totals() {
                store_bar(ui, r, a, mn, mx);
            }
        });
        for (r, d) in c.crew_days_left() {
            ui.label(format!("Crew {}: {:.1} days left", r.name(), d));
        }
    });
    ui.collapsing("Sunlight, UV & power", |ui| {
        ui.monospace(format!("Sun {:.0} W/m²{}", tm.sun_irradiance, if tm.in_shadow { " (in shadow)" } else { "" }));
        ui.monospace(format!("UV (<400 nm) {:.1} W/m² · dose {:.2} MJ/m²", tm.uv_irradiance, c.uv_dose_j_m2 / 1e6));
        for p in &c.uv_parts {
            if let Some(lim) = p.limit_mj_m2 {
                let f = (c.uv_dose_j_m2 / 1e6 / lim) as f32;
                ui.add(egui::ProgressBar::new(f).desired_width(200.0).text(format!("{} ({}) {:.1}% of UV limit", p.name, p.material, f * 100.0)));
            }
        }
        ui.monospace(format!("Power {:.0} W generated · {:.0} W load · battery {:.0} %", tm.power_generated_w, tm.power_load_w, c.battery.soc() * 100.0));
    });
    ui.separator();
    ui.label(egui::RichText::new("Autopilot").strong());
    ui.monospace(format!("Now: {:?}", c.program));
    ui.horizontal(|ui| {
        if ui.button("Engines off").clicked() {
            c.program = Program::Idle;
        }
        ui.add(egui::DragValue::new(&mut mem.ascent_km).range(50.0..=2000.0).suffix(" km"));
        if ui.button("Launch to orbit").on_hover_text("Vertical climb → pitch-over → coast → circularise").clicked() {
            c.program = Program::Ascent { target_alt_m: mem.ascent_km * 1000.0, heading_deg: 90.0, turn_start_m: 1_000.0, turn_end_m: 60_000.0, phase: AscentPhase::Vertical };
        }
    });
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("burn_dir").selected_text(format!("{:?}", mem.burn_dir)).show_ui(ui, |ui| {
            for d in [BurnDir::Prograde, BurnDir::Retrograde, BurnDir::RadialOut, BurnDir::RadialIn, BurnDir::Normal, BurnDir::AntiNormal] {
                ui.selectable_value(&mut mem.burn_dir, d, format!("{d:?}"));
            }
        });
        ui.add(egui::DragValue::new(&mut mem.burn_dv).range(0.1..=10_000.0).suffix(" m/s"));
        if ui.button("Burn").clicked() {
            c.program = Program::Burn { dir: mem.burn_dir, throttle: 1.0, dv_left: mem.burn_dv };
        }
    });
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut mem.station_km).range(100.0..=50_000.0).suffix(" km"));
        if ui.button("Station-keep").on_hover_text("Burn prograde whenever mean altitude drops 5 km below target").clicked() {
            c.program = Program::StationKeep { target_alt_m: mem.station_km * 1000.0, tol_m: 5_000.0 };
        }
    });
    ui.collapsing("Manual control", |ui| {
        ui.add(egui::Slider::new(&mut mem.manual.0, 0.0..=1.0).text("throttle"));
        ui.add(egui::Slider::new(&mut mem.manual.1, -90.0..=90.0).text("pitch above horizon °"));
        ui.add(egui::Slider::new(&mut mem.manual.2, 0.0..=360.0).text("heading ° (90 = east)"));
        if ui.button("Take manual control").clicked() || matches!(c.program, Program::Manual { .. }) {
            c.program = Program::Manual { throttle: mem.manual.0, pitch_deg: mem.manual.1, heading_deg: mem.manual.2 };
        }
    });
    ui.collapsing("Event log", |ui| {
        for (et, msg) in c.events.iter().rev().take(40) {
            ui.monospace(format!("{}  {msg}", fmt_duration(et - t)));
        }
    });
}

fn limit_color(l: &Limit) -> egui::Color32 {
    match l {
        Limit::Capacity | Limit::Idle => egui::Color32::from_rgb(140, 220, 140),
        Limit::Off => egui::Color32::GRAY,
        _ => egui::Color32::from_rgb(255, 170, 60),
    }
}

fn base_panel(ui: &mut egui::Ui, b: &mut BaseSim, mem: &mut UiMemory, t: f64, vs: &mut ViewState) {
    let bd = body(b.body);
    ui.horizontal(|ui| {
        ui.label(format!("{} · {:.2}°, {:.2}° · crew {}", bd.name, b.lat_deg, b.lon_deg, b.design.crew()));
        if ui.small_button("visit").clicked() {
            vs.set_view(View::Base(b.id));
        }
        if ui.small_button("re-analyse").clicked() {
            b.reanalyze(t);
        }
    });
    ui.horizontal(|ui| {
        for (tab, name) in [
            (BaseTab::Overview, "Overview"),
            (BaseTab::Structure, "Structure"),
            (BaseTab::Oxygen, "Oxygen"),
            (BaseTab::Power, "Power"),
            (BaseTab::Farm, "Farm"),
            (BaseTab::Plan, "Plan"),
            (BaseTab::Log, "Log"),
        ] {
            ui.selectable_value(&mut mem.base_tab, tab, name);
        }
    });
    ui.separator();
    let rep = b.report.clone();
    for w in &rep.warnings {
        warn(ui, w);
    }
    match mem.base_tab {
        BaseTab::Overview => base_overview(ui, b, &rep),
        BaseTab::Structure => base_structure(ui, &rep),
        BaseTab::Oxygen => base_oxygen(ui, b, &rep),
        BaseTab::Power => base_power(ui, b, &rep),
        BaseTab::Farm => base_farm(ui, &rep, mem),
        BaseTab::Plan => base_plan(ui, &rep, mem),
        BaseTab::Log => {
            for (et, msg) in b.events.iter().rev().take(60) {
                ui.monospace(format!("{}  {msg}", fmt_duration(et - t)));
            }
        }
    }
}

fn base_overview(ui: &mut egui::Ui, b: &BaseSim, rep: &BaseReport) {
    let last = &b.last;
    egui::Grid::new("base_over").num_columns(2).striped(true).show(ui, |ui| {
        let mut row = |k: &str, v: String| {
            ui.label(k);
            ui.monospace(v);
            ui.end_row();
        };
        row("Local gravity g", format!("{:.4} m/s²", rep.gravity));
        row("Total mass / weight", format!("{:.1} t / {}", rep.total_mass_kg / 1000.0, kn(rep.total_weight_n)));
        row("Ground normal force", kn(rep.total_ground_normal_n));
        row("Pressurised volume", format!("{:.1} m³", rep.pressurised_volume_m3));
        row("Sun elevation", format!("{:.1}°", last.sun_elevation_deg));
        row("Generation / demand", format!("{:.2} / {:.2} kW", last.generation_w / 1000.0, last.demand_w / 1000.0));
        row("Battery", format!("{:.1} %", b.battery.soc() * 100.0));
        row("Unmet load", format!("{:.2} kW", last.unmet_w / 1000.0));
        row("Cabin pressure", format!("{:.1} kPa", b.cabin.pressure() / 1000.0));
        row("ppO₂", format!("{:.2} kPa (min {:.0})", b.cabin.pp_o2() / 1000.0, PPO2_MIN_PA / 1000.0));
        row("ppCO₂", format!("{:.3} kPa (limit ≈{:.2})", b.cabin.pp_co2() / 1000.0, PPCO2_WARN_PA / 1000.0));
        row("UV dose (sun-facing)", format!("{:.1} MJ/m²", b.uv_dose_j_m2 / 1e6));
    });
    if b.cabin.volume_m3 > 0.0 && b.cabin.pp_co2() > PPCO2_WARN_PA {
        warn(ui, "CO₂ above limit — add scrubber capacity or power.");
    }
    if !last.crew_short.is_empty() {
        warn(ui, &format!("Crew short of: {:?}", last.crew_short.iter().map(|r| r.name()).collect::<Vec<_>>()));
    }
    ui.separator();
    ui.label(egui::RichText::new("Storage (min · amount · max)").strong());
    egui::Grid::new("base_stores").num_columns(3).show(ui, |ui| {
        for s in &b.inventory.stores {
            store_bar(ui, s.resource, s.amount_kg, s.min_kg, s.max_kg);
        }
    });
    ui.separator();
    ui.label(egui::RichText::new("Processes this step").strong());
    process_table(ui, b);
}

fn process_table(ui: &mut egui::Ui, b: &BaseSim) {
    egui::Grid::new("procs").num_columns(4).striped(true).show(ui, |ui| {
        ui.label("Process");
        ui.label("Rate");
        ui.label("Power");
        ui.label("Bottleneck");
        ui.end_row();
        for p in &b.last.processes {
            ui.label(&p.name);
            ui.monospace(format!("{:.2} kg/d {}", p.product_kg * 86_400.0 / b.last.dt.max(1e-9), p.product.name()));
            ui.monospace(format!("{:.2} kW", p.power_w / 1000.0));
            ui.label(egui::RichText::new(p.limit.describe()).color(limit_color(&p.limit)));
            ui.end_row();
        }
    });
    ui.label(egui::RichText::new("Rates are for the last simulation step (≤ 10 min), scaled to per-day.").small().weak());
}

fn base_structure(ui: &mut egui::Ui, rep: &BaseReport) {
    ui.label(egui::RichText::new("First-order screening (thin-wall membrane + Euler columns). Not FEA: no joints, openings, fatigue or thermal stress.").small().weak());
    for p in &rep.parts {
        let flagged = !p.flags.is_empty();
        let title = egui::RichText::new(format!("{}{}", if flagged { "⚠ " } else { "" }, p.name)).color(if flagged { egui::Color32::from_rgb(255, 180, 80) } else { egui::Color32::LIGHT_GRAY });
        egui::CollapsingHeader::new(title).id_salt(("part", p.id)).show(ui, |ui| {
            egui::Grid::new(("ps", p.id)).num_columns(2).striped(true).show(ui, |ui| {
                let mut row = |k: &str, v: String| {
                    ui.label(k);
                    ui.monospace(v);
                    ui.end_row();
                };
                row("Material", p.material.into());
                row("Mass / weight", format!("{:.0} kg / {}", p.mass_kg, kn(p.weight_n)));
                row("Carries (incl. above)", kn(p.carried_n));
                if p.ground_normal_n > 0.0 {
                    row("Ground normal force", kn(p.ground_normal_n));
                    row("Bearing pressure", format!("{:.2} kPa", p.bearing_pa / 1000.0));
                }
                if let Some(pr) = &p.pressure {
                    row("Model", pr.model.into());
                    row("Δp = in − out − overburden", format!("{:.1} − {:.2} − {:.2} = {:.2} kPa", pr.inside_pa / 1000.0, pr.outside_pa / 1000.0, pr.overburden_pa / 1000.0, pr.net_pa / 1000.0));
                    row("r / t", format!("{:.2} m / {:.1} mm", pr.radius_m, pr.thickness_m * 1000.0));
                    row("σ₁ (hoop) / σ₂", format!("{:.1} / {:.1} MPa", pr.stress1_pa / 1e6, pr.stress2_pa / 1e6));
                    row("Wall tension", format!("{:.1} kN/m {}", pr.tension_n_per_m / 1000.0, if pr.net_pa >= 0.0 { "(tension)" } else { "(compression)" }));
                    row("von Mises", format!("{:.1} MPa", pr.von_mises_pa / 1e6));
                    row("Factor of safety (strength)", format!("{:.2}", pr.fos_strength));
                    if let (Some(pcr), Some(f)) = (pr.buckling_pa, pr.fos_buckling) {
                        row("Buckling pressure / margin", format!("{:.1} kPa / {:.2}", pcr / 1000.0, f));
                    }
                }
                if let Some(c) = &p.compression {
                    row("Compressive stress", format!("{:.3} MPa on {:.3} m²", c.stress_pa / 1e6, c.section_m2));
                    row("FoS (compression)", if c.fos_strength.is_finite() { format!("{:.1}", c.fos_strength) } else { "∞".into() });
                    if let Some(f) = c.fos_buckling {
                        row("FoS (Euler buckling)", format!("{f:.1}"));
                    }
                }
                row("UV per year", if p.covered { "covered (0)".into() } else { format!("{:.1} MJ/m²", p.uv_mj_m2_per_year) });
                if let Some(y) = p.uv_years_to_limit {
                    row("Years to UV limit", format!("{y:.1}"));
                }
            });
            for f in &p.flags {
                warn(ui, f);
            }
        });
    }
}

fn base_oxygen(ui: &mut egui::Ui, b: &BaseSim, rep: &BaseReport) {
    let o = &rep.o2;
    ui.monospace(format!("O₂ demand (crew + leaks − plants): {:.2} kg/day", o.demand_kg_day));
    ui.monospace(format!("Plants provide: {:.2} kg/day", o.plants_kg_day));
    ui.label(egui::RichText::new("Available oxygen paths (per kg O₂)").strong());
    egui::Grid::new("paths").num_columns(5).striped(true).show(ui, |ui| {
        for h in ["Path", "kWh/kg", "water kg/kg", "regolith kg/kg", "max kg/day"] {
            ui.label(h);
        }
        ui.end_row();
        for p in &o.paths {
            ui.label(&p.name);
            ui.monospace(format!("{:.1}", p.kwh_per_kg));
            ui.monospace(format!("{:.2}", p.water_per_kg));
            ui.monospace(format!("{:.0}", p.regolith_per_kg));
            ui.monospace(format!("{:.1}", p.max_kg_day));
            ui.end_row();
        }
    });
    if let Some(plan) = &o.plan {
        ui.separator();
        ui.label(egui::RichText::new("Optimiser: cheapest mix that meets demand (minimise power)").strong());
        ui.label(egui::RichText::new("Tries every split in 5 % steps, keeps the lowest-power one within the power budget.").small().weak());
        for (p, kg) in o.paths.iter().zip(&plan.kg_day) {
            if *kg > 0.0 {
                ui.monospace(format!("{:>6.2} kg/day  ←  {}", kg, p.name));
            }
        }
        ui.monospace(format!("Power {:.2} kW avg · water {:.2} kg/day · regolith {:.0} kg/day", plan.power_kw, plan.water_kg_day, plan.regolith_kg_day));
        if !plan.meets_demand {
            warn(ui, "Installed capacity is too small for the demand.");
        }
        if !plan.within_power {
            warn(ui, "Needs more power than the base's average surplus.");
        }
    }
    ui.separator();
    ui.label(egui::RichText::new("Live process simulation").strong());
    process_table(ui, b);
    let pp: Vec<f64> = b.history.iter().map(|h| h.pp_o2_kpa).collect();
    sparkline(ui, "Cabin ppO₂ (hourly)", &pp, "kPa", egui::Color32::from_rgb(120, 200, 255));
    let co2: Vec<f64> = b.history.iter().map(|h| h.pp_co2_kpa).collect();
    sparkline(ui, "Cabin ppCO₂ (hourly)", &co2, "kPa", egui::Color32::from_rgb(255, 160, 80));
    let tank: Vec<f64> = b.history.iter().map(|h| h.o2_tank_kg).collect();
    sparkline(ui, "O₂ tank", &tank, "kg", egui::Color32::from_rgb(180, 220, 255));
    let water: Vec<f64> = b.history.iter().map(|h| h.water_kg).collect();
    sparkline(ui, "Water", &water, "kg", egui::Color32::from_rgb(80, 140, 255));
}

fn base_power(ui: &mut egui::Ui, b: &BaseSim, rep: &BaseReport) {
    let p = &rep.power;
    egui::Grid::new("pow").num_columns(2).striped(true).show(ui, |ui| {
        let mut row = |k: &str, v: String| {
            ui.label(k);
            ui.monospace(v);
            ui.end_row();
        };
        row("Solar day length", format!("{:.1} h ({:.2} Earth days)", p.solar_day_h, p.solar_day_h / 24.0));
        row("Average generation", format!("{:.2} kW", p.avg_kw));
        row("Peak / minimum", format!("{:.2} / {:.2} kW", p.peak_kw, p.min_kw));
        row("Constant (fission/RTG)", format!("{:.2} kW", p.constant_kw));
        row("Daylight fraction", format!("{:.0} %", p.daylight_fraction * 100.0));
        row("Energy per solar day", format!("{:.0} kWh", p.avg_kw * p.solar_day_h));
        row("Base load", format!("{:.2} kW", p.base_load_kw));
        row("Battery capacity", format!("{:.0} kWh", p.battery_kwh));
        row("Longest deficit", format!("{:.1} h ({})", p.longest_deficit_h, if p.battery_covers_deficit { "battery covers it" } else { "NOT covered" }));
    });
    let curve: Vec<f64> = p.curve.iter().map(|c| c.1).collect();
    sparkline(ui, "Generation over one solar day (from the real Sun position)", &curve, "kW", egui::Color32::from_rgb(255, 220, 90));
    let soc: Vec<f64> = b.history.iter().map(|h| h.soc * 100.0).collect();
    sparkline(ui, "Battery state of charge (hourly, live)", &soc, "%", egui::Color32::from_rgb(140, 255, 140));
}

/// Life-support planner: the linear programme in sim/planner.rs, re-solved every
/// frame (it is tiny) so the sliders answer immediately.
fn base_plan(ui: &mut egui::Ui, rep: &BaseReport, mem: &mut UiMemory) {
    use ad_astra::sim::planner::{self, Goal, NoPlan};
    ui.label(egui::RichText::new("Life-support planner").strong());
    ui.label(
        egui::RichText::new(
            "Finds how much of each option to use so the crew gets its oxygen, its CO₂ removed and the food you choose, \
             at the lowest power (or water). Exact optimum of a linear programme. ✔ = already built; the rest are suggestions.",
        )
        .small()
        .weak(),
    );
    let mut needs = rep.plan_needs.clone();
    ui.horizontal(|ui| {
        ui.label("Goal");
        ui.radio_value(&mut mem.plan_min_water, false, "least power");
        ui.radio_value(&mut mem.plan_min_water, true, "least water");
    });
    ui.horizontal(|ui| {
        ui.label("Food grown at the base");
        ui.add(egui::Slider::new(&mut mem.plan_food_pct, 0.0..=100.0).suffix(" %"));
    });
    needs.kcal_day = rep.crew as f64 * ad_astra::sim::base::KCAL_PER_CREW_DAY * mem.plan_food_pct / 100.0;
    ui.horizontal(|ui| {
        ui.label("Grow area allowed");
        let mut a = mem.plan_area.unwrap_or(needs.max_area_m2);
        if ui.add(egui::DragValue::new(&mut a).speed(1.0).range(0.0..=1e6).suffix(" m²")).changed() {
            mem.plan_area = Some(a);
        }
        if mem.plan_area.is_some() && ui.small_button("use design's").clicked() {
            mem.plan_area = None;
        }
        needs.max_area_m2 = a;
    });
    ui.monospace(format!(
        "Needs: O₂ {:.2} kg/day · CO₂ removal {:.2} kg/day · food {:.0} kcal/day · power budget {:.2} kW",
        needs.o2_kg_day, needs.co2_kg_day, needs.kcal_day, needs.power_budget_kw
    ));
    ui.separator();
    let goal = if mem.plan_min_water { Goal::MinWater } else { Goal::MinPower };
    match planner::plan(&rep.plan_options, &needs, goal) {
        Ok(p) => {
            egui::Grid::new("plan").num_columns(6).striped(true).show(ui, |ui| {
                for h in ["Option", "Use", "Power kW", "O₂ kg/d", "CO₂ kg/d", "kcal/d"] {
                    ui.label(egui::RichText::new(h).strong());
                }
                ui.end_row();
                for (o, x) in rep.plan_options.iter().zip(&p.units) {
                    if *x <= 1e-6 {
                        continue;
                    }
                    ui.label(format!("{}{}", if o.installed { "✔ " } else { "" }, o.name));
                    ui.monospace(format!("{:.2} {}", x, o.unit));
                    ui.monospace(format!("{:.2}", o.per_unit.power_kw * x));
                    ui.monospace(format!("{:+.2}", o.per_unit.o2_kg * x));
                    ui.monospace(format!("{:+.2}", o.per_unit.co2_removed_kg * x));
                    ui.monospace(format!("{:.0}", o.per_unit.kcal * x));
                    ui.end_row();
                }
            });
            let t = &p.totals;
            ui.monospace(format!(
                "Total: {:.2} kW · water used {:.2} kg/day · grow area {:.1} m² · regolith {:.0} kg/day",
                t.power_kw, t.water_kg, t.area_m2, t.regolith_kg
            ));
            if !p.within_power {
                warn(ui, "No plan fits the base's average power surplus: this one ignores the budget. Add power or capacity.");
            }
            let missing: Vec<&str> = rep.plan_options.iter().zip(&p.units).filter(|(o, x)| !o.installed && **x > 1e-6).map(|(o, _)| o.name.as_str()).collect();
            if !missing.is_empty() {
                ui.label(egui::RichText::new(format!("To build this plan, add: {}", missing.join(", "))).small());
            }
        }
        Err(NoPlan::NotEnoughCapacity) => warn(ui, "Not possible with these options: add oxygen or scrubber capacity, allow more grow area, or grow less food."),
        Err(NoPlan::Unbounded) => warn(ui, "The optimiser found no lower limit (an option with negative cost) — check part settings."),
    }
    ui.label(
        egui::RichText::new("Averages over a day, steady state: crops still need one growing cycle before their first harvest. Algae numbers rest on ASSUMED light use (see the part's settings).")
            .small()
            .weak(),
    );
}

fn base_farm(ui: &mut egui::Ui, rep: &BaseReport, mem: &mut UiMemory) {
    let f = &rep.farm;
    ui.label(egui::RichText::new("Crop numbers are APPROXIMATE (NASA BVAD-style controlled-environment data) — verify before use.").color(egui::Color32::from_rgb(230, 190, 90)).small());
    for (name, crop, area, r) in &f.plots {
        egui::CollapsingHeader::new(format!("{name}: {crop}, {area:.1} m²")).show(ui, |ui| {
            egui::Grid::new(name).num_columns(2).striped(true).show(ui, |ui| {
                let mut row = |k: &str, v: String| {
                    ui.label(k);
                    ui.monospace(v);
                    ui.end_row();
                };
                row("Edible yield", format!("{:.2} kg/day", r.edible_kg_day * area));
                row("Food energy", format!("{:.0} kcal/day", r.kcal_day * area));
                row("Light (DLI)", format!("{:.1} mol/m²/day", r.dli_mol));
                row("LED electricity", format!("{:.1} kWh/day ({:.1} kW while lit)", r.led_kwh_day * area, r.led_w_while_lit * area / 1000.0));
                row("O₂ produced", format!("{:.2} kg/day", r.o2_kg_day * area));
                row("CO₂ absorbed", format!("{:.2} kg/day", r.co2_kg_day * area));
                row("Water transpired (recycled)", format!("{:.1} kg/day", r.water_transpired_kg_day * area));
                row("Water consumed", format!("{:.2} kg/day", r.water_consumed_kg_day * area));
            });
        });
    }
    ui.monospace(format!("Total: {:.2} kg food/day · {:.0} of {:.0} kcal/day needed", f.edible_kg_day, f.kcal_day, f.kcal_needed));
    ui.separator();
    ui.label(egui::RichText::new("Yield calculator").strong());
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("crop").selected_text(farm::crop(&mem.crop).map_or("?", |c| c.name)).show_ui(ui, |ui| {
            for c in CROPS {
                ui.selectable_value(&mut mem.crop, c.id.to_string(), c.name);
            }
        });
        ui.add(egui::DragValue::new(&mut mem.crop_target).range(0.01..=1000.0).speed(0.05).suffix(" kg/day"));
    });
    if let Some(c) = farm::crop(&mem.crop) {
        let y = farm::plan_for_yield(c, mem.crop_target, 2.7);
        egui::Grid::new("yield").num_columns(2).striped(true).show(ui, |ui| {
            let mut row = |k: &str, v: String| {
                ui.label(k);
                ui.monospace(v);
                ui.end_row();
            };
            row("Space needed", format!("{:.1} m²", y.area_m2));
            row("Time to first harvest", format!("{:.0} days", y.days_to_first_harvest));
            row("Water consumed / circulated", format!("{:.1} / {:.1} kg/day", y.water_consumed_kg_day, y.water_circulated_kg_day));
            row("Light needed", format!("{:.0} mol/day ({:.1} mol/m²/day)", y.light_mol_day, c.ppfd * c.photoperiod_h * 3600.0 / 1e6));
            row("LED energy", format!("{:.0} kWh/day (peak {:.1} kW)", y.led_kwh_day, y.led_peak_kw));
            row("Oxygen produced", format!("{:.2} kg/day", y.o2_kg_day));
            row("Food energy", format!("{:.0} kcal/day", y.kcal_day));
        });
        ui.horizontal(|ui| {
            ui.label("Data:");
            conf_badge(ui, c.confidence);
        });
    }
    if let Some(mix) = &f.optimal_mix {
        ui.separator();
        ui.label(egui::RichText::new(format!("Least-energy crop mix for {:.0} kcal/day (calories only)", f.kcal_needed)).strong());
        for (id, a) in &mix.areas {
            ui.monospace(format!("{:>8.1} m²  {}", a, farm::crop(id).map_or(*id, |c| c.name)));
        }
        ui.monospace(format!("{:.0} m² total · {:.0} kWh/day LED", mix.area_m2, mix.led_kwh_day));
    }
}

// ---------------------------------------------------------------------------
// Builder
// ---------------------------------------------------------------------------

fn builder_windows(ctx: &egui::Context, world: &mut SimWorld, vs: &mut ViewState, editor: &mut Editor, mem: &mut UiMemory, settings: &Settings) {
    egui::Window::new("Toolbox").default_pos([8.0, 90.0]).default_width(270.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            for (tool, name, a) in [
                (Tool::Select, "Select", Action::ToolSelect),
                (Tool::Move, "Move", Action::ToolMove),
                (Tool::Scale, "Scale", Action::ToolScale),
                (Tool::Rotate, "Rotate", Action::ToolRotate),
            ] {
                ui.selectable_value(&mut editor.tool, tool, name).on_hover_text(format!("key {}", settings.key_label(a)));
            }
        });
        ui.horizontal(|ui| {
            ui.label("Snap");
            ui.add(egui::DragValue::new(&mut editor.snap_m).range(0.0..=10.0).speed(0.05).suffix(" m"));
            ui.add(egui::DragValue::new(&mut editor.snap_deg).range(0.0..=90.0).speed(1.0).suffix("°"));
        });
        ui.separator();
        ui.label(egui::RichText::new("Add part").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Place").on_hover_text("Where a new part goes, relative to the selected part (nothing selected: on the ground beside the design)");
            for a in Attach::ALL {
                ui.selectable_value(&mut mem.attach, a, a.name());
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (i, c) in CATEGORIES.iter().enumerate() {
                ui.selectable_value(&mut mem.add_category, i, *c);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for item in catalog().iter().filter(|it| it.category == CATEGORIES[mem.add_category]) {
                if ui.button(item.name).on_hover_text(item.hint).clicked() {
                    let id = editor.design.next_part_id();
                    let mut p = item.build(id);
                    let n = editor.design.parts.iter().filter(|q| q.name.starts_with(item.name)).count();
                    if n > 0 {
                        p.name = format!("{} {}", item.name, n + 1);
                    }
                    place(&editor.design, &mut p, editor.selected, mem.attach);
                    editor.design.parts.push(p);
                    editor.selected = Some(id);
                    editor.status = format!("Added {} ({})", item.name, mem.attach.name().to_lowercase());
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.add_enabled(!editor.undo.is_empty(), egui::Button::new("↶ Undo")).on_hover_text(settings.key_label(Action::Undo)).clicked() {
                editor.undo();
            }
            if ui.add_enabled(!editor.redo.is_empty(), egui::Button::new("↷ Redo")).on_hover_text(settings.key_label(Action::Redo)).clicked() {
                editor.redo();
            }
        });
        if let Some(sel) = editor.selected {
            ui.horizontal_wrapped(|ui| {
                let k = |a| settings.key_label(a);
                if ui.button("Duplicate").on_hover_text(k(Action::Duplicate)).clicked() {
                    duplicate(editor, sel);
                }
                if ui.button("Mirror").on_hover_text(format!("copy on the other side of the centre line ({})", k(Action::Mirror))).clicked() {
                    mirror_part(editor, sel);
                }
                if ui.button("Drop down").on_hover_text(format!("rest on the part below, or the ground ({})", k(Action::RestOnSupport))).clicked() {
                    rest_part(editor, sel);
                }
                if ui.button("Turn 90°").on_hover_text(k(Action::Rotate90Y)).clicked() {
                    rotate_part(editor, sel, bevy::math::DVec3::Y, 90.0);
                }
                if ui.button("Tip 90°").on_hover_text(k(Action::Rotate90X)).clicked() {
                    rotate_part(editor, sel, bevy::math::DVec3::X, 90.0);
                }
                if ui.button("🗑 Delete").on_hover_text(k(Action::DeletePart)).clicked() {
                    editor.design.parts.retain(|p| p.id != sel);
                    editor.selected = None;
                }
            });
        }
        // What to do next, in plain words.
        let tip = builder_tip(editor);
        ui.label(egui::RichText::new(format!("💡 {tip}")).small().color(egui::Color32::from_rgb(200, 200, 150)));
        if !editor.status.is_empty() {
            ui.label(egui::RichText::new(&editor.status).small().weak());
        }
        ui.separator();
        ui.label("Design");
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut editor.design.name);
        });
        ui.horizontal_wrapped(|ui| {
            for k in [DesignKind::Spacecraft, DesignKind::Satellite, DesignKind::Base] {
                if ui.button(format!("New {}", k.name())).clicked() {
                    let mut d = Design::new(&format!("New {}", k.name()), k);
                    let mut p = Part::new(1, Shape::Block);
                    p.size = [2.0, 2.0, 2.0];
                    d.parts.push(p);
                    editor.load(d);
                    vs.reframe = true;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Presets:");
            for d in presets::all() {
                if ui.small_button(&d.name).clicked() {
                    editor.load(d);
                    vs.reframe = true;
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.button("💾 Save").clicked() {
                mem.load_msg = match editor.design.save(&super::data_dir().join(DESIGN_DIR)) {
                    Ok(p) => format!("Saved {}", p.display()),
                    Err(e) => format!("Save failed: {e}"),
                };
            }
            ui.menu_button("📂 Load", |ui| {
                let files = list_designs(&super::data_dir().join(DESIGN_DIR));
                if files.is_empty() {
                    ui.label("No saved designs yet.");
                }
                for f in files {
                    if ui.button(f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).clicked() {
                        match Design::load(&f) {
                            Ok(d) => {
                                editor.load(d);
                                vs.reframe = true;
                                mem.load_msg = format!("Loaded {}", f.display());
                            }
                            Err(e) => mem.load_msg = format!("Load failed: {e}"),
                        }
                        ui.close();
                    }
                }
            });
        });
        if !mem.load_msg.is_empty() {
            ui.label(egui::RichText::new(&mem.load_msg).small());
        }
    });

    egui::Window::new("Explorer").default_pos([8.0, 660.0]).default_width(270.0).default_height(150.0).vscroll(true).show(ctx, |ui| {
        let mut groups: Vec<String> = editor.design.parts.iter().map(|p| p.group.clone()).collect();
        groups.sort();
        groups.dedup();
        for g in groups {
            let label = if g.is_empty() { "Workspace".to_string() } else { g.clone() };
            egui::CollapsingHeader::new(format!("📁 {label}")).default_open(true).id_salt(("grp", &g)).show(ui, |ui| {
                let ids: Vec<(u32, String, &'static str)> = editor.design.parts.iter().filter(|p| p.group == g).map(|p| (p.id, p.name.clone(), p.function.label())).collect();
                for (id, name, f) in ids {
                    if ui.selectable_label(editor.selected == Some(id), format!("{name}  ·  {f}")).clicked() {
                        editor.selected = Some(id);
                    }
                }
            });
        }
    });

    egui::Window::new("Properties").default_pos([1180.0, 90.0]).default_width(400.0).default_height(560.0).vscroll(true).show(ctx, |ui| {
        let sel = editor.selected;
        if let Some(p) = sel.and_then(|id| editor.design.part_mut(id)) {
            part_properties(ui, p);
        } else {
            ui.label("Select a part (click it in the 3D view or in the Explorer).");
        }
    });

    egui::Window::new("Design summary & deploy").default_pos([1180.0, 680.0]).default_width(400.0).vscroll(true).show(ctx, |ui| {
        design_summary(ui, editor);
        ui.separator();
        deploy_panel(ui, world, vs, editor, mem);
    });
}

/// One context-sensitive hint for the builder.
fn builder_tip(editor: &Editor) -> String {
    if editor.design.parts.is_empty() {
        return "Pick a category above and click a part to add it.".into();
    }
    let Some(sel) = editor.selected.and_then(|id| editor.design.part(id)) else {
        return "Click a part (in 3D or the Explorer) to select it. New parts go next to the selected one.".into();
    };
    let floating = ad_astra::sim::catalog::rest_y(&editor.design, sel.id).is_some_and(|y| (y - sel.position[1]).abs() > 0.01);
    if floating {
        return format!("'{}' is floating; press Drop down to rest it on what's below.", sel.name);
    }
    match editor.tool {
        Tool::Select => "Switch to Move, Scale or Rotate to get handles on the selected part.".into(),
        Tool::Move => "Drag an arrow to move along that axis; it snaps to the grid (Snap).".into(),
        Tool::Scale => "Drag a stub to resize; the opposite face stays put.".into(),
        Tool::Rotate => "Drag a ring to rotate; it snaps to the angle step.".into(),
    }
}

fn vec3_edit(ui: &mut egui::Ui, label: &str, v: &mut [f64; 3], speed: f64, suffix: &str, min: f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
            ui.add(egui::DragValue::new(&mut v[i]).speed(speed).range(min..=1e6).prefix(format!("{axis} ")).suffix(suffix).max_decimals(3));
        }
    });
}

fn part_properties(ui: &mut egui::Ui, p: &mut Part) {
    ui.horizontal(|ui| {
        ui.label("Name");
        ui.text_edit_singleline(&mut p.name);
    });
    ui.horizontal(|ui| {
        ui.label("Folder");
        ui.text_edit_singleline(&mut p.group);
    });
    ui.horizontal(|ui| {
        ui.label("Shape");
        egui::ComboBox::from_id_salt("shape").selected_text(p.shape.name()).show_ui(ui, |ui| {
            for s in Shape::ALL {
                ui.selectable_value(&mut p.shape, s, s.name());
            }
        });
        ui.label("Colour");
        ui.color_edit_button_srgb(&mut p.color);
    });
    vec3_edit(ui, "Size m", &mut p.size, 0.05, "", 0.01);
    vec3_edit(ui, "Pos m ", &mut p.position, 0.05, "", -1e6);
    vec3_edit(ui, "Rot ° ", &mut p.rotation_deg, 1.0, "", -360.0);
    ui.horizontal(|ui| {
        ui.checkbox(&mut p.anchored, "Anchored").on_hover_text("Held by something not modelled — never reported as unsupported");
        ui.label("Stage");
        ui.add(egui::DragValue::new(&mut p.stage).range(0..=9)).on_hover_text("Rockets: the highest stage fires first and is dropped when empty");
    });
    ui.separator();
    ui.label(egui::RichText::new("Material").strong());
    egui::ComboBox::from_id_salt("mat").width(300.0).selected_text(p.material().name).show_ui(ui, |ui| {
        for m in all_materials() {
            ui.selectable_value(&mut p.material, m.id.to_string(), m.name);
        }
    });
    if let Some(m) = material(&p.material) {
        ui.horizontal(|ui| {
            ui.monospace(format!("ρ {:.0} kg/m³ · E {:.1} GPa · σy {:.0} MPa · σc {:.0} MPa", m.density, m.youngs_modulus / 1e9, m.yield_strength / 1e6, m.compressive_strength / 1e6));
        });
        ui.horizontal(|ui| {
            ui.monospace(format!("{:.0}–{:.0} K · UV transmit {:.0}%", m.min_temp_k, m.max_temp_k, m.uv_transmittance * 100.0));
            conf_badge(ui, m.confidence);
        });
        ui.label(egui::RichText::new(m.note).small().weak());
    }
    ui.horizontal(|ui| {
        let mut hollow = matches!(p.fill, Fill::Shell { .. });
        if ui.checkbox(&mut hollow, "Hollow (shell)").changed() {
            p.fill = if hollow { Fill::Shell { thickness_m: 0.005 } } else { Fill::Solid };
        }
        if let Fill::Shell { thickness_m } = &mut p.fill {
            let mut mm = *thickness_m * 1000.0;
            if ui.add(egui::DragValue::new(&mut mm).range(0.1..=2000.0).speed(0.1).suffix(" mm wall")).changed() {
                *thickness_m = mm / 1000.0;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Equipment inside");
        ui.add(egui::DragValue::new(&mut p.equipment_kg).range(0.0..=1e7).speed(10.0).suffix(" kg"));
    });
    ui.separator();
    ui.label(egui::RichText::new("Function").strong());
    let current = p.function.label();
    egui::ComboBox::from_id_salt("func").width(300.0).selected_text(current).show_ui(ui, |ui| {
        for f in PartFunction::templates() {
            let l = f.label();
            if ui.selectable_label(l == current, l).clicked() && l != current {
                p.function = f;
            }
        }
    });
    // A tank's capacity must fit inside it: offer to size it from the part.
    let fits = p.interior_volume();
    if let PartFunction::Tank { resource, capacity_kg, min_kg, initial_kg } = &mut p.function {
        let max = (fits * resource.storage_density()).floor();
        ui.horizontal(|ui| {
            if ui.button("Fill to size").on_hover_text(format!("capacity = what this part holds: {max:.0} kg, start full")).clicked() {
                *capacity_kg = max;
                *min_kg = (max * 0.01).floor();
                *initial_kg = max;
            }
            if *capacity_kg > max * 1.001 {
                ui.colored_label(egui::Color32::from_rgb(240, 120, 90), format!("only {max:.0} kg fits"));
            }
        });
    }
    function_fields(ui, &mut p.function);
    ui.separator();
    egui::Grid::new("derived").num_columns(2).striped(true).show(ui, |ui| {
        let mut row = |k: &str, v: String| {
            ui.label(k);
            ui.monospace(v);
            ui.end_row();
        };
        row("Outer volume", format!("{:.3} m³", p.volume()));
        row("Surface area", format!("{:.3} m²", p.surface_area()));
        row("Material volume", format!("{:.4} m³", p.material_volume()));
        row("Interior volume", format!("{:.3} m³", p.interior_volume()));
        row("Structure mass", format!("{:.1} kg", p.structural_mass()));
        row("Total mass", format!("{:.1} kg", p.mass()));
        if let PartFunction::Tank { resource, .. } = p.function {
            row("Holds at most", format!("{:.0} kg of {}", p.interior_volume() * resource.storage_density(), resource.name()));
        }
        if let PartFunction::SolarPanel { .. } = p.function {
            row("Panel area (X×Z)", format!("{:.2} m²", p.panel_area()));
        }
        if let PartFunction::Farm { .. } = p.function {
            row("Grow area", format!("{:.2} m²", p.footprint_area()));
        }
        if let Some(r) = ad_astra::sim::base::algae_rates(&p.function) {
            let a = p.footprint_area();
            row("Lit area (X×Z)", format!("{a:.2} m²"));
            row("O₂ made", format!("{:.2} kg/day", r.o2_kg_day * a));
            row("CO₂ removed", format!("{:.2} kg/day", r.co2_kg_day * a));
            row("Food (dry)", format!("{:.2} kg/day · {:.0} kcal", r.biomass_kg_day * a, r.kcal_day * a));
            row("LED power", format!("{:.2} kW while lit", r.led_w_while_lit * a / 1000.0));
            row("Energy per kg O₂", format!("{:.0} kWh", ad_astra::sim::bio::algae_kwh_per_kg_o2(&r)));
        }
    });
}

fn num(ui: &mut egui::Ui, label: &str, v: &mut f64, speed: f64, range: std::ops::RangeInclusive<f64>, suffix: &str) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(v).speed(speed).range(range).suffix(suffix));
    });
}

fn resource_combo(ui: &mut egui::Ui, id: &str, r: &mut Resource) {
    egui::ComboBox::from_id_salt(id).selected_text(r.name()).show_ui(ui, |ui| {
        for x in Resource::ALL {
            ui.selectable_value(r, x, x.name());
        }
    });
}

fn function_fields(ui: &mut egui::Ui, f: &mut PartFunction) {
    match f {
        PartFunction::Structure => {
            ui.label("Plain structure: mass, loads and integrity only.");
        }
        PartFunction::Tank { resource, capacity_kg, min_kg, initial_kg } => {
            ui.horizontal(|ui| {
                ui.label("Holds");
                resource_combo(ui, "tank_res", resource);
            });
            num(ui, "Max (capacity)", capacity_kg, 10.0, 0.0..=1e7, " kg");
            num(ui, "Min (unusable reserve)", min_kg, 1.0, 0.0..=1e7, " kg");
            num(ui, "Starts with", initial_kg, 10.0, 0.0..=1e7, " kg");
        }
        PartFunction::Engine { thrust_vac_n, isp_vac_s, isp_sl_s, min_throttle, propellant } => {
            let mut kn = *thrust_vac_n / 1000.0;
            num(ui, "Vacuum thrust", &mut kn, 1.0, 0.001..=1e5, " kN");
            *thrust_vac_n = kn * 1000.0;
            num(ui, "Isp vacuum", isp_vac_s, 1.0, 1.0..=10_000.0, " s");
            num(ui, "Isp sea level", isp_sl_s, 1.0, 0.0..=10_000.0, " s");
            num(ui, "Min throttle", min_throttle, 0.01, 0.0..=1.0, "");
            ui.horizontal(|ui| {
                ui.label("Burns");
                resource_combo(ui, "eng_res", propellant);
            });
            ui.label(egui::RichText::new(format!("ṁ at full throttle = {:.2} kg/s", *thrust_vac_n / (*isp_vac_s * 9.80665))).small());
        }
        PartFunction::Habitat { pressure_kpa, crew } => {
            num(ui, "Internal pressure", pressure_kpa, 0.5, 0.0..=1000.0, " kPa");
            ui.horizontal(|ui| {
                ui.label("Crew");
                ui.add(egui::DragValue::new(crew).range(0..=100));
            });
        }
        PartFunction::SolarPanel { efficiency, mount, degradation_per_year } => {
            num(ui, "Cell efficiency", efficiency, 0.005, 0.0..=0.9, "");
            num(ui, "Degradation / year", degradation_per_year, 0.001, 0.0..=0.5, "");
            egui::ComboBox::from_id_salt("mount").selected_text(format!("{mount:?}")).show_ui(ui, |ui| {
                for m in [PanelMount::Fixed, PanelMount::SunTracking, PanelMount::VerticalTracking] {
                    ui.selectable_value(mount, m, format!("{m:?}"));
                }
            });
        }
        PartFunction::Battery { capacity_kwh, round_trip_efficiency, min_soc } => {
            num(ui, "Capacity", capacity_kwh, 1.0, 0.0..=1e6, " kWh");
            num(ui, "Round-trip efficiency", round_trip_efficiency, 0.01, 0.1..=1.0, "");
            num(ui, "Min state of charge", min_soc, 0.01, 0.0..=0.9, "");
        }
        PartFunction::FissionReactor { power_kwe } => num(ui, "Electric output", power_kwe, 0.5, 0.0..=1e5, " kWe"),
        PartFunction::Rtg { power_we } => num(ui, "Electric output", power_we, 1.0, 0.0..=1e5, " We"),
        PartFunction::Electrolyzer { kg_o2_per_day, kwh_per_kg_o2 } | PartFunction::Moxie { kg_o2_per_day, kwh_per_kg_o2 } => {
            num(ui, "Capacity", kg_o2_per_day, 0.1, 0.0..=1e5, " kg O₂/day");
            num(ui, "Energy", kwh_per_kg_o2, 0.1, 0.1..=500.0, " kWh/kg O₂");
        }
        PartFunction::Sabatier { kg_co2_per_day, kwh_per_kg_co2 } | PartFunction::CO2Scrubber { kg_co2_per_day, kwh_per_kg_co2 } => {
            num(ui, "Capacity", kg_co2_per_day, 0.1, 0.0..=1e5, " kg CO₂/day");
            num(ui, "Energy", kwh_per_kg_co2, 0.05, 0.0..=100.0, " kWh/kg CO₂");
        }
        PartFunction::IlmeniteReactor { kg_regolith_per_day, ilmenite_fraction, conversion, kwh_per_kg_regolith } => {
            num(ui, "Feed", kg_regolith_per_day, 10.0, 0.0..=1e7, " kg regolith/day");
            num(ui, "Ilmenite fraction", ilmenite_fraction, 0.005, 0.0..=1.0, "");
            num(ui, "Conversion", conversion, 0.01, 0.0..=1.0, "");
            num(ui, "Heating energy", kwh_per_kg_regolith, 0.01, 0.0..=10.0, " kWh/kg");
            let o = *ilmenite_fraction * *conversion * ad_astra::sim::life_support::ilmenite_o_per_kg();
            ui.label(egui::RichText::new(format!("Yield: {:.2} g O₂ per kg regolith → {:.2} kg O₂/day max", o * 1000.0, o * *kg_regolith_per_day)).small());
        }
        PartFunction::IceMiner { kg_regolith_per_day, water_fraction, kwh_per_kg_water } => {
            num(ui, "Feed", kg_regolith_per_day, 10.0, 0.0..=1e7, " kg regolith/day");
            num(ui, "Water fraction", water_fraction, 0.005, 0.0..=1.0, "");
            num(ui, "Energy", kwh_per_kg_water, 0.05, 0.0..=100.0, " kWh/kg water");
        }
        PartFunction::Farm { crop, led_efficacy_umol_per_j } => {
            egui::ComboBox::from_id_salt("farm_crop").selected_text(farm::crop(crop).map_or("?", |c| c.name)).show_ui(ui, |ui| {
                for c in CROPS {
                    ui.selectable_value(crop, c.id.to_string(), c.name);
                }
            });
            num(ui, "LED efficacy", led_efficacy_umol_per_j, 0.05, 0.5..=5.0, " µmol/J");
        }
        PartFunction::Payload { crew } => {
            ui.horizontal(|ui| {
                ui.label("Crew");
                ui.add(egui::DragValue::new(crew).range(0..=100));
            });
        }
        PartFunction::Photobioreactor { ppfd, photoperiod_h, led_efficacy_umol_per_j, photons_per_o2, absorbed_fraction } => {
            num(ui, "Light (PPFD)", ppfd, 10.0, 0.0..=3000.0, " µmol/m²/s");
            num(ui, "Lit hours", photoperiod_h, 0.5, 0.0..=24.0, " h/day");
            num(ui, "LED efficacy", led_efficacy_umol_per_j, 0.05, 0.5..=5.0, " µmol/J");
            num(ui, "Photons per O₂", photons_per_o2, 0.5, 8.0..=100.0, "");
            num(ui, "Light used (net)", absorbed_fraction, 0.01, 0.0..=1.0, "");
            ui.label(
                egui::RichText::new("8 photons per O₂ is the physical minimum; ~10 is a best case. \"Light used\" is an ASSUMPTION: set it from a real reactor's measured O₂ output.")
                    .small()
                    .weak(),
            );
        }
        PartFunction::WasteBioreactor { kg_per_day, degradable_fraction, kwh_per_kg } => {
            num(ui, "Capacity", kg_per_day, 0.1, 0.0..=1e5, " kg dry waste/day");
            num(ui, "Degradable share", degradable_fraction, 0.01, 0.0..=1.0, "");
            num(ui, "Energy", kwh_per_kg, 0.05, 0.0..=50.0, " kWh/kg");
            ui.label(egui::RichText::new("Breaks down crop residue: uses 1.07 kg O₂ and returns 1.47 kg CO₂ per kg broken down. Defaults are ASSUMPTIONS.").small().weak());
        }
    }
}

fn design_summary(ui: &mut egui::Ui, editor: &mut Editor) {
    let d = &mut editor.design;
    let mp = d.mass_properties();
    ui.monospace(format!("{} parts · {:.1} t · crew {}", d.parts.len(), mp.mass / 1000.0, d.crew()));
    if mp.mass > 0.0 {
        ui.monospace(format!("Centre of mass ({:.2}, {:.2}, {:.2}) m", mp.center_of_mass.x, mp.center_of_mass.y, mp.center_of_mass.z));
    }
    if d.kind != DesignKind::Base {
        num(ui, "Drag coefficient Cd", &mut d.drag_coefficient, 0.01, 0.0..=5.0, "");
        let stages = d.stages();
        ui.monospace(format!("Stages (fire order): {stages:?}"));
    } else {
        num(ui, "Cabin O₂ fraction", &mut d.cabin_o2_fraction, 0.005, 0.1..=1.0, "");
    }
    num(ui, "Constant power load", &mut d.power_load_w, 10.0, 0.0..=1e7, " W");
    let errs = d.validate();
    if errs.is_empty() {
        ui.label(egui::RichText::new("✔ Design is valid").color(egui::Color32::from_rgb(140, 220, 140)));
    } else {
        for e in &errs {
            // Messages about one part say "(#id)": offer to jump to it.
            let id = e.split("(#").nth(1).and_then(|r| r.split(')').next()).and_then(|n| n.parse::<u32>().ok());
            ui.horizontal_wrapped(|ui| {
                if let Some(id) = id
                    && ui.small_button("select").clicked()
                {
                    editor.selected = Some(id);
                }
                warn(ui, e);
            });
        }
    }
}

fn deploy_panel(ui: &mut egui::Ui, world: &mut SimWorld, vs: &mut ViewState, editor: &mut Editor, mem: &mut UiMemory) {
    ui.label(egui::RichText::new("Deploy into the simulation").strong());
    egui::ComboBox::from_id_salt("deploy_body").selected_text(mem.deploy_body.name()).show_ui(ui, |ui| {
        for id in BodyId::ALL {
            ui.selectable_value(&mut mem.deploy_body, id, id.name());
        }
    });
    let kind = editor.design.kind;
    let base = kind == DesignKind::Base;
    if !base {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut mem.deploy_mode, DeployMode::Surface, "On the surface");
            ui.selectable_value(&mut mem.deploy_mode, DeployMode::Orbit, "In orbit");
        });
    }
    if base || mem.deploy_mode == DeployMode::Surface {
        num(ui, "Latitude", &mut mem.lat, 0.1, -90.0..=90.0, "°");
        num(ui, "Longitude", &mut mem.lon, 0.1, -180.0..=180.0, "°");
    } else {
        num(ui, "Periapsis altitude", &mut mem.peri_km, 1.0, 0.0..=1e7, " km");
        num(ui, "Apoapsis altitude", &mut mem.apo_km, 1.0, 0.0..=1e7, " km");
        num(ui, "Inclination", &mut mem.inc_deg, 0.1, 0.0..=180.0, "°");
    }
    let errs = editor.design.validate();
    let surface_ok = body(mem.deploy_body).has_solid_surface() || (!base && mem.deploy_mode == DeployMode::Orbit);
    if !surface_ok {
        warn(ui, "This body has no solid surface.");
    }
    if ui.add_enabled(errs.is_empty() && surface_ok, egui::Button::new("🚀 Deploy")).clicked() {
        let d = editor.design.clone();
        let id = if base {
            world.deploy_base(d, mem.deploy_body, mem.lat, mem.lon)
        } else {
            let placement = match mem.deploy_mode {
                DeployMode::Surface => Placement::Surface { body: mem.deploy_body, lat_deg: mem.lat, lon_deg: mem.lon },
                DeployMode::Orbit => Placement::Orbit {
                    body: mem.deploy_body,
                    periapsis_km: mem.peri_km,
                    apoapsis_km: mem.apo_km.max(mem.peri_km),
                    inclination_deg: mem.inc_deg,
                    raan_deg: 0.0,
                    arg_periapsis_deg: 0.0,
                    true_anomaly_deg: 0.0,
                },
            };
            world.deploy_craft(d, placement)
        };
        vs.selected_object = Some(id);
        if base {
            vs.set_view(View::Base(id));
        } else {
            vs.follow = None;
            vs.set_view(View::Local(mem.deploy_body));
        }
        editor.status = format!("Deployed object #{id}");
    }
    if !editor.status.is_empty() {
        ui.label(egui::RichText::new(&editor.status).small());
    }
}

fn help_window(ctx: &egui::Context, vs: &mut ViewState, settings: &Settings) {
    let mut open = true;
    egui::Window::new("Help — controls & what you're looking at").open(&mut open).default_width(560.0).vscroll(true).show(ctx, |ui| {
        ui.label(egui::RichText::new("Camera").strong());
        let (orbit, pan) = if settings.mouse == MouseScheme::LeftOrbit { ("Left", "right") } else { ("Right", "middle") };
        ui.label(format!(
            "{orbit}-drag orbit · {pan}-drag pan · scroll zoom (it multiplies the distance, so it works from metres to AU). \
             Hold Shift for fine control, Alt for fast. The Navigate panel (bottom-left) has a zoom slider that spans the whole range. \
             Click a planet's name to go to it; click an object's name to select (and follow) it."
        ));
        ui.collapsing("All key bindings (change them in Settings)", |ui| {
            egui::Grid::new("help_keys").num_columns(2).striped(true).show(ui, |ui| {
                for a in Action::ALL {
                    ui.label(a.label());
                    ui.monospace(settings.key_label(a));
                    ui.end_row();
                }
            });
        });
        ui.label(egui::RichText::new("Views").strong());
        ui.label("Solar system: distances & sizes squashed (√) so it fits — switch to 'true scale' to see the real emptiness. \
                  Near a body: true scale, 1 unit = 1 km; craft trails (coloured) and predicted orbits (white). \
                  Base view: the base at true size in metres, lit by the real Sun position for that place and time.");
        ui.label(egui::RichText::new("Builder (Roblox-style)").strong());
        ui.label(
            "1. Add parts from the Toolbox: pick a category (Structure, Propulsion, Power…) and click a ready-made part. \
             'Place' decides where it goes: on top of, below or beside the selected part, or on the ground.\n\
             2. Click a part to select it, then drag the coloured handles: arrows move, stubs scale (opposite face stays), rings rotate. \
             Everything snaps to the grid.\n\
             3. Drop down rests a floating part on what's below; Mirror makes the matching part on the other side.\n\
             4. Properties edits the material (mass, strength) and function (tank, engine, habitat…). Warnings in Design summary have a 'select' button.\n\
             5. Save writes each design as designs/<name>.json; Deploy puts it into the simulation.",
        );
        ui.label(egui::RichText::new("Structure diagram").strong());
        ui.label(format!(
            "Press {} for a 2D drawing of the structure under test: each part coloured by its factor of safety (or load, bearing \
             pressure, UV life), orange load paths showing where weight goes, weight and ground-reaction arrows, and wall tension on \
             pressurised parts. Hover a part for its numbers; click to select it.",
            settings.key_label(Action::StructureDiagram)
        ));
        ui.label(egui::RichText::new("Trust levels").strong());
        ui.label("Every catalog value carries a badge: standard (defined/measured), handbook (typical datasheet), approx — verify, ASSUMPTION — edit. \
                  The structural numbers are first-order screening, not certification.");
        ui.label("Full explanation of every formula: docs/HOW-IT-WORKS.md");
    });
    if !open {
        vs.show_help = false;
    }
}

// ---------------------------------------------------------------------------
// Settings & navigation
// ---------------------------------------------------------------------------

use super::settings::{Action, MouseScheme, Settings, Windows};

/// Settings window: key bindings (click a key, then press the new one) and camera tuning.
pub fn settings_window(mut contexts: EguiContexts, mut settings: ResMut<Settings>, mut windows: ResMut<Windows>, mut msg: Local<String>) -> Result {
    if !windows.settings {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?.clone();
    let mut open = true;
    let before = settings.clone();
    egui::Window::new(format!("Settings  [{}]", settings.key_label(Action::Settings)))
        .id(egui::Id::new("settings"))
        .open(&mut open)
        .default_pos([420.0, 90.0])
        .default_size([520.0, 640.0])
        .vscroll(true)
        .show(&ctx, |ui| {
            ui.label(egui::RichText::new("Camera").strong());
            egui::Grid::new("cam_settings").num_columns(2).show(ui, |ui| {
                ui.label("Zoom speed");
                ui.add(egui::Slider::new(&mut settings.zoom_speed, 0.05..=10.0).logarithmic(true));
                ui.end_row();
                ui.label("Pan speed");
                ui.add(egui::Slider::new(&mut settings.pan_speed, 0.05..=10.0).logarithmic(true));
                ui.end_row();
                ui.label("Orbit speed");
                ui.add(egui::Slider::new(&mut settings.orbit_speed, 0.05..=10.0).logarithmic(true));
                ui.end_row();
                ui.label("Shift (fine) ×");
                ui.add(egui::Slider::new(&mut settings.fine_factor, 0.01..=1.0).logarithmic(true));
                ui.end_row();
                ui.label("Alt (fast) ×");
                ui.add(egui::Slider::new(&mut settings.fast_factor, 1.0..=50.0).logarithmic(true));
                ui.end_row();
                ui.label("Smoothness");
                ui.add(egui::Slider::new(&mut settings.smoothness, 0.0..=0.95));
                ui.end_row();
                ui.label("Mouse");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut settings.mouse, MouseScheme::LeftOrbit, "Left orbit · Right pan");
                    ui.selectable_value(&mut settings.mouse, MouseScheme::RightOrbit, "Right orbit · Middle pan (Roblox)");
                });
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut settings.invert_zoom, "Invert scroll zoom");
                ui.end_row();
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Key bindings").strong());
                ui.label(egui::RichText::new("click a key, then press the new one (hold Ctrl/Shift for a combo · Esc cancels)").small().weak());
            });
            let mut group = "";
            egui::Grid::new("binds").num_columns(3).striped(true).show(ui, |ui| {
                for a in Action::ALL {
                    if a.group() != group {
                        group = a.group();
                        ui.label(egui::RichText::new(group).strong().color(egui::Color32::from_rgb(255, 200, 80)));
                        ui.end_row();
                    }
                    ui.label(a.label());
                    let waiting = windows.rebinding == Some(a);
                    let text = if waiting { "press a key…".to_string() } else { settings.key_label(a) };
                    if ui.add(egui::Button::new(egui::RichText::new(text).monospace()).selected(waiting).min_size(egui::vec2(110.0, 0.0))).clicked() {
                        windows.rebinding = if waiting { None } else { Some(a) };
                    }
                    if ui.small_button("reset").clicked() {
                        settings.binds.remove(&a);
                        let d = Settings::default().bind(a);
                        settings.binds.insert(a, d);
                    }
                    ui.end_row();
                }
            });
            for (a, b) in settings.conflicts() {
                warn(ui, &format!("\"{}\" and \"{}\" share {}", a.label(), b.label(), settings.key_label(a)));
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Reset everything to defaults").clicked() {
                    *settings = Settings::default();
                }
                ui.label(egui::RichText::new(format!("saved automatically to {}", super::settings::settings_path().display())).small().weak());
            });
            if !msg.is_empty() {
                ui.label(egui::RichText::new(&*msg).small());
            }
        });
    if *settings != before {
        *msg = match settings.save() {
            Ok(()) => String::new(),
            Err(e) => format!("Could not save settings: {e}"),
        };
    }
    if !open {
        windows.settings = false;
        windows.rebinding = None;
    }
    Ok(())
}

/// Human-readable camera distance for the current view.
fn distance_text(view: View, scale: SolarScale, r: f32) -> String {
    let r = r as f64;
    match view {
        View::Builder | View::Base(_) => {
            if r < 1000.0 { format!("{r:.2} m") } else { format!("{:.2} km", r / 1000.0) }
        }
        View::Local(_) => {
            let m = r * 1000.0;
            if m < 1000.0 {
                format!("{m:.1} m")
            } else if r < 1.0e6 {
                format!("{r:.1} km")
            } else {
                format!("{:.3} AU", m / ad_astra::sim::units::AU)
            }
        }
        View::Solar => match scale {
            SolarScale::True => format!("{:.3} AU", r * 1.0e9 / ad_astra::sim::units::AU),
            SolarScale::Compressed => format!("{r:.1} display units (squashed scale)"),
        },
    }
}

/// Small always-on navigation panel: distance readout, log zoom slider, buttons.
#[allow(clippy::too_many_arguments)]
pub fn nav_window(
    mut contexts: EguiContexts,
    mut cam: Query<&mut bevy_panorbit_camera::PanOrbitCamera, With<super::MainCamera>>,
    mut vs: ResMut<ViewState>,
    mut windows: ResMut<Windows>,
    editor: Res<Editor>,
    world: Res<SimWorld>,
    settings: Res<Settings>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    let Ok(mut c) = cam.single_mut() else { return Ok(()) };
    let k = |a| settings.key_label(a);
    egui::Window::new("Navigate")
        .id(egui::Id::new("nav"))
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -8.0])
        .resizable(false)
        .collapsible(true)
        .default_open(true)
        .show(&ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Distance");
                ui.monospace(distance_text(vs.view, vs.solar_scale, c.target_radius));
            });
            // Log slider: one drag spans 1 cm → far beyond Neptune, in each view's units.
            let (lo, hi) = match vs.view {
                View::Builder | View::Base(_) => (0.05, 20_000.0),
                View::Local(_) => (0.001, 1.0e10),
                View::Solar => (0.5, 1.0e6),
            };
            let mut r = c.target_radius.clamp(lo, hi);
            if ui.add(egui::Slider::new(&mut r, lo..=hi).logarithmic(true).show_value(false).text("zoom")).changed() {
                c.target_radius = r;
            }
            ui.horizontal(|ui| {
                if ui.button("➕").on_hover_text(format!("zoom in ×2  (hold {})", k(Action::ZoomIn))).clicked() {
                    c.target_radius *= 0.5;
                }
                if ui.button("➖").on_hover_text(format!("zoom out ×2  (hold {})", k(Action::ZoomOut))).clicked() {
                    c.target_radius *= 2.0;
                }
                if ui.button("Focus").on_hover_text(format!("centre on the selection ({})", k(Action::FocusSelection))).clicked() {
                    super::settings::focus_selection(&mut vs, &editor, &world, &mut c);
                }
                if ui.button("Reset").on_hover_text(format!("default camera for this view ({})", k(Action::ResetView))).clicked() {
                    vs.reframe = true;
                }
                if ui.button("⚙").on_hover_text(format!("settings ({})", k(Action::Settings))).clicked() {
                    windows.settings = !windows.settings;
                }
                if ui.button("Diagram").on_hover_text(format!("structure diagram ({})", k(Action::StructureDiagram))).clicked() {
                    windows.diagram = !windows.diagram;
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Materials").on_hover_text(format!("view, create and edit materials ({})", k(Action::Materials))).clicked() {
                    windows.materials = !windows.materials;
                }
                if ui.button("Export / import").on_hover_text(format!("move materials, designs and the simulation between devices ({})", k(Action::ImportExport))).clicked() {
                    windows.transfer = !windows.transfer;
                }
            });
            ui.label(
                egui::RichText::new(format!(
                    "scroll zoom · {} drag orbit · {} drag pan · {}{}{}{} pan · {}/{} up/down · arrows orbit · Shift fine · Alt fast",
                    if settings.mouse == MouseScheme::LeftOrbit { "left" } else { "right" },
                    if settings.mouse == MouseScheme::LeftOrbit { "right" } else { "middle" },
                    k(Action::PanForward),
                    k(Action::PanLeft),
                    k(Action::PanBack),
                    k(Action::PanRight),
                    k(Action::PanUp),
                    k(Action::PanDown),
                ))
                .small()
                .weak(),
            );
        });
    Ok(())
}
