//! The small pictures on the cards: the temperature's dial, the compass, the rain to come, the sun's way and the moon.

use std::f32::consts::PI;

use symkit::{
    paint::{hex, Canvas, Rgba},
    prelude::*,
    text::Style,
    theme::Theme,
    ui::Ui,
};

use crate::{
    measure::degrees,
    report::Day,
    sky,
};

/// Where the wind comes from
pub fn compass(from: f32, color: Rgba) -> Node {
    canvas(|c| {
        let middle = c.at(15.0, 15.0);
        draw_compass(c.ui.c, middle, from, color, color.alpha(0.6));
    })
    .size(30, 30)
}

/// How likely rain is, a bar for every three hours
pub fn rain_bars(chances: &[f32], color: Rgba) -> Node {
    canvas(|c| {
        for (i, chance) in chances.iter().enumerate() {
            let tall = 3.0 + 21.0 * (chance / 100.0).clamp(0.0, 1.0);
            c.rect([i as f32 * 7.0, c.height - tall, 4.0, tall], 2.0, color.alpha(if *chance >= 30.0 { 0.95 } else { 0.3 }));
        }
    })
    .size(54, 28)
}

/// How a value goes over the next day
pub fn sparkline(values: &[f32], color: Rgba) -> Node {
    let (low, high) = values.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    canvas(|c| {
        let step = c.width / values.len().saturating_sub(1).max(1) as f32;
        let points: Vec<_> = values.iter().enumerate().map(|(i, v)| (i as f32 * step, 21.0 - 17.0 * (v - low) / (high - low).max(1.0))).collect();
        c.line(&points, 1.5, color);
    })
    .size(52, 28)
}

/// The sun's way over the day, and how far it has come
pub fn sun_path(share: f32) -> Node {
    canvas(|c| {
        let (t, foot) = (c.theme(), c.at(29.0, 33.0));
        draw_sun_path(c.ui.c, &t, foot, share);
    })
    .size(58, 36)
}

/// The moon as it is lit, from the right or the left
pub fn moon_face(lit: f32, right: bool) -> Node {
    canvas(|c| {
        let (x, y) = c.at(15.0, 15.0);
        draw_moon(c.ui.c, (x, y, 13.0), lit, right);
    })
    .size(30, 30)
}

/// The day's coldest and warmest, and where the temperature stands between them
/// or all in white on the light
pub fn dial(ui: &mut Ui, (cx, cy, r): (f32, f32, f32), day: &Day, now: f32, region: &symkit::prefs::Region, on: bool) {
    let t = ui.theme.clone();
    let white = hex(0xFFFFFF);
    let (ink, sub) = if on { (white, white.alpha(0.86)) } else { (t.text, t.sub) };
    let (low, high) = (day.low.min(now), day.high.max(now));
    let share = if high - low < 0.5 { 0.5 } else { (now - low) / (high - low) };
    let at = |k: f32, r: f32| (cx - r * (PI * k).cos(), cy - r * (PI * k).sin());
    // Ticks round it, a longer one at each quarter
    for i in 0..=32 {
        let k = i as f32 / 32.0;
        let long = i % 8 == 0;
        let (a, b) = (at(k, r + 7.0), at(k, r + if long { 12.0 } else { 10.0 }));
        stroke(ui.c, &[a, b], ink.alpha(if long { 0.55 } else { 0.26 }), 1.0);
    }
    // Short pieces, each in its own temperature's colour; what is over the hand is faint
    let pieces = 48;
    for i in 0..pieces {
        let (k0, k1) = (i as f32 / pieces as f32, (i + 1) as f32 / pieces as f32);
        let colour = if on { white } else { sky::heat(low + (high - low) * (k0 + k1) / 2.0) };
        let colour = if k0 < share { colour } else { t.page.mix(colour, 0.34) };
        let colour = if on && k0 >= share { white.alpha(0.3) } else { colour };
        stroke(ui.c, &[at(k0, r), at((k0 + k1) / 2.0, r), at(k1, r)], colour, 6.5);
    }
    let end = at(share, r);
    stroke(ui.c, &[(cx, cy), at(share, r - 6.0)], ink, 1.7);
    ui.c.circle(cx, cy, 3.2, ink);
    ui.c.circle(end.0, end.1, 6.0, ink);
    ui.c.circle(end.0, end.1, 3.4, if on { hex(0x2A5FD6) } else { t.card });
    for (k, temp) in [(0.0, low), (1.0, high)] {
        let laid = ui.c.lay(ui.text, &degrees(temp, region), Style::new(11.5, 15.0, 550), None);
        ui.c.text(ui.text, &laid, at(k, r).0 - laid.width / 2.0 + 2.0, cy + 6.0, sub);
    }
}

