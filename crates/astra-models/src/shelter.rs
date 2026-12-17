//! The emergency tent, the habitat's wall layers, the light inside wall
//! panels and their beetle-style joints.
//!
//! These are teaching models: every number is shown with how it was worked
//! out, and every number nobody has decided yet is marked ASSUMPTION, so the
//! team can replace it. The ladder tasks 5.1 to 5.18 are where the team
//! checks them.
//!
//! The physics used:
//! - Heat leaks through foil (multi-layer insulation, MLI) only by
//!   radiation, because there is no air on the Moon to carry it. With N
//!   thin foil layers, each with emissivity e, the leak is
//!   q = sigma (T_in^4 - T_out^4) / ((N + 1)(2/e - 1)) watts per m^2.
//!   Real blankets leak more than that (seams, squashed layers), so the
//!   answer is multiplied by `mli_seam_factor`.
//! - People make heat: about 100 W each at rest.
//! - A fuel cell turns hydrogen and oxygen into electricity, water and
//!   heat, with no flame. Hydrogen holds 33,330 Wh per kg (its lower
//!   heating value) and the sheet's fuel cell turns 65% of that into
//!   electricity.
//! - Lithium hydroxide soaks up carbon dioxide:
//!   2 LiOH + CO2 -> Li2CO3 + H2O, so 47.9 g of LiOH takes 44.0 g of CO2.

use crate::design::BaseDesign;
use crate::mesh::Mesh;
use crate::parts::{HabitatSize, Part, DARK, GOLD, METAL, O2_BLUE, WHITE};
use astra_core::base::{self, BaseSpecs};
use astra_core::constants::H2_LHV_WH_PER_KG;
use std::f64::consts::PI;

/// Stefan-Boltzmann constant (W / m^2 / K^4).
pub const SIGMA: f64 = 5.670_374e-8;

/// kg of LiOH needed per kg of CO2: 2 x 23.95 g/mol over 44.01 g/mol.
pub const LIOH_PER_CO2: f64 = 2.0 * 23.95 / 44.01;

/// Colour of the beetle joint blades on the second panel.
const PANEL_B: [f32; 4] = [0.80, 0.82, 0.86, 1.0];

/// Heat that leaks through a foil blanket, in W per m^2.
pub fn mli_flux_w_m2(d: &BaseDesign) -> f64 {
    let dt4 = d.tent_inside_temp_k.powi(4) - d.outside_sink_temp_k.powi(4);
    let ideal = SIGMA * dt4 / ((d.mli_layers + 1.0) * (2.0 / d.mli_layer_emissivity - 1.0));
    ideal * d.mli_seam_factor
}

/// Mass of the foil blanket per m^2: the thin layers plus a tough outer
/// cover. Each layer is about 6 micrometres of aluminised film (Wikipedia)
/// at 1,390 kg/m^3 = 8.3 g/m^2, plus spacer netting, so about 0.015 kg/m^2.
/// Wikipedia also says a 40-layer blanket weighs about 12 kg/m^2: that
/// figure carries heavy covers and fittings, often fibreglass cloth, which
/// this design can't use, so the cover here is a light Kapton or Vectran
/// skin (ASSUMPTION).
pub fn mli_kg_m2(d: &BaseDesign) -> f64 {
    d.mli_layers * d.mli_kg_m2_per_layer + d.mli_cover_kg_m2
}

/// The habitat wall, inside to outside, after NASA's TransHab design
/// (liner, three air bladders, a woven restraint layer, debris shields and
/// foil). Areal densities (kg/m^2) are ASSUMPTION except the foil (see
/// `mli_kg_m2`). No layer is fibreglass: Nomex, Kevlar or Vectran, Nextel
/// and aerogel.
pub fn wall_layers(d: &BaseDesign) -> Vec<(&'static str, f64)> {
    vec![
        ("Nomex fire-safe liner", 0.2),
        ("3 air bladders (Combitherm film)", 1.5),
        ("Restraint layer (Kevlar or Vectran weave)", 1.5),
        ("Debris shield (Nextel fabric and open-cell foam)", 3.0),
        ("Polyimide aerogel blanket", 0.5),
        ("Foil insulation (MLI) with its cover", mli_kg_m2(d)),
    ]
}

