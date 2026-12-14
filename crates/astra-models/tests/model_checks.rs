//! Checks that the models really match the numbers they were built from.
//!
//! Run them with:  cargo test -p astra-models
//!
//! These are the "quick component tests" for the 3D side: if someone changes
//! a formula or a shape, a test here fails and says which number is off.

use astra_models::mesh::{Mesh, SEGMENTS};
use astra_models::parts::round_mesh_factor;
use astra_models::{build_base, export, lava_tube, BaseDesign, Part, SCENARIOS};

/// Relative difference between two numbers.
fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs().max(1e-12)
}

/// All the meshes of one part, joined, with the part's pieces whose name
/// starts with `prefix`.
fn pieces(p: &Part, prefix: &str) -> Vec<Mesh> {
    p.pieces.iter().filter(|x| x.name.starts_with(prefix)).map(|x| x.mesh.clone()).collect()
}

fn volume_of(meshes: &[Mesh]) -> f64 {
    meshes.iter().map(|m| m.volume()).sum()
}

#[test]
fn every_piece_is_a_closed_solid() {
    // A closed (watertight) mesh with outward faces has a positive volume.
    // 3D printers and physics engines both need this.
    let base = build_base(&BaseDesign::default());
    for p in &base.parts {
        for piece in &p.pieces {
            assert!(piece.mesh.is_watertight(), "{} / {} has a hole", p.name, piece.name);
            assert!(piece.mesh.volume() > 0.0, "{} / {} is inside out", p.name, piece.name);
        }
    }
}

#[test]
fn the_default_design_passes_every_check() {
    let base = build_base(&BaseDesign::default());
    let failed: Vec<String> = base
        .all_checks()
        .iter()
        .filter(|(_, c)| !c.ok)
        .map(|(part, c)| format!("{part}: {} ({})", c.label, c.detail))
        .collect();
    assert!(failed.is_empty(), "failed checks:\n{}", failed.join("\n"));
}

#[test]
fn habitat_mesh_holds_the_pressurised_volume() {
    let d = BaseDesign::default();
    let base = build_base(&d);
    let hab = base.part("habitat").unwrap();
    let want = hab.spec_value("Pressurised volume").unwrap();
    // 4 crew x 25 m3 / 0.6 = 166.7 m3
    assert!(rel(want, 4.0 * 25.0 / 0.6) < 1e-9);
    let got = volume_of(&pieces(hab, "shell"));
    // The mesh is made of flat faces, so it is a little smaller than the
    // round shape. Allow for that, then demand 1%.
    assert!(rel(got / round_mesh_factor(), want) < 0.01, "mesh {got:.2} m3 vs {want:.2} m3");
}

#[test]
fn regolith_cover_holds_the_sheet_volume() {
    // Sheet 02: 85,000 kg of regolith in 56.7 m3.
    let base = build_base(&BaseDesign::default());
    let cover = volume_of(&pieces(base.part("regolith_cover").unwrap(), "cover"));
    let hab = volume_of(&pieces(base.part("habitat").unwrap(), "shell"));
    let between = (cover - hab) / round_mesh_factor();
    assert!(rel(between, 56.7) < 0.015, "cover holds {between:.2} m3");
}

#[test]
fn tank_meshes_hold_the_gas() {
    // With no wall (burst factor 0) the tank's outside is its inside, so the
    // mesh volume must equal the gas volume from the sheet's densities.
    let d = BaseDesign { tank_burst_factor: 0.0, ..BaseDesign::default() };
    let base = build_base(&d);
    let tanks = base.part("fuel_cell_tanks").unwrap();
    let f = round_mesh_factor();
    let h2 = volume_of(&pieces(tanks, "H2 tank")) / f;
    let o2 = volume_of(&pieces(tanks, "O2 tank")) / f;
    assert!(rel(h2, d.h2_kg / d.h2_density_kg_m3) < 0.015, "H2 {h2:.3}");
    assert!(rel(o2, d.o2_kg / d.o2_density_kg_m3) < 0.015, "O2 {o2:.3}");
    assert!(rel(h2 + o2, 2.61) < 0.02, "total {:.3} vs sheet 2.61 m3", h2 + o2);
}

