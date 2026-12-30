//! The page Map: the lights, the clouds and the night over a piece of the globe, for this hour and the 24 after it. The colors are worked
//! out here for every second pixel, and only when something changes (coarser while it is being moved); the coasts are lines over them.

use crate::load::Loaded;
use crate::words::Style;
use boreas_core::chart::View;
use boreas_core::cloudmap::{Area, Clouds, Hour, CALLS, HOURS};
use boreas_core::coast::{self, Land};
use boreas_core::oval::Field;
use boreas_core::space::{self, Kp, Ovation};
use boreas_core::{sky, time};
use eframe::egui::{self, pos2, vec2, Align2, Color32, ColorImage, FontId, Key, Pos2, Rect, RichText, Sense, Shape, Stroke, TextureHandle};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, OnceLock};
use yggdrasil_ui::theme::{self, Palette};

/// Degrees from the middle to the upper edge.
const HALF: f64 = 12.0;
const CLOSEST: f64 = 4.0;
const WIDEST: f64 = 30.0;
/// Open-Meteo allows 5000 calls an hour and 10,000 a day: so many times an hour the clouds may be asked for, wherever the map is moved.
const ASKS: usize = 7;
/// A move of the map has ended when it is still for so long: only then are clouds asked for.
const STILL_S: f64 = 0.7;
/// While something moves, a picture has at most so many points; the fine one follows when it is still for so long.
const COARSE: f32 = 60_000.0;
const FINE_S: f64 = 0.15;
/// The map's own height at least; the page scrolls when the window is lower than that.
const LEAST: f32 = 240.0;

pub type AskClouds = fn(&str) -> Result<String, String>;

type Asked = (Area, Receiver<Result<Clouds, String>>);

pub struct Map {
    /// None: at the place.
    view: Option<View>,
    pub hour: usize,
    asking: AskClouds,
    clouds: Option<Arc<Clouds>>,
    coming: Option<Asked>,
    /// Why there are no clouds for what is shown.
    fault: Option<String>,
    /// When clouds were asked for (seconds since 1970), the last hour's.
    asked: Vec<i64>,
    moved: f64,
    /// When the view or the hour last changed.
    busy: f64,
    /// Clouds are wanted for a map that is not still yet.
    waiting: bool,
    drawn: Option<(Drawn, TextureHandle)>,
}

/// What the picture was made from: another one is needed when this changes.
#[derive(PartialEq, Clone, Copy)]
struct Drawn {
    view: View,
    size: [usize; 2],
    minute: i64,
    clouds: usize,
    lights: usize,
    dark: bool,
}

/// The magnetic latitudes of the globe: worked out once, on a thread of its own.
fn field(ctx: &egui::Context, now: i64) -> Option<&'static Field> {
    static FIELD: OnceLock<Field> = OnceLock::new();
    static BEGUN: OnceLock<()> = OnceLock::new();
    BEGUN.get_or_init(|| {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            FIELD.get_or_init(|| Field::new(time::year(now)));
            Land::get();
            ctx.request_repaint();
        });
    });
    FIELD.get()
}

/// The lights at a time: OVATION's map for the next hour, then the ring that belongs to Kp.
enum Lights<'a> {
    Map(&'a Ovation),
    Ring(&'a Field, f64),
    Unknown,
}

impl Lights<'_> {
    fn at(&self, lat: f64, lon: f64) -> f64 {
        match self {
            Lights::Map(m) => (m.at(lat, lon) / 45.0).min(1.0),
            Lights::Ring(f, kp) => f.lights(lat, lon, *kp),
            Lights::Unknown => 0.0,
        }
    }
}

impl Map {
    pub fn new(asking: AskClouds) -> Map {
        Map {
            view: None,
            hour: 0,
            asking,
            clouds: None,
            coming: None,
            fault: None,
            asked: vec![],
            moved: 0.0,
            busy: -1.0,
            waiting: false,
            drawn: None,
        }
    }

    /// Another place: the map goes there.
    pub fn home(&mut self) {
        self.view = None;
    }

