//! Structure diagram: a 2D engineering drawing of the structure under test.
//! Toggle it with the "Structure diagram" key (default G, rebindable in Settings).
//!
//! WHAT IS DRAWN
//!   * Every part as its true silhouette in the chosen projection (side / front / top).
//!     The silhouette is the convex hull of points sampled on the part's shape,
//!     transformed exactly like the 3D mesh (size → rotation → position).
//!   * Fill colour = the chosen check (factor of safety, load carried, bearing
//!     pressure on the ground, years until the UV limit).
//!   * Load paths (orange): where each part's weight goes — into the parts it rests
//!     on, or into the ground. Line width ∝ load carried.
//!   * Forces: weight (white, down, at the part's centre of mass) and the ground's
//!     normal force (green, up, at the contact). Arrow length ∝ √force so small and
//!     large forces both stay readable; the numbers are printed next to them.
//!   * Pressurised parts: arrows across the wall (cyan = wall in tension, red =
//!     net external pressure, i.e. compression/buckling risk).
//!
//! WHERE THE NUMBERS COME FROM: `ad_astra::sim::base::analyze` — the same report as
//! the base inspector's Structure tab. In the Builder, the design is tested at the
//! location chosen in this window (body, latitude, longitude) and re-tested
//! automatically whenever you change it.

use super::settings::{Action, Settings, Windows};
use super::{Editor, SimWorld, View, ViewState};
use ad_astra::sim::base::{BaseReport, PartReport, analyze};
use ad_astra::sim::bodies::{BodyId, body};
use ad_astra::sim::design::Design;
use ad_astra::sim::structure::{Part, Shape};
use ad_astra::sim::world::Object;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection2 {
    /// Looking along −Z: X to the right, Y up.
    Side,
    /// Looking along −X: −Z to the right, Y up.
    Front,
    /// Looking down: X to the right, −Z (north) up.
    Top,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    Safety,
    Load,
    Bearing,
    Uv,
}

#[derive(Resource)]
pub struct DiagramState {
    pub projection: Projection2,
    pub color: ColorMode,
    pub show_paths: bool,
    pub show_forces: bool,
    pub show_names: bool,
    pub show_pressure: bool,
    /// Where the Builder's design is tested.
    pub test_body: BodyId,
    pub test_lat: f64,
    pub test_lon: f64,
    /// Diagram zoom (1 = fit) and pan (screen points).
    pub zoom: f32,
    pub pan: egui::Vec2,
    cache: Option<(Design, BodyId, f64, f64, BaseReport)>,
    last_compute: f64,
}

impl Default for DiagramState {
    fn default() -> Self {
        DiagramState {
            projection: Projection2::Side,
            color: ColorMode::Safety,
            show_paths: true,
            show_forces: true,
            show_names: true,
            show_pressure: true,
            test_body: BodyId::Moon,
            test_lat: -89.4,
            test_lon: 0.0,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            cache: None,
            last_compute: f64::NEG_INFINITY,
        }
    }
}

// ---------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------

/// Points on the unit shape (1 m bounding box centred on the origin) — the same
/// conventions as the 3D meshes in retro.rs.
fn unit_points(shape: Shape) -> Vec<Vec3> {
    let ring = |y: f32, r: f32| (0..16).map(move |i| {
        let a = TAU * i as f32 / 16.0;
        Vec3::new(a.cos() * r, y, a.sin() * r)
    });
    let h = 0.5;
    match shape {
        Shape::Block => {
            let mut v = Vec::new();
            for x in [-h, h] {
                for y in [-h, h] {
                    for z in [-h, h] {
                        v.push(Vec3::new(x, y, z));
                    }
                }
            }
            v
        }
        Shape::Wedge => vec![
            Vec3::new(-h, -h, -h),
            Vec3::new(h, -h, -h),
            Vec3::new(h, -h, h),
            Vec3::new(-h, -h, h),
            Vec3::new(-h, h, -h),
            Vec3::new(h, h, -h),
        ],
        Shape::Cylinder => ring(-h, h).chain(ring(h, h)).collect(),
        Shape::Cone => ring(-h, h).chain(std::iter::once(Vec3::new(0.0, h, 0.0))).collect(),
        Shape::Sphere => {
            let mut v = Vec::new();
            for j in 0..=8 {
                let phi = -PI / 2.0 + PI * j as f32 / 8.0;
                v.extend(ring(phi.sin() * h, phi.cos() * h));
            }
            v
        }
        Shape::Dome => {
            let mut v = Vec::new();
            for j in 0..=6 {
                let phi = (PI / 2.0) * j as f32 / 6.0;
                v.extend(ring(-h + phi.sin(), phi.cos() * h));
            }
            v
        }
    }
}