#[test]
fn solar_blankets_have_the_area_the_power_needs() {
    let d = BaseDesign::default();
    let base = build_base(&d);
    let tower = base.part("solar_tower").unwrap();
    let want = d.solar_w / (d.solar_constant_w_m2 * d.cell_efficiency * d.cell_packing);
    // Each blanket is a thin box: its face is height x width. Read it from
    // the mesh's bounding box.
    let face: f64 = pieces(tower, "solar blanket")
        .iter()
        .map(|m| {
            let (lo, hi) = m.bounds();
            (hi[1] - lo[1]) * (hi[2] - lo[2])
        })
        .sum();
    assert!(rel(face, want) < 1e-6, "blankets {face:.2} m2 vs {want:.2} m2");
}

#[test]
fn radiators_have_the_area_the_heat_needs() {
    let d = BaseDesign::default();
    let base = build_base(&d);
    let face: f64 = pieces(base.part("radiators").unwrap(), "panel")
        .iter()
        .map(|m| {
            let (lo, hi) = m.bounds();
            (hi[1] - lo[1]) * (hi[2] - lo[2])
        })
        .sum();
    let want = d.heat_load_w / d.radiator_flux_w_m2;
    assert!(rel(face, want) < 1e-6, "radiators {face:.2} m2 vs {want:.2} m2");
}

#[test]
fn greenhouse_builds_at_least_the_growing_area() {
    let d = BaseDesign::default();
    let base = build_base(&d);
    let trays = pieces(base.part("greenhouse").unwrap(), "plants").len() as f64;
    assert!(trays * d.tray_length_m * d.tray_width_m >= d.grow_area_m2, "{trays} trays");
}

/// Builds a design with one change and returns the labels of failed checks.
fn failures(d: BaseDesign) -> Vec<String> {
    build_base(&d).all_checks().iter().filter(|(_, c)| !c.ok).map(|(_, c)| c.label.clone()).collect()
}

#[test]
fn a_bad_design_is_caught() {
    // Too much greenhouse for one floor.
    let f = failures(BaseDesign { grow_area_m2: 40.0, ..BaseDesign::default() });
    assert!(f.iter().any(|l| l.contains("Racks fit")), "{f:?}");

    // Tanks so wide the gas fits in the round ends alone.
    let f = failures(BaseDesign { tank_diameter_m: 2.0, ..BaseDesign::default() });
    assert!(f.iter().any(|l| l.contains("capsules")), "{f:?}");

    // A mast too short for the blanket plus the dust clearance.
    let f = failures(BaseDesign { mast_height_m: 12.0, ..BaseDesign::default() });
    assert!(f.iter().any(|l| l.contains("Blanket fits")), "{f:?}");
}

#[test]
fn glb_file_is_well_formed() {
    let base = build_base(&BaseDesign::default());
    let all: Vec<&Part> = base.parts.iter().collect();
    let glb = export::to_glb(&all);
    assert_eq!(&glb[0..4], b"glTF");
    assert_eq!(u32::from_le_bytes(glb[4..8].try_into().unwrap()), 2);
    assert_eq!(u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize, glb.len());
    assert_eq!(glb.len() % 4, 0);
}

#[test]
fn obj_file_has_every_vertex() {
    let base = build_base(&BaseDesign::default());
    let all: Vec<&Part> = base.parts.iter().collect();
    let (obj, mtl) = export::to_obj(&all, "base.mtl");
    let want: usize = base.parts.iter().flat_map(|p| &p.pieces).map(|p| p.mesh.positions.len()).sum();
    assert_eq!(obj.lines().filter(|l| l.starts_with("v ")).count(), want);
    assert!(mtl.contains("newmtl"));
}

