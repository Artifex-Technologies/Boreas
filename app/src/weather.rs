//! The page Weather: now, the coming hours on a ribbon in the colors of the sky, and ten days.

use crate::draw::{self, Ink};
use crate::load::{Hour, Loaded, Weather};
use crate::words::{side, Style};
use boreas_core::sky;
use boreas_core::weather::{words, Day};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Shape, Stroke, StrokeKind};
use yggdrasil_ui::theme::Palette;
use yggdrasil_weather::consensus::Confidence;

/// How many hours the ribbon shows, and how high it is.
const HOURS: usize = 36;
const RIBBON: f32 = 168.0;

pub fn page(ui: &mut egui::Ui, pal: &Palette, all: &Loaded, style: Style, now: i64, picked: &mut Option<i64>) {
    let w = match &all.weather {
        Ok(w) => w,
        Err(e) => return crate::nothing(ui, pal, "Couldn't load the weather", e),
    };
    top(ui, pal, w, style, now);
    ui.add_space(18.0);
    ribbon(ui, pal, all, w, style, now, picked);
    ui.add_space(18.0);
    match &w.days {
        Ok(d) => days(ui, pal, d, style, now),
        Err(e) => crate::nothing(ui, pal, "Couldn't load the ten-day forecast", e),
    }
}

fn top(ui: &mut egui::Ui, pal: &Palette, w: &Weather, style: Style, now: i64) {
    // (the bar shows the models' mean for this hour, so this does too)
    let here = w.hours.first();
    let temperature = style.degrees(here.map_or(w.now.temperature, |h| h.mean));
    let mut facts = vec![
        ("Wind", format!("{} from the {}", style.speed(w.now.wind), side(w.now.wind_from))),
        ("Humidity", format!("{:.0}%", w.now.humidity)),
    ];
    if let Some(h) = here {
        let (low, high) = (style.degrees(h.low), style.degrees(h.high));
        let apart = if low == high { format!("All say {low}") } else { format!("{low} to {high}") };
        let sure = match w.agreement {
            Confidence::High => "fairly certain",
            Confidence::Medium => "a little uncertain",
            Confidence::Low => "uncertain",
        };
        facts.push(("Three models", format!("{apart}, {sure}")));
    }
    if let Some(m) = &w.measured {
        let name = m.station.split(',').next().unwrap_or_default();
        facts.push(("Measured", format!("{} at {name}, {} away", style.degrees(m.temperature), style.distance(m.away))));
    }
    let wide = ui.available_width() >= 620.0;
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(76.0, 76.0), Sense::hover());
        draw::weather(ui.painter(), r, w.now.code, w.now.day, Ink::on(pal));
        ui.label(RichText::new(temperature).size(60.0));
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.add_space(14.0);
            ui.label(RichText::new(words(w.now.code)).size(20.0));
            ui.label(RichText::new(format!("Feels like {}", style.degrees(w.now.feels))).color(pal.dim));
            if now - w.now.at > 3600 {
                ui.label(RichText::new(format!("As of {}", style.clock(w.now.at))).color(pal.dim));
            }
        });
        if wide {
            ui.add_space(28.0);
            crate::facts(ui, pal, "now", &facts);
        }
    });
    if !wide {
        ui.add_space(8.0);
        crate::facts(ui, pal, "now", &facts);
    }
}

/// An hour in one line.
fn told(h: &Hour, style: Style, now: i64) -> String {
    let (low, high) = (style.degrees(h.low), style.degrees(h.high));
    let apart = if low == high { String::new() } else { format!(" ({low} to {high})") };
    let chance = h.chance.filter(|c| *c >= 1.0).map_or(String::new(), |c| format!(", {c:.0}% chance of rain or snow"));
    let amount = if h.precipitation >= 0.1 { format!(", {}", style.amount(h.precipitation)) } else { String::new() };
    let words = words(h.code).to_lowercase();
    format!("{} {}: {}{apart}, {words}{chance}{amount}", style.day(h.start, now), style.clock(h.start), style.degrees(h.mean))
}

