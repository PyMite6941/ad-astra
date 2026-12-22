//! Oxygen cycle: crew demand, chemical processes, and an optimiser that picks
//! the cheapest mix of oxygen sources.
//!
//! Every process converts masses by its balanced chemical equation, so mass is
//! conserved exactly. Mass ratios come from molar masses (units::molar):
//!
//!   Electrolysis   2 H₂O → 2 H₂ + O₂          1 kg O₂ needs 1.126 kg H₂O, makes 0.126 kg H₂
//!   Sabatier       CO₂ + 4 H₂ → CH₄ + 2 H₂O   1 kg CO₂ + 0.183 kg H₂ → 0.365 kg CH₄ + 0.819 kg H₂O
//!   MOXIE (SOXE)   2 CO₂ → 2 CO + O₂          1 kg O₂ needs 2.751 kg CO₂ (from the air)
//!   Ilmenite       FeTiO₃ + H₂ → Fe + TiO₂ + H₂O   0.1055 kg O per kg ilmenite
//!
//! A process's actual output each step is the SMALLEST of: rated capacity,
//! what the inputs allow, what the power allows, and what the output tanks can
//! hold. The binding one is reported as a `Limit` so you can see the bottleneck.

use super::resources::{Inventory, Limit, Resource};
use super::units::{SECONDS_PER_DAY, molar};

/// Crew metabolic rates per crew-member per day — NASA BVAD (NASA/TP-2015-218570),
/// "nominal" values. APPROXIMATE: real demand varies with body mass and activity.
pub const CREW_O2_KG_DAY: f64 = 0.82;
pub const CREW_CO2_KG_DAY: f64 = 1.04;
/// Drinking + food preparation (hygiene water excluded).
pub const CREW_WATER_KG_DAY: f64 = 2.5;
/// Food, dry-mass basis.
pub const CREW_FOOD_KG_DAY: f64 = 0.62;
/// Cabin gas lost to leaks per day as a fraction of the cabin inventory (ASSUMPTION;
/// ISS-class stations lose very roughly 0.05 %/day).
pub const LEAK_FRACTION_PER_DAY: f64 = 0.0005;

// ---- stoichiometric mass ratios ------------------------------------------------
pub fn h2o_per_o2() -> f64 {
    2.0 * molar::H2O / molar::O2
}
pub fn h2_per_o2() -> f64 {
    2.0 * molar::H2 / molar::O2
}
pub fn sabatier_h2_per_co2() -> f64 {
    4.0 * molar::H2 / molar::CO2
}
pub fn sabatier_ch4_per_co2() -> f64 {
    molar::CH4 / molar::CO2
}
pub fn sabatier_h2o_per_co2() -> f64 {
    2.0 * molar::H2O / molar::CO2
}
pub fn moxie_co2_per_o2() -> f64 {
    2.0 * molar::CO2 / molar::O2
}
/// kg of O (as oxygen atoms) per kg of ilmenite FeTiO₃.
pub fn ilmenite_o_per_kg() -> f64 {
    molar::O / molar::FETIO3
}

/// Outcome of one process for one step.
#[derive(Clone, Debug)]
pub struct ProcessStep {
    pub name: String,
    /// Main product made this step, kg.
    pub product_kg: f64,
    pub product: Resource,
    /// Average electrical power drawn, W.
    pub power_w: f64,
    /// Fraction of rated capacity achieved (0..1).
    pub utilisation: f64,
    pub limit: Limit,
}

/// Pick the smallest candidate and remember which limit produced it.
fn bind(cands: &[(f64, Limit)]) -> (f64, Limit) {
    let mut best = (f64::INFINITY, Limit::Capacity);
    for (v, l) in cands {
        if *v < best.0 - 1e-15 {
            best = (v.max(0.0), l.clone());
        }
    }
    best
}

/// Water electrolysis. `power_w` = power we may draw.
pub fn electrolysis(inv: &mut Inventory, rated_kg_o2_day: f64, kwh_per_kg: f64, power_w: f64, dt: f64) -> ProcessStep {
    let j_per_kg = kwh_per_kg * 3.6e6;
    let rated = rated_kg_o2_day * dt / SECONDS_PER_DAY;
    let (o2, limit) = bind(&[
        (rated, Limit::Capacity),
        (inv.available(Resource::Water, dt) / h2o_per_o2(), Limit::Input(Resource::Water)),
        (power_w * dt / j_per_kg, Limit::Power),
        (inv.space(Resource::Oxygen, dt), Limit::OutputFull(Resource::Oxygen)),
        (inv.space(Resource::Hydrogen, dt) / h2_per_o2(), Limit::OutputFull(Resource::Hydrogen)),
    ]);
    inv.take(Resource::Water, o2 * h2o_per_o2(), dt);
    inv.put(Resource::Oxygen, o2, dt);
    inv.put(Resource::Hydrogen, o2 * h2_per_o2(), dt);
    ProcessStep {
        name: "Electrolysis".into(),
        product_kg: o2,
        product: Resource::Oxygen,
        power_w: o2 * j_per_kg / dt,
        utilisation: if rated > 0.0 { o2 / rated } else { 0.0 },
        limit: if rated <= 0.0 { Limit::Off } else { limit },
    }
}

