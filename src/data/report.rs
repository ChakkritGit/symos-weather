//! What a service says about one place, in one shape whichever service it was: degrees Celsius, km/h, millimetres and
//! percent, times in seconds since 1970 and the place's own offset from UTC. Thai Weather (its public API) answers
//! for Thailand, Open-Meteo for everywhere else.

use serde_json::Value;

use crate::sky::Sky;

pub const HOUR: i64 = 3600;
pub const DAY: i64 = 24 * HOUR;
/// Where a kept report of Thai Weather's has the daily means that came from Open-Meteo
pub const MEANS: &str = "open_meteo_means";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    ThaiWeather,
    OpenMeteo,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub at: i64,
    pub temp: f32,
    pub feels: Option<f32>,
    pub sky: Sky,
    pub night: bool,
    pub humidity: Option<f32>,
    pub dew: Option<f32>,
    pub wind: Option<f32>,
    /// Where the wind comes from, in degrees clockwise from north
    pub from: Option<f32>,
    pub gust: Option<f32>,
    pub pressure: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hour {
    pub at: i64,
    pub temp: f32,
    pub sky: Sky,
    pub night: bool,
    pub chance: f32,
    pub rain: f32,
    pub wind: Option<f32>,
    pub humidity: Option<f32>,
    pub uv: Option<f32>,
    pub pressure: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    /// Days since 1970 on the place's calendar
    pub day: i64,
    pub sky: Sky,
    pub low: f32,
    pub high: f32,
    pub chance: Option<f32>,
    pub rain: Option<f32>,
    pub uv: Option<f32>,
    pub wind: Option<f32>,
    /// The day's means
    pub humidity: Option<f32>,
    pub pressure: Option<f32>,
    pub sunrise: Option<i64>,
    pub sunset: Option<i64>,
    /// The day of the Thai lunar calendar, in Thai
    pub lunar: Option<String>,
}

/// Fine dust as the nearest station measured it
#[derive(Clone, Debug, PartialEq)]
pub struct Air {
    pub pm25: f32,
    /// 1 very good to 5 harmful, on the Pollution Control Department's scale
    pub level: u8,
    pub station: (String, String),
    pub km: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub source: Source,
    /// Seconds the place's clock is ahead of UTC
    pub offset: i64,
    pub now: Now,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
    pub air: Option<Air>,
}

/// Rain that a person would call rain
const WET_MM: f32 = 0.1;

/// The next day in one line
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outlook {
    Dry,
    /// A small chance, at most so much, at that hour
    Slight(f32, i64),
    /// Likely from that hour, with its chance
    Coming(f32, i64),
    /// Falling now, until that hour if it ends within the day
    Falling(Option<i64>),
}

impl Report {
    /// The hours from the one `now` lies in, a day of them and the hour that closes it
    pub fn next(&self, now: i64) -> &[Hour] {
        let from = self.hours.iter().position(|h| h.at + HOUR > now).unwrap_or(self.hours.len());
        &self.hours[from..(from + 25).min(self.hours.len())]
    }

    /// The days from today on the place's calendar
    pub fn coming(&self, now: i64) -> &[Day] {
        let today = (now + self.offset).div_euclid(DAY);
        let from = self.days.iter().position(|d| d.day >= today).unwrap_or(self.days.len());
        &self.days[from..(from + 10).min(self.days.len())]
    }

    /// The conditions at `now`: as measured while that is fresh, later from the hour it has come to
    pub fn at(&self, now: i64) -> Now {
        let old = now - self.now.at > HOUR + HOUR / 2;
        match self.next(now).first().filter(|_| old) {
            Some(h) => Now { at: h.at, temp: h.temp, sky: h.sky, night: h.night, wind: h.wind, ..Now::default() },
            None => self.now.clone(),
        }
    }

