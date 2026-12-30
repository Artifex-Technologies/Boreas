//! How far a place is from the magnetic pole in the sense that matters for the lights: its corrected magnetic latitude.
//!
//! The lights lie in a ring around the magnetic pole, not the geographic one, and the ring follows the real field, which is not that of
//! a plain bar magnet: in Europe the difference is four to five degrees, as much as two steps of Kp. So the field line that starts above
//! the place is followed to where it crosses the equator of the magnet; how far out that is says which latitude it belongs to.
//!
//! The field is IGRF-14 (International Geomagnetic Reference Field, IAGA, 2024) for 2025 with its yearly change, good until 2030.

/// (g, h, yearly change of g, of h) in nanotesla, for n = 1.. and in each m = 0..=n; Schmidt's semi-normalised harmonics.
#[rustfmt::skip]
const FIELD: [(f64, f64, f64, f64); 104] = [
    // n = 1
    (-29350.0, 0.0, 12.6, 0.0), (-1410.3, 4545.5, 10.0, -21.5),
    // n = 2
    (-2556.2, 0.0, -11.2, 0.0), (2950.9, -3133.6, -5.3, -27.3), (1648.7, -814.2, -8.3, -11.1),
    // n = 3
    (1360.9, 0.0, -1.5, 0.0), (-2404.2, -56.9, -4.4, 3.8), (1243.8, 237.6, 0.4, -0.2), (453.4, -549.6, -15.6, -3.9),
    // n = 4
    (894.7, 0.0, -1.7, 0.0), (799.6, 278.6, -2.3, -1.3), (55.8, -134.0, -5.8, 4.1), (-281.1, 212.0, 5.4, 1.6),
    (12.0, -375.4, -6.8, -4.1),
    // n = 5
    (-232.9, 0.0, 0.6, 0.0), (369.0, 45.3, 1.3, -0.5), (187.2, 220.0, 0.0, 2.1), (-138.7, -122.9, 0.7, 0.5),
    (-141.9, 42.9, 2.3, 1.7), (20.9, 106.2, 1.0, 1.9),
    // n = 6
    (64.3, 0.0, -0.2, 0.0), (63.8, -18.4, -0.3, 0.3), (76.7, 16.8, 0.8, -1.6), (-115.7, 48.9, 1.2, -0.4),
    (-40.9, -59.8, -0.8, 0.8), (14.9, 10.9, 0.4, 0.7), (-60.8, 72.8, 0.9, 0.9),
    // n = 7
    (79.6, 0.0, -0.1, 0.0), (-76.9, -48.9, -0.1, 0.6), (-8.8, -14.4, -0.1, 0.5), (59.3, -1.0, 0.5, -0.7),
    (15.8, 23.5, -0.1, 0.0), (2.5, -7.4, -0.8, -0.9), (-11.2, -25.1, -0.8, 0.5), (14.3, -2.2, 0.9, -0.3),
    // n = 8
    (23.1, 0.0, -0.1, 0.0), (10.9, 7.2, 0.2, -0.3), (-17.5, -12.6, 0.0, 0.4), (2.0, 11.5, 0.4, -0.3),
    (-21.8, -9.7, -0.1, 0.4), (16.9, 12.7, 0.3, -0.5), (14.9, 0.7, 0.1, -0.6), (-16.8, -5.2, 0.0, 0.3),
    (1.0, 3.9, 0.3, 0.2),
    // n = 9
    (4.7, 0.0, 0.0, 0.0), (8.0, -24.8, 0.0, 0.0), (3.0, 12.1, 0.0, 0.0), (-0.2, 8.3, 0.0, 0.0),
    (-2.5, -3.4, 0.0, 0.0), (-13.1, -5.3, 0.0, 0.0), (2.4, 7.2, 0.0, 0.0), (8.6, -0.6, 0.0, 0.0),
    (-8.7, 0.8, 0.0, 0.0), (-12.8, 9.8, 0.0, 0.0),
    // n = 10
    (-1.3, 0.0, 0.0, 0.0), (-6.4, 3.3, 0.0, 0.0), (0.2, 0.1, 0.0, 0.0), (2.0, 2.5, 0.0, 0.0),
    (-1.0, 5.4, 0.0, 0.0), (-0.5, -9.0, 0.0, 0.0), (-0.9, 0.4, 0.0, 0.0), (1.5, -4.2, 0.0, 0.0),
    (0.9, -3.8, 0.0, 0.0), (-2.6, 0.9, 0.0, 0.0), (-3.9, -9.0, 0.0, 0.0),
    // n = 11
    (3.0, 0.0, 0.0, 0.0), (-1.4, 0.0, 0.0, 0.0), (-2.5, 2.8, 0.0, 0.0), (2.4, -0.6, 0.0, 0.0),
    (-0.6, 0.1, 0.0, 0.0), (0.0, 0.5, 0.0, 0.0), (-0.6, -0.3, 0.0, 0.0), (-0.1, -1.2, 0.0, 0.0),
    (1.1, -1.7, 0.0, 0.0), (-1.0, -2.9, 0.0, 0.0), (-0.1, -1.8, 0.0, 0.0), (2.6, -2.3, 0.0, 0.0),
    // n = 12
    (-2.0, 0.0, 0.0, 0.0), (-0.1, -1.2, 0.0, 0.0), (0.4, 0.6, 0.0, 0.0), (1.2, 1.0, 0.0, 0.0),
    (-1.2, -1.5, 0.0, 0.0), (0.6, 0.0, 0.0, 0.0), (0.5, 0.6, 0.0, 0.0), (0.5, -0.2, 0.0, 0.0),
    (-0.1, 0.8, 0.0, 0.0), (-0.5, 0.1, 0.0, 0.0), (-0.2, -0.9, 0.0, 0.0), (-1.2, 0.1, 0.0, 0.0),
    (-0.7, 0.2, 0.0, 0.0),
    // n = 13
    (0.2, 0.0, 0.0, 0.0), (-0.9, -0.9, 0.0, 0.0), (0.6, 0.7, 0.0, 0.0), (0.7, 1.2, 0.0, 0.0),
    (-0.2, -0.3, 0.0, 0.0), (0.5, -1.3, 0.0, 0.0), (0.1, -0.1, 0.0, 0.0), (0.7, 0.2, 0.0, 0.0),
    (0.0, -0.2, 0.0, 0.0), (0.3, 0.5, 0.0, 0.0), (0.2, 0.6, 0.0, 0.0), (0.4, -0.6, 0.0, 0.0),
    (-0.5, -0.3, 0.0, 0.0), (-0.4, -0.5, 0.0, 0.0),
];