    /// The place in the lower half and the sky toward the lights above it (or the other way round in the south).
    fn start(l: &Loaded) -> View {
        let toward = l.lights.place.toward().to_radians().cos();
        View { lat: (l.place.lat + 5.0 * toward).clamp(-90.0, 90.0), lon: l.place.lon, half: HALF }
    }

    fn keep_up(&mut self, ctx: &egui::Context, view: &View, wide: f64, now: i64) {
        if let Some((_, rx)) = &self.coming {
            if let Ok(got) = rx.try_recv() {
                self.coming = None;
                match got {
                    Ok(c) => (self.clouds, self.fault) = (Some(Arc::new(c)), None),
                    Err(e) => self.fault = Some(e),
                }
            }
        }
        // (when the service is silent an older answer comes, and is used for a while)
        let lately = self.asked.last().is_some_and(|t| now - t < 600);
        let good = self.clouds.as_ref().is_some_and(|c| c.area.shows(view) && (now - c.start < 3600 || lately));
        if good {
            (self.fault, self.waiting) = (None, false);
            return;
        }
        let still = ctx.input(|i| i.time) - self.moved;
        self.waiting = still < STILL_S;
        if self.waiting {
            return ctx.request_repaint_after_secs((STILL_S - still) as f32 + 0.01);
        }
        self.asked.retain(|t| now - t < 3600);
        let area = Area::of(view, wide);
        let tried = self.asked.last().is_some_and(|t| now - t < 60) && self.fault.is_some();
        if self.coming.is_some() || tried {
            return;
        }
        if self.asked.len() >= ASKS {
            self.fault = Some("The map has asked for clouds often enough for this hour.".into());
            return;
        }
        self.asked.push(now);
        let (tx, rx) = channel();
        let (asking, ctx) = (self.asking, ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(asking(&area.url()).and_then(|t| Clouds::parse(area, &t)));
            ctx.request_repaint();
        });
        self.coming = Some((area, rx));
    }

    pub fn page(&mut self, ui: &mut egui::Ui, pal: &Palette, l: &Loaded, told: &str, style: Style, now: i64) {
        let start = now - now.rem_euclid(3600);
        let time = if self.hour == 0 { now } else { start + self.hour as i64 * 3600 + 1800 };
        let high = (ui.clip_rect().bottom() - ui.cursor().top() - 128.0).max(LEAST);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::click_and_drag());
        let mut view = self.view.unwrap_or_else(|| Self::start(l));
        if let Some(v) = moved(&resp, rect, view) {
            (view, self.view) = (v, Some(v));
            self.moved = ui.input(|i| i.time);
        }
        self.keep_up(ui.ctx(), &view, f64::from(rect.width() / rect.height()), now);

        let kp = l.lights.kp.as_deref().ok().and_then(|k| space::kp_at(k, time));
        let field = field(ui.ctx(), now);
        let map = l.lights.map.as_ref().filter(|m| self.hour == 0 && m.fresh(now));
        let lights = match (map, field, kp) {
            (Some(m), _, _) => Lights::Map(m),
            (_, Some(f), Some(kp)) => Lights::Ring(f, kp),
            _ => Lights::Unknown,
        };
        let clouds = self.clouds.clone();
        let hour = clouds.as_ref().and_then(|c| c.hour(time));
        let clock = ui.input(|i| i.time);
        if self.drawn.as_ref().is_some_and(|(d, _)| d.view != view || d.minute != time / 300) {
            self.busy = clock;
        }
        let points = rect.width() * rect.height() / 4.0;
        let coarse = if clock - self.busy < FINE_S && points > COARSE {
            ui.ctx().request_repaint_after_secs(FINE_S as f32);
            (points / COARSE).sqrt()
        } else {
            1.0
        };
        let size = (rect.size() / (2.0 * coarse)).max(vec2(2.0, 2.0));
        // (what is loaded anew lies elsewhere in memory)
        let place = |some: Option<usize>| some.unwrap_or(0);
        let what = Drawn {
            view,
            size: [size.x as usize, size.y as usize],
            minute: time / 300,
            clouds: place(hour.and(clouds.as_ref()).map(|c| Arc::as_ptr(c) as usize)),
            lights: match lights {
                Lights::Map(m) => m.at as usize,
                Lights::Ring(_, kp) => (kp * 100.0) as usize + 1,
                Lights::Unknown => 0,
            },
            dark: theme::system_dark(),
        };
        if self.drawn.as_ref().is_none_or(|(d, _)| *d != what) {
            let image = picture(&what, time, &lights, hour);
            let texture = ui.ctx().load_texture("map", image, egui::TextureOptions::LINEAR);
            self.drawn = Some((what, texture));
        }
        if let Some((_, t)) = &self.drawn {
            ui.painter().image(t.id(), rect, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
        let point = |lat: f64, lon: f64| on(rect, &view, lat, lon);
        let p = ui.painter().with_clip_rect(rect);
        coasts(&p, rect, &view);
        if let (Some(f), Some(kp)) = (field, kp) {
            reach(&p, rect, &view, f, kp, l.lights.place.magnetic < 0.0);
        }
        let here = point(l.place.lat, l.place.lon);
        let white = Color32::from_rgb(244, 246, 252);
        p.circle(here, 5.0, pal.accent, Stroke::new(2.0, white));
        let name = l.place.name.split(',').next().unwrap_or_default();
        words(&p, here + vec2(10.0, 0.0), Align2::LEFT_CENTER, name, white);
        crate::round_off(ui, rect, pal);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Map of the lights, the clouds and the night"));
        ui.ctx().accesskit_node_builder(resp.id, |n| n.set_description(told));
        self.buttons(ui, pal, rect, view);

        self.hours(ui, pal, l, style, now, start);
        self.below(ui, pal, told, l.lights.kp.as_ref().map(|_| ()));
    }

    /// Closer, farther, and back to the place, in the corner of the map.
    fn buttons(&mut self, ui: &mut egui::Ui, pal: &Palette, rect: Rect, view: View) {
        let corner = Rect::from_min_size(rect.right_top() + vec2(-46.0, 10.0), vec2(36.0, 118.0));
        ui.painter().rect_filled(corner, 9.0, pal.bg.gamma_multiply(0.88));
        let mut b = ui.new_child(egui::UiBuilder::new().max_rect(corner.shrink(4.0)).layout(egui::Layout::top_down(egui::Align::Center)));
        for (sign, name, factor) in [("+", "Closer", 0.7), ("−", "Farther", 1.0 / 0.7)] {
            let button = egui::Button::new(RichText::new(sign).size(18.0)).frame(false).min_size(vec2(28.0, 30.0));
            if b.add(button).accessible_name(name).on_hover_text(name).clicked() {
                self.view = Some(View { half: (view.half * factor).clamp(CLOSEST, WIDEST), ..view });
                self.moved = ui.input(|i| i.time);
            }
        }
        let (r, home) = b.allocate_exact_size(vec2(28.0, 30.0), Sense::click());
        home.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Back to my place"));
        // (the sign of the place on the map)
        b.painter().circle(r.center(), 5.0, pal.accent, Stroke::new(2.0, pal.text));
        if home.on_hover_text("Back to my place").clicked() {
            self.home();
        }
    }

    /// The hours to choose from: a row in the colors of the sky at the place.
    fn hours(&mut self, ui: &mut egui::Ui, pal: &Palette, l: &Loaded, style: Style, now: i64, start: i64) {
        ui.add_space(8.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click_and_drag());
        let step = rect.width() / HOURS as f32;
        let under = resp.interact_pointer_pos().map(|p| (((p.x - rect.left()) / step).max(0.0) as usize).min(HOURS - 1));
        if let Some(i) = crate::arrows(&resp, self.hour, HOURS).or(under) {
            self.hour = i;
        }
        let at = |i: usize| start + i as i64 * 3600;
        let name = |i: usize| if i == 0 { "Now".into() } else { format!("{} {}", style.day(at(i), now), style.clock(at(i))) };
        crate::said_as_slider(&resp, "Hour of the map", &name(self.hour));
        let p = ui.painter();
        let white = Color32::from_rgb(240, 243, 250);
        let points: Vec<_> = (0..=HOURS * 2)
            .map(|k| {
                let (top, bottom) = crate::draw::sky(sky::sun(l.place.lat, l.place.lon, start + k as i64 * 1800), 0.0, pal);
                (rect.left() + k as f32 * step / 2.0, top, bottom)
            })
            .collect();
        crate::draw::band(p, rect, &points);
        let cell = |i: usize| Rect::from_min_size(pos2(rect.left() + i as f32 * step, rect.top()), vec2(step, rect.height()));
        let every = [2, 3, 6].into_iter().find(|n| step * *n as f32 >= 48.0).unwrap_or(6);
        for i in 0..HOURS {
            if i == self.hour || (i == 0 && self.hour > 1) || (i > 1 && style.hour(at(i)) % every == 0 && i.abs_diff(self.hour) > 1) {
                let text = if i == 0 { "Now".into() } else { style.short(at(i)) };
                p.text(cell(i).center(), Align2::CENTER_CENTER, text, FontId::proportional(12.5), white);
            }
        }
        p.rect_stroke(cell(self.hour).expand2(vec2(6.0, -3.0)), 6.0, Stroke::new(1.5, white), egui::StrokeKind::Inside);
        crate::round_off(ui, rect, pal);
    }

    fn below(&self, ui: &mut egui::Ui, pal: &Palette, told: &str, kp: Result<(), &String>) {
        ui.add_space(2.0);
        ui.label(RichText::new(told).size(15.0));
        ui.horizontal_wrapped(|ui| {
            let mut key = |color: Color32, name: &str| {
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                ui.painter().rect_filled(r.shrink(1.0), 3.0, color);
                ui.label(RichText::new(name).color(pal.dim));
                ui.add_space(8.0);
            };
            key(LIGHTS, "Lights");
            key(CLOUD, "Clouds");
            if kp.is_ok() {
                ui.label(RichText::new("Dashed: up to here they can be seen low in the sky").color(pal.dim));
            }
        });
        if let Err(why) = kp {
            ui.label(RichText::new(format!("No lights on the map: {why}")).color(pal.dim));
        }
        if let Some(why) = self.fault.as_ref() {
            ui.label(RichText::new(format!("No clouds for this part of the map: {why}")).color(pal.dim));
        } else if self.coming.is_some() {
            ui.label(RichText::new("Asking for the clouds…").color(pal.dim));
        }
    }
}

