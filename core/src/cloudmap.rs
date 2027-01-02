//! Clouds over an area, for the map: a grid of points, asked for in one go. Open-Meteo counts each point as one call, and gives everybody
//! 5000 an hour and 10,000 a day: whoever asks keeps an answer for an hour and does not ask for every small move (`Area::shows`).

use crate::chart::View;
use crate::clouds::covered;
use serde_json::Value;

const ROWS: usize = 11;
const COLUMNS: usize = 16;
/// How many calls one question is.
pub const CALLS: usize = ROWS * COLUMNS;
/// This hour and the 24 after it.
pub const HOURS: usize = 25;

/// Points from south to north, and from west to east.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    south: f64,
    west: f64,
    northward: f64,
    eastward: f64,
    /// What it was made for.
    view: View,
}

impl Area {
    /// The area for what a map shows that is `wide` times as wide as it is high, and some more around it. The middle is taken to a whole
    /// degree, so that the same place asks for the same points.
    pub fn of(view: &View, wide: f64) -> Area {
        let view = View { lat: view.lat.round(), lon: (view.lon / 2.0).round() * 2.0, half: view.half };
        // along the edge of the map: how far it goes to the north, the south and to both sides
        let (mut south, mut north, mut aside) = (90.0f64, -90.0f64, 0.0f64);
        for i in 0..=20 {
            let along = (f64::from(i) / 10.0 - 1.0) * 1.12 * view.half;
            let edge = 1.12 * view.half;
            for (x, y) in [(along * wide, edge), (along * wide, -edge), (edge * wide, along), (-edge * wide, along)] {
                if let Some((lat, lon)) = view.from(x, y) {
                    (south, north) = (south.min(lat), north.max(lat));
                    aside = aside.max(((lon - view.lon + 540.0).rem_euclid(360.0) - 180.0).abs());
                }
            }
        }
        // (with a pole on the map it goes all the way round)
        for pole in [-90.0f64, 90.0] {
            if (view.lat - pole).abs() < 1.12 * view.half {
                (south, north, aside) = (south.min(pole), north.max(pole), 180.0);
            }
        }
        let (south, north) = (south.max(-89.0), north.min(89.0));
        let (northward, eastward) = ((north - south) / (ROWS - 1) as f64, 2.0 * aside / (COLUMNS - 1) as f64);
        Area { south, west: view.lon - aside, northward, eastward, view }
    }

    /// Whether the area is still good for a map that was moved: not far, and about as large.
    pub fn shows(&self, view: &View) -> bool {
        let (x, y) = self.view.to(view.lat, view.lon);
        x.hypot(y) <= 0.4 * self.view.half && (0.45..1.3).contains(&(view.half / self.view.half))
    }

    pub fn url(&self) -> String {
        let all = |f: &dyn Fn(usize) -> f64| (0..CALLS).map(|i| format!("{:.2}", f(i))).collect::<Vec<_>>().join(",");
        let lat = all(&|i| self.south + (i / COLUMNS) as f64 * self.northward);
        let lon = all(&|i| (self.west + (i % COLUMNS) as f64 * self.eastward + 540.0).rem_euclid(360.0) - 180.0);
        format!(
            "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}\
             &hourly=cloud_cover_low,cloud_cover_mid,cloud_cover_high&forecast_hours={HOURS}&timeformat=unixtime&timezone=GMT"
        )
    }
}

pub struct Clouds {
    pub area: Area,
    /// When the first hour begins.
    pub start: i64,
    /// Hour by hour, point by point: how much is covered, 0 to 1.
    cover: Vec<Vec<f32>>,
}

impl Clouds {
    pub fn parse(area: Area, text: &str) -> Result<Clouds, String> {
        let bad = || "Open-Meteo didn't send a valid answer about the clouds".to_string();
        let v: Value = serde_json::from_str(text).map_err(|_| bad())?;
        if let Some(why) = v["reason"].as_str() {
            return Err(format!("Open-Meteo: {}", why.chars().take(120).collect::<String>()));
        }
        let points = v.as_array().filter(|a| a.len() == CALLS).ok_or_else(bad)?;
        let start = points[0]["hourly"]["time"][0].as_i64().ok_or_else(bad)?;
        let one = |p: &Value, hour: usize| {
            let n = |name: &str| p["hourly"][name][hour].as_f64();
            Some((covered(n("cloud_cover_low")?, n("cloud_cover_mid")?, n("cloud_cover_high")?) / 100.0) as f32)
        };
        let cover = (0..HOURS).map(|h| points.iter().map(|p| one(p, h)).collect::<Option<Vec<_>>>()).collect::<Option<Vec<_>>>();
        Ok(Clouds { area, start, cover: cover.ok_or_else(bad)? })
    }

    /// The clouds of the hour that `t` is in. None: the answer does not reach there.
    pub fn hour(&self, t: i64) -> Option<Hour<'_>> {
        let i = usize::try_from((t - self.start).div_euclid(3600)).ok()?;
        self.cover.get(i).map(|c| Hour { area: self.area, cover: c })
    }
}

#[derive(Clone, Copy)]
pub struct Hour<'a> {
    area: Area,
    cover: &'a [f32],
}

