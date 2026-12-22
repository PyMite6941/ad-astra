//! A *design* is what the builder edits and what gets saved to disk:
//! a kind (spacecraft / satellite / base), a list of parts, and a few
//! design-wide settings. Designs are JSON files in `designs/`.

use super::materials::material;
use super::resources::Resource;
use super::structure::{Part, PartFunction, mass_properties, MassProperties};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DesignKind {
    Spacecraft,
    Satellite,
    Base,
}

impl DesignKind {
    pub fn name(self) -> &'static str {
        match self {
            DesignKind::Spacecraft => "Spaceship",
            DesignKind::Satellite => "Satellite",
            DesignKind::Base => "Base",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub name: String,
    pub kind: DesignKind,
    pub parts: Vec<Part>,
    /// Drag coefficient Cd for the whole vehicle (ASSUMPTION: 0.3–0.8 for rockets,
    /// ~2.2 for satellites in free-molecular flow).
    pub drag_coefficient: f64,
    /// Constant electrical load of avionics/equipment, W.
    pub power_load_w: f64,
    /// Base only: fraction of cabin gas that is O₂ (0.21 sea-level air; 0.34 at 56.5 kPa
    /// is NASA's exploration atmosphere).
    pub cabin_o2_fraction: f64,
    pub notes: String,
}

impl Design {
    pub fn new(name: &str, kind: DesignKind) -> Design {
        Design {
            name: name.into(),
            kind,
            parts: Vec::new(),
            drag_coefficient: if kind == DesignKind::Satellite { 2.2 } else { 0.5 },
            power_load_w: if kind == DesignKind::Base { 2_000.0 } else { 200.0 },
            cabin_o2_fraction: 0.265,
            notes: String::new(),
        }
    }

    pub fn next_part_id(&self) -> u32 {
        self.parts.iter().map(|p| p.id).max().unwrap_or(0) + 1
    }
    pub fn part(&self, id: u32) -> Option<&Part> {
        self.parts.iter().find(|p| p.id == id)
    }
    pub fn part_mut(&mut self, id: u32) -> Option<&mut Part> {
        self.parts.iter_mut().find(|p| p.id == id)
    }
    pub fn mass_properties(&self) -> MassProperties {
        mass_properties(&self.parts)
    }
    pub fn crew(&self) -> u32 {
        self.parts
            .iter()
            .map(|p| match p.function {
                PartFunction::Habitat { crew, .. } | PartFunction::Payload { crew } => crew,
                _ => 0,
            })
            .sum()
    }
    /// Stage numbers present, highest (fires first) first.
    pub fn stages(&self) -> Vec<u32> {
        let mut s: Vec<u32> = self.parts.iter().map(|p| p.stage).collect();
        s.sort_unstable_by(|a, b| b.cmp(a));
        s.dedup();
        s
    }

