//! What the window draws by itself: the light on the ground, the dial, the small pictures on the cards, a day's card.

use std::{cell::RefCell, f32::consts::PI, rc::Rc};

use symkit::{
    i18n,
    paint::{hex, Canvas, Rgba},
    text::Style,
    theme::Theme,
    ui::Ui,
};
use tiny_skia::{GradientStop, Paint, Pixmap, Point, RadialGradient, Rect, SpreadMode, Transform};

use crate::{
    measure::{degrees, whole},
    report::{date_of, Day},
    say,
    sky::{self, Sky},
};

/// A day's card: its width
pub const DAY_W: f32 = 104.0;

/// The light behind the chosen card goes by the temperature: cold blue through teal and green to amber and a deep warm
/// red. Each step is deep enough for white words, and so is every mix of two neighbours; the second colour of a step is
/// what it fades into.
pub fn glow(celsius: f32) -> (Rgba, Rgba) {
    const STEPS: [(f32, u32, u32); 6] = [
        (2.0, 0x2450C4, 0x6FA0F0),
        (13.0, 0x1668AE, 0x55C4DC),
        (19.0, 0x0C7A78, 0x4FC9A8),
        (24.0, 0x2F7A3E, 0x9BC85C),
        (30.0, 0xAE5A08, 0xF2B33D),
        (37.0, 0xA32618, 0xEE7444),
    ];
    let next = STEPS.iter().position(|s| celsius < s.0).unwrap_or(STEPS.len());
    let (from, to) = (STEPS[next.saturating_sub(1)], STEPS[next.min(STEPS.len() - 1)]);
    let k = if to.0 > from.0 { ((celsius - from.0) / (to.0 - from.0)).clamp(0.0, 1.0) } else { 0.0 };
    (hex(from.1).mix(hex(to.1), k), hex(from.2).mix(hex(to.2), k))
}

/// A soft round light: even in the middle, fading as a blurred disc does
pub fn blob(c: &mut Canvas, [cx, cy, rx, ry]: [f32; 4], colour: Rgba, strength: f32) {
    let stops = [(0.0, 1.0), (0.32, 0.93), (0.52, 0.66), (0.7, 0.33), (0.86, 0.09), (1.0, 0.0)];
    let stops = stops.iter().map(|(at, a)| GradientStop::new(*at, tiny_skia::Color::from_rgba8(colour.r, colour.g, colour.b, (a * strength * 255.0) as u8)));
    let centre = Point::from_xy(0.0, 0.0);
    let shader = RadialGradient::new(centre, 0.0, centre, 1.0, stops.collect(), SpreadMode::Pad, Transform::identity());
    let s = c.scale;
    if let (Some(shader), Some(rect)) = (shader, Rect::from_xywh(-1.0, -1.0, 2.0, 2.0)) {
        let paint = Paint { shader, ..Paint::default() };
        c.pixmap.fill_rect(rect, &paint, Transform::from_scale(rx * s, ry * s).post_translate(cx * s, cy * s), None);
    }
}

type GroundKey = ([u32; 5], bool, [u8; 6]);

thread_local!(static GROUND: RefCell<Option<(GroundKey, Rc<Pixmap>)>> = const { RefCell::new(None) });

/// The ground with the light on it, kept while neither moves
pub fn lay_ground(c: &mut Canvas, t: &Theme, (w, h): (f32, f32), at: (f32, f32), (heart, rim): (Rgba, Rgba)) {
    let key = ([w, h, at.0, at.1, c.scale].map(|v| (v * 8.0).round() as u32), t.dark, [heart.r, heart.g, heart.b, rim.r, rim.g, rim.b]);
    if let Some(kept) = GROUND.with_borrow(|g| g.as_ref().filter(|g| g.0 == key).map(|g| g.1.clone())) {
        c.replace(&kept, 0.0, 0.0);
        return;
    }
    c.rect(0.0, 0.0, w, h, 0.0, t.page);
    let k = if t.dark { 0.8 } else { 1.0 };
    blob(c, [at.0 + 58.0, at.1 - 66.0, 250.0, 190.0], rim, 0.85 * k);
    blob(c, [at.0 + 10.0, at.1 + 150.0, 250.0, 170.0], rim, 0.5 * k);
    blob(c, [at.0 - 34.0, at.1 + 24.0, 215.0, 200.0], heart, 0.9 * k);
    GROUND.set(Some((key, Rc::new(c.pixmap.clone()))));
}

