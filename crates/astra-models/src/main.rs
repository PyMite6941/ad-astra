//! Exports the moon base as 3D files and a spec sheet.
//!
//!   cargo run -p astra-models                                  # default design
//!   cargo run -p astra-models -- designs/default.txt           # from a design file
//!   cargo run -p astra-models -- designs/default.txt --out my_models
//!
//! Writes, in the output folder (default `models/`):
//!   base.glb, base.obj + base.mtl   the whole base
//!   parts/<part>.glb                each part on its own, at the origin
//!   spec_sheet.md                   every size, how it was worked out, and every check
//!   preview_site.png, preview_habitat.png   quick pictures, no graphics card needed

use astra_models::render::{render_png, Camera};
use astra_models::{build_base, export, report, BaseDesign};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let mut design_file: Option<PathBuf> = None;
    let mut out = PathBuf::from("models");
    while let Some(a) = args.next() {
        if a == "--out" {
            out = PathBuf::from(args.next().expect("--out needs a folder name"));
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

    let base = build_base(&design);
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
    let (site, close) = if design.in_lava_tube() {
        // Look down into the pit and along the cave; the rock is drawn
        // see-through so the base inside shows.
        let hab = base.part("habitat").map(|p| p.position).unwrap_or([0.0; 3]);
        let pit = astra_models::lava_tube::pit_for(&design).0;
        let floor = pit.floor_depth();
        (
            Camera { eye: [95.0, 35.0, 150.0], target: [hab[0] * 0.5, -floor * 0.7, 0.0], fov_deg: 50.0 },
            Camera { eye: [hab[0] + 30.0, -floor + 9.0, 14.0], target: [hab[0] + 2.0, -floor + 3.0, 2.0], fov_deg: 60.0 },
        )
    } else {
        (
            Camera { eye: [34.0, 24.0, 30.0], target: [0.0, 3.0, -14.0], fov_deg: 55.0 },
            Camera { eye: [11.0, 7.0, 14.0], target: [0.0, 2.5, 2.0], fov_deg: 50.0 },
        )
    };
    std::fs::write(out.join("preview_site.png"), render_png(&all, site, 1200, 750)).unwrap();
    std::fs::write(out.join("preview_habitat.png"), render_png(&all, close, 1200, 750)).unwrap();
    let sheet = report::spec_sheet(&base);
    std::fs::write(out.join("spec_sheet.md"), &sheet).unwrap();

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
