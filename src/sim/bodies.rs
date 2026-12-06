//! Catalog of solar-system bodies: physical constants, orbit model, rotation
//! model, atmosphere and render hints.
//!
//! Sources (each value below comes from one of these):
//! * GM, radii, atmospheres, temperatures — NASA/NSSDC Planetary Fact Sheets
//!   <https://nssdc.gsfc.nasa.gov/planetary/factsheet/> (mean radius, "surface"
//!   = 1 bar level for giant planets).
//! * Planet orbits — E. M. Standish, "Keplerian Elements for Approximate
//!   Positions of the Major Planets", JPL SSD, Table 1 (valid 1800–2050 AD).
//! * Moon orbit — mean elements from Meeus, *Astronomical Algorithms* ch. 47.
//! * Pole directions and rotation angles — IAU WGCCRE 2015 report (Archinal et al.
//!   2018), secular terms only (periodic/libration terms omitted).
//! * Minor moons (Io, Titan, …) — circular orbits in the parent's equator with
//!   the published period and semi-major axis. Their starting PHASE is NOT an
//!   ephemeris; it is illustrative.

use super::units::Confidence;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum BodyId {
    Sun,
    Mercury,
    Venus,
    Earth,
    Moon,
    Mars,
    Phobos,
    Deimos,
    Jupiter,
    Io,
    Europa,
    Ganymede,
    Callisto,
    Saturn,
    Titan,
    Uranus,
    Neptune,
    Triton,
    Pluto,
}

impl BodyId {
    pub const ALL: [BodyId; 19] = [
        BodyId::Sun,
        BodyId::Mercury,
        BodyId::Venus,
        BodyId::Earth,
        BodyId::Moon,
        BodyId::Mars,
        BodyId::Phobos,
        BodyId::Deimos,
        BodyId::Jupiter,
        BodyId::Io,
        BodyId::Europa,
        BodyId::Ganymede,
        BodyId::Callisto,
        BodyId::Saturn,
        BodyId::Titan,
        BodyId::Uranus,
        BodyId::Neptune,
        BodyId::Triton,
        BodyId::Pluto,
    ];

    pub fn body(self) -> &'static Body {
        body(self)
    }
    pub fn name(self) -> &'static str {
        body(self).name
    }
}

