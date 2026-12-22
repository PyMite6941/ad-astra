//! Material catalog. Parts in the builder reference these by `id`.
//!
//! Values are TYPICAL room-temperature handbook values (ASM Handbook / MatWeb
//! datasheets for the named alloy & temper). Real parts vary with supplier,
//! temperature and processing — the `confidence` field says how much to trust each.
//! UV columns are deliberately coarse: `uv_transmittance` is the fraction of
//! 280–400 nm light passing a few mm of the material; `uv_limit_mj_m2` is an
//! ASSUMED cumulative UV dose at which the material should be inspected/replaced
//! (None = not UV-limited, e.g. metals).

use super::units::Confidence;

#[derive(Debug)]
pub struct Material {
    pub id: &'static str,
    pub name: &'static str,
    /// kg/m³
    pub density: f64,
    /// Young's modulus E, Pa
    pub youngs_modulus: f64,
    pub poisson: f64,
    /// Tensile yield strength, Pa (for brittle materials: tensile strength)
    pub yield_strength: f64,
    /// Ultimate tensile strength, Pa
    pub ultimate_strength: f64,
    /// Compressive strength, Pa (≈ yield for ductile metals)
    pub compressive_strength: f64,
    /// Service temperature window, K
    pub min_temp_k: f64,
    pub max_temp_k: f64,
    pub uv_transmittance: f64,
    pub uv_limit_mj_m2: Option<f64>,
    pub brittle: bool,
    pub confidence: Confidence,
    pub note: &'static str,
}

const fn mpa(x: f64) -> f64 {
    x * 1e6
}
const fn gpa(x: f64) -> f64 {
    x * 1e9
}

