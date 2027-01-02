//! Everything a window shows, asked for in one go on a thread of its own. What one service does not answer is missing alone.

use boreas_core::clouds::{self, Cover};
use boreas_core::reach::Place;
use boreas_core::space::{self, Kp, Ovation, Wind};
use boreas_core::time;
use boreas_core::weather::{self as open_meteo, Day, Now};
use std::collections::HashMap;
use yggdrasil_weather::ask;
use yggdrasil_weather::config::Config;
use yggdrasil_weather::consensus::{self, Confidence};
use yggdrasil_weather::timeutil::parse_local;
use yggdrasil_weather::{observe, openmeteo};

/// Where the answers come from. The app asks through the top bar's kept answers, the tests have recorded ones.
pub type Get<'a> = dyn Fn(&str) -> Result<String, String> + Sync + 'a;

/// One hour: what the models say of the temperature, and what the sky looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hour {
    pub start: i64,
    pub mean: f64,
    pub low: f64,
    pub high: f64,
    /// The chance of precipitation, in percent.
    pub chance: Option<f64>,
    pub code: i64,
    pub day: bool,
    pub precipitation: f64,
    pub cover: f64,
}

/// The nearest measured temperature: which station, how many kilometres away, and °C.
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    pub station: String,
    pub away: f64,
    pub temperature: f64,
}

pub struct Weather {
    pub offset: i64,
    pub now: Now,
    /// From the hour that is now on.
    pub hours: Vec<Hour>,
    pub agreement: Confidence,
    pub measured: Option<Measured>,
    pub days: Result<Vec<Day>, String>,
}

/// What is known of the lights at a place.
pub struct Lights {
    pub place: Place,
    pub kp: Result<Vec<Kp>, String>,
    pub map: Option<Ovation>,
    pub clouds: Option<Vec<Cover>>,
    pub wind: Option<Wind>,
}

pub struct Loaded {
    pub place: Config,
    pub weather: Result<Weather, String>,
    pub lights: Lights,
}

/// An address' answer from the top bar's kept ones, or asked for; a fault names the service.
pub fn fetch(url: &str, age: u64) -> Result<String, String> {
    ask::get_cached(url, age).map_err(|why| unanswered(url, &why))
}

fn unanswered(url: &str, why: &str) -> String {
    let service = match url {
        u if u.contains("noaa.gov") => "NOAA",
        u if u.contains("open-meteo.com") => "Open-Meteo",
        _ => "the weather service",
    };
    format!("no valid answer from {service} ({why})")
}

pub fn load(place: Config, weights: &HashMap<String, f64>, get: &Get, now: i64) -> Loaded {
    let seen = Place::new(place.lat, place.lon, time::year(now));
    std::thread::scope(|s| {
        let ask = |url: String| s.spawn(move || get(&url));
        let got =
            |h: std::thread::ScopedJoinHandle<Result<String, String>>| h.join().unwrap_or_else(|_| Err("the request didn't finish".into()));
        let sky = ask(open_meteo::now_url(place.lat, place.lon));
        let days = ask(open_meteo::days_url(place.lat, place.lon));
        let clouds = ask(clouds::url(place.lat, place.lon, seen.toward()));
        let [kp, map, speed, field] = [space::KP_URL, space::OVATION_URL, space::SPEED_URL, space::FIELD_URL].map(|u| ask(u.into()));
        // (`fetch_with` asks one after the other: these three are asked here at once and handed to it)
        let models = openmeteo::forecast_url(place.lat, place.lon, openmeteo::DEFAULT_MODELS, 3);
        let first = [models, openmeteo::ensemble_url(place.lat, place.lon, 3), observe::metar_url(place.lat, place.lon)];
        let first = first.map(|u| (u.clone(), ask(u))).map(|(u, h)| (u, got(h)));
        let hours = ask::fetch_with(&place, &|url| match first.iter().find(|(u, _)| u == url) {
            Some((_, answer)) => answer.clone(),
            None => get(url),
        });
        let weather = hours.and_then(|f| {
            let sky = got(sky).and_then(|t| open_meteo::sky(&t))?;
            whole(f, weights, sky, got(days).and_then(|t| open_meteo::days(&t)), now)
        });
        let wind = got(speed).and_then(|s| Wind::parse(&s, &got(field)?, now)).ok();
        let lights = Lights {
            place: seen,
            kp: got(kp).and_then(|t| space::kp(&t)),
            map: got(map).and_then(|t| Ovation::parse(&t)).ok(),
            clouds: got(clouds).and_then(|t| clouds::parse(&t)).ok(),
            wind,
        };
        Loaded { place: place.clone(), weather, lights }
    })
}

