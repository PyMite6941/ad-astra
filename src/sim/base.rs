//! Bases: a part-built structure sitting on a body's surface.
//!
//! Two layers:
//!   1. `analyze(...)` — a static engineering report: gravity, weight, ground normal
//!      forces, pressure-vessel stresses (tension), compression & buckling,
//!      material temperature/UV integrity, power budget, oxygen plan, farm plan.
//!   2. `BaseSim` — a time-stepped simulation of the life-support loop: power
//!      generation & battery, crew breathing, plants, electrolysis, Sabatier,
//!      MOXIE, ice mining, ilmenite reduction, CO₂ scrubbing, leaks, cabin gas.
//!
//! STRUCTURAL FORMULAS (thin-wall membrane theory, first-order screening only):
//!   Δp            = p_inside − p_outside − p_overburden     (p_overburden = weight above ÷ roof area)
//!   cylinder      σ_hoop = Δp·r/t,  σ_axial = Δp·r/(2t),   wall tension N = Δp·r  [N/m]
//!   sphere/dome   σ = Δp·r/(2t),                           N = Δp·r/2
//!   cone          σ_hoop = Δp·r/(t·cos α)  (α = half-angle at the base)
//!   flat box wall σ ≈ 0.75·Δp·b²/t²  (Roark: long simply-supported plate, b = short side)
//!   von Mises     σ_vm = √(σ₁² − σ₁σ₂ + σ₂²)
//!   buckling under net external pressure (classical × knock-down factor, ASSUMED):
//!     sphere      p_cr = 0.2 · 2E/√(3(1−ν²)) · (t/r)²
//!     long cyl.   p_cr = 0.5 · E/(4(1−ν²)) · (t/r)³
//!   columns       σ = load / section area;  Euler P_cr = π²·E·I / (2L)²  (base fixed, top free)
//! These are NOT a substitute for FEA: joints, openings, fatigue, thermal
//! cycling and impacts are not modelled. The UI says so next to the numbers.

use super::bio;
use super::bodies::{BodyId, body};
use super::planner::{Effects, Needs, PlanOption};
use super::design::Design;
use super::environment::{surface_gravity_at, surface_sun};
use super::farm::{self, CropMix, CropRates};
use super::life_support::{self as ls, O2Objective, O2Path, O2Plan, ProcessStep};
use super::power::{self, Battery, constant_sources_w};
use super::resources::{Inventory, Limit, Resource, Store};
use super::structure::{Fill, Part, PartFunction, Shape, load_paths};
use super::units::{R_GAS, SECONDS_PER_DAY, SECONDS_PER_YEAR, molar};
use std::collections::VecDeque;
use std::f64::consts::PI;

/// Ground contact tolerance for the load-path solver, m.
pub const CONTACT_TOL: f64 = 0.05;
/// ASSUMED target crew diet, kcal per crew-member per day (BVAD range ≈ 2,000–3,000).
pub const KCAL_PER_CREW_DAY: f64 = 2_500.0;
/// ppCO₂ warning level, Pa (≈ 4 mmHg, the order of NASA-STD-3001 long-duration limits).
pub const PPCO2_WARN_PA: f64 = 530.0;
/// ppO₂ below this is hypoxic, Pa (≈ 16 kPa).
pub const PPO2_MIN_PA: f64 = 16_000.0;
const CABIN_TEMP_K: f64 = 295.0;

// ============================================================================
// Static analysis
// ============================================================================

