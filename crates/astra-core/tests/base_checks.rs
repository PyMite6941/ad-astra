//! Checks the moon base model against the team spreadsheet and basic physics.

use astra_core::base::*;

const MISSION_H: f64 = 37.0 * 24.0;

#[test]
fn spreadsheet_case_one_day_of_dark_works() {
    let specs = BaseSpecs::spreadsheet_design();
    let sun = Eclipses(vec![(20.0 * 24.0, 24.0)]);
    let end = run(&specs, &sun, &default_parts(), MISSION_H, 1.0, 500.0);
    assert_eq!(end.unmet_wh, 0.0);
}

#[test]
fn four_and_a_half_day_eclipse_runs_the_fuel_cell_dry() {
    let specs = BaseSpecs::spreadsheet_design();
    let sun = Eclipses(vec![(20.0 * 24.0, 108.0)]);
    let end = run(&specs, &sun, &default_parts(), MISSION_H, 1.0, 500.0);
    assert!(end.unmet_wh > 250_000.0, "only {} Wh short", end.unmet_wh);
}

#[test]
fn spreadsheet_rfc_capacity_is_83_160_wh() {
    let specs = BaseSpecs::spreadsheet_design();
    assert!((specs.rfc_capacity_wh() - 83_160.0).abs() < 1e-6);
}

#[test]
fn water_for_oxygen_matches_tab_05() {
    let specs = BaseSpecs::spreadsheet_design();
    let end = run(&specs, &Eclipses(vec![]), &default_parts(), MISSION_H, 1.0, 100.0);
    assert!((100.0 - end.water_kg - 67.9).abs() < 0.1); // tab 05: 67.9 kg
}

#[test]
fn fuel_cell_loop_never_gains_or_loses_mass() {
    let specs = BaseSpecs::spreadsheet_design();
    let sun = Eclipses(vec![(5.0 * 24.0, 30.0), (12.0 * 24.0, 108.0)]);
    let mut s = BaseState::full(&specs, 100.0);
    let m0 = s.rfc_loop_mass();
    while s.hour < MISSION_H {
        step(&mut s, &specs, &sun, &default_parts(), 1.0);
        assert!((s.rfc_loop_mass() - m0).abs() < 1e-9);
    }
}

#[test]
fn splitting_water_follows_the_chemistry() {
    // 2 H2O -> 2 H2 + O2: 1 kg of H2 needs about 8.94 kg of water
    // and comes with about 7.94 kg of O2.
    assert!((water_per_kg_h2() - 8.936).abs() < 0.01);
    assert!((o2_per_kg_h2() - 7.936).abs() < 0.01);
    assert!((water_per_kg_h2() - 1.0 - o2_per_kg_h2()).abs() < 1e-12);
}

#[test]
fn a_small_electrolyzer_cannot_refill_in_time() {
    // Even a big enough tank fails if the electrolyzer is too small to
    // refill it between eclipses.
    let big_tank = BaseSpecs { h2_tank_kg: 20.0, ..BaseSpecs::spreadsheet_design() };
    let small_stack = BaseSpecs { electrolyzer_max_w: 1_000.0, ..big_tank.clone() };
    let sun = Eclipses(vec![(5.0 * 24.0, 108.0), (14.0 * 24.0, 108.0)]);
    let ok = run(&big_tank, &sun, &default_parts(), MISSION_H, 1.0, 500.0);
    let bad = run(&small_stack, &sun, &default_parts(), MISSION_H, 1.0, 500.0);
    assert_eq!(ok.unmet_wh, 0.0);
    assert!(bad.unmet_wh > 0.0);
}
