//! The design numbers the models are built from.
//!
//! Defaults come from the team spreadsheet "Lunar South Pole Base —
//! Engineering & Logistics Calculator" where it has a number. Where it has
//! none, the default is marked ASSUMPTION: replace it when the team decides.
//!
//! A teammate who doesn't write Rust can change any of these in a plain text
//! file (see `designs/default.txt`) and run the exporter again.

use astra_core::base::{self, BaseSpecs};

#[derive(Clone, Debug)]
pub struct BaseDesign {
    // ---- crew and habitat ----
    /// Crew size. Sheet 01_Assumptions A01.
    pub crew: f64,
    /// Free living space each person needs, in m^3. NASA TP-2015-218564
    /// ("Defining the Required Net Habitable Volume for Long-Duration
    /// Exploration Missions") arrives at about 25 m^3 per crew member.
    pub habitable_volume_per_crew_m3: f64,
    /// Share of the pressurised volume left free once equipment, racks and
    /// storage are in. ASSUMPTION.
    pub habitable_fraction: f64,
    /// Outside diameter of the inflated habitat. ASSUMPTION.
    pub habitat_diameter_m: f64,
    /// Regolith piled over the habitat for radiation shielding (kg). Sheet 02.
    pub berm_mass_kg: f64,
    /// Bulk density of piled regolith (kg/m^3). Sheet 02: 85,000 kg in 56.7 m^3.
    pub regolith_density_kg_m3: f64,
    /// Airlock chamber, inside the regolith cover. ASSUMPTION.
    pub airlock_diameter_m: f64,
    pub airlock_length_m: f64,

    // ---- power ----
    /// Rated solar output (W). Sheet 01 A18.
    pub solar_w: f64,
    /// Number of masts and their height. Sheet 01 A18: dual 20 m masts.
    pub mast_count: f64,
    pub mast_height_m: f64,
    /// Sunlight above the atmosphere (W/m^2), the solar constant.
    pub solar_constant_w_m2: f64,
    /// Share of sunlight the cells turn into power. About 30% for
    /// triple-junction space cells. ASSUMPTION.
    pub cell_efficiency: f64,
    /// Share of the blanket covered by cells. ASSUMPTION.
    pub cell_packing: f64,
    /// Width of each solar blanket. ASSUMPTION.
    pub blanket_width_m: f64,
    /// Gap between the ground and the bottom of the blanket, to stay above
    /// dust kicked up nearby. ASSUMPTION.
    pub blanket_ground_clearance_m: f64,
    /// Distance from the habitat to the solar tower. ASSUMPTION; the sheet
    /// only says the power cable (TYMPO tether) is 2 km long.
    pub tower_distance_m: f64,
    pub tether_length_m: f64,

    // ---- fuel cell tanks ----
    pub h2_kg: f64,
    pub o2_kg: f64,
    /// Gas densities at storage pressure (kg/m^3). Sheet 01 A25, A26.
    pub h2_density_kg_m3: f64,
    pub o2_density_kg_m3: f64,
    /// Storage pressure (Pa). Sheet 07: 12.4 MPa.
    pub tank_pressure_pa: f64,
    /// Burst pressure over working pressure. ASSUMPTION (1.5 is common for
    /// crewed pressure vessels, check the NASA standard you cite).
    pub tank_burst_factor: f64,
    /// Allowed stress in the carbon fibre wrap (Pa). ASSUMPTION.
    pub tank_wall_stress_pa: f64,
    /// Density of the carbon fibre wrap (kg/m^3). ASSUMPTION.
    pub tank_wall_density_kg_m3: f64,
    /// Inside diameter of each tank and how many tanks of each gas.
    pub tank_diameter_m: f64,
    pub h2_tank_count: f64,
    pub o2_tank_count: f64,

    // ---- heat ----
    /// Heat to get rid of (W). Nearly all electrical power ends up as heat,
    /// so this is sheet 03's continuous average load.
    pub heat_load_w: f64,
    /// Heat each m^2 of radiator gets rid of (W/m^2). Sheet 01 A08.
    pub radiator_flux_w_m2: f64,
    pub radiator_height_m: f64,
    pub radiator_panel_count: f64,

    // ---- greenhouse ----
    /// Growing area (m^2). Sheet 06.
    pub grow_area_m2: f64,
    /// Tray size and racks. ASSUMPTION.
    pub tray_length_m: f64,
    pub tray_width_m: f64,
    pub tiers_per_rack: f64,
    pub tier_spacing_m: f64,

    // ---- boxes sized from sheet 02 volumes (m^3) ----
    pub battery_volume_m3: f64,
    pub eclss_volume_m3: f64,
    pub isru_volume_m3: f64,
    pub flywheel_volume_m3: f64,

    // ---- other ----
    /// Comms dish diameter. ASSUMPTION.
    pub dish_diameter_m: f64,
    /// Where the lander sets down, away from the base so its exhaust does
    /// not blast regolith into it. ASSUMPTION.
    pub lander_distance_m: f64,
    /// Starship HLS outer size. Sheet 11: 9 m wide, 50 to 52 m tall.
    pub lander_diameter_m: f64,
    pub lander_height_m: f64,
}