#[test]
fn shipped_design_file_matches_the_defaults() {
    // designs/default.txt is what teammates edit. It must start out equal to
    // the built-in defaults, so the two can't drift apart unnoticed.
    let text = include_str!("../../../designs/default.txt");
    let file = BaseDesign::from_text(text).expect("designs/default.txt should parse");
    let def = BaseDesign::default();
    for ((name, a), (_, b)) in file.values().into_iter().zip(def.values()) {
        assert!(rel(a, b) < 1e-3, "{name}: file says {a}, default is {b}");
    }
}

#[test]
fn mesh_detail_is_what_the_tolerances_assume() {
    // The 1% tolerances above assume 48 sides on round shapes.
    assert_eq!(SEGMENTS, 48);
}

// ---------------------------------------------------------------------------
// The base inside a real lava tube (lava_tube = 1).

fn tube() -> BaseDesign {
    BaseDesign { lava_tube: 1.0, ..BaseDesign::default() }
}

#[test]
fn tube_base_is_made_of_closed_solids() {
    let base = build_base(&tube());
    for p in &base.parts {
        for piece in &p.pieces {
            assert!(piece.mesh.is_watertight(), "{} / {} has a hole", p.name, piece.name);
            assert!(piece.mesh.volume() > 0.0, "{} / {} is inside out", p.name, piece.name);
        }
    }
}

#[test]
fn tube_base_fits_and_flags_only_the_real_problems() {
    // In the Mare Tranquillitatis cave everything fits, but two things from
    // the polar design no longer work: vertical solar blankets (the Sun
    // climbs high near the equator) and 108 h of hydrogen (nights there
    // last about 354 h).
    let f = failures(tube());
    assert_eq!(f.len(), 2, "{f:?}");
    assert!(f.iter().any(|l| l.contains("Vertical blankets")), "{f:?}");
    assert!(f.iter().any(|l| l.contains("longest darkness")), "{f:?}");
    let base = build_base(&tube());
    assert!(base.all_checks().iter().any(|(_, c)| c.label.contains("fits in the lava tube") && c.ok));
}

#[test]
fn enough_hydrogen_fixes_the_long_night() {
    let base = build_base(&tube());
    let need = base.part("fuel_cell_tanks").unwrap().spec_value("H2 needed for that darkness").unwrap();
    // About 3.3 times the polar design's 17.27 kg: 354 h / 108 h.
    assert!(rel(need, 17.27 * (29.530_589 * 12.0) / 108.0) < 0.01, "{need:.2} kg");
    let d = BaseDesign { h2_kg: need, o2_kg: need * 7.936, ..tube() };
    let f = failures(d);
    assert!(!f.iter().any(|l| l.contains("longest darkness")), "{f:?}");
}

#[test]
fn roof_and_lift_numbers_follow_the_physics() {
    let d = tube();
    let base = build_base(&d);
    let pit = base.part("lava_pit").unwrap();
    // Mare Tranquillitatis: 20 m funnel + 105 m pit = 125 m to the floor.
    assert!(rel(pit.spec_value("Depth to floor").unwrap(), 125.0) < 1e-9);
    // Roof: 125 - 15 m cave = 110 m of basalt at 3 g/cm3 = 33,000 g/cm2,
    // over 500 times the 60 g/cm2 of the surface design's regolith cover.
    assert!(rel(pit.spec_value("Roof shielding").unwrap(), 33_000.0) < 1e-9);
    // Lifting 1 tonne 125 m in lunar gravity: m g h.
    let g = astra_core::body::CelestialBody::moon().surface_gravity();
    let lift = base.part("cargo_lift").unwrap().spec_value("Energy to lift 1 t").unwrap();
    assert!(rel(lift, 1000.0 * g * 125.0 / 3600.0) < 1e-9, "{lift:.1} Wh");
}

