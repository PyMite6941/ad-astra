//! Simulation time.
//!
//! The whole simulation uses ONE clock: `t` = seconds since the J2000 epoch
//! (2000-01-01 12:00:00 TT, Julian Date 2451545.0).
//!
//! Simplification (stated, not hidden): we treat that clock as if it were also
//! UTC when showing a calendar date. The real TT−UTC offset is ~69 s in 2026,
//! which moves a planet by well under a pixel, so it is ignored.

use super::units::SECONDS_PER_DAY;

pub const J2000_JD: f64 = 2_451_545.0;
pub const DAYS_PER_JULIAN_CENTURY: f64 = 36_525.0;

/// Gregorian calendar date → Julian Date (Meeus, *Astronomical Algorithms*, ch. 7).
pub fn julian_date(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: f64) -> f64 {
    let (mut y, mut m) = (year as f64, month as f64);
    if m <= 2.0 {
        y -= 1.0;
        m += 12.0;
    }
    let a = (y / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    let day_frac = day as f64 + (hour as f64 + minute as f64 / 60.0 + second / 3600.0) / 24.0;
    (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + day_frac + b - 1524.5
}

/// Calendar date → seconds since J2000.
pub fn seconds_since_j2000(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: f64) -> f64 {
    (julian_date(year, month, day, hour, minute, second) - J2000_JD) * SECONDS_PER_DAY
}

/// Seconds since J2000 → Julian centuries since J2000 (the `T` used by the JPL
/// planetary element tables).
pub fn centuries_since_j2000(t: f64) -> f64 {
    t / SECONDS_PER_DAY / DAYS_PER_JULIAN_CENTURY
}

/// Seconds since J2000 → days since J2000 (the `d` used by IAU rotation models).
pub fn days_since_j2000(t: f64) -> f64 {
    t / SECONDS_PER_DAY
}

/// Seconds since J2000 → (year, month, day, hour, minute, second). Meeus ch. 7.
pub fn calendar(t: f64) -> (i32, u32, u32, u32, u32, f64) {
    let jd = t / SECONDS_PER_DAY + J2000_JD + 0.5;
    let z = jd.floor();
    let f = jd - z;
    let a = if z < 2_299_161.0 {
        z
    } else {
        let alpha = ((z - 1_867_216.25) / 36_524.25).floor();
        z + 1.0 + alpha - (alpha / 4.0).floor()
    };
    let b = a + 1524.0;
    let c = ((b - 122.1) / 365.25).floor();
    let d = (365.25 * c).floor();
    let e = ((b - d) / 30.6001).floor();
    let day = b - d - (30.6001 * e).floor();
    let month = if e < 14.0 { e - 1.0 } else { e - 13.0 };
    let year = if month > 2.0 { c - 4716.0 } else { c - 4715.0 };
    let secs = f * SECONDS_PER_DAY;
    let hour = (secs / 3600.0).floor();
    let minute = ((secs - hour * 3600.0) / 60.0).floor();
    let second = secs - hour * 3600.0 - minute * 60.0;
    (year as i32, month as u32, day as u32, hour as u32, minute as u32, second)
}

pub fn fmt_date(t: f64) -> String {
    let (y, mo, d, h, mi, s) = calendar(t);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{:02.0}", s.floor())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn j2000_is_jd_2451545() {
        assert_eq!(julian_date(2000, 1, 1, 12, 0, 0.0), 2_451_545.0);
        assert_eq!(seconds_since_j2000(2000, 1, 1, 12, 0, 0.0), 0.0);
    }

    #[test]
    fn meeus_example_7a() {
        // Meeus example 7.a: 1957 October 4.81 → JD 2436116.31
        let jd = julian_date(1957, 10, 4, 19, 26, 24.0);
        assert!((jd - 2_436_116.31).abs() < 1e-6);
    }

    #[test]
    fn calendar_round_trip() {
        let t = seconds_since_j2000(2026, 12, 6, 7, 30, 15.0);
        let (y, mo, d, h, mi, s) = calendar(t);
        assert_eq!((y, mo, d, h, mi), (2026, 12, 6, 7, 30));
        assert!((s - 15.0).abs() < 1e-3);
    }
}
