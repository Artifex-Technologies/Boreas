//! Dates, as far as they are needed here.

/// "2026-12-30T21:00" in UTC, with or without seconds and a Z.
pub fn parse(text: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| text.get(r)?.parse::<i64>().ok();
    let (y, m, d, hour, minute) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return None;
    }
    // Howard Hinnant's days_from_civil
    let y = if m <= 2 { y - 1 } else { y };
    let (era, of_era) = (y.div_euclid(400), y.rem_euclid(400));
    let of_year = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60)
}

/// The year with its fraction, as the magnetic field wants it.
pub fn year(t: i64) -> f64 {
    1970.0 + t as f64 / 31_556_952.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(parse("1970-01-01T00:00"), Some(0));
        assert_eq!(parse("2026-12-30T17:26:00Z"), Some(1_798_651_560));
        assert_eq!(parse("2000-02-29T00:00:00"), Some(951_782_400));
        for bad in ["", "2026-13-01T00:00", "2026-01-01T24:00", "yesterday, late", "2026-01-01"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert!((year(parse("2026-07-02T12:00").unwrap()) - 2026.5).abs() < 0.01);
    }
}
