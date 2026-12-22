//! Life-support planner: chooses how much of each option to use so the crew
//! gets its oxygen, its CO₂ removed and (optionally) part of its food, at the
//! lowest power or the lowest water use.
//!
//! Each OPTION is one decision variable xᵢ ≥ 0 in its own unit:
//!   kg O₂/day from a machine path (electrolysis, MOXIE, ISRU …),
//!   kg CO₂/day through a scrubber,
//!   m² of a crop or of algae.
//! Every unit has fixed EFFECTS: O₂ made, CO₂ removed, kcal grown, water used,
//! power drawn, regolith dug, grow area taken. The plan is the linear programme
//!
//!   minimise   Σ powerᵢ·xᵢ            (or Σ waterᵢ·xᵢ)
//!   subject to Σ o2ᵢ·xᵢ    ≥ O₂ needed
//!              Σ co2ᵢ·xᵢ   ≥ CO₂ to remove
//!              Σ kcalᵢ·xᵢ  ≥ food to grow
//!              Σ areaᵢ·xᵢ  ≤ grow area available
//!              Σ powerᵢ·xᵢ ≤ power budget
//!              xᵢ ≤ installed capacity of option i
//! solved exactly by `optimize::minimize`. Linear means "twice the area does
//! twice the work": true for steady-state averages, not for start-up (a crop's
//! first harvest still takes one full growing cycle).

use super::optimize::{Cmp, Constraint, LpResult, minimize};

/// What one unit of an option does, per day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    pub o2_kg: f64,
    pub co2_removed_kg: f64,
    pub kcal: f64,
    pub water_kg: f64,
    /// Average electrical power, kW.
    pub power_kw: f64,
    pub regolith_kg: f64,
    pub area_m2: f64,
}