const LIGHTS: Color32 = Color32::from_rgb(104, 208, 154);
const CLOUD: Color32 = Color32::from_rgb(150, 158, 176);

/// What dragging, the wheel, two fingers and the keys make of the view.
fn moved(resp: &egui::Response, rect: Rect, view: View) -> Option<View> {
    let scale = 2.0 * view.half / f64::from(rect.height());
    let mut v = view;
    let mut by = |x: f64, y: f64| {
        if let Some((lat, lon)) = v.from(x, y) {
            // (a pole in the middle has no direction to go on in)
            (v.lat, v.lon) = (lat.clamp(-89.0, 89.0), lon);
        }
    };
    if resp.dragged() {
        let d = resp.drag_delta();
        by(-f64::from(d.x) * scale, f64::from(d.y) * scale);
    }
    let mut closer = 1.0;
    if resp.hovered() {
        let (wheel, pinch) = resp.ctx.input_mut(|i| (std::mem::take(&mut i.smooth_scroll_delta).y, i.zoom_delta()));
        closer *= f64::from(wheel / 260.0).exp() * f64::from(pinch);
    }
    if resp.has_focus() {
        let all = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        resp.ctx.memory_mut(|m| m.set_focus_lock_filter(resp.id, all));
        let n = |k: Key| resp.ctx.input(|i| i.num_presses(k)) as f64;
        let far = view.half / 5.0;
        let (x, y) = (n(Key::ArrowRight) - n(Key::ArrowLeft), n(Key::ArrowUp) - n(Key::ArrowDown));
        if (x, y) != (0.0, 0.0) {
            by(x * far, y * far);
        }
        closer *= 1.3f64.powf(n(Key::Plus) + n(Key::Equals) - n(Key::Minus));
    }
    v.half = (v.half / closer).clamp(CLOSEST, WIDEST);
    (v != view).then_some(v)
}

