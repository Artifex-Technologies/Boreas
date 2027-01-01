//! The page Aurora: can they be seen tonight, where to look, and why. The picture shows the sky toward the pole as it stands over the
//! horizon: the lights as high as they would stand, and the clouds before them.

use crate::draw;
use crate::load::{Lights, Loaded};
use crate::watch::Switch;
use crate::words::{side, Style};
use boreas_core::reach::Reach;
use boreas_core::sky;
use boreas_core::space::Kp;
use boreas_core::tonight::{Answer, Hour, Tonight};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Mesh, Painter, Rect, RichText, Sense, Shape, Stroke};
use yggdrasil_ui::theme::Palette;

const PICTURE: f32 = 250.0;
const KP_STEP_S: i64 = 3 * 3600;
/// The color of the lights on the night sky.
const GREEN: Color32 = Color32::from_rgb(116, 214, 164);

/// The same on the window's own ground, muted.
fn green(pal: &Palette) -> Color32 {
    if pal.high_contrast {
        pal.green
    } else {
        draw::mix(pal.green, pal.bg, 0.28)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn page(
    ui: &mut egui::Ui,
    pal: &Palette,
    all: &Loaded,
    t: &Tonight,
    style: Style,
    now: i64,
    picked: &mut Option<i64>,
    alert: &mut Switch,
) {
    let lights = &all.lights;
    let clock = |t: i64| style.clock(t);
    // the hour that was picked, else the best one of the answer, else the first
    let best = match t.answer {
        Answer::Could { from, .. } => t.hours.iter().position(|h| h.start == from),
        _ => None,
    };
    let kept = picked.and_then(|p| t.hours.iter().position(|h| h.start == p));
    let at = kept.or(best).unwrap_or(0);
    picture(ui, pal, lights, t, t.hours.get(at), style, now);
    ui.add_space(12.0);
    for r in t.reasons(&clock) {
        reason(ui, pal, r.holds, &r.text);
    }
    if t.moonlight() {
        ui.label(RichText::new("The moon is bright, so you'll only see strong lights.").color(pal.dim));
    }
    alert.row(ui, pal);
    if !t.hours.is_empty() {
        ui.add_space(16.0);
        crate::heading(ui, "Tonight");
        hours(ui, pal, &t.hours, at, style, now, picked);
    }
    ui.add_space(18.0);
    crate::heading(ui, "Kp index: how far the lights reach");
    match &lights.kp {
        Ok(k) => kp(ui, pal, k, lights.place.needs(), style, now),
        Err(e) => crate::nothing(ui, pal, "Couldn't load the Kp index", e),
    }
    ui.add_space(18.0);
    crate::heading(ui, "Solar wind");
    match &lights.wind {
        Some(w) => {
            ui.label(w.means());
            let (n, toward) = (w.north.abs(), if w.north < 0.0 { "south" } else { "north" });
            let line = format!("{:.0} km/s. Magnetic field: {:.0} nT, with {n:.0} nT pointing {toward}.", w.speed, w.field);
            ui.label(RichText::new(line).color(pal.dim));
        }
        None => {
            ui.label(RichText::new("Not available right now.").color(pal.dim));
        }
    }
}

/// How high up the picture something stands: the horizon at the bottom, overhead near the top. The lower half of the sky has more
/// room, because that is where one has to look closely.
fn up(sky: Rect, height: f64) -> f32 {
    sky.bottom() - (height.clamp(0.0, 90.0) / 90.0).powf(0.7) as f32 * sky.height()
}

fn picture(ui: &mut egui::Ui, pal: &Palette, l: &Lights, t: &Tonight, hour: Option<&Hour>, style: Style, now: i64) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), PICTURE), Sense::hover());
    let sentence = t.sentence(&|t| style.clock(t));
    let toward = hour.and_then(|h| h.reach).map_or(l.place.toward(), |r| r.toward);
    let when = hour.map(|h| format!("{} {}: {}", style.day(h.start, now), style.clock(h.start), lights(h.reach, h.told)));
    resp.widget_info(|| {
        let more = when.as_ref().map_or(String::new(), |w| format!(" {w}"));
        egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{sentence}{more}"))
    });
    let p = ui.painter().with_clip_rect(rect);
    let white = Color32::from_rgb(240, 243, 250);
    let sun = sky::sun(l.place.lat, l.place.lon, hour.map_or(now, |h| (h.start + h.end) / 2));
    let (top, bottom) = draw::sky(sun, 0.0, pal);
    draw::band(&p, rect, &[(rect.left(), top, bottom), (rect.right(), top, bottom)]);

    let open = Rect::from_min_max(pos2(rect.left(), rect.top() + 14.0), pos2(rect.right(), rect.bottom() - 40.0));
    if let Some(r) = hour.and_then(|h| h.reach) {
        curtain(&p, open, r.height, toward);
    }
    if let Some(c) = hour.and_then(|h| h.cover) {
        clouds(&p, rect, c as f32 / 100.0);
    }
    ground(&p, rect, open.bottom());
    for (degrees, name) in [(0.0, "0°"), (30.0, "30°"), (60.0, "60°")] {
        let (x, y) = (rect.right() - 14.0, up(open, degrees));
        let faint = white.gamma_multiply(0.7);
        p.line_segment([pos2(x - 34.0, y), pos2(x - 26.0, y)], Stroke::new(1.0, faint));
        p.text(pos2(x, y), Align2::RIGHT_CENTER, name, FontId::proportional(12.0), faint);
    }
    let name = side(toward);
    let name = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
    p.text(pos2(rect.center().x, rect.bottom() - 15.0), Align2::CENTER_CENTER, name, FontId::proportional(13.0), white);

    let big = FontId::proportional(if rect.width() < 560.0 { 19.0 } else { 25.0 });
    let words = p.layout(sentence, big, white, (rect.width() - 40.0).min(620.0));
    let low = rect.top() + 18.0 + words.size().y;
    // (a little darkness behind the words, for when the lights stand right there)
    let behind = Rect::from_min_size(rect.min, vec2(rect.width(), words.size().y + 72.0));
    let dark = Color32::from_black_alpha(if pal.high_contrast { 230 } else { 150 });
    draw::band(&p, behind, &[(rect.left(), dark, Color32::TRANSPARENT), (rect.right(), dark, Color32::TRANSPARENT)]);
    p.galley(pos2(rect.left() + 20.0, rect.top() + 14.0), words, white);
    if let Some(w) = when {
        p.text(pos2(rect.left() + 20.0, low), Align2::LEFT_TOP, w, FontId::proportional(13.5), white.gamma_multiply(0.85));
    }
    crate::round_off(ui, rect, pal);
}

