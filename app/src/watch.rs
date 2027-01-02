//! `boreas watch`, run by a timer every 20 minutes when somebody switched it on: one notification a night at most, when it is dark, the
//! sky is clear, and the lights are near enough. And the switch for it, which is the timer itself.

use crate::load::Get;
use crate::words::Style;
use boreas_core::clouds::{self, CLEAR};
use boreas_core::reach::Place;
use boreas_core::space::{self, Ovation};
use boreas_core::tonight::{tonight, Known};
use boreas_core::{sky, time};
use eframe::egui;
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc::{channel, Receiver};
use yggdrasil_weather::ask;

const TIMER: &str = "boreas-watch.timer";
/// The switch's name.
const NAME: &str = "Notify me when I might see the lights";

/// What to say, and when this night is over: until then nothing more is said.
#[derive(Debug, PartialEq)]
struct Told {
    title: &'static str,
    body: String,
    until: i64,
}

/// Asks only for what can still make a difference: nothing by day, and for the lights only under a clear sky.
fn look(lat: f64, lon: f64, style: Style, get: &Get, now: i64) -> Result<Option<Told>, String> {
    let Some((from, until)) = sky::night(lat, lon, now) else { return Ok(None) };
    if from > now {
        return Ok(None);
    }
    let place = Place::new(lat, lon, time::year(now));
    let clouds = clouds::parse(&get(&clouds::url(lat, lon, place.toward()))?)?;
    let above = clouds::at(&clouds, now).ok_or("Nobody knows the clouds of this hour")?;
    if above.here > CLEAR {
        return Ok(None);
    }
    let kp = get(space::KP_URL).and_then(|t| space::kp(&t));
    let map = get(space::OVATION_URL).and_then(|t| Ovation::parse(&t));
    if let (Err(e), Err(_)) = (&kp, &map) {
        return Err(e.clone());
    }
    let t = tonight(&place, Known { kp: kp.as_deref().ok(), map: map.as_ref().ok(), clouds: Some(&clouds) }, now);
    let open = t.hours.first().is_some_and(|h| h.reach.is_some() && h.cover.is_some_and(|c| c <= CLEAR));
    if !open {
        return Ok(None);
    }
    let moon = if t.moonlight() { " The moon is bright, so you'll only see strong lights." } else { "" };
    let title = if place.magnetic < 0.0 { "Southern lights" } else { "Northern lights" };
    Ok(Some(Told { title, body: t.sentence(&|t| style.clock(t)) + moon, until }))
}

pub fn run(now: i64) -> ExitCode {
    let fail = |why: &str| {
        eprintln!("boreas: {why}");
        ExitCode::from(1)
    };
    let kept = yggdrasil_conf::dirs::data().join("boreas").join("told-until");
    let told = std::fs::read_to_string(&kept).ok().and_then(|t| t.trim().parse::<i64>().ok());
    // (a clock that was wrong once must not keep it silent for good)
    if told.is_some_and(|t| (now..=now + 25 * 3600).contains(&t)) {
        return ExitCode::SUCCESS;
    }
    let place = match ask::load_config() {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };
    // the clouds are asked for once an hour, the lights each time
    let get = |url: &str| ask::get_cached(url, if url.contains("open-meteo") { now.rem_euclid(3600) as u64 } else { 600 });
    let style = Style { offset: crate::words::own_offset(now), h24: yggdrasil_conf::PanelConf::load().clock_24h, us: false };
    let told = match look(place.lat, place.lon, style, &get, now) {
        Ok(Some(t)) => t,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => return fail(&e),
    };
    let sent = Command::new("notify-send")
        .args(["-a", "Weather", "-i", "boreas", "-h", "string:desktop-entry:boreas", told.title, &told.body])
        .stdin(Stdio::null())
        .status();
    if !sent.is_ok_and(|s| s.success()) {
        return fail("the notification could not be sent");
    }
    let folder = kept.parent().map(std::fs::create_dir_all);
    if !matches!(folder, Some(Ok(()))) || std::fs::write(&kept, told.until.to_string()).is_err() {
        return fail("it could not be noted that this night was told");
    }
    ExitCode::SUCCESS
}

/// Reads the switch (None) or sets it, and says how it stands then. None: the timer is not installed.
pub type AskTimer = fn(Option<bool>) -> Option<bool>;

