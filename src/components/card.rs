//! A card for each measure: its sign and name, its value now, and a small picture of it.

use symkit::{paint::Rgba, prelude::*};

use super::{
    dials::{compass, dial, moon_face, rain_bars, sparkline, sun_path},
    news, WHITE,
};
use crate::{
    measure::{speed, whole, Measure, Span},
    report::{moon, HOUR},
    scene::Scene,
    words::{air_name, phase_name, uv_name, wind_name},
};

pub const CARD_H: f32 = 122.0;

/// What a card stands for
#[derive(Clone, Copy, PartialEq)]
pub enum Card {
    Of(Measure),
    Daylight,
    Moon,
    Air,
}

impl Card {
    /// The card. The chosen one is a pane before the light, which has the colour `glow`.
    pub fn show(self, s: &Scene, chosen: bool, glow: Rgba) -> Node {
        let t = theme();
        let has_dial = self == Card::Of(Measure::Temperature);
        let card = column(|| {
            row(|| {
                icon(self.sign()).size(28, 28).corner_radius(14).background(t.cell);
                if has_dial {
                    text(self.name(s)).caption().medium();
                }
                spacer();
                self.corner(s);
                if let Card::Of(_) = self {
                    let open = icon(svg!("open")).icon_size(14).size(26, 26).corner_radius(13);
                    if chosen { open.background(WHITE).color(glow) } else { open.background(t.text).color(t.card) };
                }
            });
            if has_dial {
                return;
            }
            text(self.name(s)).caption().medium().max_lines(1);
            spacer();
            row(|| {
                let (value, unit) = self.value(s);
                text(value.unwrap_or("–".into())).title().medium().fit();
                text(unit).caption().secondary();
                spacer();
                self.picture(s, if chosen { WHITE } else { t.text });
            })
            .spacing(4)
            .align(End);
        });
        if let (true, Some(day), Some(now)) = (has_dial, s.today(), &s.current) {
            card.draw_behind(|c| {
                let (x, y) = c.at(c.width / 2.0, c.height - 26.0);
                dial(c.ui, (x, y, 43.0), day, now.temp, &s.region, chosen);
            });
        }
        let card = card.spacing(4).align(Fill).padding(13).height(CARD_H).corner_radius(16);
        match chosen {
            true => card.color(WHITE).background(glow.alpha(0.62)).border(1, WHITE.alpha(0.42)),
            false => card.background(t.card).border(1, t.hair),
        }
    }

