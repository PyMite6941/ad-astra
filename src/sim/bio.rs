//! Biology on a base: algae photobioreactors and a waste bioreactor.
//!
//! Both are mass balances of one reaction, run in opposite directions:
//!
//!   Photosynthesis (algae)          CO₂ + H₂O + light → CH₂O + O₂
//!   Aerobic decomposition (bacteria)  CH₂O + O₂ → CO₂ + H₂O + heat
//!
//! CH₂O stands for dry biomass (the usual carbohydrate approximation, also used
//! by farm.rs). Per mole of O₂: 44.0 g CO₂, 18.0 g H₂O, 30.0 g biomass, 32.0 g O₂,
//! so mass is conserved exactly.
//!
//! ALGAE LIGHT MODEL (derived, not looked up):
//!   photons absorbed   = PPFD × lit seconds × absorbed fraction      [mol/m²/day]
//!   O₂ made            = photons absorbed ÷ quantum requirement       [mol/m²/day]
//!   LED power          = PPFD ÷ LED efficacy                          [W/m² while lit]
//! The quantum requirement can't be lower than 8 photons per O₂: four electrons
//! per O₂, each pushed through both photosystems. Measured values for healthy
//! algae under low light are close to 8–10. Dense cultures under strong light
//! do worse, which the absorbed fraction is meant to cover. That one is an
//! ASSUMPTION: change it to match a real reactor's measured O₂ output.
//!
//! WASTE BIOREACTOR: aerobic bacteria oxidise the inedible part of the crops
//! (stems, leaves, roots). Only part of it breaks down in a reasonable time
//! (lignin and cellulose are slow), so `degradable_fraction` is an ASSUMPTION.
//! The breakdown uses cabin O₂ and gives back CO₂ (which plants and algae can
//! use again) and water.

use super::life_support::ProcessStep;
use super::resources::{Inventory, Limit, Resource};
use super::units::{Confidence, SECONDS_PER_DAY, molar};

/// Molar mass of CH₂O (12.011 + 2·1.008 + 15.999 g/mol), kg/mol.
pub const CH2O: f64 = 30.026e-3;

/// Fewest photons that can release one O₂ (4 electrons × 2 photosystems).
pub const QUANTUM_REQUIREMENT_MIN: f64 = 8.0;

/// Food energy of dried spirulina, kcal per 100 g — USDA FoodData Central,
/// SR Legacy 11667 "Seaweed, spirulina, dried". APPROXIMATE.
pub const SPIRULINA_KCAL_PER_100G: f64 = 290.0;

/// Default reactor inputs, with how much to trust each.
pub const DEFAULT_PPFD: f64 = 400.0; // µmol/m²/s — ASSUMPTION, moderate light that avoids photoinhibition
pub const DEFAULT_PHOTOPERIOD_H: f64 = 24.0; // reactors are usually lit continuously — ASSUMPTION
pub const DEFAULT_PHOTONS_PER_O2: f64 = 10.0; // APPROXIMATE (best case ≈ 8–10)
pub const DEFAULT_ABSORBED: f64 = 0.5; // ASSUMPTION — light that ends up driving net O₂ output
pub const ALGAE_CONFIDENCE: Confidence = Confidence::Assumption;

/// Default waste-bioreactor inputs.
pub const DEFAULT_DEGRADABLE: f64 = 0.6; // ASSUMPTION — share of inedible biomass broken down
pub const DEFAULT_BIOREACTOR_KWH_PER_KG: f64 = 0.3; // ASSUMPTION — mixing, aeration, pumps

/// Everything a photobioreactor does per m² of lit area, per day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlgaeRates {
    pub photons_mol_day: f64,
    pub o2_kg_day: f64,
    pub co2_kg_day: f64,
    /// Water bound into biomass (the O₂ comes from water).
    pub water_kg_day: f64,
    pub biomass_kg_day: f64,
    pub kcal_day: f64,
    pub led_w_while_lit: f64,
    pub led_kwh_day: f64,
    /// Lit seconds per day (the reactor works only while lit).
    pub lit_s: f64,
}

pub fn algae_rates_per_m2(ppfd: f64, photoperiod_h: f64, led_efficacy: f64, photons_per_o2: f64, absorbed: f64) -> AlgaeRates {
    let lit_s = photoperiod_h.clamp(0.0, 24.0) * 3600.0;
    let photons = ppfd.max(0.0) * 1e-6 * lit_s;
    let mol_o2 = photons * absorbed.clamp(0.0, 1.0) / photons_per_o2.max(QUANTUM_REQUIREMENT_MIN);
    let biomass = mol_o2 * CH2O;
    let led_w = if led_efficacy > 0.0 { ppfd.max(0.0) / led_efficacy } else { 0.0 };
    AlgaeRates {
        photons_mol_day: photons,
        o2_kg_day: mol_o2 * molar::O2,
        co2_kg_day: mol_o2 * molar::CO2,
        water_kg_day: mol_o2 * molar::H2O,
        biomass_kg_day: biomass,
        kcal_day: biomass * 1000.0 * SPIRULINA_KCAL_PER_100G / 100.0,
        led_w_while_lit: led_w,
        led_kwh_day: led_w * lit_s / 3.6e6,
        lit_s,
    }
}

