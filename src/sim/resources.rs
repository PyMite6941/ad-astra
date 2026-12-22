//! Resource storage with min / max / rate limits, and the bookkeeping that
//! tells you WHY a process could not run at full rate.
//!
//! Each step:  amount_next = amount + (in − out)·dt,
//! where "out" can never take the amount below `min_kg` (an unusable reserve /
//! residual) and "in" can never push it above `max_kg` (tank capacity).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Resource {
    /// Rocket propellant (fuel + oxidiser treated as one mixed mass).
    Propellant,
    /// Xenon / hydrazine for small satellite thrusters.
    MonoPropellant,
    Water,
    Oxygen,
    Hydrogen,
    CarbonDioxide,
    Methane,
    Nitrogen,
    Food,
    Regolith,
    /// Inedible plant matter (stems, leaves, roots), dry mass. Added last so
    /// older saved files still read.
    Biomass,
}

impl Resource {
    pub const ALL: [Resource; 11] = [
        Resource::Propellant,
        Resource::MonoPropellant,
        Resource::Water,
        Resource::Oxygen,
        Resource::Hydrogen,
        Resource::CarbonDioxide,
        Resource::Methane,
        Resource::Nitrogen,
        Resource::Food,
        Resource::Regolith,
        Resource::Biomass,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Resource::Propellant => "Propellant",
            Resource::MonoPropellant => "Monopropellant",
            Resource::Water => "Water",
            Resource::Oxygen => "Oxygen",
            Resource::Hydrogen => "Hydrogen",
            Resource::CarbonDioxide => "CO₂",
            Resource::Methane => "Methane",
            Resource::Nitrogen => "Nitrogen",
            Resource::Food => "Food",
            Resource::Regolith => "Regolith",
            Resource::Biomass => "Inedible biomass",
        }
    }
    /// Storage density used to check a tank's contents fit its interior volume, kg/m³.
    /// Liquids at storage conditions; gases as typical high-pressure/cryo storage.
    /// (LOX 1141, LH2 71, water 1000, kerosene/LOX mix ≈ 1030, CH4 liquid 423.)
    pub fn storage_density(self) -> f64 {
        match self {
            Resource::Propellant => 1030.0,
            Resource::MonoPropellant => 1010.0,
            Resource::Water => 1000.0,
            Resource::Oxygen => 1141.0,
            Resource::Hydrogen => 71.0,
            Resource::CarbonDioxide => 1100.0,
            Resource::Methane => 423.0,
            Resource::Nitrogen => 808.0,
            Resource::Food => 600.0,
            Resource::Regolith => 1500.0,
            // Loosely packed dry plant residue — ASSUMPTION.
            Resource::Biomass => 150.0,
        }
    }
}

/// One store of one resource.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Store {
    pub resource: Resource,
    pub amount_kg: f64,
    /// Reserve that may never be drawn (residuals, safety margin).
    pub min_kg: f64,
    /// Capacity.
    pub max_kg: f64,
    /// Maximum fill / draw rate, kg/s (pumps, valves). `f64::INFINITY` = unlimited.
    /// (Saved as null in JSON when unlimited: JSON has no infinity.)
    #[serde(with = "unlimited")]
    pub max_in_kg_s: f64,
    #[serde(with = "unlimited")]
    pub max_out_kg_s: f64,
}

impl Store {
    pub fn new(resource: Resource, amount: f64, min: f64, max: f64) -> Self {
        Store {
            resource,
            amount_kg: amount.clamp(0.0, max),
            min_kg: min,
            max_kg: max,
            max_in_kg_s: f64::INFINITY,
            max_out_kg_s: f64::INFINITY,
        }
    }
    /// How much could be taken this step (respecting the reserve and the draw rate).
    pub fn available(&self, dt: f64) -> f64 {
        (self.amount_kg - self.min_kg).max(0.0).min(self.max_out_kg_s * dt)
    }
    /// How much could be added this step.
    pub fn space(&self, dt: f64) -> f64 {
        (self.max_kg - self.amount_kg).max(0.0).min(self.max_in_kg_s * dt)
    }
    /// Take up to `kg`; returns what was actually taken.
    pub fn take(&mut self, kg: f64, dt: f64) -> f64 {
        let got = kg.max(0.0).min(self.available(dt));
        self.amount_kg -= got;
        got
    }
    /// Add up to `kg`; returns what was actually stored (the rest is lost/vented).
    pub fn put(&mut self, kg: f64, dt: f64) -> f64 {
        let put = kg.max(0.0).min(self.space(dt));
        self.amount_kg += put;
        put
    }
    pub fn fill_fraction(&self) -> f64 {
        if self.max_kg > 0.0 { self.amount_kg / self.max_kg } else { 0.0 }
    }
    pub fn at_reserve(&self) -> bool {
        self.amount_kg <= self.min_kg + 1e-9
    }
}