/// JPL-style mean orbital elements: value at J2000 plus a linear rate per Julian century.
/// Angles in degrees, `a` in AU (planets) or metres (the Moon, see `a_in_metres`).
#[derive(Clone, Copy, Debug)]
pub struct MeanElements {
    pub a: f64,
    pub e: f64,
    pub i_deg: f64,
    /// Mean longitude L.
    pub l_deg: f64,
    /// Longitude of periapsis ϖ = Ω + ω.
    pub peri_deg: f64,
    /// Longitude of the ascending node Ω.
    pub node_deg: f64,
    pub a_rate: f64,
    pub e_rate: f64,
    pub i_rate: f64,
    pub l_rate: f64,
    pub peri_rate: f64,
    pub node_rate: f64,
    /// false → `a` is in AU; true → `a` is in metres.
    pub a_in_metres: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum OrbitModel {
    /// The Sun: origin of the heliocentric frame.
    Fixed,
    /// Keplerian mean elements around `parent`, ecliptic J2000 frame.
    Mean(MeanElements),
    /// Circular orbit in the parent's equatorial plane. Negative period = retrograde.
    Circular { a_m: f64, period_s: f64, phase0_deg: f64 },
}

/// Exponential atmosphere ρ(h) = ρ0·exp(−h/H). Crude above ~100 km for Earth,
/// but it captures how drag dies off with altitude.
#[derive(Clone, Copy, Debug)]
pub struct Atmosphere {
    pub surface_pressure_pa: f64,
    pub surface_density: f64,
    pub scale_height_m: f64,
    /// Fraction of top-of-atmosphere UV (<400 nm) reaching the surface at zenith.
    pub uv_transmission: f64,
    /// Fraction of total sunlight reaching the surface at zenith (clear-ish sky).
    pub solar_transmission: f64,
    /// Atmosphere is mostly CO2 (enables MOXIE-type oxygen extraction).
    pub co2_rich: bool,
    pub confidence_note: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct Rotation {
    /// IAU north pole right ascension / declination at J2000 (ICRF / equatorial), degrees.
    pub pole_ra_deg: f64,
    pub pole_dec_deg: f64,
    /// Prime meridian angle W = w0 + w_rate·d, degrees, d = days since J2000.
    pub w0_deg: f64,
    /// Degrees per day. Negative = retrograde spin.
    pub w_rate_deg_per_day: f64,
}

#[derive(Debug)]
pub struct Body {
    pub id: BodyId,
    pub name: &'static str,
    pub parent: Option<BodyId>,
    /// Gravitational parameter GM, m³/s².
    pub mu: f64,
    /// Mean radius, m.
    pub radius_m: f64,
    pub orbit: OrbitModel,
    pub rotation: Rotation,
    pub atmosphere: Option<Atmosphere>,
    /// Typical surface (or 1-bar) temperature range, K.
    pub surface_temp_k: (f64, f64),
    /// Texture file under assets/textures, if we have one.
    pub texture: Option<&'static str>,
    /// Fallback colour (sRGB 0..1) for bodies without a texture.
    pub color: [f32; 3],
    /// Saturn's main rings: inner/outer radius in metres.
    pub rings_m: Option<(f64, f64)>,
    pub data_confidence: Confidence,
}

impl Body {
    /// Surface gravity g = GM / R², m/s² (ignores rotation).
    pub fn surface_gravity(&self) -> f64 {
        self.mu / (self.radius_m * self.radius_m)
    }
    /// Sidereal rotation period in seconds (negative = retrograde).
    pub fn rotation_period_s(&self) -> f64 {
        360.0 / self.rotation.w_rate_deg_per_day * 86_400.0
    }
    /// Is this a body you can stand on (no "surface" for gas giants / the Sun)?
    pub fn has_solid_surface(&self) -> bool {
        !matches!(
            self.id,
            BodyId::Sun | BodyId::Jupiter | BodyId::Saturn | BodyId::Uranus | BodyId::Neptune
        )
    }
}

const fn planet(
    a: f64, e: f64, i: f64, l: f64, peri: f64, node: f64,
    a_r: f64, e_r: f64, i_r: f64, l_r: f64, peri_r: f64, node_r: f64,
) -> OrbitModel {
    OrbitModel::Mean(MeanElements {
        a, e, i_deg: i, l_deg: l, peri_deg: peri, node_deg: node,
        a_rate: a_r, e_rate: e_r, i_rate: i_r, l_rate: l_r, peri_rate: peri_r, node_rate: node_r,
        a_in_metres: false,
    })
}

const fn rot(ra: f64, dec: f64, w0: f64, rate: f64) -> Rotation {
    Rotation { pole_ra_deg: ra, pole_dec_deg: dec, w0_deg: w0, w_rate_deg_per_day: rate }
}

const fn circ(a_km: f64, period_days: f64, phase: f64) -> OrbitModel {
    OrbitModel::Circular { a_m: a_km * 1000.0, period_s: period_days * 86_400.0, phase0_deg: phase }
}

const NO_RINGS: Option<(f64, f64)> = None;

static BODIES: [Body; 19] = [
    Body {
        id: BodyId::Sun, name: "Sun", parent: None,
        mu: 1.327_124_400_18e20, radius_m: 695_700e3,
        orbit: OrbitModel::Fixed,
        rotation: rot(286.13, 63.87, 84.176, 14.184_4),
        atmosphere: None, surface_temp_k: (5772.0, 5772.0),
        texture: Some("textures/2k_sun.jpg"), color: [1.0, 0.85, 0.4], rings_m: NO_RINGS,
        data_confidence: Confidence::Standard,
    },
    Body {
        id: BodyId::Mercury, name: "Mercury", parent: Some(BodyId::Sun),
        mu: 2.2032e13, radius_m: 2_439.7e3,
        orbit: planet(0.387_099_27, 0.205_635_93, 7.004_979_02, 252.250_323_50, 77.457_796_28, 48.330_765_93,
                      0.000_000_37, 0.000_019_06, -0.005_947_49, 149_472.674_111_75, 0.160_476_89, -0.125_340_81),
        rotation: rot(281.0103, 61.4155, 329.5988, 6.138_510_8),
        atmosphere: None, surface_temp_k: (100.0, 700.0),
        texture: Some("textures/2k_mercury.jpg"), color: [0.6, 0.58, 0.55], rings_m: NO_RINGS,
        data_confidence: Confidence::Standard,
    },
    Body {
        id: BodyId::Venus, name: "Venus", parent: Some(BodyId::Sun),
        mu: 3.248_59e14, radius_m: 6_051.8e3,
        orbit: planet(0.723_335_66, 0.006_776_72, 3.394_676_05, 181.979_099_50, 131.602_467_18, 76.679_842_55,
                      0.000_003_90, -0.000_041_07, -0.000_788_90, 58_517.815_387_29, 0.002_683_29, -0.277_694_18),
        rotation: rot(272.76, 67.16, 160.20, -1.481_368_8),
        atmosphere: Some(Atmosphere {
            surface_pressure_pa: 9.2e6, surface_density: 65.0, scale_height_m: 15_900.0,
            uv_transmission: 0.0, solar_transmission: 0.03, co2_rich: true,
            confidence_note: "Fact-sheet surface values; transmissions approximate",
        }),
        surface_temp_k: (737.0, 737.0),
        texture: Some("textures/2k_venus_atmosphere.jpg"), color: [0.9, 0.8, 0.55], rings_m: NO_RINGS,
        data_confidence: Confidence::Standard,
    },
    Body {
        id: BodyId::Earth, name: "Earth", parent: Some(BodyId::Sun),
        mu: 3.986_004_418e14, radius_m: 6_371.0e3,
        // Elements are for the Earth–Moon BARYCENTRE; ephemeris.rs offsets Earth from it.
        orbit: planet(1.000_002_61, 0.016_711_23, -0.000_015_31, 100.464_571_66, 102.937_681_93, 0.0,
                      0.000_005_62, -0.000_043_92, -0.012_946_68, 35_999.372_449_81, 0.323_273_64, 0.0),
        rotation: rot(0.0, 90.0, 190.147, 360.985_623_5),
        atmosphere: Some(Atmosphere {
            surface_pressure_pa: 101_325.0, surface_density: 1.217, scale_height_m: 8_500.0,
            uv_transmission: 0.45, solar_transmission: 0.75, co2_rich: false,
            confidence_note: "Fact-sheet surface values; single scale height is crude above ~100 km; transmissions approximate clear-sky",
        }),
        surface_temp_k: (184.0, 330.0),
        texture: Some("textures/2k_earth_daymap.jpg"), color: [0.25, 0.45, 0.85], rings_m: NO_RINGS,
        data_confidence: Confidence::Standard,
    },
    Body {
        id: BodyId::Moon, name: "Moon", parent: Some(BodyId::Earth),
        mu: 4.904_869_5e12, radius_m: 1_737.4e3,
        // Meeus ch.47 mean elements. a, e, i held constant; L, ϖ, Ω move.
        orbit: OrbitModel::Mean(MeanElements {
            a: 384_400e3, e: 0.0549, i_deg: 5.145,
                        // ϖ = L' − M' = 218.3164477° − 134.9633964°
            l_deg: 218.316_447_7, peri_deg: 83.353_051_3, node_deg: 125.044_547_9,
            a_rate: 0.0, e_rate: 0.0, i_rate: 0.0,
            l_rate: 481_267.881_234_21, peri_rate: 4_069.013_728_7, node_rate: -1_934.136_289_1,
            a_in_metres: true,
        }),
        rotation: rot(269.9949, 66.5392, 38.3213, 13.176_358_15),
        atmosphere: None, surface_temp_k: (40.0, 390.0),
        texture: Some("textures/2k_moon.jpg"), color: [0.6, 0.6, 0.6], rings_m: NO_RINGS,
        data_confidence: Confidence::Standard,
    },
    Body {
        id: BodyId::Mars, name: "Mars", parent: Some(BodyId::Sun),
        mu: 4.282_837e13, radius_m: 3_389.5e3,
        orbit: planet(1.523_710_34, 0.093_394_10, 1.849_691_42, -4.553_432_05, -23.943_629_59, 49.559_538_91,
                      0.000_018_47, 0.000_078_82, -0.008_131_31, 19_140.302_684_99, 0.444_410_88, -0.292_573_43),
        rotation: rot(317.681_43, 52.886_50, 176.630, 350.891_982_26),
        atmosphere: Some(Atmosphere {
            surface_pressure_pa: 636.0, surface_density: 0.020, scale_height_m: 11_100.0,
            uv_transmission: 0.7, solar_transmission: 0.6, co2_rich: true,
            confidence_note: "Fact-sheet surface values; transmissions approximate (vary strongly with dust)",
        }),
        surface_temp_k: (130.0, 308.0),
        texture: Some("textures/2k_mars.jpg"), color: [0.8, 0.45, 0.3], rings_m: NO_RINGS,
        data_confidence: Confidence::Standard,
    },
    Body {
        id: BodyId::Phobos, name: "Phobos", parent: Some(BodyId::Mars),
        mu: 7.087e5, radius_m: 11.08e3,
        orbit: circ(9_376.0, 0.318_91, 0.0),
        rotation: rot(317.68, 52.90, 35.06, 1_128.844_585),
        atmosphere: None, surface_temp_k: (150.0, 300.0),
        texture: None, color: [0.45, 0.4, 0.38], rings_m: NO_RINGS,
        data_confidence: Confidence::Approximate,
    },
    Body {
        id: BodyId::Deimos, name: "Deimos", parent: Some(BodyId::Mars),
        mu: 9.62e4, radius_m: 6.2e3,
        orbit: circ(23_463.0, 1.263, 120.0),
        rotation: rot(316.65, 53.52, 79.41, 285.161_897),
        atmosphere: None, surface_temp_k: (150.0, 290.0),
        texture: None, color: [0.55, 0.5, 0.45], rings_m: NO_RINGS,
        data_confidence: Confidence::Approximate,
    },
    Body {
        id: BodyId::Jupiter, name: "Jupiter", parent: Some(BodyId::Sun),
        mu: 1.266_865_34e17, radius_m: 69_911e3,
        orbit: planet(5.202_887_00, 0.048_386_24, 1.304_396_95, 34.396_440_51, 14.728_479_83, 100.473_909_09,
                      -0.000_116_07, -0.000_132_53, -0.001_837_14, 3_034.746_127_75, 0.212_526_68, 0.204_691_06),
        rotation: rot(268.056_595, 64.495_303, 284.95, 870.536),
        atmosphere: Some(Atmosphere {
            surface_pressure_pa: 1e5, surface_density: 0.16, scale_height_m: 27_000.0,
            uv_transmission: 0.0, solar_transmission: 0.0, co2_rich: false,
            confidence_note: "1-bar reference level, fact sheet",
        }),
        surface_temp_k: (165.0, 165.0),
        texture: Some("textures/2k_jupiter.jpg"), color: [0.85, 0.75, 0.6], rings_m: NO_RINGS,
        data_confidence: Confidence::Standard,
    },
    Body {
        id: BodyId::Io, name: "Io", parent: Some(BodyId::Jupiter),
        mu: 5.959_916e12, radius_m: 1_821.6e3,
        orbit: circ(421_700.0, 1.769_137_786, 0.0),
        rotation: rot(268.05, 64.50, 200.39, 203.488_955_3),
        atmosphere: None, surface_temp_k: (90.0, 130.0),
        texture: None, color: [0.95, 0.85, 0.35], rings_m: NO_RINGS,
        data_confidence: Confidence::Approximate,
    },
    Body {
        id: BodyId::Europa, name: "Europa", parent: Some(BodyId::Jupiter),
        mu: 3.202_739e12, radius_m: 1_560.8e3,
        orbit: circ(671_034.0, 3.551_181, 90.0),
        rotation: rot(268.08, 64.51, 36.022, 101.374_723_5),
        atmosphere: None, surface_temp_k: (50.0, 125.0),
        texture: None, color: [0.85, 0.8, 0.7], rings_m: NO_RINGS,
        data_confidence: Confidence::Approximate,
    },
    Body {
        id: BodyId::Ganymede, name: "Ganymede", parent: Some(BodyId::Jupiter),
        mu: 9.887_834e12, radius_m: 2_634.1e3,
        orbit: circ(1_070_412.0, 7.154_553, 200.0),
        rotation: rot(268.20, 64.57, 44.064, 50.317_608_1),
        atmosphere: None, surface_temp_k: (70.0, 152.0),
        texture: None, color: [0.6, 0.55, 0.5], rings_m: NO_RINGS,
        data_confidence: Confidence::Approximate,
    },
    Body {
        id: BodyId::Callisto, name: "Callisto", parent: Some(BodyId::Jupiter),
        mu: 7.179_289e12, radius_m: 2_410.3e3,
        orbit: circ(1_882_709.0, 16.689_018, 300.0),
        rotation: rot(268.72, 64.83, 259.51, 21.571_071_5),
        atmosphere: None, surface_temp_k: (80.0, 165.0),
        texture: None, color: [0.4, 0.37, 0.33], rings_m: NO_RINGS,
        data_confidence: Confidence::Approximate,
    },
    Body {
        id: BodyId::Saturn, name: "Saturn", parent: Some(BodyId::Sun),
        mu: 3.793_118_7e16, radius_m: 58_232e3,
        orbit: planet(9.536_675_94, 0.053_861_79, 2.485_991_87, 49.954_244_23, 92.598_878_31, 113.662_424_48,
                      -0.001_250_60, -0.000_509_91, 0.001_936_09, 1_222.493_622_01, -0.418_972_16, -0.288_677_94),
        rotation: rot(40.589, 83.537, 38.90, 810.793_902_4),
        atmosphere: Some(Atmosphere {
            surface_pressure_pa: 1e5, surface_density: 0.19, scale_height_m: 59_500.0,
            uv_transmission: 0.0, solar_transmission: 0.0, co2_rich: false,
            confidence_note: "1-bar reference level, fact sheet",
        }),
        surface_temp_k: (134.0, 134.0),
        texture: Some("textures/2k_saturn.jpg"), color: [0.9, 0.82, 0.6],
        // Inner edge of the C ring to the F ring (fact sheet ring table).
        rings_m: Some((74_658e3, 140_220e3)),
        data_confidence: Confidence::Standard,
    },
    Body {
        id: BodyId::Titan, name: "Titan", parent: Some(BodyId::Saturn),
        mu: 8.978_138e12, radius_m: 2_574.7e3,
        orbit: circ(1_221_870.0, 15.945, 45.0),
        rotation: rot(39.4827, 83.4279, 186.5855, 22.576_976_8),
        atmosphere: Some(Atmosphere {
            surface_pressure_pa: 146_700.0, surface_density: 5.3, scale_height_m: 21_000.0,
            uv_transmission: 0.0, solar_transmission: 0.1, co2_rich: false,
            confidence_note: "Approximate (Huygens-era values); transmissions rough",
        }),
        surface_temp_k: (94.0, 94.0),
        texture: None, color: [0.85, 0.65, 0.3], rings_m: NO_RINGS,
        data_confidence: Confidence::Approximate,
    },
    Body {
        id: BodyId::Uranus, name: "Uranus", parent: Some(BodyId::Sun),
        mu: 5.793_939e15, radius_m: 25_362e3,
        orbit: planet(19.189_164_64, 0.047_257_44, 0.772_637_83, 313.238_104_51, 170.954_276_30, 74.016_925_03,
                      -0.001_961_76, -0.000_043_97, -0.002_429_39, 428.482_027_85, 0.408_052_81, 0.042_405_89),
        rotation: rot(257.311, -15.175, 203.81, -501.160_092_8),
        atmosphere: Some(Atmosphere {
            surface_pressure_pa: 1e5, surface_density: 0.42, scale_height_m: 27_700.0,
            uv_transmission: 0.0, solar_transmission: 0.0, co2_rich: false,
            confidence_note: "1-bar reference level, fact sheet",
        }),
        surface_temp_k: (76.0, 76.0),
        texture: Some("textures/2k_uranus.jpg"), color: [0.6, 0.85, 0.9], rings_m: NO_RINGS,
        data_confidence: Confidence::Standard,
    },
    Body {
        id: BodyId::Neptune, name: "Neptune", parent: Some(BodyId::Sun),
        mu: 6.836_529e15, radius_m: 24_622e3,
        orbit: planet(30.069_922_76, 0.008_590_48, 1.770_043_47, -55.120_029_69, 44.964_762_27, 131.784_225_74,
                      0.000_262_91, 0.000_051_05, 0.000_353_72, 218.459_453_25, -0.322_414_64, -0.005_086_64),
        rotation: rot(299.36, 43.46, 249.978, 541.139_775_7),
        atmosphere: Some(Atmosphere {
            surface_pressure_pa: 1e5, surface_density: 0.45, scale_height_m: 19_700.0,
            uv_transmission: 0.0, solar_transmission: 0.0, co2_rich: false,
            confidence_note: "1-bar reference level, fact sheet",
        }),
        surface_temp_k: (72.0, 72.0),
        texture: Some("textures/2k_neptune.jpg"), color: [0.3, 0.45, 0.9], rings_m: NO_RINGS,
        data_confidence: Confidence::Standard,
    },
    Body {
        id: BodyId::Triton, name: "Triton", parent: Some(BodyId::Neptune),
        mu: 1.427_6e12, radius_m: 1_353.4e3,
        orbit: circ(354_759.0, -5.876_854, 0.0),
        rotation: rot(299.36, 41.17, 296.53, -61.257_263_7),
        atmosphere: None, surface_temp_k: (38.0, 38.0),
        texture: None, color: [0.8, 0.75, 0.72], rings_m: NO_RINGS,
        data_confidence: Confidence::Approximate,
    },
    Body {
        id: BodyId::Pluto, name: "Pluto", parent: Some(BodyId::Sun),
        mu: 8.71e11, radius_m: 1_188.3e3,
        orbit: planet(39.482_116_75, 0.248_827_30, 17.140_012_06, 238.929_038_33, 224.068_916_29, 110.303_936_84,
                      -0.000_315_96, 0.000_051_70, 0.000_048_18, 145.207_805_15, -0.040_629_42, -0.011_834_82),
        rotation: rot(132.993, -6.163, 302.695, 56.362_522_5),
        atmosphere: None, surface_temp_k: (33.0, 55.0),
        texture: None, color: [0.8, 0.7, 0.6], rings_m: NO_RINGS,
        data_confidence: Confidence::Standard,
    },
];

pub fn body(id: BodyId) -> &'static Body {
    BODIES.iter().find(|b| b.id == id).expect("every BodyId has a catalog entry")
}

/// Bodies whose `parent` is `id`.
pub fn children(id: BodyId) -> impl Iterator<Item = &'static Body> {
    BODIES.iter().filter(move |b| b.parent == Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_has_an_entry() {
        for id in BodyId::ALL {
            assert_eq!(body(id).id, id);
        }
    }

    #[test]
    fn surface_gravity_matches_fact_sheet() {
        // Fact sheet: Earth 9.80 (mean radius), Moon 1.62, Mars 3.71 m/s².
        assert!((body(BodyId::Earth).surface_gravity() - 9.82).abs() < 0.03);
        assert!((body(BodyId::Moon).surface_gravity() - 1.62).abs() < 0.01);
        assert!((body(BodyId::Mars).surface_gravity() - 3.73).abs() < 0.03);
    }

    #[test]
    fn rotation_periods() {
        let earth = body(BodyId::Earth).rotation_period_s() / 3600.0;
        assert!((earth - 23.9345).abs() < 1e-3, "Earth sidereal day {earth} h");
        assert!(body(BodyId::Venus).rotation_period_s() < 0.0, "Venus spins backwards");
    }
}