const RADIUS_KM: f64 = 6371.2;
/// The lights' lower edge: where the published tables of magnetic latitudes start too.
const HEIGHT_KM: f64 = 100.0;
/// A field line that goes out farther than this (in Earth radii) belongs to the cap around the pole, inside the ring.
const FAR: f64 = 40.0;

/// The field at a point (`r` in Earth radii, the angle from the north pole, the longitude, in radians): outward, south, east.
fn field(year: f64, r: f64, polar: f64, lon: f64) -> [f64; 3] {
    let (s, c) = (polar.sin().max(1e-9), polar.cos());
    let since = year - 2025.0;
    // Schmidt's functions of this m and of the m before; `p` and its slope `d` for (n, m), made from the diagonal (m, m) on
    let mut b = [0.0; 3];
    let (mut diagonal, mut slope) = (1.0, 0.0);
    for m in 0..=13usize {
        if m > 0 {
            let k = if m == 1 { 1.0 } else { (1.0 - 1.0 / (2.0 * m as f64)).sqrt() };
            (diagonal, slope) = (k * s * diagonal, k * (s * slope + c * diagonal));
        }
        let (sin, cos) = (m as f64 * lon).sin_cos();
        let (mut p, mut d, mut p_before, mut d_before) = (diagonal, slope, 0.0, 0.0);
        for n in m..=13usize {
            if n > m {
                let (nf, mf) = (n as f64, m as f64);
                let (k, a) = ((nf * nf - mf * mf).sqrt(), 2.0 * nf - 1.0);
                let e = ((nf - 1.0) * (nf - 1.0) - mf * mf).sqrt();
                let next = (a * c * p - e * p_before) / k;
                let next_d = (a * (c * d - s * p) - e * d_before) / k;
                (p_before, d_before, p, d) = (p, d, next, next_d);
            }
            if n == 0 {
                continue;
            }
            let (g, h, dg, dh) = FIELD[n * (n + 1) / 2 - 1 + m];
            let (g, h) = (g + dg * since, h + dh * since);
            let fall = r.powi(-(n as i32) - 2);
            b[0] += (n as f64 + 1.0) * fall * (g * cos + h * sin) * p;
            b[1] -= fall * (g * cos + h * sin) * d;
            b[2] += m as f64 * fall * (g * sin - h * cos) * p / s;
        }
    }
    b
}

