//! Electricity: how much each power part makes, and battery bookkeeping.
//!
//! Solar:  P = S · A · η · (geometry factor) · (1 − degradation)^years
//!   S = irradiance arriving (W/m², after any atmosphere — see environment.rs)
//!   A = panel area (the part's X × Z face), η = cell efficiency
//!   geometry factor depends on how the panel is mounted (`PanelMount`).
//! Fission / RTG: constant electrical output (RTG decay ignored — ASSUMPTION).
//! Battery: energy_next = energy + (charge·η_charge − discharge/η_discharge)·dt,
//!   with η_charge = η_discharge = √(round-trip efficiency), never below min SoC.

use super::bodies::{BodyId, OrbitModel, body};
use super::environment::{SurfaceSun, Sunlight};
use super::structure::{Part, PanelMount, PartFunction};
use super::units::{AU, SECONDS_PER_DAY, SECONDS_PER_YEAR};

/// Electrical output of one solar panel on the ground, W.
pub fn panel_on_surface(area: f64, eff: f64, mount: PanelMount, deg_per_year: f64, age_s: f64, sun: &SurfaceSun) -> f64 {
    let geom = match mount {
        PanelMount::Fixed => sun.on_horizontal,
        PanelMount::SunTracking => sun.direct_normal,
        // Vertical panel turned toward the Sun: cos(elevation).
        PanelMount::VerticalTracking => sun.direct_normal * sun.elevation_rad.cos().max(0.0),
    };
    geom * area * eff * (1.0 - deg_per_year).powf(age_s / SECONDS_PER_YEAR)
}

/// Electrical output of one solar panel on a spacecraft, W. A body-fixed panel
/// on a tumbling/pointing craft sees the Sun at varying angles; we use the
/// orbit-average factor 1/π for a flat plate spinning about an axis ⟂ to the
/// Sun (ASSUMPTION — set the panel to SunTracking for a gimballed array).
pub fn panel_in_space(area: f64, eff: f64, mount: PanelMount, deg_per_year: f64, age_s: f64, sun: &Sunlight) -> f64 {
    let geom = match mount {
        PanelMount::Fixed => 1.0 / std::f64::consts::PI,
        PanelMount::SunTracking | PanelMount::VerticalTracking => 1.0,
    };
    sun.irradiance * geom * area * eff * (1.0 - deg_per_year).powf(age_s / SECONDS_PER_YEAR)
}

/// Constant sources (fission + RTG) in a part list, W.
pub fn constant_sources_w(parts: &[Part]) -> f64 {
    parts
        .iter()
        .map(|p| match p.function {
            PartFunction::FissionReactor { power_kwe } => power_kwe * 1000.0,
            PartFunction::Rtg { power_we } => power_we,
            _ => 0.0,
        })
        .sum()
}

#[derive(Clone, Debug, Default)]
pub struct Battery {
    pub capacity_j: f64,
    pub energy_j: f64,
    pub min_soc: f64,
    pub round_trip: f64,
}

impl Battery {
    pub fn from_parts(parts: &[Part]) -> Battery {
        let mut cap = 0.0;
        let mut min_soc_weighted = 0.0;
        let mut eff_weighted = 0.0;
        for p in parts {
            if let PartFunction::Battery { capacity_kwh, round_trip_efficiency, min_soc } = p.function {
                cap += capacity_kwh * 3.6e6;
                min_soc_weighted += min_soc * capacity_kwh * 3.6e6;
                eff_weighted += round_trip_efficiency * capacity_kwh * 3.6e6;
            }
        }
        if cap == 0.0 {
            return Battery { round_trip: 1.0, ..Default::default() };
        }
        Battery { capacity_j: cap, energy_j: cap, min_soc: min_soc_weighted / cap, round_trip: eff_weighted / cap }
    }
    pub fn soc(&self) -> f64 {
        if self.capacity_j > 0.0 { self.energy_j / self.capacity_j } else { 0.0 }
    }
    /// Apply a net power (positive = surplus to charge, negative = deficit) for dt.
    /// Returns the power that could NOT be absorbed/supplied (W): surplus wasted
    /// (>0) or load unmet (<0).
    pub fn apply(&mut self, net_w: f64, dt: f64) -> f64 {
        let eta = self.round_trip.max(1e-6).sqrt();
        if net_w >= 0.0 {
            let room = self.capacity_j - self.energy_j;
            let stored = (net_w * dt * eta).min(room);
            self.energy_j += stored;
            net_w - stored / eta / dt
        } else {
            let avail = (self.energy_j - self.min_soc * self.capacity_j).max(0.0);
            let drawn = (-net_w * dt / eta).min(avail);
            self.energy_j -= drawn;
            net_w + drawn * eta / dt
        }
    }
    /// Power the battery could deliver right now for a step of dt, W.
    pub fn max_discharge_w(&self, dt: f64) -> f64 {
        let eta = self.round_trip.max(1e-6).sqrt();
        (self.energy_j - self.min_soc * self.capacity_j).max(0.0) * eta / dt
    }
}

/// Length of one solar day (sunrise to sunrise) on a body, s.
/// 1/P_solar = 1/P_spin − 1/P_orbit(Sun), where P_orbit is the period of the
/// planet the body belongs to (a moon goes round the Sun with its planet).
pub fn solar_day_s(id: BodyId) -> f64 {
    let b = body(id);
    let spin = b.rotation_period_s();
    let mut top = id;
    while let Some(p) = body(top).parent {
        if p == BodyId::Sun {
            break;
        }
        top = p;
    }
    let orbit = match body(top).orbit {
        OrbitModel::Mean(el) => {
            let a = el.a * AU;
            std::f64::consts::TAU * (a * a * a / body(BodyId::Sun).mu).sqrt()
        }
        _ => f64::INFINITY,
    };
    if top == BodyId::Sun || id == BodyId::Sun {
        return spin.abs();
    }
    (1.0 / (1.0 / spin - 1.0 / orbit)).abs()
}

pub fn solar_day_days(id: BodyId) -> f64 {
    solar_day_s(id) / SECONDS_PER_DAY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solar_days() {
        assert!((solar_day_days(BodyId::Earth) - 1.0).abs() < 0.001);
        assert!((solar_day_days(BodyId::Moon) - 29.53).abs() < 0.02);
        assert!((solar_day_days(BodyId::Mars) - 1.0275).abs() < 0.001);
        assert!((solar_day_days(BodyId::Venus) - 116.75).abs() < 0.5);
    }

    #[test]
    fn battery_round_trip_loss() {
        let mut b = Battery { capacity_j: 3.6e6, energy_j: 1.8e6, min_soc: 0.0, round_trip: 0.81 };
        b.apply(1000.0, 360.0); // push 0.1 kWh in → 0.09 kWh stored
        assert!((b.energy_j - 1.8e6 - 0.9 * 3.6e5).abs() < 1e-6);
        let unmet = b.apply(-1e6, 3600.0);
        assert!(unmet < 0.0 && b.energy_j.abs() < 1e-6);
    }
}