/// The lights: rays that rise from a bow and fade upward, its middle as high as they stand.
fn curtain(p: &Painter, sky: Rect, height: f64, toward: f64) {
    const RAYS: usize = 160;
    let mut m = Mesh::default();
    let foot = up(sky, height);
    for i in 0..=RAYS {
        let x = i as f32 / RAYS as f32;
        // always the same rays for a direction, and no two neighbors alike
        let wave = |f: f32| (x * f + toward as f32).sin();
        let ray = 0.62 + 0.2 * wave(23.0) + 0.12 * wave(57.0) + 0.06 * wave(131.0);
        // (a hair below 0 at the end, which has no root)
        let bow = (std::f32::consts::PI * x).sin().max(0.0);
        let edge = bow.powf(0.6);
        // the bow sinks toward both sides
        let y = foot + (1.0 - bow) * (sky.bottom() - foot) * 0.55 + 5.0 * wave(9.0);
        let tall = (34.0 + 46.0 * ray) * (0.6 + 0.4 * edge);
        let at = sky.left() + x * sky.width();
        let light = |share: f32| GREEN.gamma_multiply(share * ray * edge);
        m.colored_vertex(pos2(at, y - tall), light(0.0));
        m.colored_vertex(pos2(at, y - tall * 0.25), light(0.5));
        m.colored_vertex(pos2(at, y), light(0.85));
        m.colored_vertex(pos2(at, y + 12.0), light(0.0));
    }
    for i in 0..RAYS as u32 {
        for k in 0..3 {
            let (a, b) = (4 * i + k, 4 * (i + 1) + k);
            m.add_triangle(a, a + 1, b);
            m.add_triangle(a + 1, b, b + 1);
        }
    }
    p.add(Shape::mesh(m));
}

