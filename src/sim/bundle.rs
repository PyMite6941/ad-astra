//! Export / import bundles: one JSON file (`*.astra.json`) that carries work from
//! one device to another.
//!
//! A bundle can hold any mix of:
//! * materials: every material the designs use, INCLUDING built-ins, so the
//!   other device simulates with exactly the same numbers even if its built-in
//!   catalog is a different version;
//! * designs: spacecraft, satellites and bases from the builder;
//! * scenario: the running simulation: clock, time warp and every deployed
//!   craft/base with its full dynamic state (position, velocity, fuel, battery,
//!   cabin gases, autopilot program, …);
//! * settings: the app's settings (key bindings etc.), stored opaquely.
//!
//! IMPORT RULES (nothing on the receiving device is silently overwritten):
//!   material id unknown here               → added
//!   same id, same numbers                  → reused as-is
//!   same id, different numbers             → added under a NEW id ("cfrp_2"), and
//!                                            every imported design/object that used
//!                                            it is re-pointed to the new id
//!     (unless the caller chooses `MaterialConflict::Replace` for user materials)
//!
//! FORMAT VERSIONING: `format` must be "ad-astra-bundle". `version` is bumped on
//! breaking changes; newer versions are refused with a clear message instead of
//! being half-read. Unknown extra fields are ignored, missing optional ones default.
//!
//! Bit-for-bit reproducibility caveat: the physics is deterministic for a given
//! state and step size, but the app advances time from the real frame clock, so
//! two machines running the same imported scenario will agree closely, not exactly.

use super::base::{BaseSim, BaseSnapshot};
use super::craft::{CraftSim, CraftSnapshot};
use super::design::Design;
use super::materials::{self, MaterialDef, is_builtin, material, register_custom, unique_id};
use super::world::{Object, World};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

