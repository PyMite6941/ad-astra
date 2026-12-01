use glam::DVec3;

#[derive(Clone, Debug)]
pub struct CelestialBody {
    pub name: String,
    pub radius_m: f64,
    pub mu: f64,                 // Standard gravitational parameter (G * M) in m^3/s^2
    pub sea_level_density: f64,  // kg/m^3
    pub scale_height_m: f64,     // Atmospheric scale height (m)
    pub has_atmosphere: bool,
    pub rotation_rate_rad_s: f64,
}

impl CelestialBody {
    pub fn earth() -> Self {
        Self {
            name: "Earth".into(),
            radius_m: 6_371_000.0,
            mu: 3.986_004_418e14,
            sea_level_density: 1.225,
            scale_height_m: 8_500.0,
            has_atmosphere: true,
            rotation_rate_rad_s: 7.292_115_9e-5,
        }
    }

    pub fn moon() -> Self {
        Self {
            name: "Moon".into(),
            radius_m: 1_737_400.0,
            mu: 4.904_869_5e12,
            sea_level_density: 0.0,
            scale_height_m: 1.0,
            has_atmosphere: false,
            rotation_rate_rad_s: 2.661_7e-6,
        }
    }

    /// Inverse-square gravitational acceleration vector (m/s^2)
    pub fn gravity_at(&self, pos_from_center: DVec3) -> DVec3 {
        let r = pos_from_center.length();
        if r <= 0.0 {
            return DVec3::ZERO;
        }
        -pos_from_center * (self.mu / r.powi(3))
    }

    /// Exponential atmospheric density model (kg/m^3)
    pub fn air_density(&self, altitude_m: f64) -> f64 {
        if !self.has_atmosphere || altitude_m < 0.0 {
            return 0.0;
        }
        self.sea_level_density * (-altitude_m / self.scale_height_m).exp()
    }

    // TODO (Rust Practice): Add a `pub fn mars() -> Self` constructor here!
    // Mars values: radius_m = 3_389_500.0, mu = 4.282_837e13,
    // sea_level_density = 0.020, scale_height_m = 11_100.0, has_atmosphere = true
}

// Run `cargo test` in your terminal to execute these tests!
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moon_has_no_atmosphere() {
        let moon = CelestialBody::moon();
        assert_eq!(moon.air_density(0.0), 0.0);
        assert_eq!(moon.air_density(50_000.0), 0.0);
    }

    #[test]
    fn earth_surface_gravity_is_approx_9_81() {
        let earth = CelestialBody::earth();
        let g = earth.gravity_at(DVec3::new(0.0, earth.radius_m, 0.0)).length();
        assert!((g - 9.81).abs() < 0.05);
    }
}