/// The habitat's wall stack: mass per m^2, total wall mass, and a check that
/// it fits inside the sheet's habitat mass.
pub fn habitat_wall(d: &BaseDesign, h: HabitatSize, p: &mut Part) {
    let r = h.radius;
    let area = 2.0 * PI * r * h.wall_height + 2.0 * PI * r * r + PI * r * r;
    let layers = wall_layers(d);
    let per_m2: f64 = layers.iter().map(|l| l.1).sum();
    for (name, kg) in &layers {
        p.spec(&format!("Wall layer: {name}"), *kg, "kg/m2", "ASSUMPTION except foil (layers x mli_kg_m2_per_layer + mli_cover_kg_m2)");
    }
    p.spec("Wall stack", per_m2, "kg/m2", "sum of the layers");
    p.spec("Shell area", area, "m2", "side 2 pi r h + dome 2 pi r^2 + floor pi r^2");
    let mass = per_m2 * area;
    p.spec("Shell mass", mass, "kg", "wall stack x shell area");
    p.check(
        "Wall layers fit the sheet's habitat mass",
        mass <= d.habitat_mass_kg,
        format!("{mass:.0} kg of shell out of {:.0} kg; {:.0} kg left for everything inside", d.habitat_mass_kg, d.habitat_mass_kg - mass),
    );
}

/// The emergency tent: a foil-covered inflatable dome two moonwalkers can
/// set up, with a radio beacon, oxygen bottles, a CO2 remover and a
/// fuel-cell heater (no flame).
pub fn emergency_tent(d: &BaseDesign) -> Part {
    let mut p = Part::new("Emergency tent (2 crew, foil, no flame)", "emergency_tent", [-14.0, 0.0, -6.0]);
    let r = d.tent_diameter_m / 2.0;
    let wall = 0.3;
    let area = 2.0 * PI * r * wall + 2.0 * PI * r * r + PI * r * r;
    p.spec("Skin area", area, "m2", "low wall + half-sphere dome + floor");

    // ---- air: oxygen in, CO2 out ----
    let days = d.tent_stay_h / 24.0;
    let o2_breath = d.tent_crew * d.o2_per_person_kg_day * days;
    let co2 = d.tent_crew * d.co2_per_person_kg_day * days;
    p.spec("Oxygen to breathe", o2_breath, "kg", "crew x o2_per_person_kg_day x stay (NASA BVAD about 0.82 kg/day)");
    p.spec("CO2 breathed out", co2, "kg", "crew x co2_per_person_kg_day x stay (NASA BVAD about 1.04 kg/day)");
    let lioh = co2 * LIOH_PER_CO2;
    p.spec("LiOH backup to soak up that CO2", lioh, "kg", "2 LiOH + CO2 -> Li2CO3 + H2O: 1.09 kg LiOH per kg CO2 (pure, no margin)");

    // ---- heat ----
    let flux = mli_flux_w_m2(d);
    let loss = flux * area;
    let crew_heat = d.tent_crew * d.metabolic_heat_w;
    p.spec("Foil heat leak", flux, "W/m2", "sigma (Tin^4 - Tout^4) / ((N + 1)(2/e - 1)) x seam factor");
    p.spec("Heat lost through the skin", loss, "W", "foil heat leak x skin area");
    p.spec("Heat from the crew", crew_heat, "W", "crew x metabolic_heat_w");
    p.spec("Heater power needed", (loss - crew_heat).max(0.0), "W", "heat lost - crew heat (0 means body heat is enough while awake)");
    // The floor sits on regolith, which also takes heat by touch; the seam
    // factor is meant to cover that too until ladder task 5.17 measures it.
    p.check(
        "Heater and body heat keep the tent warm",
        d.tent_heater_w + crew_heat >= loss,
        format!("{:.0} W in ({:.0} W heater + {crew_heat:.0} W crew) against {loss:.0} W leaking out", d.tent_heater_w + crew_heat, d.tent_heater_w),
    );
    let eff = BaseSpecs::spreadsheet_design().fuel_cell_eff;
    let heater_wh = d.tent_heater_w * d.tent_stay_h;
    let h2 = heater_wh / (H2_LHV_WH_PER_KG * eff);
    let o2_cell = h2 * base::o2_per_kg_h2();
    p.spec("Heater energy", heater_wh, "Wh", "tent_heater_w x stay");
    p.spec("Hydrogen for the heater", h2, "kg", "energy / (33,330 Wh/kg x fuel cell 0.65); its waste heat warms the tent too");
    p.spec("Oxygen for the fuel cell", o2_cell, "kg", "7.94 kg of O2 per kg of H2 (makes water, no flame)");
    p.spec("Water the fuel cell makes", h2 + o2_cell, "kg", "all the H2 and O2 become water");

    // ---- oxygen bottles ----
    let o2_total = o2_breath + o2_cell;
    let o2_volume = o2_total / d.o2_density_kg_m3;
    let bottle_r = 0.1;
    let bottle_len = 0.8;
    let bottle_v = PI * bottle_r * bottle_r * bottle_len;
    let bottles = (o2_volume / bottle_v).ceil().max(1.0);
    p.spec("Oxygen in all", o2_total, "kg", "breathing + fuel cell");
    p.spec("Oxygen bottles (0.2 m x 0.8 m)", bottles, "", "oxygen volume at storage pressure / one bottle's inside volume");

    // ---- mass and carrying ----
    let skin_kg_m2 = d.tent_bladder_kg_m2 + mli_kg_m2(d);
    let skin = skin_kg_m2 * area;
    p.spec("Tent skin mass", skin, "kg", "(bladder and weave + foil blanket) x skin area");
    let bottle_kg = 6.0; // ASSUMPTION: a carbon-wrapped bottle this size, full
    let kit = [("tent skin, packed", skin), ("one oxygen bottle", bottle_kg), ("CO2 remover", 15.0), ("fuel cell heater", 12.0), ("beacon and radio", 5.0)];
    let heaviest = kit.iter().cloned().fold(("", 0.0), |a, b| if b.1 > a.1 { b } else { a });
    let total: f64 = kit.iter().map(|k| k.1).sum::<f64>() + bottle_kg * (bottles - 1.0) + h2 * 15.0;
    p.spec("Whole kit mass", total, "kg", "skin + bottles + remover + heater + beacon + H2 bottle (about 15 kg of tank per kg of H2, ASSUMPTION)");
    p.check(
        "Two crew can carry the heaviest piece",
        heaviest.1 <= 2.0 * d.carry_limit_kg,
        format!("heaviest is the {} at {:.0} kg; two crew can carry {:.0} kg", heaviest.0, heaviest.1, 2.0 * d.carry_limit_kg),
    );
    p.check(
        "Whole kit rides on the rover",
        total <= d.rover_payload_kg,
        format!("{total:.0} kg on a {:.0} kg rover payload", d.rover_payload_kg),
    );

    // ---- shapes ----
    p.piece("foil dome", Mesh::domed_cylinder(r, wall), GOLD);
    p.piece("door ring", Mesh::cylinder(0.45, 0.1).rotated('z', 90.0).translated([r, 0.55, 0.0]), DARK);
    let mast = 2.5;
    p.piece("beacon mast", Mesh::cylinder(0.03, mast).translated([-r - 0.4, mast / 2.0, 0.0]), METAL);
    p.piece("beacon antenna", Mesh::cone(0.25, 0.15).rotated('x', -90.0).translated([-r - 0.4, mast, 0.0]), WHITE);
    for k in 0..bottles as usize {
        let z = -0.6 + 0.25 * k as f64;
        p.piece("oxygen bottle", Mesh::cylinder(bottle_r, bottle_len).translated([-r - 0.9, bottle_len / 2.0, z]), O2_BLUE);
    }
    p.piece("CO2 remover", Mesh::cuboid(0.5, 0.4, 0.4).translated([0.0, 0.2, r + 0.5]), METAL);
    p.piece("fuel cell heater", Mesh::cuboid(0.4, 0.35, 0.3).translated([0.7, 0.175, r + 0.5]), DARK);
    p
}