pub static MATERIALS: &[Material] = &[
    Material {
        id: "al6061", name: "Aluminium 6061-T6", density: 2700.0,
        youngs_modulus: gpa(68.9), poisson: 0.33, yield_strength: mpa(276.0), ultimate_strength: mpa(310.0),
        compressive_strength: mpa(276.0), min_temp_k: 20.0, max_temp_k: 423.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: None, brittle: false,
        confidence: Confidence::Handbook, note: "General structure. Strength drops quickly above ~150 °C.",
    },
    Material {
        id: "al2219", name: "Aluminium 2219-T87", density: 2840.0,
        youngs_modulus: gpa(73.1), poisson: 0.33, yield_strength: mpa(393.0), ultimate_strength: mpa(476.0),
        compressive_strength: mpa(393.0), min_temp_k: 20.0, max_temp_k: 473.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: None, brittle: false,
        confidence: Confidence::Handbook, note: "Weldable cryogenic tank alloy.",
    },
    Material {
        id: "ti64", name: "Titanium Ti-6Al-4V", density: 4430.0,
        youngs_modulus: gpa(113.8), poisson: 0.342, yield_strength: mpa(880.0), ultimate_strength: mpa(950.0),
        compressive_strength: mpa(970.0), min_temp_k: 20.0, max_temp_k: 673.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: None, brittle: false,
        confidence: Confidence::Handbook, note: "High strength-to-weight, hot structures, pressure vessels.",
    },
    Material {
        id: "ss304", name: "Stainless steel 304", density: 8000.0,
        youngs_modulus: gpa(193.0), poisson: 0.29, yield_strength: mpa(215.0), ultimate_strength: mpa(505.0),
        compressive_strength: mpa(215.0), min_temp_k: 4.0, max_temp_k: 1143.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: None, brittle: false,
        confidence: Confidence::Handbook, note: "Annealed. Cold-worked/cryo-formed sheet is much stronger.",
    },
    Material {
        id: "inconel718", name: "Inconel 718", density: 8190.0,
        youngs_modulus: gpa(200.0), poisson: 0.29, yield_strength: mpa(1034.0), ultimate_strength: mpa(1241.0),
        compressive_strength: mpa(1034.0), min_temp_k: 20.0, max_temp_k: 973.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: None, brittle: false,
        confidence: Confidence::Handbook, note: "Engines, hot parts.",
    },
    Material {
        id: "cfrp", name: "Carbon-fibre/epoxy (quasi-isotropic)", density: 1600.0,
        youngs_modulus: gpa(55.0), poisson: 0.3, yield_strength: mpa(600.0), ultimate_strength: mpa(600.0),
        compressive_strength: mpa(500.0), min_temp_k: 100.0, max_temp_k: 393.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: Some(500.0), brittle: true,
        confidence: Confidence::Approximate,
        note: "Laminate values depend entirely on layup. Epoxy matrix degrades under UV unless coated.",
    },
    Material {
        id: "vectran", name: "Vectran fabric (inflatable restraint layer)", density: 1400.0,
        youngs_modulus: gpa(30.0), poisson: 0.3, yield_strength: mpa(1000.0), ultimate_strength: mpa(1000.0),
        compressive_strength: 0.0, min_temp_k: 100.0, max_temp_k: 420.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: Some(50.0), brittle: false,
        confidence: Confidence::Approximate,
        note: "Effective woven-layer values (fibre alone ~3 GPa). Tension only. Must be UV-shielded.",
    },
    Material {
        id: "hdpe", name: "Polyethylene (HDPE)", density: 950.0,
        youngs_modulus: gpa(1.0), poisson: 0.42, yield_strength: mpa(26.0), ultimate_strength: mpa(32.0),
        compressive_strength: mpa(25.0), min_temp_k: 200.0, max_temp_k: 353.0,
        uv_transmittance: 0.1, uv_limit_mj_m2: Some(30.0), brittle: false,
        confidence: Confidence::Handbook, note: "Good hydrogen-rich radiation shielding; UV embrittles it.",
    },
    Material {
        id: "kapton", name: "Polyimide (Kapton HN)", density: 1420.0,
        youngs_modulus: gpa(2.5), poisson: 0.34, yield_strength: mpa(69.0), ultimate_strength: mpa(231.0),
        compressive_strength: mpa(69.0), min_temp_k: 4.0, max_temp_k: 673.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: Some(1000.0), brittle: false,
        confidence: Confidence::Handbook, note: "Thermal blankets. Absorbs UV strongly (darkens).",
    },
    Material {
        id: "fused_silica", name: "Fused silica glass", density: 2200.0,
        youngs_modulus: gpa(72.7), poisson: 0.16, yield_strength: mpa(50.0), ultimate_strength: mpa(50.0),
        compressive_strength: mpa(1100.0), min_temp_k: 4.0, max_temp_k: 1273.0,
        uv_transmittance: 0.9, uv_limit_mj_m2: None, brittle: true,
        confidence: Confidence::Handbook,
        note: "Windows. Brittle: tensile 'yield' is a design allowable. Transmits UV — crew behind it are exposed.",
    },
    Material {
        id: "polycarbonate", name: "Polycarbonate", density: 1200.0,
        youngs_modulus: gpa(2.4), poisson: 0.37, yield_strength: mpa(62.0), ultimate_strength: mpa(65.0),
        compressive_strength: mpa(80.0), min_temp_k: 233.0, max_temp_k: 388.0,
        uv_transmittance: 0.01, uv_limit_mj_m2: Some(100.0), brittle: false,
        confidence: Confidence::Handbook, note: "Inner window pane / UV blocker. Yellows under UV.",
    },
    Material {
        id: "regolith_loose", name: "Regolith (loose, shielding fill)", density: 1500.0,
        youngs_modulus: gpa(0.05), poisson: 0.3, yield_strength: 0.0, ultimate_strength: 0.0,
        compressive_strength: mpa(0.05), min_temp_k: 4.0, max_temp_k: 1373.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: None, brittle: true,
        confidence: Confidence::Approximate,
        note: "Bulk density of the top lunar regolith ≈ 1.5 g/cm³ (Apollo cores). Not a structural material.",
    },
    Material {
        id: "sulfur_concrete", name: "Sulfur-regolith concrete", density: 2400.0,
        youngs_modulus: gpa(15.0), poisson: 0.2, yield_strength: mpa(3.5), ultimate_strength: mpa(3.5),
        compressive_strength: mpa(33.0), min_temp_k: 150.0, max_temp_k: 390.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: None, brittle: true,
        confidence: Confidence::Approximate,
        note: "Lab simulant values. Sulfur melts at ~388 K — keep it out of the lunar noon Sun.",
    },
    Material {
        id: "sintered_regolith", name: "Sintered regolith brick", density: 2500.0,
        youngs_modulus: gpa(10.0), poisson: 0.2, yield_strength: mpa(5.0), ultimate_strength: mpa(5.0),
        compressive_strength: mpa(100.0), min_temp_k: 4.0, max_temp_k: 1273.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: None, brittle: true,
        confidence: Confidence::Approximate, note: "Wide spread in the literature (20–200 MPa compressive).",
    },
    Material {
        id: "water_ice", name: "Water / ice (shielding)", density: 920.0,
        youngs_modulus: gpa(9.0), poisson: 0.33, yield_strength: mpa(1.0), ultimate_strength: mpa(1.0),
        compressive_strength: mpa(5.0), min_temp_k: 4.0, max_temp_k: 273.0,
        uv_transmittance: 0.5, uv_limit_mj_m2: None, brittle: true,
        confidence: Confidence::Approximate, note: "Radiation shielding. Melts above 273 K (pressurised).",
    },
    Material {
        id: "concrete", name: "Concrete (Earth)", density: 2400.0,
        youngs_modulus: gpa(30.0), poisson: 0.2, yield_strength: mpa(3.0), ultimate_strength: mpa(3.0),
        compressive_strength: mpa(30.0), min_temp_k: 233.0, max_temp_k: 573.0,
        uv_transmittance: 0.0, uv_limit_mj_m2: None, brittle: true,
        confidence: Confidence::Handbook, note: "Unreinforced C30.",
    },
];