/// (u, v, depth) for a builder-frame point. Larger depth = nearer the viewer.
fn project(p: Vec3, proj: Projection2) -> (egui::Vec2, f32) {
    match proj {
        Projection2::Side => (egui::vec2(p.x, p.y), p.z),
        Projection2::Front => (egui::vec2(-p.z, p.y), p.x),
        Projection2::Top => (egui::vec2(p.x, -p.z), p.y),
    }
}

/// Andrew's monotone-chain convex hull (counter-clockwise).
fn convex_hull(mut pts: Vec<egui::Vec2>) -> Vec<egui::Vec2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup_by(|a, b| (*a - *b).length_sq() < 1e-12);
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: egui::Vec2, a: egui::Vec2, b: egui::Vec2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut lower: Vec<egui::Vec2> = Vec::new();
    for p in &pts {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *p) <= 0.0 {
            lower.pop();
        }
        lower.push(*p);
    }
    let mut upper: Vec<egui::Vec2> = Vec::new();
    for p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *p) <= 0.0 {
            upper.pop();
        }
        upper.push(*p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn inside_convex(poly: &[egui::Pos2], p: egui::Pos2) -> bool {
    if poly.len() < 3 {
        return false;
    }
    // Screen space flips Y, so the hull winding is clockwise there: accept either sign.
    let mut sign = 0.0f32;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let c = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if c.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = c.signum();
        } else if c.signum() != sign {
            return false;
        }
    }
    true
}

/// A part's silhouette in diagram units (metres), its depth, and key points.
struct Silhouette {
    id: u32,
    hull: Vec<egui::Vec2>,
    depth: f32,
    centre: egui::Vec2,
    com: egui::Vec2,
    bottom: f32,
}

fn silhouette(p: &Part, proj: Projection2) -> Silhouette {
    let tf = super::parts::part_transform(p);
    let mut depth = 0.0;
    let pts: Vec<egui::Vec2> = unit_points(p.shape)
        .into_iter()
        .map(|u| {
            let (uv, d) = project(tf.transform_point(u), proj);
            depth += d;
            uv
        })
        .collect();
    let n = pts.len().max(1) as f32;
    let hull = convex_hull(pts);
    let (centre, _) = project(tf.translation, proj);
    let (com, _) = project(p.center_of_mass().as_vec3(), proj);
    let bottom = hull.iter().map(|v| v.y).fold(f32::INFINITY, f32::min);
    Silhouette { id: p.id, hull, depth: depth / n, centre, com, bottom }
}

// ---------------------------------------------------------------------------
// Colours
// ---------------------------------------------------------------------------

const GREY: egui::Color32 = egui::Color32::from_rgb(110, 110, 118);

fn fos_color(f: Option<f64>) -> egui::Color32 {
    match f {
        None => GREY,
        Some(f) if f < 1.0 => egui::Color32::from_rgb(220, 50, 50),
        Some(f) if f < 1.5 => egui::Color32::from_rgb(240, 140, 40),
        Some(f) if f < 2.0 => egui::Color32::from_rgb(230, 210, 60),
        Some(_) => egui::Color32::from_rgb(70, 190, 90),
    }
}

/// Blue → yellow → red ramp for 0..1.
fn ramp(x: f64) -> egui::Color32 {
    let x = x.clamp(0.0, 1.0) as f32;
    let (r, g, b) = if x < 0.5 {
        let t = x * 2.0;
        (40.0 + t * 200.0, 90.0 + t * 130.0, 200.0 - t * 150.0)
    } else {
        let t = (x - 0.5) * 2.0;
        (240.0, 220.0 - t * 170.0, 50.0)
    };
    egui::Color32::from_rgb(r as u8, g as u8, b as u8)
}