#[test]
fn cave_space_volume_matches_its_cross_sections() {
    // The winding, widening tunnel mesh holds the same volume as its
    // cross-section areas added up along its length.
    let d = tube();
    let base = build_base(&d);
    let space = &pieces(base.part("lava_pit").unwrap(), "cave space")[0];
    let pit = lava_tube::pit_for(&d).0;
    let t = lava_tube::Tube::new(&d, &pit);
    let want = t.integrate(t.start(), d.cave_length_m, |s| t.area_at(s));
    assert!(rel(space.volume(), want) < 0.01, "{:.0} vs {want:.0} m3", space.volume());
}

#[test]
fn the_tube_is_shaped_like_a_drained_lava_tube() {
    let d = tube();
    let pit = lava_tube::pit_for(&d).0;
    let t = lava_tube::Tube::new(&d, &pit);
    for k in 0..=40 {
        let s = k as f64 * 7.0;
        // Never narrower than the radar's 45 m, never more than 15% wider;
        // height within 10% of the setting.
        assert!(t.width_at(s) >= d.cave_width_m - 1e-9 && t.width_at(s) <= 1.15 * d.cave_width_m + 1e-9);
        assert!((t.height_at(s) / d.cave_height_m - 1.0).abs() <= 0.1 + 1e-9);
        // A flat floor: exactly two outline points on it, at the floor's edges.
        let o = t.outline(s);
        let on_floor: Vec<_> = o.iter().filter(|p| p.1 == 0.0).collect();
        assert_eq!(on_floor.len(), 2);
        assert!((on_floor[0].0.abs() - t.floor_half(s)).abs() < 1e-9);
        // Headroom is the full height in the middle.
        assert!(rel(t.headroom(s, 0.0), t.height_at(s)) < 1e-9);
    }
    // Downhill away from the pit, by tan(slope) per metre.
    let drop = t.floor_y(0.0) - t.floor_y(80.0);
    assert!(rel(drop, 80.0 * d.tube_slope_deg.to_radians().tan()) < 1e-9);
    // It starts straight out of the pit and then bends.
    assert!(t.centre_z(0.0).abs() < 1e-12);
    assert!(t.centre_z(80.0) > 1.0);
}

#[test]
fn cave_parts_follow_the_bend_and_the_slope() {
    let d = tube();
    let base = build_base(&d);
    let pit = lava_tube::pit_for(&d).0;
    let t = lava_tube::Tube::new(&d, &pit);
    let hab = base.part("habitat").unwrap().position;
    let s = t.mouth_x - hab[0];
    assert!(s > 0.0 && s < d.cave_length_m);
    assert!((hab[2] - t.centre_z(s)).abs() < 1e-9);
    assert!((hab[1] - t.floor_y(s)).abs() < 1e-9);
}

#[test]
fn a_base_longer_than_the_measured_cave_is_caught() {
    let f = failures(BaseDesign { cave_length_m: 15.0, ..tube() });
    assert!(f.iter().any(|l| l.contains("fits in the lava tube")), "{f:?}");
}

// ---------------------------------------------------------------------------
// Scenarios: neither, craters, tube, both.

fn scenario(k: usize) -> BaseDesign {
    BaseDesign::default().with_scenario(k)
}

#[test]
fn every_scenario_builds_closed_solids_and_flags_the_right_problems() {
    // Craters never break the base (the site is graded); the tube always
    // shows its two known problems.
    for (k, (name, _, in_tube, _)) in SCENARIOS.iter().enumerate() {
        let d = scenario(k);
        let base = build_base(&d);
        for p in &base.parts {
            for piece in &p.pieces {
                assert!(piece.mesh.is_watertight(), "{name}: {} / {} has a hole", p.name, piece.name);
                assert!(piece.mesh.volume() > 0.0, "{name}: {} / {} is inside out", p.name, piece.name);
            }
        }
        let f = failures(d);
        assert_eq!(f.len(), if *in_tube { 2 } else { 0 }, "{name}: {f:?}");
    }
}

