//! Bakes data/land.bin from Natural Earth's land, lakes and borders (public domain, naturalearthdata.com):
//!
//!     cargo run --example coast -- ne_50m_land.geojson ne_50m_lakes.geojson ne_50m_admin_0_boundary_lines_land.geojson core/data/land.bin
//!
//! The lines are simplified (Douglas-Peucker, 0.05 degrees); islands and lakes too small to see are left out.

use boreas_core::coast::encode;
use serde_json::Value;

const TOLERANCE: f64 = 0.05;
/// Square degrees.
const LEAST: f64 = 0.01;
const LEAST_LAKE: f64 = 0.2;

fn simple(p: &[[f64; 2]], out: &mut Vec<[f64; 2]>) {
    let (a, b) = (p[0], p[p.len() - 1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = dx.hypot(dy);
    let off = |q: &[f64; 2]| {
        let (x, y) = (q[0] - a[0], q[1] - a[1]);
        if long == 0.0 {
            x.hypot(y)
        } else {
            (x * dy - y * dx).abs() / long
        }
    };
    let far = p.iter().enumerate().skip(1).map(|(i, q)| (i, off(q))).fold((0, 0.0), |m, q| if q.1 > m.1 { q } else { m });
    if far.1 > TOLERANCE {
        simple(&p[..=far.0], out);
        simple(&p[far.0..], out);
    } else {
        out.push(a);
    }
}

type Points = Vec<[f64; 2]>;

/// All lines of a GeoJSON file, whatever they are packed in.
fn lines(path: &str) -> Vec<Points> {
    fn find(v: &Value, out: &mut Vec<Points>) {
        let Some(list) = v.as_array() else { return };
        if list.first().is_some_and(|p| p[0].is_number()) {
            out.push(list.iter().map(|q| [q[0].as_f64().unwrap(), q[1].as_f64().unwrap()]).collect());
        } else {
            list.iter().for_each(|v| find(v, out));
        }
    }
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut out = vec![];
    v["features"].as_array().unwrap().iter().for_each(|f| find(&f["geometry"]["coordinates"], &mut out));
    out
}

fn baked(p: &Points, end: bool) -> Vec<[i32; 2]> {
    let mut s = vec![];
    simple(p, &mut s);
    s.extend(p.last().filter(|_| end));
    s.iter().map(|q| q.map(|x| (x * 100.0).round() as i32)).collect()
}

fn main() {
    let names: Vec<String> = std::env::args().skip(1).collect();
    let [land, lakes, borders, to] = &names[..] else { return eprintln!("usage: coast LAND LAKES BORDERS OUT.bin") };
    let area = |p: &Points| p.windows(2).map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1]).sum::<f64>().abs() / 2.0;
    let mut rings: Vec<_> = lines(land).iter().filter(|p| area(p) >= LEAST).map(|p| baked(p, false)).collect();
    rings.extend(lines(lakes).iter().filter(|p| area(p) >= LEAST_LAKE).map(|p| baked(p, false)));
    rings.retain(|r| r.len() >= 3);
    let borders: Vec<_> = lines(borders).iter().map(|p| baked(p, true)).collect();
    let data = encode([&rings, &borders]);
    println!("{} outlines, {} borders, {} bytes", rings.len(), borders.len(), data.len());
    std::fs::write(to, data).unwrap();
}