impl Effects {
    fn add_scaled(&mut self, e: &Effects, k: f64) {
        self.o2_kg += e.o2_kg * k;
        self.co2_removed_kg += e.co2_removed_kg * k;
        self.kcal += e.kcal * k;
        self.water_kg += e.water_kg * k;
        self.power_kw += e.power_kw * k;
        self.regolith_kg += e.regolith_kg * k;
        self.area_m2 += e.area_m2 * k;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlanOption {
    pub name: String,
    /// Unit of the decision variable, for display ("kg O₂/day", "m²" …).
    pub unit: &'static str,
    pub per_unit: Effects,
    /// Most units that may be used (installed capacity); INFINITY = unlimited.
    pub max_units: f64,
    /// True if this option is already built into the design.
    pub installed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    MinPower,
    MinWater,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Needs {
    pub o2_kg_day: f64,
    pub co2_kg_day: f64,
    pub kcal_day: f64,
    pub max_area_m2: f64,
    pub power_budget_kw: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Units of each option (same order as the options given).
    pub units: Vec<f64>,
    pub totals: Effects,
    /// False if no plan fits the power budget: this plan ignores the budget.
    pub within_power: bool,
}

/// Why no plan exists, worded for the user.
#[derive(Clone, Debug, PartialEq)]
pub enum NoPlan {
    /// Even ignoring power, the options can't cover the needs.
    NotEnoughCapacity,
    Unbounded,
}

pub fn plan(options: &[PlanOption], needs: &Needs, goal: Goal) -> Result<Plan, NoPlan> {
    match solve(options, needs, goal, true) {
        Ok(p) => Ok(p),
        Err(NoPlan::NotEnoughCapacity) => solve(options, needs, goal, false).map(|mut p| {
            p.within_power = false;
            p
        }),
        Err(e) => Err(e),
    }
}

fn solve(options: &[PlanOption], needs: &Needs, goal: Goal, power_limited: bool) -> Result<Plan, NoPlan> {
    let n = options.len();
    let col = |f: &dyn Fn(&Effects) -> f64| options.iter().map(|o| f(&o.per_unit)).collect::<Vec<f64>>();
    let mut cons = vec![
        Constraint::new(col(&|e| e.o2_kg), Cmp::Ge, needs.o2_kg_day.max(0.0)),
        Constraint::new(col(&|e| e.co2_removed_kg), Cmp::Ge, needs.co2_kg_day.max(0.0)),
        Constraint::new(col(&|e| e.kcal), Cmp::Ge, needs.kcal_day.max(0.0)),
        Constraint::new(col(&|e| e.area_m2), Cmp::Le, needs.max_area_m2.max(0.0)),
    ];
    if power_limited {
        cons.push(Constraint::new(col(&|e| e.power_kw), Cmp::Le, needs.power_budget_kw.max(0.0)));
    }
    for (i, o) in options.iter().enumerate() {
        if o.max_units.is_finite() {
            let mut row = vec![0.0; n];
            row[i] = 1.0;
            cons.push(Constraint::new(row, Cmp::Le, o.max_units.max(0.0)));
        }
    }
    // The goal, with a tiny weight on the other quantity to break ties sensibly.
    let cost: Vec<f64> = options
        .iter()
        .map(|o| match goal {
            Goal::MinPower => o.per_unit.power_kw + 1e-6 * o.per_unit.water_kg.max(0.0),
            Goal::MinWater => o.per_unit.water_kg + 1e-6 * o.per_unit.power_kw,
        })
        .collect();
    match minimize(&cost, &cons) {
        LpResult::Optimal { x, .. } => {
            let mut totals = Effects::default();
            for (o, xi) in options.iter().zip(&x) {
                totals.add_scaled(&o.per_unit, *xi);
            }
            Ok(Plan { units: x, totals, within_power: true })
        }
        LpResult::Infeasible => Err(NoPlan::NotEnoughCapacity),
        LpResult::Unbounded => Err(NoPlan::Unbounded),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(name: &str, kwh_per_kg: f64, water: f64, max: f64) -> PlanOption {
        PlanOption {
            name: name.into(),
            unit: "kg O₂/day",
            per_unit: Effects { o2_kg: 1.0, power_kw: kwh_per_kg / 24.0, water_kg: water, ..Default::default() },
            max_units: max,
            installed: true,
        }
    }
    fn scrubber() -> PlanOption {
        PlanOption { name: "scrubber".into(), unit: "kg CO₂/day", per_unit: Effects { co2_removed_kg: 1.0, power_kw: 1.0 / 24.0, ..Default::default() }, max_units: 10.0, installed: true }
    }
    fn needs(o2: f64, co2: f64) -> Needs {
        Needs { o2_kg_day: o2, co2_kg_day: co2, kcal_day: 0.0, max_area_m2: 0.0, power_budget_kw: 100.0 }
    }

    #[test]
    fn uses_cheapest_capacity_first() {
        let opts = vec![machine("cheap", 7.0, 1.1, 2.0), machine("pricey", 30.0, 0.0, 10.0), scrubber()];
        let p = plan(&opts, &needs(3.0, 4.0), Goal::MinPower).unwrap();
        assert!((p.units[0] - 2.0).abs() < 1e-9 && (p.units[1] - 1.0).abs() < 1e-9, "{:?}", p.units);
        assert!((p.units[2] - 4.0).abs() < 1e-9);
        let p = plan(&opts, &needs(3.0, 4.0), Goal::MinWater).unwrap();
        assert!(p.units[0] < 1e-9);
    }

    #[test]
    fn algae_does_two_jobs_at_once() {
        // Algae make O₂ AND remove CO₂, so with a cheap enough light they replace
        // both the electrolyser and the scrubber.
        let algae = PlanOption {
            name: "algae".into(),
            unit: "m²",
            per_unit: Effects { o2_kg: 0.05, co2_removed_kg: 0.069, power_kw: 0.1, area_m2: 1.0, ..Default::default() },
            max_units: f64::INFINITY,
            installed: false,
        };
        let opts = vec![machine("electrolysis", 200.0, 1.1, 10.0), scrubber(), algae];
        let mut n = needs(1.0, 1.38);
        n.max_area_m2 = 100.0;
        let p = plan(&opts, &n, Goal::MinPower).unwrap();
        assert!((p.units[2] - 20.0).abs() < 1e-6, "{:?}", p.units);
        assert!(p.totals.o2_kg >= 1.0 - 1e-9 && p.totals.co2_removed_kg >= 1.38 - 1e-9);
    }

    #[test]
    fn over_budget_and_impossible_cases() {
        let opts = vec![machine("only", 24.0, 0.0, 10.0), scrubber()];
        let mut n = needs(5.0, 0.0);
        n.power_budget_kw = 1.0; // needs 5 kW
        let p = plan(&opts, &n, Goal::MinPower).unwrap();
        assert!(!p.within_power && (p.totals.power_kw - 5.0).abs() < 1e-9);
        assert_eq!(plan(&opts, &needs(50.0, 0.0), Goal::MinPower), Err(NoPlan::NotEnoughCapacity));
    }
}
