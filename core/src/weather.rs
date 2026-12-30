//! What the weather is and becomes, from Open-Meteo: what the sky looks like now and in the coming hours, and ten days from several
//! models. (The temperatures of the hours are Yggdrasil's `yggdrasil-weather`, so that they are the ones of the top bar.)

use serde_json::Value;

/// GFS, ECMWF and ICON, as the top bar asks them.
const MODELS: [&str; 3] = ["gfs_seamless", "ecmwf_ifs025", "icon_seamless"];
const FORECAST: &str = "https://api.open-meteo.com/v1/forecast";

fn address(lat: f64, lon: f64) -> String {
    format!("{FORECAST}?latitude={lat:.2}&longitude={lon:.2}&timeformat=unixtime&timezone=auto")
}

pub fn now_url(lat: f64, lon: f64) -> String {
    format!(
        "{}&current=temperature_2m,apparent_temperature,weather_code,is_day,wind_speed_10m,wind_direction_10m,relative_humidity_2m\
         &hourly=weather_code,is_day,precipitation,wind_speed_10m,cloud_cover&forecast_days=3",
        address(lat, lon)
    )
}

pub fn days_url(lat: f64, lon: f64) -> String {
    format!(
        "{}&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_sum,precipitation_probability_max\
         &models={}&forecast_days=10",
        address(lat, lon),
        MODELS.join(",")
    )
}

/// The weather as it is, in °C, km/h, degrees and percent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Now {
    /// When this was so.
    pub at: i64,
    pub temperature: f64,
    pub feels: f64,
    pub code: i64,
    pub day: bool,
    pub wind: f64,
    /// Where it comes from, in degrees from north over east.
    pub wind_from: f64,
    pub humidity: f64,
}

/// One hour of the sky; the precipitation in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hour {
    pub start: i64,
    pub code: i64,
    pub day: bool,
    pub precipitation: f64,
    pub wind: f64,
    pub cover: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sky {
    /// Seconds that the clock there is ahead of UTC.
    pub offset: i64,
    pub now: Now,
    pub hours: Vec<Hour>,
}

/// What the models say of one number: their mean, and how far apart they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub mean: f64,
    pub least: f64,
    pub most: f64,
}

impl Range {
    fn of(all: &[f64]) -> Option<Range> {
        let (least, most) = (all.iter().copied().fold(f64::MAX, f64::min), all.iter().copied().fold(f64::MIN, f64::max));
        (!all.is_empty()).then(|| Range { mean: all.iter().sum::<f64>() / all.len() as f64, least, most })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Day {
    /// Its midnight at the place.
    pub start: i64,
    pub code: i64,
    pub high: Range,
    pub low: Range,
    /// The chance of precipitation in percent, and how much, in mm: the models' mean.
    pub chance: Option<f64>,
    pub precipitation: f64,
}

fn read(text: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "Open-Meteo's answer about the weather cannot be read".to_string())?;
    match v["reason"].as_str() {
        Some(why) => Err(format!("Open-Meteo: {}", why.chars().take(120).collect::<String>())),
        None => Ok(v),
    }
}

pub fn sky(text: &str) -> Result<Sky, String> {
    let v = read(text)?;
    let (c, h) = (&v["current"], &v["hourly"]);
    let now = || {
        let n = |name: &str| c[name].as_f64();
        Some(Now {
            at: c["time"].as_i64()?,
            temperature: n("temperature_2m")?,
            feels: n("apparent_temperature")?,
            code: c["weather_code"].as_i64()?,
            day: c["is_day"].as_i64()? == 1,
            wind: n("wind_speed_10m")?,
            wind_from: n("wind_direction_10m")?,
            humidity: n("relative_humidity_2m")?,
        })
    };
    let hour = |i: usize, t: &Value| {
        Some(Hour {
            start: t.as_i64()?,
            code: h["weather_code"][i].as_i64()?,
            day: h["is_day"][i].as_i64()? == 1,
            precipitation: h["precipitation"][i].as_f64()?,
            wind: h["wind_speed_10m"][i].as_f64()?,
            cover: h["cloud_cover"][i].as_f64()?,
        })
    };
    let hours = h["time"].as_array().into_iter().flatten().enumerate().filter_map(|(i, t)| hour(i, t)).collect();
    let offset = v["utc_offset_seconds"].as_i64().unwrap_or(0);
    Ok(Sky { offset, now: now().ok_or("Open-Meteo's answer has no weather for now")?, hours })
}

pub fn days(text: &str) -> Result<Vec<Day>, String> {
    let v = read(text)?;
    let d = &v["daily"];
    let day = |i: usize, t: &Value| {
        // (the models look ahead for a different number of days: whoever has none for this one is left out)
        let all = |what: &str| -> Vec<f64> { MODELS.iter().filter_map(|m| d[format!("{what}_{m}")][i].as_f64()).collect() };
        let mean = |what: &str| Range::of(&all(what)).map(|r| r.mean);
        // the middle one of what they say: the numbers of the weather codes rise with how bad it is
        let mut codes = all("weather_code");
        codes.sort_by(f64::total_cmp);
        Some(Day {
            start: t.as_i64()?,
            code: *codes.get(codes.len().checked_sub(1)? / 2)? as i64,
            high: Range::of(&all("temperature_2m_max"))?,
            low: Range::of(&all("temperature_2m_min"))?,
            chance: mean("precipitation_probability_max"),
            precipitation: mean("precipitation_sum").unwrap_or(0.0),
        })
    };
    let all: Vec<Day> = d["time"].as_array().into_iter().flatten().enumerate().filter_map(|(i, t)| day(i, t)).collect();
    if all.is_empty() {
        return Err("Open-Meteo's answer has no days".into());
    }
    Ok(all)
}

/// A WMO weather code in words, as Open-Meteo documents them.
pub fn words(code: i64) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mostly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 => "Light rain",
        63 => "Rain",
        65 => "Heavy rain",
        66 | 67 => "Freezing rain",
        71 => "Light snow",
        73 => "Snow",
        75 => "Heavy snow",
        77 => "Snow grains",
        80 | 81 => "Showers",
        82 => "Heavy showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm with hail",
        _ => "Unknown weather",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Open-Meteo's answers for Winnipeg of 2026-12-30.
    const NOW: &str = include_str!("../testdata/now.json");
    const DAYS: &str = include_str!("../testdata/days.json");

