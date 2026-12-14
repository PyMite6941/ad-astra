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
fn old_24_hour_tank_runs_dry_in_a_four_and_a_half_day_eclipse() {
    let specs = BaseSpecs::sized_for_24h_dark();
    let sun = Eclipses(vec![(20.0 * 24.0, 108.0)]);
    let end = run(&specs, &sun, &default_parts(), MISSION_H, 1.0, 500.0);
    assert!(end.unmet_wh > 250_000.0, "only {} Wh short", end.unmet_wh);
}

#[test]
fn spreadsheet_design_gets_through_a_four_and_a_half_day_eclipse() {
    let specs = BaseSpecs::spreadsheet_design();
    let sun = Eclipses(vec![(20.0 * 24.0, 108.0)]);
    let end = run(&specs, &sun, &default_parts(), MISSION_H, 1.0, 500.0);
    assert_eq!(end.unmet_wh, 0.0);
}

#[test]
fn spreadsheet_design_matches_tab_07() {
    let specs = BaseSpecs::spreadsheet_design();
    assert!((specs.rfc_capacity_wh() - 374_220.0).abs() < 1e-6); // B2
    assert!((specs.h2_tank_kg - 17.27).abs() < 0.01); // B7
    assert!((rfc_mass_kg(specs.h2_tank_kg) - 463.3).abs() < 0.5); // B12
    assert!((rfc_gas_volume_m3(specs.h2_tank_kg) - 2.61).abs() < 0.01); // B13
}

#[test]
fn old_24_hour_tank_holds_83_160_wh() {
    let specs = BaseSpecs::sized_for_24h_dark();
    assert!((specs.rfc_capacity_wh() - 83_160.0).abs() < 1e-6);
}

#[test]
fn refill_and_average_energy_match_tab_03() {
    let specs = BaseSpecs::spreadsheet_design();
    // Sheet rounds the round trip to 50%; 0.77 x 0.65 = 50.05%, so allow a little.
    assert!((specs.refill_sunlit_days() - 4.02).abs() < 0.02, "{}", specs.refill_sunlit_days());
    let (supply, demand) = specs.average_daily_balance(0.86);
    assert!((supply - 309_600.0).abs() < 1.0);
    assert!((demand - 172_822.0).abs() < 50.0, "{demand}");
}

#[test]
fn water_makeup_matches_tab_05() {
    let specs = BaseSpecs::spreadsheet_design();
    assert!((specs.water_makeup_kg_day() - 4.61).abs() < 0.005); // B8
    let end = run(&specs, &Eclipses(vec![]), &default_parts(), MISSION_H, 1.0, 500.0);
    assert!((500.0 - end.water_kg - 4.606 * 37.0).abs() < 0.1);
    // Of that, the part used for breathing oxygen is tab 05's 67.9 kg.
    assert!((specs.o2_makeup_water_kg_day * 37.0 - 67.9).abs() < 0.1);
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