/// Electrical energy per kg of O₂ from algae (all of it LED light), kWh.
pub fn algae_kwh_per_kg_o2(r: &AlgaeRates) -> f64 {
    if r.o2_kg_day > 0.0 { r.led_kwh_day / r.o2_kg_day } else { f64::INFINITY }
}

/// Water bound into biomass per kg O₂ (18/32), kg.
pub fn water_per_o2() -> f64 {
    molar::H2O / molar::O2
}

/// CO₂ fixed per kg O₂ (44/32), kg.
pub fn co2_per_o2() -> f64 {
    molar::CO2 / molar::O2
}

/// One step of a photobioreactor. Takes CO₂ from the cabin air and water from
/// the stores, adds O₂ to the cabin and harvested biomass to the food store.
/// Limits, smallest wins: the light (power) it gets, cabin CO₂, water.
#[allow(clippy::too_many_arguments)]
pub fn photobioreactor(
    inv: &mut Inventory,
    cabin_co2_kg: &mut f64,
    cabin_o2_kg: &mut f64,
    rates: &AlgaeRates,
    area_m2: f64,
    lit: bool,
    power_w: f64,
    dt: f64,
) -> ProcessStep {
    let name = "photosynthesis".to_string();
    if !lit || rates.o2_kg_day <= 0.0 || area_m2 <= 0.0 || rates.lit_s <= 0.0 {
        let limit = if area_m2 <= 0.0 { Limit::Off } else { Limit::Idle };
        return ProcessStep { name, product_kg: 0.0, product: Resource::Oxygen, power_w: 0.0, utilisation: 0.0, limit };
    }
    let want_w = rates.led_w_while_lit * area_m2;
    // O₂ the full light would make in this step (the daily output comes during the lit hours).
    let rated_o2 = rates.o2_kg_day * area_m2 * dt / rates.lit_s.max(1.0);
    let mut cands = vec![(rated_o2, Limit::Capacity)];
    if want_w > power_w {
        cands.push((rated_o2 * power_w.max(0.0) / want_w, Limit::Power));
    }
    cands.push((*cabin_co2_kg / co2_per_o2(), Limit::Input(Resource::CarbonDioxide)));
    if inv.get(Resource::Water).is_some() {
        cands.push((inv.available(Resource::Water, dt) / water_per_o2(), Limit::Input(Resource::Water)));
    }
    let (o2, limit) = smallest(&cands);
    let used_w = if rated_o2 > 0.0 { want_w * o2 / rated_o2 } else { 0.0 };
    *cabin_co2_kg -= o2 * co2_per_o2();
    *cabin_o2_kg += o2;
    if inv.get(Resource::Water).is_some() {
        inv.take(Resource::Water, o2 * water_per_o2(), dt);
    }
    // Harvest: CO₂ + H₂O in = biomass + O₂ out, so biomass = in − O₂.
    let biomass = o2 * (co2_per_o2() + water_per_o2() - 1.0);
    if inv.get(Resource::Food).is_some() {
        inv.put(Resource::Food, biomass, dt);
    }
    ProcessStep { name, product_kg: o2, product: Resource::Oxygen, power_w: used_w, utilisation: if rated_o2 > 0.0 { o2 / rated_o2 } else { 0.0 }, limit }
}