    pub fn outlook(&self, now: i64) -> Outlook {
        let hours = self.next(now);
        let wet = |h: &Hour| h.sky.wet() || h.rain >= WET_MM && h.chance >= 30.0;
        if self.at(now).sky.wet() {
            return Outlook::Falling(hours.iter().skip(1).find(|h| !wet(h)).map(|h| h.at));
        }
        if let Some(h) = hours.iter().find(|h| wet(h) || h.chance >= 50.0) {
            return Outlook::Coming(h.chance, h.at);
        }
        match hours.iter().max_by(|a, b| a.chance.total_cmp(&b.chance)) {
            Some(h) if h.chance >= 20.0 => Outlook::Slight(h.chance, h.at),
            _ => Outlook::Dry,
        }
    }
}

/// The moon at a moment: how much of it is lit (0 to 1), and whether it grows (Meeus, Astronomical Algorithms, 48.4)
pub fn moon(at: i64) -> (f32, bool) {
    let t = (at as f64 / DAY as f64 + 2_440_587.5 - 2_451_545.0) / 36_525.0;
    let d = (297.850_192_1 + 445_267.111_403_4 * t).to_radians();
    let sun = (357.529_109_2 + 35_999.050_290_9 * t).to_radians();
    let moon = (134.963_396_4 + 477_198.867_505_5 * t).to_radians();
    let turned = 6.289 * moon.sin() - 2.1 * sun.sin() + 1.274 * (2.0 * d - moon).sin() + 0.658 * (2.0 * d).sin() + 0.214 * (2.0 * moon).sin() + 0.11 * d.sin();
    let phase = std::f64::consts::PI - d - turned.to_radians();
    (((1.0 + phase.cos()) / 2.0) as f32, d.sin() > 0.0)
}

fn number(v: &Value) -> Option<f32> {
    v.as_f64().map(|n| n as f32).filter(|n| n.is_finite())
}