pub fn stroke(c: &mut Canvas, points: &[(f32, f32)], ink: Rgba, width: f32) {
    let mut path = tiny_skia::PathBuilder::new();
    let [first, rest @ ..] = points else { return };
    path.move_to(first.0, first.1);
    rest.iter().for_each(|p| path.line_to(p.0, p.1));
    if let Some(path) = path.finish() {
        c.stroke(&path, ink, width);
    }
}

/// A ring with the wind's arrow in it, pointing where the wind blows to
fn draw_compass(c: &mut Canvas, (cx, cy): (f32, f32), from: f32, ink: Rgba, sub: Rgba) {
    c.ring(cx, cy, 15.0, 1.2, sub.alpha(sub.a * 0.4));
    stroke(c, &[(cx, cy - 15.0), (cx, cy - 12.0)], sub, 1.4);
    let (sin, cos) = from.to_radians().sin_cos();
    // Along the wind and across it
    let at = |along: f32, across: f32| (cx - sin * along + cos * across, cy + cos * along + sin * across);
    let mut path = tiny_skia::PathBuilder::new();
    for (i, p) in [at(9.5, 0.0), at(-7.0, 5.0), at(-4.0, 0.0), at(-7.0, -5.0)].into_iter().enumerate() {
        if i == 0 { path.move_to(p.0, p.1) } else { path.line_to(p.0, p.1) }
    }
    path.close();
    if let Some(path) = path.finish() {
        c.fill(&path, ink);
    }
}

/// The sun's way over the horizon and how far along it is
fn draw_sun_path(c: &mut Canvas, t: &Theme, (cx, foot): (f32, f32), share: f32) {
    let r = 22.0;
    let at = |k: f32| (cx - r * (PI * k).cos(), foot - 6.0 - r * 0.8 * (PI * k).sin());
    let way: Vec<_> = (0..=24).map(|i| at(i as f32 / 24.0)).collect();
    stroke(c, &way, t.text.alpha(0.18), 1.5);
    stroke(c, &[(cx - r - 4.0, foot - 6.0), (cx + r + 4.0, foot - 6.0)], t.text.alpha(0.3), 1.0);
    if (0.0..=1.0).contains(&share) {
        let done: Vec<_> = (0..=16).map(|i| at(share * i as f32 / 16.0)).collect();
        let sun = hex(0xFF9F2E);
        stroke(c, &done, sun, 2.0);
        let p = at(share);
        c.circle(p.0, p.1, 5.0, sun);
    }
}

/// The moon as it looks, on a bit of night: `lit` of it, from the right when `right`
fn draw_moon(c: &mut Canvas, (cx, cy, r): (f32, f32, f32), lit: f32, right: bool) {
    c.circle(cx, cy, r + 2.0, hex(0x2C3566));
    let side = if right { 1.0 } else { -1.0 };
    // The lit part lies between the disc's edge and an ellipse as wide as the phase makes it
    let bulge = 1.0 - 2.0 * lit;
    let edge = (0..=32).map(|i| (1.0, i)).chain((0..=32).rev().map(|i| (bulge, i)));
    let mut path = tiny_skia::PathBuilder::new();
    for (n, (wide, i)) in edge.enumerate() {
        let (sin, cos) = (PI * (i as f32 / 32.0 - 0.5)).sin_cos();
        let p = (cx + side * wide * r * cos, cy + r * sin);
        if n == 0 { path.move_to(p.0, p.1) } else { path.line_to(p.0, p.1) }
    }
    path.close();
    if let Some(path) = path.finish() {
        c.fill(&path, hex(0xFBEFC9));
    }
}