/// Sabatier reactor: turns stored CO₂ + H₂ back into water (methane is stored or vented).
pub fn sabatier(inv: &mut Inventory, rated_kg_co2_day: f64, kwh_per_kg_co2: f64, power_w: f64, dt: f64) -> ProcessStep {
    let j_per_kg = kwh_per_kg_co2 * 3.6e6;
    let rated = rated_kg_co2_day * dt / SECONDS_PER_DAY;
    let (co2, limit) = bind(&[
        (rated, Limit::Capacity),
        (inv.available(Resource::CarbonDioxide, dt), Limit::Input(Resource::CarbonDioxide)),
        (inv.available(Resource::Hydrogen, dt) / sabatier_h2_per_co2(), Limit::Input(Resource::Hydrogen)),
        (if j_per_kg > 0.0 { power_w * dt / j_per_kg } else { f64::INFINITY }, Limit::Power),
        (inv.space(Resource::Water, dt) / sabatier_h2o_per_co2(), Limit::OutputFull(Resource::Water)),
    ]);
    inv.take(Resource::CarbonDioxide, co2, dt);
    inv.take(Resource::Hydrogen, co2 * sabatier_h2_per_co2(), dt);
    inv.put(Resource::Water, co2 * sabatier_h2o_per_co2(), dt);
    // Methane: stored if there is a tank, otherwise vented.
    inv.put(Resource::Methane, co2 * sabatier_ch4_per_co2(), dt);
    ProcessStep {
        name: "Sabatier".into(),
        product_kg: co2 * sabatier_h2o_per_co2(),
        product: Resource::Water,
        power_w: co2 * j_per_kg / dt,
        utilisation: if rated > 0.0 { co2 / rated } else { 0.0 },
        limit: if rated <= 0.0 { Limit::Off } else { limit },
    }
}

/// MOXIE-type solid-oxide CO₂ electrolysis, fed from the planet's atmosphere.
pub fn moxie(inv: &mut Inventory, rated_kg_o2_day: f64, kwh_per_kg: f64, power_w: f64, co2_atmosphere: bool, dt: f64) -> ProcessStep {
    let j_per_kg = kwh_per_kg * 3.6e6;
    let rated = rated_kg_o2_day * dt / SECONDS_PER_DAY;
    let (o2, limit) = if co2_atmosphere {
        bind(&[
            (rated, Limit::Capacity),
            (power_w * dt / j_per_kg, Limit::Power),
            (inv.space(Resource::Oxygen, dt), Limit::OutputFull(Resource::Oxygen)),
        ])
    } else {
        (0.0, Limit::Environment("needs a CO₂ atmosphere"))
    };
    inv.put(Resource::Oxygen, o2, dt);
    ProcessStep {
        name: "MOXIE".into(),
        product_kg: o2,
        product: Resource::Oxygen,
        power_w: o2 * j_per_kg / dt,
        utilisation: if rated > 0.0 { o2 / rated } else { 0.0 },
        limit: if rated <= 0.0 { Limit::Off } else { limit },
    }
}

/// Ilmenite hydrogen reduction: regolith + H₂ → water (the water then goes to the electrolyser).
#[allow(clippy::too_many_arguments)]
pub fn ilmenite(
    inv: &mut Inventory,
    rated_kg_regolith_day: f64,
    ilmenite_fraction: f64,
    conversion: f64,
    kwh_per_kg_regolith: f64,
    power_w: f64,
    solid_surface: bool,
    dt: f64,
) -> ProcessStep {
    let j_per_kg = kwh_per_kg_regolith * 3.6e6;
    let rated = rated_kg_regolith_day * dt / SECONDS_PER_DAY;
    let o_per_reg = ilmenite_fraction * conversion * ilmenite_o_per_kg();
    let water_per_reg = o_per_reg * molar::H2O / molar::O;
    let h2_per_reg = o_per_reg * molar::H2 / molar::O;
    let (reg, limit) = if solid_surface {
        bind(&[
            (rated, Limit::Capacity),
            (if h2_per_reg > 0.0 { inv.available(Resource::Hydrogen, dt) / h2_per_reg } else { f64::INFINITY }, Limit::Input(Resource::Hydrogen)),
            (power_w * dt / j_per_kg, Limit::Power),
            (if water_per_reg > 0.0 { inv.space(Resource::Water, dt) / water_per_reg } else { f64::INFINITY }, Limit::OutputFull(Resource::Water)),
        ])
    } else {
        (0.0, Limit::Environment("needs regolith"))
    };
    inv.take(Resource::Hydrogen, reg * h2_per_reg, dt);
    inv.put(Resource::Water, reg * water_per_reg, dt);
    ProcessStep {
        name: "Ilmenite reduction".into(),
        product_kg: reg * water_per_reg,
        product: Resource::Water,
        power_w: reg * j_per_kg / dt,
        utilisation: if rated > 0.0 { reg / rated } else { 0.0 },
        limit: if rated <= 0.0 { Limit::Off } else { limit },
    }
}