fn length(v: [f64; 3]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// The magnet's north end as a direction (its own axis, without what makes the field uneven).
fn axis(year: f64) -> [f64; 3] {
    let of = |i: usize| (FIELD[i].0 + FIELD[i].2 * (year - 2025.0), FIELD[i].1 + FIELD[i].3 * (year - 2025.0));
    let ((z, _), (x, y)) = (of(0), of(1));
    let v = [-x, -y, -z];
    v.map(|a| a / length(v))
}

fn point(lat: f64, lon: f64, r: f64) -> [f64; 3] {
    let (lat, lon) = (lat.to_radians(), lon.to_radians());
    [r * lat.cos() * lon.cos(), r * lat.cos() * lon.sin(), r * lat.sin()]
}

/// The direction of the field at a point (x, y, z in Earth radii), of length one.
fn direction(year: f64, at: [f64; 3]) -> [f64; 3] {
    let r = length(at);
    let (polar, lon) = ((at[2] / r).acos(), at[1].atan2(at[0]));
    let [out, south, east] = field(year, r, polar, lon);
    let ((st, ct), (sl, cl)) = (polar.sin_cos(), lon.sin_cos());
    let v = [out * st * cl + south * ct * cl - east * sl, out * st * sl + south * ct * sl + east * cl, out * ct - south * st];
    v.map(|a| a / length(v))
}

/// The corrected magnetic latitude in degrees, south of the magnet's equator below zero. `year` as 2026.99.
pub fn latitude(lat: f64, lon: f64, year: f64) -> f64 {
    // (what a map calls latitude is not the angle at the Earth's centre)
    let central = (0.993_305_62 * lat.to_radians().tan()).atan().to_degrees();
    let start = point(central.clamp(-89.9, 89.9), lon, 1.0 + HEIGHT_KM / RADIUS_KM);
    let axis = axis(year);
    let above = |p: [f64; 3]| p.iter().zip(axis).map(|(a, b)| a * b).sum::<f64>();
    let side = above(start).signum();
    // the field leaves the Earth in the south and comes back in the north: from the north it is followed backward
    let way = -side;
    let mut at = start;
    let far = loop {
        let r = length(at);
        if r > FAR {
            break FAR;
        }
        let step = way * 0.02 * r;
        let go = |from: [f64; 3], d: [f64; 3], s: f64| [from[0] + d[0] * s, from[1] + d[1] * s, from[2] + d[2] * s];
        // (Runge and Kutta's middle point: a step of a fiftieth of the distance is exact to a hundredth of a degree here)
        let half = go(at, direction(year, at), step / 2.0);
        let next = go(at, direction(year, half), step);
        if above(next) * side <= 0.0 {
            let share = above(at) / (above(at) - above(next));
            break length(at) + (length(next) - length(at)) * share;
        }
        // a line near the equator that comes down before it gets there: the magnet's own latitude is near enough
        if length(next) < 1.0 {
            return (above(start) / length(start)).asin().to_degrees();
        }
        at = next;
    };
    side * (1.0 / far.max(1.0)).sqrt().acos().to_degrees()
}

/// Which way the nearer end of the magnet lies from a place, in degrees from north over east: where to look.
pub fn toward_pole(lat: f64, lon: f64, year: f64) -> f64 {
    let a = axis(year);
    let side = if latitude(lat, lon, year) < 0.0 { -1.0 } else { 1.0 };
    let (plat, plon) = ((a[2] * side).asin(), (a[1] * side).atan2(a[0] * side));
    let (lat, lon) = (lat.to_radians(), lon.to_radians());
    let east = (plon - lon).sin() * plat.cos();
    let north = lat.cos() * plat.sin() - lat.sin() * plat.cos() * (plon - lon).cos();
    east.atan2(north).to_degrees().rem_euclid(360.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tromsø Geophysical Observatory's list of its stations (flux.phys.uit.no/map): corrected latitudes for 2022 at 100 km,
    /// worked out by NASA's Goddard Space Flight Center.
    const STATIONS: [(&str, f64, f64, f64); 12] = [
        ("Longyearbyen", 78.20, 15.83, 75.92),
        ("Hopen", 76.51, 25.01, 73.81),
        ("Nordkapp", 71.09, 25.79, 68.34),
        ("Jan Mayen", 70.90, -8.70, 70.16),
        ("Tromsø", 69.66, 18.94, 67.11),
        ("Røst", 67.53, 12.10, 65.16),
        ("Rørvik", 64.95, 10.99, 62.46),
        ("Dombås", 62.07, 9.11, 59.41),
        ("Harestua", 60.21, 10.75, 57.30),
        ("Karmøy", 59.21, 5.24, 56.38),
        ("Brorfelde", 55.63, 11.67, 52.15),
        ("Rømø", 55.17, 8.55, 51.67),
    ];

    #[test]
    fn as_nasa_has_it() {
        for (name, lat, lon, theirs) in STATIONS {
            let ours = latitude(lat, lon, 2022.0);
            assert!((ours - theirs).abs() < 0.35, "{name}: {ours:.2}, not {theirs}");
        }
    }

    #[test]
    fn both_halves_and_the_poles() {
        // Hobart sees the southern lights, Singapore none; the magnetic poles lie inside the ring
        assert!((-56.0..-52.0).contains(&latitude(-42.88, 147.33, 2027.0)));
        assert!(latitude(1.35, 103.8, 2027.0).abs() < 25.0);
        for (lat, lon) in [(90.0, 0.0), (85.0, 140.0), (-75.0, 120.0)] {
            assert!(latitude(lat, lon, 2027.0).abs() > 78.0, "{lat} {lon}");
        }
        for lat in (-90..=90).step_by(15) {
            for lon in (-180..180).step_by(30) {
                assert!(latitude(lat as f64, lon as f64, 2027.0).abs() <= 90.0);
            }
        }
    }

    #[test]
    fn where_to_look() {
        let near = |a: f64, b: f64| ((a - b + 540.0) % 360.0 - 180.0).abs() < 12.0;
        assert!(near(toward_pole(45.0, -72.0, 2027.0), 0.0), "from Quebec the magnet's end lies due north");
        assert!((335.0..360.0).contains(&toward_pole(60.0, 10.0, 2027.0)), "from Norway west of north");
        assert!((150.0..210.0).contains(&toward_pole(-43.0, 147.0, 2027.0)), "from Tasmania in the south");
    }
}