/// One step of the waste bioreactor: bacteria oxidise stored inedible biomass.
#[allow(clippy::too_many_arguments)]
pub fn decompose(
    inv: &mut Inventory,
    cabin_o2_kg: &mut f64,
    cabin_co2_kg: &mut f64,
    rated_kg_per_day: f64,
    degradable_fraction: f64,
    kwh_per_kg: f64,
    power_w: f64,
    dt: f64,
) -> ProcessStep {
    let name = "aerobic decomposition".to_string();
    let rated = rated_kg_per_day.max(0.0) * dt / SECONDS_PER_DAY;
    let mut cands = vec![(rated, Limit::Capacity)];
    cands.push((inv.available(Resource::Biomass, dt), Limit::Input(Resource::Biomass)));
    if kwh_per_kg > 0.0 {
        cands.push((power_w.max(0.0) * dt / 3.6e6 / kwh_per_kg, Limit::Power));
    }
    let f = degradable_fraction.clamp(0.0, 1.0);
    // O₂ needed: (32/30) kg per kg of biomass that actually breaks down.
    let o2_per_feed = f * molar::O2 / CH2O;
    if o2_per_feed > 0.0 {
        cands.push((*cabin_o2_kg / o2_per_feed, Limit::Input(Resource::Oxygen)));
    }
    let (feed, limit) = smallest(&cands);
    let limit = if rated <= 0.0 { Limit::Off } else { limit };
    let feed = inv.take(Resource::Biomass, feed, dt);
    let broken = feed * f;
    let mol = broken / CH2O;
    *cabin_o2_kg -= mol * molar::O2;
    *cabin_co2_kg += mol * molar::CO2;
    if inv.get(Resource::Water).is_some() {
        inv.put(Resource::Water, mol * molar::H2O, dt);
    }
    // What doesn't break down leaves as residue (compost) — not tracked further.
    ProcessStep {
        name,
        product_kg: mol * molar::CO2,
        product: Resource::CarbonDioxide,
        power_w: feed * kwh_per_kg * 3.6e6 / dt,
        utilisation: if rated > 0.0 { feed / rated } else { 0.0 },
        limit,
    }
}

fn smallest(cands: &[(f64, Limit)]) -> (f64, Limit) {
    let mut best = (f64::INFINITY, Limit::Capacity);
    for (v, l) in cands {
        if *v < best.0 - 1e-15 {
            best = (v.max(0.0), l.clone());
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::resources::Store;

    #[test]
    fn photosynthesis_conserves_mass() {
        // CO₂ + H₂O in = biomass + O₂ out
        let lhs = molar::CO2 + molar::H2O;
        let rhs = CH2O + molar::O2;
        assert!((lhs - rhs).abs() < 1e-6);
    }

    #[test]
    fn light_to_oxygen_by_hand() {
        // 400 µmol/m²/s for 24 h = 34.56 mol photons/m²/day; half absorbed, 10 per O₂
        // → 1.728 mol O₂ = 55.3 g O₂ per m² per day.
        let r = algae_rates_per_m2(400.0, 24.0, 2.7, 10.0, 0.5);
        assert!((r.photons_mol_day - 34.56).abs() < 1e-9);
        assert!((r.o2_kg_day - 1.728 * molar::O2).abs() < 1e-9);
        assert!((r.led_kwh_day - 400.0 / 2.7 * 24.0 / 1000.0).abs() < 1e-9);
        // Can't beat the physical minimum of 8 photons per O₂.
        let best = algae_rates_per_m2(400.0, 24.0, 2.7, 1.0, 1.0);
        assert!((best.o2_kg_day - 34.56 / 8.0 * molar::O2).abs() < 1e-9);
    }

    fn inv() -> Inventory {
        let mut i = Inventory::default();
        i.add_store(Store::new(Resource::Water, 100.0, 0.0, 1000.0));
        i.add_store(Store::new(Resource::Food, 0.0, 0.0, 1000.0));
        i.add_store(Store::new(Resource::Biomass, 10.0, 0.0, 1000.0));
        i
    }

    #[test]
    fn reactor_step_balances_and_is_co2_limited() {
        let mut i = inv();
        let r = algae_rates_per_m2(400.0, 24.0, 2.7, 10.0, 0.5);
        let (mut co2, mut o2) = (0.01, 0.0);
        let w0 = i.amount(Resource::Water);
        let s = photobioreactor(&mut i, &mut co2, &mut o2, &r, 10.0, true, 1e9, 3600.0);
        assert_eq!(s.limit, Limit::Input(Resource::CarbonDioxide));
        assert!(co2.abs() < 1e-12);
        // Mass in (CO₂ + water) = mass out (O₂ + food).
        let into = 0.01 + (w0 - i.amount(Resource::Water));
        let out = o2 + i.amount(Resource::Food);
        assert!((into - out).abs() < 1e-9, "{into} vs {out}");
    }

    #[test]
    fn bioreactor_returns_carbon_as_co2() {
        let mut i = inv();
        let (mut o2, mut co2) = (100.0, 0.0);
        let s = decompose(&mut i, &mut o2, &mut co2, 24.0, 0.6, 0.3, 1e9, 3600.0);
        assert_eq!(s.limit, Limit::Capacity);
        // 1 kg fed, 0.6 kg broken down → 0.6/30.026 mol → CO₂ = mol·44.009 g
        let mol = 0.6 / CH2O;
        assert!((co2 - mol * molar::CO2).abs() < 1e-9);
        assert!((100.0 - o2 - mol * molar::O2).abs() < 1e-9);
        assert!((i.amount(Resource::Biomass) - 9.0).abs() < 1e-9);
    }
}