/// Clouds before the sky: as much of it as is covered, with gaps in the rest.
fn clouds(p: &Painter, rect: Rect, cover: f32) {
    const ACROSS: u32 = 90;
    const DOWN: u32 = 26;
    let mut m = Mesh::default();
    for k in 0..=DOWN {
        for i in 0..=ACROSS {
            let (x, y) = (i as f32 / ACROSS as f32, k as f32 / DOWN as f32);
            // long, flat shapes: slow across, quicker downward
            let wave = |a: f32, b: f32, c: f32| (x * a + y * b + c + 1.3 * (x * 5.0 - y * 4.0).sin()).sin();
            let height = 0.5 + 0.24 * wave(6.0, 11.0, 0.4) + 0.16 * wave(13.0, -19.0, 2.1) + 0.1 * wave(27.0, 31.0, 4.0);
            let thick = ((height - (1.0 - cover) * 1.15 + 0.12) / 0.24).clamp(0.0, 1.0);
            let color = draw::mix(Color32::from_rgb(38, 44, 60), Color32::from_rgb(70, 77, 94), height);
            m.colored_vertex(rect.lerp_inside(vec2(x, y)), color.gamma_multiply(0.9 * thick));
        }
    }
    for k in 0..DOWN {
        for i in 0..ACROSS {
            let a = k * (ACROSS + 1) + i;
            let b = a + ACROSS + 1;
            m.add_triangle(a, a + 1, b);
            m.add_triangle(a + 1, b, b + 1);
        }
    }
    p.add(Shape::mesh(m));
}

/// Low hills before the sky.
fn ground(p: &Painter, rect: Rect, horizon: f32) {
    let points: Vec<_> = (0..=60)
        .map(|i| {
            let x = i as f32 / 60.0;
            let hill = 4.0 * (x * 9.0 + 1.0).sin() + 2.5 * (x * 23.0).sin();
            (rect.left() + x * rect.width(), horizon - 3.0 - hill)
        })
        .collect();
    let mut m = Mesh::default();
    for (x, y) in &points {
        m.colored_vertex(pos2(*x, *y), Color32::from_rgb(7, 9, 16));
        m.colored_vertex(pos2(*x, rect.bottom()), Color32::from_rgb(7, 9, 16));
    }
    for i in 1..points.len() as u32 {
        m.add_triangle(2 * i - 2, 2 * i - 1, 2 * i);
        m.add_triangle(2 * i - 1, 2 * i, 2 * i + 1);
    }
    p.add(Shape::mesh(m));
}

/// One of the three: a tick, a cross, or a ring for what is not known, and its line.
fn reason(ui: &mut egui::Ui, pal: &Palette, holds: Option<bool>, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(20.0, 22.0), Sense::hover());
        let (c, p) = (r.center(), ui.painter());
        let line = |a: (f32, f32), b: (f32, f32), color| p.line_segment([c + vec2(a.0, a.1), c + vec2(b.0, b.1)], Stroke::new(2.0, color));
        match holds {
            Some(true) => {
                line((-5.0, 0.0), (-1.5, 4.0), green(pal));
                line((-1.5, 4.0), (5.5, -4.5), green(pal));
            }
            Some(false) => {
                line((-4.0, -4.0), (4.0, 4.0), pal.dim);
                line((-4.0, 4.0), (4.0, -4.0), pal.dim);
            }
            None => {
                p.circle_stroke(c, 4.5, Stroke::new(1.5, pal.dim));
            }
        }
        ui.label(RichText::new(text).size(15.0).color(if holds == Some(true) { pal.text } else { pal.dim }));
    });
}

