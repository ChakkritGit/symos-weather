//! What the sky does: its kinds, their names and their pictures (assets/icons/skies).

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use symkit::{
    icons, i18n,
    paint::{hex, Canvas, Rgba},
    svg,
};
use tiny_skia::Pixmap;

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

    /// Its picture by day or by night, in the light or the dark look
    pub fn picture(self, night: bool, dark: bool) -> &'static str {
        macro_rules! looks {
            ($name:literal) => {
                if dark { svg!(concat!($name, "-dark")) } else { svg!($name) }
            };
        }
        match (self, night) {
            (Sky::Clear | Sky::MostlyClear, false) => looks!("skies/clear"),
            (Sky::Clear | Sky::MostlyClear, true) => looks!("skies/clear-night"),
            (Sky::PartlyCloudy, false) => looks!("skies/partly-cloudy"),
            (Sky::PartlyCloudy, true) => looks!("skies/partly-cloudy-night"),
            (Sky::MostlyCloudy, false) => looks!("skies/mostly-cloudy"),
            (Sky::MostlyCloudy, true) => looks!("skies/mostly-cloudy-night"),
            (Sky::Cloudy, _) => looks!("skies/cloudy"),
            (Sky::Fog, _) => looks!("skies/fog"),
            (Sky::LightRain, _) => looks!("skies/light-rain"),
            (Sky::Rain, _) => looks!("skies/rain"),
            (Sky::HeavyRain, _) => looks!("skies/heavy-rain"),
            (Sky::Storm, _) => looks!("skies/storm"),
            (Sky::Sleet, _) => looks!("skies/sleet"),
            (Sky::Snow, _) => looks!("skies/snow"),
        }
    }

    /// Something falls
    pub fn wet(self) -> bool {
        matches!(self, Sky::LightRain | Sky::Rain | Sky::HeavyRain | Sky::Storm | Sky::Sleet | Sky::Snow)
    }
}

type Key = (Sky, bool, bool, u32);

thread_local!(static PICTURES: RefCell<HashMap<Key, Option<Rc<Pixmap>>>> = RefCell::default());

/// The picture of a sky on a canvas of one's own, `size` on a side with its corner at (x, y). The desktop's widget uses
/// it too (symshell).
pub fn draw(c: &mut Canvas, sky: Sky, night: bool, dark: bool, [x, y, size]: [f32; 3]) {
    let px = (size * c.scale).round() as u32;
    let made = || icons::from_svg(sky.picture(night, dark), px).map(Rc::new);
    let picture = PICTURES.with_borrow_mut(|all| all.entry((sky, night, dark, px)).or_insert_with(made).clone());
    if let Some(picture) = picture {
        c.put(&picture, x, y);
    }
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
