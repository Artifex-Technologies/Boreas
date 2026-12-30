//! Sun and moon: is it dark, and does the moon outshine the lights? Worked out here, to about a tenth of a degree for the sun and one
//! degree for the moon (the short formulas of the Astronomical Almanac).

/// The sun at least this far below the horizon: only then is the sky dark enough for the lights that are not very bright.
const DARK: f64 = -12.0;
const DAY_S: i64 = 86_400;
const STEP_S: i64 = 300;

/// Days since noon of 1 January 2000.
fn days(t: i64) -> f64 {
    t as f64 / 86_400.0 - 10_957.5
}

/// The height above the horizon of something at this place in the sky (ecliptic longitude and latitude, in degrees).
fn height(lat: f64, lon: f64, t: i64, along: f64, off: f64) -> f64 {
    let n = days(t);
    let tilt = (23.439 - 0.000_000_4 * n).to_radians();
    let (along, off) = (along.to_radians(), off.to_radians());
    let declination = (off.sin() * tilt.cos() + off.cos() * tilt.sin() * along.sin()).asin();
    let ascension = (along.sin() * tilt.cos() - off.tan() * tilt.sin()).atan2(along.cos());
    let turned = (280.460_618_37 + 360.985_647_366_29 * n + lon).to_radians() - ascension;
    let lat = lat.to_radians();
    (lat.sin() * declination.sin() + lat.cos() * declination.cos() * turned.cos()).asin().to_degrees()
}

fn sun_along(n: f64) -> f64 {
    let g = (357.528 + 0.985_600_3 * n).to_radians();
    280.460 + 0.985_647_4 * n + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()
}

/// The sun's height above the horizon in degrees.
pub fn sun(lat: f64, lon: f64, t: i64) -> f64 {
    height(lat, lon, t, sun_along(days(t)), 0.0)
}

pub fn dark(lat: f64, lon: f64, t: i64) -> bool {
    sun(lat, lon, t) <= DARK
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moon {
    /// Above the horizon, in degrees.
    pub height: f64,
    /// How much of it is lit, 0 to 1.
    pub lit: f64,
}

impl Moon {
    /// Bright enough to drown the fainter lights.
    pub fn bright(&self) -> bool {
        self.height > 0.0 && self.lit > 0.5
    }
}

pub fn moon(lat: f64, lon: f64, t: i64) -> Moon {
    let n = days(t);
    let of = |start: f64, daily: f64| (start + daily * n).to_radians().sin();
    let along = 218.316 + 13.176_396 * n + 6.289 * of(134.963, 13.064_993) - 1.274 * of(-100.7, -11.316_49) + 0.658 * of(235.7, 24.381_498);
    let off = 5.128 * of(93.272, 13.229_350);
    let apart = (along - sun_along(n)).to_radians().cos() * off.to_radians().cos();
    // (seen from the ground and not from the Earth's centre it stands up to a degree lower)
    let h = height(lat, lon, t, along, off);
    Moon { height: h - 0.95 * h.to_radians().cos(), lit: (1.0 - apart) / 2.0 }
}

/// The night that is now or comes next, as far as it is dark: from (now, when it is dark already) and until. None: it does not get dark
/// in the next 24 hours. It ends 24 hours from now at the latest, also where the sun stays away for weeks.
pub fn night(lat: f64, lon: f64, now: i64) -> Option<(i64, i64)> {
    let steps = || (0..=DAY_S / STEP_S).map(|i| now + i * STEP_S);
    let from = steps().find(|t| dark(lat, lon, *t))?;
    let until = steps().find(|t| *t > from && !dark(lat, lon, *t)).unwrap_or(now + DAY_S);
    Some((from, until))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::parse;

    fn t(text: &str) -> i64 {
        parse(text).unwrap()
    }

    #[test]
    fn the_sun_over_greenwich() {
        // the longest and the shortest day, at noon
        assert!((sun(51.48, 0.0, t("2026-06-21T12:02")) - 61.96).abs() < 0.1);
        assert!((sun(51.48, 0.0, t("2026-12-21T11:58")) - 15.08).abs() < 0.1);
        assert!((sun(0.0, 0.0, t("2026-03-20T12:07")) - 90.0).abs() < 0.6);
    }

    #[test]
    fn the_moon_at_the_eclipses_of_2026() {
        // the sun's eclipse of 12 August (the moon is before it), the moon's of 28 August
        assert!(moon(65.2, -25.2, t("2026-08-12T17:46")).lit < 0.002);
        let (m, s) = (moon(65.2, -25.2, t("2026-08-12T17:46")), sun(65.2, -25.2, t("2026-08-12T17:46")));
        assert!((m.height - s).abs() < 1.5, "{m:?} at the sun's {s}");
        assert!(moon(0.0, -63.0, t("2026-08-28T04:13")).lit > 0.998);
        assert!(moon(0.0, -63.0, t("2026-08-28T04:13")).bright());
        assert!((0.4..0.6).contains(&moon(0.0, 0.0, t("2026-08-20T02:46")).lit), "first quarter");
    }

    #[test]
    fn nights() {
        // Winnipeg in winter: the sun sets at 22:35 (Open-Meteo), and it is dark an hour and twenty minutes later
        let (from, until) = night(49.90, -97.14, t("2026-12-30T19:00")).unwrap();
        assert!((t("2026-12-30T23:50")..=t("2026-12-31T00:00")).contains(&from));
        assert!((t("2026-12-31T13:00")..=t("2026-12-31T13:10")).contains(&until));
        // in the middle of it: from now on
        let now = t("2026-12-31T06:00");
        assert_eq!(night(49.90, -97.14, now).unwrap(), (now, until));
        // Tromsø has no night in June, and far north of Svalbard there is no day in December
        assert_eq!(night(69.65, 18.96, t("2026-06-21T12:00")), None);
        let now = t("2026-12-21T00:00");
        assert_eq!(night(82.0, 15.6, now), Some((now, now + DAY_S)));
        // Hobart has its long night in June
        let (from, until) = night(-42.88, 147.33, t("2026-06-21T02:00")).unwrap();
        assert!(until - from > 11 * 3600);
    }
}
