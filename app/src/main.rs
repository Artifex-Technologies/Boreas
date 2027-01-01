//! Boreas: the weather, and whether the northern lights can be seen tonight. The place and the units are the top bar's (Settings >
//! Weather); so are the kept answers of the services, so both show the same numbers. Nothing runs while the window is closed.

mod aurora;
mod draw;
mod load;
mod map;
mod watch;
mod weather;
mod words;

use boreas_core::tonight::{tonight, Known, Tonight};
use eframe::egui::{self, vec2, Align, Color32, CornerRadius, EventFilter, Key, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind};
use load::Loaded;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;
use words::Style;
use yggdrasil_conf::PanelConf;
use yggdrasil_ui::theme::{self, Palette};
use yggdrasil_ui::winsize::Sizes;
use yggdrasil_ui::{chrome, focus};
use yggdrasil_weather::ask;
use yggdrasil_weather::timeutil::now_epoch;

const SIZES: Sizes = Sizes { usual: [900.0, 760.0], least: [400.0, 480.0] };
/// The services are asked again after so many seconds, as the top bar does it.
const AGAIN_S: i64 = 600;
const MOST_WIDE: f32 = 940.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Weather,
    Aurora,
    Map,
}

/// Asks everything; it runs on a thread of its own. `true`: no kept answers.
type Asking = fn(bool) -> Result<Loaded, String>;

struct Boreas {
    page: Page,
    asking: Asking,
    clock: fn() -> i64,
    loaded: Option<Loaded>,
    /// Why there is nothing: no place is known.
    fault: Option<String>,
    coming: Option<Receiver<Result<Loaded, String>>>,
    asked: i64,
    /// The answer for tonight, and the minute it was worked out in.
    tonight: Option<(i64, Tonight)>,
    hour: Option<i64>,
    night: Option<i64>,
    map: map::Map,
    alert: watch::Switch,
    h24: bool,
}

fn ask_for_real(fresh: bool) -> Result<Loaded, String> {
    #[cfg(debug_assertions)]
    if std::env::var_os("BOREAS_RECORDED").is_some() {
        return recorded(fresh);
    }
    let place = ask::load_config()?;
    let age = if fresh { 0 } else { ask::PANEL_CACHE_S };
    Ok(load::load(place, &ask::learned_weights(), &|url| load::fetch(url, age), now_epoch()))
}

/// The clouds of the map, kept until the next hour begins.
fn clouds_for_real(url: &str) -> Result<String, String> {
    #[cfg(debug_assertions)]
    if std::env::var_os("BOREAS_RECORDED").is_some() {
        return load::recorded::area(url);
    }
    load::fetch(url, clock().rem_euclid(3600) as u64)
}

fn timer_for_real(set: Option<bool>) -> Option<bool> {
    #[cfg(debug_assertions)]
    if std::env::var_os("BOREAS_RECORDED").is_some() {
        return Some(set == Some(true));
    }
    watch::timer(set)
}

/// What the services said on 2026-12-30: for tests, and for a debug build with BOREAS_RECORDED (pictures).
#[cfg(any(test, debug_assertions))]
fn recorded(_: bool) -> Result<Loaded, String> {
    let clear = std::env::var_os("BOREAS_RECORDED").is_some_and(|v| v == "clear");
    let get = if clear { load::recorded::get_clear } else { load::recorded::get };
    Ok(load::load(load::recorded::place(), &Default::default(), &get, load::recorded::NOW))
}

fn clock() -> i64 {
    #[cfg(debug_assertions)]
    if std::env::var_os("BOREAS_RECORDED").is_some() {
        return load::recorded::NOW;
    }
    now_epoch()
}

impl Boreas {
    fn new(page: Page, asking: Asking, clouds: map::AskClouds, timer: watch::AskTimer, clock: fn() -> i64) -> Boreas {
        let nothing = (None, None, None, None, None);
        let (loaded, fault, coming, tonight, hour) = nothing;
        Boreas {
            page,
            asking,
            clock,
            loaded,
            fault,
            coming,
            asked: 0,
            tonight,
            hour,
            night: None,
            map: map::Map::new(clouds),
            alert: watch::Switch::new(timer),
            h24: true,
        }
    }