impl Hour<'_> {
    /// How much is covered there, 0 to 1. None: outside the area.
    pub fn at(&self, lat: f64, lon: f64) -> Option<f32> {
        let a = &self.area;
        let x = (lon - a.west).rem_euclid(360.0) / a.eastward;
        // (the last degree at a pole is what is next to it)
        let y = (lat.clamp(-89.0, 89.0) - a.south) / a.northward;
        if !(-1e-9..=(ROWS - 1) as f64 + 1e-9).contains(&y) || x > (COLUMNS - 1) as f64 {
            return None;
        }
        let (column, row) = ((x as usize).min(COLUMNS - 2), (y.max(0.0) as usize).min(ROWS - 2));
        let (right, up) = ((x - column as f64) as f32, (y - row as f64) as f32);
        let one = |dx: usize, dy: usize| self.cover[(row + dy) * COLUMNS + column + dx];
        let line = |dy| one(0, dy) * (1.0 - right) + one(1, dy) * right;
        Some(line(0) * (1.0 - up) + line(1) * up)
    }
}

/// An answer for every point and hour, for tests and pictures: `cover` from the point's number and the hour.
pub fn made_up(start: i64, cover: &dyn Fn(usize, usize) -> u8) -> String {
    let list = |f: &dyn Fn(usize) -> String| (0..HOURS).map(f).collect::<Vec<_>>().join(",");
    let zero = list(&|_| "0".into());
    let point = |i: usize| {
        let (time, low) = (list(&|h| (start + h as i64 * 3600).to_string()), list(&|h| cover(i, h).min(100).to_string()));
        format!(r#"{{"hourly":{{"time":[{time}],"cloud_cover_low":[{low}],"cloud_cover_mid":[{zero}],"cloud_cover_high":[{zero}]}}}}"#)
    };
    format!("[{}]", (0..CALLS).map(point).collect::<Vec<_>>().join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: View = View { lat: 56.0, lon: -97.0, half: 12.0 };

    #[test]
    fn the_area_around_a_view() {
        let a = Area::of(&VIEW, 1.6);
        assert_eq!(a, Area::of(&View { lat: 56.3, lon: -97.6, ..VIEW }, 1.6), "small moves ask for the same points");
        for (what, v, good) in [
            ("itself", VIEW, true),
            ("a bit aside", View { lat: 59.0, ..VIEW }, true),
            ("far away", View { lat: 66.0, ..VIEW }, false),
            ("much closer", View { half: 4.0, ..VIEW }, false),
            ("much more", View { half: 24.0, ..VIEW }, false),
        ] {
            assert_eq!(a.shows(&v), good, "{what}");
        }
        assert_eq!(a.url().matches(',').count(), 2 * (CALLS - 1) + 2);
        // every point of the map gets its clouds, also at a pole and over the date line
        for v in [VIEW, View { lat: 80.0, lon: 178.0, half: 20.0 }, View { lat: -47.0, lon: 147.0, half: 12.0 }] {
            let c = Clouds::parse(Area::of(&v, 1.6), &made_up(0, &|_, _| 50)).unwrap();
            for i in 0..441 {
                let (x, y) = (f64::from(i % 21) / 10.0 - 1.0, f64::from(i / 21) / 10.0 - 1.0);
                let (lat, lon) = v.from(x * 1.6 * v.half, y * v.half).unwrap();
                assert_eq!(c.hour(0).unwrap().at(lat, lon), Some(0.5), "{v:?}: {lat} {lon}");
            }
        }
        for v in [View { lat: 89.0, lon: 0.0, half: 30.0 }, View { lat: -70.0, lon: 179.0, half: 20.0 }] {
            let (lat, lon) = Area::of(&v, 1.6).url().split_once("&longitude=").map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
            let numbers = |t: &str| -> Vec<f64> { t.split(['=', ',', '&']).filter_map(|n| n.parse().ok()).collect() };
            assert!(numbers(&lat).iter().all(|n| n.abs() <= 89.0) && numbers(&lon)[..CALLS].iter().all(|n| n.abs() <= 180.0));
        }
    }

    #[test]
    fn between_the_points() {
        let a = Area::of(&VIEW, 1.6);
        // covered in the west half, and everywhere from the third hour on
        let c = Clouds::parse(a, &made_up(7200, &|i, h| if i % COLUMNS < COLUMNS / 2 || h >= 2 { 100 } else { 0 })).unwrap();
        let first = c.hour(7200 + 59 * 60).unwrap();
        assert_eq!((first.at(56.0, -110.0), first.at(56.0, -80.0)), (Some(1.0), Some(0.0)));
        let middle = first.at(56.0, a.west + 7.5 * a.eastward).unwrap();
        assert!((middle - 0.5).abs() < 1e-3, "{middle}");
        assert_eq!((first.at(20.0, -97.0), first.at(56.0, 90.0)), (None, None));
        assert_eq!(c.hour(3 * 7200).unwrap().at(56.0, -80.0), Some(1.0));
        assert!(c.hour(0).is_none() && c.hour(7200 + HOURS as i64 * 3600).is_none());
    }

    #[test]
    fn what_cannot_be_read_says_so() {
        let a = Area::of(&VIEW, 1.6);
        for bad in ["", "{}", "[]", "[{}]"] {
            assert!(Clouds::parse(a, bad).is_err(), "{bad}");
        }
        let why = Clouds::parse(a, r#"{"error":true,"reason":"Hourly API request limit exceeded."}"#).err();
        assert_eq!(why.as_deref(), Some("Open-Meteo: Hourly API request limit exceeded."));
    }
}