fn part_color(mode: ColorMode, r: &PartReport, max_load: f64, max_bearing: f64) -> egui::Color32 {
    match mode {
        ColorMode::Safety => fos_color(r.min_fos()),
        ColorMode::Load => ramp(r.carried_n / max_load.max(1e-9)),
        ColorMode::Bearing => {
            if r.on_ground {
                ramp(r.bearing_pa / max_bearing.max(1e-9))
            } else {
                GREY
            }
        }
        ColorMode::Uv => {
            if r.covered {
                egui::Color32::from_rgb(70, 70, 76)
            } else {
                match r.uv_years_to_limit {
                    None => GREY,
                    Some(y) if y < 1.0 => egui::Color32::from_rgb(220, 50, 50),
                    Some(y) if y < 5.0 => egui::Color32::from_rgb(240, 140, 40),
                    Some(y) if y < 15.0 => egui::Color32::from_rgb(230, 210, 60),
                    Some(_) => egui::Color32::from_rgb(70, 190, 90),
                }
            }
        }
    }
}

fn kn(n: f64) -> String {
    if n.abs() >= 1e6 {
        format!("{:.2} MN", n / 1e6)
    } else if n.abs() >= 1e3 {
        format!("{:.1} kN", n / 1e3)
    } else {
        format!("{:.0} N", n)
    }
}

/// A "nice" length for the scale bar: 1, 2 or 5 × 10ⁿ metres.
fn nice_length(max_m: f32) -> f32 {
    let p = 10f32.powf(max_m.max(1e-6).log10().floor());
    for k in [5.0, 2.0, 1.0] {
        if k * p <= max_m {
            return k * p;
        }
    }
    p
}

// ---------------------------------------------------------------------------
// Window
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn diagram_window(
    mut contexts: EguiContexts,
    mut windows: ResMut<Windows>,
    mut st: ResMut<DiagramState>,
    mut editor: ResMut<Editor>,
    vs: Res<ViewState>,
    world: Res<SimWorld>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
) -> Result {
    if !windows.diagram {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?.clone();

    // ---- which structure, and its report ----
    let deployed = match vs.view {
        View::Base(id) => Some(id),
        View::Builder => None,
        _ => vs.selected_object.filter(|id| matches!(world.get(*id), Some(Object::Base(_)))),
    };
    let (design, report, where_text, from_builder): (Design, BaseReport, String, bool) = match deployed.and_then(|id| world.get(id)) {
        Some(Object::Base(b)) => (
            b.design.clone(),
            b.report.clone(),
            format!("Deployed base on {} at {:.2}°, {:.2}°", body(b.body).name, b.lat_deg, b.lon_deg),
            false,
        ),
        _ => {
            let now = time.elapsed_secs_f64();
            let stale = match &st.cache {
                Some((d, b, la, lo, _)) => d != &editor.design || *b != st.test_body || *la != st.test_lat || *lo != st.test_lon,
                None => true,
            };
            // Re-test when the design or location changes, at most 5× per second
            // (dragging a handle changes the design every frame).
            if stale && now - st.last_compute > 0.2 {
                let rep = analyze(&editor.design, st.test_body, st.test_lat, st.test_lon, world.t);
                st.cache = Some((editor.design.clone(), st.test_body, st.test_lat, st.test_lon, rep));
                st.last_compute = now;
            }
            let (d, rep) = st.cache.as_ref().map(|c| (c.0.clone(), c.4.clone())).unwrap();
            (d.clone(), rep, format!("Builder design \"{}\" tested on {} at {:.2}°, {:.2}°", d.name, body(st.test_body).name, st.test_lat, st.test_lon), true)
        }
    };

    let mut open = true;
    let title = format!("Structure diagram  [{}]", settings.key_label(Action::StructureDiagram));
    egui::Window::new(title)
        .id(egui::Id::new("structure_diagram"))
        .open(&mut open)
        .default_size([820.0, 640.0])
        .default_pos([360.0, 110.0])
        .resizable(true)
        .show(&ctx, |ui| {
            controls(ui, &mut st, from_builder);
            ui.label(egui::RichText::new(&where_text).small().weak());
            draw(ui, &mut st, &design, &report, if from_builder { Some(&mut *editor) } else { None });
        });
    if !open {
        windows.diagram = false;
    }
    Ok(())
}

fn controls(ui: &mut egui::Ui, st: &mut DiagramState, from_builder: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.label("View:");
        for (p, n) in [(Projection2::Side, "Side"), (Projection2::Front, "Front"), (Projection2::Top, "Top")] {
            if ui.selectable_value(&mut st.projection, p, n).clicked() {
                st.zoom = 1.0;
                st.pan = egui::Vec2::ZERO;
            }
        }
        ui.separator();
        ui.label("Colour by:");
        egui::ComboBox::from_id_salt("diag_color")
            .selected_text(match st.color {
                ColorMode::Safety => "Factor of safety",
                ColorMode::Load => "Load carried",
                ColorMode::Bearing => "Ground bearing pressure",
                ColorMode::Uv => "UV life",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut st.color, ColorMode::Safety, "Factor of safety");
                ui.selectable_value(&mut st.color, ColorMode::Load, "Load carried");
                ui.selectable_value(&mut st.color, ColorMode::Bearing, "Ground bearing pressure");
                ui.selectable_value(&mut st.color, ColorMode::Uv, "UV life");
            });
        ui.separator();
        ui.checkbox(&mut st.show_paths, "load paths");
        ui.checkbox(&mut st.show_forces, "forces");
        ui.checkbox(&mut st.show_pressure, "pressure");
        ui.checkbox(&mut st.show_names, "names");
        if ui.button("Fit").on_hover_text("Reset diagram zoom & pan").clicked() {
            st.zoom = 1.0;
            st.pan = egui::Vec2::ZERO;
        }
    });
    if from_builder {
        ui.horizontal(|ui| {
            ui.label("Test on:");
            egui::ComboBox::from_id_salt("diag_body").selected_text(body(st.test_body).name).show_ui(ui, |ui| {
                for id in BodyId::ALL {
                    if body(id).has_solid_surface() {
                        ui.selectable_value(&mut st.test_body, id, body(id).name);
                    }
                }
            });
            ui.add(egui::DragValue::new(&mut st.test_lat).range(-90.0..=90.0).speed(0.1).prefix("lat ").suffix("°"));
            ui.add(egui::DragValue::new(&mut st.test_lon).range(-180.0..=180.0).speed(0.1).prefix("lon ").suffix("°"));
        });
    }
}

