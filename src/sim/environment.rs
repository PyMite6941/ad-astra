//! The environment an object sits in: air, sunlight, UV, shadow, local gravity.
//!
//! Every function here is a small formula with its assumptions in the doc comment.

use super::bodies::{Body, BodyId, body};
use super::ephemeris;
use super::units::{AU, SOLAR_CONSTANT, UV_FRACTION_AM0};
use bevy::math::DVec3;

/// Air density at altitude h (m): ρ = ρ0·exp(−h/H). Zero for airless bodies.
pub fn air_density(b: &Body, altitude_m: f64) -> f64 {
    match b.atmosphere {
        Some(a) if altitude_m < 40.0 * a.scale_height_m => {
            a.surface_density * (-altitude_m.max(0.0) / a.scale_height_m).exp()
        }
        _ => 0.0,
    }
}

/// Static air pressure at altitude h (Pa), same exponential model.
pub fn air_pressure(b: &Body, altitude_m: f64) -> f64 {
    match b.atmosphere {
        Some(a) if altitude_m < 40.0 * a.scale_height_m => {
            a.surface_pressure_pa * (-altitude_m.max(0.0) / a.scale_height_m).exp()
        }
        _ => 0.0,
    }
}

/// Velocity of the air relative to a craft: the atmosphere co-rotates with the
/// planet, so the air at position r moves at ω × r. v_rel = v − ω × r.
pub fn airspeed_vector(id: BodyId, r: DVec3, v: DVec3) -> DVec3 {
    v - ephemeris::spin_vector(id).cross(r)
}

/// Total solar irradiance at a heliocentric distance d (m): S = 1361·(1 AU / d)² W/m².
/// Inverse-square law: the same power spreads over a sphere of area 4πd².
pub fn solar_irradiance(distance_m: f64) -> f64 {
    SOLAR_CONSTANT * (AU / distance_m).powi(2)
}

/// Cylindrical shadow test: is a point at `r` (relative to the body centre) in
/// the body's shadow? `sun_dir` is the unit vector from the body to the Sun.
/// Ignores the penumbra (the real shadow is a cone, not a cylinder).
pub fn in_shadow(r: DVec3, sun_dir: DVec3, body_radius: f64) -> bool {
    let along = r.dot(sun_dir);
    along < 0.0 && (r - sun_dir * along).length() < body_radius
}

/// Sunlight on an object in space around `body_id` at time t.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sunlight {
    /// W/m² on a surface facing the Sun (0 in shadow).
    pub irradiance: f64,
    /// UV part (<400 nm), W/m².
    pub uv_irradiance: f64,
    pub in_shadow: bool,
    pub sun_dir: DVec3,
}

pub fn sunlight_in_space(body_id: BodyId, r_rel_body: DVec3, t: f64) -> Sunlight {
    let b = body(body_id);
    let helio = ephemeris::heliocentric(body_id, t).pos + r_rel_body;
    let sun_dir = (-helio).normalize_or_zero();
    let shadow = body_id != BodyId::Sun && in_shadow(r_rel_body, ephemeris::sun_direction(body_id, t), b.radius_m);
    let s = if shadow { 0.0 } else { solar_irradiance(helio.length()) };
    Sunlight { irradiance: s, uv_irradiance: s * UV_FRACTION_AM0, in_shadow: shadow, sun_dir }
}

/// Sunlight on the ground at latitude/longitude (radians) of a body at time t.
/// The Sun's elevation comes from the real geometry: the Sun direction (from the
/// ephemeris) dotted with the local "up" vector (from the body's rotation).
/// Atmosphere: Beer–Lambert with air mass ≈ 1/sin(elevation):
///   transmitted = T_zenith ^ airmass.
#[derive(Clone, Copy, Debug, Default)]
pub struct SurfaceSun {
    pub elevation_rad: f64,
    /// W/m² on a surface facing the Sun (direct beam after the atmosphere).
    pub direct_normal: f64,
    /// W/m² on flat ground.
    pub on_horizontal: f64,
    pub uv_direct_normal: f64,
    pub sun_dir_local_up: DVec3,
}

