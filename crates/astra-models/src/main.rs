//! Exports the moon base as 3D files and a spec sheet.
//!
//!   cargo run -p astra-models                                  # default design
//!   cargo run -p astra-models -- designs/default.txt           # from a design file
//!   cargo run -p astra-models -- designs/default.txt --out my_models
//!   cargo run -p astra-models -- --scenario craters            # switch scenario
//!   cargo run -p astra-models -- --scenario all                # all four, compared
//!
//! Scenarios: neither (flat ground, surface base), craters, tube (base in a
//! lava tube) and both. `--scenario` overrides the design file's
//! `lava_tube` and `craters` settings and keeps every other number.
//!
//! Writes, in the output folder (default `models/`):
//!   base.glb, base.obj + base.mtl   the whole base
//!   parts/<part>.glb                each part on its own, at the origin
//!   spec_sheet.md                   every size, how it was worked out, and every check
//!   preview_site.png, preview_habitat.png   quick pictures, no graphics card needed
//! With `--scenario all`, one such folder per scenario plus scenarios.md,
//! a side-by-side comparison.

use astra_models::render::{render_png, Camera};
use astra_models::{build_base, export, report, Base, BaseDesign, SCENARIOS};
use std::path::{Path, PathBuf};

fn main() {
    let mut args = std::env::args().skip(1);
    let mut design_file: Option<PathBuf> = None;
    let mut out = PathBuf::from("models");
    let mut scenario: Option<String> = None;
    while let Some(a) = args.next() {
        if a == "--out" {
            out = PathBuf::from(args.next().expect("--out needs a folder name"));
        } else if a == "--scenario" {
            scenario = Some(args.next().expect("--scenario needs neither, craters, tube, both or all"));
        } else {
            design_file = Some(PathBuf::from(a));
        }
    }
    let design = match &design_file {
        Some(f) => {
            let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("can't read {}: {e}", f.display()));
            BaseDesign::from_text(&text).unwrap_or_else(|e| {
                eprintln!("{}: {e}", f.display());
                std::process::exit(2);
            })
        }
        None => BaseDesign::default(),
    };

    match scenario.as_deref() {
        None => {
            export_one(&design, &out, true);
        }
        Some("all") => {
            let mut table = String::from(
                "# The four scenarios compared\n\nSame design numbers each time; only the lava tube and the craters change.\n\n\
                 | Scenario | What it is | Checks passed | Failed checks | Craters | Roof shielding (g/cm2) |\n|---|---|---|---|---|---|\n",
            );
            println!("{:<9} {:<38} {:>8}   failed checks", "scenario", "what it is", "checks");
            for (k, (name, what, _, _)) in SCENARIOS.iter().enumerate() {
                let base = export_one(&design.with_scenario(k), &out.join(name), false);
                let checks = base.all_checks();
                let failed: Vec<String> = checks.iter().filter(|(_, c)| !c.ok).map(|(_, c)| c.label.clone()).collect();
                let passed = checks.len() - failed.len();
                let craters = base.part("ground").and_then(|g| g.spec_value("Craters drawn")).map_or("none".to_string(), |n| format!("{n:.0}"));
                let shield = base
                    .part("lava_pit")
                    .and_then(|p| p.spec_value("Roof shielding"))
                    .or_else(|| base.part("regolith_cover").and_then(|p| p.spec_value("Shielding")))
                    .map_or("-".to_string(), |v| format!("{v:.0}"));
                println!("{name:<9} {what:<38} {passed:>3} of {:<3}  {}", checks.len(), if failed.is_empty() { "none".into() } else { failed.join("; ") });
                table.push_str(&format!(
                    "| [{name}]({name}/spec_sheet.md) | {what} | {passed} of {} | {} | {craters} | {shield} |\n",
                    checks.len(),
                    if failed.is_empty() { "none".into() } else { failed.join("; ") }
                ));
            }
            std::fs::write(out.join("scenarios.md"), table).unwrap();
            println!("Comparison: {}", out.join("scenarios.md").display());
        }
        Some(name) => match BaseDesign::scenario_named(name) {
            Some(k) => {
                export_one(&design.with_scenario(k), &out, true);
            }
            None => {
                let names: Vec<_> = SCENARIOS.iter().map(|s| s.0).collect();
                eprintln!("unknown scenario `{name}`; use {} or all", names.join(", "));
                std::process::exit(2);
            }
        },
    }
}