    fn ask(&mut self, ctx: &egui::Context, fresh: bool) {
        let (tx, rx) = channel();
        let (asking, ctx) = (self.asking, ctx.clone());
        self.asked = (self.clock)();
        self.coming = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(asking(fresh));
            ctx.request_repaint();
        });
    }

    fn take(&mut self) {
        let Some(got) = self.coming.as_ref().and_then(|c| c.try_recv().ok()) else { return };
        self.coming = None;
        self.tonight = None;
        match got {
            // what was there stays when a later try brings no weather for the same place
            Ok(l) if l.weather.is_err() && self.loaded.as_ref().is_some_and(|o| o.weather.is_ok() && o.place == l.place) => {}
            Ok(l) => {
                if self.loaded.as_ref().is_some_and(|o| o.place != l.place) {
                    self.map.home();
                }
                (self.loaded, self.fault) = (Some(l), None);
            }
            Err(e) => (self.loaded, self.fault) = (None, Some(e)),
        }
    }

    /// Reads the settings and asks again, when it is time to.
    fn keep_up(&mut self, ctx: &egui::Context) {
        // (weather.json with the place and the units lies in the folder that this watches)
        let changed = theme::settings_changed(ctx, "boreas");
        if changed {
            self.h24 = PanelConf::load().clock_24h;
        }
        self.take();
        let now = (self.clock)();
        let pressed = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::F5) || i.consume_key(egui::Modifiers::CTRL, Key::R));
        if changed || pressed || (self.coming.is_none() && now - self.asked >= AGAIN_S) {
            self.ask(ctx, pressed);
        }
        if let Some(l) = self.loaded.as_ref().filter(|_| self.tonight.as_ref().is_none_or(|(minute, _)| *minute != now / 60)) {
            let l = &l.lights;
            let known = Known { kp: l.kp.as_deref().ok(), map: l.map.as_ref(), clouds: l.clouds.as_deref() };
            self.tonight = Some((now / 60, tonight(&l.place, known, now)));
        }
        // the next minute changes "now"
        ctx.request_repaint_after(Duration::from_secs((60 - now.rem_euclid(60)) as u64));
    }

    fn strip(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.horizontal(|ui| {
            chrome::strip_start(ui, pal);
            for (page, name) in [(Page::Weather, "Weather"), (Page::Aurora, "Aurora"), (Page::Map, "Map")] {
                if tab(ui, pal, name, self.page == page) {
                    self.page = page;
                }
            }
            if let Some(l) = &self.loaded {
                let room = ui.available_width() - chrome::end_width(ui) - 40.0;
                let name = l.place.name.split(',').next().unwrap_or_default().to_string();
                ui.add_space(8.0);
                if room > 90.0 && place(ui, pal, &name) {
                    settings();
                }
            }
            chrome::strip_end(ui, pal);
        });
    }

    fn body(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let Some(l) = &self.loaded else {
            ui.add_space(60.0);
            ui.vertical_centered(|ui| match &self.fault {
                Some(e) => {
                    ui.label(RichText::new("Couldn't find your location").size(20.0));
                    ui.label(RichText::new(words::sentence(e)).color(pal.dim));
                    ui.add_space(8.0);
                    if ui.button("Open Settings").clicked() {
                        settings();
                    }
                }
                None => {
                    ui.label(RichText::new("Loading the weather…").color(pal.dim));
                }
            });
            return;
        };
        let now = (self.clock)();
        let style = Style { offset: offset(l, now), h24: self.h24, us: l.place.units == "us" };
        match (self.page, &self.tonight) {
            (Page::Map, _) => {
                let told = self.map.sentence(l, now, style);
                self.map.page(ui, pal, l, &told, style, now);
            }
            (Page::Aurora, Some((_, t))) => aurora::page(ui, pal, l, t, style, now, &mut self.night, &mut self.alert),
            _ => weather::page(ui, pal, l, style, now, &mut self.hour),
        }
        ui.add_space(22.0);
        sources(ui, pal, self.page);
    }
}

