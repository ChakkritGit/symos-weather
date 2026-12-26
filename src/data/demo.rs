//! `weather demo STATE`: invented weather for previews. Nobody is asked and nothing is kept.

use std::{f32::consts::TAU, time::Instant};

use crate::{
    fetch::Trouble,
    measure::{Measure, Span},
    places::{bangkok, Place},
    report::{Air, Day, Hour, Now, Report, Source, DAY, HOUR},
    sky::Sky,
    Kept, Weather,
};

/// 25 December 2026, 13:24 in Thailand
const NOW: i64 = 1_798_179_840;

/// A place's weather in a few figures; the rest follows from them
struct Scene {
    name: (&'static str, &'static str),
    at: (f64, f64),
    country: &'static str,
    /// Hours the place's clock is ahead of UTC
    ahead: i64,
    /// Relative humidity, wind in km/h and where it comes from, pressure
    air: (f32, f32, f32, f32),
    uv: f32,
    sun: (f32, f32),
    dust: Option<f32>,
    /// From how many hours ahead it rains, and for how long
    wet: Option<(f32, f32)>,
    /// Each day's sky, low, high and chance of rain, from today
    days: [(Sky, f32, f32, f32); 10],
}

fn scenes() -> [Scene; 5] {
    use Sky::*;
    [
        Scene {
            name: ("Chiang Mai", "เชียงใหม่"),
            at: (18.79, 98.98),
            country: "TH",
            ahead: 7,
            air: (52.0, 9.0, 45.0, 1014.0),
            uv: 7.4,
            sun: (6.85, 17.8),
            dust: Some(31.0),
            wet: None,
            days: [
                (Clear, 14.0, 28.4, 0.0),
                (MostlyClear, 14.6, 28.9, 0.0),
                (Clear, 15.1, 29.6, 5.0),
                (PartlyCloudy, 16.4, 30.2, 10.0),
                (MostlyCloudy, 17.8, 29.1, 35.0),
                (LightRain, 18.2, 26.4, 60.0),
                (PartlyCloudy, 16.0, 27.0, 20.0),
                (MostlyClear, 14.2, 27.6, 5.0),
                (Clear, 13.4, 28.0, 0.0),
                (Clear, 13.0, 28.8, 0.0),
            ],
        },
        Scene {
            name: ("Bangkok", "กรุงเทพมหานคร"),
            at: (13.75, 100.52),
            country: "TH",
            ahead: 7,
            air: (58.0, 12.0, 20.0, 1012.0),
            uv: 8.2,
            sun: (6.62, 17.93),
            dust: Some(42.0),
            wet: None,
            days: [
                (PartlyCloudy, 23.0, 33.6, 10.0),
                (Clear, 22.4, 34.2, 5.0),
                (Clear, 22.8, 34.6, 0.0),
                (PartlyCloudy, 23.9, 34.1, 15.0),
                (Storm, 24.8, 32.0, 70.0),
                (Rain, 24.1, 30.8, 65.0),
                (MostlyCloudy, 23.5, 31.4, 30.0),
                (PartlyCloudy, 22.6, 32.3, 10.0),
                (Clear, 21.7, 32.8, 0.0),
                (Clear, 21.4, 33.0, 0.0),
            ],
        },
        Scene {
            name: ("Phuket", "ภูเก็ต"),
            at: (7.89, 98.40),
            country: "TH",
            ahead: 7,
            air: (84.0, 21.0, 250.0, 1008.0),
            uv: 4.1,
            sun: (6.6, 18.2),
            dust: Some(11.0),
            wet: Some((-2.0, 7.0)),
            days: [
                (Rain, 24.6, 28.8, 85.0),
                (Storm, 24.2, 28.1, 90.0),
                (HeavyRain, 24.0, 27.4, 95.0),
                (LightRain, 24.7, 29.6, 60.0),
                (MostlyCloudy, 25.2, 30.8, 40.0),
                (PartlyCloudy, 25.4, 31.6, 25.0),
                (PartlyCloudy, 25.1, 31.9, 20.0),
                (Clear, 24.8, 32.2, 10.0),
                (Clear, 24.6, 32.4, 5.0),
                (MostlyClear, 24.9, 32.1, 10.0),
            ],
        },
        Scene {
            name: ("Sapporo", "ซัปโปโร"),
            at: (43.06, 141.35),
            country: "JP",
            ahead: 9,
            air: (78.0, 16.0, 315.0, 1003.0),
            uv: 0.9,
            sun: (7.07, 16.08),
            dust: None,
            wet: Some((-3.0, 13.0)),
            days: [
                (Snow, -6.2, -1.4, 80.0),
                (Snow, -7.0, -2.1, 75.0),
                (MostlyCloudy, -8.8, -2.6, 30.0),
                (PartlyCloudy, -9.4, -1.8, 20.0),
                (Sleet, -3.2, 2.4, 70.0),
                (Cloudy, -4.0, 1.1, 40.0),
                (Snow, -6.6, -1.9, 65.0),
                (Clear, -10.3, -3.0, 5.0),
                (MostlyClear, -9.1, -2.2, 10.0),
                (Snow, -5.8, -0.9, 60.0),
            ],
        },
        Scene {
            name: ("London", "ลอนดอน"),
            at: (51.51, -0.13),
            country: "GB",
            ahead: 0,
            air: (88.0, 14.0, 225.0, 1019.0),
            uv: 0.6,
            sun: (8.08, 15.93),
            dust: None,
            wet: None,
            days: [
                (Fog, 3.1, 7.4, 15.0),
                (Cloudy, 4.0, 8.2, 25.0),
                (LightRain, 5.6, 9.8, 65.0),
                (Rain, 6.1, 10.3, 80.0),
                (MostlyCloudy, 4.4, 8.6, 30.0),
                (PartlyCloudy, 2.2, 7.0, 10.0),
                (Clear, -0.6, 5.1, 5.0),
                (Clear, -1.2, 4.4, 5.0),
                (Fog, 0.3, 5.8, 15.0),
                (Cloudy, 3.0, 7.7, 25.0),
            ],
        },
    ]
}

