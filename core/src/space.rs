//! What NOAA's Space Weather Prediction Center publishes (US government, public domain). The files are the same for everybody: it does
//! not learn the place.

use crate::time::parse;
use serde_json::Value;

/// Kp in steps of three hours: a week back and three days ahead (7 KB).
pub const KP_URL: &str = "https://services.swpc.noaa.gov/products/noaa-planetary-k-index-forecast.json";
/// Where the lights are in the next 30 to 90 minutes, by the OVATION model (0.9 MB).
pub const OVATION_URL: &str = "https://services.swpc.noaa.gov/json/ovation_aurora_latest.json";
pub const SPEED_URL: &str = "https://services.swpc.noaa.gov/products/summary/solar-wind-speed.json";
pub const FIELD_URL: &str = "https://services.swpc.noaa.gov/products/summary/solar-wind-mag-field.json";

const KP_STEP_S: i64 = 3 * 3600;
/// Older than this, OVATION's map and the solar wind say nothing about now.
const FRESH_S: i64 = 90 * 60;

fn json(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|_| "NOAA didn't send a valid answer".to_string())
}

/// Three hours and their Kp, from 0 to 9.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kp {
    pub start: i64,
    pub kp: f64,
    /// Else a forecast, or an estimate of today's hours, also of those to come.
    pub measured: bool,
}

/// In the order of time. Steps that cannot be read are left out; none at all is a fault.
pub fn kp(text: &str) -> Result<Vec<Kp>, String> {
    let v = json(text)?;
    let step = |s: &Value| {
        let kp = s["kp"].as_f64().filter(|k| (0.0..=9.0).contains(k))?;
        Some(Kp { start: parse(s["time_tag"].as_str()?)?, kp, measured: s["observed"].as_str() == Some("observed") })
    };
    let mut all: Vec<Kp> = v.as_array().into_iter().flatten().filter_map(step).collect();
    all.sort_by_key(|k| k.start);
    if all.is_empty() {
        return Err("NOAA didn't send a Kp forecast".into());
    }
    Ok(all)
}

/// Kp at this time; None when the file does not reach there.
pub fn kp_at(steps: &[Kp], t: i64) -> Option<f64> {
    steps.iter().find(|k| (k.start..k.start + KP_STEP_S).contains(&t)).map(|k| k.kp)
}

/// OVATION's map: for each whole degree how likely there are lights overhead, 0 to 100.
pub struct Ovation {
    /// The time it is a forecast for.
    pub at: i64,
    /// 360 longitudes from 0 eastward, each with 181 latitudes from the south pole on.
    cells: Vec<u8>,
}

impl Ovation {
    pub fn parse(text: &str) -> Result<Ovation, String> {
        let v = json(text)?;
        let at = v["Forecast Time"].as_str().and_then(parse).ok_or("NOAA's map of the lights doesn't have a time")?;
        let mut cells = vec![0u8; 360 * 181];
        let mut seen = 0;
        for c in v["coordinates"].as_array().into_iter().flatten() {
            if let (Some(lon @ 0..=359), Some(lat @ -90..=90), Some(much)) = (c[0].as_i64(), c[1].as_i64(), c[2].as_f64()) {
                cells[(lon * 181 + lat + 90) as usize] = much.clamp(0.0, 100.0) as u8;
                seen += 1;
            }
        }
        if seen < cells.len() {
            return Err("NOAA's map of the lights is incomplete".into());
        }
        Ok(Ovation { at, cells })
    }

    pub fn fresh(&self, now: i64) -> bool {
        (self.at - now).abs() <= FRESH_S
    }

    /// Between the whole degrees in proportion.
    pub fn at(&self, lat: f64, lon: f64) -> f64 {
        let (lat, lon) = (lat.clamp(-90.0, 90.0) + 90.0, lon.rem_euclid(360.0));
        let cell = |x: f64, y: f64| f64::from(self.cells[(x as usize % 360) * 181 + (y as usize).min(180)]);
        let (x, y) = (lon.floor(), lat.floor());
        let (right, up) = (lon - x, lat - y);
        let low = cell(x, y) * (1.0 - right) + cell(x + 1.0, y) * right;
        let high = cell(x, y + 1.0) * (1.0 - right) + cell(x + 1.0, y + 1.0) * right;
        low * (1.0 - up) + high * up
    }
}

/// The solar wind as it passes the satellites between the sun and the Earth: 30 to 60 minutes before it is here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wind {
    /// km/s
    pub speed: f64,
    /// The strength of its magnetic field, and the part of it that points north (below zero: south), in nanotesla.
    pub field: f64,
    pub north: f64,
}

impl Wind {
    pub fn parse(speed: &str, field: &str, now: i64) -> Result<Wind, String> {
        let (s, f) = (json(speed)?, json(field)?);
        let (s, f) = (&s[0], &f[0]);
        let fresh = |v: &Value| v["time_tag"].as_str().and_then(parse).is_some_and(|t| (t - now).abs() <= FRESH_S);
        if !fresh(s) || !fresh(f) {
            return Err("no solar wind has been measured in the last hour and a half".into());
        }
        let number = |v: &Value| v.as_f64().filter(|x| x.abs() < 10_000.0);
        match (number(&s["proton_speed"]), number(&f["bt"]), number(&f["bz_gsm"])) {
            (Some(speed), Some(field), Some(north)) => Ok(Wind { speed, field, north }),
            _ => Err("NOAA's solar wind data is incomplete".into()),
        }
    }

