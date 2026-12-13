//! Run with: cargo run -p astra-core --example moonbase
use astra_core::base::*;

fn report(title: &str, specs: &BaseSpecs, sun: &dyn SunSchedule) {
    let parts = default_parts();
    let end = run(specs, sun, &parts, 37.0 * 24.0, 1.0, 100.0);
    println!("--- {title}");
    println!("    sun: {}", sun.name());
    println!(
        "    H2 tank: {:.1} kg ({:.0} Wh)   lowest: {:.2} kg",
        specs.h2_tank_kg, specs.rfc_capacity_wh(), end.h2_min_kg
    );
    println!("    life-support energy missing: {:.0} Wh over {} h", end.unmet_wh, end.hours_short);
    println!("    water used for O2: {:.1} kg   solar thrown away: {:.0} kWh", 100.0 - end.water_kg, end.wasted_wh / 1000.0);
    println!("    result: {}", if end.unmet_wh == 0.0 { "OK" } else { "FAILS" });
}

fn main() {
    let design = BaseSpecs::spreadsheet_design();
    let one_day = Eclipses(vec![(20.0 * 24.0, 24.0)]);
    let long = Eclipses(vec![(20.0 * 24.0, 108.0)]);
    let two = Eclipses(vec![(10.0 * 24.0, 108.0), (18.0 * 24.0, 108.0)]);

    report("A. Spreadsheet design, 24 h of dark", &design, &one_day);
    report("B. Spreadsheet design, 4.5-day eclipse", &design, &long);

    let need = smallest_h2_tank_kg(&design, &long, &default_parts(), 37.0 * 24.0);
    let fixed = BaseSpecs { h2_tank_kg: need, ..design.clone() };
    report("C. Tank made big enough for 4.5 days", &fixed, &long);
    report("D. That tank, two 4.5-day eclipses 8 days apart", &fixed, &two);

    println!(
        "\nH2 needed: {:.1} kg (sheet: 3.84 kg usable). RFC mass by tab 07 rules: {:.0} kg (sheet: 254 kg).",
        need,
        rfc_mass_kg(need)
    );
}