/// How far the clock there is ahead of UTC: Open-Meteo says it; without its answer this computer's own.
fn offset(l: &Loaded, now: i64) -> i64 {
    l.weather.as_ref().map_or_else(|_| words::own_offset(now), |w| w.offset)
}

/// Settings, at the place and the units.
fn settings() {
    let _ = std::process::Command::new("yggdrasil-settings").arg("weather").spawn().map(|mut c| std::thread::spawn(move || c.wait()));
}

fn tab(ui: &mut egui::Ui, pal: &Palette, name: &str, on: bool) -> bool {
    let words = ui.painter().layout_no_wrap(name.into(), egui::FontId::proportional(14.0), if on { pal.text } else { pal.dim });
    let (rect, resp) = ui.allocate_exact_size(vec2(words.size().x + 26.0, 30.0), Sense::click());
    if on || resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(8), if on { pal.select } else { pal.hover });
    }
    ui.painter().galley(rect.center() - words.size() / 2.0, words, pal.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
    resp.clicked()
}

fn place(ui: &mut egui::Ui, pal: &Palette, name: &str) -> bool {
    let button = egui::Button::new(RichText::new(name).color(pal.dim)).frame(false).truncate();
    ui.add(button).on_hover_text("Change the location or units in Settings").clicked()
}

fn sources(ui: &mut egui::Ui, pal: &Palette, page: Page) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let dim = |t: &str| RichText::new(t).color(pal.dim).size(12.5);
        ui.label(dim(if page == Page::Weather { "Weather by" } else { "Clouds by" }));
        ui.hyperlink_to(dim("Open-Meteo.com").underline(), "https://open-meteo.com/");
        ui.label(dim("(CC BY 4.0),"));
        if page == Page::Weather {
            ui.label(dim("measured temperature by"));
            ui.hyperlink_to(dim("aviationweather.gov").underline(), "https://aviationweather.gov/");
        } else {
            ui.label(dim("lights, Kp, and solar wind by"));
            ui.hyperlink_to(dim("NOAA").underline(), "https://www.swpc.noaa.gov/");
        }
    });
}

pub(crate) fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(16.0).strong());
    ui.add_space(2.0);
}

pub(crate) fn nothing(ui: &mut egui::Ui, pal: &Palette, what: &str, why: &str) {
    ui.label(what);
    ui.label(RichText::new(format!("{} Press F5 to try again.", words::sentence(why))).color(pal.dim));
}

/// Names and what they are, in two columns.
pub(crate) fn facts(ui: &mut egui::Ui, pal: &Palette, id: &str, all: &[(&str, String)]) {
    egui::Grid::new(id).num_columns(2).spacing([14.0, 3.0]).show(ui, |ui| {
        for (name, value) in all {
            ui.label(RichText::new(*name).color(pal.dim));
            ui.label(value);
            ui.end_row();
        }
    });
}

/// The corners of what was drawn into `rect` become round: the window's own ground is laid over them.
pub(crate) fn round_off(ui: &egui::Ui, rect: Rect, pal: &Palette) {
    const R: f32 = 12.0;
    let p = ui.painter();
    p.rect_stroke(rect.expand(R / 2.0), CornerRadius::same((R * 1.5) as u8), Stroke::new(R, pal.bg), StrokeKind::Middle);
    if pal.high_contrast {
        p.rect_stroke(rect, CornerRadius::same(R as u8), Stroke::new(1.0, pal.border), StrokeKind::Inside);
    }
}