fn ribbon(ui: &mut egui::Ui, pal: &Palette, all: &Loaded, w: &Weather, style: Style, now: i64, picked: &mut Option<i64>) {
    let hours = &w.hours[..w.hours.len().min(HOURS)];
    if hours.len() < 2 {
        return;
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), RIBBON), Sense::click());
    let step = rect.width() / hours.len() as f32;
    let middle = |i: usize| rect.left() + (i as f32 + 0.5) * step;
    let last = hours.len() - 1;

    // the hour under the pointer, else the one that was picked, else now
    let under = resp.hover_pos().map(|p| (((p.x - rect.left()) / step) as usize).min(last));
    let kept = picked.and_then(|t| hours.iter().position(|h| h.start == t));
    let moved = crate::arrows(&resp, kept.unwrap_or(0), hours.len());
    if let Some(i) = moved.or(resp.clicked().then_some(under).flatten()) {
        *picked = Some(hours[i].start);
    }
    let at = moved.or(under).or(kept);
    let line = told(&hours[at.unwrap_or(0)], style, now);
    crate::said_as_slider(&resp, "Hourly forecast", &line);

    let p = ui.painter().with_clip_rect(rect);
    let place = &all.place;
    let points: Vec<_> = (0..=hours.len() * 2)
        .map(|k| {
            let h = &hours[(k / 2).min(last)];
            let (top, bottom) = draw::sky(sky::sun(place.lat, place.lon, hours[0].start + k as i64 * 1800), h.cover, pal);
            (rect.left() + k as f32 * step / 2.0, top, bottom)
        })
        .collect();
    draw::band(&p, rect, &points);

    // the temperatures lie between the pictures at the top and the hours at the bottom
    let (least, most) = hours.iter().fold((f64::MAX, f64::MIN), |(a, b), h| (a.min(h.low), b.max(h.high)));
    let room = Rect::from_min_max(pos2(rect.left(), rect.top() + 62.0), pos2(rect.right(), rect.bottom() - 44.0));
    let y = |t: f64| room.bottom() - ((t - least) / (most - least).max(4.0)) as f32 * room.height();
    let white = Color32::from_rgb(240, 243, 250);
    let faint = Color32::from_white_alpha(if pal.high_contrast { 110 } else { 46 });
    for i in 1..hours.len() {
        let (a, b) = (&hours[i - 1], &hours[i]);
        let corners = [(i - 1, a.low), (i - 1, a.high), (i, b.high), (i, b.low)].map(|(i, t)| pos2(middle(i), y(t)));
        p.add(Shape::convex_polygon(corners.to_vec(), faint, Stroke::NONE));
    }
    p.add(Shape::line(hours.iter().enumerate().map(|(i, h)| pos2(middle(i), y(h.mean))).collect(), Stroke::new(2.0, white)));

    let ink = Ink::on_sky(pal);
    for (i, h) in hours.iter().enumerate() {
        // rain and snow stand on the line above the hours; the bar is full at 4 mm
        if h.precipitation >= 0.1 {
            let high = (h.precipitation / 4.0).min(1.0) as f32 * 34.0 + 2.0;
            let foot = rect.bottom() - 24.0;
            let bar = Rect::from_min_max(pos2(middle(i) - step * 0.3, foot - high), pos2(middle(i) + step * 0.3, foot));
            p.rect_filled(bar, 1.5, ink.water.gamma_multiply(0.75));
        }
        // as many words as have room: every third hour, or every sixth
        let every = if step * 3.0 >= 46.0 { 3 } else { 6 };
        if style.hour(h.start) % every != 0 || middle(i) < rect.left() + 16.0 || middle(i) > rect.right() - 16.0 {
            continue;
        }
        let picture = Rect::from_center_size(pos2(middle(i), rect.top() + 20.0), vec2(24.0, 24.0));
        draw::weather(&p, picture, h.code, h.day, ink);
        p.text(pos2(middle(i), y(h.high) - 5.0), Align2::CENTER_BOTTOM, style.degrees(h.mean), FontId::proportional(13.0), white);
        let hour = if style.hour(h.start) == 0 { style.day_short(h.start).into() } else { style.short(h.start) };
        p.text(pos2(middle(i), rect.bottom() - 11.0), Align2::CENTER_CENTER, hour, FontId::proportional(12.0), white);
    }
    if let Some(i) = at {
        p.line_segment([pos2(middle(i), rect.top()), pos2(middle(i), rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(150)));
        p.circle_filled(pos2(middle(i), y(hours[i].mean)), 4.0, white);
    }
    crate::round_off(ui, rect, pal);
    ui.add_space(4.0);
    ui.label(RichText::new(line).color(pal.dim));
}