/// Look a material up by id: built-in catalog first, then user-defined materials.
pub fn material(id: &str) -> Option<&'static Material> {
    MATERIALS.iter().find(|m| m.id == id).or_else(|| custom_registry().read().ok()?.iter().copied().find(|m| m.id == id))
}

pub fn is_builtin(id: &str) -> bool {
    MATERIALS.iter().any(|m| m.id == id)
}

/// Built-ins followed by user-defined materials (for pickers).
pub fn all_materials() -> Vec<&'static Material> {
    let mut v: Vec<&'static Material> = MATERIALS.iter().collect();
    if let Ok(c) = custom_registry().read() {
        v.extend(c.iter().copied());
    }
    v
}

// ---------------------------------------------------------------------------
// User-defined materials
// ---------------------------------------------------------------------------
//
// Parts refer to materials by id, and the rest of the simulation holds
// `&'static Material`. User materials are therefore stored as leaked, immutable
// entries in a global registry: editing one registers a NEW entry under the same
// id (the old one stays valid for anything still holding it). The few hundred
// bytes this leaks per edit are irrelevant next to a running game.

fn custom_registry() -> &'static std::sync::RwLock<Vec<&'static Material>> {
    static REG: std::sync::OnceLock<std::sync::RwLock<Vec<&'static Material>>> = std::sync::OnceLock::new();
    REG.get_or_init(|| std::sync::RwLock::new(Vec::new()))
}

/// A material as plain data: what gets saved to `materials.json` and travels in
/// export bundles. Field meanings and units are those of [`Material`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaterialDef {
    pub id: String,
    pub name: String,
    /// kg/m³
    pub density: f64,
    /// Pa
    pub youngs_modulus: f64,
    pub poisson: f64,
    /// Pa
    pub yield_strength: f64,
    /// Pa
    pub ultimate_strength: f64,
    /// Pa
    pub compressive_strength: f64,
    /// K
    pub min_temp_k: f64,
    /// K
    pub max_temp_k: f64,
    /// 0..1
    pub uv_transmittance: f64,
    /// MJ/m², None = not UV-limited
    #[serde(default)]
    pub uv_limit_mj_m2: Option<f64>,
    #[serde(default)]
    pub brittle: bool,
    pub confidence: Confidence,
    #[serde(default)]
    pub note: String,
}

