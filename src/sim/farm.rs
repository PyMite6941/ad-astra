//! Farms: per-crop yield, water, light, space, time and oxygen — plus a crop-mix
//! optimiser.
//!
//! CROP DATA CAVEAT: productivity and light numbers below are APPROXIMATE values
//! of the kind published in NASA's BVAD (NASA/TP-2015-218570, crop tables built on
//! controlled-environment studies by Wheeler et al.). They are entered as
//! starting points and are flagged "approx — verify" in the UI; check them
//! against the source before relying on any result. Calories: USDA FoodData Central.
//!
//! What is DERIVED (not looked up):
//!   * Daily light integral  DLI = PPFD × photoperiod(s) / 10⁶            [mol/m²/day]
//!   * LED power             P = PPFD / efficacy                          [W/m² while lit]
//!   * Total dry biomass     = edible dry / harvest index
//!   * O₂ made               ≈ 1.07 g per g of dry biomass  (photosynthesis
//!                              CO₂ + H₂O → CH₂O + O₂: 32 g O₂ per 30 g CH₂O)
//!   * CO₂ fixed             ≈ 1.47 g per g dry biomass   (44/30)
//!   * Area for a target     = target edible g/day ÷ productivity g/m²/day
//!     (steady harvest with staggered planting; first harvest after one cycle).

use super::units::Confidence;

#[derive(Debug)]
pub struct Crop {
    pub id: &'static str,
    pub name: &'static str,
    /// Days from planting to harvest.
    pub cycle_days: f64,
    /// Edible fresh mass produced per m² per day, averaged over the cycle, g.
    pub edible_fw_g_m2_day: f64,
    /// Dry fraction of the edible fresh mass.
    pub edible_dry_fraction: f64,
    /// Edible dry mass ÷ total dry mass.
    pub harvest_index: f64,
    /// Photosynthetic photon flux density while lit, µmol/m²/s.
    pub ppfd: f64,
    /// Lit hours per day.
    pub photoperiod_h: f64,
    /// Water transpired per m² per day, L (mostly condensed and recovered).
    pub transpiration_l_m2_day: f64,
    /// Food energy, kcal per 100 g edible fresh mass.
    pub kcal_per_100g: f64,
    pub confidence: Confidence,
}

pub static CROPS: &[Crop] = &[
    Crop { id: "lettuce", name: "Lettuce", cycle_days: 28.0, edible_fw_g_m2_day: 131.0, edible_dry_fraction: 0.05,
           harvest_index: 0.9, ppfd: 295.0, photoperiod_h: 16.0, transpiration_l_m2_day: 2.6, kcal_per_100g: 15.0,
           confidence: Confidence::Approximate },
    Crop { id: "wheat", name: "Wheat (grain)", cycle_days: 79.0, edible_fw_g_m2_day: 22.7, edible_dry_fraction: 0.88,
           harvest_index: 0.4, ppfd: 1330.0, photoperiod_h: 20.0, transpiration_l_m2_day: 5.0, kcal_per_100g: 340.0,
           confidence: Confidence::Approximate },
    Crop { id: "potato", name: "Potato", cycle_days: 132.0, edible_fw_g_m2_day: 105.0, edible_dry_fraction: 0.20,
           harvest_index: 0.7, ppfd: 655.0, photoperiod_h: 12.0, transpiration_l_m2_day: 4.0, kcal_per_100g: 77.0,
           confidence: Confidence::Approximate },
    Crop { id: "soybean", name: "Soybean (seed)", cycle_days: 97.0, edible_fw_g_m2_day: 15.9, edible_dry_fraction: 0.90,
           harvest_index: 0.4, ppfd: 650.0, photoperiod_h: 12.0, transpiration_l_m2_day: 3.5, kcal_per_100g: 446.0,
           confidence: Confidence::Approximate },
    Crop { id: "sweet_potato", name: "Sweet potato", cycle_days: 85.0, edible_fw_g_m2_day: 51.5, edible_dry_fraction: 0.29,
           harvest_index: 0.4, ppfd: 655.0, photoperiod_h: 18.0, transpiration_l_m2_day: 4.0, kcal_per_100g: 86.0,
           confidence: Confidence::Approximate },
    Crop { id: "tomato", name: "Tomato", cycle_days: 85.0, edible_fw_g_m2_day: 173.0, edible_dry_fraction: 0.06,
           harvest_index: 0.5, ppfd: 625.0, photoperiod_h: 12.0, transpiration_l_m2_day: 3.5, kcal_per_100g: 18.0,
           confidence: Confidence::Approximate },
];