fn on(rect: Rect, view: &View, lat: f64, lon: f64) -> Pos2 {
    let (x, y) = view.to(lat, lon);
    let scale = f64::from(rect.height()) / (2.0 * view.half);
    rect.center() + vec2((x * scale) as f32, (-y * scale) as f32)
}

/// Land, sea, night, lights and clouds, point by point.
fn picture(d: &Drawn, t: i64, lights: &Lights, clouds: Option<Hour>) -> ColorImage {
    let [w, h] = d.size;
    let land = Land::get();
    let scale = 2.0 * d.view.half / h as f64;
    let part = |from: usize, rows: &mut [Color32]| {
        for (i, c) in rows.iter_mut().enumerate() {
            let (x, y) = ((i % w) as f64 + 0.5 - w as f64 / 2.0, h as f64 / 2.0 - ((from + i / w) as f64 + 0.5));
            *c = match d.view.from(x * scale, y * scale) {
                Some((lat, lon)) => {
                    let green = lights.at(lat, lon) as f32;
                    let cover = clouds.and_then(|c| c.at(lat, lon)).unwrap_or(0.0);
                    color(land.at(lat, lon), sky::sun(lat, lon, t) as f32, green, cover, d.dark)
                }
                None => Color32::BLACK,
            };
        }
    };
    let mut pixels = vec![Color32::BLACK; w * h];
    let rows = h.div_ceil(std::thread::available_parallelism().map_or(2, |n| n.get().min(8)));
    std::thread::scope(|s| {
        for (i, chunk) in pixels.chunks_mut(rows * w).enumerate() {
            let part = &part;
            s.spawn(move || part(i * rows, chunk));
        }
    });
    ColorImage::new([w, h], pixels)
}

