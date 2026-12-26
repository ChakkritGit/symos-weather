//! What the sky does: its kinds, their names, and a picture of each in the system's own two materials, a coloured
//! shape behind a frosted pane, as the app icons.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use symkit::{
    i18n,
    paint::{blur, hex, svg_path, Canvas, Rgba},
};
use tiny_skia::{Pixmap, Transform};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sky {
    #[default]
    Clear,
    MostlyClear,
    PartlyCloudy,
    MostlyCloudy,
    Cloudy,
    Fog,
    LightRain,
    Rain,
    HeavyRain,
    Storm,
    Sleet,
    Snow,
}

impl Sky {
    /// A code of Thai Weather's (backend/app/extras/conditions.py there)
    pub fn of_code(code: &str) -> Option<Sky> {
        Some(match code {
            "clear" => Sky::Clear,
            "mostly_clear" => Sky::MostlyClear,
            "partly_cloudy" => Sky::PartlyCloudy,
            "mostly_cloudy" => Sky::MostlyCloudy,
            "cloudy" => Sky::Cloudy,
            "fog" => Sky::Fog,
            "drizzle" => Sky::LightRain,
            "rain" => Sky::Rain,
            "heavy_rain" => Sky::HeavyRain,
            "thunderstorm" => Sky::Storm,
            _ => return None,
        })
    }

    /// A WMO weather code, as Open-Meteo gives them
    pub fn of_wmo(code: i64) -> Sky {
        match code {
            0 => Sky::Clear,
            1 => Sky::MostlyClear,
            2 => Sky::PartlyCloudy,
            45 | 48 => Sky::Fog,
            51 | 53 | 55 | 61 | 80 => Sky::LightRain,
            63 | 81 => Sky::Rain,
            65 | 82 => Sky::HeavyRain,
            56 | 57 | 66 | 67 => Sky::Sleet,
            71 | 73 | 75 | 77 | 85 | 86 => Sky::Snow,
            95 | 96 | 99 => Sky::Storm,
            _ => Sky::Cloudy,
        }
    }

    pub fn name(self, thai: bool) -> &'static str {
        let s = |en: &'static str, th: &'static str| i18n::say(thai, en, th);
        match self {
            Sky::Clear => s("Clear", "ท้องฟ้าแจ่มใส"),
            Sky::MostlyClear => s("Mostly clear", "ท้องฟ้าโปร่ง"),
            Sky::PartlyCloudy => s("Partly cloudy", "มีเมฆบางส่วน"),
            Sky::MostlyCloudy => s("Mostly cloudy", "เมฆมาก"),
            Sky::Cloudy => s("Cloudy", "เมฆครึ้ม"),
            Sky::Fog => s("Fog", "หมอก"),
            Sky::LightRain => s("Light rain", "ฝนเล็กน้อย"),
            Sky::Rain => s("Rain", "ฝน"),
            Sky::HeavyRain => s("Heavy rain", "ฝนหนัก"),
            Sky::Storm => s("Thunderstorms", "ฝนฟ้าคะนอง"),
            Sky::Sleet => s("Sleet", "ฝนปนหิมะ"),
            Sky::Snow => s("Snow", "หิมะ"),
        }
    }

    /// Something falls
    pub fn wet(self) -> bool {
        matches!(self, Sky::LightRain | Sky::Rain | Sky::HeavyRain | Sky::Storm | Sky::Sleet | Sky::Snow)
    }
}

/// The shapes, on a box of 100. The cloud and the sun are the app icon's (docs/icons/icons.mjs).
const CLOUD: &str = "M38 73a12.5 12.5 0 0 1-1.3-24.9a17.5 17.5 0 0 1 33.8-1.6A13.3 13.3 0 0 1 67.5 73z";
const MOON: &str = "M55 29a20 20 0 1 0 14 29a17 17 0 0 1-14-29z";
const BOLT: &str = "M54.5 62l-11 15.5h8.6l-3.4 12.5l13.8-17.5h-8.6l5-10.5z";
/// What of that box a picture shows: a corner and a side
const SEEN: (f32, f32, f32) = (16.0, 15.8, 70.0);

type Key = (Sky, bool, bool, u32);

thread_local!(static PICTURES: RefCell<HashMap<Key, Rc<Pixmap>>> = RefCell::default());

/// The picture of a sky, `size` on a side with its corner at (x, y)
pub fn draw(c: &mut Canvas, sky: Sky, night: bool, dark: bool, [x, y, size]: [f32; 3]) {
    let key = (sky, night, dark, (size * c.scale).round() as u32);
    let picture = PICTURES.with_borrow_mut(|all| all.entry(key).or_insert_with(|| Rc::new(paint(sky, night, dark, size, c.scale))).clone());
    c.put(&picture, x, y);
}