fn whole(
    asked: ask::Fetched,
    weights: &HashMap<String, f64>,
    sky: open_meteo::Sky,
    days: Result<Vec<Day>, String>,
    now: i64,
) -> Result<Weather, String> {
    let models = ask::hours_for(&asked, weights);
    let one = |h: &consensus::Hour| {
        let start = parse_local(&h.time, asked.forecast.utc_offset_s)?;
        let s = sky.hours.iter().find(|s| s.start == start)?;
        Some(Hour {
            start,
            mean: h.mean,
            low: h.low,
            high: h.high,
            chance: h.precip_prob,
            code: s.code,
            day: s.day,
            precipitation: s.precipitation,
            cover: s.cover,
        })
    };
    let coming = || models.iter().filter_map(|h| Some((h, one(h)?))).filter(|(_, h)| h.start + 3600 > now);
    let agreement = coming().next().ok_or("there's no forecast for the current hour")?.0.confidence;
    let measured = asked.station.map(|(s, away)| Measured { station: s.name, away, temperature: s.temp_c });
    Ok(Weather { offset: sky.offset, now: sky.now, hours: coming().map(|(_, h)| h).collect(), agreement, measured, days })
}

/// The services' answers for Winnipeg as they were on 2026-12-30, for the tests and for a debug build's pictures.
#[cfg(any(test, debug_assertions))]
pub mod recorded {
    use super::*;

    /// 19:05 UTC on that day, 14:05 there.
    pub const NOW: i64 = 1_798_657_500;

    pub fn place() -> Config {
        Config {
            name: "Winnipeg, Manitoba, Canada".into(),
            lat: 49.90,
            lon: -97.14,
            units: "metric".into(),
            mode: "manual".into(),
            detected_at: 0,
            chosen: None,
            kp: Default::default(),
            warnings: Default::default(),
        }
    }