fn draw(ui: &mut egui::Ui, st: &mut DiagramState, design: &Design, report: &BaseReport, mut editor: Option<&mut Editor>) {
    let reports: HashMap<u32, &PartReport> = report.parts.iter().map(|r| (r.id, r)).collect();
    let mut sil: Vec<Silhouette> = design.parts.iter().map(|p| silhouette(p, st.projection)).collect();
    sil.sort_by(|a, b| a.depth.total_cmp(&b.depth)); // far → near
    let by_id: HashMap<u32, usize> = sil.iter().enumerate().map(|(i, s)| (s.id, i)).collect();

    // Legend & summary on the right, canvas on the left.
    let avail = ui.available_size();
    let legend_w = 210.0;
    let (canvas_rect, resp) = ui.allocate_exact_size(egui::vec2((avail.x - legend_w - 8.0).max(200.0), avail.y.max(260.0)), egui::Sense::click_and_drag());
    let painter = ui.painter_at(canvas_rect);
    painter.rect_filled(canvas_rect, 0.0, egui::Color32::from_rgb(18, 20, 26));

    // ---- fit transform: metres → screen points ----
    let (mut lo, mut hi) = (egui::vec2(f32::INFINITY, f32::INFINITY), egui::vec2(f32::NEG_INFINITY, f32::NEG_INFINITY));
    for s in &sil {
        for v in &s.hull {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
    }
    if st.projection != Projection2::Top {
        lo.y = lo.y.min(0.0); // always show the ground line
    }
    if !lo.x.is_finite() {
        lo = egui::vec2(-5.0, -1.0);
        hi = egui::vec2(5.0, 5.0);
    }
    let span = (hi - lo).max(egui::vec2(1.0, 1.0));
    let fit = ((canvas_rect.width() - 80.0) / span.x).min((canvas_rect.height() - 80.0) / span.y).max(1e-3);

    // Zoom (scroll, around the pointer) and pan (drag). Shift = fine, Alt = fast.
    if resp.hovered() {
        let (scroll, mods) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers));
        if scroll != 0.0 {
            let k = if mods.shift { 0.2 } else if mods.alt { 4.0 } else { 1.0 };
            let old = st.zoom;
            st.zoom = (st.zoom * (scroll * 0.003 * k).exp()).clamp(0.05, 400.0);
            if let Some(ptr) = resp.hover_pos() {
                // keep the point under the pointer still while zooming
                let c = canvas_rect.center() + st.pan;
                st.pan += (ptr - c) * (1.0 - st.zoom / old);
            }
        }
    }
    if resp.dragged() {
        st.pan += resp.drag_delta();
    }
    let scale = fit * st.zoom;
    let mid = (lo + hi) / 2.0;
    let origin = canvas_rect.center() + st.pan;
    let to_screen = |v: egui::Vec2| egui::pos2(origin.x + (v.x - mid.x) * scale, origin.y - (v.y - mid.y) * scale);

    // ---- ground ----
    if st.projection != Projection2::Top {
        let gy = to_screen(egui::vec2(0.0, 0.0)).y;
        if gy > canvas_rect.top() && gy < canvas_rect.bottom() + 20.0 {
            let ground = egui::Color32::from_rgb(120, 100, 80);
            painter.line_segment([egui::pos2(canvas_rect.left(), gy), egui::pos2(canvas_rect.right(), gy)], egui::Stroke::new(2.0, ground));
            let mut x = canvas_rect.left();
            while x < canvas_rect.right() {
                painter.line_segment([egui::pos2(x, gy + 1.0), egui::pos2(x - 8.0, gy + 9.0)], egui::Stroke::new(1.0, ground));
                x += 12.0;
            }
        }
    }

    // ---- parts ----
    let max_load = report.parts.iter().map(|r| r.carried_n).fold(0.0, f64::max);
    let max_bearing = report.parts.iter().map(|r| r.bearing_pa).fold(0.0, f64::max);
    let max_w = report.parts.iter().map(|r| r.weight_n.max(r.ground_normal_n)).fold(1.0, f64::max);
    let selected = editor.as_ref().and_then(|e| e.selected);
    let mut screen_polys: Vec<(u32, Vec<egui::Pos2>)> = Vec::new();
    for s in &sil {
        let poly: Vec<egui::Pos2> = s.hull.iter().map(|v| to_screen(*v)).collect();
        let r = reports.get(&s.id);
        let fill = r.map_or(GREY, |r| part_color(st.color, r, max_load, max_bearing)).gamma_multiply(0.85);
        let (stroke_w, stroke_c) = if selected == Some(s.id) { (2.5, egui::Color32::from_rgb(255, 230, 60)) } else { (1.0, egui::Color32::from_gray(15)) };
        painter.add(egui::Shape::convex_polygon(poly.clone(), fill, egui::Stroke::new(stroke_w, stroke_c)));
        if r.is_some_and(|r| r.unsupported) {
            let mut closed = poly.clone();
            closed.push(poly[0]);
            painter.extend(egui::Shape::dashed_line(&closed, egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 60, 220)), 6.0, 4.0));
        }
        screen_polys.push((s.id, poly));
    }

    // Which part is under the pointer (topmost first) — used for labels and the tooltip.
    let hovered = resp.hover_pos().and_then(|p| screen_polys.iter().rev().find(|(_, poly)| inside_convex(poly, p)).map(|(id, _)| *id));
    // Only label parts wide enough on screen, plus the hovered/selected one, so
    // dense clusters stay readable (zoom in to see their labels).
    let wide: std::collections::HashSet<u32> = screen_polys
        .iter()
        .filter(|(id, poly)| {
            let (a, b) = poly.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
            b - a > 70.0 || Some(*id) == hovered || Some(*id) == selected
        })
        .map(|(id, _)| *id)
        .collect();

    // ---- pressure arrows across the wall ----
    if st.show_pressure {
        for s in &sil {
            let Some(pr) = reports.get(&s.id).and_then(|r| r.pressure.as_ref()) else { continue };
            let tension = pr.net_pa >= 0.0;
            let col = if tension { egui::Color32::from_rgb(80, 220, 255) } else { egui::Color32::from_rgb(255, 80, 80) };
            let c = to_screen(s.centre);
            let step = (s.hull.len() / 8).max(1);
            for v in s.hull.iter().step_by(step) {
                let edge = to_screen(*v);
                let dir = (edge - c).normalized();
                let len = 10.0;
                // tension: inside pushes out (arrow points outward); compression: inward
                let (from, vec) = if tension { (edge - dir * len, dir * len) } else { (edge + dir * len, -dir * len) };
                painter.arrow(from, vec, egui::Stroke::new(1.5, col));
            }
        }
    }

    // ---- load paths ----
    let font = egui::FontId::monospace(11.0);
    if st.show_paths {
        let orange = egui::Color32::from_rgb(255, 150, 40);
        for s in &sil {
            let Some(r) = reports.get(&s.id) else { continue };
            let w = 1.0 + 5.0 * (r.carried_n / max_load.max(1e-9)) as f32;
            let from = to_screen(s.centre);
            for sup in &r.supported_by {
                if let Some(&j) = by_id.get(sup) {
                    let to = to_screen(sil[j].centre);
                    if (to - from).length() > 4.0 {
                        painter.arrow(from, (to - from) * 0.92, egui::Stroke::new(w, orange));
                    }
                }
            }
            if r.on_ground && st.projection != Projection2::Top {
                let to = to_screen(egui::vec2(s.centre.x, 0.0));
                if (to - from).length() > 4.0 {
                    painter.arrow(from, (to - from) * 0.95, egui::Stroke::new(w, orange));
                }
            }
        }
    }

    // ---- forces: weight down at CoM, ground normal up at the contact ----
    if st.show_forces && st.projection != Projection2::Top {
        let max_len = (canvas_rect.height() * 0.18).max(30.0);
        let len = |f: f64| (max_len * (f / max_w).sqrt() as f32).max(8.0);
        for s in &sil {
            let Some(r) = reports.get(&s.id) else { continue };
            let com = to_screen(s.com);
            let l = len(r.weight_n);
            painter.arrow(com, egui::vec2(0.0, l), egui::Stroke::new(2.0, egui::Color32::WHITE));
            if wide.contains(&s.id) {
                painter.text(com + egui::vec2(4.0, l * 0.5), egui::Align2::LEFT_CENTER, format!("W {}", kn(r.weight_n)), font.clone(), egui::Color32::from_gray(220));
            }
            if r.ground_normal_n > 0.0 {
                let base = to_screen(egui::vec2(s.centre.x, s.bottom));
                let l = len(r.ground_normal_n);
                painter.arrow(base + egui::vec2(0.0, l), egui::vec2(0.0, -l), egui::Stroke::new(2.5, egui::Color32::from_rgb(90, 230, 110)));
                if wide.contains(&s.id) {
                    painter.text(base + egui::vec2(5.0, l * 0.7), egui::Align2::LEFT_CENTER, format!("N {}", kn(r.ground_normal_n)), font.clone(), egui::Color32::from_rgb(120, 240, 140));
                }
            }
        }
    }

    // ---- names ----
    if st.show_names {
        for s in &sil {
            let name = design.part(s.id).map(|p| p.name.as_str()).unwrap_or("?");
            let size_px = s.hull.iter().map(|v| to_screen(*v)).fold(egui::Rect::NOTHING, |r, p| r.union(egui::Rect::from_min_max(p, p)));
            if size_px.width() > 40.0 || wide.contains(&s.id) {
                painter.text(to_screen(s.centre) - egui::vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(11.0), egui::Color32::from_gray(235));
            }
        }
    }

    // ---- scale bar ----
    let bar_m = nice_length(120.0 / scale);
    let bar_px = bar_m * scale;
    let y = canvas_rect.bottom() - 18.0;
    let x0 = canvas_rect.left() + 16.0;
    painter.line_segment([egui::pos2(x0, y), egui::pos2(x0 + bar_px, y)], egui::Stroke::new(2.0, egui::Color32::WHITE));
    for x in [x0, x0 + bar_px] {
        painter.line_segment([egui::pos2(x, y - 4.0), egui::pos2(x, y + 4.0)], egui::Stroke::new(2.0, egui::Color32::WHITE));
    }
    let unit = if bar_m >= 1.0 { format!("{bar_m} m") } else { format!("{:.0} cm", bar_m * 100.0) };
    painter.text(egui::pos2(x0 + bar_px + 6.0, y), egui::Align2::LEFT_CENTER, unit, font.clone(), egui::Color32::WHITE);
    let axes = match st.projection {
        Projection2::Side => "side view: → +X   ↑ up",
        Projection2::Front => "front view: → −Z   ↑ up",
        Projection2::Top => "top view: → +X   ↑ north (−Z)",
    };
    painter.text(egui::pos2(canvas_rect.right() - 8.0, canvas_rect.bottom() - 10.0), egui::Align2::RIGHT_BOTTOM, axes, font.clone(), egui::Color32::GRAY);
    painter.text(egui::pos2(canvas_rect.left() + 8.0, canvas_rect.top() + 6.0), egui::Align2::LEFT_TOP, "scroll = zoom (Shift fine, Alt fast) · drag = pan · click = select", font, egui::Color32::GRAY);

    // ---- hover & click ----
    if resp.clicked() {
        if let Some(e) = editor.as_deref_mut() {
            e.selected = hovered;
        }
    }
    if let Some(r) = hovered.and_then(|id| reports.get(&id)) {
        resp.on_hover_ui_at_pointer(|ui| part_tooltip(ui, r));
    }

    // ---- legend & totals ----
    let legend_rect = egui::Rect::from_min_size(canvas_rect.right_top() + egui::vec2(8.0, 0.0), egui::vec2(legend_w, canvas_rect.height()));
    let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(legend_rect));
    legend(&mut lui, st.color, report, max_load, max_bearing);
}