/// Where the lights stand, for a line about one hour. `told`: whether NOAA says anything about it.
pub fn lights(reach: Option<Reach>, told: bool) -> String {
    match reach {
        Some(r) => format!("lights {}", r.words()),
        None if told => "lights too far away".into(),
        None => "no forecast for the lights".into(),
    }
}

fn told(h: &Hour, style: Style, now: i64) -> String {
    let lights = lights(h.reach, h.told);
    let clouds = h.cover.map_or("no cloud forecast".into(), |c| format!("{c:.0}% cloud cover"));
    let kp = h.kp.map_or(String::new(), |k| format!(", Kp {k:.1}"));
    let moon = if h.moon.bright() { ", bright moon" } else { "" };
    format!("{} {}: {lights}, {clouds}{kp}{moon}", style.day(h.start, now), style.clock(h.start))
}

/// The night, hour by hour: above how high the lights stand, below how much of the sky is covered.
fn hours(ui: &mut egui::Ui, pal: &Palette, all: &[Hour], at: usize, style: Style, now: i64, picked: &mut Option<i64>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 118.0), Sense::click());
    let names = 64.0;
    let grid = Rect::from_min_max(pos2(rect.left() + names, rect.top()), rect.max);
    let step = grid.width() / all.len() as f32;
    let under = resp.hover_pos().filter(|p| p.x >= grid.left()).map(|p| (((p.x - grid.left()) / step) as usize).min(all.len() - 1));
    let moved = crate::arrows(&resp, at, all.len());
    if let Some(i) = moved.or(resp.clicked().then_some(under).flatten()) {
        *picked = Some(all[i].start);
    }
    let shown = moved.or(under).unwrap_or(at);
    let line = told(&all[shown], style, now);
    crate::said_as_slider(&resp, "Tonight, hour by hour", &line);

    let p = ui.painter();
    let small = FontId::proportional(12.5);
    let (high, clouds) = (rect.top() + 56.0, rect.top() + 80.0);
    p.text(pos2(rect.left(), rect.top() + 40.0), Align2::LEFT_CENTER, "Lights", small.clone(), pal.dim);
    p.text(pos2(rect.left(), clouds), Align2::LEFT_CENTER, "Clouds", small.clone(), pal.dim);
    let every = [1, 2, 3, 6].into_iter().find(|n| step * *n as f32 >= if style.h24 { 26.0 } else { 46.0 }).unwrap_or(6);
    for (i, h) in all.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(grid.left() + i as f32 * step, rect.top()), vec2(step, rect.height()));
        if i == shown {
            p.rect_filled(cell, 6.0, pal.hover);
        }
        let (left, right) = (cell.left() + 2.0, cell.right() - 2.0);
        p.line_segment([pos2(left, high), pos2(right, high)], Stroke::new(1.0, pal.border));
        if let Some(r) = h.reach {
            let tall = 6.0 + 42.0 * (r.height.clamp(0.0, 90.0) / 90.0).powf(0.7) as f32;
            p.rect_filled(Rect::from_min_max(pos2(left, high - tall), pos2(right, high)), 2.0, green(pal));
        }
        let field = Rect::from_min_max(pos2(left, clouds - 8.0), pos2(right, clouds + 8.0));
        match h.cover {
            Some(c) => {
                p.rect_filled(field, 2.0, pal.field);
                p.rect_filled(field, 2.0, pal.dim.gamma_multiply(c as f32 / 100.0 * 0.9));
            }
            None => {
                p.text(field.center(), Align2::CENTER_CENTER, "?", small.clone(), pal.dim);
            }
        }
        // (the first one can begin in the middle of an hour)
        if style.hour(h.start) % every == 0 && h.start % 3600 == 0 {
            p.text(pos2(cell.center().x, rect.bottom() - 12.0), Align2::CENTER_CENTER, style.short(h.start), small.clone(), pal.dim);
        }
    }
    ui.label(RichText::new(line).color(pal.dim));
}