/// The day's range as an arc from its low to its high, with a hand at the temperature now: in the temperatures' colours,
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
pub fn compass(c: &mut Canvas, (cx, cy): (f32, f32), from: f32, ink: Rgba, sub: Rgba) {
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
pub fn sun_path(c: &mut Canvas, t: &Theme, (cx, foot): (f32, f32), share: f32) {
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
pub fn moon_face(c: &mut Canvas, (cx, cy, r): (f32, f32, f32), lit: f32, right: bool) {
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

/// A day's colours, top to bottom: deep enough for white words
pub fn day_colours(day: &Day) -> (Rgba, Rgba, Rgba) {
    let (top, foot, light) = match day.sky {
        Sky::Clear | Sky::MostlyClear | Sky::PartlyCloudy if day.high >= 34.0 => (0xC2410C, 0x9A2A12, 0xFFB454),
        Sky::Clear | Sky::MostlyClear => (0x1F6FD6, 0x1B4DB5, 0x5FD0F5),
        Sky::PartlyCloudy => (0x3A73C4, 0x2B539E, 0x9ED0F5),
        Sky::MostlyCloudy | Sky::Cloudy | Sky::Fog => (0x5A7195, 0x42567A, 0xB7C8DF),
        Sky::LightRain | Sky::Rain | Sky::HeavyRain => (0x17708F, 0x1B3F86, 0x54D0D6),
        Sky::Storm => (0x6B3FC4, 0x3C2A86, 0xD98BF0),
        Sky::Snow | Sky::Sleet => (0x4A7FC0, 0x3A5C9C, 0xD4ECFF),
    };
    (hex(top), hex(foot), hex(light))
}

/// One day's card, drawn apart so its lights keep inside its corners
pub fn day_card(ui: &mut Ui, day: &Day, i: usize, h: f32, region: &symkit::prefs::Region, today: i64) -> Pixmap {
    let thai = ui.thai;
    let (top, foot, light) = day_colours(day);
    let mut c = Canvas::new(DAY_W, h, ui.c.scale);
    c.rect_gradient(0.0, 0.0, DAY_W, h, 0.0, top, foot);
    // A light of its own, where no words stand; never the same place twice in a row
    blob(&mut c, [if i % 2 == 0 { DAY_W * 0.9 } else { DAY_W * 0.12 }, h * 0.46, 62.0, 54.0], light, 0.62);
    let white = hex(0xFFFFFF);
    let (month, date) = date_of(day.day);
    let name = match day.day - today {
        0 => say(thai, "Today", "วันนี้").to_string(),
        _ => i18n::day(thai, (day.day + 4).rem_euclid(7) as usize).to_string(),
    };
    let laid = c.lay(ui.text, &name, Style::new(13.0, 18.0, 650), None);
    c.text(ui.text, &laid, 12.0, 10.0, white);
    let laid = c.lay(ui.text, &format!("{date} {}", i18n::month(thai, month as usize - 1)), Style::new(11.0, 15.0, 500), None);
    c.text(ui.text, &laid, 12.0, 28.0, white.alpha(0.86));
    let size = (h - 104.0).clamp(36.0, 52.0);
    sky::draw(&mut c, day.sky, false, true, [(DAY_W - size) / 2.0, 46.0 + (h - 104.0 - size) / 2.0, size]);
    let high = c.lay(ui.text, &degrees(day.high, region), Style::new(21.0, 26.0, 600).tracking(-0.02), None);
    c.text(ui.text, &high, 12.0, h - 53.0, white);
    let low = c.lay(ui.text, &degrees(day.low, region), Style::new(13.0, 18.0, 500), None);
    c.text(ui.text, &low, 14.0 + high.width, h - 47.0, white.alpha(0.86));
    if let Some(chance) = day.chance {
        let chance = [("chance", &*format!("{:.0}%", whole(chance)))];
        let snow = matches!(day.sky, Sky::Snow | Sky::Sleet);
        let words = if snow { i18n::sayf(thai, "Snow {chance}", "หิมะ {chance}", &chance) } else { i18n::sayf(thai, "Rain {chance}", "ฝน {chance}", &chance) };
        let laid = c.lay(ui.text, &words, Style::new(11.0, 15.0, 500), None);
        c.text(ui.text, &laid, 12.0, h - 25.0, white.alpha(0.9));
    }
    c.clip(&symkit::paint::rounded(0.0, 0.0, DAY_W, h, 14.0));
    c.pixmap
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG's contrast of white words on a colour
    fn white_on(c: Rgba) -> f32 {
        let part = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        1.05 / (0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b) + 0.05)
    }

    #[test]
    fn white_words_can_be_read_at_every_temperature() {
        for tenths in -300..=500 {
            let heart = glow(tenths as f32 / 10.0).0;
            assert!(white_on(heart) >= 4.5, "{} at {}", white_on(heart), tenths / 10);
        }
        assert!(glow(-10.0).0.b > glow(-10.0).0.r && glow(40.0).0.r > glow(40.0).0.b);
    }
}