pub fn surface_sun(body_id: BodyId, lat: f64, lon: f64, t: f64) -> SurfaceSun {
    let b = body(body_id);
    let up = ephemeris::orientation(body_id, t) * ephemeris::surface_unit_body_fixed(lat, lon);
    let sun_dir = ephemeris::sun_direction(body_id, t);
    let sin_el = up.dot(sun_dir).clamp(-1.0, 1.0);
    let elevation = sin_el.asin();
    let dist = ephemeris::heliocentric(body_id, t).pos.length();
    let s0 = solar_irradiance(dist);
    let (t_sun, t_uv) = match b.atmosphere {
        Some(a) if sin_el > 0.0 => {
            let airmass = 1.0 / sin_el.max(0.02);
            (a.solar_transmission.powf(airmass), a.uv_transmission.powf(airmass))
        }
        Some(_) => (0.0, 0.0),
        None => (1.0, 1.0),
    };
    let lit = if sin_el > 0.0 { 1.0 } else { 0.0 };
    SurfaceSun {
        elevation_rad: elevation,
        direct_normal: s0 * t_sun * lit,
        on_horizontal: s0 * t_sun * sin_el.max(0.0),
        uv_direct_normal: s0 * UV_FRACTION_AM0 * t_uv * lit,
        sun_dir_local_up: sun_dir,
    }
}

/// Local effective gravity on the surface at latitude `lat` (rad):
/// g_eff = GM/R² − ω²·R·cos²(lat)  (gravity minus the centrifugal term's vertical part).
pub fn surface_gravity_at(body_id: BodyId, lat: f64) -> f64 {
    let b = body(body_id);
    let w = ephemeris::spin_vector(body_id).length();
    b.surface_gravity() - w * w * b.radius_m * lat.cos().powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earth_air_density() {
        let e = body(BodyId::Earth);
        assert!((air_density(e, 0.0) - 1.217).abs() < 1e-9);
        assert!((air_density(e, 8_500.0) - 1.217 / std::f64::consts::E).abs() < 1e-9);
        assert_eq!(air_density(body(BodyId::Moon), 0.0), 0.0);
    }

    #[test]
    fn irradiance_inverse_square() {
        assert!((solar_irradiance(AU) - 1361.0).abs() < 1e-9);
        assert!((solar_irradiance(2.0 * AU) - 1361.0 / 4.0).abs() < 1e-9);
    }

    #[test]
    fn shadow_geometry() {
        let sun = DVec3::X;
        assert!(in_shadow(DVec3::new(-7e6, 0.0, 0.0), sun, 6.4e6));
        assert!(!in_shadow(DVec3::new(7e6, 0.0, 0.0), sun, 6.4e6));
        assert!(!in_shadow(DVec3::new(-7e6, 7e6, 0.0), sun, 6.4e6));
    }

    #[test]
    fn equator_gravity_is_reduced_by_spin() {
        let pole = surface_gravity_at(BodyId::Earth, std::f64::consts::FRAC_PI_2);
        let eq = surface_gravity_at(BodyId::Earth, 0.0);
        // ω²R ≈ 0.0337 m/s² for Earth.
        assert!((pole - eq - 0.0337).abs() < 5e-4);
    }

    #[test]
    fn noon_vs_midnight() {
        // Find the sub-solar longitude roughly by scanning and check day/night contrast.
        let t = 0.0;
        let lit: Vec<f64> = (0..36)
            .map(|k| surface_sun(BodyId::Moon, 0.0, (k as f64 * 10.0).to_radians(), t).on_horizontal)
            .collect();
        let max = lit.iter().cloned().fold(0.0, f64::max);
        let zeros = lit.iter().filter(|&&x| x == 0.0).count();
        assert!(max > 1300.0 && max < 1420.0, "max {max}");
        assert!((15..=21).contains(&zeros), "half the Moon is dark: {zeros}/36");
    }
}
