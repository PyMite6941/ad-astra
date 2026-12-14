//! Physical constants. Each one says where the number comes from, so you can
//! cite it in the paper.

/// Standard gravity, used to turn specific impulse (s) into exhaust speed (m/s).
/// Exact by definition (CGPM 1901).
pub const G0: f64 = 9.806_65;

/// Speed of light in m/s. Exact by definition of the metre (SI).
pub const SPEED_OF_LIGHT: f64 = 299_792_458.0;

/// Earth's gravitational parameter GM in m^3/s^2 (IERS / WGS 84).
pub const EARTH_MU: f64 = 3.986_004_418e14;
/// Earth's mean radius in m.
pub const EARTH_RADIUS: f64 = 6_371_000.0;
/// Earth's equatorial radius in m (WGS 84). J2 is defined with this radius,
/// not the mean one, so the J2 formula must use it.
pub const EARTH_EQUATORIAL_RADIUS: f64 = 6_378_137.0;
/// Earth's J2 oblateness term (unitless, EGM2008, referenced to
/// EARTH_EQUATORIAL_RADIUS).
pub const EARTH_J2: f64 = 1.082_63e-3;
/// Earth's rotation rate in rad/s (sidereal day).
pub const EARTH_ROTATION: f64 = 7.292_115_9e-5;

/// Moon's gravitational parameter GM in m^3/s^2 (NASA Moon fact sheet).
pub const MOON_MU: f64 = 4.904_869_5e12;
/// Moon's mean radius in m.
pub const MOON_RADIUS: f64 = 1_737_400.0;
/// Moon's rotation rate in rad/s (one turn per 27.32 days).
pub const MOON_ROTATION: f64 = 2.661_7e-6;
/// Mean Earth-Moon distance, centre to centre, in m.
pub const EARTH_MOON_DISTANCE: f64 = 384_400_000.0;

/// Hydrogen lower heating value in Wh/kg (33.3 kWh/kg, the value in the
/// team spreadsheet tab 01_Assumptions).
pub const H2_LHV_WH_PER_KG: f64 = 33_330.0;
/// Molar masses in kg/mol, used for water splitting: 2 H2O -> 2 H2 + O2.
pub const MOLAR_MASS_H2: f64 = 2.016e-3;
pub const MOLAR_MASS_O2: f64 = 31.998e-3;
pub const MOLAR_MASS_H2O: f64 = 18.015e-3;