pub const FORMAT: &str = "ad-astra-bundle";
pub const VERSION: u32 = 1;
/// Refuse absurdly large files before parsing them.
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bundle {
    pub format: String,
    pub version: u32,
    /// Free text: who/what/why (shown before importing).
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub materials: Vec<MaterialDef>,
    #[serde(default)]
    pub designs: Vec<Design>,
    #[serde(default)]
    pub scenario: Option<Scenario>,
    /// App settings, kept as raw JSON so the simulation library doesn't depend on the app.
    #[serde(default)]
    pub settings: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scenario {
    /// Simulation clock, seconds since J2000.
    pub t: f64,
    pub warp: f64,
    pub objects: Vec<ObjectSnapshot>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ObjectSnapshot {
    Craft(CraftSnapshot),
    Base(BaseSnapshot),
}

impl ObjectSnapshot {
    pub fn name(&self) -> &str {
        match self {
            ObjectSnapshot::Craft(c) => &c.name,
            ObjectSnapshot::Base(b) => &b.name,
        }
    }
    fn design_mut(&mut self) -> &mut Design {
        match self {
            ObjectSnapshot::Craft(c) => &mut c.design,
            ObjectSnapshot::Base(b) => &mut b.design,
        }
    }
    fn design(&self) -> &Design {
        match self {
            ObjectSnapshot::Craft(c) => &c.design,
            ObjectSnapshot::Base(b) => &b.design,
        }
    }
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

/// What to put in a bundle.
#[derive(Clone, Debug, Default)]
pub struct ExportSpec {
    pub description: String,
    /// Also include user materials that no exported design uses.
    pub all_custom_materials: bool,
    pub designs: Vec<Design>,
    pub include_scenario: bool,
    pub settings: Option<serde_json::Value>,
}

fn snapshot_world(w: &World) -> Scenario {
    Scenario {
        t: w.t,
        warp: w.warp,
        objects: w
            .objects
            .iter()
            .map(|o| match o {
                Object::Craft(c) => ObjectSnapshot::Craft(c.snapshot()),
                Object::Base(b) => ObjectSnapshot::Base(b.snapshot()),
            })
            .collect(),
    }
}

pub fn export(spec: ExportSpec, world: &World) -> Bundle {
    let scenario = spec.include_scenario.then(|| snapshot_world(world));
    // Every material referenced anywhere in the bundle travels with it.
    let mut ids: BTreeSet<String> = BTreeSet::new();
    let designs_in_scenario = scenario.iter().flat_map(|s| s.objects.iter().map(|o| o.design()));
    for d in spec.designs.iter().chain(designs_in_scenario) {
        for p in &d.parts {
            ids.insert(p.material.clone());
        }
    }
    if spec.all_custom_materials {
        ids.extend(materials::custom_materials().into_iter().map(|m| m.id));
    }
    let materials = ids.iter().filter_map(|id| material(id)).map(MaterialDef::from).collect();
    Bundle {
        format: FORMAT.into(),
        version: VERSION,
        description: spec.description,
        materials,
        designs: spec.designs,
        scenario,
        settings: spec.settings,
    }
}

pub fn to_json(b: &Bundle) -> String {
    serde_json::to_string_pretty(b).expect("bundle serialises")
}

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

pub fn parse(text: &str) -> Result<Bundle, String> {
    // Peek at the header first so a newer/foreign file gets a clear message.
    #[derive(Deserialize)]
    struct Header {
        format: Option<String>,
        version: Option<u32>,
    }
    let h: Header = serde_json::from_str(text).map_err(|e| format!("not a JSON file: {e}"))?;
    match h.format.as_deref() {
        Some(FORMAT) => {}
        Some(other) => return Err(format!("this is a '{other}' file, not an Ad Astra bundle")),
        None => return Err("missing \"format\": not an Ad Astra bundle (a single design file? use Load in the Toolbox)".into()),
    }
    let v = h.version.unwrap_or(0);
    if v > VERSION {
        return Err(format!("bundle version {v} is newer than this app understands ({VERSION}); update Ad Astra on this device"));
    }
    serde_json::from_str(text).map_err(|e| format!("bundle is damaged or incomplete: {e}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialConflict {
    /// Keep the local material; import the different one under a new id.
    KeepBoth,
    /// Overwrite the local USER material with the imported one (built-ins are never replaced).
    Replace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenarioMode {
    /// Don't touch the running simulation.
    Skip,
    /// Replace the clock and all objects with the bundle's.
    Replace,
    /// Keep the current clock and objects, add the bundle's objects to them.
    Add,
}

/// What the user picked in the import dialog.
#[derive(Clone, Debug)]
pub struct ImportChoice {
    pub materials: bool,
    pub designs: bool,
    pub scenario: ScenarioMode,
    pub conflict: MaterialConflict,
}

/// What happened, for the user to read.
#[derive(Clone, Debug, Default)]
pub struct ImportReport {
    pub added_materials: Vec<String>,
    pub reused_materials: Vec<String>,
    /// (id in the file, id it was imported as)
    pub renamed_materials: Vec<(String, String)>,
    pub replaced_materials: Vec<String>,
    pub designs: Vec<Design>,
    pub objects_added: usize,
    pub scenario_replaced: bool,
    pub problems: Vec<String>,
}

impl ImportReport {
    pub fn summary(&self) -> Vec<String> {
        let mut v = Vec::new();
        if !self.added_materials.is_empty() {
            v.push(format!("Added materials: {}", self.added_materials.join(", ")));
        }
        if !self.reused_materials.is_empty() {
            v.push(format!("Already identical here: {}", self.reused_materials.join(", ")));
        }
        for (a, b) in &self.renamed_materials {
            v.push(format!("'{a}' differs from the one on this device → imported as '{b}'"));
        }
        if !self.replaced_materials.is_empty() {
            v.push(format!("Replaced your materials: {}", self.replaced_materials.join(", ")));
        }
        if !self.designs.is_empty() {
            v.push(format!("Designs: {}", self.designs.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", ")));
        }
        if self.scenario_replaced {
            v.push(format!("Simulation replaced ({} objects)", self.objects_added));
        } else if self.objects_added > 0 {
            v.push(format!("Added {} objects to the simulation", self.objects_added));
        }
        v.extend(self.problems.iter().map(|p| format!("⚠ {p}")));
        v
    }
}

fn rename_materials(d: &mut Design, map: &HashMap<String, String>) {
    for p in &mut d.parts {
        if let Some(n) = map.get(&p.material) {
            p.material = n.clone();
        }
    }
}

/// Apply a bundle. Designs are returned in the report (the caller saves them to
/// disk); materials are registered immediately; the scenario is applied to `world`.
pub fn apply(mut b: Bundle, choice: &ImportChoice, world: &mut World) -> ImportReport {
    let mut rep = ImportReport::default();
    // 1. Materials (always resolved when designs/objects are imported, because those
    //    need them; `choice.materials` only controls whether UNUSED ones are added).
    let mut used: BTreeSet<String> = BTreeSet::new();
    if choice.designs {
        used.extend(b.designs.iter().flat_map(|d| d.parts.iter().map(|p| p.material.clone())));
    }
    if choice.scenario != ScenarioMode::Skip
        && let Some(s) = &b.scenario
    {
        used.extend(s.objects.iter().flat_map(|o| o.design().parts.iter().map(|p| p.material.clone())));
    }
    let mut renames: HashMap<String, String> = HashMap::new();
    for def in b.materials.drain(..) {
        if !choice.materials && !used.contains(&def.id) {
            continue;
        }
        let problems = def.problems();
        if !problems.is_empty() {
            rep.problems.push(format!("material '{}' skipped: {}", def.id, problems.join("; ")));
            continue;
        }
        match material(&def.id).map(MaterialDef::from) {
            None => match register_custom(def.clone()) {
                Ok(()) => rep.added_materials.push(def.id),
                Err(e) => rep.problems.push(e),
            },
            Some(local) if local.same_values(&def) => rep.reused_materials.push(def.id),
            Some(_) if choice.conflict == MaterialConflict::Replace && !is_builtin(&def.id) => match register_custom(def.clone()) {
                Ok(()) => rep.replaced_materials.push(def.id),
                Err(e) => rep.problems.push(e),
            },
            // Imported before (same file twice)? Reuse that copy instead of making another.
            Some(_) if let Some(prev) = materials::all_materials().into_iter().find(|m| m.id.starts_with(&format!("{}_imported", def.id)) && MaterialDef::from(*m).same_values(&MaterialDef { id: m.id.into(), name: m.name.into(), ..def.clone() })) => {
                renames.insert(def.id.clone(), prev.id.to_string());
                rep.reused_materials.push(format!("{} (as {})", def.id, prev.id));
            }
            Some(_) => {
                let new_id = unique_id(&format!("{}_imported", def.id));
                let renamed = MaterialDef { id: new_id.clone(), name: format!("{} (imported)", def.name), ..def.clone() };
                match register_custom(renamed) {
                    Ok(()) => {
                        renames.insert(def.id.clone(), new_id.clone());
                        rep.renamed_materials.push((def.id, new_id));
                    }
                    Err(e) => rep.problems.push(e),
                }
            }
        }
    }
    // Any material still unknown means the file was incomplete.
    for id in &used {
        if material(renames.get(id).unwrap_or(id)).is_none() {
            rep.problems.push(format!("material '{id}' is used but not in the file; parts using it fall back to aluminium"));
        }
    }

    // 2. Designs.
    if choice.designs {
        for mut d in b.designs.drain(..) {
            rename_materials(&mut d, &renames);
            rep.designs.push(d);
        }
    }

    // 3. Scenario.
    let mode = choice.scenario;
    if mode != ScenarioMode::Skip
        && let Some(mut s) = b.scenario.take()
    {
        if mode == ScenarioMode::Replace {
            *world = World::default();
            world.t = s.t;
            world.warp = s.warp;
            rep.scenario_replaced = true;
        }
        // Objects saved at time s.t; when ADDING into a world at a different
        // time, they continue from their saved state at the current clock.
        for mut o in s.objects.drain(..) {
            rename_materials(o.design_mut(), &renames);
            world.add_snapshot(o);
            rep.objects_added += 1;
        }
    }
    rep
}

impl World {
    /// Add a saved craft/base with a fresh id. Returns the id.
    pub fn add_snapshot(&mut self, o: ObjectSnapshot) -> u32 {
        let id = self.allocate_id();
        let t = self.t;
        self.objects.push(match o {
            ObjectSnapshot::Craft(c) => Object::Craft(CraftSim::from_snapshot(id, c, t)),
            ObjectSnapshot::Base(b) => Object::Base(BaseSim::from_snapshot(id, b, t)),
        });
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::materials::{MaterialDef, remove_custom};

    fn all() -> ImportChoice {
        ImportChoice { materials: true, designs: true, scenario: ScenarioMode::Replace, conflict: MaterialConflict::KeepBoth }
    }

    #[test]
    fn scenario_round_trip_continues_the_same_flight() {
        // Device A: run the demo for a while, export everything.
        let mut a = World::demo();
        for _ in 0..50 {
            a.advance(0.1, 1.0);
        }
        let json = to_json(&export(ExportSpec { include_scenario: true, ..Default::default() }, &a));
        // Device B: import into a fresh world.
        let mut b = World::default();
        let rep = apply(parse(&json).unwrap(), &all(), &mut b);
        assert!(rep.problems.is_empty(), "{:?}", rep.problems);
        assert_eq!(b.objects.len(), a.objects.len());
        assert_eq!(b.t, a.t);
        // Every craft has exactly the same state vector and fuel.
        for (oa, ob) in a.objects.iter().zip(&b.objects) {
            match (oa, ob) {
                (Object::Craft(x), Object::Craft(y)) => {
                    assert_eq!(x.state.r, y.state.r);
                    assert_eq!(x.state.v, y.state.v);
                    assert!((x.mass() - y.mass()).abs() < 1e-9, "{} vs {}", x.mass(), y.mass());
                    assert_eq!(x.program, y.program);
                    assert_eq!(x.status, y.status);
                }
                (Object::Base(x), Object::Base(y)) => {
                    assert_eq!(x.cabin.o2_kg, y.cabin.o2_kg);
                    assert_eq!(x.battery.energy_j, y.battery.energy_j);
                    for s in &x.inventory.stores {
                        assert_eq!(Some(s.amount_kg), y.inventory.stores.iter().find(|t| t.resource == s.resource).map(|t| t.amount_kg));
                    }
                }
                _ => panic!("object kinds differ"),
            }
        }
        // And they keep evolving identically for the same steps.
        a.advance(0.1, 1.0);
        b.warp = a.warp;
        b.paused = a.paused;
        b.advance(0.1, 1.0);
        for (oa, ob) in a.objects.iter().zip(&b.objects) {
            if let (Object::Craft(x), Object::Craft(y)) = (oa, ob) {
                assert!((x.state.r - y.state.r).length() < 1e-6);
            }
        }
    }

    #[test]
    fn designs_carry_their_materials_and_conflicts_get_new_ids() {
        // "Device A" has a user material that a design uses.
        let def = MaterialDef { id: "test_bundle_mat".into(), name: "Bundle test".into(), ..MaterialDef::from(material("ti64").unwrap()) };
        register_custom(def.clone()).unwrap();
        let mut d = crate::sim::presets::weather_sat();
        d.parts[0].material = "test_bundle_mat".into();
        let w = World::default();
        let json = to_json(&export(ExportSpec { designs: vec![d.clone()], ..Default::default() }, &w));
        let parsed = parse(&json).unwrap();
        assert!(parsed.materials.iter().any(|m| m.id == "test_bundle_mat"));
        // Built-ins used by the design travel too.
        assert!(parsed.materials.iter().any(|m| is_builtin(&m.id)));

        // "Device B" has a DIFFERENT material with the same id.
        let other = MaterialDef { density: 1234.0, ..def.clone() };
        register_custom(other).unwrap();
        let mut wb = World::default();
        let rep = apply(parsed, &all(), &mut wb);
        assert_eq!(rep.renamed_materials.len(), 1, "{:?}", rep.summary());
        let new_id = &rep.renamed_materials[0].1;
        assert_eq!(rep.designs[0].parts[0].material, *new_id);
        assert_eq!(material(new_id).unwrap().density, def.density);
        // Importing the same file again reuses that copy rather than making a third.
        let again = apply(parse(&json).unwrap(), &all(), &mut World::default());
        assert!(again.renamed_materials.is_empty(), "{:?}", again.summary());
        assert_eq!(again.designs[0].parts[0].material, *new_id);
        // Device B's own material is untouched.
        assert_eq!(material("test_bundle_mat").unwrap().density, 1234.0);
        remove_custom("test_bundle_mat");
        remove_custom(new_id);
    }

    #[test]
    fn identical_materials_are_reused_not_duplicated() {
        let d = crate::sim::presets::moon_base();
        let json = to_json(&export(ExportSpec { designs: vec![d], ..Default::default() }, &World::default()));
        let rep = apply(parse(&json).unwrap(), &all(), &mut World::default());
        assert!(rep.added_materials.is_empty() && rep.renamed_materials.is_empty(), "{:?}", rep.summary());
        assert!(!rep.reused_materials.is_empty());
    }

    #[test]
    fn foreign_and_future_files_are_refused_clearly() {
        assert!(parse("{\"name\":\"x\"}").unwrap_err().contains("not an Ad Astra bundle"));
        assert!(parse("{\"format\":\"ad-astra-bundle\",\"version\":99}").unwrap_err().contains("newer"));
        assert!(parse("not json").is_err());
    }
}
