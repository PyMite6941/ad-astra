//! Moon base power and supplies, stepped hour by hour.
//!
//! Same idea as the rocket: a list of parts each add something every step.
//! Here they add watts instead of forces.
//!
//! What makes this version physical rather than just a spreadsheet:
//! the regenerative fuel cell (RFC) stores real kilograms of hydrogen and
//! oxygen. Spare power splits water (2 H2O -> 2 H2 + O2); in the dark the
//! fuel cell joins them back into water and electricity. Mass is conserved,
//! and a test checks that.
//!
//! Default numbers come from the team spreadsheet "Lunar South Pole Base —
//! Engineering & Logistics Calculator" (tabs 01, 03, 05 and 07).

use crate::constants::*;

/// Fixed facts about the base.
#[derive(Clone, Debug)]
pub struct BaseSpecs {
    /// Solar tower output in full sun (W). Tab 03: 15,000 W.
    pub solar_w: f64,
    /// Loads while the sun is up (W). Tab 03: 173,880 Wh/day / 24 h.
    pub day_load_w: f64,
    /// Priority 1 life-safety loads kept on in the dark (W).
    /// Tab 03: 83,160 Wh per 24 h of dark.
    pub critical_load_w: f64,
    /// FERGO exercise bike (Wh/day). Tab 09: about 800.
    pub bike_wh_per_day: f64,
    /// Share of electricity that ends up as hydrogen energy. Tab 03: 77%.
    pub electrolyzer_eff: f64,
    /// Share of hydrogen energy the fuel cell turns back into electricity. Tab 01: 65%.
    pub fuel_cell_eff: f64,
    /// Most power the electrolyzer can take (W). Not in the sheet yet, so the
    /// default is "no limit". Put the real stack rating here.
    pub electrolyzer_max_w: f64,
    /// Most power the fuel cell can give (W). Not in the sheet yet.
    pub fuel_cell_max_w: f64,
    /// Hydrogen the tanks can hold (kg).
    pub h2_tank_kg: f64,
    /// Water lost each day making breathing oxygen (kg/day). Tab 05: 1.836.
    pub o2_makeup_water_kg_day: f64,
    /// Solar output lost to dust each day (fraction, for example 0.0005).
    /// Default 0 until the team finds a source for a number.
    pub dust_loss_per_day: f64,
}

impl BaseSpecs {
    /// The design as the spreadsheet has it today.
    ///
    /// The tank holds 3.84 kg of H2: enough for the sheet's 83,160 Wh of
    /// darkness at 65% fuel cell efficiency (83,160 / (33,330 * 0.65)).
    /// Tab 07 says 7.7 kg because it divides by the efficiency twice.
    pub fn spreadsheet_design() -> Self {
        Self {
            solar_w: 15_000.0,
            day_load_w: 173_880.0 / 24.0,
            critical_load_w: 83_160.0 / 24.0,
            bike_wh_per_day: 800.0,
            electrolyzer_eff: 0.77,
            fuel_cell_eff: 0.65,
            electrolyzer_max_w: f64::INFINITY,
            fuel_cell_max_w: f64::INFINITY,
            h2_tank_kg: 83_160.0 / (H2_LHV_WH_PER_KG * 0.65),
            o2_makeup_water_kg_day: 1.836,
            dust_loss_per_day: 0.0,
        }
    }

    /// Electricity a full tank gives back (Wh).
    pub fn rfc_capacity_wh(&self) -> f64 {
        self.h2_tank_kg * H2_LHV_WH_PER_KG * self.fuel_cell_eff
    }
}

/// Kilograms of water split to make 1 kg of hydrogen (about 8.94).
pub fn water_per_kg_h2() -> f64 {
    MOLAR_MASS_H2O / MOLAR_MASS_H2
}

/// Kilograms of oxygen made with 1 kg of hydrogen (about 7.94).
pub fn o2_per_kg_h2() -> f64 {
    0.5 * MOLAR_MASS_O2 / MOLAR_MASS_H2
}