pub fn timer(set: Option<bool>) -> Option<bool> {
    let systemctl = |args: &[&str]| Command::new("systemctl").arg("--user").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output();
    if let Some(on) = set {
        let _ = systemctl(&[if on { "enable" } else { "disable" }, "--now", TIMER]);
    }
    match String::from_utf8_lossy(&systemctl(&["is-enabled", TIMER]).ok()?.stdout).trim() {
        "enabled" => Some(true),
        "disabled" => Some(false),
        _ => None,
    }
}

pub struct Switch {
    ask: AskTimer,
    on: Option<bool>,
    coming: Option<Receiver<Option<bool>>>,
    begun: bool,
}

impl Switch {
    pub fn new(ask: AskTimer) -> Switch {
        Switch { ask, on: None, coming: None, begun: false }
    }

    fn ask(&mut self, ctx: &egui::Context, set: Option<bool>) {
        let (tx, rx) = channel();
        let (ask, ctx) = (self.ask, ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(ask(set));
            ctx.request_repaint();
        });
        self.coming = Some(rx);
    }

    /// The row on the page; nothing where the timer is not installed.
    pub fn row(&mut self, ui: &mut egui::Ui, pal: &yggdrasil_ui::theme::Palette) {
        if !std::mem::replace(&mut self.begun, true) {
            self.ask(ui.ctx(), None);
        }
        if let Some(is) = self.coming.as_ref().and_then(|rx| rx.try_recv().ok()) {
            (self.on, self.coming) = (is, None);
        }
        let Some(mut on) = self.on else { return };
        ui.add_space(14.0);
        let changed = ui.horizontal(|ui| {
            // (a click while the last one is still being done would be lost)
            let s = ui.add_enabled_ui(self.coming.is_none(), |ui| yggdrasil_ui::widgets::switch(ui, pal, &mut on)).inner;
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(NAME);
                let how = "At most once a night, when it's dark and clear and the lights are close enough. Checks every 20 minutes.";
                ui.label(egui::RichText::new(how).size(13.0).color(pal.dim));
            });
            s.accessible_name(NAME).changed()
        });
        if changed.inner {
            self.on = Some(on);
            self.ask(ui.ctx(), Some(on));
        }
    }
}

#[cfg(test)]
impl Switch {
    pub fn is_on(&self) -> bool {
        self.on == Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load::recorded::{self, NOW};
    use std::sync::Mutex;

    const STYLE: Style = Style { offset: -6 * 3600, h24: true, us: false };

    /// Looks at this time from Winnipeg, with this much of the sky covered; also which services were asked.
    fn at(now: i64, cover: u8) -> (Result<Option<Told>, String>, usize) {
        let asked = Mutex::new(0);
        let get = |url: &str| {
            *asked.lock().unwrap() += 1;
            if url.contains("cloud_cover_low") {
                let list = |f: &dyn Fn(i64) -> String| (0..72).map(f).collect::<Vec<_>>().join(",");
                let (start, zero, low) = (NOW - NOW.rem_euclid(86_400), list(&|_| "0".into()), list(&|_| cover.to_string()));
                let time = list(&|h| (start + h * 3600).to_string());
                let hourly = format!(
                    r#"{{"hourly":{{"time":[{time}],"cloud_cover_low":[{low}],"cloud_cover_mid":[{zero}],"cloud_cover_high":[{zero}]}}}}"#
                );
                return Ok(format!("[{hourly},{hourly}]"));
            }
            recorded::get(url)
        };
        let r = look(49.9, -97.14, STYLE, &get, now);
        let n = *asked.lock().unwrap();
        (r, n)
    }

    #[test]
    fn only_in_a_dark_and_clear_hour() {
        let night = NOW - NOW.rem_euclid(86_400) + 86_400 + 7 * 3600;
        assert_eq!(at(NOW, 0), (Ok(None), 0), "by day nobody is asked");
        assert_eq!(at(night, 80), (Ok(None), 1), "under clouds nobody is asked for the lights");
        let (told, asked) = at(night, 0);
        let told = told.unwrap().unwrap();
        assert_eq!((told.title, asked), ("Northern lights", 3));
        assert!(told.body.starts_with("You could see the lights ") && told.body.contains(" now. The sky is clear."), "{}", told.body);
        assert!((night + 3600..night + 12 * 3600).contains(&told.until));
    }

    #[test]
    fn a_silent_service_is_an_error() {
        let night = NOW - NOW.rem_euclid(86_400) + 86_400 + 7 * 3600;
        assert!(look(49.9, -97.14, STYLE, &|_: &str| Err("nobody answers".into()), night).is_err());
    }
}
