//! What the window says in words: the sky to come, the wind, the sun's strength, the dust, the moon.

use symkit::i18n;

use crate::{
    fetch::Trouble,
    report::{Air, Outlook, DAY, HOUR},
    say,
    sky::Sky,
};

/// The next day in a sentence
pub fn outlook(o: Outlook, sky: Sky, clock: impl Fn(i64) -> String, thai: bool) -> String {
    let snow = matches!(sky, Sky::Snow | Sky::Sleet);
    let filled = |en: &str, th: &str, values: &[(&str, &str)]| i18n::sayf(thai, en, th, values);
    let percent = |v: f32| format!("{:.0}%", (v / 5.0).round() * 5.0);
    match o {
        Outlook::Dry => say(thai, "No rain expected in the next 24 hours", "ไม่น่ามีฝนใน 24 ชั่วโมงข้างหน้า").to_string(),
        Outlook::Slight(chance, at) => {
            filled("A small chance of rain, up to {chance} around {time}", "มีโอกาสฝนเล็กน้อย มากสุด {chance} ราว {time}", &[("chance", &percent(chance)), ("time", &clock(at))])
        }
        Outlook::Coming(chance, at) => filled("Rain likely from about {time} ({chance})", "ฝนน่าจะตกตั้งแต่ราว {time} ({chance})", &[("time", &clock(at)), ("chance", &percent(chance))]),
        Outlook::Falling(Some(at)) if snow => filled("Snow until about {time}", "หิมะตกจนถึงราว {time}", &[("time", &clock(at))]),
        Outlook::Falling(Some(at)) => filled("Rain until about {time}", "ฝนตกจนถึงราว {time}", &[("time", &clock(at))]),
        Outlook::Falling(None) if snow => say(thai, "Snow for the next 24 hours", "หิมะตกตลอด 24 ชั่วโมงข้างหน้า").to_string(),
        Outlook::Falling(None) => say(thai, "Rain for the next 24 hours", "ฝนตกตลอด 24 ชั่วโมงข้างหน้า").to_string(),
    }
}

pub fn trouble(why: Trouble, thai: bool) -> &'static str {
    let s = |en: &'static str, th: &'static str| i18n::say(thai, en, th);
    match why {
        Trouble::Offline => s("The weather service was not reached. Check the network.", "ติดต่อบริการสภาพอากาศไม่ได้ ตรวจดูเครือข่าย"),
        Trouble::Busy => s("The weather service is busy. It is asked again in a minute.", "บริการสภาพอากาศไม่ว่าง จะถามใหม่ในอีกหนึ่งนาที"),
        Trouble::Broken => s("The weather service gave no forecast for this place.", "บริการสภาพอากาศไม่มีพยากรณ์ของที่นี่"),
    }
}

/// The time at the place, as the region writes it
pub fn clock_text(at: i64, offset: i64, region: &symkit::prefs::Region, thai: bool) -> String {
    let s = (at + offset).rem_euclid(DAY);
    region.time((s / HOUR) as i32, (s % HOUR / 60) as i32, thai)
}

/// An hour of the day: "16:00", or "4 PM"
pub fn hour_text(at: i64, offset: i64, region: &symkit::prefs::Region, thai: bool) -> String {
    let text = clock_text(at - (at + offset).rem_euclid(HOUR), offset, region, thai);
    if region.hour24 { text } else { text.replacen(":00", "", 1) }
}

pub fn wind_name(from: f32, thai: bool) -> &'static str {
    const NAMES: [(&str, &str); 8] = [
        ("north", "เหนือ"),
        ("north-east", "ตะวันออกเฉียงเหนือ"),
        ("east", "ตะวันออก"),
        ("south-east", "ตะวันออกเฉียงใต้"),
        ("south", "ใต้"),
        ("south-west", "ตะวันตกเฉียงใต้"),
        ("west", "ตะวันตก"),
        ("north-west", "ตะวันตกเฉียงเหนือ"),
    ];
    let (en, th) = NAMES[(from / 45.0).round().rem_euclid(8.0) as usize % 8];
    i18n::say(thai, en, th)
}

pub fn uv_name(uv: f32, thai: bool) -> &'static str {
    let s = |en: &'static str, th: &'static str| i18n::say(thai, en, th);
    match uv.round() as i32 {
        ..=2 => s("Low", "ต่ำ"),
        3..=5 => s("Moderate", "ปานกลาง"),
        6..=7 => s("High", "สูง"),
        8..=10 => s("Very high", "สูงมาก"),
        _ => s("Extreme", "สูงจัด"),
    }
}

/// The dust's level, and whether it is good (1), so-so (2) or bad (3) news
pub fn air_name(air: &Air, thai: bool) -> (&'static str, u8) {
    let s = |en: &'static str, th: &'static str| i18n::say(thai, en, th);
    match air.level {
        0 | 1 => (s("Very good", "ดีมาก"), 1),
        2 => (s("Good", "ดี"), 1),
        3 => (s("Moderate", "ปานกลาง"), 2),
        4 => (s("Unhealthy for some", "เริ่มมีผลต่อสุขภาพ"), 3),
        _ => (s("Unhealthy", "มีผลต่อสุขภาพ"), 3),
    }
}

pub fn phase_name(lit: f32, grows: bool, thai: bool) -> &'static str {
    let s = |en: &'static str, th: &'static str| i18n::say(thai, en, th);
    match (lit, grows) {
        (..0.03, _) => s("New", "เดือนมืด"),
        (0.97.., _) => s("Full", "เต็มดวง"),
        (_, true) => s("Waxing", "ข้างขึ้น"),
        (_, false) => s("Waning", "ข้างแรม"),
    }
}
