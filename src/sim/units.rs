//! Physical constants and unit conversions.
//!
//! RULE: everything inside `sim` is SI (m, kg, s, N, Pa, J, W, K, rad).
//! Convert only when reading user input or drawing UI text.

/// Standard gravity, used to convert specific impulse (s) to exhaust velocity (m/s).
/// Exact by definition (CGPM 1901).
pub const G0: f64 = 9.806_65;

/// Astronomical unit in metres. Exact by definition (IAU 2012 Resolution B2).
pub const AU: f64 = 149_597_870_700.0;

/// Total solar irradiance at 1 AU, W/m². Kopp & Lean 2011 (GRL 38, L01706): 1360.8 ± 0.5.
pub const SOLAR_CONSTANT: f64 = 1361.0;

/// Fraction of total solar irradiance below 400 nm (UV-A + UV-B + UV-C) outside any
/// atmosphere. APPROXIMATE: integrating the ASTM E-490 AM0 reference spectrum gives
/// roughly 8 %. Change it here if you integrate the spectrum yourself.
pub const UV_FRACTION_AM0: f64 = 0.08;

/// Universal gas constant, J/(mol·K). Exact (SI 2019).
pub const R_GAS: f64 = 8.314_462_618;

pub const SECONDS_PER_HOUR: f64 = 3600.0;
pub const SECONDS_PER_DAY: f64 = 86_400.0;
/// Julian year (exactly 365.25 days), the year used by astronomers.
pub const SECONDS_PER_YEAR: f64 = 365.25 * SECONDS_PER_DAY;

/// Molar masses, kg/mol (IUPAC standard atomic weights).
pub mod molar {
    pub const H2: f64 = 2.016e-3;
    pub const O2: f64 = 31.998e-3;
    pub const H2O: f64 = 18.015e-3;
    pub const CO2: f64 = 44.009e-3;
    pub const CO: f64 = 28.010e-3;
    pub const CH4: f64 = 16.043e-3;
    pub const N2: f64 = 28.014e-3;
    pub const FETIO3: f64 = 151.71e-3; // ilmenite
    pub const O: f64 = 15.999e-3;
}

// ---- display conversions (UI boundary only) -------------------------------

pub fn m_to_km(m: f64) -> f64 {
    m / 1000.0
}
pub fn km_to_m(km: f64) -> f64 {
    km * 1000.0
}
pub fn deg(rad: f64) -> f64 {
    rad.to_degrees()
}
pub fn rad(deg: f64) -> f64 {
    deg.to_radians()
}
pub fn j_to_kwh(j: f64) -> f64 {
    j / 3.6e6
}
pub fn kwh_to_j(kwh: f64) -> f64 {
    kwh * 3.6e6
}

/// Pretty-print a duration in seconds as e.g. "3d 04h 12m".
pub fn fmt_duration(s: f64) -> String {
    if !s.is_finite() {
        return "∞".into();
    }
    let neg = s < 0.0;
    let s = s.abs();
    let d = (s / SECONDS_PER_DAY).floor();
    let h = ((s - d * SECONDS_PER_DAY) / 3600.0).floor();
    let m = ((s - d * SECONDS_PER_DAY - h * 3600.0) / 60.0).floor();
    let sec = s - d * SECONDS_PER_DAY - h * 3600.0 - m * 60.0;
    let body = if d >= 1.0 {
        format!("{d}d {h:02}h {m:02}m")
    } else if h >= 1.0 {
        format!("{h}h {m:02}m {sec:02.0}s")
    } else if m >= 1.0 {
        format!("{m}m {sec:04.1}s")
    } else {
        format!("{sec:.2}s")
    };
    if neg { format!("-{body}") } else { body }
}

/// Pretty-print a large SI quantity with k/M/G prefixes.
pub fn fmt_si(value: f64, unit: &str) -> String {
    let a = value.abs();
    let (v, p) = if a >= 1e12 {
        (value / 1e12, "T")
    } else if a >= 1e9 {
        (value / 1e9, "G")
    } else if a >= 1e6 {
        (value / 1e6, "M")
    } else if a >= 1e3 {
        (value / 1e3, "k")
    } else {
        (value, "")
    };
    format!("{v:.3} {p}{unit}")
}

/// How much to trust a number shown to the user. Shown next to catalog values in the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Confidence {
    /// Defined constant or well-measured value (IAU, CODATA, JPL).
    Standard,
    /// Typical handbook value for a material/process; real parts vary by supplier/temper.
    Handbook,
    /// Approximate literature value — verify before relying on it.
    Approximate,
    /// A modelling assumption chosen so the simulation can run. EDIT IT for real work.
    Assumption,
}

impl Confidence {
    pub fn label(self) -> &'static str {
        match self {
            Confidence::Standard => "standard",
            Confidence::Handbook => "handbook",
            Confidence::Approximate => "approx — verify",
            Confidence::Assumption => "ASSUMPTION — edit",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_formatting() {
        assert_eq!(fmt_duration(59.0), "59.00s");
        assert_eq!(fmt_duration(3661.0), "1h 01m 01s");
        assert_eq!(fmt_duration(90_000.0), "1d 01h 00m");
    }

    #[test]
    fn energy_round_trip() {
        assert!((j_to_kwh(kwh_to_j(2.5)) - 2.5).abs() < 1e-12);
    }
}