/// The Kp that the place needs, and when the forecast has it.
fn when_enough(steps: &[&Kp], needs: Option<f64>, style: Style, now: i64) -> String {
    match needs {
        None => "You can't see the lights from here at any Kp.".to_string(),
        Some(n) if n <= 0.0 => "The lights are close enough here at any Kp.".to_string(),
        Some(n) => match steps.iter().find(|k| k.kp >= n) {
            Some(k) if k.start <= now => format!("You need at least Kp {n:.1} here. The forecast is high enough now."),
            Some(k) => format!(
                "You need at least Kp {n:.1} here. Next time in the forecast: {} {}.",
                style.day(k.start, now),
                style.clock(k.start)
            ),
            None => format!("You need at least Kp {n:.1} here. The forecast doesn't reach that."),
        },
    }
}

fn kp(ui: &mut egui::Ui, pal: &Palette, all: &[Kp], needs: Option<f64>, style: Style, now: i64) {
    let steps: Vec<&Kp> = all.iter().filter(|k| k.start + KP_STEP_S > now).collect();
    let line = when_enough(&steps, needs, style, now);
    ui.label(RichText::new(&line).color(pal.dim));
    if steps.is_empty() {
        return;
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 132.0), Sense::hover());
    let step = rect.width() / steps.len() as f32;
    let most = steps.iter().map(|k| k.kp).fold(0.0, f64::max);
    let said = format!("Kp index for the next three days, {most:.1} at most. {line}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    let (p, foot, small) = (ui.painter(), rect.bottom() - 22.0, FontId::proportional(12.5));
    let y = |k: f64| foot - (k / 9.0) as f32 * (foot - rect.top() - 14.0);
    for (i, k) in steps.iter().enumerate() {
        let x = rect.left() + i as f32 * step;
        let bar = Rect::from_min_max(pos2(x + 1.5, y(k.kp.max(0.15))), pos2(x + step - 1.5, foot));
        // (where any Kp is enough there is nothing to set apart)
        let enough = needs.is_some_and(|n| n > 0.0 && k.kp >= n);
        p.rect_filled(bar, 2.0, if enough { green(pal) } else { pal.dim.gamma_multiply(0.55) });
        if step >= 21.0 {
            p.text(pos2(bar.center().x, bar.top() - 2.0), Align2::CENTER_BOTTOM, format!("{:.0}", k.kp), small.clone(), pal.dim);
        }
        // a day begins with the first step that lies in it
        if i == 0 || style.day(k.start, now) != style.day(steps[i - 1].start, now) {
            if i > 0 {
                p.line_segment([pos2(x, rect.top() + 8.0), pos2(x, rect.bottom())], Stroke::new(1.0, pal.border));
            }
            // (the rest of today can be too short for its name)
            let next = steps[i..].iter().position(|n| style.day(n.start, now) != style.day(k.start, now)).unwrap_or(steps.len() - i);
            let name = p.layout_no_wrap(style.day(k.start, now), small.clone(), pal.dim);
            if name.size().x + 6.0 <= next as f32 * step {
                p.galley(pos2(x + 3.0, rect.bottom() - 17.0), name, pal.dim);
            }
        }
    }
    if let Some(n) = needs.filter(|n| *n > 0.0) {
        p.line_segment([pos2(rect.left(), y(n)), pos2(rect.right(), y(n))], Stroke::new(1.0, green(pal)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_the_kp_is_enough() {
        let style = Style { offset: 0, h24: true, us: false };
        let now = 1_798_657_500;
        let step = |i: i64, kp: f64| Kp { start: now - 3600 + i * KP_STEP_S, kp, measured: false };
        let (low, high) = (step(0, 1.0), step(0, 5.0));
        let later = step(1, 5.0);
        let say = |steps: &[&Kp]| when_enough(steps, Some(3.7), style, now);
        assert_eq!(say(&[&high, &later]), "You need at least Kp 3.7 here. The forecast is high enough now.");
        assert_eq!(say(&[&low, &later]), "You need at least Kp 3.7 here. Next time in the forecast: Today 21:05.");
        assert_eq!(say(&[&low]), "You need at least Kp 3.7 here. The forecast doesn't reach that.");
    }
}