/// Why a process ran below its rated throughput this step.
#[derive(Clone, Debug, PartialEq)]
pub enum Limit {
    /// Ran at full rated capacity.
    Capacity,
    /// Ran out of an input (store at its reserve).
    Input(Resource),
    /// Output store full.
    OutputFull(Resource),
    /// Not enough electrical power.
    Power,
    /// Needs something the location doesn't have (e.g. a CO₂ atmosphere).
    Environment(&'static str),
    /// Switched off / nothing installed.
    Off,
    /// Nothing to do (e.g. cabin already at setpoint).
    Idle,
}

impl Limit {
    pub fn describe(&self) -> String {
        match self {
            Limit::Capacity => "full rated capacity".into(),
            Limit::Input(r) => format!("starved of {}", r.name()),
            Limit::OutputFull(r) => format!("{} storage full", r.name()),
            Limit::Power => "power-limited".into(),
            Limit::Environment(s) => format!("not possible here: {s}"),
            Limit::Off => "off".into(),
            Limit::Idle => "idle (not needed)".into(),
        }
    }
}

/// A set of stores keyed by resource (one aggregated store per resource).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Inventory {
    pub stores: Vec<Store>,
}

impl Inventory {
    pub fn get(&self, r: Resource) -> Option<&Store> {
        self.stores.iter().find(|s| s.resource == r)
    }
    pub fn get_mut(&mut self, r: Resource) -> Option<&mut Store> {
        self.stores.iter_mut().find(|s| s.resource == r)
    }
    pub fn amount(&self, r: Resource) -> f64 {
        self.get(r).map_or(0.0, |s| s.amount_kg)
    }
    pub fn available(&self, r: Resource, dt: f64) -> f64 {
        self.get(r).map_or(0.0, |s| s.available(dt))
    }
    pub fn space(&self, r: Resource, dt: f64) -> f64 {
        self.get(r).map_or(0.0, |s| s.space(dt))
    }
    pub fn take(&mut self, r: Resource, kg: f64, dt: f64) -> f64 {
        self.get_mut(r).map_or(0.0, |s| s.take(kg, dt))
    }
    pub fn put(&mut self, r: Resource, kg: f64, dt: f64) -> f64 {
        self.get_mut(r).map_or(0.0, |s| s.put(kg, dt))
    }
    /// Merge a store into the inventory (adds capacity to an existing one).
    pub fn add_store(&mut self, s: Store) {
        if let Some(e) = self.get_mut(s.resource) {
            e.amount_kg += s.amount_kg;
            e.min_kg += s.min_kg;
            e.max_kg += s.max_kg;
        } else {
            self.stores.push(s);
        }
    }
    pub fn total_mass(&self) -> f64 {
        self.stores.iter().map(|s| s.amount_kg).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_is_never_drawn() {
        let mut s = Store::new(Resource::Water, 10.0, 2.0, 20.0);
        assert_eq!(s.take(100.0, 1.0), 8.0);
        assert_eq!(s.amount_kg, 2.0);
        assert!(s.at_reserve());
    }

    #[test]
    fn capacity_is_never_exceeded() {
        let mut s = Store::new(Resource::Oxygen, 18.0, 0.0, 20.0);
        assert_eq!(s.put(5.0, 1.0), 2.0);
        assert_eq!(s.amount_kg, 20.0);
    }

    #[test]
    fn rate_limits_apply() {
        let mut s = Store::new(Resource::Water, 100.0, 0.0, 200.0);
        s.max_out_kg_s = 0.5;
        assert_eq!(s.take(10.0, 4.0), 2.0);
    }
}

/// serde helper: an `f64` where infinity means "no limit". JSON cannot hold
/// infinity, so it is written as `null` and read back as `f64::INFINITY`.
mod unlimited {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
        if v.is_finite() { s.serialize_f64(*v) } else { s.serialize_none() }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        Ok(Option::<f64>::deserialize(d)?.unwrap_or(f64::INFINITY))
    }
}