/// Ice mining: heat icy regolith, collect water.
pub fn ice_mining(inv: &mut Inventory, rated_kg_regolith_day: f64, water_fraction: f64, kwh_per_kg_water: f64, power_w: f64, solid_surface: bool, dt: f64) -> ProcessStep {
    let j_per_kg = kwh_per_kg_water * 3.6e6;
    let rated_water = rated_kg_regolith_day * water_fraction * dt / SECONDS_PER_DAY;
    let (w, limit) = if solid_surface {
        bind(&[
            (rated_water, Limit::Capacity),
            (power_w * dt / j_per_kg, Limit::Power),
            (inv.space(Resource::Water, dt), Limit::OutputFull(Resource::Water)),
        ])
    } else {
        (0.0, Limit::Environment("needs icy regolith"))
    };
    inv.put(Resource::Water, w, dt);
    ProcessStep {
        name: "Ice mining".into(),
        product_kg: w,
        product: Resource::Water,
        power_w: w * j_per_kg / dt,
        utilisation: if rated_water > 0.0 { w / rated_water } else { 0.0 },
        limit: if rated_water <= 0.0 { Limit::Off } else { limit },
    }
}

// ---- optimiser -------------------------------------------------------------------

/// One way of getting oxygen, reduced to "per kg of O₂" costs so paths can be compared.
#[derive(Clone, Debug)]
pub struct O2Path {
    pub name: String,
    /// Electrical energy per kg O₂, kWh.
    pub kwh_per_kg: f64,
    /// Water consumed per kg O₂ (net of anything the path itself recovers), kg.
    pub water_per_kg: f64,
    /// Regolith dug per kg O₂, kg.
    pub regolith_per_kg: f64,
    /// Most O₂ per day the installed hardware can make by this path.
    pub max_kg_day: f64,
}