/// Everything that changes hour by hour.
#[derive(Clone, Debug)]
pub struct BaseState {
    pub hour: f64,
    pub h2_kg: f64,
    pub o2_kg: f64,
    /// Water inside the closed RFC loop (kg).
    pub rfc_water_kg: f64,
    /// Drinking/life-support water tank (kg). Goes down as O2 is made.
    pub water_kg: f64,
    /// Energy life support needed but could not get (Wh). Must stay 0.
    pub unmet_wh: f64,
    pub hours_short: u32,
    /// Lowest hydrogen level seen (kg).
    pub h2_min_kg: f64,
    /// Solar energy thrown away because storage was full or the
    /// electrolyzer was at its limit (Wh).
    pub wasted_wh: f64,
}

impl BaseState {
    /// Start with full hydrogen and oxygen tanks and `water_kg` of supplies.
    pub fn full(specs: &BaseSpecs, water_kg: f64) -> Self {
        Self {
            hour: 0.0,
            h2_kg: specs.h2_tank_kg,
            o2_kg: specs.h2_tank_kg * o2_per_kg_h2(),
            rfc_water_kg: 0.0,
            water_kg,
            unmet_wh: 0.0,
            hours_short: 0,
            h2_min_kg: specs.h2_tank_kg,
            wasted_wh: 0.0,
        }
    }

    /// Electricity left in the RFC (Wh).
    pub fn rfc_stored_wh(&self, specs: &BaseSpecs) -> f64 {
        self.h2_kg * H2_LHV_WH_PER_KG * specs.fuel_cell_eff
    }

    /// Hydrogen + oxygen + loop water. Should never change.
    pub fn rfc_loop_mass(&self) -> f64 {
        self.h2_kg + self.o2_kg + self.rfc_water_kg
    }
}

/// When the sun is up at the base.
pub trait SunSchedule {
    fn name(&self) -> String;
    fn is_sunlit(&self, hour: f64) -> bool;
}

/// Dark stretches given as (start hour, length in hours).
pub struct Eclipses(pub Vec<(f64, f64)>);
impl SunSchedule for Eclipses {
    fn name(&self) -> String {
        let parts: Vec<String> = self
            .0
            .iter()
            .map(|(start, len)| format!("{len:.0} h from day {:.1}", start / 24.0))
            .collect();
        if parts.is_empty() { "always sunlit".into() } else { format!("dark {}", parts.join(", ")) }
    }
    fn is_sunlit(&self, hour: f64) -> bool {
        !self.0.iter().any(|&(start, len)| hour >= start && hour < start + len)
    }
}

/// One part of the base. Positive watts = makes power, negative = uses it.
pub trait Subsystem {
    fn name(&self) -> &str;
    fn power_w(&self, state: &BaseState, specs: &BaseSpecs, sunlit: bool) -> f64;
}

pub struct SolarTower;
impl Subsystem for SolarTower {
    fn name(&self) -> &str { "Vertical solar tower" }
    fn power_w(&self, s: &BaseState, specs: &BaseSpecs, sunlit: bool) -> f64 {
        if !sunlit {
            return 0.0;
        }
        let days = s.hour / 24.0;
        specs.solar_w * (1.0 - specs.dust_loss_per_day).powf(days)
    }
}

pub struct HabitatLoads;
impl Subsystem for HabitatLoads {
    fn name(&self) -> &str { "Habitat loads" }
    fn power_w(&self, _s: &BaseState, specs: &BaseSpecs, sunlit: bool) -> f64 {
        // In the dark the crew sheds everything except priority 1.
        if sunlit { -specs.day_load_w } else { -specs.critical_load_w }
    }
}

pub struct ExerciseBike;
impl Subsystem for ExerciseBike {
    fn name(&self) -> &str { "FERGO exercise bike" }
    fn power_w(&self, _s: &BaseState, specs: &BaseSpecs, _sunlit: bool) -> f64 {
        specs.bike_wh_per_day / 24.0
    }
}

