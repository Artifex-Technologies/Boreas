//! Boreas without its window: what NOAA says of the northern and southern lights, how dark and how clear the night is, and from these
//! the answer to one question: can they be seen from here tonight? Nothing here asks the internet: whoever uses it brings the texts
//! that the addresses in `space` and `clouds` answer with. Times are seconds since 1970, places are degrees.

pub mod chart;
pub mod cloudmap;
pub mod clouds;
pub mod coast;
pub mod magnet;
pub mod oval;
pub mod reach;
pub mod sky;
pub mod space;
pub mod time;
pub mod tonight;
pub mod weather;

/// A point `far` degrees along the globe from a place, in the direction `toward` (degrees from north over east).
pub fn along(lat: f64, lon: f64, toward: f64, far: f64) -> (f64, f64) {
    let (lat, toward, far) = (lat.to_radians(), toward.to_radians(), far.to_radians());
    let to = (lat.sin() * far.cos() + lat.cos() * far.sin() * toward.cos()).clamp(-1.0, 1.0).asin();
    let turn = (toward.sin() * far.sin() * lat.cos()).atan2(far.cos() - lat.sin() * to.sin());
    (to.to_degrees(), (lon + turn.to_degrees() + 540.0).rem_euclid(360.0) - 180.0)
}