fn days(ui: &mut egui::Ui, pal: &Palette, all: &[Day], style: Style, now: i64) {
    let (least, most) = all.iter().fold((f64::MAX, f64::MIN), |(a, b), d| (a.min(d.low.least), b.max(d.high.most)));
    let wide = ui.available_width() >= 560.0;
    for d in all {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
        let name = style.day(d.start + 12 * 3600, now);
        let chance = d.chance.filter(|c| *c >= 5.0).map(|c| format!("{c:.0}%"));
        let line = format!(
            "{name}: {}, {} to {}{}{}",
            words(d.code).to_lowercase(),
            style.degrees(d.low.mean),
            style.degrees(d.high.mean),
            chance.as_ref().map_or(String::new(), |c| format!(", {c} chance of rain or snow")),
            if d.precipitation >= 0.1 { format!(", {}", style.amount(d.precipitation)) } else { String::new() },
        );
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &line));
        let (p, y) = (ui.painter(), rect.center().y);
        let text = |x: f32, align: Align2, t: &str, c: Color32| p.text(pos2(x, y), align, t, FontId::proportional(14.0), c);
        p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, pal.border.gamma_multiply(0.6)));
        let left = rect.left();
        text(left, Align2::LEFT_CENTER, &name, pal.text);
        draw::weather(p, Rect::from_center_size(pos2(left + 124.0, y), vec2(24.0, 24.0)), d.code, true, Ink::on(pal));
        let mut x = left + 148.0;
        if wide {
            text(x, Align2::LEFT_CENTER, words(d.code), pal.dim);
            x += 150.0;
        }
        if let Some(c) = &chance {
            text(x + 40.0, Align2::RIGHT_CENTER, c, pal.accent);
        }
        x += 92.0;
        text(x, Align2::RIGHT_CENTER, &style.degrees(d.low.mean), pal.dim);
        text(rect.right(), Align2::RIGHT_CENTER, &style.degrees(d.high.mean), pal.text);
        // from the night's low to the day's high; paler as far as one of the models goes beyond
        let bar = Rect::from_min_max(pos2(x + 12.0, y - 3.0), pos2(rect.right() - 44.0, y + 3.0));
        if bar.width() < 30.0 {
            continue;
        }
        let at = |t: f64| bar.left() + ((t - least) / (most - least).max(1.0)) as f32 * bar.width();
        let part = |from: f64, to: f64| Rect::from_min_max(pos2(at(from), bar.top()), pos2(at(to).max(at(from) + 6.0), bar.bottom()));
        // (high contrast has only an outline: its border is so bright that the pale ends would be lost on it)
        if !pal.high_contrast {
            p.rect_filled(bar, 3.0, pal.border.gamma_multiply(0.6));
        }
        p.rect_filled(part(d.low.least, d.high.most), 3.0, pal.accent.gamma_multiply(0.35));
        p.rect_filled(part(d.low.mean, d.high.mean), 3.0, pal.accent);
        if pal.high_contrast {
            p.rect_stroke(bar, CornerRadius::same(3), Stroke::new(1.0, pal.border), StrokeKind::Outside);
        }
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new("Each bar shows the models' average. The pale ends show their lowest and highest forecasts.")
            .color(pal.dim)
            .size(12.5),
    );
}