    fn sign(self) -> &'static str {
        match self {
            Card::Of(Measure::Temperature) => svg!("temperature"),
            Card::Of(Measure::Wind) => svg!("wind"),
            Card::Of(Measure::Rain) => svg!("rain"),
            Card::Of(Measure::Humidity) => svg!("humidity"),
            Card::Of(Measure::Uv) => svg!("uv"),
            Card::Of(Measure::Pressure) => svg!("pressure"),
            Card::Daylight => svg!("daylight"),
            Card::Moon => svg!("moon"),
            Card::Air => svg!("air"),
        }
    }

    fn name(self, s: &Scene) -> String {
        match self {
            Card::Of(Measure::Wind) => {
                let name = Measure::Wind.name(s.thai);
                let from = s.current.as_ref().and_then(|now| now.from);
                from.map_or(name.into(), |from| format!("{name} · {}", wind_name(from, s.thai)))
            }
            Card::Of(measure) => measure.name(s.thai).into(),
            Card::Daylight => ("Daylight", "ช่วงกลางวัน").words(),
            Card::Moon => ("Moon", "ดวงจันทร์").words(),
            Card::Air => ("Fine dust PM2.5", "ฝุ่น PM2.5").words(),
        }
    }

    /// The value now, and its unit
    fn value(self, s: &Scene) -> (Option<String>, &'static str) {
        let (now, hour) = (s.current.as_ref(), s.hours().first());
        match self {
            Card::Of(measure) => {
                let value = match measure {
                    Measure::Wind => now.and_then(|n| n.wind).map(|w| speed(w, &s.region)),
                    Measure::Rain => hour.map(|h| h.chance),
                    Measure::Humidity => now.and_then(|n| n.humidity).or(hour.and_then(|h| h.humidity)),
                    Measure::Uv => hour.and_then(|h| if h.night { Some(0.0) } else { h.uv }),
                    Measure::Pressure => now.and_then(|n| n.pressure).or(hour.and_then(|h| h.pressure)),
                    Measure::Temperature => None,
                };
                (value.map(|v| format!("{:.0}", whole(v))), measure.unit(&s.region, s.thai))
            }
            Card::Daylight => {
                let long = s.today().and_then(|d| Some(d.sunset? - d.sunrise?));
                let said = |l: i64| filled(("{h}h {m}m", "{h} ชม. {m} น."), &[("h", &(l / HOUR).to_string()), ("m", &(l % HOUR / 60).to_string())]);
                (long.map(said), "")
            }
            Card::Moon => (Some(format!("{:.0}", moon(s.now).0 * 100.0)), "%"),
            Card::Air => (s.report.as_ref().and_then(|r| r.air.as_ref()).map(|air| format!("{:.0}", whole(air.pm25))), "µg/m³"),
        }
    }

    /// What it says at its upper right: when the sun sets, the moon's phase, how bad the dust is
    fn corner(self, s: &Scene) {
        match self {
            Card::Daylight => {
                let Some((rise, set)) = s.today().and_then(|d| Some((d.sunrise?, d.sunset?))) else { return };
                let words = match s.now < rise {
                    true => filled(("Sunrise {time}", "ขึ้น {time}"), &[("time", &s.time(rise))]),
                    false => filled(("Sunset {time}", "ตก {time}"), &[("time", &s.time(set))]),
                };
                text(words).caption().secondary();
            }
            Card::Moon => {
                let (lit, grows) = moon(s.now);
                // The Thai calendar's day, where the service gives it and the words are Thai
                let lunar = s.today().and_then(|d| d.lunar.clone()).filter(|_| s.thai);
                text(lunar.unwrap_or_else(|| phase_name(lit, grows, s.thai).into())).caption().secondary();
            }
            Card::Air => {
                if let Some(air) = s.report.as_ref().and_then(|r| r.air.as_ref()) {
                    let (words, how) = air_name(air, s.thai);
                    news(words, how);
                }
            }
            Card::Of(_) => {}
        }
    }

    /// The small picture at its lower right
    fn picture(self, s: &Scene, color: Rgba) {
        match self {
            Card::Of(Measure::Temperature) => {}
            Card::Of(Measure::Wind) => {
                if let Some(from) = s.current.as_ref().and_then(|now| now.from) {
                    compass(from, color);
                }
            }
            Card::Of(Measure::Rain) => {
                let chances: Vec<f32> = s.hours().iter().step_by(3).take(8).map(|h| h.chance).collect();
                rain_bars(&chances, color);
            }
            Card::Of(measure @ (Measure::Humidity | Measure::Pressure)) => {
                let marks = s.report.as_ref().map(|r| measure.marks(r, Span::Hours, s.now, &s.region)).unwrap_or_default();
                sparkline(&marks.iter().map(|m| m.value).collect::<Vec<_>>(), color);
            }
            Card::Of(Measure::Uv) => {
                if let Some(uv) = s.today().and_then(|d| d.uv) {
                    let words = filled(("{level} today", "วันนี้{level}"), &[("level", uv_name(uv, s.thai))]);
                    news(&words, if uv >= 5.5 { 3 } else if uv >= 2.5 { 2 } else { 1 });
                }
            }
            Card::Daylight => {
                if let Some((rise, set)) = s.today().and_then(|d| Some((d.sunrise?, d.sunset?))) {
                    sun_path((s.now - rise) as f32 / (set - rise).max(1) as f32);
                }
            }
            Card::Moon => {
                let (lit, grows) = moon(s.now);
                moon_face(lit, grows != s.south);
            }
            Card::Air => {
                if let Some(air) = s.report.as_ref().and_then(|r| r.air.as_ref()) {
                    let km = format!("{:.0}", air.km.max(1.0));
                    text(filled(("{km} km away", "ห่าง {km} กม."), &[("km", &km)])).caption().max_lines(1).secondary();
                }
            }
        }
    }
}