#[test]
fn craters_show_only_when_switched_on() {
    for k in 0..4 {
        let base = build_base(&scenario(k));
        let ground = base.part("ground").unwrap();
        let craters = ground.spec_value("Craters drawn");
        assert_eq!(craters.is_some(), SCENARIOS[k].3, "{}", SCENARIOS[k].0);
        if let Some(n) = craters {
            assert!(n > 50.0, "{}: only {n} craters", SCENARIOS[k].0);
            assert!(ground.spec_value("Craters left out where the base stands").unwrap() > 0.0);
        }
    }
}

#[test]
fn the_ground_is_flat_under_everything_on_the_surface() {
    for k in [1, 3] {
        for seed in [1.0, 2.0, 3.0] {
            let base = build_base(&BaseDesign { terrain_seed: seed, ..scenario(k) });
            let ground = &base.part("ground").unwrap().pieces[0].mesh;
            for p in base.parts.iter().filter(|p| p.position[1].abs() < 5.0 && p.own_footprint) {
                let (lo, hi) = p.footprint();
                for (q, n) in ground.positions.iter().zip(&ground.normals) {
                    let under = q[0] >= lo[0] && q[0] <= hi[0] && q[2] >= lo[1] && q[2] <= hi[1];
                    if under && n[1] > 0.0 {
                        assert!(q[1].abs() < 1e-9, "{}: ground is {:.2} m under {}", SCENARIOS[k].0, q[1], p.name);
                    }
                }
            }
        }
    }
}

#[test]
fn the_seed_changes_the_craters_but_not_the_checks() {
    let a = build_base(&BaseDesign { terrain_seed: 1.0, ..scenario(1) });
    let b = build_base(&BaseDesign { terrain_seed: 1.0, ..scenario(1) });
    let c = build_base(&BaseDesign { terrain_seed: 9.0, ..scenario(1) });
    let n = |x: &astra_models::Base| x.part("ground").unwrap().pieces[0].mesh.positions.iter().map(|p| p[1]).sum::<f64>();
    assert_eq!(n(&a), n(&b));
    assert_ne!(n(&a), n(&c));
    assert!(failures(BaseDesign { terrain_seed: 9.0, ..scenario(1) }).is_empty());
}

#[test]
fn every_scenario_exports() {
    for k in 0..4 {
        let base = build_base(&scenario(k));
        let all: Vec<_> = base.parts.iter().collect();
        let glb = export::to_glb(&all);
        assert_eq!(&glb[0..4], b"glTF");
    }
}

#[test]
fn a_cave_too_low_for_the_habitat_is_caught() {
    let f = failures(BaseDesign { cave_height_m: 5.0, ..tube() });
    assert!(f.iter().any(|l| l == "Inflatable habitat fits in the lava tube"), "{f:?}");
}

#[test]
fn the_far_side_pit_needs_a_relay() {
    // Mare Ingenii is on the far side, so Earth never rises there.
    let f = failures(BaseDesign { pit: 3.0, ..tube() });
    assert!(f.iter().any(|l| l.contains("Earth is in view")), "{f:?}");
    // The near-side pits see Earth.
    for pit in [1.0, 2.0] {
        let f = failures(BaseDesign { pit, ..tube() });
        assert!(!f.iter().any(|l| l.contains("Earth is in view")), "pit {pit}: {f:?}");
    }
}

#[test]
fn an_unknown_pit_number_is_an_error() {
    let f = failures(BaseDesign { pit: 7.0, ..tube() });
    assert!(f.iter().any(|l| l.contains("Pit number")), "{f:?}");
}

#[test]
fn every_pit_builds_and_exports() {
    for pit in [1.0, 2.0, 3.0] {
        let base = build_base(&BaseDesign { pit, ..tube() });
        let all: Vec<&Part> = base.parts.iter().collect();
        let glb = export::to_glb(&all);
        assert_eq!(u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize, glb.len());
    }
}

#[test]
fn shipped_lava_tube_file_puts_the_base_in_the_cave() {
    let d = BaseDesign::from_text(include_str!("../../../designs/lava_tube.txt")).unwrap();
    assert!(d.in_lava_tube());
    assert_eq!(failures(d).len(), 2);
}