impl From<&Material> for MaterialDef {
    fn from(m: &Material) -> Self {
        MaterialDef {
            id: m.id.into(),
            name: m.name.into(),
            density: m.density,
            youngs_modulus: m.youngs_modulus,
            poisson: m.poisson,
            yield_strength: m.yield_strength,
            ultimate_strength: m.ultimate_strength,
            compressive_strength: m.compressive_strength,
            min_temp_k: m.min_temp_k,
            max_temp_k: m.max_temp_k,
            uv_transmittance: m.uv_transmittance,
            uv_limit_mj_m2: m.uv_limit_mj_m2,
            brittle: m.brittle,
            confidence: m.confidence,
            note: m.note.into(),
        }
    }
}

impl MaterialDef {
    /// Every rule a material must satisfy for the formulas to make sense.
    /// Returns human-readable problems (empty = valid).
    pub fn problems(&self) -> Vec<String> {
        let mut e = Vec::new();
        if self.id.is_empty() || !self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
            e.push("id must be non-empty and use only a–z, 0–9, '_' or '-'".into());
        }
        if self.id.len() > 48 {
            e.push("id is longer than 48 characters".into());
        }
        if self.name.trim().is_empty() {
            e.push("name is empty".into());
        }
        let nums = [
            ("density", self.density),
            ("Young's modulus", self.youngs_modulus),
            ("Poisson's ratio", self.poisson),
            ("yield strength", self.yield_strength),
            ("ultimate strength", self.ultimate_strength),
            ("compressive strength", self.compressive_strength),
            ("min temperature", self.min_temp_k),
            ("max temperature", self.max_temp_k),
            ("UV transmittance", self.uv_transmittance),
        ];
        for (n, v) in nums {
            if !v.is_finite() {
                e.push(format!("{n} is not a number"));
            }
        }
        if self.density <= 0.0 {
            e.push("density must be > 0".into());
        }
        if self.youngs_modulus <= 0.0 {
            e.push("Young's modulus must be > 0".into());
        }
        if !(0.0..0.5).contains(&self.poisson) {
            e.push("Poisson's ratio must be in [0, 0.5)".into());
        }
        // 0 is allowed for one of them: fabrics (Vectran) carry no compression,
        // loose regolith carries no tension. A material with neither is meaningless.
        if self.yield_strength < 0.0 || self.compressive_strength < 0.0 {
            e.push("strengths must be ≥ 0".into());
        }
        if self.yield_strength <= 0.0 && self.compressive_strength <= 0.0 {
            e.push("needs a tensile or a compressive strength above 0".into());
        }
        if self.ultimate_strength < self.yield_strength {
            e.push("ultimate strength must be ≥ yield strength".into());
        }
        if self.min_temp_k < 0.0 || self.min_temp_k >= self.max_temp_k {
            e.push("need 0 ≤ min temperature < max temperature".into());
        }
        if !(0.0..=1.0).contains(&self.uv_transmittance) {
            e.push("UV transmittance must be between 0 and 1".into());
        }
        if self.uv_limit_mj_m2.is_some_and(|u| !(u.is_finite() && u > 0.0)) {
            e.push("UV limit must be > 0 (or none)".into());
        }
        e
    }

    /// Same physical numbers (ignores the free-text note).
    pub fn same_values(&self, o: &MaterialDef) -> bool {
        MaterialDef { note: String::new(), ..self.clone() } == MaterialDef { note: String::new(), ..o.clone() }
    }

    fn leak(self) -> &'static Material {
        Box::leak(Box::new(Material {
            id: Box::leak(self.id.into_boxed_str()),
            name: Box::leak(self.name.into_boxed_str()),
            density: self.density,
            youngs_modulus: self.youngs_modulus,
            poisson: self.poisson,
            yield_strength: self.yield_strength,
            ultimate_strength: self.ultimate_strength,
            compressive_strength: self.compressive_strength,
            min_temp_k: self.min_temp_k,
            max_temp_k: self.max_temp_k,
            uv_transmittance: self.uv_transmittance,
            uv_limit_mj_m2: self.uv_limit_mj_m2,
            brittle: self.brittle,
            confidence: self.confidence,
            note: Box::leak(self.note.into_boxed_str()),
        }))
    }
}