    /// What it means, in a sentence.
    pub fn means(&self) -> &'static str {
        match (self.north, self.speed) {
            (n, s) if n <= -10.0 && s >= 500.0 => {
                "It's fast and its magnetic field points strongly south. The lights could get stronger within the hour."
            }
            (n, _) if n <= -10.0 => "Its magnetic field points strongly south. The lights could get stronger within the hour.",
            (n, s) if n <= -5.0 && s >= 500.0 => "It's fast and its magnetic field points south, which is good for the lights.",
            (n, _) if n <= -5.0 => "Its magnetic field points south, which is good for the lights.",
            (n, _) if n >= 5.0 => "As long as its magnetic field points north, the lights stay calm.",
            (_, s) if s >= 600.0 => "It's fast, but its magnetic field doesn't point strongly south. That can change quickly.",
            _ => "Calm.",
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// NOAA's files as they were on 2026-12-30; the map of the lights is packed (`pack` below).
    pub const KP: &str = include_str!("../testdata/kp-forecast.json");
    const MAP: &str = include_str!("../testdata/ovation.txt");

    /// The recorded map: "longitude latitude value" of each cell that is not 0, the rest is 0.
    pub fn map() -> Ovation {
        let mut lines = MAP.lines();
        let at = parse(lines.next().unwrap()).unwrap();
        let mut cells = vec![0; 360 * 181];
        for l in lines {
            let n: Vec<i64> = l.split(' ').map(|x| x.parse().unwrap()).collect();
            cells[(n[0] * 181 + n[1] + 90) as usize] = n[2] as u8;
        }
        Ovation { at, cells }
    }

    /// The same map in NOAA's own words.
    fn as_noaa_says_it(m: &Ovation) -> Value {
        let c: Vec<Value> = (0..360i64)
            .flat_map(|lon| (-90..=90i64).map(move |lat| (lon, lat)))
            .map(|(lon, lat)| serde_json::json!([lon, lat, m.cells[(lon * 181 + lat + 90) as usize]]))
            .collect();
        serde_json::json!({"Observation Time": "2026-12-30T17:22:00Z", "Forecast Time": "2026-12-30T18:06:00Z", "coordinates": c})
    }

    #[test]
    fn kp_in_steps() {
        let all = kp(KP).unwrap();
        assert!(all.len() > 60 && all.windows(2).all(|w| w[1].start - w[0].start == KP_STEP_S));
        assert_eq!(all[0], Kp { start: parse("2026-12-23T00:00").unwrap(), kp: 0.67, measured: true });
        assert!(!all.last().unwrap().measured);
        assert_eq!(kp_at(&all, all[1].start + 100), Some(all[1].kp));
        assert_eq!(kp_at(&all, all.last().unwrap().start + KP_STEP_S), None);
        for bad in ["", "[]", "{}", "[{\"time_tag\": 5, \"kp\": 2}]", "[{\"time_tag\": \"2026-12-23T00:00:00\", \"kp\": 12}]"] {
            assert!(kp(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_map_of_the_lights() {
        let m = map();
        let read = Ovation::parse(&as_noaa_says_it(&m).to_string()).unwrap();
        assert!(read.cells == m.cells && read.at == m.at);
        assert!(m.fresh(m.at - 3600) && !m.fresh(m.at + 2 * 3600));
        // next to nothing over the equator, and between two cells what lies between their values
        assert!(m.at(0.0, 10.0) < 6.0);
        let (a, b) = (m.at(67.0, 20.0), m.at(68.0, 20.0));
        assert!((m.at(67.5, 20.0) - (a + b) / 2.0).abs() < 1e-9);
        assert_eq!(m.at(65.0, -1.0), m.at(65.0, 359.0));
        // (no cell beyond the poles or past the last longitude)
        for (lat, lon) in [(90.0, 359.9), (-90.0, -180.0), (89.99, 720.0)] {
            assert!(m.at(lat, lon) <= 100.0);
        }
        let mut half = as_noaa_says_it(&m);
        half["coordinates"].as_array_mut().unwrap().truncate(1000);
        assert!(Ovation::parse(&half.to_string()).is_err());
        assert!(Ovation::parse("{}").is_err() && Ovation::parse("<html>").is_err());
    }

    #[test]
    fn the_solar_wind() {
        let speed = r#"[{"proton_speed": 578, "time_tag": "2026-12-30T17:26:00Z"}]"#;
        let field = r#"[{"bt": 5, "bz_gsm": -4, "time_tag": "2026-12-30T17:26:00Z"}]"#;
        let now = parse("2026-12-30T17:40").unwrap();
        let w = Wind::parse(speed, field, now).unwrap();
        assert_eq!(w, Wind { speed: 578.0, field: 5.0, north: -4.0 });
        assert_eq!(w.means(), "Calm.");
        assert!(Wind { north: -12.0, ..w }.means().contains("fast and its magnetic field points strongly south"));
        assert!(Wind { north: 8.0, ..w }.means().contains("stay calm"));
        assert!(Wind::parse(speed, field, now + 3 * 3600).is_err(), "too old");
        assert!(Wind::parse(speed, &field.replace("-4", "null"), now).is_err());
        assert!(Wind::parse("[]", field, now).is_err());
    }
}