impl Scene {
    fn place(&self) -> Place {
        let thailand = self.country == "TH";
        let area = if thailand { ("Thailand", "ประเทศไทย") } else { ("", "") };
        Place {
            name: (self.name.0.into(), self.name.1.into()),
            area: (area.0.into(), area.1.into()),
            lat: self.at.0,
            lon: self.at.1,
            country: self.country.into(),
        }
    }

    fn hour(&self, at: i64, now: i64) -> Hour {
        let offset = self.ahead * HOUR;
        let clock = (at + offset).rem_euclid(DAY) as f32 / HOUR as f32;
        let i = ((at + offset).div_euclid(DAY) - (now + offset).div_euclid(DAY)).clamp(0, 9) as usize;
        let (sky, low, high, chance) = self.days[i];
        // Warmest about three in the afternoon
        let warm = 0.5 + 0.5 * ((clock - 15.0) / 24.0 * TAU).cos();
        let night = clock < self.sun.0 || clock >= self.sun.1;
        let ahead = (at - now) as f32 / HOUR as f32;
        let rains = self.wet.is_some_and(|(from, long)| (from..from + long).contains(&ahead));
        let chance = match self.wet {
            Some((from, long)) => (chance - 7.0 * (ahead - (from + long / 2.0)).abs()).max(chance * 0.2),
            None => chance * (0.4 + 0.6 * warm),
        };
        let dry = match sky {
            s if s.wet() && self.wet.is_some() && !rains => Sky::MostlyCloudy,
            s => s,
        };
        let day = ((clock - self.sun.0) / (self.sun.1 - self.sun.0)).clamp(0.0, 1.0);
        Hour {
            at,
            temp: low + (high - low) * warm,
            sky: dry,
            night,
            chance: (chance / 5.0).round() * 5.0,
            rain: if rains { 1.4 } else { 0.0 },
            wind: Some(self.air.1 * (0.55 + 0.6 * warm) + 1.5 * (ahead * 1.3).sin()),
            humidity: Some((self.air.0 + 22.0 * (0.62 - warm)).clamp(20.0, 99.0)),
            uv: Some(self.uv * (day * TAU / 2.0).sin().max(0.0)),
            pressure: Some(self.air.3 + 1.6 * (clock / 12.0 * TAU).sin()),
        }
    }