fn paint(sky: Sky, night: bool, dark: bool, size: f32, scale: f32) -> Pixmap {
    let k = size / SEEN.2;
    let whole = 100.0 * k;
    // Where the box of 100 lies so that its seen part fills the picture
    let at = |dx: f32, dy: f32| ((dx - SEEN.0) * k, (dy - SEEN.1) * k);
    let mut c = Canvas::new(size, size, scale);
    let sun = (hex(0xFFD36E), hex(0xFF9A2B));
    let moon = if dark { (hex(0xE4E9FF), hex(0xA9B6F2)) } else { (hex(0xA9B5EE), hex(0x6474CF)) };
    let disc = |c: &mut Canvas, cx: f32, cy: f32, r: f32| {
        let d = format!("M{} {cy}a{r} {r} 0 1 0 {} 0a{r} {r} 0 1 0 -{} 0z", cx - r, 2.0 * r, 2.0 * r);
        let (x, y) = at(0.0, 0.0);
        c.icon_gradient(&d, x, y, whole, 100.0, sun.0, sun.1);
    };

    if matches!(sky, Sky::Clear | Sky::MostlyClear) {
        let (x, y) = at(0.0, 0.0);
        if night {
            c.icon_gradient(MOON, x, y, whole, 100.0, moon.0, moon.1);
        } else {
            disc(&mut c, 51.0, 50.0, 16.5);
            let rays: String = (0..8)
                .map(|i| {
                    let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    format!("M{} {}L{} {}", 51.0 + 24.0 * cos, 50.0 + 24.0 * sin, 51.0 + 29.0 * cos, 50.0 + 29.0 * sin)
                })
                .collect();
            c.icon(&rays, x, y, whole, 100.0, Some(4.6), hex(0xFFB03F));
        }
        return c.pixmap;
    }

    // What stands behind the cloud: the sun or the moon, less of it the more cloud there is
    let falling = sky.wet();
    let lift = if falling || sky == Sky::Fog { -9.0 } else { 0.0 };
    if sky == Sky::PartlyCloudy {
        if night {
            let (x, y) = at(-10.0, -9.0);
            c.icon_gradient(MOON, x, y, whole, 100.0, moon.0, moon.1);
        } else {
            disc(&mut c, 40.0, 38.0, 17.5);
        }
    } else if sky == Sky::MostlyCloudy {
        if night {
            let (x, y) = at(-4.0, -9.0);
            c.icon_gradient(MOON, x, y, whole, 100.0, moon.0, moon.1);
        } else {
            disc(&mut c, 44.0, 40.0, 14.0);
        }
    }
    let heavy = matches!(sky, Sky::HeavyRain | Sky::Storm);
    let pane = match (dark, heavy) {
        (false, false) => (hex(0xE3E9F2), hex(0xB4C0D3)),
        (false, true) => (hex(0xB9C4D6), hex(0x8492AB)),
        (true, false) => (hex(0xB9C3D4), hex(0x7C889D)),
        (true, true) => (hex(0x8E9AB0), hex(0x596479)),
    };
    if sky == Sky::Cloudy {
        // A second cloud behind the first
        let (x, y) = at(5.0, -13.0);
        let back = if dark { (hex(0x7F8BA1), hex(0x626D82)) } else { (hex(0xC3CDDD), hex(0xA3B0C6)) };
        c.icon_gradient(CLOUD, x, y, whole, 100.0, back.0, back.1);
    }
    let (x, y) = if sky == Sky::Cloudy { at(-7.0, 2.0) } else { at(0.0, lift) };
    let Some(outline) = svg_path(CLOUD).and_then(|p| p.transform(Transform::from_scale(k, k).post_translate(x, y))) else { return c.pixmap };
    // Frost: what lies behind, blurred, under the cloud's own veil
    let mut frost = Canvas { pixmap: c.pixmap.clone(), scale };
    blur(&mut frost.pixmap, 4.2 * k * scale);
    frost.clip(&outline);
    c.erase_path(&outline);
    c.put(&frost.pixmap, 0.0, 0.0);
    c.icon_gradient(CLOUD, x, y, whole, 100.0, pane.0.alpha(0.82), pane.1.alpha(0.9));

    let (x, y) = at(0.0, 0.0);
    let water = if dark { hex(0x7DB4FF) } else { hex(0x3D82F6) };
    let ice = if dark { hex(0xD6E8FF) } else { hex(0x6FA9EE) };
    let mut strokes = |d: &str, width: f32, ink: Rgba| c.icon(d, x, y, whole, 100.0, Some(width), ink);
    match sky {
        Sky::LightRain => strokes("M44 71.5l-1.6 5M59 71.5l-1.6 5", 4.6, water),
        Sky::Rain => strokes("M39.5 71.5l-3 9M53 71.5l-3 9M66.5 71.5l-3 9", 4.6, water),
        Sky::HeavyRain => strokes("M37 71l-4 12M48 71l-4 12M59 71l-4 12M70 71l-4 12", 4.6, water),
        Sky::Sleet => {
            strokes("M41 71.5l-2.4 7.5M65 71.5l-2.4 7.5", 4.6, water);
            strokes("M52 74h.01M50.5 82h.01", 6.4, ice);
        }
        Sky::Snow => strokes("M38 73.5h.01M52 73.5h.01M66 73.5h.01M45 82h.01M59 82h.01", 6.2, ice),
        Sky::Fog => strokes("M31 72.5h38M37 81h34", 4.4, if dark { hex(0x8995AB) } else { hex(0xA8B5CA) }),
        Sky::Storm => {
            let (x, y) = at(0.0, -6.0);
            c.icon_gradient(BOLT, x, y, whole, 100.0, sun.0, sun.1);
        }
        _ => {}
    }
    c.pixmap
}

/// The colour of a temperature in degrees Celsius: blue for frost, green for mild, orange and red for heat
pub fn heat(celsius: f32) -> Rgba {
    const STOPS: [(f32, u32); 8] = [
        (-10.0, 0x6B8CFF),
        (0.0, 0x56A8F5),
        (10.0, 0x4CC0C0),
        (18.0, 0x6CC58B),
        (24.0, 0xE9C24A),
        (30.0, 0xF59B3D),
        (36.0, 0xEC6A45),
        (42.0, 0xD8434E),
    ];
    let above = STOPS.iter().position(|s| celsius < s.0);
    match above {
        Some(0) => hex(STOPS[0].1),
        None => hex(STOPS[STOPS.len() - 1].1),
        Some(i) => {
            let ((t0, a), (t1, b)) = (STOPS[i - 1], STOPS[i]);
            hex(a).mix(hex(b), (celsius - t0) / (t1 - t0))
        }
    }
}
