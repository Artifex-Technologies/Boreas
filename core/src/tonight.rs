//! Can I see them tonight? Three things have to come together: it is dark, the sky is clear, and the lights are near enough. The answer
//! is a sentence, with a reason for each of the three. It never says more than "could be": NOAA's numbers are averages.

use crate::clouds::{self, Cover, CLEAR, GAPS};
use crate::reach::{Place, Reach};
use crate::sky::{self, Moon};
use crate::space::{self, Kp, Ovation};

const HOUR: i64 = 3600;

/// What is known; None for what could not be had.
#[derive(Clone, Copy)]
pub struct Known<'a> {
    pub kp: Option<&'a [Kp]>,
    pub map: Option<&'a Ovation>,
    pub clouds: Option<&'a [Cover]>,
}

/// One hour of the night (the first and the last can be shorter).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hour {
    pub start: i64,
    pub end: i64,
    pub kp: Option<f64>,
    /// Where the lights could stand. None: too far away, or nothing is known (`told`).
    pub reach: Option<Reach>,
    /// Whether NOAA says anything about this hour.
    pub told: bool,
    /// How much of the sky before them is covered, in percent (before the whole sky, when they are too far away).
    pub cover: Option<f64>,
    pub moon: Moon,
}

impl Hour {
    fn open(&self, most: f64) -> bool {
        self.cover.is_some_and(|c| c <= most)
    }
}

/// How sure the sky is in the hours of an answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sky {
    Clear,
    Gaps,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    /// From and until when, and where they stand highest in that time.
    Could {
        from: i64,
        until: i64,
        reach: Reach,
        sky: Sky,
    },
    /// The sun does not go down far enough.
    NoNight,
    TooFar,
    Cloudy,
    /// Near enough in some hours and clear in others.
    NotTogether,
    /// NOAA said nothing about these hours.
    Unknown,
}

pub struct Tonight {
    now: i64,
    south: bool,
    /// From when until when it is dark.
    pub night: Option<(i64, i64)>,
    pub hours: Vec<Hour>,
    pub answer: Answer,
}

pub fn tonight(place: &Place, known: Known, now: i64) -> Tonight {
    let night = sky::night(place.lat, place.lon, now);
    let mut hours = Vec::new();
    if let Some((from, until)) = night {
        let mut start = from;
        while start < until {
            let end = until.min((start.div_euclid(HOUR) + 1) * HOUR);
            hours.push(hour(place, known, now, start, end));
            start = end;
        }
    }
    let answer = if night.is_none() { Answer::NoNight } else { answer(&hours) };
    Tonight { now, south: place.magnetic < 0.0, night, hours, answer }
}

fn hour(place: &Place, known: Known, now: i64, start: i64, end: i64) -> Hour {
    let middle = (start + end) / 2;
    let kp = known.kp.and_then(|k| space::kp_at(k, middle));
    // the map is made for the next hour, and knows more about it than Kp does
    let map = known.map.filter(|m| start < now + HOUR && m.fresh(now));
    let reach = match map {
        Some(m) => place.by_map(m),
        None => kp.and_then(|k| place.by_kp(k)),
    };
    let cover = known.clouds.and_then(|c| clouds::at(c, start)).map(|c| c.before(reach.is_none_or(|r| r.overhead())));
    Hour { start, end, kp, reach, told: map.is_some() || kp.is_some(), cover, moon: sky::moon(place.lat, place.lon, middle) }
}

fn answer(hours: &[Hour]) -> Answer {
    // the first hours in a row that are good enough
    let run = |sky: Sky, good: &dyn Fn(&Hour) -> bool| {
        let good = |h: &Hour| h.reach.is_some() && good(h);
        let first = hours.iter().position(good)?;
        let row = &hours[first..first + hours[first..].iter().take_while(|h| good(h)).count()];
        let reach = row.iter().filter_map(|h| h.reach).max_by(|a, b| a.height.total_cmp(&b.height))?;
        Some(Answer::Could { from: row[0].start, until: row[row.len() - 1].end, reach, sky })
    };
    if let Some(a) = run(Sky::Clear, &|h| h.open(CLEAR))
        .or_else(|| run(Sky::Gaps, &|h| h.open(GAPS)))
        .or_else(|| run(Sky::Unknown, &|h| h.cover.is_none()))
    {
        return a;
    }
    if hours.iter().all(|h| !h.told) {
        Answer::Unknown
    } else if hours.iter().all(|h| h.reach.is_none()) {
        Answer::TooFar
    } else if hours.iter().any(|h| h.open(GAPS)) {
        Answer::NotTogether
    } else {
        Answer::Cloudy
    }
}

