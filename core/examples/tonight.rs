//! The answer for a place, asked for real: `cargo run --example tonight -- 49.90 -97.14`. Times are the computer's own; curl asks.

use boreas_core::reach::Place;
use boreas_core::space::{self, Ovation, Wind};
use boreas_core::tonight::{tonight, Known};
use boreas_core::{clouds, time};
use std::process::Command;

fn get(url: &str) -> Result<String, String> {
    let o = Command::new("curl")
        .args(["-fsS", "--max-time", "40", "-A", concat!("boreas/", env!("CARGO_PKG_VERSION")), url])
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).into())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().into())
    }
}

fn clock(t: i64) -> String {
    let o = Command::new("date").args(["-d", &format!("@{t}"), "+%H:%M"]).output();
    o.map(|o| String::from_utf8_lossy(&o.stdout).trim().into()).unwrap_or_default()
}

fn main() {
    let n: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let [lat, lon] = n[..] else { return eprintln!("usage: tonight LATITUDE LONGITUDE") };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let place = Place::new(lat, lon, time::year(now));
    println!("magnetic latitude {:.1}, the lights are toward {:.0} degrees", place.magnetic, place.toward());
    fn tell<T>(what: &str, r: Result<T, String>) -> Option<T> {
        r.map_err(|e| println!("{what}: {e}")).ok()
    }
    let kp = tell("Kp", get(space::KP_URL).and_then(|t| space::kp(&t)));
    let map = tell("OVATION", get(space::OVATION_URL).and_then(|t| Ovation::parse(&t)));
    let sky = tell("clouds", get(&clouds::url(lat, lon, place.toward())).and_then(|t| clouds::parse(&t)));
    let wind = get(space::SPEED_URL).and_then(|s| Wind::parse(&s, &get(space::FIELD_URL)?, now));
    let answer = tonight(&place, Known { kp: kp.as_deref(), map: map.as_ref(), clouds: sky.as_deref() }, now);
    println!("{}", answer.sentence(&clock));
    for r in answer.reasons(&clock) {
        println!("  {} {}", if r.holds == Some(true) { "+" } else { "-" }, r.text);
    }
    if answer.moonlight() {
        println!("  The moon is bright, so you'll only see strong lights.");
    }
    for h in &answer.hours {
        let near = h.reach.map_or("too far".into(), |r| format!("{} ({:.0}°)", r.words(), r.height));
        println!(
            "  {}  Kp {:<4}  clouds {:>3}  {near}",
            clock(h.start),
            h.kp.unwrap_or(-1.0),
            h.cover.map_or("?".into(), |c| format!("{c:.0}"))
        );
    }
    if let Some(w) = tell("solar wind", wind) {
        println!("solar wind {} km/s, field {} nT, north {} nT. {}", w.speed, w.field, w.north, w.means());
    }
}