#[derive(Clone, Debug, Default)]
pub struct PressureReport {
    pub inside_pa: f64,
    pub outside_pa: f64,
    pub overburden_pa: f64,
    pub net_pa: f64,
    pub radius_m: f64,
    pub thickness_m: f64,
    pub stress1_pa: f64,
    pub stress2_pa: f64,
    pub von_mises_pa: f64,
    /// Wall membrane tension per metre of wall, N/m (positive = tension).
    pub tension_n_per_m: f64,
    pub fos_strength: f64,
    pub buckling_pa: Option<f64>,
    pub fos_buckling: Option<f64>,
    pub model: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct CompressionReport {
    pub load_n: f64,
    pub section_m2: f64,
    pub stress_pa: f64,
    pub fos_strength: f64,
    pub euler_n: Option<f64>,
    pub fos_buckling: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct PartReport {
    pub id: u32,
    pub name: String,
    pub material: &'static str,
    pub mass_kg: f64,
    pub weight_n: f64,
    pub carried_n: f64,
    pub ground_normal_n: f64,
    pub bearing_pa: f64,
    pub unsupported: bool,
    /// Parts this one rests on (its load goes into them), from `load_paths`.
    pub supported_by: Vec<u32>,
    /// Rests directly on the ground plane.
    pub on_ground: bool,
    pub covered: bool,
    pub pressure: Option<PressureReport>,
    pub compression: Option<CompressionReport>,
    pub uv_mj_m2_per_year: f64,
    pub uv_years_to_limit: Option<f64>,
    pub flags: Vec<String>,
}

impl PartReport {
    /// The smallest factor of safety from any check on this part (strength or
    /// buckling, pressure or compression). None = no check applies (e.g. a
    /// solid block carrying nothing). Below 1 means the check predicts failure.
    pub fn min_fos(&self) -> Option<f64> {
        let mut v: Vec<f64> = Vec::new();
        if let Some(p) = &self.pressure {
            v.push(p.fos_strength);
            v.extend(p.fos_buckling);
        }
        if let Some(c) = &self.compression {
            v.push(c.fos_strength);
            v.extend(c.fos_buckling);
        }
        v.into_iter().filter(|x| x.is_finite()).reduce(f64::min)
    }
}

#[derive(Clone, Debug, Default)]
pub struct PowerReport {
    pub solar_day_h: f64,
    pub avg_kw: f64,
    pub peak_kw: f64,
    pub min_kw: f64,
    pub constant_kw: f64,
    pub daylight_fraction: f64,
    pub base_load_kw: f64,
    pub battery_kwh: f64,
    /// Longest stretch in the sampled day where generation < base load, h.
    pub longest_deficit_h: f64,
    pub battery_covers_deficit: bool,
    /// (hour of solar day, kW) for plotting.
    pub curve: Vec<(f64, f64)>,
}

#[derive(Clone, Debug, Default)]
pub struct FarmReport {
    /// (part name, crop name, area m², rates per m²)
    pub plots: Vec<(String, &'static str, f64, CropRates)>,
    pub edible_kg_day: f64,
    pub kcal_day: f64,
    pub kcal_needed: f64,
    pub o2_kg_day: f64,
    pub co2_kg_day: f64,
    pub water_consumed_kg_day: f64,
    pub led_kwh_day: f64,
    pub optimal_mix: Option<CropMix>,
}

#[derive(Clone, Debug, Default)]
pub struct O2Report {
    pub demand_kg_day: f64,
    pub paths: Vec<O2Path>,
    pub plan: Option<O2Plan>,
    pub plants_kg_day: f64,
}

#[derive(Clone, Debug, Default)]
pub struct BaseReport {
    /// Inputs for the life-support planner (planner.rs). The UI solves it live,
    /// so the user can change the needs without re-analysing.
    pub plan_options: Vec<PlanOption>,
    pub plan_needs: Needs,
    pub gravity: f64,
    pub total_mass_kg: f64,
    pub total_weight_n: f64,
    pub total_ground_normal_n: f64,
    pub pressurised_volume_m3: f64,
    pub crew: u32,
    pub parts: Vec<PartReport>,
    pub power: PowerReport,
    pub farm: FarmReport,
    pub o2: O2Report,
    pub warnings: Vec<String>,
}

/// Plain thin-wall membrane analysis for a pressurised part.
pub fn pressure_analysis(p: &Part, inside_pa: f64, outside_pa: f64, overburden_pa: f64) -> Option<PressureReport> {
    let t = p.wall_thickness()?;
    let m = p.material();
    let [sx, sy, sz] = p.size;
    let net = inside_pa - outside_pa - overburden_pa;
    let nu_term = 1.0 - m.poisson * m.poisson;
    let (r, s1, s2, tension, buckling, model) = match p.shape {
        Shape::Cylinder => {
            let r = sx.max(sz) / 2.0;
            let pcr = 0.5 * m.youngs_modulus / (4.0 * nu_term) * (t / r).powi(3);
            (r, net * r / t, net * r / (2.0 * t), net * r, Some(pcr), "thin-wall cylinder")
        }
        Shape::Sphere | Shape::Dome => {
            let r = sx.max(sz).max(if p.shape == Shape::Dome { 2.0 * sy } else { sy }) / 2.0;
            let pcr = 0.2 * 2.0 * m.youngs_modulus / (3.0 * nu_term).sqrt() * (t / r).powi(2);
            (r, net * r / (2.0 * t), net * r / (2.0 * t), net * r / 2.0, Some(pcr), "thin-wall sphere/dome")
        }
        Shape::Cone => {
            let r = sx.max(sz) / 2.0;
            let alpha = (r / sy).atan();
            let hoop = net * r / (t * alpha.cos());
            (r, hoop, hoop / 2.0, net * r / alpha.cos(), None, "thin-wall cone (base)")
        }
        Shape::Block | Shape::Wedge => {
            let mut dims = [sx, sy, sz];
            dims.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let b = dims[1]; // short side of the biggest face
            let s = 0.75 * net * b * b / (t * t);
            (b / 2.0, s, s * m.poisson, net * b / 2.0, None, "flat plate bending (Roark)")
        }
    };
    let vm = (s1 * s1 - s1 * s2 + s2 * s2).sqrt();
    let allow = if net >= 0.0 {
        if m.brittle { m.ultimate_strength } else { m.yield_strength }
    } else {
        m.compressive_strength
    };
    let (fos_b, buck) = if net < 0.0 {
        (buckling.map(|pcr| pcr / -net), buckling)
    } else {
        (None, None)
    };
    Some(PressureReport {
        inside_pa,
        outside_pa,
        overburden_pa,
        net_pa: net,
        radius_m: r,
        thickness_m: t,
        stress1_pa: s1,
        stress2_pa: s2,
        von_mises_pa: vm,
        tension_n_per_m: tension,
        fos_strength: if vm > 0.0 { allow / vm } else { f64::INFINITY },
        buckling_pa: buck,
        fos_buckling: fos_b,
        model,
    })
}

/// Section area that carries vertical load, m², and its smallest second moment of area, m⁴.
fn column_section(p: &Part) -> (f64, Option<f64>) {
    let [sx, _, sz] = p.size;
    let (a, b) = (sx / 2.0, sz / 2.0);
    match (p.shape, p.fill) {
        (Shape::Block, Fill::Solid) => (sx * sz, Some((sx * sz.powi(3)).min(sz * sx.powi(3)) / 12.0)),
        (Shape::Cylinder, Fill::Solid) => (PI * a * b, Some(PI * a * b.powi(3).min(a.powi(3) * b / 1.0) / 4.0)),
        (Shape::Block, Fill::Shell { thickness_m: t }) => {
            let i1 = t * sx * sx * (sx / 6.0 + sz / 2.0);
            let i2 = t * sz * sz * (sz / 6.0 + sx / 2.0);
            (2.0 * (sx + sz) * t, Some(i1.min(i2)))
        }
        (Shape::Cylinder, Fill::Shell { thickness_m: t }) => {
            let r = a.min(b);
            (2.0 * PI * r * t, Some(PI * r.powi(3) * t))
        }
        (_, Fill::Solid) => (p.footprint_area().max(1e-6), None),
        (_, Fill::Shell { thickness_m: t }) => (PI * (a + b) * t, None),
    }
}

pub fn analyze(design: &Design, body_id: BodyId, lat_deg: f64, lon_deg: f64, t: f64) -> BaseReport {
    let b = body(body_id);
    let lat = lat_deg.to_radians();
    let lon = lon_deg.to_radians();
    let g = surface_gravity_at(body_id, lat);
    let outside = b.atmosphere.map_or(0.0, |a| a.surface_pressure_pa);
    let loads = load_paths(&design.parts, g, CONTACT_TOL);
    let mut rep = BaseReport { gravity: g, crew: design.crew(), ..Default::default() };

    // Average UV on an exposed sun-facing surface over one solar day.
    let day = power::solar_day_s(body_id);
    let samples = 96;
    let mut uv_sum = 0.0;
    for k in 0..samples {
        uv_sum += surface_sun(body_id, lat, lon, t + day * k as f64 / samples as f64).uv_direct_normal;
    }
    let uv_avg = uv_sum / samples as f64;

    for (p, l) in design.parts.iter().zip(&loads) {
        let m = p.material();
        let bb = p.aabb();
        let roof_area = ((bb.max.x - bb.min.x) * (bb.max.z - bb.min.z)).max(1e-6);
        let from_above = (l.carried_n - l.own_weight_n).max(0.0);
        let covered = from_above > 0.0;
        let mut pr = PartReport {
            id: p.id,
            name: p.name.clone(),
            material: m.name,
            mass_kg: p.mass(),
            weight_n: l.own_weight_n,
            carried_n: l.carried_n,
            ground_normal_n: l.ground_normal_n,
            bearing_pa: if l.on_ground { l.ground_normal_n / roof_area } else { 0.0 },
            unsupported: l.unsupported,
            supported_by: l.supported_by.clone(),
            on_ground: l.on_ground,
            covered,
            ..Default::default()
        };
        if l.unsupported {
            pr.flags.push("Floating: not resting on the ground or another part (set Anchored if it is held by something not modelled).".into());
        }
        if let PartFunction::Habitat { pressure_kpa, .. } = p.function {
            rep.pressurised_volume_m3 += p.interior_volume();
            pr.pressure = pressure_analysis(p, pressure_kpa * 1000.0, outside, from_above / roof_area);
            if let Some(ps) = &pr.pressure {
                if ps.fos_strength < 2.0 {
                    pr.flags.push(format!("Wall stress factor of safety {:.2} < 2.0 (typical crewed pressure-vessel requirement).", ps.fos_strength));
                }
                if let Some(fb) = ps.fos_buckling {
                    if fb < 1.5 {
                        pr.flags.push(format!("Net CRUSHING load: buckling margin {fb:.2} < 1.5 — the shielding is heavier than the air pressure can hold up."));
                    }
                }
                if ps.net_pa < 0.0 && m.compressive_strength <= 0.0 {
                    pr.flags.push("Tension-only material under net external pressure: the membrane would collapse.".into());
                }
            }
        } else {
            let (area, inertia) = column_section(p);
            let height = bb.max.y - bb.min.y;
            let stress = l.carried_n / area;
            let euler = inertia.map(|i| PI * PI * m.youngs_modulus * i / (2.0 * height).powi(2));
            let c = CompressionReport {
                load_n: l.carried_n,
                section_m2: area,
                stress_pa: stress,
                fos_strength: if stress > 0.0 { m.compressive_strength / stress } else { f64::INFINITY },
                euler_n: euler,
                fos_buckling: euler.map(|e| e / l.carried_n.max(1e-9)),
            };
            if covered && c.fos_strength < 2.0 {
                pr.flags.push(format!("Compression factor of safety {:.2} < 2.0.", c.fos_strength));
            }
            if covered && c.fos_buckling.is_some_and(|f| f < 2.0) {
                pr.flags.push("Column buckling margin < 2.0 (Euler, cantilever).".into());
            }
            pr.compression = Some(c);
        }
        let (tmin, tmax) = b.surface_temp_k;
        if tmin < m.min_temp_k || tmax > m.max_temp_k {
            pr.flags.push(format!(
                "Environment {:.0}–{:.0} K exceeds {} service range {:.0}–{:.0} K (needs thermal control/insulation).",
                tmin, tmax, m.name, m.min_temp_k, m.max_temp_k
            ));
        }
        pr.uv_mj_m2_per_year = if covered { 0.0 } else { uv_avg * SECONDS_PER_YEAR / 1e6 };
        if let Some(limit) = m.uv_limit_mj_m2 {
            if pr.uv_mj_m2_per_year > 0.0 {
                let years = limit / pr.uv_mj_m2_per_year;
                pr.uv_years_to_limit = Some(years);
                if years < 10.0 {
                    pr.flags.push(format!("UV: reaches the assumed {limit:.0} MJ/m² damage dose in {years:.1} years — cover or coat it."));
                }
            }
        }
        rep.total_mass_kg += pr.mass_kg;
        rep.total_weight_n += pr.weight_n;
        rep.total_ground_normal_n += pr.ground_normal_n;
        rep.parts.push(pr);
    }

    rep.power = power_report(design, body_id, lat, lon, t);
    rep.farm = farm_report(design);
    rep.o2 = o2_report(design, body_id, &rep.power, &rep.farm);
    (rep.plan_options, rep.plan_needs) = planner_inputs(design, &rep.power, &rep.o2);
    if rep.crew > 0 && rep.pressurised_volume_m3 <= 0.0 {
        rep.warnings.push("Crew but no pressurised Habitat volume.".into());
    }
    if rep.power.longest_deficit_h > 0.0 && !rep.power.battery_covers_deficit {
        rep.warnings.push(format!(
            "Power: base load exceeds generation for {:.1} h of each solar day and the batteries can't cover it.",
            rep.power.longest_deficit_h
        ));
    }
    if let Some(plan) = &rep.o2.plan {
        if !plan.meets_demand {
            rep.warnings.push("Oxygen: installed equipment cannot meet crew demand even at full capacity.".into());
        } else if !plan.within_power {
            rep.warnings.push("Oxygen: meeting demand needs more average power than is available.".into());
        }
    } else if rep.crew > 0 && rep.o2.paths.is_empty() {
        rep.warnings.push("Oxygen: no oxygen-producing equipment — the crew live off stored O₂.".into());
    }
    rep
}

fn power_report(design: &Design, body_id: BodyId, lat: f64, lon: f64, t: f64) -> PowerReport {
    let day = power::solar_day_s(body_id);
    let n = 144;
    let constant = constant_sources_w(&design.parts);
    let load = design.power_load_w;
    let mut curve = Vec::with_capacity(n);
    let (mut sum, mut lit) = (0.0, 0);
    let (mut run, mut longest) = (0usize, 0usize);
    for k in 0..n {
        let tk = t + day * k as f64 / n as f64;
        let sun = surface_sun(body_id, lat, lon, tk);
        let solar: f64 = design
            .parts
            .iter()
            .map(|p| match p.function {
                PartFunction::SolarPanel { efficiency, mount, degradation_per_year } => {
                    power::panel_on_surface(p.panel_area(), efficiency, mount, degradation_per_year, 0.0, &sun)
                }
                _ => 0.0,
            })
            .sum();
        let w = solar + constant;
        if sun.elevation_rad > 0.0 {
            lit += 1;
        }
        if w < load {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
        sum += w;
        curve.push((24.0 * k as f64 / n as f64 * (day / SECONDS_PER_DAY), w / 1000.0));
    }
    let batt = Battery::from_parts(&design.parts);
    let deficit_h = longest as f64 * day / n as f64 / 3600.0;
    let usable_kwh = batt.capacity_j * (1.0 - batt.min_soc) / 3.6e6;
    let deficit_kwh = (load - constant).max(0.0) / 1000.0 * deficit_h;
    PowerReport {
        solar_day_h: day / 3600.0,
        avg_kw: sum / n as f64 / 1000.0,
        peak_kw: curve.iter().map(|c| c.1).fold(0.0, f64::max),
        min_kw: curve.iter().map(|c| c.1).fold(f64::INFINITY, f64::min),
        constant_kw: constant / 1000.0,
        daylight_fraction: lit as f64 / n as f64,
        base_load_kw: load / 1000.0,
        battery_kwh: batt.capacity_j / 3.6e6,
        longest_deficit_h: deficit_h,
        battery_covers_deficit: usable_kwh >= deficit_kwh,
        curve,
    }
}

fn farm_report(design: &Design) -> FarmReport {
    let mut r = FarmReport { kcal_needed: design.crew() as f64 * KCAL_PER_CREW_DAY, ..Default::default() };
    let mut efficacy = 2.7;
    for p in &design.parts {
        if let PartFunction::Farm { crop, led_efficacy_umol_per_j } = &p.function {
            if let Some(c) = farm::crop(crop) {
                let area = p.footprint_area();
                let rates = farm::rates_per_m2(c, *led_efficacy_umol_per_j);
                r.edible_kg_day += rates.edible_kg_day * area;
                r.kcal_day += rates.kcal_day * area;
                r.o2_kg_day += rates.o2_kg_day * area;
                r.co2_kg_day += rates.co2_kg_day * area;
                r.water_consumed_kg_day += rates.water_consumed_kg_day * area;
                r.led_kwh_day += rates.led_kwh_day * area;
                r.plots.push((p.name.clone(), c.name, area, rates));
                efficacy = *led_efficacy_umol_per_j;
            }
        }
    }
    if r.kcal_needed > 0.0 {
        r.optimal_mix = farm::optimise_crop_mix(r.kcal_needed, 1e6, efficacy);
    }
    r
}

fn o2_report(design: &Design, body_id: BodyId, power: &PowerReport, farm: &FarmReport) -> O2Report {
    let b = body(body_id);
    let co2_air = b.atmosphere.is_some_and(|a| a.co2_rich);
    let solid = b.has_solid_surface();
    let crew = design.crew() as f64;
    let mut paths = Vec::new();
    let mut elec_cap = 0.0;
    let mut elec_kwh = 0.0;
    for p in &design.parts {
        if let PartFunction::Electrolyzer { kg_o2_per_day, kwh_per_kg_o2 } = p.function {
            elec_cap += kg_o2_per_day;
            elec_kwh = kwh_per_kg_o2;
        }
    }
    // Sabatier recovers water from crew CO₂ using the electrolyser's H₂: with plenty
    // of CO₂, each kg O₂ made gives 0.126 kg H₂ → 0.126/0.183 kg CO₂ → water back.
    let has_sabatier = design.parts.iter().any(|p| matches!(p.function, PartFunction::Sabatier { .. }));
    let recovered = if has_sabatier { ls::h2_per_o2() / ls::sabatier_h2_per_co2() * ls::sabatier_h2o_per_co2() } else { 0.0 };
    for p in &design.parts {
        match p.function {
            PartFunction::Moxie { kg_o2_per_day, kwh_per_kg_o2 } if co2_air => paths.push(O2Path {
                name: format!("{} (CO₂ from the air)", p.name),
                kwh_per_kg: kwh_per_kg_o2,
                water_per_kg: 0.0,
                regolith_per_kg: 0.0,
                max_kg_day: kg_o2_per_day,
            }),
            PartFunction::IceMiner { kg_regolith_per_day, water_fraction, kwh_per_kg_water } if solid && elec_cap > 0.0 => {
                let water_day = kg_regolith_per_day * water_fraction;
                paths.push(O2Path {
                    name: format!("{} → electrolysis", p.name),
                    kwh_per_kg: kwh_per_kg_water * ls::h2o_per_o2() + elec_kwh,
                    water_per_kg: 0.0,
                    regolith_per_kg: ls::h2o_per_o2() / water_fraction,
                    max_kg_day: (water_day / ls::h2o_per_o2()).min(elec_cap),
                })
            }
            PartFunction::IlmeniteReactor { kg_regolith_per_day, ilmenite_fraction, conversion, kwh_per_kg_regolith } if solid && elec_cap > 0.0 => {
                let o_per_reg = ilmenite_fraction * conversion * ls::ilmenite_o_per_kg();
                if o_per_reg > 0.0 {
                    paths.push(O2Path {
                        name: format!("{} → electrolysis", p.name),
                        kwh_per_kg: kwh_per_kg_regolith / o_per_reg + elec_kwh,
                        water_per_kg: 0.0,
                        regolith_per_kg: 1.0 / o_per_reg,
                        max_kg_day: (kg_regolith_per_day * o_per_reg).min(elec_cap),
                    })
                }
            }
            _ => {}
        }
    }
    // Algae: all their energy is LED light; the O₂ comes from water bound into biomass.
    for p in &design.parts {
        if let Some(r) = algae_rates(&p.function) {
            let area = p.footprint_area();
            if r.o2_kg_day > 0.0 && area > 0.0 {
                paths.push(O2Path {
                    name: format!("{} (algae)", p.name),
                    kwh_per_kg: bio::algae_kwh_per_kg_o2(&r),
                    water_per_kg: bio::water_per_o2(),
                    regolith_per_kg: 0.0,
                    max_kg_day: r.o2_kg_day * area,
                });
            }
        }
    }
    if elec_cap > 0.0 {
        paths.push(O2Path {
            name: if has_sabatier { "Electrolysis of stored water (+ Sabatier recovery)".into() } else { "Electrolysis of stored water".into() },
            kwh_per_kg: elec_kwh,
            water_per_kg: ls::h2o_per_o2() - recovered,
            regolith_per_kg: 0.0,
            max_kg_day: elec_cap,
        });
    }
    let leak_o2 = cabin_initial(design).o2_kg * ls::LEAK_FRACTION_PER_DAY;
    let demand = (crew * ls::CREW_O2_KG_DAY + leak_o2 - farm.o2_kg_day).max(0.0);
    let budget = (power.avg_kw - power.base_load_kw - farm.led_kwh_day / 24.0).max(0.0);
    let plan = ls::optimise_o2(&paths, demand, budget, O2Objective::MinPower, 0.05);
    O2Report { demand_kg_day: demand, paths, plan, plants_kg_day: farm.o2_kg_day }
}

/// Per-m² algae rates for a photobioreactor part, or None for any other part.
pub fn algae_rates(f: &PartFunction) -> Option<bio::AlgaeRates> {
    match *f {
        PartFunction::Photobioreactor { ppfd, photoperiod_h, led_efficacy_umol_per_j, photons_per_o2, absorbed_fraction } => {
            Some(bio::algae_rates_per_m2(ppfd, photoperiod_h, led_efficacy_umol_per_j, photons_per_o2, absorbed_fraction))
        }
        _ => None,
    }
}

/// Builds the planner's options from what the design has, plus every crop and
/// algae as "could be built" options, and the crew's needs.
fn planner_inputs(design: &Design, power: &PowerReport, o2: &O2Report) -> (Vec<PlanOption>, Needs) {
    let mut opts = Vec::new();
    // Machine O₂ paths (already worked out per kg O₂ by o2_report), except algae,
    // which is added below per m² so it can also count its CO₂ removal.
    for p in o2.paths.iter().filter(|p| !p.name.ends_with("(algae)")) {
        opts.push(PlanOption {
            name: p.name.clone(),
            unit: "kg O₂/day",
            per_unit: Effects { o2_kg: 1.0, water_kg: p.water_per_kg, power_kw: p.kwh_per_kg / 24.0, regolith_kg: p.regolith_per_kg, ..Default::default() },
            max_units: p.max_kg_day,
            installed: true,
        });
    }
    for p in &design.parts {
        if let PartFunction::CO2Scrubber { kg_co2_per_day, kwh_per_kg_co2 } = p.function {
            opts.push(PlanOption {
                name: p.name.clone(),
                unit: "kg CO₂/day",
                per_unit: Effects { co2_removed_kg: 1.0, power_kw: kwh_per_kg_co2 / 24.0, ..Default::default() },
                max_units: kg_co2_per_day,
                installed: true,
            });
        }
    }
    // With a waste bioreactor, bacteria turn the degradable part of the crop
    // residue back into CO₂ (using O₂), so crops' net gas exchange shrinks.
    let recycle = design.parts.iter().find_map(|p| match p.function {
        PartFunction::WasteBioreactor { degradable_fraction, .. } => Some(degradable_fraction.clamp(0.0, 1.0)),
        _ => None,
    });
    let mut efficacy = 2.7;
    for p in &design.parts {
        if let PartFunction::Farm { led_efficacy_umol_per_j, .. } = p.function {
            efficacy = led_efficacy_umol_per_j;
        }
    }
    let installed_crops: Vec<&str> = design
        .parts
        .iter()
        .filter_map(|p| match &p.function {
            PartFunction::Farm { crop, .. } => Some(crop.as_str()),
            _ => None,
        })
        .collect();
    for c in farm::CROPS {
        let r = farm::rates_per_m2(c, efficacy);
        let back = recycle.unwrap_or(0.0) * r.inedible_dry_kg_day / bio::CH2O; // mol CH₂O oxidised per m²
        opts.push(PlanOption {
            name: format!("{} (crop)", c.name),
            unit: "m²",
            per_unit: Effects {
                o2_kg: r.o2_kg_day - back * molar::O2,
                co2_removed_kg: r.co2_kg_day - back * molar::CO2,
                kcal: r.kcal_day,
                water_kg: r.water_consumed_kg_day,
                power_kw: r.led_kwh_day / 24.0,
                area_m2: 1.0,
                ..Default::default()
            },
            max_units: f64::INFINITY,
            installed: installed_crops.contains(&c.id),
        });
    }
    // Algae: the design's own reactor settings, or the defaults if it has none.
    let pbr = design.parts.iter().find_map(|p| algae_rates(&p.function));
    let installed_algae = pbr.is_some();
    let r = pbr.unwrap_or_else(|| {
        bio::algae_rates_per_m2(bio::DEFAULT_PPFD, bio::DEFAULT_PHOTOPERIOD_H, efficacy, bio::DEFAULT_PHOTONS_PER_O2, bio::DEFAULT_ABSORBED)
    });
    opts.push(PlanOption {
        name: "Algae photobioreactor".into(),
        unit: "m²",
        per_unit: Effects {
            o2_kg: r.o2_kg_day,
            co2_removed_kg: r.co2_kg_day,
            kcal: r.kcal_day,
            water_kg: r.water_kg_day,
            power_kw: r.led_kwh_day / 24.0,
            area_m2: 1.0,
            ..Default::default()
        },
        max_units: f64::INFINITY,
        installed: installed_algae,
    });
    let crew = design.crew() as f64;
    let leak_o2 = cabin_initial(design).o2_kg * ls::LEAK_FRACTION_PER_DAY;
    let grow_area: f64 = design
        .parts
        .iter()
        .filter(|p| matches!(p.function, PartFunction::Farm { .. } | PartFunction::Photobioreactor { .. }))
        .map(|p| p.footprint_area())
        .sum();
    let needs = Needs {
        o2_kg_day: crew * ls::CREW_O2_KG_DAY + leak_o2,
        co2_kg_day: crew * ls::CREW_CO2_KG_DAY,
        kcal_day: 0.0, // the UI sets how much food to grow
        max_area_m2: grow_area,
        power_budget_kw: (power.avg_kw - power.base_load_kw).max(0.0),
    };
    (opts, needs)
}

// ============================================================================
// Time-stepped simulation
// ============================================================================

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Cabin {
    pub volume_m3: f64,
    pub o2_kg: f64,
    pub n2_kg: f64,
    pub co2_kg: f64,
    pub temp_k: f64,
    pub target_pa: f64,
    pub o2_fraction: f64,
}

impl Cabin {
    fn partial(&self, kg: f64, molar_mass: f64) -> f64 {
        if self.volume_m3 <= 0.0 { 0.0 } else { kg / molar_mass * R_GAS * self.temp_k / self.volume_m3 }
    }
    /// Partial pressures from the ideal-gas law p = (m/M)·R·T/V, Pa.
    pub fn pp_o2(&self) -> f64 {
        self.partial(self.o2_kg, molar::O2)
    }
    pub fn pp_co2(&self) -> f64 {
        self.partial(self.co2_kg, molar::CO2)
    }
    pub fn pressure(&self) -> f64 {
        self.pp_o2() + self.pp_co2() + self.partial(self.n2_kg, molar::N2)
    }
    fn mass_for_pp(&self, pp: f64, molar_mass: f64) -> f64 {
        pp * self.volume_m3 / (R_GAS * self.temp_k) * molar_mass
    }
}

/// Cabin filled to its design pressure and O₂ fraction (by moles).
pub fn cabin_initial(design: &Design) -> Cabin {
    let mut volume = 0.0;
    let mut p_weighted = 0.0;
    for p in &design.parts {
        if let PartFunction::Habitat { pressure_kpa, .. } = p.function {
            volume += p.interior_volume();
            p_weighted += pressure_kpa * 1000.0 * p.interior_volume();
        }
    }
    let target = if volume > 0.0 { p_weighted / volume } else { 0.0 };
    let mut c = Cabin { volume_m3: volume, temp_k: CABIN_TEMP_K, target_pa: target, o2_fraction: design.cabin_o2_fraction, ..Default::default() };
    c.o2_kg = c.mass_for_pp(target * design.cabin_o2_fraction, molar::O2);
    c.n2_kg = c.mass_for_pp(target * (1.0 - design.cabin_o2_fraction), molar::N2);
    c
}

#[derive(Clone, Debug, Default)]
pub struct HistoryPoint {
    pub t: f64,
    pub soc: f64,
    pub gen_kw: f64,
    pub pp_o2_kpa: f64,
    pub pp_co2_kpa: f64,
    pub o2_tank_kg: f64,
    pub water_kg: f64,
    pub food_kg: f64,
}

#[derive(Clone, Debug, Default)]
pub struct StepReport {
    /// Length of the step these numbers describe, s.
    pub dt: f64,
    pub sun_elevation_deg: f64,
    pub generation_w: f64,
    pub demand_w: f64,
    pub unmet_w: f64,
    pub wasted_w: f64,
    pub processes: Vec<ProcessStep>,
    pub farm_lit: bool,
    pub crew_short: Vec<Resource>,
}

/// Saved state of a base (see [`BaseSim::snapshot`]).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BaseSnapshot {
    pub name: String,
    pub design: Design,
    pub body: BodyId,
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub inventory: Inventory,
    pub cabin: Cabin,
    pub battery_energy_j: f64,
    pub uv_dose_j_m2: f64,
    pub age_s: f64,
    #[serde(default)]
    pub events: Vec<(f64, String)>,
}

#[derive(Clone, Debug)]
pub struct BaseSim {
    pub id: u32,
    pub name: String,
    pub design: Design,
    pub body: BodyId,
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub inventory: Inventory,
    pub cabin: Cabin,
    pub battery: Battery,
    pub age_s: f64,
    pub last: StepReport,
    pub history: VecDeque<HistoryPoint>,
    history_timer: f64,
    pub uv_dose_j_m2: f64,
    pub report: BaseReport,
    pub events: Vec<(f64, String)>,
}

impl BaseSim {
    pub fn new(id: u32, name: &str, design: Design, body_id: BodyId, lat_deg: f64, lon_deg: f64, t: f64) -> BaseSim {
        let mut inventory = Inventory::default();
        for p in &design.parts {
            if let PartFunction::Tank { resource, capacity_kg, min_kg, initial_kg } = p.function {
                inventory.add_store(Store::new(resource, initial_kg, min_kg, capacity_kg));
            }
        }
        // A waste bioreactor comes with a feed bin holding a week of its capacity
        // (ASSUMPTION), unless the design has its own biomass tank.
        let feed: f64 = design
            .parts
            .iter()
            .map(|p| match p.function {
                PartFunction::WasteBioreactor { kg_per_day, .. } => kg_per_day,
                _ => 0.0,
            })
            .sum();
        if feed > 0.0 && inventory.get(Resource::Biomass).is_none() {
            inventory.add_store(Store::new(Resource::Biomass, 0.0, 0.0, feed * 7.0));
        }
        let report = analyze(&design, body_id, lat_deg, lon_deg, t);
        BaseSim {
            id,
            name: name.into(),
            cabin: cabin_initial(&design),
            battery: Battery::from_parts(&design.parts),
            design,
            body: body_id,
            lat_deg,
            lon_deg,
            inventory,
            age_s: 0.0,
            last: StepReport::default(),
            history: VecDeque::new(),
            history_timer: f64::INFINITY,
            uv_dose_j_m2: 0.0,
            report,
            events: vec![(t, format!("Base established on {} at {lat_deg:.2}°, {lon_deg:.2}°", body(body_id).name))],
        }
    }

    pub fn reanalyze(&mut self, t: f64) {
        self.report = analyze(&self.design, self.body, self.lat_deg, self.lon_deg, t);
    }

    /// Everything needed to continue this base on another machine. The analysis
    /// report and charts are recomputed / restarted, not stored.
    pub fn snapshot(&self) -> BaseSnapshot {
        BaseSnapshot {
            name: self.name.clone(),
            design: self.design.clone(),
            body: self.body,
            lat_deg: self.lat_deg,
            lon_deg: self.lon_deg,
            inventory: self.inventory.clone(),
            cabin: self.cabin.clone(),
            battery_energy_j: self.battery.energy_j,
            uv_dose_j_m2: self.uv_dose_j_m2,
            age_s: self.age_s,
            events: self.events.clone(),
        }
    }

    pub fn from_snapshot(id: u32, s: BaseSnapshot, t: f64) -> BaseSim {
        let mut b = BaseSim::new(id, &s.name, s.design, s.body, s.lat_deg, s.lon_deg, t);
        b.events = s.events;
        // Restore amounts store by store, clamped to what this design can hold.
        for saved in &s.inventory.stores {
            if let Some(st) = b.inventory.stores.iter_mut().find(|x| x.resource == saved.resource) {
                st.amount_kg = saved.amount_kg.clamp(0.0, st.max_kg);
            }
        }
        b.cabin = s.cabin;
        b.battery.energy_j = s.battery_energy_j.clamp(0.0, b.battery.capacity_j);
        b.uv_dose_j_m2 = s.uv_dose_j_m2;
        b.age_s = s.age_s;
        b.events.push((t, "Imported from another device".into()));
        b
    }

    pub fn step(&mut self, t0: f64, dt: f64) {
        let mut t = t0;
        let end = t0 + dt;
        while t < end - 1e-9 {
            let h = (end - t).min(600.0);
            self.substep(t, h);
            t += h;
        }
    }

    fn log(&mut self, t: f64, msg: String) {
        if self.events.last().is_none_or(|e| e.1 != msg) {
            self.events.push((t, msg));
            if self.events.len() > 200 {
                self.events.remove(0);
            }
        }
    }

    fn substep(&mut self, t: f64, h: f64) {
        let b = body(self.body);
        let (lat, lon) = (self.lat_deg.to_radians(), self.lon_deg.to_radians());
        let sun = surface_sun(self.body, lat, lon, t);
        let co2_air = b.atmosphere.is_some_and(|a| a.co2_rich);
        let solid = b.has_solid_surface();

        // 1. Generation.
        let mut gen_w = constant_sources_w(&self.design.parts);
        for p in &self.design.parts {
            if let PartFunction::SolarPanel { efficiency, mount, degradation_per_year } = p.function {
                gen_w += power::panel_on_surface(p.panel_area(), efficiency, mount, degradation_per_year, self.age_s, &sun);
            }
        }
        let mut budget = gen_w + self.battery.max_discharge_w(h);
        let mut used = 0.0;
        let mut demand = 0.0;
        let draw = |want: f64, budget: &mut f64| -> f64 {
            let got = want.min(*budget).max(0.0);
            *budget -= got;
            got
        };

        // 2. Base housekeeping load first.
        let base_load = self.design.power_load_w;
        demand += base_load;
        used += draw(base_load, &mut budget);

        // 3. Crew metabolism (cabin gas + stores).
        let crew = self.design.crew() as f64;
        let mut short = Vec::new();
        if crew > 0.0 {
            let need_o2 = crew * ls::CREW_O2_KG_DAY * h / SECONDS_PER_DAY;
            let o2 = need_o2.min(self.cabin.o2_kg);
            self.cabin.o2_kg -= o2;
            self.cabin.co2_kg += crew * ls::CREW_CO2_KG_DAY * h / SECONDS_PER_DAY;
            for (r, rate) in [(Resource::Water, ls::CREW_WATER_KG_DAY), (Resource::Food, ls::CREW_FOOD_KG_DAY)] {
                let need = crew * rate * h / SECONDS_PER_DAY;
                if self.inventory.take(r, need, h) < need * 0.999 {
                    short.push(r);
                }
            }
        }

        // 4. Farms: lights on for the crop photoperiod each 24 h; plants trade CO₂ for O₂ while lit.
        let mut farm_lit = false;
        let farms: Vec<(f64, &'static farm::Crop, f64)> = self
            .design
            .parts
            .iter()
            .filter_map(|p| match &p.function {
                PartFunction::Farm { crop, led_efficacy_umol_per_j } => farm::crop(crop).map(|c| (p.footprint_area(), c, *led_efficacy_umol_per_j)),
                _ => None,
            })
            .collect();
        for (area, c, eff) in farms {
            let lit = t.rem_euclid(SECONDS_PER_DAY) < c.photoperiod_h * 3600.0;
            if !lit {
                continue;
            }
            let rates = farm::rates_per_m2(c, eff);
            let want = rates.led_w_while_lit * area;
            demand += want;
            let got = draw(want, &mut budget);
            used += got;
            let frac = if want > 0.0 { got / want } else { 0.0 };
            if frac > 0.0 {
                farm_lit = true;
            }
            // Daily gas exchange happens during the lit hours.
            let scale = frac * area * h / (c.photoperiod_h * 3600.0);
            let co2 = (rates.co2_kg_day * scale).min(self.cabin.co2_kg);
            let k = if rates.co2_kg_day > 0.0 { co2 / (rates.co2_kg_day * scale).max(1e-30) } else { 0.0 };
            self.cabin.co2_kg -= co2;
            self.cabin.o2_kg += rates.o2_kg_day * scale * k;
            self.inventory.take(Resource::Water, rates.water_consumed_kg_day * scale * k, h);
            // Crop residue goes to the biomass bin, if there is one (else it is discarded).
            if self.inventory.get(Resource::Biomass).is_some() {
                self.inventory.put(Resource::Biomass, rates.inedible_dry_kg_day * scale * k, h);
            }
        }

        // 5. Processes, in priority order (scrub CO₂ first, then make O₂, then ISRU).
        let mut steps = Vec::new();
        let parts = self.design.parts.clone();
        for p in &parts {
            let run = |inv: &mut Inventory, budget: &mut f64, cabin: &mut Cabin| -> Option<ProcessStep> {
                match p.function {
                    PartFunction::CO2Scrubber { kg_co2_per_day, kwh_per_kg_co2 } => {
                        let rated = kg_co2_per_day * h / SECONDS_PER_DAY;
                        let want_kg = rated.min(cabin.co2_kg);
                        let want_w = want_kg * kwh_per_kg_co2 * 3.6e6 / h;
                        let got_w = want_w.min(*budget);
                        *budget -= got_w;
                        let kg = if want_w > 0.0 { want_kg * got_w / want_w } else { want_kg };
                        let stored = if inv.get(Resource::CarbonDioxide).is_some() { inv.put(Resource::CarbonDioxide, kg, h) } else { kg };
                        cabin.co2_kg -= stored;
                        let limit = if rated <= 0.0 {
                            Limit::Off
                        } else if got_w < want_w - 1e-9 {
                            Limit::Power
                        } else if stored < kg - 1e-12 {
                            Limit::OutputFull(Resource::CarbonDioxide)
                        } else if want_kg < rated {
                            Limit::Idle
                        } else {
                            Limit::Capacity
                        };
                        Some(ProcessStep { name: p.name.clone(), product_kg: stored, product: Resource::CarbonDioxide, power_w: got_w, utilisation: if rated > 0.0 { stored / rated } else { 0.0 }, limit })
                    }
                    PartFunction::IceMiner { kg_regolith_per_day, water_fraction, kwh_per_kg_water } => {
                        Some(ls::ice_mining(inv, kg_regolith_per_day, water_fraction, kwh_per_kg_water, *budget, solid, h))
                    }
                    PartFunction::IlmeniteReactor { kg_regolith_per_day, ilmenite_fraction, conversion, kwh_per_kg_regolith } => {
                        Some(ls::ilmenite(inv, kg_regolith_per_day, ilmenite_fraction, conversion, kwh_per_kg_regolith, *budget, solid, h))
                    }
                    PartFunction::Electrolyzer { kg_o2_per_day, kwh_per_kg_o2 } => Some(ls::electrolysis(inv, kg_o2_per_day, kwh_per_kg_o2, *budget, h)),
                    PartFunction::Sabatier { kg_co2_per_day, kwh_per_kg_co2 } => Some(ls::sabatier(inv, kg_co2_per_day, kwh_per_kg_co2, *budget, h)),
                    PartFunction::Moxie { kg_o2_per_day, kwh_per_kg_o2 } => Some(ls::moxie(inv, kg_o2_per_day, kwh_per_kg_o2, *budget, co2_air, h)),
                    PartFunction::Photobioreactor { photoperiod_h, .. } => {
                        let rates = algae_rates(&p.function)?;
                        let lit = t.rem_euclid(SECONDS_PER_DAY) < photoperiod_h * 3600.0;
                        let (co2, o2) = (&mut cabin.co2_kg, &mut cabin.o2_kg);
                        Some(bio::photobioreactor(inv, co2, o2, &rates, p.footprint_area(), lit, *budget, h))
                    }
                    PartFunction::WasteBioreactor { kg_per_day, degradable_fraction, kwh_per_kg } => {
                        let (o2, co2) = (&mut cabin.o2_kg, &mut cabin.co2_kg);
                        Some(bio::decompose(inv, o2, co2, kg_per_day, degradable_fraction, kwh_per_kg, *budget, h))
                    }
                    _ => None,
                }
            };
            if let Some(mut s) = run(&mut self.inventory, &mut budget, &mut self.cabin) {
                // ls:: functions report power but don't touch our budget; subtract here.
                if !matches!(p.function, PartFunction::CO2Scrubber { .. }) {
                    budget -= s.power_w;
                }
                s.name = format!("{} — {}", p.name, s.name);
                used += s.power_w;
                demand += s.power_w.max(0.0);
                steps.push(s);
            }
        }

        // 6. Keep the cabin O₂ / N₂ at setpoint from tanks.
        if self.cabin.volume_m3 > 0.0 {
            let want_o2 = self.cabin.mass_for_pp(self.cabin.target_pa * self.cabin.o2_fraction, molar::O2);
            if self.cabin.o2_kg < want_o2 {
                self.cabin.o2_kg += self.inventory.take(Resource::Oxygen, want_o2 - self.cabin.o2_kg, h);
            }
            let want_n2 = self.cabin.mass_for_pp(self.cabin.target_pa * (1.0 - self.cabin.o2_fraction), molar::N2);
            if self.cabin.n2_kg < want_n2 {
                self.cabin.n2_kg += self.inventory.take(Resource::Nitrogen, want_n2 - self.cabin.n2_kg, h);
            }
            // 7. Leak.
            let keep = 1.0 - ls::LEAK_FRACTION_PER_DAY * h / SECONDS_PER_DAY;
            self.cabin.o2_kg *= keep;
            self.cabin.n2_kg *= keep;
            self.cabin.co2_kg *= keep;
        }

        // 8. Battery takes the surplus / covers the deficit.
        let net = gen_w - used;
        let left = self.battery.apply(net, h);
        let (unmet, wasted) = if left < 0.0 { (-left, 0.0) } else { (0.0, left) };

        self.uv_dose_j_m2 += sun.uv_direct_normal * h;
        self.age_s += h;
        if self.cabin.volume_m3 > 0.0 && self.cabin.pp_co2() > PPCO2_WARN_PA {
            self.log(t, format!("ppCO₂ {:.2} kPa above the ~0.53 kPa limit", self.cabin.pp_co2() / 1000.0));
        }
        if self.cabin.volume_m3 > 0.0 && crew > 0.0 && self.cabin.pp_o2() < PPO2_MIN_PA {
            self.log(t, format!("HYPOXIA: ppO₂ {:.1} kPa", self.cabin.pp_o2() / 1000.0));
        }
        for r in &short {
            self.log(t, format!("Crew short of {}", r.name()));
        }
        self.last = StepReport {
            dt: h,
            sun_elevation_deg: sun.elevation_rad.to_degrees(),
            generation_w: gen_w,
            demand_w: demand,
            unmet_w: unmet,
            wasted_w: wasted,
            processes: steps,
            farm_lit,
            crew_short: short,
        };
        self.history_timer += h;
        if self.history_timer >= 3600.0 {
            self.history_timer = 0.0;
            self.history.push_back(HistoryPoint {
                t,
                soc: self.battery.soc(),
                gen_kw: gen_w / 1000.0,
                pp_o2_kpa: self.cabin.pp_o2() / 1000.0,
                pp_co2_kpa: self.cabin.pp_co2() / 1000.0,
                o2_tank_kg: self.inventory.amount(Resource::Oxygen),
                water_kg: self.inventory.amount(Resource::Water),
                food_kg: self.inventory.amount(Resource::Food),
            });
            if self.history.len() > 24 * 120 {
                self.history.pop_front();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::presets;
    use crate::sim::structure::Part;

    #[test]
    fn cylinder_hoop_stress() {
        // r = 2 m, t = 4 mm, 100 kPa → hoop = 100e3·2/0.004 = 50 MPa, axial 25 MPa.
        let mut p = Part::new(1, Shape::Cylinder);
        p.size = [4.0, 8.0, 4.0];
        p.fill = Fill::Shell { thickness_m: 0.004 };
        let r = pressure_analysis(&p, 100e3, 0.0, 0.0).unwrap();
        assert!((r.stress1_pa - 50e6).abs() < 1.0 && (r.stress2_pa - 25e6).abs() < 1.0);
        assert!((r.tension_n_per_m - 200e3).abs() < 1e-6);
        // von Mises for 2:1 biaxial = √(50² − 50·25 + 25²) = 43.3 MPa
        assert!((r.von_mises_pa - 43.30e6).abs() < 0.01e6);
    }

    #[test]
    fn overburden_can_crush() {
        let mut p = Part::new(1, Shape::Sphere);
        p.size = [6.0, 6.0, 6.0];
        p.fill = Fill::Shell { thickness_m: 0.003 };
        let r = pressure_analysis(&p, 0.0, 0.0, 10e3).unwrap();
        assert!(r.net_pa < 0.0 && r.fos_buckling.is_some());
    }

    #[test]
    fn ground_normal_equals_total_weight() {
        let d = presets::moon_base();
        let rep = analyze(&d, BodyId::Moon, -89.4, 0.0, 0.0);
        let floating: f64 = rep.parts.iter().filter(|p| p.unsupported).map(|p| p.weight_n).sum();
        assert!(((rep.total_ground_normal_n + floating) - rep.total_weight_n).abs() / rep.total_weight_n < 1e-9);
    }

    #[test]
    fn base_runs_a_week_and_crew_breathes() {
        let d = presets::moon_base();
        let mut s = BaseSim::new(1, "t", d, BodyId::Moon, -89.4, 0.0, 0.0);
        for k in 0..(7 * 24) {
            s.step(k as f64 * 3600.0, 3600.0);
        }
        assert!(s.cabin.pp_o2() > PPO2_MIN_PA, "ppO2 {}", s.cabin.pp_o2());
        assert!(s.cabin.pp_co2() < 2.0 * PPCO2_WARN_PA, "ppCO2 {}", s.cabin.pp_co2());
    }

    #[test]
    fn algae_and_bacteria_run_on_the_moon_base() {
        use crate::sim::catalog::catalog;
        let mut d = presets::moon_base();
        for name in ["Algae photobioreactor", "Waste bioreactor"] {
            let id = d.parts.iter().map(|q| q.id).max().unwrap_or(0) + 1;
            let mut p = catalog().iter().find(|c| c.name == name).unwrap().build(id);
            p.position[0] += 30.0 + id as f64 * 6.0;
            p.position[2] += 30.0;
            d.parts.push(p);
        }
        let rep = analyze(&d, BodyId::Moon, -89.4, 0.0, 0.0);
        assert!(rep.o2.paths.iter().any(|p| p.name.ends_with("(algae)")), "algae is an O₂ option");
        assert!(rep.plan_options.iter().any(|o| o.name == "Algae photobioreactor" && o.installed));
        let mut s = BaseSim::new(1, "t", d, BodyId::Moon, -89.4, 0.0, 0.0);
        assert!(s.inventory.get(Resource::Biomass).is_some(), "the bioreactor brings a feed bin");
        for k in 0..24 {
            s.step(k as f64 * 3600.0, 3600.0);
        }
        let algae = s.last.processes.iter().find(|p| p.name.contains("photosynthesis")).expect("reactor step reported");
        assert!(algae.product_kg >= 0.0);
        assert!(s.last.processes.iter().any(|p| p.name.contains("decomposition")));
    }

    #[test]
    fn planner_feeds_the_crew_from_the_design() {
        use crate::sim::planner::{Goal, plan};
        let d = presets::moon_base();
        let rep = analyze(&d, BodyId::Moon, -89.4, 0.0, 0.0);
        let mut needs = rep.plan_needs.clone();
        needs.kcal_day = 1000.0;
        needs.max_area_m2 = 1000.0;
        let p = plan(&rep.plan_options, &needs, Goal::MinPower).expect("a plan exists");
        assert!(p.totals.o2_kg >= needs.o2_kg_day - 1e-6);
        assert!(p.totals.co2_removed_kg >= needs.co2_kg_day - 1e-6);
        assert!(p.totals.kcal >= 999.0);
    }

    #[test]
    fn cabin_gas_law() {
        let d = presets::moon_base();
        let c = cabin_initial(&d);
        assert!((c.pressure() - c.target_pa).abs() / c.target_pa < 1e-9);
    }
}
