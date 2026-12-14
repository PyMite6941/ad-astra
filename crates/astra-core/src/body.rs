//! Planets and moons.

use crate::constants::*;
use crate::vec3::Vec3;

#[derive(Clone, Debug)]
pub struct CelestialBody {
    pub name: &'static str,
    /// Mean radius in m.
    pub radius_m: f64,
    /// GM in m^3/s^2. Using GM directly is more accurate than G times M,
    /// because GM is measured very precisely and G is not.
    pub mu: f64,
    /// Air density at the surface in kg/m^3 (0 for the Moon).
    pub surface_density: f64,
    /// Height over which the air gets e (2.718) times thinner, in m.
    pub scale_height_m: f64,
    /// Spin rate in rad/s around the z axis.
    pub rotation_rad_s: f64,
    /// J2 oblateness (how squashed the planet is). 0 means a perfect sphere.
    pub j2: f64,
    /// The radius that J2 was measured against, in m. For Earth this is the
    /// equatorial radius (6378.137 km), not the mean radius. Using the wrong
    /// one makes the J2 pull about 0.2% too weak.
    pub j2_ref_radius_m: f64,
}

impl CelestialBody {
    pub fn earth() -> Self {
        Self {
            name: "Earth",
            radius_m: EARTH_RADIUS,
            mu: EARTH_MU,
            surface_density: 1.225,
            scale_height_m: 8_500.0,
            rotation_rad_s: EARTH_ROTATION,
            j2: EARTH_J2,
            j2_ref_radius_m: EARTH_EQUATORIAL_RADIUS,
        }
    }

    pub fn moon() -> Self {
        Self {
            name: "Moon",
            radius_m: MOON_RADIUS,
            mu: MOON_MU,
            surface_density: 0.0,
            scale_height_m: 1.0,
            rotation_rad_s: MOON_ROTATION,
            // The Moon's J2 is about 2.03e-4, but its gravity is much lumpier
            // than that (mascons), so a single J2 term would look more exact
            // than it really is. Left at 0 for now.
            j2: 0.0,
            j2_ref_radius_m: MOON_RADIUS,
        }
    }

    /// Gravity at the surface in m/s^2: g = GM / r^2.
    pub fn surface_gravity(&self) -> f64 {
        self.mu / (self.radius_m * self.radius_m)
    }

    /// Inverse-square gravity as an acceleration (m/s^2), pointing at the centre.
    pub fn gravity_at(&self, pos: Vec3) -> Vec3 {
        let r = pos.length();
        if r <= 0.0 {
            return Vec3::ZERO;
        }
        -pos * (self.mu / (r * r * r))
    }

    /// Extra acceleration from the planet's bulge (J2). Zero when j2 is 0.
    pub fn j2_acceleration_at(&self, pos: Vec3) -> Vec3 {
        let r = pos.length();
        if self.j2 == 0.0 || r == 0.0 {
            return Vec3::ZERO;
        }
        let z2_r2 = (pos.z * pos.z) / (r * r);
        let re = self.j2_ref_radius_m;
        let k = 1.5 * self.j2 * self.mu * re * re / r.powi(5);
        Vec3::new(
            k * pos.x * (5.0 * z2_r2 - 1.0),
            k * pos.y * (5.0 * z2_r2 - 1.0),
            k * pos.z * (5.0 * z2_r2 - 3.0),
        )
    }

    /// Air density at a height above the surface (kg/m^3). Simple
    /// exponential model; good enough below about 100 km.
    pub fn air_density(&self, altitude_m: f64) -> f64 {
        if self.surface_density <= 0.0 || altitude_m < 0.0 {
            return 0.0;
        }
        self.surface_density * (-altitude_m / self.scale_height_m).exp()
    }

    /// Velocity of the air at `pos` because the planet spins (the air turns
    /// with the ground). Drag uses speed relative to this air.
    pub fn air_velocity_at(&self, pos: Vec3) -> Vec3 {
        Vec3::new(0.0, 0.0, self.rotation_rad_s).cross(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moon_surface_gravity_is_about_1_62() {
        assert!((CelestialBody::moon().surface_gravity() - 1.625).abs() < 0.01);
    }

    #[test]
    fn earth_surface_gravity_is_about_9_82() {
        // 9.82 at mean radius; the 9.81 we learn includes Earth's spin.
        assert!((CelestialBody::earth().surface_gravity() - 9.82).abs() < 0.01);
    }

    #[test]
    fn moon_has_no_air() {
        let moon = CelestialBody::moon();
        assert_eq!(moon.air_density(0.0), 0.0);
        assert_eq!(moon.air_density(10_000.0), 0.0);
    }

    #[test]
    fn earth_air_halves_about_every_5_9_km() {
        let earth = CelestialBody::earth();
        let half = earth.scale_height_m * std::f64::consts::LN_2;
        assert!((earth.air_density(half) - 0.6125).abs() < 1e-9);
    }

    #[test]
    fn j2_pulls_harder_at_the_equator_than_at_the_pole() {
        let earth = CelestialBody::earth();
        let r = earth.radius_m + 400_000.0;
        // At the equator J2 adds pull toward the centre (points along -x).
        assert!(earth.j2_acceleration_at(Vec3::new(r, 0.0, 0.0)).x < 0.0);
        // Over the pole it pushes outward a little (points along +z).
        assert!(earth.j2_acceleration_at(Vec3::new(0.0, 0.0, r)).z > 0.0);
    }
}