pub fn crop(id: &str) -> Option<&'static Crop> {
    CROPS.iter().find(|c| c.id == id)
}

/// Fraction of transpired water recovered by the humidity condenser (ASSUMPTION).
pub const TRANSPIRATION_RECOVERY: f64 = 0.95;
const O2_PER_DRY: f64 = 32.0 / 30.0;
const CO2_PER_DRY: f64 = 44.0 / 30.0;

/// Everything the user asked for, per m² of grow area, per day.
#[derive(Clone, Debug, Default)]
pub struct CropRates {
    pub edible_kg_day: f64,
    pub kcal_day: f64,
    pub dli_mol: f64,
    pub led_w_while_lit: f64,
    pub led_kwh_day: f64,
    pub o2_kg_day: f64,
    pub co2_kg_day: f64,
    pub water_transpired_kg_day: f64,
    /// Water actually used up (in harvested tissue + unrecovered transpiration).
    pub water_consumed_kg_day: f64,
    /// Inedible dry biomass left after harvest (stems, leaves, roots).
    pub inedible_dry_kg_day: f64,
}

pub fn rates_per_m2(c: &Crop, led_efficacy_umol_per_j: f64) -> CropRates {
    let edible_fw = c.edible_fw_g_m2_day / 1000.0;
    let edible_dry = edible_fw * c.edible_dry_fraction;
    let total_dry = edible_dry / c.harvest_index;
    // Inedible fresh tissue: assume 85 % water (ASSUMPTION, typical leaf/stem).
    let inedible_fw = (total_dry - edible_dry) / 0.15;
    let water_in_tissue = (edible_fw - edible_dry) + inedible_fw * 0.85;
    let led_w = c.ppfd / led_efficacy_umol_per_j;
    CropRates {
        edible_kg_day: edible_fw,
        kcal_day: c.edible_fw_g_m2_day * c.kcal_per_100g / 100.0,
        dli_mol: c.ppfd * c.photoperiod_h * 3600.0 / 1e6,
        led_w_while_lit: led_w,
        led_kwh_day: led_w * c.photoperiod_h / 1000.0,
        o2_kg_day: total_dry * O2_PER_DRY,
        co2_kg_day: total_dry * CO2_PER_DRY,
        water_transpired_kg_day: c.transpiration_l_m2_day,
        water_consumed_kg_day: water_in_tissue + c.transpiration_l_m2_day * (1.0 - TRANSPIRATION_RECOVERY),
        inedible_dry_kg_day: total_dry - edible_dry,
    }
}

/// Requirements to harvest `target_kg_day` of edible food per day from one crop.
#[derive(Clone, Debug, Default)]
pub struct YieldPlan {
    pub area_m2: f64,
    pub days_to_first_harvest: f64,
    pub water_consumed_kg_day: f64,
    pub water_circulated_kg_day: f64,
    pub light_mol_day: f64,
    pub led_kwh_day: f64,
    pub led_peak_kw: f64,
    pub o2_kg_day: f64,
    pub co2_kg_day: f64,
    pub kcal_day: f64,
}

pub fn plan_for_yield(c: &Crop, target_kg_day: f64, led_efficacy: f64) -> YieldPlan {
    let r = rates_per_m2(c, led_efficacy);
    let area = target_kg_day / r.edible_kg_day;
    YieldPlan {
        area_m2: area,
        days_to_first_harvest: c.cycle_days,
        water_consumed_kg_day: r.water_consumed_kg_day * area,
        water_circulated_kg_day: r.water_transpired_kg_day * area,
        light_mol_day: r.dli_mol * area,
        led_kwh_day: r.led_kwh_day * area,
        led_peak_kw: r.led_w_while_lit * area / 1000.0,
        o2_kg_day: r.o2_kg_day * area,
        co2_kg_day: r.co2_kg_day * area,
        kcal_day: r.kcal_day * area,
    }
}