/// Light inside wall panels joined like the diabolical ironclad beetle's
/// shell: a row of jigsaw blades that lock tighter when squeezed and peel
/// apart slowly if overloaded (Rivera et al. 2020, Nature; Purdue and UC
/// Irvine). Shown as two panels standing side by side.
pub fn wall_panels(d: &BaseDesign, h: HabitatSize) -> Part {
    let mut p = Part::new("Inside wall panels with beetle joints", "wall_panels", [8.0, 0.0, -14.0]);
    let (w, ht, t) = (d.wall_panel_width_m, d.wall_panel_height_m, 0.06);
    let panel_kg = w * ht * d.wall_panel_kg_m2;
    p.spec("One panel", panel_kg, "kg", "width x height x wall_panel_kg_m2 (Nomex face + aerogel core + light frame, ASSUMPTION)");
    let lining = 2.0 * PI * h.radius * h.wall_height;
    let count = (lining / (w * ht)).ceil();
    p.spec("Panels to line the habitat wall", count, "", "side wall area / one panel's area");
    p.spec("All panels", count * panel_kg, "kg", "panels x one panel");
    p.check(
        "One crew member can carry a panel",
        panel_kg <= d.carry_limit_kg,
        format!("{panel_kg:.1} kg; limit {:.0} kg", d.carry_limit_kg),
    );
    let blades = (ht / 0.25).floor() as usize;
    p.spec("Jigsaw blades per seam", blades as f64, "", "one blade every 0.25 m of seam");
    p.check("Seam has blades from both panels", blades >= 2, format!("{blades} blades, taking turns left and right"));
    p.piece("panel A", Mesh::cuboid(w, ht, t).translated([-w / 2.0, ht / 2.0 + 0.02, 0.0]), WHITE);
    p.piece("panel B", Mesh::cuboid(w, ht, t).translated([w / 2.0 + 0.02, ht / 2.0 + 0.02, 0.0]), PANEL_B);
    // Each blade is a flat ellipse (a squashed disc) crossing the seam,
    // reaching from one panel into a pocket in the other.
    for k in 0..blades {
        let y = 0.125 + 0.25 * k as f64 + 0.02;
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        // Drawn a little thicker than the panels so the blades show.
        let blade = Mesh::cylinder(0.08, t * 1.5).rotated('x', 90.0);
        let blade = scale_x(blade, 1.8).translated([0.01 - side * 0.05, y, 0.0]);
        p.piece(if side < 0.0 { "blade from panel A" } else { "blade from panel B" }, blade, if side < 0.0 { GOLD } else { DARK });
    }
    p
}