/// Days since 1970 of a date (Howard Hinnant's algorithm)
pub fn days_of(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The month (1 to 12) and the day of the month of a day since 1970
pub fn date_of(days: i64) -> (u32, u32) {
    let z = days + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    ((if mp < 10 { mp + 3 } else { mp - 9 }) as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}

/// "2026-12-25" as days since 1970
fn date(s: &str) -> Option<i64> {
    let mut parts = s.get(..10)?.split('-').map(|p| p.parse::<i64>().ok());
    Some(days_of(parts.next()??, parts.next()??, parts.next()??))
}

/// "2026-12-25T06:00:00+00:00" in seconds since 1970; a fraction of a second is dropped
fn moment(s: &str) -> Option<i64> {
    let clock = s.get(11..19)?;
    let mut parts = clock.split(':').map(|p| p.parse::<i64>().ok());
    let seconds = parts.next()?? * HOUR + parts.next()?? * 60 + parts.next()??;
    let zone = s.get(19..)?.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let ahead = match zone.as_bytes().first() {
        None | Some(b'Z') => 0,
        Some(sign) => {
            let (h, m) = zone.get(1..)?.split_once(':')?;
            let ahead = h.parse::<i64>().ok()? * HOUR + m.parse::<i64>().ok()? * 60;
            if *sign == b'-' { -ahead } else { ahead }
        }
    };
    Some(date(s)? * DAY + seconds - ahead)
}

/// The answer of Thai Weather's /api/v1/forecast
pub fn thai_weather(text: &str) -> Option<Report> {
    const KMH: f32 = 3.6;
    let v: Value = serde_json::from_str(text).ok()?;
    let time = |v: &Value| v["time"].as_str().and_then(moment);
    let sky = |v: &Value| Sky::of_code(v["condition"]["code"].as_str()?);
    let night = |v: &Value| v["condition"]["night"].as_bool().unwrap_or(false);
    let c = &v["current"];
    let now = Now {
        at: time(c)?,
        temp: number(&c["temp"])?,
        feels: number(&c["feels_like"]),
        sky: sky(c)?,
        night: night(c),
        humidity: number(&c["rh"]),
        dew: number(&c["dew_point"]),
        wind: number(&c["wind"]).map(|w| w * KMH),
        from: number(&c["wind_dir"]),
        gust: number(&c["gust"]).map(|w| w * KMH),
        pressure: number(&c["pressure"]),
    };
    let hours = v["hourly"].as_array()?.iter().filter_map(|h| {
        Some(Hour {
            at: time(h)?,
            temp: number(&h["temp"])?,
            sky: sky(h)?,
            night: night(h),
            chance: number(&h["pop"]).unwrap_or(0.0),
            rain: number(&h["rain"]).unwrap_or(0.0),
            wind: number(&h["wind"]).map(|w| w * KMH),
            humidity: number(&h["rh"]),
            uv: number(&h["uv_clear_sky"]),
            pressure: number(&h["pressure"]),
        })
    });
    // What the service does not say of a day, from the answer that was put in beside it (fetch::with_means)
    let means = &v[MEANS]["daily"];
    let mean = |name: &str, date: &Value| number(&means[name][means["time"].as_array()?.iter().position(|t| t == date)?]);
    let days = v["daily"].as_array()?.iter().filter_map(|d| {
        Some(Day {
            day: date(d["date"].as_str()?)?,
            humidity: mean("relative_humidity_2m_mean", &d["date"]),
            pressure: mean("pressure_msl_mean", &d["date"]),
            sky: sky(d)?,
            low: number(&d["tmin"])?,
            high: number(&d["tmax"])?,
            chance: number(&d["pop_max"]),
            rain: number(&d["rain_mm"]),
            uv: number(&d["uv_clear_sky_max"]),
            wind: number(&d["wind_max"]).map(|w| w * KMH),
            sunrise: d["sunrise"].as_str().and_then(moment),
            sunset: d["sunset"].as_str().and_then(moment),
            lunar: d["moon"]["thai_day"].as_str().map(str::to_string),
        })
    });
    let a = &v["air"];
    let words = |v: &Value| v.as_str().unwrap_or_default().trim().to_string();
    let air = number(&a["pm25"]).map(|pm25| Air {
        pm25,
        level: a["level"].as_u64().unwrap_or(0).min(5) as u8,
        station: (words(&a["station"]["name_en"]), words(&a["station"]["name_th"])),
        km: number(&a["station"]["distance_km"]).unwrap_or(0.0),
    });
    Some(Report { source: Source::ThaiWeather, offset: 7 * HOUR, now, hours: hours.collect(), days: days.collect(), air })
}

/// The answer of Open-Meteo's /v1/forecast to fetch::open_meteo_url
pub fn open_meteo(text: &str) -> Option<Report> {
    let v: Value = serde_json::from_str(text).ok()?;
    let offset = v["utc_offset_seconds"].as_i64()?;
    let wmo = |v: &Value| v.as_i64().map(Sky::of_wmo);
    let c = &v["current"];
    let now = Now {
        at: c["time"].as_i64()?,
        temp: number(&c["temperature_2m"])?,
        feels: number(&c["apparent_temperature"]),
        sky: wmo(&c["weather_code"])?,
        night: c["is_day"].as_i64() == Some(0),
        humidity: number(&c["relative_humidity_2m"]),
        dew: number(&c["dew_point_2m"]),
        wind: number(&c["wind_speed_10m"]),
        from: number(&c["wind_direction_10m"]),
        gust: number(&c["wind_gusts_10m"]),
        pressure: number(&c["pressure_msl"]),
    };
    let (h, d) = (&v["hourly"], &v["daily"]);
    let hours = h["time"].as_array()?.iter().enumerate().filter_map(|(i, at)| {
        Some(Hour {
            at: at.as_i64()?,
            temp: number(&h["temperature_2m"][i])?,
            sky: wmo(&h["weather_code"][i])?,
            night: h["is_day"][i].as_i64() == Some(0),
            chance: number(&h["precipitation_probability"][i]).unwrap_or(0.0),
            rain: number(&h["precipitation"][i]).unwrap_or(0.0),
            wind: number(&h["wind_speed_10m"][i]),
            humidity: number(&h["relative_humidity_2m"][i]),
            uv: number(&h["uv_index"][i]),
            pressure: number(&h["pressure_msl"][i]),
        })
    });
    let days = d["time"].as_array()?.iter().enumerate().filter_map(|(i, at)| {
        Some(Day {
            // Midnight at the place, given in UTC
            day: (at.as_i64()? + offset).div_euclid(DAY),
            sky: wmo(&d["weather_code"][i])?,
            low: number(&d["temperature_2m_min"][i])?,
            high: number(&d["temperature_2m_max"][i])?,
            chance: number(&d["precipitation_probability_max"][i]),
            rain: number(&d["precipitation_sum"][i]),
            uv: number(&d["uv_index_max"][i]),
            wind: number(&d["wind_speed_10m_max"][i]),
            humidity: number(&d["relative_humidity_2m_mean"][i]),
            pressure: number(&d["pressure_msl_mean"][i]),
            sunrise: d["sunrise"][i].as_i64().filter(|s| *s > 0),
            sunset: d["sunset"][i].as_i64().filter(|s| *s > 0),
            lunar: None,
        })
    });
    Some(Report { source: Source::OpenMeteo, offset, now, hours: hours.collect(), days: days.collect(), air: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_moments_read_as_the_services_write_them() {
        assert_eq!(date("1970-01-01"), Some(0));
        assert_eq!(date("2026-12-25"), Some(20_812));
        assert_eq!(date_of(20_812), (12, 25));
        assert_eq!(date_of(days_of(2028, 2, 29)), (2, 29));
        assert_eq!(moment("1970-01-02T00:00:01+00:00"), Some(DAY + 1));
        assert_eq!(moment("2026-12-24T23:53:48.588456+00:00"), moment("2026-12-25T06:53:48+07:00"));
        assert_eq!(moment("2026-12-25"), None);
    }

    fn hour(at: i64, chance: f32, sky: Sky) -> Hour {
        Hour { at: at * HOUR, chance, sky, rain: if sky.wet() { 1.0 } else { 0.0 }, ..Hour::default() }
    }

    fn report(hours: Vec<Hour>) -> Report {
        let now = Now { sky: hours[0].sky, ..Now::default() };
        Report { source: Source::OpenMeteo, offset: 0, now, hours, days: Vec::new(), air: None }
    }

    #[test]
    fn the_outlook_names_the_hour_that_matters() {
        let dry = report((0..30).map(|i| hour(i, 5.0, Sky::Clear)).collect());
        assert_eq!(dry.outlook(0), Outlook::Dry);
        let slight = report((0..30).map(|i| hour(i, if i == 7 { 25.0 } else { 3.0 }, Sky::Cloudy)).collect());
        assert_eq!(slight.outlook(0), Outlook::Slight(25.0, 7 * HOUR));
        let coming = report((0..30).map(|i| if i == 9 { hour(i, 70.0, Sky::Rain) } else { hour(i, 3.0, Sky::Cloudy) }).collect());
        assert_eq!(coming.outlook(0), Outlook::Coming(70.0, 9 * HOUR));
        // Rain a day and more away is not this day's
        let later = report((0..48).map(|i| if i > 30 { hour(i, 90.0, Sky::Rain) } else { hour(i, 3.0, Sky::Cloudy) }).collect());
        assert_eq!(later.outlook(0), Outlook::Dry);
        let falling = report((0..30).map(|i| if i < 4 { hour(i, 90.0, Sky::Rain) } else { hour(i, 3.0, Sky::Cloudy) }).collect());
        assert_eq!(falling.outlook(0), Outlook::Falling(Some(4 * HOUR)));
        let all_day = report((0..30).map(|i| hour(i, 90.0, Sky::Snow)).collect());
        assert_eq!(all_day.outlook(0), Outlook::Falling(None));
    }

    #[test]
    fn an_old_report_speaks_of_the_hour_it_has_come_to() {
        let mut r = report((0..30).map(|i| hour(i, 0.0, if i < 5 { Sky::Clear } else { Sky::Cloudy })).collect());
        r.now.temp = 20.0;
        assert_eq!(r.at(HOUR).temp, 20.0);
        assert_eq!(r.at(6 * HOUR).sky, Sky::Cloudy);
        assert_eq!(r.next(6 * HOUR + 10)[0].at, 6 * HOUR);
        // Older than all it knows: what it last said
        assert_eq!(r.at(90 * HOUR).temp, 20.0);
        assert!(r.next(90 * HOUR).is_empty() && r.coming(90 * HOUR).is_empty());
    }

    #[test]
    fn the_moon_is_dark_and_full_when_the_almanac_says() {
        let at = |y, m, d, h: i64| days_of(y, m, d) * DAY + h * HOUR;
        // New moon 9 December 2026 00:52 UTC, first quarter 17 December 05:43, full moon 24 December 01:28
        assert!(moon(at(2026, 12, 9, 1)).0 < 0.005);
        assert!((moon(at(2026, 12, 17, 6)).0 - 0.5).abs() < 0.02 && moon(at(2026, 12, 17, 6)).1);
        assert!(moon(at(2026, 12, 24, 1)).0 > 0.995);
        assert!(!moon(at(2026, 12, 27, 0)).1);
    }

    #[test]
    fn both_services_become_one_shape() {
        let thai = r#"{"current":{"time":"2026-12-25T06:00:00+00:00","temp":29.5,"feels_like":29.3,"rh":40.0,"dew_point":14.7,
            "rain":0.0,"pop":0.8,"wind":2.0,"wind_dir":148.0,"gust":2.5,"pressure":1017.2,
            "condition":{"code":"mostly_cloudy","night":false}},
            "hourly":[{"time":"2026-12-25T06:00:00+00:00","temp":29.5,"pop":0.8,"rain":0.0,"wind":1.0,"condition":{"code":"clear","night":false}},
                      {"time":"2026-12-25T07:00:00+00:00","temp":null,"condition":{"code":"clear","night":false}}],
            "daily":[{"date":"2026-12-25","tmax":31.0,"tmin":22.6,"rain_mm":0.0,"pop_max":null,"condition":{"code":"rain","night":false},
                      "sunrise":"2026-12-24T23:53:48.5+00:00","sunset":"2026-12-25T10:53:50+00:00"}],
            "air":{"pm25":22.2,"level":2,"station":{"name_th":"โรงเรียน ","name_en":"School","distance_km":1.1}}}"#;
        let r = thai_weather(thai).unwrap();
        assert_eq!((r.now.sky, r.now.temp, r.now.wind), (Sky::MostlyCloudy, 29.5, Some(7.2)));
        assert_eq!((r.hours.len(), r.days[0].day, r.days[0].chance), (1, 20_812, None));
        assert_eq!(r.air.unwrap().station.1, "โรงเรียน");
        assert_eq!(r.days[0].sunset.unwrap() - r.days[0].sunrise.unwrap(), 11 * HOUR + 2);

        let world = r#"{"utc_offset_seconds":32400,"current":{"time":1798176600,"temperature_2m":5.2,"weather_code":55,"is_day":1},
            "hourly":{"time":[1798174800],"temperature_2m":[5.0],"weather_code":[61],"is_day":[1],"precipitation":[0.4],
                      "precipitation_probability":[80],"wind_speed_10m":[5.7]},
            "daily":{"time":[1798124400],"weather_code":[61],"temperature_2m_max":[6.8],"temperature_2m_min":[3.9],
                     "sunrise":[1798148930],"sunset":[1798184011],"uv_index_max":[0.35],"precipitation_sum":[11.3],"precipitation_probability_max":[100]}}"#;
        let r = open_meteo(world).unwrap();
        assert_eq!((r.now.sky, r.now.night, r.offset), (Sky::LightRain, false, 9 * HOUR));
        assert_eq!((r.days[0].day, r.hours[0].chance), (20_812, 80.0));
        for broken in ["", "{}", "[]", "null", r#"{"error":true,"reason":"x"}"#] {
            assert!(open_meteo(broken).is_none() && thai_weather(broken).is_none(), "{broken}");
        }
    }
}