fn color(land: f32, sun: f32, lights: f32, cover: f32, dark: bool) -> Color32 {
    let between = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    let (sea, ground) = ([17.0, 21.0, 38.0], [40.0, 44.0, 62.0]);
    let day = if dark { ([44.0, 66.0, 98.0], [84.0, 98.0, 108.0]) } else { ([70.0, 104.0, 146.0], [122.0, 138.0, 140.0]) };
    // dark at 12 degrees below the horizon, day at 6 above it
    let light = ((sun + 12.0) / 18.0).clamp(0.0, 1.0);
    let c = between(between(sea, ground, land), between(day.0, day.1, land), light);
    let green = [LIGHTS.r(), LIGHTS.g(), LIGHTS.b()].map(f32::from);
    // (daylight outshines them)
    let c = between(c, green, (lights * 0.8 * (1.0 - 0.85 * light)).clamp(0.0, 1.0));
    let cloud = [CLOUD.r(), CLOUD.g(), CLOUD.b()].map(|v| f32::from(v) * (0.55 + 0.4 * light));
    let c = between(c, cloud, 0.9 * cover.clamp(0.0, 1.0));
    Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8)
}

fn coasts(p: &egui::Painter, rect: Rect, view: &View) {
    let land = Land::get();
    let white = |a| Stroke::new(1.0, Color32::from_rgba_unmultiplied(214, 220, 234, a));
    for (lines, closed, stroke) in [(&land.borders, false, white(48)), (&land.outlines, true, white(90))] {
        for line in lines {
            let mut all: Vec<[f32; 2]> = vec![];
            for b in line.iter().chain(line.first().filter(|_| closed)) {
                // a long straight piece on the flat map is a bend on this one
                if let Some(a) = all.last().copied() {
                    let n = ((b[0] - a[0]).abs() / 2.0).ceil().max(1.0);
                    all.extend((1..n as usize).map(|k| [0, 1].map(|i| a[i] + (b[i] - a[i]) * k as f32 / n)));
                }
                all.push(*b);
            }
            outline(p, rect, view, &all, stroke);
        }
    }
}