/// Add or replace a user material. Built-in ids cannot be overridden.
pub fn register_custom(def: MaterialDef) -> Result<(), String> {
    let p = def.problems();
    if !p.is_empty() {
        return Err(format!("material '{}': {}", def.id, p.join("; ")));
    }
    if is_builtin(&def.id) {
        return Err(format!("'{}' is a built-in material id; pick another id", def.id));
    }
    let mut reg = custom_registry().write().map_err(|_| "material registry poisoned".to_string())?;
    let m = def.leak();
    match reg.iter().position(|x| x.id == m.id) {
        Some(i) => reg[i] = m,
        None => reg.push(m),
    }
    Ok(())
}

pub fn remove_custom(id: &str) {
    if let Ok(mut reg) = custom_registry().write() {
        reg.retain(|m| m.id != id);
    }
}

/// Current user materials as plain data (for saving / exporting).
pub fn custom_materials() -> Vec<MaterialDef> {
    custom_registry().read().map(|r| r.iter().map(|m| MaterialDef::from(*m)).collect()).unwrap_or_default()
}

/// A free id based on `base` ("cfrp" → "cfrp_2", "cfrp_3", …).
pub fn unique_id(base: &str) -> String {
    if material(base).is_none() {
        return base.to_string();
    }
    (2..).map(|k| format!("{base}_{k}")).find(|id| material(id).is_none()).unwrap()
}

/// Load `materials.json`-style data (a JSON array of MaterialDef) into the registry.
/// Returns how many loaded and the problems with any that were skipped.
pub fn load_custom_json(text: &str) -> (usize, Vec<String>) {
    let defs: Vec<MaterialDef> = match serde_json::from_str(text) {
        Ok(d) => d,
        Err(e) => return (0, vec![format!("not a valid materials file: {e}")]),
    };
    let mut ok = 0;
    let mut errs = Vec::new();
    for d in defs {
        match register_custom(d) {
            Ok(()) => ok += 1,
            Err(e) => errs.push(e),
        }
    }
    (ok, errs)
}

pub fn custom_json() -> String {
    serde_json::to_string_pretty(&custom_materials()).unwrap_or_else(|_| "[]".into())
}

/// Fall back to aluminium if a design references an unknown id (and say so in validation).
pub fn material_or_default(id: &str) -> &'static Material {
    material(id).unwrap_or(&MATERIALS[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_values_sane() {
        for (i, a) in MATERIALS.iter().enumerate() {
            assert!(a.density > 0.0 && a.youngs_modulus > 0.0, "{}", a.id);
            assert!(a.ultimate_strength >= a.yield_strength, "{}", a.id);
            assert!(a.min_temp_k < a.max_temp_k, "{}", a.id);
            for b in &MATERIALS[i + 1..] {
                assert_ne!(a.id, b.id);
            }
        }
    }

    #[test]
    fn builtins_pass_the_same_validation_as_user_materials() {
        for m in MATERIALS {
            assert!(MaterialDef::from(m).problems().is_empty(), "{}: {:?}", m.id, MaterialDef::from(m).problems());
        }
    }

    #[test]
    fn custom_material_round_trip_and_lookup() {
        let mut d = MaterialDef::from(material("al6061").unwrap());
        d.id = "test_custom_alloy".into();
        d.name = "Test alloy".into();
        d.yield_strength = 300e6;
        d.ultimate_strength = 350e6;
        register_custom(d.clone()).unwrap();
        let m = material("test_custom_alloy").unwrap();
        assert_eq!(m.yield_strength, 300e6);
        // JSON round trip keeps every number exactly.
        let back: MaterialDef = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(back, d);
        // Re-registering replaces.
        d.yield_strength = 310e6;
        register_custom(d).unwrap();
        assert_eq!(material("test_custom_alloy").unwrap().yield_strength, 310e6);
        remove_custom("test_custom_alloy");
        assert!(material("test_custom_alloy").is_none());
    }

    #[test]
    fn invalid_or_builtin_ids_are_rejected() {
        let mut d = MaterialDef::from(material("al6061").unwrap());
        assert!(register_custom(d.clone()).is_err(), "built-in id must be refused");
        d.id = "test_bad".into();
        d.poisson = 0.7;
        assert!(register_custom(d).is_err());
    }
}
