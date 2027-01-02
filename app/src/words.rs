//! Times, days and numbers as the person reads them, by the clock of the place.

use yggdrasil_weather::report::to_units;

const DAY_S: i64 = 86_400;

/// How a place counts: seconds ahead of UTC, 24 hours or AM and PM, and °C with km/h or °F with mph.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub offset: i64,
    pub h24: bool,
    pub us: bool,
}

impl Style {
    /// The minute of the day there.
    fn minute(&self, t: i64) -> i64 {
        (t + self.offset).rem_euclid(DAY_S) / 60
    }

    /// The hour of the day there, 0 to 23.
    pub fn hour(&self, t: i64) -> i64 {
        self.minute(t) / 60
    }

    /// "21:00", "9:00 PM"
    pub fn clock(&self, t: i64) -> String {
        let (h, m) = (self.minute(t) / 60, self.minute(t) % 60);
        if self.h24 {
            format!("{h:02}:{m:02}")
        } else {
            format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" })
        }
    }

    /// A full hour, as short as it can be: "21", "9 PM".
    pub fn short(&self, t: i64) -> String {
        let h = self.hour(t);
        if self.h24 {
            format!("{h:02}")
        } else {
            format!("{} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" })
        }
    }

    fn date(&self, t: i64) -> i64 {
        (t + self.offset).div_euclid(DAY_S)
    }

    fn weekday(&self, t: i64) -> &'static str {
        const NAMES: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
        NAMES[self.date(t).rem_euclid(7) as usize]
    }

    /// "Today", "Tomorrow", "Thursday", and "Next Thursday" when there was one before.
    pub fn day(&self, t: i64, now: i64) -> String {
        match self.date(t) - self.date(now) {
            // (three hours of Kp that began before midnight and go on)
            ..=0 => "Today".into(),
            1 => "Tomorrow".into(),
            2..=6 => self.weekday(t).into(),
            _ => format!("Next {}", self.weekday(t)),
        }
    }

    /// "Thu"
    pub fn day_short(&self, t: i64) -> &'static str {
        &self.weekday(t)[..3]
    }

    pub fn degrees(&self, celsius: f64) -> String {
        let n = to_units(celsius, if self.us { "us" } else { "metric" }).round();
        // (-0.4 is not "−0")
        format!("{}{:.0}°", if n < 0.0 { "−" } else { "" }, n.abs())
    }

    pub fn speed(&self, km_h: f64) -> String {
        if self.us {
            format!("{:.0} mph", km_h / 1.609_344)
        } else {
            format!("{km_h:.0} km/h")
        }
    }

    pub fn distance(&self, km: f64) -> String {
        if self.us {
            format!("{:.0} mi", km / 1.609_344)
        } else {
            format!("{km:.0} km")
        }
    }

    pub fn amount(&self, mm: f64) -> String {
        if self.us {
            format!("{:.2} in", mm / 25.4)
        } else {
            format!("{mm:.1} mm")
        }
    }
}

/// A reason as a sentence of its own: its first letter large, and a period at the end.
pub fn sentence(why: &str) -> String {
    let why = why.trim();
    let first = why.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    let rest: String = why.chars().skip(1).collect();
    format!("{first}{rest}{}", if why.ends_with(['.', '!', '?']) { "" } else { "." })
}

/// "north", "southwest": the side a wind comes from.
pub fn side(degrees: f64) -> &'static str {
    const SIDES: [&str; 8] = ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"];
    SIDES[(degrees.rem_euclid(360.0) / 45.0).round() as usize % 8]
}

/// How far this computer's own clock is ahead of UTC, in seconds.
pub fn own_offset(t: i64) -> i64 {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both point to values of our own; a time that has no date leaves `tm` at zero
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm.tm_gmtoff
}

#[cfg(test)]
mod tests {
    use super::*;

    const THERE: Style = Style { offset: -5 * 3600, h24: true, us: false };
    /// 2026-12-30, 19:05 UTC: a Wednesday.
    const NOW: i64 = 1_798_657_500;

    #[test]
    fn times() {
        let us = Style { h24: false, us: true, ..THERE };
        assert_eq!((THERE.clock(NOW), us.clock(NOW)), ("14:05".into(), "2:05 PM".into()));
        let midnight = NOW - NOW.rem_euclid(DAY_S) + 5 * 3600;
        assert_eq!((THERE.short(midnight), us.short(midnight), us.clock(midnight)), ("00".into(), "12 AM".into(), "12:00 AM".into()));
        assert_eq!(us.short(midnight + 12 * 3600), "12 PM");
    }

    #[test]
    fn days_by_the_clock_there() {
        assert_eq!(
            [0, 1, 2, 6, 7, 9].map(|d| THERE.day(NOW + d * DAY_S, NOW)),
            ["Today", "Tomorrow", "Friday", "Tuesday", "Next Wednesday", "Next Friday"]
        );
        assert_eq!(THERE.day_short(NOW), "Wed");
        // 23:00 there is the next day in UTC
        assert_eq!(THERE.day(NOW + 9 * 3600, NOW), "Today");
        assert_eq!(THERE.day(NOW - 24 * 3600, NOW), "Today");
    }

    #[test]
    fn reasons_as_sentences() {
        assert_eq!(sentence("reply has no hourly times"), "Reply has no hourly times.");
        assert_eq!(sentence("Open-Meteo: Too many requests. "), "Open-Meteo: Too many requests.");
    }

    #[test]
    fn numbers() {
        let us = Style { us: true, ..THERE };
        assert_eq!((THERE.degrees(-3.2), THERE.degrees(-0.4), us.degrees(-3.2)), ("−3°".into(), "0°".into(), "26°".into()));
        assert_eq!((THERE.speed(16.6), us.speed(16.6)), ("17 km/h".into(), "10 mph".into()));
        assert_eq!((side(163.0), side(350.0), side(-90.0)), ("south", "north", "west"));
    }
}