/// The arrow keys, Home and End along a row that has the keyboard: the one they go to.
pub(crate) fn arrows(resp: &egui::Response, at: usize, len: usize) -> Option<usize> {
    if !resp.has_focus() {
        return None;
    }
    let sideways = EventFilter { horizontal_arrows: true, ..Default::default() };
    resp.ctx.memory_mut(|m| m.set_focus_lock_filter(resp.id, sideways));
    let to = resp.ctx.input(|i| {
        let by = i.num_presses(Key::ArrowRight) as isize - i.num_presses(Key::ArrowLeft) as isize;
        match (i.key_pressed(Key::Home), i.key_pressed(Key::End)) {
            (true, _) => 0,
            (_, true) => len - 1,
            _ => at.saturating_add_signed(by).min(len - 1),
        }
    });
    (to != at).then_some(to)
}

pub(crate) fn said_as_slider(resp: &egui::Response, name: &str, value: &str) {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, name));
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        node.set_value(value);
        // (AT-SPI has only numbers for a slider's value; the words reach a screen reader as its description)
        node.set_description(value);
    });
}

impl eframe::App for Boreas {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        theme::apply_accessibility(&ctx);
        SIZES.keep(&ctx);
        chrome::resize_edges(&ctx);
        let (dark, accent) = (theme::system_dark(), theme::system_accent());
        theme::apply(&ctx, dark, accent);
        let pal = theme::palette_for(dark, accent);
        self.keep_up(&ctx);
        let ground = egui::Frame::new().fill(pal.bg).inner_margin(Margin { left: 20, right: 10, top: 6, bottom: 0 });
        egui::CentralPanel::default().frame(ground).show(ui, |ui| {
            self.strip(ui, &pal);
            ui.add_space(8.0);
            egui::ScrollArea::vertical().id_salt(self.page as u8).auto_shrink([false, false]).show(ui, |ui| {
                let wide = (ui.available_width() - 10.0).min(MOST_WIDE);
                ui.allocate_ui_with_layout(vec2(wide, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(wide);
                    self.body(ui, &pal);
                    ui.add_space(16.0);
                });
                focus::follow(ui);
            });
        });
        chrome::outline(&ctx, &pal);
        focus::ring(&ctx, &pal);
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        Color32::TRANSPARENT.to_normalized_gamma_f32()
    }
}