/// Builds one design and writes all its files into `out`.
fn export_one(design: &BaseDesign, out: &Path, verbose: bool) -> Base {
    let base = build_base(design);
    std::fs::create_dir_all(out.join("parts")).expect("can't make the output folder");

    let all: Vec<_> = base.parts.iter().collect();
    std::fs::write(out.join("base.glb"), export::to_glb(&all)).unwrap();
    let (obj, mtl) = export::to_obj(&all, "base.mtl");
    std::fs::write(out.join("base.obj"), obj).unwrap();
    std::fs::write(out.join("base.mtl"), mtl).unwrap();
    for p in base.parts.iter().filter(|p| p.slug != "ground") {
        let mut alone = p.clone();
        alone.position = [0.0, 0.0, 0.0];
        std::fs::write(out.join("parts").join(format!("{}.glb", p.slug)), export::to_glb(&[&alone])).unwrap();
    }
    let hab = base.part("habitat").map(|p| p.position).unwrap_or([0.0; 3]);
    let (site, close) = if design.in_lava_tube() {
        // Look down into the pit and along the cave; the rock is drawn
        // see-through so the base inside shows.
        (
            Camera { eye: [95.0, 35.0, 150.0], target: [hab[0] * 0.5, hab[1] * 0.7, hab[2] * 0.5], fov_deg: 50.0 },
            Camera { eye: [hab[0] + 30.0, hab[1] + 9.0, hab[2] + 14.0], target: [hab[0] + 2.0, hab[1] + 3.0, hab[2] + 2.0], fov_deg: 60.0 },
        )
    } else if design.has_craters() {
        // Higher up, to see the craters around the base.
        (
            Camera { eye: [120.0, 70.0, 110.0], target: [0.0, 0.0, -20.0], fov_deg: 55.0 },
            Camera { eye: [11.0, 7.0, 14.0], target: [0.0, 2.5, 2.0], fov_deg: 50.0 },
        )
    } else {
        (
            Camera { eye: [34.0, 24.0, 30.0], target: [0.0, 3.0, -14.0], fov_deg: 55.0 },
            Camera { eye: [11.0, 7.0, 14.0], target: [0.0, 2.5, 2.0], fov_deg: 50.0 },
        )
    };
    std::fs::write(out.join("preview_site.png"), render_png(&all, site, 1200, 750)).unwrap();
    std::fs::write(out.join("preview_habitat.png"), render_png(&all, close, 1200, 750)).unwrap();
    // Close-ups of the emergency tent and of the beetle-jointed wall panels.
    for (slug, file, eye, up) in [("emergency_tent", "preview_tent.png", [-5.5, 3.0, 5.5], 0.9), ("wall_panels", "preview_wall_joint.png", [1.4, 1.6, 2.6], 1.0)] {
        if let Some(p) = base.part(slug) {
            let c = p.position;
            let cam = Camera { eye: [c[0] + eye[0], c[1] + eye[1], c[2] + eye[2]], target: [c[0], c[1] + up, c[2]], fov_deg: 50.0 };
            std::fs::write(out.join(file), render_png(&all, cam, 1200, 750)).unwrap();
        }
    }
    std::fs::write(out.join("spec_sheet.md"), report::spec_sheet(&base)).unwrap();

    if verbose {
        let checks = base.all_checks();
        let failed: Vec<_> = checks.iter().filter(|(_, c)| !c.ok).collect();
        println!("Wrote {} parts to {}/", base.parts.len(), out.display());
        for p in &base.parts {
            println!("  {:<38} {:>6} triangles", p.name, p.triangle_count());
        }
        println!("Checks: {} of {} pass", checks.len() - failed.len(), checks.len());
        for (part, c) in &failed {
            println!("  FAIL {part}: {} ({})", c.label, c.detail);
        }
        println!("Spec sheet: {}", out.join("spec_sheet.md").display());
    }
    base
}