/// Result of the crop-mix optimiser.
#[derive(Clone, Debug)]
pub struct CropMix {
    /// (crop id, area m²)
    pub areas: Vec<(&'static str, f64)>,
    pub kcal_day: f64,
    pub led_kwh_day: f64,
    pub area_m2: f64,
}

/// Linear programme, solved exactly by checking its corner points:
///   minimise   Σ energy_i · a_i
///   subject to Σ kcal_i · a_i ≥ K   (feed the crew)
///              Σ a_i ≤ A            (fits in the greenhouse)
///              a_i ≥ 0
/// With two constraints an optimum uses at most two crops, so trying every
/// single crop and every pair with both constraints tight finds it.
/// NOTE: calories only — a real diet also needs protein, fat and variety.
pub fn optimise_crop_mix(target_kcal_day: f64, max_area_m2: f64, led_efficacy: f64) -> Option<CropMix> {
    let r: Vec<CropRates> = CROPS.iter().map(|c| rates_per_m2(c, led_efficacy)).collect();
    let mut best: Option<CropMix> = None;
    let mut consider = |areas: Vec<(usize, f64)>| {
        if areas.iter().any(|(_, a)| *a < -1e-9) {
            return;
        }
        let area: f64 = areas.iter().map(|(_, a)| a).sum();
        let kcal: f64 = areas.iter().map(|(i, a)| r[*i].kcal_day * a).sum();
        if area > max_area_m2 + 1e-6 || kcal < target_kcal_day - 1e-6 {
            return;
        }
        let e: f64 = areas.iter().map(|(i, a)| r[*i].led_kwh_day * a).sum();
        if best.as_ref().is_none_or(|b| e < b.led_kwh_day) {
            best = Some(CropMix {
                areas: areas.iter().filter(|(_, a)| *a > 1e-9).map(|(i, a)| (CROPS[*i].id, *a)).collect(),
                kcal_day: kcal,
                led_kwh_day: e,
                area_m2: area,
            });
        }
    };
    for i in 0..CROPS.len() {
        consider(vec![(i, target_kcal_day / r[i].kcal_day)]);
        for j in i + 1..CROPS.len() {
            let (ki, kj) = (r[i].kcal_day, r[j].kcal_day);
            if (ki - kj).abs() > 1e-12 {
                // a_i + a_j = A ; ki a_i + kj a_j = K
                let ai = (target_kcal_day - kj * max_area_m2) / (ki - kj);
                consider(vec![(i, ai), (j, max_area_m2 - ai)]);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dli_and_led_power() {
        let c = crop("lettuce").unwrap();
        let r = rates_per_m2(c, 2.7);
        assert!((r.dli_mol - 16.992).abs() < 1e-6);
        assert!((r.led_w_while_lit - 295.0 / 2.7).abs() < 1e-9);
    }

    #[test]
    fn area_scales_linearly_with_target() {
        let c = crop("potato").unwrap();
        let a1 = plan_for_yield(c, 1.0, 2.7).area_m2;
        let a2 = plan_for_yield(c, 2.0, 2.7).area_m2;
        assert!((a2 - 2.0 * a1).abs() < 1e-9);
        assert!((a1 - 1000.0 / 105.0).abs() < 1e-9);
    }

    #[test]
    fn optimiser_meets_calories_within_area() {
        let mix = optimise_crop_mix(2500.0, 1000.0, 2.7).expect("feasible");
        assert!(mix.kcal_day >= 2500.0 - 1e-6 && mix.area_m2 <= 1000.0 + 1e-6);
        // Infeasible when the greenhouse is tiny.
        assert!(optimise_crop_mix(2500.0, 1.0, 2.7).is_none());
    }
}