fn swatch(ui: &mut egui::Ui, c: egui::Color32, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        ui.painter().rect_filled(r, 2.0, c);
        ui.label(egui::RichText::new(text).small());
    });
}

fn legend(ui: &mut egui::Ui, mode: ColorMode, rep: &BaseReport, max_load: f64, max_bearing: f64) {
    ui.label(egui::RichText::new("Legend").strong());
    match mode {
        ColorMode::Safety => {
            ui.label(egui::RichText::new("Smallest factor of safety of any check (strength or buckling). Below 1 = predicted failure.").small().weak());
            swatch(ui, fos_color(Some(3.0)), "≥ 2  comfortable");
            swatch(ui, fos_color(Some(1.7)), "1.5 – 2  thin margin");
            swatch(ui, fos_color(Some(1.2)), "1 – 1.5  marginal");
            swatch(ui, fos_color(Some(0.5)), "< 1  fails");
            swatch(ui, GREY, "no stress check applies");
        }
        ColorMode::Load => {
            ui.label(egui::RichText::new("Vertical load the part carries (its weight + everything resting on it).").small().weak());
            swatch(ui, ramp(0.0), "0");
            swatch(ui, ramp(0.5), &kn(max_load / 2.0));
            swatch(ui, ramp(1.0), &kn(max_load));
        }
        ColorMode::Bearing => {
            ui.label(egui::RichText::new("Pressure the part puts on the ground = ground normal force ÷ footprint.").small().weak());
            swatch(ui, ramp(0.0), "0 kPa");
            swatch(ui, ramp(1.0), &format!("{:.1} kPa", max_bearing / 1000.0));
            swatch(ui, GREY, "not on the ground");
        }
        ColorMode::Uv => {
            ui.label(egui::RichText::new("Years until the material's (ASSUMED) UV dose limit; covered parts are shaded.").small().weak());
            swatch(ui, egui::Color32::from_rgb(70, 190, 90), "> 15 years");
            swatch(ui, egui::Color32::from_rgb(230, 210, 60), "5 – 15");
            swatch(ui, egui::Color32::from_rgb(240, 140, 40), "1 – 5");
            swatch(ui, egui::Color32::from_rgb(220, 50, 50), "< 1 year");
            swatch(ui, egui::Color32::from_rgb(70, 70, 76), "covered");
            swatch(ui, GREY, "not UV-limited");
        }
    }
    ui.separator();
    swatch(ui, egui::Color32::from_rgb(255, 150, 40), "load path (width ∝ load)");
    swatch(ui, egui::Color32::WHITE, "weight W");
    swatch(ui, egui::Color32::from_rgb(90, 230, 110), "ground normal N");
    swatch(ui, egui::Color32::from_rgb(80, 220, 255), "wall in tension");
    swatch(ui, egui::Color32::from_rgb(255, 80, 80), "net outside pressure");
    swatch(ui, egui::Color32::from_rgb(255, 60, 220), "unsupported (dashed)");
    ui.separator();
    ui.label(egui::RichText::new("Totals").strong());
    ui.monospace(format!("g     {:.3} m/s²", rep.gravity));
    ui.monospace(format!("ΣW    {}", kn(rep.total_weight_n)));
    ui.monospace(format!("ΣN    {}", kn(rep.total_ground_normal_n)));
    let bal = rep.total_ground_normal_n - rep.total_weight_n;
    let ok = bal.abs() <= rep.total_weight_n.abs() * 1e-6 + 1e-6;
    ui.label(egui::RichText::new(if ok { "ΣN = ΣW ✔ (equilibrium)" } else { "ΣN ≠ ΣW: some weight is not reaching the ground" }).small().color(if ok {
        egui::Color32::from_rgb(120, 220, 120)
    } else {
        egui::Color32::from_rgb(255, 170, 60)
    }));
    let worst = rep.parts.iter().filter_map(|r| r.min_fos().map(|f| (f, &r.name))).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((f, n)) = worst {
        ui.label(egui::RichText::new(format!("Weakest: {n} (FoS {f:.2})")).small());
    }
    let floating = rep.parts.iter().filter(|r| r.unsupported).count();
    if floating > 0 {
        ui.label(egui::RichText::new(format!("{floating} part(s) unsupported")).small().color(egui::Color32::from_rgb(255, 60, 220)));
    }
}