/// Stretches a mesh along x (normals fixed up so lighting stays right).
fn scale_x(mut m: Mesh, s: f64) -> Mesh {
    for v in m.positions.iter_mut() {
        v[0] *= s;
    }
    for n in m.normals.iter_mut() {
        let (x, y, z) = (n[0] / s, n[1], n[2]);
        let l = (x * x + y * y + z * z).sqrt();
        *n = [x / l, y / l, z / l];
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_base;

    fn rel(a: f64, b: f64) -> f64 {
        (a - b).abs() / b.abs()
    }

    #[test]
    fn foil_formula_matches_a_hand_calculation() {
        // One ideal layer (N = 1) of a perfect black surface (e = 1) halves
        // the leak, like Wikipedia's example: about 460 W from 1 m^2 at
        // 300 K becomes about 230 W.
        let d = BaseDesign { mli_layers: 1.0, mli_layer_emissivity: 1.0, mli_seam_factor: 1.0, tent_inside_temp_k: 300.0, outside_sink_temp_k: 0.0, ..BaseDesign::default() };
        assert!(rel(mli_flux_w_m2(&d), SIGMA * 300f64.powi(4) / 2.0) < 1e-12);
        assert!((mli_flux_w_m2(&d) - 230.0).abs() < 1.0);
        // More layers leak less.
        let more = BaseDesign { mli_layers: 40.0, ..BaseDesign::default() };
        assert!(mli_flux_w_m2(&more) < mli_flux_w_m2(&BaseDesign::default()));
    }

    #[test]
    fn lioh_chemistry_is_right() {
        // 2 LiOH (2 x 23.95 g/mol) per CO2 (44.01 g/mol)
        assert!((LIOH_PER_CO2 - 1.088).abs() < 0.001);
    }

    #[test]
    fn tent_air_and_heater_follow_the_numbers() {
        let d = BaseDesign::default();
        let t = emergency_tent(&d);
        // 2 crew x 0.82 kg/day x 1 day
        assert!(rel(t.spec_value("Oxygen to breathe").unwrap(), 1.64) < 1e-9);
        // 150 W x 24 h / (33,330 x 0.65)
        assert!(rel(t.spec_value("Hydrogen for the heater").unwrap(), 3600.0 / (33_330.0 * 0.65)) < 1e-9);
        // The fuel cell turns all its H2 and O2 into water (mass is kept).
        let water = t.spec_value("Water the fuel cell makes").unwrap();
        let h2 = t.spec_value("Hydrogen for the heater").unwrap();
        assert!(rel(water, h2 * (1.0 + base::o2_per_kg_h2())) < 1e-9);
    }

    #[test]
    fn bad_tent_designs_are_caught() {
        let fails = |d: BaseDesign| emergency_tent(&d).checks.iter().filter(|c| !c.ok).map(|c| c.label.clone()).collect::<Vec<_>>();
        assert!(fails(BaseDesign::default()).is_empty());
        // Two thin layers, no heater: too cold.
        let cold = BaseDesign { mli_layers: 2.0, tent_heater_w: 0.0, ..BaseDesign::default() };
        assert!(fails(cold).iter().any(|l| l.contains("warm")));
        // Wikipedia's heavy 12 kg/m^2 blanket: too heavy to carry.
        let heavy = BaseDesign { mli_cover_kg_m2: 12.0, ..BaseDesign::default() };
        assert!(fails(heavy).iter().any(|l| l.contains("carry")));
    }

    #[test]
    fn wall_layers_fit_and_panels_are_light() {
        let base = build_base(&BaseDesign::default());
        let hab = base.part("habitat").unwrap();
        assert!(hab.spec_value("Shell mass").unwrap() < 4_200.0);
        let panels = base.part("wall_panels").unwrap();
        assert!(rel(panels.spec_value("One panel").unwrap(), 5.0) < 1e-9);
        let heavy = BaseDesign { wall_panel_kg_m2: 20.0, ..BaseDesign::default() };
        let b = build_base(&heavy);
        assert!(b.all_checks().iter().any(|(_, c)| !c.ok && c.label.contains("carry a panel")));
    }
}
