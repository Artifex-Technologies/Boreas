//! A piece of the globe on a flat map: every distance and direction from its middle is right, also at a pole (the azimuthal
//! equidistant projection). Degrees along the globe, north up.

/// What a map shows: its middle, and how many degrees along the globe it reaches from there up and down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub lat: f64,
    pub lon: f64,
    pub half: f64,
}

impl View {
    /// Where a place lies: degrees to the right of the middle and above it.
    pub fn to(&self, lat: f64, lon: f64) -> (f64, f64) {
        let ((s0, c0), (s, c)) = (self.lat.to_radians().sin_cos(), lat.to_radians().sin_cos());
        let (sl, cl) = (lon - self.lon).to_radians().sin_cos();
        let (x, y, z) = (c * sl, c0 * s - s0 * c * cl, s0 * s + c0 * c * cl);
        let sine = x.hypot(y);
        let stretch = if sine < 1e-9 { 1.0 } else { sine.atan2(z) / sine };
        ((x * stretch).to_degrees(), (y * stretch).to_degrees())
    }

    /// The latitude and longitude there. None: beyond the other side of the globe.
    pub fn from(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let far = x.hypot(y);
        if far < 1e-9 {
            return Some((self.lat, self.lon));
        }
        if far > 180.0 {
            return None;
        }
        let ((s, c), (s0, c0)) = (far.to_radians().sin_cos(), self.lat.to_radians().sin_cos());
        let lat = (c * s0 + y / far * s * c0).clamp(-1.0, 1.0).asin();
        let lon = self.lon + (x / far * s).atan2(c0 * c - y / far * s0 * s).to_degrees();
        Some((lat.to_degrees(), (lon + 540.0).rem_euclid(360.0) - 180.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        for view in [
            View { lat: 56.0, lon: -97.0, half: 12.0 },
            View { lat: 90.0, lon: 0.0, half: 30.0 },
            View { lat: -80.0, lon: 179.0, half: 30.0 },
        ] {
            for (lat, lon) in [(49.9, -97.14), (69.65, 18.96), (-42.88, 147.33), (10.0, -179.5)] {
                let (x, y) = view.to(lat, lon);
                let (a, b) = view.from(x, y).unwrap();
                assert!((a - lat).abs() < 1e-6 && ((b - lon + 540.0).rem_euclid(360.0) - 180.0).abs() < 1e-6, "{view:?}: {a} {b}");
            }
            assert_eq!(view.to(view.lat, view.lon), (0.0, 0.0));
        }
    }

    #[test]
    fn distances_from_the_middle_are_right() {
        let v = View { lat: 60.0, lon: 10.0, half: 12.0 };
        let (x, y) = v.to(70.0, 10.0);
        assert!(x.abs() < 1e-9 && (y - 10.0).abs() < 1e-9);
        // over the pole and down the other side
        assert!((v.to(80.0, -170.0).1 - 40.0).abs() < 1e-9);
        assert_eq!(v.from(0.0, 181.0), None);
    }
}