#[derive(Clone, Debug)]
pub struct O2Plan {
    /// kg/day from each path (same order as the input paths).
    pub kg_day: Vec<f64>,
    pub power_kw: f64,
    pub water_kg_day: f64,
    pub regolith_kg_day: f64,
    pub meets_demand: bool,
    pub within_power: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum O2Objective {
    MinPower,
    MinWater,
}

/// Brute-force search over every split of the demand between paths in `step`
/// increments (e.g. 0.05 → 5 %). Small enough to enumerate, and the user can
/// see exactly what was compared — no black-box solver.
pub fn optimise_o2(paths: &[O2Path], demand_kg_day: f64, power_budget_kw: f64, objective: O2Objective, step: f64) -> Option<O2Plan> {
    if paths.is_empty() || demand_kg_day <= 0.0 {
        return None;
    }
    let n_steps = (1.0 / step).round() as usize;
    let mut best: Option<(f64, O2Plan)> = None;
    let mut alloc = vec![0usize; paths.len()];
    // Enumerate compositions of n_steps into paths.len() parts.
    fn rec(i: usize, left: usize, alloc: &mut Vec<usize>, f: &mut dyn FnMut(&[usize])) {
        if i + 1 == alloc.len() {
            alloc[i] = left;
            f(alloc);
            return;
        }
        for k in 0..=left {
            alloc[i] = k;
            rec(i + 1, left - k, alloc, f);
        }
    }
    let mut eval = |a: &[usize]| {
        let kg: Vec<f64> = a.iter().map(|&k| demand_kg_day * k as f64 / n_steps as f64).collect();
        if kg.iter().zip(paths).any(|(k, p)| *k > p.max_kg_day + 1e-9) {
            return;
        }
        let energy: f64 = kg.iter().zip(paths).map(|(k, p)| k * p.kwh_per_kg).sum();
        let water: f64 = kg.iter().zip(paths).map(|(k, p)| k * p.water_per_kg).sum();
        let reg: f64 = kg.iter().zip(paths).map(|(k, p)| k * p.regolith_per_kg).sum();
        let plan = O2Plan {
            kg_day: kg,
            power_kw: energy / 24.0,
            water_kg_day: water,
            regolith_kg_day: reg,
            meets_demand: true,
            within_power: energy / 24.0 <= power_budget_kw + 1e-9,
        };
        // Plans over the power budget are only chosen if nothing fits.
        let penalty = if plan.within_power { 0.0 } else { 1e9 };
        let score = penalty
            + match objective {
                O2Objective::MinPower => plan.power_kw + 1e-6 * water,
                O2Objective::MinWater => water + 1e-6 * plan.power_kw,
            };
        if best.as_ref().is_none_or(|(s, _)| score < *s) {
            best = Some((score, plan));
        }
    };
    rec(0, n_steps, &mut alloc, &mut eval);
    best.map(|b| b.1).or_else(|| {
        // Demand exceeds total capacity: run everything flat out.
        let kg: Vec<f64> = paths.iter().map(|p| p.max_kg_day).collect();
        let energy: f64 = kg.iter().zip(paths).map(|(k, p)| k * p.kwh_per_kg).sum();
        Some(O2Plan {
            water_kg_day: kg.iter().zip(paths).map(|(k, p)| k * p.water_per_kg).sum(),
            regolith_kg_day: kg.iter().zip(paths).map(|(k, p)| k * p.regolith_per_kg).sum(),
            kg_day: kg,
            power_kw: energy / 24.0,
            meets_demand: false,
            within_power: energy / 24.0 <= power_budget_kw,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::resources::Store;

    fn inv() -> Inventory {
        let mut i = Inventory::default();
        i.add_store(Store::new(Resource::Water, 100.0, 0.0, 1000.0));
        i.add_store(Store::new(Resource::Oxygen, 0.0, 0.0, 1000.0));
        i.add_store(Store::new(Resource::Hydrogen, 0.0, 0.0, 1000.0));
        i.add_store(Store::new(Resource::CarbonDioxide, 10.0, 0.0, 1000.0));
        i.add_store(Store::new(Resource::Methane, 0.0, 0.0, 1000.0));
        i
    }

    #[test]
    fn stoichiometry() {
        assert!((h2o_per_o2() - 1.126).abs() < 1e-3);
        assert!((h2_per_o2() - 0.126).abs() < 1e-3);
        // Sabatier mass balance: in = out.
        let lhs = 1.0 + sabatier_h2_per_co2();
        let rhs = sabatier_ch4_per_co2() + sabatier_h2o_per_co2();
        assert!((lhs - rhs).abs() < 1e-3);
    }

    #[test]
    fn electrolysis_conserves_mass_and_reports_limits() {
        let mut i = inv();
        let before = i.total_mass();
        let s = electrolysis(&mut i, 24.0, 6.9, 1e9, 3600.0);
        assert!((s.product_kg - 1.0).abs() < 1e-9 && s.limit == Limit::Capacity);
        assert!((i.total_mass() - before).abs() < 1e-9);
        // Power-starved: 1 kW for 1 h = 1 kWh → 1/6.9 kg O2.
        let s = electrolysis(&mut i, 24.0, 6.9, 1000.0, 3600.0);
        assert!((s.product_kg - 1.0 / 6.9).abs() < 1e-9 && s.limit == Limit::Power);
    }

    #[test]
    fn sabatier_recovers_water() {
        let mut i = inv();
        i.put(Resource::Hydrogen, 1.0, 1.0);
        let w0 = i.amount(Resource::Water);
        let s = sabatier(&mut i, 1e6, 0.0, 0.0, 1.0);
        // H2-limited: 1 kg H2 → 1/0.1832 kg CO2.
        assert_eq!(s.limit, Limit::Input(Resource::Hydrogen));
        assert!((i.amount(Resource::Water) - w0 - sabatier_h2o_per_co2() / sabatier_h2_per_co2()).abs() < 1e-6);
    }

    #[test]
    fn optimiser_prefers_cheaper_path() {
        let paths = vec![
            O2Path { name: "cheap".into(), kwh_per_kg: 7.0, water_per_kg: 1.1, regolith_per_kg: 0.0, max_kg_day: 2.0 },
            O2Path { name: "pricey".into(), kwh_per_kg: 30.0, water_per_kg: 0.0, regolith_per_kg: 0.0, max_kg_day: 10.0 },
        ];
        let p = optimise_o2(&paths, 3.0, 100.0, O2Objective::MinPower, 0.05).unwrap();
        assert!((p.kg_day[0] - 1.95).abs() < 0.16, "{:?}", p.kg_day); // as much cheap as capacity allows
        let p = optimise_o2(&paths, 3.0, 100.0, O2Objective::MinWater, 0.05).unwrap();
        assert!(p.kg_day[0] < 1e-9);
    }
}