fn main() -> std::process::ExitCode {
    // (the timer's; no window)
    if std::env::args().nth(1).as_deref() == Some("watch") {
        return watch::run(clock());
    }
    // `boreas aurora` opens there (a notification's link)
    let page = match std::env::args().nth(1).as_deref() {
        Some("aurora") => Page::Aurora,
        Some("map") => Page::Map,
        _ => Page::Weather,
    };
    let window =
        egui::ViewportBuilder::default().with_title("Weather").with_app_id("boreas").with_decorations(false).with_transparent(true);
    let options = eframe::NativeOptions { viewport: SIZES.open(window), ..Default::default() };
    let done = yggdrasil_ui::drawing::run(
        "Weather",
        options,
        Box::new(move |cc| {
            yggdrasil_ui::fonts::install(&cc.egui_ctx);
            Ok(Box::new(Boreas::new(page, ask_for_real, clouds_for_real, timer_for_real, clock)))
        }),
    );
    if let Err(e) = &done {
        eprintln!("boreas: {e}");
    }
    std::process::ExitCode::from(u8::from(done.is_err()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use yggdrasil_ui::testing::Window;

    fn open(page: Page, asking: Asking, size: [f32; 2]) -> Window<Boreas> {
        let mut w = Window::open(
            Boreas::new(page, asking, load::recorded::area, |set| Some(set == Some(true)), || load::recorded::NOW),
            size.into(),
        );
        for _ in 0..500 {
            if w.app.loaded.is_some() || w.app.fault.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            w.rest();
        }
        w.rest();
        w
    }

    fn value(w: &Window<Boreas>, name: &str) -> String {
        w.node(name).value().unwrap_or_default().to_string()
    }

    fn says(w: &Window<Boreas>, part: &str) -> bool {
        w.nodes().any(|n| [n.label(), n.value()].into_iter().flatten().any(|t| t.contains(part)))
    }

    #[test]
    fn the_pages_at_every_size() {
        for size in [SIZES.usual, SIZES.least, [1500.0, 1000.0]] {
            let mut w = open(Page::Weather, recorded, size);
            w.all_named();
            assert!(says(&w, "Overcast") && says(&w, "Friday"), "{size:?}");
            w.tab_to("Aurora");
            w.press(Key::Enter);
            assert_eq!(w.app.page, Page::Aurora);
            w.all_named();
            assert!(says(&w, "Not tonight. It's too cloudy.") && says(&w, "Dark from") && says(&w, "Solar wind"), "{size:?}");
            w.tab_to("Map");
            w.press(Key::Enter);
            w.all_named();
            assert!(says(&w, "Now in Winnipeg: not dark enough"), "{size:?}");
        }
    }

    /// No line is cut off in the smallest window, with the longer clock and the longest reasons.
    #[test]
    fn every_line_fits_in_the_smallest_window() {
        let inside = |w: &Window<Boreas>| {
            for n in w.nodes().filter(|n| n.role() == egui::accesskit::Role::Label) {
                let right = n.bounds().map_or(0.0, |b| b.x1);
                assert!(right <= f64::from(SIZES.least[0]), "{right}: {:?}", n.value());
            }
        };
        let clear: Asking =
            |_| Ok(load::load(load::recorded::place(), &Default::default(), &load::recorded::get_clear, load::recorded::NOW));
        let silent: Asking =
            |_| Ok(load::load(load::recorded::place(), &Default::default(), &|_| Err("no answer".into()), load::recorded::NOW));
        for asking in [recorded as Asking, clear, silent] {
            for page in [Page::Weather, Page::Aurora, Page::Map] {
                let mut w = open(page, asking, SIZES.least);
                w.app.h24 = false;
                w.rest();
                inside(&w);
            }
        }
        // near and clear in some hours only, each time as long as it gets
        let mut w = open(Page::Aurora, clear, SIZES.least);
        w.app.h24 = false;
        let (minute, mut t) = w.app.tonight.take().unwrap();
        let last = t.hours.len() - 1;
        t.hours.iter_mut().enumerate().for_each(|(i, h)| {
            h.cover = Some(if i == last { 100.0 } else { 50.0 });
            h.reach = h.reach.filter(|_| i < last);
        });
        w.app.tonight = Some((minute, t));
        w.rest();
        assert!(says(&w, "Gaps in the clouds from ") && says(&w, "Lights close enough from "));
        inside(&w);
    }

    #[test]
    fn the_hours_with_the_keyboard() {
        let mut w = open(Page::Weather, recorded, SIZES.usual);
        w.tab_to("Hourly forecast");
        assert!(value(&w, "Hourly forecast").starts_with("Today 14:00"), "{}", value(&w, "Hourly forecast"));
        w.press(Key::ArrowRight);
        w.press(Key::ArrowRight);
        assert!(value(&w, "Hourly forecast").starts_with("Today 16:00"));
        w.press(Key::End);
        assert!(value(&w, "Hourly forecast").starts_with("Friday 01:00"), "{}", value(&w, "Hourly forecast"));
        let mut w = open(Page::Aurora, recorded, SIZES.usual);
        w.tab_to("Tonight, hour by hour");
        w.press(Key::Home);
        let first = value(&w, "Tonight, hour by hour");
        w.press(Key::ArrowRight);
        assert_ne!(value(&w, "Tonight, hour by hour"), first);
    }

    /// Until the clouds of the map are there, or the reason why not.
    fn clouds(w: &mut Window<Boreas>) {
        for _ in 0..500 {
            if w.app.map.settled() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            w.rest();
        }
        w.rest();
    }

    #[test]
    fn the_map_hour_by_hour_and_moved() {
        use boreas_core::cloudmap::CALLS;
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        let mut w = open(Page::Map, recorded, SIZES.usual);
        w.app.map = map::Map::new(|url| {
            ASKED.fetch_add(1, Ordering::Relaxed);
            assert_eq!(url.matches(',').count(), 2 * CALLS);
            load::recorded::area(url)
        });
        clouds(&mut w);
        assert_eq!(ASKED.load(Ordering::Relaxed), 1);
        w.tab_to("Time on the map");
        assert_eq!(value(&w, "Time on the map"), "Now");
        (0..12).for_each(|_| w.press(Key::ArrowRight));
        assert_eq!(value(&w, "Time on the map"), "Tomorrow 02:00");
        assert!(says(&w, "Tomorrow 02:00 in Winnipeg: lights ") && says(&w, "% cloud cover."));
        // a small move needs no new clouds, a large one does; and back
        w.tab_to("Map of the lights, clouds, and night");
        w.press(Key::ArrowUp);
        clouds(&mut w);
        assert_eq!(ASKED.load(Ordering::Relaxed), 1);
        (0..4).for_each(|_| w.press(Key::ArrowUp));
        clouds(&mut w);
        assert_eq!(ASKED.load(Ordering::Relaxed), 2);
        // however far it goes, only so often
        for _ in 0..12 {
            (0..4).for_each(|_| w.press(Key::ArrowRight));
            clouds(&mut w);
        }
        assert_eq!(ASKED.load(Ordering::Relaxed), 7);
        assert!(says(&w, "only a few times an hour"));
        w.tab_to("Back to your location");
        w.press(Key::Enter);
        assert!(w.app.map.at_home());
        // an answer from an earlier hour (the service is silent) is used, and not asked for again at once
        static LATE: AtomicUsize = AtomicUsize::new(0);
        w.app.map = map::Map::new(|_| {
            LATE.fetch_add(1, Ordering::Relaxed);
            Ok(boreas_core::cloudmap::made_up(load::recorded::NOW - 3 * 3600, &|_, _| 40))
        });
        clouds(&mut w);
        (0..20).for_each(|_| w.rest());
        assert!(LATE.load(Ordering::Relaxed) == 1 && !says(&w, "Couldn't load the clouds"));
    }

    #[test]
    fn the_switch_for_the_notification() {
        const NAME: &str = "Notify me when I might see the lights";
        let mut w = open(Page::Aurora, recorded, SIZES.usual);
        for _ in 0..200 {
            if says(&w, NAME) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            w.rest();
        }
        w.tab_to(NAME);
        assert!(!w.app.alert.is_on());
        w.press(Key::Space);
        assert!(w.app.alert.is_on());
        // where the timer is not installed there is no switch
        w.app.alert = watch::Switch::new(|_| None);
        w.rest();
        std::thread::sleep(Duration::from_millis(50));
        w.rest();
        assert!(!says(&w, NAME));
    }

    #[test]
    fn a_night_that_opens() {
        let clear: Asking = |_| {
            let r = load::recorded::place();
            Ok(load::load(r, &Default::default(), &load::recorded::get_clear, load::recorded::NOW))
        };
        let w = open(Page::Aurora, clear, SIZES.usual);
        assert!(says(&w, "You could see the lights overhead from 01:00. The sky should be clear."));
        assert!(value(&w, "Tonight, hour by hour").starts_with("Tomorrow 01:00"), "{}", value(&w, "Tonight, hour by hour"));
    }

    #[test]
    fn without_a_place_and_without_an_answer() {
        let w = open(Page::Weather, |_| Err("no location: the time zone isn't set".into()), SIZES.usual);
        assert!(says(&w, "Couldn't find your location") && says(&w, "No location: the time zone isn't set.") && says(&w, "Open Settings"));
        let silent: Asking = |_| {
            let nobody = |_: &str| Err("nobody answers".to_string());
            Ok(load::load(load::recorded::place(), &Default::default(), &nobody, load::recorded::NOW))
        };
        for page in [Page::Weather, Page::Aurora, Page::Map] {
            let w = open(page, silent, SIZES.least);
            assert!(says(&w, "Nobody answers.") && (page == Page::Map || says(&w, "Nobody answers. Press F5")), "{page:?}");
        }
    }
}