    /// NOAA's map in its own words, from the packed one ("longitude latitude value" of each cell that is not 0).
    fn map() -> String {
        let mut lines = include_str!("../../core/testdata/ovation.txt").lines();
        let at = lines.next().unwrap_or_default();
        let mut cells = vec!["0"; 360 * 181];
        for l in lines {
            let mut n = l.split(' ');
            let mut whole = || n.next().and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
            let cell = whole() * 181 + whole() + 90;
            cells[cell as usize] = n.next().unwrap_or("0");
        }
        let all: Vec<String> = cells.iter().enumerate().map(|(i, v)| format!("[{},{},{v}]", i / 181, i as i64 % 181 - 90)).collect();
        format!(r#"{{"Observation Time":"{at}","Forecast Time":"{at}","coordinates":[{}]}}"#, all.join(","))
    }

    /// The same night with made-up clouds that open after midnight (BOREAS_RECORDED=clear), for a picture with the lights in it.
    pub fn get_clear(url: &str) -> Result<String, String> {
        if !url.contains("cloud_cover_low") {
            return get(url);
        }
        let start = NOW - NOW.rem_euclid(86_400);
        let hours = 0..72i64;
        let list = |f: &dyn Fn(i64) -> i64| hours.clone().map(|h| f(h).to_string()).collect::<Vec<_>>().join(",");
        // (05:00 UTC is midnight there)
        let low = list(&|h| [90, 80, 72, 60, 45, 30, 18, 12, 14, 20, 24, 38, 50, 70][(h - 24).clamp(0, 13) as usize]);
        let point = format!(
            r#"{{"hourly":{{"time":[{}],"cloud_cover_low":[{low}],"cloud_cover_mid":[{zero}],"cloud_cover_high":[{zero}]}}}}"#,
            list(&|h| start + h * 3600),
            zero = list(&|_| 0)
        );
        Ok(format!("[{point},{point}]"))
    }

    /// Made-up clouds for the map: a front that moves in from the west.
    pub fn area(_: &str) -> Result<String, String> {
        let cover = |point: usize, hour: usize| {
            let (x, y) = ((point % 16) as f32, (point / 16) as f32);
            let front = 0.35 * hour as f32 + 3.0 + 1.6 * (y * 0.7).sin();
            let gaps = 0.5 + 0.5 * (x * 1.9 + y * 2.3 + hour as f32 * 0.4).sin();
            (((front - x) / 2.5).clamp(0.0, 1.0) * (45.0 + 55.0 * gaps) + (gaps - 0.7).max(0.0) * 90.0) as u8
        };
        Ok(boreas_core::cloudmap::made_up(NOW - NOW.rem_euclid(3600), &cover))
    }

    pub fn get(url: &str) -> Result<String, String> {
        let of = [
            ("&daily=", include_str!("../../core/testdata/days.json")),
            ("&current=", include_str!("../../core/testdata/now.json")),
            ("cloud_cover_low", include_str!("../../core/testdata/clouds.json")),
            ("temperature_2m,precipitation_probability", include_str!("../testdata/forecast.json")),
            ("aviationweather", include_str!("../testdata/metar.json")),
            ("k-index", include_str!("../../core/testdata/kp-forecast.json")),
            ("solar-wind-speed", include_str!("../testdata/speed.json")),
            ("mag-field", include_str!("../testdata/field.json")),
        ];
        if url == space::OVATION_URL {
            return Ok(map());
        }
        of.iter().find(|(part, _)| url.contains(part)).map(|(_, t)| t.to_string()).ok_or_else(|| "it does not answer".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_answer() {
        let l = load(recorded::place(), &HashMap::new(), &recorded::get, recorded::NOW);
        let w = l.weather.unwrap();
        assert_eq!((w.offset, w.hours[0].start), (-5 * 3600, recorded::NOW - 5 * 60));
        assert!(w.hours.len() > 48 && w.hours.windows(2).all(|p| p[1].start - p[0].start == 3600));
        assert!(w.hours.iter().all(|h| h.low <= h.mean && h.mean <= h.high));
        assert_eq!(w.days.unwrap().len(), 10);
        let m = w.measured.unwrap();
        assert!(m.station.starts_with("Winnipeg") && m.away < 20.0, "{m:?}");
        assert!(l.lights.kp.is_ok() && l.lights.map.is_some() && l.lights.clouds.is_some() && l.lights.wind.is_some());
    }

    #[test]
    fn a_fault_names_the_service() {
        let why = |url: &str| unanswered(url, "timeout: global");
        assert_eq!(why(space::KP_URL), "no valid answer from NOAA (timeout: global)");
        let all = [open_meteo::now_url(50.0, 9.0), openmeteo::ensemble_url(50.0, 9.0, 3)];
        assert!(all.iter().all(|u| why(u).contains(" from Open-Meteo (")));
    }

    #[test]
    fn one_silent_service_costs_only_its_own() {
        let without = |part: &'static str| {
            let get = move |url: &str| if url.contains(part) { Err("no answer".to_string()) } else { recorded::get(url) };
            load(recorded::place(), &HashMap::new(), &get, recorded::NOW)
        };
        let l = without("swpc.noaa.gov");
        assert!(l.weather.is_ok() && l.lights.kp.is_err() && l.lights.map.is_none() && l.lights.clouds.is_some());
        let l = without("open-meteo.com");
        assert!(l.weather.is_err() && l.lights.kp.is_ok() && l.lights.clouds.is_none());
        let l = without("&daily=");
        assert!(l.weather.unwrap().days.is_err());
        assert!(without("aviationweather").weather.unwrap().measured.is_none());
    }
}
