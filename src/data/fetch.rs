//! Asking the services, with curl as the updater does: the address goes to it on standard input, so the places asked
//! about do not show in the process list. Everything here blocks; it runs on threads of its own.

use std::{
    io::Write,
    process::{Command, Stdio},
};

use serde_json::Value;

use crate::{
    places::Place,
    report::{self, Report, Source, MEANS},
};

const THAI_WEATHER: &str = "https://thai-weather.chakkritton.com/api/v1";
const OPEN_METEO: &str = "https://api.open-meteo.com/v1/forecast";
const GEOCODER: &str = "https://geocoding-api.open-meteo.com/v1/search";
/// Places a search offers
const FOUND: usize = 8;

/// Why there is no answer
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The service was not reached
    Offline,
    /// It answered that this computer or it itself has been asked too much
    Busy,
    /// It answered something else than was asked
    Broken,
}

fn get(url: &str) -> Result<String, Trouble> {
    let mut child = Command::new("curl")
        .args(["-sS", "--proto", "=https", "--compressed", "--connect-timeout", "8", "--max-time", "20", "--max-filesize", "1048576"])
        .args(["-w", "\n%{http_code}", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Trouble::Offline)?;
    let config = format!("url = \"{}\"\n", url.replace('\\', "\\\\").replace('"', "\\\""));
    child.stdin.take().and_then(|mut i| i.write_all(config.as_bytes()).ok()).ok_or(Trouble::Offline)?;
    let out = child.wait_with_output().map_err(|_| Trouble::Offline)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, code) = text.rsplit_once('\n').ok_or(Trouble::Offline)?;
    match code.trim() {
        "200" if out.status.success() => Ok(body.to_string()),
        "429" => Err(Trouble::Busy),
        "000" => Err(Trouble::Offline),
        _ => Err(Trouble::Broken),
    }
}