/// The parts of a line that are on the map.
fn outline(p: &egui::Painter, rect: Rect, view: &View, points: &[[f32; 2]], stroke: Stroke) {
    let around = rect.expand(60.0);
    let mut part: Vec<Pos2> = vec![];
    let flush = |part: &mut Vec<Pos2>| {
        if part.len() > 1 {
            p.add(Shape::line(std::mem::take(part), stroke));
        }
        part.clear();
    };
    for (i, a) in points.iter().enumerate() {
        let at = on(rect, view, f64::from(a[1]), f64::from(a[0]));
        if !around.contains(at) || (i > 0 && !coast::is_coast(points[i - 1], *a)) {
            flush(&mut part);
        }
        // (points that would lie on one another are left out)
        if around.contains(at) && part.last().is_none_or(|l| l.distance(at) > 1.2) {
            part.push(at);
        }
    }
    flush(&mut part);
}

/// The line up to which the lights can be seen low in the sky.
fn reach(p: &egui::Painter, rect: Rect, view: &View, field: &Field, kp: f64, south: bool) {
    let points: Vec<Pos2> = field.line(kp, south).into_iter().map(|(lat, lon)| on(rect, view, lat, lon)).collect();
    let stroke = Stroke::new(1.5, LIGHTS);
    for w in points.windows(2) {
        // (the ends of the round lie at the far side of the globe)
        if rect.expand(200.0).contains(w[0]) && rect.expand(200.0).contains(w[1]) {
            p.extend(Shape::dashed_line(w, stroke, 7.0, 6.0));
        }
    }
}

/// Text with a shadow, for any ground.
fn words(p: &egui::Painter, at: Pos2, align: Align2, text: &str, color: Color32) {
    for d in [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0)] {
        p.text(at + d, align, text, FontId::proportional(14.0), Color32::from_black_alpha(150));
    }
    p.text(at, align, text, FontId::proportional(14.0), color);
}

/// What the map says of the place at an hour, in a sentence.
pub fn told(l: &Loaded, clouds: Option<f32>, t: i64, now: i64, first: bool, style: Style) -> String {
    let when = if first { "Now".into() } else { format!("{} {}", style.day(t, now), style.clock(t)) };
    let name = l.place.name.split(',').next().unwrap_or_default();
    if !sky::dark(l.place.lat, l.place.lon, t) {
        return format!("{when} at {name}: not dark enough.");
    }
    let place = &l.lights.place;
    let kp = l.lights.kp.as_deref().ok().and_then(|k: &[Kp]| space::kp_at(k, t));
    let reach = match l.lights.map.as_ref().filter(|m| first && m.fresh(now)) {
        Some(m) => Some(place.by_map(m)),
        None => kp.map(|k| place.by_kp(k)),
    };
    let lights = match reach {
        Some(Some(r)) => format!("the lights {}", r.words()),
        Some(None) => "the lights too far away".into(),
        None => "the lights not known".into(),
    };
    let sky = clouds.map_or(String::new(), |c| format!(", {:.0} % clouds", c * 100.0));
    format!("{when} at {name}: {lights}{sky}.")
}

impl Map {
    /// The sentence for the hour that is chosen.
    pub fn sentence(&self, l: &Loaded, now: i64, style: Style) -> String {
        let start = now - now.rem_euclid(3600);
        let t = if self.hour == 0 { now } else { start + self.hour as i64 * 3600 };
        let cover = self.clouds.as_ref().and_then(|c| c.hour(t)?.at(l.place.lat, l.place.lon));
        told(l, cover, t, now, self.hour == 0, style)
    }
}

#[cfg(test)]
impl Map {
    pub fn settled(&self) -> bool {
        self.coming.is_none() && (self.fault.is_some() || self.clouds.is_some() && !self.waiting)
    }

    pub fn at_home(&self) -> bool {
        self.view.is_none()
    }
}

/// Whether the hourly limit keeps within what Open-Meteo gives.
const _: () = assert!(ASKS * CALLS <= 1500);