    #[test]
    fn the_sky_of_a_real_answer() {
        let s = sky(NOW).unwrap();
        assert_eq!((s.offset, s.hours.len()), (-5 * 3600, 72));
        assert!(s.hours.windows(2).all(|w| w[1].start - w[0].start == 3600));
        assert!(s.now.day && words(s.now.code) != "Unknown weather");
        assert!(s.hours.iter().any(|h| h.day) && s.hours.iter().any(|h| !h.day));
    }

    #[test]
    fn ten_days_also_where_a_model_ends_sooner() {
        let d = days(DAYS).unwrap();
        assert_eq!(d.len(), 10);
        assert!(d.windows(2).all(|w| w[1].start - w[0].start == 86_400));
        assert!(d.iter().all(|d| d.high.least <= d.high.mean && d.high.mean <= d.high.most && d.low.mean < d.high.mean));
        let v: Value = serde_json::from_str(DAYS).unwrap();
        assert!(v["daily"]["temperature_2m_max_icon_seamless"][9].is_null(), "ICON does not look so far ahead");
    }

    #[test]
    fn the_middle_of_what_the_models_say() {
        let t = r#"{"daily":{"time":[0],"weather_code_gfs_seamless":[71],"weather_code_ecmwf_ifs025":[3],"weather_code_icon_seamless":[61],
            "temperature_2m_max_gfs_seamless":[1],"temperature_2m_max_ecmwf_ifs025":[3],"temperature_2m_min_gfs_seamless":[-4]}}"#;
        let d = days(t).unwrap()[0];
        assert_eq!((d.code, d.high, d.chance), (61, Range { mean: 2.0, least: 1.0, most: 3.0 }, None));
    }

    #[test]
    fn what_cannot_be_read_says_so() {
        for bad in ["", "{}", "[]", r#"{"current":{},"daily":{"time":[1]}}"#] {
            assert!(sky(bad).is_err() && days(bad).is_err(), "{bad}");
        }
        assert_eq!(days(r#"{"error":true,"reason":"Too many requests"}"#), Err("Open-Meteo: Too many requests".into()));
    }

    #[test]
    fn the_addresses_name_no_more_than_a_kilometre() {
        for u in [now_url(49.895_44, -97.138_31), days_url(49.895_44, -97.138_31)] {
            assert!(u.contains("latitude=49.90&longitude=-97.14&"), "{u}");
        }
    }
}