    fn report(&self, now: i64) -> Report {
        let offset = self.ahead * HOUR;
        let hours: Vec<Hour> = (0..48).map(|i| self.hour(now - now.rem_euclid(HOUR) + i * HOUR, now)).collect();
        let today = (now + offset).div_euclid(DAY);
        let days = self.days.iter().enumerate().map(|(i, (sky, low, high, chance))| {
            let midnight = (today + i as i64) * DAY - offset;
            Day {
                day: today + i as i64,
                sky: *sky,
                low: *low,
                high: *high,
                chance: Some(*chance),
                rain: Some(if sky.wet() { chance / 9.0 } else { 0.0 }),
                uv: Some(self.uv * if sky.wet() { 0.6 } else { 1.0 }),
                wind: Some(self.air.1 * (1.1 + 0.3 * (i as f32 * 1.7).sin())),
                humidity: Some((self.air.0 + 9.0 * (i as f32 * 1.3).sin()).clamp(20.0, 99.0)),
                pressure: Some(self.air.3 + 3.0 * (i as f32 * 0.9).sin()),
                sunrise: Some(midnight + (self.sun.0 * HOUR as f32) as i64),
                sunset: Some(midnight + (self.sun.1 * HOUR as f32) as i64),
                lunar: (self.country == "TH").then(|| format!("แรม {} ค่ำ เดือน 1", i + 1)),
            }
        });
        let h = &hours[0];
        let feels = h.temp + if h.temp > 26.0 { 2.6 } else { -3.0 };
        let current = Now {
            at: now - 4 * 60,
            temp: h.temp,
            feels: Some(feels),
            sky: h.sky,
            night: h.night,
            humidity: h.humidity,
            dew: Some(h.temp - 9.0),
            wind: h.wind,
            from: Some(self.air.2),
            gust: h.wind.map(|w| w * 1.7),
            pressure: h.pressure,
        };
        let level = |pm25: f32| match pm25 {
            ..=15.0 => 1,
            ..=25.0 => 2,
            ..=37.5 => 3,
            ..=75.0 => 4,
            _ => 5,
        };
        Report {
            source: if self.country == "TH" { Source::ThaiWeather } else { Source::OpenMeteo },
            offset,
            now: current,
            days: days.collect(),
            hours,
            air: self.dust.map(|pm25| Air { pm25, level: level(pm25), station: Default::default(), km: 3.0 }),
        }
    }
}

/// `clear`, `hot`, `rain`, `snow`, `fog`, `night`, `days`, `search`, `nothing`, `loading`, `offline`, or a measure
/// (`wind`, `chance`, `humidity`, `uv`); then the window's size as `640x700`, and how much larger the text is
pub fn app(state: &str, rest: &[String]) -> Weather {
    let scenes = scenes();
    let now = if state == "night" { NOW + 8 * HOUR } else { NOW };
    let mut app = Weather::with(scenes.iter().map(Scene::place).collect(), 0);
    app.demo = Some(now);
    for word in rest {
        match word.split_once('x').map(|(w, h)| (w.parse(), h.parse())) {
            Some((Ok(w), Ok(h))) => app.size = (w, h),
            _ => app.zoom = word.parse().ok(),
        }
    }
    for scene in &scenes {
        app.kept.insert(scene.place().key(), Kept { report: scene.report(now).into(), asked: std::time::SystemTime::now() });
    }
    app.shown = match state {
        "hot" | "night" | "offline" | "loading" => 1,
        "rain" | "chance" => 2,
        "snow" => 3,
        "fog" => 4,
        _ => 0,
    };
    app.measure = match state {
        "wind" | "clear" => Measure::Wind,
        "chance" | "rain" => Measure::Rain,
        "humidity" => Measure::Humidity,
        "uv" | "hot" => Measure::Uv,
        _ => Measure::Temperature,
    };
    if state == "days" {
        app.span = Span::Days;
    }
    let shown = app.places[app.shown].key();
    match state {
        "loading" => {
            app.kept.remove(&shown);
            app.asking.insert(shown);
        }
        "offline" => {
            app.kept.remove(&shown);
            app.failed.insert(shown, (Instant::now(), Trouble::Offline));
        }
        "search" | "nothing" => {
            app.search.words = if state == "search" { "ban" } else { "zzz" }.into();
            let place = |en: &str, th: &str, area: (&str, &str), country: &str| Place {
                name: (en.into(), th.into()),
                area: (area.0.into(), area.1.into()),
                country: country.into(),
                ..bangkok()
            };
            let found = vec![
                place("Bangkok", "กรุงเทพมหานคร", ("Thailand", "ประเทศไทย"), "TH"),
                place("Ban Tak", "บ้านตาก", ("Tak", "ตาก"), "TH"),
                place("Bandung", "บันดุง", ("West Java, Indonesia", "ชวาตะวันตก อินโดนีเซีย"), "ID"),
                place("Bangalore", "บังคาลอร์", ("Karnataka, India", "กรณาฏกะ อินเดีย"), "IN"),
                place("Banff", "แบมฟ์", ("Alberta, Canada", "แอลเบอร์ตา แคนาดา"), "CA"),
            ];
            app.search.found = Some(Ok(if state == "search" { found } else { Vec::new() }));
        }
        _ => {}
    }
    app
}
