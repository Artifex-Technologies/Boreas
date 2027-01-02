//! Clouds in the coming hours, from Open-Meteo (free for non-commercial use, CC BY 4.0). It is asked for two points: the place, and
//! 100 km farther toward the lights. When they stand low the view to them goes through the clouds there: at five degrees above the
//! horizon it meets high clouds some 110 km away, and what lies behind that is below them.

use crate::along;
use serde_json::Value;

/// How far the second point is, in degrees along the globe (100 km).
const FAR: f64 = 0.9;
/// So much of the sky covered: up to this it counts as clear, and up to that there are gaps.
pub const CLEAR: f64 = 30.0;
pub const GAPS: f64 = 70.0;

/// The address for a place, to a hundredth of a degree (a kilometre), as the weather is asked for.
pub fn url(lat: f64, lon: f64, toward: f64) -> String {
    let (lat2, lon2) = along(lat, lon, toward, FAR);
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.2},{lat2:.2}&longitude={lon:.2},{lon2:.2}\
         &hourly=cloud_cover_low,cloud_cover_mid,cloud_cover_high&forecast_days=3&timeformat=unixtime&timezone=GMT"
    )
}

/// One hour: how much of the sky is covered, in percent, here and toward the lights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cover {
    pub start: i64,
    pub here: f64,
    pub toward: f64,
}

impl Cover {
    /// What stands in the way of lights that are overhead, or that are not.
    pub fn before(&self, overhead: bool) -> f64 {
        if overhead {
            self.here
        } else {
            self.here.max(self.toward)
        }
    }
}

/// How much is covered for the eye: high clouds are thin, the lights shine through half of them.
pub(crate) fn covered(low: f64, middle: f64, high: f64) -> f64 {
    let open = |c: f64| 1.0 - c.clamp(0.0, 100.0) / 100.0;
    100.0 * (1.0 - open(low) * open(middle) * open(high / 2.0))
}

pub fn parse(text: &str) -> Result<Vec<Cover>, String> {
    let bad = || "Open-Meteo didn't send a valid answer about the clouds".to_string();
    let v: Value = serde_json::from_str(text).map_err(|_| bad())?;
    let of = |point: usize| -> Vec<(i64, f64)> {
        let h = &v[point]["hourly"];
        let one = |i: usize, t: &Value| {
            let n = |name: &str| h[name][i].as_f64();
            Some((t.as_i64()?, covered(n("cloud_cover_low")?, n("cloud_cover_mid")?, n("cloud_cover_high")?)))
        };
        h["time"].as_array().into_iter().flatten().enumerate().filter_map(|(i, t)| one(i, t)).collect()
    };
    let (here, toward) = (of(0), of(1));
    let all: Vec<Cover> = here
        .iter()
        .filter_map(|(start, c)| toward.iter().find(|t| t.0 == *start).map(|t| Cover { start: *start, here: *c, toward: t.1 }))
        .collect();
    if all.is_empty() {
        return Err(bad());
    }
    Ok(all)
}

pub fn at(all: &[Cover], t: i64) -> Option<Cover> {
    all.iter().find(|c| (c.start..c.start + 3600).contains(&t)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Open-Meteo's answer for Winnipeg and a point 100 km north of it, of 2026-12-30.
    const CLOUDS: &str = include_str!("../testdata/clouds.json");

    #[test]
    fn what_covers() {
        assert_eq!(covered(0.0, 0.0, 0.0), 0.0);
        assert_eq!(covered(0.0, 0.0, 100.0), 50.0);
        assert_eq!(covered(100.0, 0.0, 0.0), 100.0);
        assert!((covered(50.0, 50.0, 0.0) - 75.0).abs() < 1e-9);
        let c = Cover { start: 0, here: 10.0, toward: 90.0 };
        assert_eq!((c.before(true), c.before(false)), (10.0, 90.0));
    }

    #[test]
    fn a_real_answer() {
        let all = parse(CLOUDS).unwrap();
        assert_eq!(all.len(), 72);
        assert!(all.windows(2).all(|w| w[1].start - w[0].start == 3600));
        assert!(all.iter().all(|c| (0.0..=100.0).contains(&c.here) && (0.0..=100.0).contains(&c.toward)));
        assert!(all.iter().any(|c| c.here != c.toward));
        assert_eq!(at(&all, all[5].start + 3599), Some(all[5]));
        assert_eq!(at(&all, all[71].start + 3600), None);
        for bad in ["", "{}", "[]", "{\"error\":true,\"reason\":\"no\"}"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_address_names_no_more_than_a_kilometre() {
        let u = url(49.895_44, -97.138_31, 0.0);
        assert!(u.contains("latitude=49.90,50.80&longitude=-97.14,-97.14&"), "{u}");
    }
}
