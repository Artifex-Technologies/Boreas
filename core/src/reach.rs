//! Are the lights near enough, and where would they stand in the sky?

use crate::space::Ovation;
use crate::{along, magnet};

/// How high above the ground the middle of their curtain is, in Earth radii (200 km; they reach from 100 to 300 and more).
const HEIGHT: f64 = 200.0 / 6371.0;
/// From how far they can still be seen, in degrees along the globe: 1000 km with a free view, says NOAA.
pub(crate) const FARTHEST: f64 = 9.0;
/// From this value of OVATION's on there is something to see.
const SOME: f64 = 10.0;
/// The ring's outer edge in magnetic latitude at Kp 0, and how much nearer to the equator each step of Kp brings it (NOAA, "Tips on
/// Viewing the Aurora").
pub(crate) const EDGE: f64 = 66.0;
pub(crate) const STEP: f64 = 2.0;
/// The ring's inner edge in magnetic latitude, about. Whoever is farther in has the lights on the other side.
pub(crate) const INNER: f64 = 75.0;

/// Where the lights could stand, seen from a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// Above the horizon, in degrees.
    pub height: f64,
    /// Degrees from north over east.
    pub toward: f64,
}

impl Reach {
    pub fn overhead(&self) -> bool {
        self.height >= 50.0
    }

    pub fn low(&self) -> bool {
        self.height < 20.0
    }

    /// "overhead", "in the north", "low in the northwest"
    pub fn words(&self) -> String {
        const SIDES: [&str; 8] = ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"];
        let side = SIDES[(self.toward / 45.0).round() as usize % 8];
        match self {
            r if r.overhead() => "overhead".into(),
            r if r.low() => format!("low in the {side}"),
            _ => format!("in the {side}"),
        }
    }
}

/// How high something stands that is this far away along the globe, in degrees both.
fn height(far: f64) -> f64 {
    let far = far.to_radians();
    (far.cos() - 1.0 / (1.0 + HEIGHT)).atan2(far.sin()).to_degrees()
}

/// A place and what does not change there from hour to hour.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    pub lat: f64,
    pub lon: f64,
    /// Corrected magnetic latitude.
    pub magnetic: f64,
    toward_pole: f64,
}

impl Place {
    /// `year` as `time::year` has it.
    pub fn new(lat: f64, lon: f64, year: f64) -> Place {
        Place { lat, lon, magnetic: magnet::latitude(lat, lon, year), toward_pole: magnet::toward_pole(lat, lon, year) }
    }

    /// Where the lights are looked for from here: toward the ring.
    pub fn toward(&self) -> f64 {
        if self.magnetic.abs() > INNER {
            (self.toward_pole + 180.0) % 360.0
        } else {
            self.toward_pole
        }
    }

    /// By Kp: at 0 the ring's outer edge lies at 66 degrees of magnetic latitude, and two degrees farther from the pole for each step
    /// (NOAA, "Tips on Viewing the Aurora"). An average: a night can differ.
    pub fn by_kp(&self, kp: f64) -> Option<Reach> {
        let here = self.magnetic.abs();
        let gap = (EDGE - STEP * kp - here).max(here - INNER).max(0.0);
        (gap <= FARTHEST).then(|| Reach { height: height(gap), toward: self.toward() })
    }

    /// The least Kp, in the thirds that it is given in, from which on the lights come near enough. None: not at any.
    pub fn needs(&self) -> Option<f64> {
        (0..=27).map(|third| f64::from(third) / 3.0).find(|kp| self.by_kp(*kp).is_some())
    }

    /// By OVATION's map, for the time it is made for: the highest place in the sky where it has some.
    pub fn by_map(&self, map: &Ovation) -> Option<Reach> {
        let mut far = 0.0;
        while far <= FARTHEST {
            // toward the ring first, then beside it and behind
            for turn in [0.0, -45.0, 45.0, 180.0] {
                let toward = (self.toward() + turn).rem_euclid(360.0);
                let (lat, lon) = along(self.lat, self.lon, toward, far);
                if map.at(lat, lon) >= SOME {
                    return Some(Reach { height: height(far), toward });
                }
            }
            far += 0.5;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::tests::map;

    fn at(lat: f64, lon: f64) -> Place {
        Place::new(lat, lon, 2027.0)
    }

    #[test]
    fn how_high_they_stand() {
        assert!((height(0.0) - 90.0).abs() < 1e-9);
        assert!((55.0..70.0).contains(&height(1.0)), "110 km away: {}", height(1.0));
        assert!((5.0..8.0).contains(&height(9.0)), "1000 km away: {}", height(9.0));
    }

    #[test]
    fn by_kp() {
        // Tromsø lies under the ring on the calmest night, Winnipeg sees it low at 3 and has it overhead at 5
        assert!(at(69.65, 18.96).by_kp(0.0).unwrap().overhead());
        let winnipeg = at(49.90, -97.14);
        assert_eq!(winnipeg.by_kp(1.0).map(|r| r.words()), Some("low in the north".into()));
        assert!(winnipeg.by_kp(5.0).unwrap().overhead());
        // Munich needs a strong storm, Rome a severe one, Singapore none helps
        assert_eq!(at(48.14, 11.58).by_kp(5.0), None);
        assert!(at(48.14, 11.58).by_kp(7.0).unwrap().low());
        assert_eq!(at(1.35, 103.8).by_kp(9.0), None);
        // in the south toward the south, and from inside the ring away from the pole
        assert!(at(-42.88, 147.33).by_kp(5.0).unwrap().words().ends_with("in the south"));
        assert!((120.0..170.0).contains(&at(78.22, 15.65).by_kp(2.0).unwrap().toward), "from Svalbard they are in the south");
    }

    #[test]
    fn by_the_map() {
        let m = map();
        assert!(at(69.65, 18.96).by_map(&m).is_some());
        assert_eq!(at(1.35, 103.8).by_map(&m), None);
        assert_eq!(at(41.9, 12.5).by_map(&m), None);
        // where it says some overhead, that is what comes out
        let (lat, lon) = (-85..=85)
            .flat_map(|lat| (-180..180).map(move |lon| (f64::from(lat), f64::from(lon))))
            .max_by(|a, b| m.at(a.0, a.1).total_cmp(&m.at(b.0, b.1)))
            .unwrap();
        assert!(at(lat, lon).by_map(&m).unwrap().overhead());
    }

    #[test]
    fn words() {
        let r = |height: f64, toward: f64| Reach { height, toward }.words();
        assert_eq!(r(80.0, 10.0), "overhead");
        assert_eq!(r(30.0, 350.0), "in the north");
        assert_eq!(r(8.0, 338.0), "low in the north");
        assert_eq!(r(8.0, 200.0), "low in the south");
        assert_eq!(r(8.0, 315.0), "low in the northwest");
    }

    #[test]
    fn the_kp_that_a_place_needs() {
        let needs = |lat, lon| Place::new(lat, lon, 2027.0).needs();
        assert_eq!(needs(69.65, 18.96), Some(0.0), "Tromsø");
        // Munich is at 43 degrees: 66 - 2 Kp - 43 has to be 9 at the most
        let munich = needs(48.14, 11.58).unwrap();
        assert!((6.5..8.0).contains(&munich), "{munich}");
        assert_eq!(needs(0.0, 0.0), None);
    }
}
