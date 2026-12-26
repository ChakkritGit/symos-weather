//! The window's ground: a light behind the chosen card, in the temperature's colour.

use std::{cell::RefCell, rc::Rc};

use symkit::{
    paint::{hex, Canvas, Rgba},
    theme::Theme,
};
use tiny_skia::{GradientStop, Paint, Pixmap, Point, RadialGradient, Rect, SpreadMode, Transform};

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