fn part_tooltip(ui: &mut egui::Ui, r: &PartReport) {
    ui.label(egui::RichText::new(&r.name).strong());
    ui.label(r.material);
    ui.monospace(format!("weight        {}", kn(r.weight_n)));
    ui.monospace(format!("carries       {}", kn(r.carried_n)));
    if r.on_ground {
        ui.monospace(format!("ground normal {}", kn(r.ground_normal_n)));
        ui.monospace(format!("bearing       {:.2} kPa", r.bearing_pa / 1000.0));
    }
    if let Some(p) = &r.pressure {
        ui.monospace(format!("Δp            {:.1} kPa", p.net_pa / 1000.0));
        ui.monospace(format!("σ hoop / 2nd  {:.1} / {:.1} MPa", p.stress1_pa / 1e6, p.stress2_pa / 1e6));
        ui.monospace(format!("wall tension  {:.1} kN/m", p.tension_n_per_m / 1000.0));
        ui.monospace(format!("FoS strength  {:.2}", p.fos_strength));
        if let Some(f) = p.fos_buckling {
            ui.monospace(format!("FoS buckling  {f:.2}"));
        }
    }
    if let Some(c) = &r.compression {
        ui.monospace(format!("compression   {:.3} MPa", c.stress_pa / 1e6));
        if c.fos_strength.is_finite() {
            ui.monospace(format!("FoS crush     {:.1}", c.fos_strength));
        }
        if let Some(f) = c.fos_buckling {
            ui.monospace(format!("FoS Euler     {f:.1}"));
        }
    }
    if let Some(y) = r.uv_years_to_limit {
        ui.monospace(format!("UV life       {y:.1} years"));
    }
    for f in &r.flags {
        ui.label(egui::RichText::new(format!("⚠ {f}")).small().color(egui::Color32::from_rgb(255, 170, 60)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hull_of_square_with_interior_point() {
        let pts = vec![egui::vec2(0.0, 0.0), egui::vec2(1.0, 0.0), egui::vec2(1.0, 1.0), egui::vec2(0.0, 1.0), egui::vec2(0.5, 0.5)];
        assert_eq!(convex_hull(pts).len(), 4);
    }

    #[test]
    fn block_silhouette_matches_its_size() {
        let mut p = Part::new(1, Shape::Block);
        p.size = [4.0, 2.0, 3.0];
        p.position = [10.0, 1.0, 0.0];
        let s = silhouette(&p, Projection2::Side);
        let (lo, hi) = s.hull.iter().fold((egui::vec2(f32::MAX, f32::MAX), egui::vec2(f32::MIN, f32::MIN)), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!((lo.x - 8.0).abs() < 1e-4 && (hi.x - 12.0).abs() < 1e-4);
        assert!((lo.y - 0.0).abs() < 1e-4 && (hi.y - 2.0).abs() < 1e-4);
        assert!(s.bottom.abs() < 1e-4);
    }

    #[test]
    fn point_in_polygon() {
        let sq = vec![egui::pos2(0.0, 0.0), egui::pos2(10.0, 0.0), egui::pos2(10.0, 10.0), egui::pos2(0.0, 10.0)];
        assert!(inside_convex(&sq, egui::pos2(5.0, 5.0)));
        assert!(!inside_convex(&sq, egui::pos2(15.0, 5.0)));
    }

    #[test]
    fn nice_lengths() {
        assert_eq!(nice_length(7.3), 5.0);
        assert_eq!(nice_length(0.3), 0.2);
        assert_eq!(nice_length(150.0), 100.0);
    }
}