/// One of the three things: whether it holds at some time tonight (None: not known), and a line about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Reason {
    pub holds: Option<bool>,
    pub text: String,
}

impl Tonight {
    /// The answer in a sentence. `clock` writes a time as the person reads it.
    pub fn sentence(&self, clock: &dyn Fn(i64) -> String) -> String {
        let pole = if self.south { "south" } else { "north" };
        match self.answer {
            Answer::Could { from, reach, sky, .. } => {
                let now = from <= self.now;
                let when = if now { "now".to_string() } else { format!("from {}", clock(from)) };
                let sky = match (sky, now) {
                    (Sky::Clear, true) => ". The sky is clear.",
                    (Sky::Clear, false) => ". The sky should be clear.",
                    (Sky::Gaps, _) => ", between clouds.",
                    (Sky::Unknown, _) => " if the sky is clear.",
                };
                format!("You could see the lights {} {when}{sky}", reach.words())
            }
            Answer::NoNight => "Not tonight. It doesn't get dark enough.".into(),
            Answer::TooFar => format!("Not tonight. The lights stay too far {pole}."),
            Answer::Cloudy => "Not tonight. It's too cloudy.".into(),
            Answer::NotTogether => "Not tonight. It's cloudy when the lights are close enough.".into(),
            Answer::Unknown => "There's no forecast for the lights right now.".into(),
        }
    }

    /// Dark, clear, near: in this order.
    pub fn reasons(&self, clock: &dyn Fn(i64) -> String) -> [Reason; 3] {
        let reason = |holds: Option<bool>, text: String| Reason { holds, text };
        // the hours for which something holds, as "from 21:00 to 02:00", the first row of them
        let span = |good: &dyn Fn(&Hour) -> bool| {
            let first = self.hours.iter().position(good)?;
            let last = first + self.hours[first..].iter().take_while(|h| good(h)).count() - 1;
            let whole = first == 0 && last + 1 == self.hours.len();
            Some(if whole {
                "all night".to_string()
            } else {
                format!("from {} to {}", clock(self.hours[first].start), clock(self.hours[last].end))
            })
        };
        let dark = match self.night {
            None => reason(Some(false), "The sun doesn't get low enough".into()),
            Some((from, until)) if until - from >= 24 * HOUR => reason(Some(true), "Dark for the next 24 hours".into()),
            Some((from, until)) if from <= self.now => reason(Some(true), format!("Dark until {}", clock(until))),
            Some((from, until)) => reason(Some(true), format!("Dark from {} to {}", clock(from), clock(until))),
        };
        let clear = if self.hours.iter().all(|h| h.cover.is_none()) {
            reason(None, "No cloud forecast".into())
        } else if let Some(s) = span(&|h| h.open(CLEAR)) {
            reason(Some(true), format!("Clear {s}"))
        } else if let Some(s) = span(&|h| h.open(GAPS)) {
            reason(Some(true), format!("Gaps in the clouds {s}"))
        } else {
            reason(Some(false), "Cloudy all night".into())
        };
        let near = if self.hours.iter().all(|h| !h.told) {
            reason(None, "No forecast for the lights".into())
        } else if let Some(s) = span(&|h| h.reach.is_some()) {
            reason(Some(true), format!("Lights close enough {s}"))
        } else {
            reason(Some(false), "Lights too far away all night".into())
        };
        [dark, clear, near]
    }