/// The parts the spreadsheet design has.
pub fn default_parts() -> Vec<&'static dyn Subsystem> {
    vec![&SolarTower, &HabitatLoads, &ExerciseBike]
}

/// Moves the base forward by `dt_h` hours.
pub fn step(s: &mut BaseState, specs: &BaseSpecs, sun: &dyn SunSchedule, parts: &[&dyn Subsystem], dt_h: f64) {
    let sunlit = sun.is_sunlit(s.hour);
    let net_w: f64 = parts.iter().map(|p| p.power_w(s, specs, sunlit)).sum();

    if net_w >= 0.0 {
        // Spare power: split loop water into H2 and O2, up to the stack
        // rating and the tank size.
        let into_stack_w = net_w.min(specs.electrolyzer_max_w);
        let h2_made = into_stack_w * dt_h * specs.electrolyzer_eff / H2_LHV_WH_PER_KG;
        let room = (specs.h2_tank_kg - s.h2_kg).max(0.0);
        let h2 = h2_made.min(room);
        s.h2_kg += h2;
        s.o2_kg += h2 * o2_per_kg_h2();
        s.rfc_water_kg -= h2 * water_per_kg_h2();
        let used_wh = h2 * H2_LHV_WH_PER_KG / specs.electrolyzer_eff;
        s.wasted_wh += net_w * dt_h - used_wh;
    } else {
        // Short of power: run the fuel cell, up to its rating and the H2 left.
        let need_w = -net_w;
        let cell_w = need_w.min(specs.fuel_cell_max_w);
        let h2_wanted = cell_w * dt_h / (H2_LHV_WH_PER_KG * specs.fuel_cell_eff);
        let h2 = h2_wanted.min(s.h2_kg);
        s.h2_kg -= h2;
        s.o2_kg -= h2 * o2_per_kg_h2();
        s.rfc_water_kg += h2 * water_per_kg_h2();
        let delivered_wh = h2 * H2_LHV_WH_PER_KG * specs.fuel_cell_eff;
        let short_wh = need_w * dt_h - delivered_wh;
        if short_wh > 1e-6 {
            s.unmet_wh += short_wh;
            s.hours_short += dt_h.round().max(1.0) as u32;
        }
    }
    s.h2_min_kg = s.h2_min_kg.min(s.h2_kg);
    s.water_kg -= specs.o2_makeup_water_kg_day / 24.0 * dt_h;
    s.hour += dt_h;
}

/// Runs the base for `hours` and returns the final state.
pub fn run(
    specs: &BaseSpecs,
    sun: &dyn SunSchedule,
    parts: &[&dyn Subsystem],
    hours: f64,
    dt_h: f64,
    water_kg: f64,
) -> BaseState {
    let mut s = BaseState::full(specs, water_kg);
    while s.hour < hours - 1e-9 {
        step(&mut s, specs, sun, parts, dt_h);
    }
    s
}

/// Smallest H2 tank (kg) that gets through the run with no shortfall,
/// found by binary search.
pub fn smallest_h2_tank_kg(base: &BaseSpecs, sun: &dyn SunSchedule, parts: &[&dyn Subsystem], hours: f64) -> f64 {
    let (mut lo, mut hi) = (0.0_f64, 1_000.0_f64);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        let specs = BaseSpecs { h2_tank_kg: mid, ..base.clone() };
        if run(&specs, sun, parts, hours, 1.0, 1_000.0).unmet_wh > 0.0 { lo = mid } else { hi = mid }
    }
    hi
}

/// Rough RFC mass using tab 07's own rules: O2 = 8 x H2 (stoichiometric),
/// tanks = 1.45 x gas, plus 85 kg of stacks and plumbing.
pub fn rfc_mass_kg(h2_kg: f64) -> f64 {
    let gas = h2_kg + 8.0 * h2_kg;
    gas + 1.45 * gas + 85.0
}