/// Text in a query of an address
fn encoded(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn open_meteo_url(place: &Place) -> String {
    format!(
        "{OPEN_METEO}?latitude={:.2}&longitude={:.2}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,dew_point_2m,is_day,weather_code,wind_speed_10m,wind_direction_10m,wind_gusts_10m,pressure_msl\
         &hourly=temperature_2m,precipitation_probability,precipitation,weather_code,is_day,wind_speed_10m,relative_humidity_2m,uv_index,pressure_msl&forecast_hours=48\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,uv_index_max,wind_speed_10m_max,precipitation_sum,precipitation_probability_max,\
         relative_humidity_2m_mean,pressure_msl_mean\
         &forecast_days=10&timezone=auto&timeformat=unixtime",
        place.lat, place.lon
    )
}

/// The daily means that Thai Weather does not give
fn means_url(place: &Place) -> String {
    format!(
        "{OPEN_METEO}?latitude={:.2}&longitude={:.2}&daily=relative_humidity_2m_mean,pressure_msl_mean&forecast_days=10&timezone=Asia%2FBangkok",
        place.lat, place.lon
    )
}

/// A report of Thai Weather's with those means in it, when they came
fn with_means(text: String, means: Option<String>) -> String {
    let both = || {
        let mut report: Value = serde_json::from_str(&text).ok()?;
        report[MEANS] = serde_json::from_str(&means?).ok()?;
        Some(report.to_string())
    };
    both().unwrap_or(text)
}

/// The report about a place, and the text it came as, to be kept. Thailand is asked of Thai Weather, whose forecast is
/// ten times as fine there; when it does not answer, Open-Meteo knows Thailand too.
pub fn report(place: &Place) -> Result<(Report, String), Trouble> {
    if place.thai() {
        let url = format!("{THAI_WEATHER}/forecast?lat={:.2}&lon={:.2}", place.lat, place.lon);
        let (text, means) = std::thread::scope(|s| {
            let means = s.spawn(|| get(&means_url(place)).ok());
            (get(&url).ok(), means.join().ok().flatten())
        });
        let text = text.map(|text| with_means(text, means));
        if let Some(found) = text.and_then(|text| Some((report::thai_weather(&text)?, text))) {
            return Ok(found);
        }
    }
    let text = get(&open_meteo_url(place))?;
    report::open_meteo(&text).map(|r| (r, text)).ok_or(Trouble::Broken)
}

/// A report as it was kept, from either service
pub fn read(text: &str) -> Option<Report> {
    report::open_meteo(text).or_else(|| report::thai_weather(text))
}

/// Who is named under the figures, and their page
pub fn credit(report: &Report) -> (&'static str, &'static str) {
    let means = report.days.iter().any(|d| d.humidity.is_some());
    match report.source {
        Source::ThaiWeather if means => ("Thai Weather (MET Norway, Air4Thai), Open-Meteo", "https://thai-weather.chakkritton.com/"),
        Source::ThaiWeather => ("Thai Weather (MET Norway, Air4Thai)", "https://thai-weather.chakkritton.com/"),
        Source::OpenMeteo => ("Open-Meteo.com", "https://open-meteo.com/"),
    }
}

/// Places by a name or a part of it: Thai Weather's own list, which has every district in both scripts, and
/// Open-Meteo's for the rest of the world. One of them answering is enough.
pub fn places(words: &str, language: &str, thai_first: bool) -> Result<Vec<Place>, Trouble> {
    let q = encoded(words);
    // Its languages have no script or region part. Each place is kept under two names, one of them Thai, so the world's
    // list is asked twice: in Thai, and in the system's other language
    let other = language.split('-').next().filter(|l| *l != "th").unwrap_or("en");
    let ask = |language: &str| get(&format!("{GEOCODER}?name={q}&count={FOUND}&language={language}&format=json"));
    let (home, world, thai) = std::thread::scope(|s| {
        let home = s.spawn(|| get(&format!("{THAI_WEATHER}/places?q={q}")));
        let thai = s.spawn(|| ask("th"));
        let world = ask(other);
        let joined = |t: std::thread::ScopedJoinHandle<_>| t.join().unwrap_or(Err(Trouble::Broken));
        (joined(home), world, joined(thai))
    });
    if let (Err(a), Err(b)) = (&home, &world) {
        return Err(if *a == Trouble::Offline { *b } else { *a });
    }
    let home = home.map_or_else(|_| Vec::new(), |t| of_thailand(&t));
    let world = world.map_or_else(|_| Vec::new(), |t| of_the_world(&t, &thai.unwrap_or_default()));
    Ok(merged(words, home, world, thai_first))
}

fn of_thailand(text: &str) -> Vec<Place> {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let places = v["places"].as_array().into_iter().flatten().filter_map(|p| {
        let s = |key: &str| p[key].as_str().unwrap_or_default().trim().to_string();
        let name = (s("name_en"), s("name_th"));
        // The district unless it has the place's own name, then the province
        let area = |district: String, province: String, name: &str| match district {
            d if d.is_empty() || d == name || d == province || province == name => province,
            d => format!("{d}, {province}"),
        };
        let area = (area(s("district_en"), s("province_en"), &name.0), area(s("district_th"), s("province_th"), &name.1));
        let named = !name.0.is_empty() || !name.1.is_empty();
        let either = |a: &str, b: &str| if a.is_empty() { b.to_string() } else { a.to_string() };
        named.then_some(Place {
            name: (either(&name.0, &name.1), either(&name.1, &name.0)),
            area: (either(&area.0, "Thailand"), either(&area.1, "ประเทศไทย")),
            lat: p["lat"].as_f64()?,
            lon: p["lon"].as_f64()?,
            country: "TH".into(),
        })
    });
    places.collect()
}

/// `thai` is the same search answered in Thai: its names are matched by the list's own numbers
fn of_the_world(text: &str, thai: &str) -> Vec<Place> {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let thai: Value = serde_json::from_str(thai).unwrap_or(Value::Null);
    let described = |p: &Value| {
        let s = |key: &str| p[key].as_str().unwrap_or_default().trim().to_string();
        let (name, region, country) = (s("name"), s("admin1"), s("country"));
        let area = if region.is_empty() || region == name { country } else { format!("{region}, {country}") };
        (name, area)
    };
    let places = v["results"].as_array().into_iter().flatten().filter_map(|p| {
        let s = |key: &str| p[key].as_str().unwrap_or_default().trim().to_string();
        let (name, area) = described(p);
        let in_thai = thai["results"].as_array().and_then(|all| all.iter().find(|t| t["id"] == p["id"])).map(described);
        let (name_th, area_th) = in_thai.filter(|t| !t.0.is_empty()).unwrap_or_else(|| (name.clone(), area.clone()));
        (!name.is_empty()).then_some(Place {
            name: (name, name_th),
            area: (area, area_th),
            lat: p["latitude"].as_f64()?,
            lon: p["longitude"].as_f64()?,
            country: s("country_code"),
        })
    });
    places.collect()
}

/// Both lists as one: Thailand's own places instead of the world list's of it, and a place named just as was typed
/// before one that only begins so
fn merged(words: &str, home: Vec<Place>, world: Vec<Place>, thai_first: bool) -> Vec<Place> {
    let ours = !home.is_empty();
    let world = world.into_iter().filter(|p| !(ours && p.thai()));
    let mut all: Vec<Place> = if thai_first { home.into_iter().chain(world).collect() } else { world.chain(home).collect() };
    let words = words.trim().to_lowercase();
    all.sort_by_key(|p| p.name.0.to_lowercase() != words && p.name.1.to_lowercase() != words);
    let mut seen = Vec::new();
    all.retain(|p| {
        let new = !seen.contains(&p.key());
        seen.push(p.key());
        new
    });
    all.truncate(FOUND);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_goes_out_encoded() {
        assert_eq!(encoded("San José & co"), "San%20Jos%C3%A9%20%26%20co");
        assert_eq!(encoded("เลย"), "%E0%B9%80%E0%B8%A5%E0%B8%A2");
    }

    #[test]
    fn a_day_in_thailand_has_its_means_from_the_other_service() {
        let day = r#"{"date":"2026-12-27","tmax":31,"tmin":22,"condition":{"code": "mostly_clear"}}"#;
        let hour = r#"{"time":"2026-12-26T17:00:00+00:00","temp":26,"condition":{"code": "mostly_clear"}}"#;
        let text = format!(r#"{{"current":{hour},"hourly":[{hour}],"daily":[{day}]}}"#);
        let means = r#"{"daily":{"time":["2026-12-26","2026-12-27"],"relative_humidity_2m_mean":[50,64],"pressure_msl_mean":[1010.5,1012.0]}}"#;
        let of = |means: Option<&str>| read(&with_means(text.clone(), means.map(String::from))).unwrap().days[0].clone();
        assert_eq!((of(Some(means)).humidity, of(Some(means)).pressure), (Some(64.0), Some(1012.0)));
        assert_eq!((of(None).humidity, of(Some("offline")).high), (None, 31.0), "without them the rest is there");
    }

    #[test]
    fn a_place_abroad_has_its_thai_name_too() {
        let english = r#"{"results":[{"id":1,"name":"Tokyo","latitude":35.7,"longitude":139.7,"country_code":"JP","country":"Japan","admin1":"Tokyo"}]}"#;
        let thai = r#"{"results":[{"id":2,"name":"x"},{"id":1,"name":"โตเกียว","country":"ญี่ปุ่น","admin1":"จังหวัดโตเกียว"}]}"#;
        let place = &of_the_world(english, thai)[0];
        assert_eq!((place.name(false), place.name(true), place.area(true)), ("Tokyo", "โตเกียว", "จังหวัดโตเกียว, ญี่ปุ่น"));
        assert_eq!(of_the_world(english, "")[0].name(true), "Tokyo");
    }

    #[test]
    fn a_search_shows_each_place_once_and_the_name_typed_first() {
        let thai = r#"{"places":[{"name_en":"Loei Dan Sai","name_th":"ด่านซ้าย","district_en":"Dan Sai","district_th":"ด่านซ้าย","province_en":"Loei","province_th":"เลย","lat":17.28,"lon":101.15},
            {"name_en":"Loei","name_th":"เลย","district_en":"Mueang Loei","district_th":"เมืองเลย","province_en":"Loei","province_th":"เลย","lat":17.49,"lon":101.72}]}"#;
        let world = r#"{"results":[{"name":"Loei","latitude":17.49,"longitude":101.73,"country_code":"TH","country":"Thailand","admin1":"Loei"},
            {"name":"Loeil","latitude":48.1,"longitude":2.1,"country_code":"FR","country":"France","admin1":"Centre"}]}"#;
        let found = merged("loei", of_thailand(thai), of_the_world(world, ""), false);
        let names: Vec<_> = found.iter().map(|p| (p.name(false), p.area(false))).collect();
        assert_eq!(names, [("Loei", "Loei"), ("Loeil", "Centre, France"), ("Loei Dan Sai", "Dan Sai, Loei")]);
        assert_eq!(found[2].area(true), "เลย");
        // Without an answer from Thai Weather the world's Thai places stand in
        assert!(merged("loei", Vec::new(), of_the_world(world, ""), false)[0].thai());
        assert!(of_the_world("<html>", "").is_empty() && of_thailand("").is_empty());
    }
}
