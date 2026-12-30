//! What both pages draw: the color of the sky at an hour, and small pictures of the weather. The pictures are lines and circles of our
//! own, so they are there with any icon pack.

use eframe::egui::{lerp, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Rgba, Shape, Stroke};
use yggdrasil_ui::theme::Palette;

/// White text reads on all of these.
const NIGHT: Color32 = Color32::from_rgb(17, 22, 44);
const DUSK: Color32 = Color32::from_rgb(62, 58, 98);
const DAY: Color32 = Color32::from_rgb(52, 96, 142);
const CLOUD: Color32 = Color32::from_rgb(88, 96, 110);

pub fn mix(a: Color32, b: Color32, share: f32) -> Color32 {
    Color32::from(lerp(Rgba::from(a)..=Rgba::from(b), share.clamp(0.0, 1.0)))
}

/// The sky with the sun this high (degrees) and so much of it covered (percent), a little darker at the top.
pub fn sky(sun: f64, cover: f64, pal: &Palette) -> (Color32, Color32) {
    if pal.high_contrast {
        return (Color32::BLACK, Color32::BLACK);
    }
    // night up to 12 degrees below the horizon, day from 6 degrees above it on
    let sun = sun as f32;
    let clear = if sun < -3.0 { mix(NIGHT, DUSK, (sun + 12.0) / 9.0) } else { mix(DUSK, DAY, (sun + 3.0) / 9.0) };
    let light = ((sun + 12.0) / 18.0).clamp(0.0, 1.0);
    let clouds = mix(mix(NIGHT, CLOUD, 0.25), CLOUD, light);
    let c = mix(clear, clouds, cover as f32 / 100.0 * 0.85);
    (mix(c, Color32::BLACK, 0.18), c)
}

/// A band filled from color to color, downward and to the right: `points` are x, the top's color and the bottom's.
pub fn band(painter: &Painter, rect: Rect, points: &[(f32, Color32, Color32)]) {
    let mut m = Mesh::default();
    for (x, top, bottom) in points {
        m.colored_vertex(pos2(*x, rect.top()), *top);
        m.colored_vertex(pos2(*x, rect.bottom()), *bottom);
    }
    for i in 1..points.len() as u32 {
        let k = 2 * i;
        m.add_triangle(k - 2, k - 1, k);
        m.add_triangle(k - 1, k, k + 1);
    }
    painter.add(Shape::mesh(m));
}

/// What the pictures are drawn with.
#[derive(Clone, Copy)]
pub struct Ink {
    pub sun: Color32,
    pub moon: Color32,
    pub cloud: Color32,
    pub water: Color32,
}

impl Ink {
    /// On the window's own ground.
    pub fn on(pal: &Palette) -> Ink {
        Ink { sun: pal.amber, moon: pal.text, cloud: pal.dim, water: pal.accent }
    }

    /// On the sky.
    pub fn on_sky(pal: &Palette) -> Ink {
        let (white, sun) = (Color32::from_rgb(232, 236, 244), Color32::from_rgb(244, 205, 120));
        Ink {
            sun: if pal.high_contrast { Color32::WHITE } else { sun },
            moon: white,
            cloud: white,
            water: Color32::from_rgb(168, 208, 244),
        }
    }
}

fn cloud(p: &Painter, c: Pos2, s: f32, color: Color32) {
    for (x, y, r) in [(-0.24, 0.06, 0.17), (0.0, -0.07, 0.24), (0.24, 0.05, 0.18)] {
        p.circle_filled(c + vec2(x, y) * s, r * s, color);
    }
    p.rect_filled(Rect::from_min_max(c + vec2(-0.26, 0.04) * s, c + vec2(0.26, 0.23) * s), 0.09 * s, color);
}

fn sun(p: &Painter, c: Pos2, s: f32, color: Color32) {
    p.circle_filled(c, 0.2 * s, color);
    for i in 0..8 {
        let (y, x) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        p.line_segment([c + vec2(x, y) * 0.29 * s, c + vec2(x, y) * 0.41 * s], Stroke::new(0.065 * s, color));
    }
}

/// A crescent: the round of the moon without the round beside it.
fn moon(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let r = 0.3 * s;
    let at = |i: i32| i as f32 / 12.0 * std::f32::consts::PI - std::f32::consts::FRAC_PI_2;
    let mut m = Mesh::default();
    for i in 0..=12 {
        let (y, x) = at(i).sin_cos();
        // the outer edge at the left, and an inner one that lies less far out
        m.colored_vertex(c + vec2(0.35 * r - x * r * 1.25, y * r), color);
        m.colored_vertex(c + vec2(0.35 * r - x * r * 0.45, y * r), color);
    }
    for k in (2..=24).step_by(2) {
        m.add_triangle(k - 2, k - 1, k);
        m.add_triangle(k - 1, k, k + 1);
    }
    p.add(Shape::mesh(m));
}

/// A picture for a WMO weather code, by day or night.
pub fn weather(p: &Painter, rect: Rect, code: i64, day: bool, ink: Ink) {
    let (c, s) = (rect.center(), rect.width().min(rect.height()));
    let light = |p: &Painter, c: Pos2, s: f32| if day { sun(p, c, s, ink.sun) } else { moon(p, c, s, ink.moon) };
    match code {
        0 => return light(p, c, s),
        1 | 2 => {
            light(p, c + vec2(0.14, -0.12) * s, 0.78 * s);
            return cloud(p, c + vec2(-0.08, 0.14) * s, 0.8 * s, ink.cloud);
        }
        3 => return cloud(p, c, s, ink.cloud),
        45 | 48 => {
            for (i, half) in [0.26, 0.36, 0.3].into_iter().enumerate() {
                let y = (i as f32 - 1.0) * 0.18 * s;
                p.line_segment([c + vec2(-half * s, y), c + vec2(half * s, y)], Stroke::new(0.08 * s, ink.cloud));
            }
            return;
        }
        _ => {}
    }
    cloud(p, c + vec2(0.0, -0.12) * s, 0.86 * s, ink.cloud);
    let below = [-0.2, 0.0, 0.2].map(|x| c + vec2(x, 0.27) * s);
    match code {
        71..=77 | 85 | 86 => below.iter().for_each(|b| {
            p.circle_filled(*b, 0.055 * s, ink.water);
        }),
        95..=99 => {
            let bolt = [(0.05, 0.08), (-0.09, 0.27), (0.02, 0.27), (-0.05, 0.44)].map(|(x, y)| c + vec2(x, y) * s);
            p.add(Shape::line(bolt.to_vec(), Stroke::new(0.07 * s, ink.sun)));
        }
        _ => {
            // drizzle is short, rain is long
            let long = if (51..=57).contains(&code) { 0.05 } else { 0.1 };
            below.iter().for_each(|b| {
                p.line_segment([*b + vec2(0.03, -long) * s, *b + vec2(-0.03, long) * s], Stroke::new(0.06 * s, ink.water));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yggdrasil_ui::theme;

    #[test]
    fn white_reads_on_every_sky() {
        let pal = theme::palette(true);
        for sun in -20..=60 {
            for cover in [0.0, 50.0, 100.0] {
                let (top, bottom) = sky(f64::from(sun), cover, &pal);
                for c in [top, bottom] {
                    let k = theme::contrast(Color32::WHITE, c);
                    assert!(k >= 4.5, "{k} with the sun at {sun} and {cover} % covered");
                }
            }
        }
    }
}