    /// Whether a bright moon is up in the hours of the answer: it drowns the fainter lights.
    pub fn moonlight(&self) -> bool {
        let Answer::Could { from, until, .. } = self.answer else { return false };
        let mut hours = self.hours.iter().filter(|h| (from..until).contains(&h.start)).peekable();
        hours.peek().is_some() && hours.all(|h| h.moon.bright())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::{parse, year};

    fn t(text: &str) -> i64 {
        parse(text).unwrap()
    }

    /// The clock of a place this many hours off Greenwich.
    fn clock(off: i64) -> impl Fn(i64) -> String {
        move |t| format!("{:02}:{:02}", (t + off * HOUR).rem_euclid(24 * HOUR) / HOUR, t.rem_euclid(HOUR) / 60)
    }

    fn kp(start: i64, steps: &[f64]) -> Vec<Kp> {
        steps.iter().enumerate().map(|(i, k)| Kp { start: start + i as i64 * 3 * HOUR, kp: *k, measured: false }).collect()
    }

    fn cover(start: i64, hours: &[(f64, f64)]) -> Vec<Cover> {
        hours.iter().enumerate().map(|(i, (h, t))| Cover { start: start + i as i64 * HOUR, here: *h, toward: *t }).collect()
    }

    const WINNIPEG: (f64, f64) = (49.90, -97.14);

    fn ask(at: (f64, f64), kp: Option<&[Kp]>, clouds: Option<&[Cover]>, now: i64) -> Tonight {
        tonight(&Place::new(at.0, at.1, year(now)), Known { kp, map: None, clouds }, now)
    }

    #[test]
    fn a_good_night() {
        let now = t("2026-12-30T18:00");
        let (k, c) = (kp(now, &[5.0; 9]), cover(now, &[(0.0, 0.0); 30]));
        let n = ask(WINNIPEG, Some(&k), Some(&c), now);
        // dark from 18:00 on, at six hours behind Greenwich
        let s = n.sentence(&clock(-6));
        assert!(s == "You could see the lights overhead from 18:00. The sky should be clear.", "{s}");
        let r = n.reasons(&clock(-6));
        assert!(r.iter().all(|r| r.holds == Some(true)));
        assert!(
            r[0].text.starts_with("Dark from 18:00 to 07:")
                && r[1].text == "Clear all night"
                && r[2].text == "Lights close enough all night",
            "{r:?}"
        );
        assert!(n.hours.windows(2).all(|w| w[0].end == w[1].start));
        // the same in the middle of the night
        let now = t("2026-12-31T04:10");
        let n = ask(WINNIPEG, Some(&k), Some(&c), now);
        assert_eq!(n.sentence(&clock(-6)), "You could see the lights overhead now. The sky is clear.");
        assert!(n.reasons(&clock(-6))[0].text.starts_with("Dark until 07:"));
    }

    #[test]
    fn what_is_missing_is_the_reason() {
        let now = t("2026-12-30T18:00");
        let (clear, cloudy) = (cover(now, &[(0.0, 0.0); 30]), cover(now, &[(100.0, 100.0); 30]));
        let (calm, storm) = (kp(now, &[0.0; 9]), kp(now, &[6.0; 9]));
        let say = |at, k: Option<&[Kp]>, c: Option<&[Cover]>| ask(at, k, c, now).sentence(&clock(0));
        let munich = (48.14, 11.58);
        assert_eq!(say(munich, Some(&calm), Some(&clear)), "Not tonight. The lights stay too far north.");
        assert_eq!(say(WINNIPEG, Some(&storm), Some(&cloudy)), "Not tonight. It's too cloudy.");
        assert_eq!(say(WINNIPEG, None, Some(&clear)), "There's no forecast for the lights right now.");
        assert!(say(WINNIPEG, Some(&storm), None).ends_with(" if the sky is clear."));
        let gaps = cover(now, &[(50.0, 50.0); 30]);
        assert!(say(WINNIPEG, Some(&storm), Some(&gaps)).ends_with(", between clouds."));
        // too far away counts before the clouds do: nobody has to hope for a gap
        assert_eq!(ask(munich, Some(&calm), Some(&cloudy), now).answer, Answer::TooFar);
        let r = ask(WINNIPEG, None, None, now).reasons(&clock(0));
        assert_eq!((r[1].holds, r[2].holds), (None, None));
    }

    #[test]
    fn near_in_one_half_of_the_night_and_clear_in_the_other() {
        let now = t("2026-12-31T00:00");
        // near from midnight there on (06:00), clear until then
        let k = kp(now, &[0.0, 0.0, 7.0, 7.0, 7.0]);
        let mut hours = [(0.0, 0.0); 24];
        hours[6..].fill((100.0, 100.0));
        let minneapolis = (44.98, -93.27);
        let n = ask(minneapolis, Some(&k), Some(&cover(now, &hours)), now);
        assert_eq!(n.answer, Answer::NotTogether);
        assert!(n.reasons(&clock(-6)).iter().all(|r| r.holds == Some(true)), "each of the three holds at some time");
        // and when it clears up again at 08:00
        hours[8..10].fill((10.0, 10.0));
        let n = ask(minneapolis, Some(&k), Some(&cover(now, &hours)), now);
        assert!(
            matches!(n.answer, Answer::Could { from, until, sky: Sky::Clear, .. } if (from, until) == (now + 8 * HOUR, now + 10 * HOUR))
        );
        assert!(n.sentence(&clock(-6)).contains("from 02:00"));
    }

    #[test]
    fn clouds_toward_the_lights_hide_those_that_stand_low() {
        let now = t("2026-12-31T04:00");
        let c = cover(now, &[(0.0, 100.0); 24]);
        assert_eq!(ask(WINNIPEG, Some(&kp(now, &[0.0; 9])), Some(&c), now).answer, Answer::Cloudy);
        assert!(matches!(ask(WINNIPEG, Some(&kp(now, &[6.0; 9])), Some(&c), now).answer, Answer::Could { sky: Sky::Clear, .. }));
    }

    #[test]
    fn a_polar_summer_a_polar_night_and_the_south() {
        let june = t("2026-06-21T12:00");
        let (k, c) = (kp(june, &[9.0; 9]), cover(june, &[(0.0, 0.0); 30]));
        let n = ask((69.65, 18.96), Some(&k), Some(&c), june);
        assert_eq!((n.answer, n.hours.len()), (Answer::NoNight, 0));
        assert_eq!(n.sentence(&clock(2)), "Not tonight. It doesn't get dark enough.");
        assert_eq!(n.reasons(&clock(2))[0].holds, Some(false));
        let hobart = (-42.88, 147.33);
        assert!(ask(hobart, Some(&k), Some(&c), june).sentence(&clock(10)).starts_with("You could see the lights overhead"));
        assert_eq!(
            ask(hobart, Some(&kp(june, &[0.0; 9])), Some(&c), june).sentence(&clock(10)),
            "Not tonight. The lights stay too far south."
        );
        let december = t("2026-12-21T12:00");
        let n = ask((80.0, 100.0), Some(&kp(december, &[2.0; 9])), None, december);
        assert_eq!(n.reasons(&clock(1))[0].text, "Dark for the next 24 hours");
        assert_eq!(n.sentence(&clock(1)).split(" now").next(), Some("You could see the lights overhead"));
    }

    #[test]
    fn the_map_speaks_for_the_next_hour_and_kp_after_it() {
        let m = crate::space::tests::map();
        // Tromsø, in the polar night: the map has them, Kp is not known until later
        let now = m.at - 40 * 60;
        let place = Place::new(69.65, 18.96, year(now));
        let known = Known { kp: None, map: Some(&m), clouds: None };
        let n = tonight(&place, known, now);
        assert!(n.hours[0].told && n.hours[0].reach.is_some());
        assert!(!n.hours[2].told && n.hours[2].reach.is_none());
        // a map of this morning says nothing
        assert_eq!(tonight(&place, known, now + 6 * HOUR).answer, Answer::Unknown);
    }

    #[test]
    fn the_moon() {
        // full on 24 December 2026, new on 9 December
        for (day, bright) in [("2026-12-24T06:00", true), ("2026-12-09T06:00", false)] {
            let now = t(day);
            let n = ask(WINNIPEG, Some(&kp(now, &[6.0])), Some(&cover(now, &[(0.0, 0.0); 3])), now);
            assert_eq!(n.moonlight(), bright, "{day}");
        }
    }
}