impl Default for BaseDesign {
    fn default() -> Self {
        let rfc = BaseSpecs::spreadsheet_design();
        Self {
            crew: 4.0,
            habitable_volume_per_crew_m3: 25.0,
            habitable_fraction: 0.6,
            habitat_diameter_m: 6.0,
            berm_mass_kg: 85_000.0,
            regolith_density_kg_m3: 85_000.0 / 56.7,
            airlock_diameter_m: 2.0,
            airlock_length_m: 3.0,

            solar_w: rfc.solar_w,
            mast_count: 2.0,
            mast_height_m: 20.0,
            solar_constant_w_m2: 1361.0,
            cell_efficiency: 0.30,
            cell_packing: 0.90,
            blanket_width_m: 2.0,
            blanket_ground_clearance_m: 5.0,
            tower_distance_m: 60.0,
            tether_length_m: 2_000.0,

            h2_kg: rfc.h2_tank_kg,
            o2_kg: rfc.h2_tank_kg * base::o2_per_kg_h2(),
            h2_density_kg_m3: base::H2_DENSITY_STORAGE,
            o2_density_kg_m3: base::O2_DENSITY_STORAGE,
            tank_pressure_pa: 12.4e6,
            tank_burst_factor: 1.5,
            tank_wall_stress_pa: 1.0e9,
            tank_wall_density_kg_m3: 1_550.0,
            tank_diameter_m: 0.6,
            h2_tank_count: 4.0,
            o2_tank_count: 2.0,

            heat_load_w: 8_145.0,
            radiator_flux_w_m2: 350.0,
            radiator_height_m: 2.0,
            radiator_panel_count: 2.0,

            grow_area_m2: 18.0,
            tray_length_m: 2.0,
            tray_width_m: 0.6,
            tiers_per_rack: 4.0,
            tier_spacing_m: 0.5,

            battery_volume_m3: 2.8,
            eclss_volume_m3: 3.2,
            isru_volume_m3: 3.2,
            flywheel_volume_m3: 0.6,

            dish_diameter_m: 1.0,
            lander_distance_m: 1_000.0,
            lander_diameter_m: 9.0,
            lander_height_m: 50.0,
        }
    }
}

/// Lists every setting name with a pointer to its field, so the text file
/// reader and the "unknown name" message stay in step automatically.
macro_rules! fields {
    ($($name:ident),* $(,)?) => {
        impl BaseDesign {
            /// Every setting name a design file can use.
            pub const NAMES: &'static [&'static str] = &[$(stringify!($name)),*];

            fn field_mut(&mut self, name: &str) -> Option<&mut f64> {
                match name { $(stringify!($name) => Some(&mut self.$name),)* _ => None }
            }

            /// Every setting and its value, for the spec sheet.
            pub fn values(&self) -> Vec<(&'static str, f64)> {
                vec![$((stringify!($name), self.$name)),*]
            }
        }
    };
}

fields!(
    crew, habitable_volume_per_crew_m3, habitable_fraction, habitat_diameter_m, berm_mass_kg,
    regolith_density_kg_m3, airlock_diameter_m, airlock_length_m, solar_w, mast_count, mast_height_m,
    solar_constant_w_m2, cell_efficiency, cell_packing, blanket_width_m, blanket_ground_clearance_m,
    tower_distance_m, tether_length_m, h2_kg, o2_kg, h2_density_kg_m3, o2_density_kg_m3,
    tank_pressure_pa, tank_burst_factor, tank_wall_stress_pa, tank_wall_density_kg_m3,
    tank_diameter_m, h2_tank_count, o2_tank_count, heat_load_w, radiator_flux_w_m2,
    radiator_height_m, radiator_panel_count, grow_area_m2, tray_length_m, tray_width_m,
    tiers_per_rack, tier_spacing_m, battery_volume_m3, eclss_volume_m3, isru_volume_m3,
    flywheel_volume_m3, dish_diameter_m, lander_distance_m, lander_diameter_m, lander_height_m,
);

impl BaseDesign {
    /// Starts from the defaults and applies a design file: one
    /// `name = value` per line, `#` starts a comment. Unknown names and bad
    /// numbers are errors, so a typo can't be silently ignored.
    pub fn from_text(text: &str) -> Result<Self, String> {
        let mut d = Self::default();
        for (n, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let (name, value) = line
                .split_once('=')
                .ok_or_else(|| format!("line {}: expected `name = value`, got `{line}`", n + 1))?;
            let (name, value) = (name.trim(), value.trim().replace('_', ""));
            let v: f64 = value.parse().map_err(|_| format!("line {}: `{value}` is not a number", n + 1))?;
            match d.field_mut(name) {
                Some(f) => *f = v,
                None => return Err(format!("line {}: unknown setting `{name}`. Known settings: {}", n + 1, Self::NAMES.join(", "))),
            }
        }
        Ok(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_design_file_changes_only_what_it_names() {
        let d = BaseDesign::from_text("# bigger habitat\nhabitat_diameter_m = 8\ncrew = 6 # more people\n").unwrap();
        assert_eq!(d.habitat_diameter_m, 8.0);
        assert_eq!(d.crew, 6.0);
        assert_eq!(d.solar_w, BaseDesign::default().solar_w);
    }

    #[test]
    fn a_typo_is_an_error_not_ignored() {
        let err = BaseDesign::from_text("habitat_diamter_m = 8").unwrap_err();
        assert!(err.contains("unknown setting"));
        assert!(BaseDesign::from_text("crew = four").is_err());
    }

    #[test]
    fn defaults_follow_the_fixed_spreadsheet() {
        let d = BaseDesign::default();
        assert!((d.h2_kg - 17.27).abs() < 0.01);
        assert!((d.regolith_density_kg_m3 - 1499.1).abs() < 0.1);
    }
}
