//! Where the lights are on a map: from OVATION for the next hour, from Kp after that.

use crate::magnet;
use crate::reach::{EDGE, FARTHEST, INNER, STEP};

/// Degrees between two points at which the magnetic latitude is worked out; between them it is even enough.
const NORTHWARD: usize = 5;
const EASTWARD: usize = 5;
const ROWS: usize = 180 / NORTHWARD + 1;
const COLUMNS: usize = 360 / EASTWARD;

/// The corrected magnetic latitude everywhere.
pub struct Field(Vec<f64>);

impl Field {
    pub fn new(year: f64) -> Field {
        let one = |i: usize| {
            // (at a pole itself every direction is the same one)
            let lat = ((i / COLUMNS * NORTHWARD) as f64 - 90.0).clamp(-89.9, 89.9);
            magnet::latitude(lat, (i % COLUMNS * EASTWARD) as f64 - 180.0, year)
        };
        Field((0..ROWS * COLUMNS).map(one).collect())
    }

    pub fn at(&self, lat: f64, lon: f64) -> f64 {
        let x = (lon + 180.0).rem_euclid(360.0) / EASTWARD as f64;
        let y = ((lat + 90.0) / NORTHWARD as f64).clamp(0.0, ROWS as f64 - 1.001);
        let (right, up) = (x.fract(), y.fract());
        let one = |dx: usize, dy: usize| self.0[(y as usize + dy) * COLUMNS + (x as usize + dx) % COLUMNS];
        let row = |dy| one(0, dy) * (1.0 - right) + one(1, dy) * right;
        row(0) * (1.0 - up) + row(1) * up
    }

    /// How strong the lights are likely to be there at this Kp, 0 to 1.
    pub fn lights(&self, lat: f64, lon: f64, kp: f64) -> f64 {
        let smooth = |from: f64, to: f64, v: f64| {
            let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let (here, edge) = (self.at(lat, lon).abs(), EDGE - STEP * kp);
        smooth(edge - 1.0, edge + 2.5, here) * (1.0 - smooth(INNER - 2.0, INNER + 4.0, here)) * (0.45 + 0.06 * kp)
    }

    /// The line up to which they can be seen low in the sky at this Kp, on the side of the northern lights or of the southern ones:
    /// a point for every third degree of longitude.
    pub fn line(&self, kp: f64, south: bool) -> Vec<(f64, f64)> {
        let wanted = EDGE - STEP * kp - FARTHEST;
        let sign = if south { -1.0 } else { 1.0 };
        let at = |lon: f64| {
            let mut last = self.at(0.0, lon) * sign;
            for step in 1..=180 {
                let lat = f64::from(step) / 2.0;
                let next = self.at(lat * sign, lon) * sign;
                if last < wanted && next >= wanted {
                    return Some((sign * (lat - 0.5 * (next - wanted) / (next - last)), lon));
                }
                last = next;
            }
            None
        };
        (0..=120).filter_map(|i| at(f64::from(i) * 3.0 - 180.0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reach::Place;

    #[test]
    fn the_line_is_where_a_place_begins_to_see_them() {
        let f = Field::new(2027.0);
        for (kp, south) in [(0.0, false), (5.0, false), (3.0, true)] {
            let line = f.line(kp, south);
            assert!(line.len() > 115, "{}", line.len());
            for (lat, lon) in line.iter().step_by(10) {
                let away = if south { 2.0 } else { -2.0 };
                assert!(Place::new(lat - away, *lon, 2027.0).by_kp(kp).is_some(), "{lat} {lon} at Kp {kp}");
                assert!(Place::new(lat + away, *lon, 2027.0).by_kp(kp).is_none(), "{lat} {lon} at Kp {kp}");
            }
        }
    }

    #[test]
    fn lights_in_the_ring_only() {
        let f = Field::new(2027.0);
        assert!(f.lights(69.65, 18.96, 2.0) > 0.4, "Tromsø");
        assert!(f.lights(48.14, 11.58, 2.0) < 0.01 && f.lights(48.14, 11.58, 9.0) < 0.2, "Munich");
        assert!(f.lights(85.0, -70.0, 2.0) < 0.05, "inside the ring");
        // between the points it is what the field's own lines say
        for (lat, lon) in [(52.3, 13.1), (61.7, -148.9), (-51.2, 127.7)] {
            assert!((f.at(lat, lon) - magnet::latitude(lat, lon, 2027.0)).abs() < 1.0, "{lat} {lon}");
        }
    }
}