    /// Problems that make the design physically meaningless. Shown in the builder;
    /// a design with errors cannot be deployed.
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        if self.parts.is_empty() {
            errs.push("Design has no parts.".into());
        }
        for p in &self.parts {
            let tag = format!("'{}' (#{})", p.name, p.id);
            if p.size.iter().any(|s| !s.is_finite() || *s <= 0.0) {
                errs.push(format!("{tag}: every size must be > 0."));
            }
            if p.position.iter().chain(p.rotation_deg.iter()).any(|v| !v.is_finite()) {
                errs.push(format!("{tag}: position/rotation must be finite numbers."));
            }
            if material(&p.material).is_none() {
                errs.push(format!("{tag}: unknown material '{}'.", p.material));
            }
            if let Some(t) = p.wall_thickness() {
                let min_dim = p.size.iter().cloned().fold(f64::INFINITY, f64::min);
                if t <= 0.0 || t * 2.0 >= min_dim {
                    errs.push(format!("{tag}: wall thickness must be > 0 and < half the smallest size."));
                }
            }
            match &p.function {
                PartFunction::Tank { resource, capacity_kg, min_kg, initial_kg } => {
                    if *capacity_kg <= 0.0 || *min_kg < 0.0 || min_kg > capacity_kg {
                        errs.push(format!("{tag}: need 0 ≤ min ≤ capacity and capacity > 0."));
                    }
                    if initial_kg > capacity_kg || *initial_kg < 0.0 {
                        errs.push(format!("{tag}: initial amount must be between 0 and capacity."));
                    }
                    let fits = p.interior_volume() * resource.storage_density();
                    if *capacity_kg > fits * 1.001 {
                        errs.push(format!(
                            "{tag}: {capacity_kg:.0} kg of {} needs {:.2} m³ but the tank holds {:.2} m³ — make it bigger or hollow.",
                            resource.name(),
                            capacity_kg / resource.storage_density(),
                            p.interior_volume()
                        ));
                    }
                }
                PartFunction::Engine { thrust_vac_n, isp_vac_s, isp_sl_s, min_throttle, .. } => {
                    if *thrust_vac_n <= 0.0 || *isp_vac_s <= 0.0 || *isp_sl_s < 0.0 || isp_sl_s > isp_vac_s {
                        errs.push(format!("{tag}: need thrust > 0 and 0 ≤ sea-level Isp ≤ vacuum Isp."));
                    }
                    if !(0.0..=1.0).contains(min_throttle) {
                        errs.push(format!("{tag}: minimum throttle must be 0–1."));
                    }
                }
                PartFunction::Habitat { pressure_kpa, .. } if *pressure_kpa < 0.0 => {
                    errs.push(format!("{tag}: pressure can't be negative."));
                }
                PartFunction::Habitat { .. } if p.wall_thickness().is_none() => {
                    errs.push(format!("{tag}: a habitat must be a hollow (shell) part."));
                }
                PartFunction::SolarPanel { efficiency, .. } if !(0.0..=0.9).contains(efficiency) => {
                    errs.push(format!("{tag}: panel efficiency must be 0–0.9 (best lab cells ≈ 0.47)."));
                }
                PartFunction::Farm { crop, .. } if super::farm::crop(crop).is_none() => {
                    errs.push(format!("{tag}: unknown crop '{crop}'."));
                }
                PartFunction::Photobioreactor { photons_per_o2, .. } if *photons_per_o2 < super::bio::QUANTUM_REQUIREMENT_MIN => {
                    errs.push(format!("{tag}: at least 8 photons are needed per O₂ molecule (physical minimum)."));
                }
                PartFunction::Photobioreactor { absorbed_fraction, .. } if !(0.0..=1.0).contains(absorbed_fraction) => {
                    errs.push(format!("{tag}: the absorbed light fraction must be 0–1."));
                }
                PartFunction::Photobioreactor { led_efficacy_umol_per_j, .. } if *led_efficacy_umol_per_j <= 0.0 => {
                    errs.push(format!("{tag}: LED efficacy must be above 0."));
                }
                PartFunction::WasteBioreactor { degradable_fraction, .. } if !(0.0..=1.0).contains(degradable_fraction) => {
                    errs.push(format!("{tag}: the degradable fraction must be 0–1."));
                }
                _ => {}
            }
        }
        if self.kind == DesignKind::Spacecraft
            && !self.parts.iter().any(|p| matches!(p.function, PartFunction::Engine { .. }))
        {
            errs.push("A spaceship needs at least one Engine part.".into());
        }
        if self.kind != DesignKind::Base {
            for p in &self.parts {
                if let PartFunction::Engine { propellant, .. } = p.function {
                    let fed = self.parts.iter().any(|q| {
                        q.stage == p.stage && matches!(q.function, PartFunction::Tank { resource, .. } if resource == propellant)
                    });
                    if !fed {
                        errs.push(format!(
                            "Engine '{}' (stage {}) has no {} tank in the same stage.",
                            p.name,
                            p.stage,
                            propellant.name()
                        ));
                    }
                }
            }
        }
        errs
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<PathBuf> {
        let safe: String = self
            .name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let path = dir.join(format!("{safe}.json"));
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::files::write(&path, &json)?;
        Ok(path)
    }

    /// Load a design file. Rejects files over 4 MB (designs are untrusted input).
    pub fn load(path: &Path) -> Result<Design, String> {
        let len = crate::files::len(path).map_err(|e| e.to_string())?;
        if len > 4 * 1024 * 1024 {
            return Err("design file is larger than 4 MB".into());
        }
        let text = crate::files::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| format!("not a valid design file: {e}"))
    }
}

/// All `.json` designs in a folder.
pub fn list_designs(dir: &Path) -> Vec<PathBuf> {
    crate::files::list(dir).into_iter().filter(|p| p.extension().is_some_and(|x| x == "json")).collect()
}

/// Convenience used by presets: total resource of one kind held in tanks.
pub fn tank_total(parts: &[Part], r: Resource) -> f64 {
    parts
        .iter()
        .map(|p| match p.function {
            PartFunction::Tank { resource, initial_kg, .. } if resource == r => initial_kg,
            _ => 0.0,
        })
        .sum()
}
