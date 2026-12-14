//! Run with: cargo run -p astra-core --example moonbase
use astra_core::base::*;

fn report(title: &str, specs: &BaseSpecs, sun: &dyn SunSchedule) {
    let parts = default_parts();
    let end = run(specs, sun, &parts, 37.0 * 24.0, 1.0, 500.0);
    println!("--- {title}");
    println!("    sun: {}", sun.name());
    println!(
        "    H2 tank: {:.1} kg ({:.0} Wh)   lowest: {:.2} kg",
        specs.h2_tank_kg, specs.rfc_capacity_wh(), end.h2_min_kg
    );
    println!("    life-support energy missing: {:.0} Wh over {} h", end.unmet_wh, end.hours_short);
    println!("    water lost: {:.1} kg   solar thrown away: {:.0} kWh", 500.0 - end.water_kg, end.wasted_wh / 1000.0);
    println!("    result: {}", if end.unmet_wh == 0.0 { "OK" } else { "FAILS" });
}

fn main() {
    let old = BaseSpecs::sized_for_24h_dark();
    let design = BaseSpecs::spreadsheet_design();
    let one_day = Eclipses(vec![(20.0 * 24.0, 24.0)]);
    let long = Eclipses(vec![(20.0 * 24.0, 108.0)]);
    let two = Eclipses(vec![(10.0 * 24.0, 108.0), (19.0 * 24.0, 108.0)]);
    let back_to_back = Eclipses(vec![(10.0 * 24.0, 108.0), (18.0 * 24.0, 108.0)]);

    report("A. Old 24 h tank, 24 h of dark", &old, &one_day);
    report("B. Old 24 h tank, 4.5-day eclipse", &old, &long);
    report("C. Current sheet design, 4.5-day eclipse", &design, &long);
    report("D. Two 4.5-day eclipses, 4.5 sunlit days between", &design, &two);
    report("E. Two 4.5-day eclipses, only 3.5 sunlit days between", &design, &back_to_back);

    let need = smallest_h2_tank_kg(&design, &long, &default_parts(), 37.0 * 24.0);
    let (supply, demand) = design.average_daily_balance(0.86);
    println!("\nSmallest tank for one 4.5-day eclipse: {need:.2} kg H2 (sheet: 17.27 kg).");
    println!(
        "RFC mass {:.0} kg, gas volume {:.2} m3, refill {:.1} sunlit days.",
        rfc_mass_kg(design.h2_tank_kg),
        rfc_gas_volume_m3(design.h2_tank_kg),
        design.refill_sunlit_days()
    );
    println!("Average day over the lunar cycle: {supply:.0} Wh in, {demand:.0} Wh needed.");
    println!("E fails because refilling takes about 4 sunlit days: two long nights need at least that much sun between them.");
}
