//! The places in the sidebar: kept in ~/.config/symos/weather.json, the first one the city of the computer's time zone,
//! so nothing about where the computer is has to be asked of anybody.

use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

use serde_json::{json, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// In English (or as the search gave it) and in Thai
    pub name: (String, String),
    /// The district, the province or the country it lies in
    pub area: (String, String),
    pub lat: f64,
    pub lon: f64,
    /// ISO 3166 code
    pub country: String,
}

impl Place {
    pub fn name(&self, thai: bool) -> &str {
        if thai { &self.name.1 } else { &self.name.0 }
    }

    pub fn area(&self, thai: bool) -> &str {
        if thai { &self.area.1 } else { &self.area.0 }
    }

    /// Its coordinates to about a kilometre: what is asked about, and the name its report is kept under
    pub fn key(&self) -> String {
        format!("{:.2}_{:.2}", self.lat, self.lon)
    }

    pub fn thai(&self) -> bool {
        self.country == "TH"
    }

    fn read(v: &Value) -> Option<Place> {
        let pair = |v: &Value| Some((v[0].as_str()?.to_string(), v[1].as_str()?.to_string()));
        let (lat, lon) = (v["lat"].as_f64()?, v["lon"].as_f64()?);
        let on_earth = (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon);
        on_earth.then_some(())?;
        Some(Place { name: pair(&v["name"])?, area: pair(&v["area"])?, lat, lon, country: v["country"].as_str()?.to_string() })
    }

    fn write(&self) -> Value {
        json!({ "name": [self.name.0, self.name.1], "area": [self.area.0, self.area.1], "lat": self.lat, "lon": self.lon, "country": self.country })
    }
}

/// The most the sidebar keeps: each is asked about while the window is open
pub const MOST: usize = 20;

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| "/root".into(), PathBuf::from)
}

fn file() -> PathBuf {
    home().join(".config/symos/weather.json")
}

/// The places kept and which one is shown; the time zone's city when there are none
pub fn load() -> (Vec<Place>, usize) {
    let v: Value = fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    let mut places: Vec<Place> = v["places"].as_array().into_iter().flatten().filter_map(Place::read).take(MOST).collect();
    if places.is_empty() {
        places.push(here());
    }
    let shown = v["shown"].as_u64().unwrap_or(0) as usize;
    let shown = shown.min(places.len() - 1);
    (places, shown)
}

pub fn save(places: &[Place], shown: usize) -> io::Result<()> {
    let v = json!({ "places": places.iter().map(Place::write).collect::<Vec<_>>(), "shown": shown });
    write(&file(), &v.to_string())
}

/// Writes a file whole or not at all
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::File::create(&temp)?;
    f.write_all(text.as_bytes())?;
    fs::rename(&temp, path).inspect_err(|_| drop(fs::remove_file(&temp)))
}

/// The city the computer's time zone is named after, with the coordinates the zone table has for it
fn here() -> Place {
    let zone = fs::read_link("/etc/localtime").ok();
    let zone = zone.as_deref().and_then(Path::to_str).and_then(|p| p.split_once("zoneinfo/")).map_or("Asia/Bangkok", |p| p.1);
    let table = fs::read_to_string("/usr/share/zoneinfo/zone.tab").unwrap_or_default();
    city_of(&table, zone).unwrap_or_else(bangkok)
}

pub fn bangkok() -> Place {
    Place {
        name: ("Bangkok".into(), "กรุงเทพมหานคร".into()),
        area: ("Thailand".into(), "ประเทศไทย".into()),
        lat: 13.75,
        lon: 100.52,
        country: "TH".into(),
    }
}

/// A zone's line of zone.tab: country, coordinates, zone
fn city_of(table: &str, zone: &str) -> Option<Place> {
    if zone == "Asia/Bangkok" {
        return Some(bangkok());
    }
    let mut parts = table.lines().filter(|l| !l.starts_with('#')).map(|l| l.split('\t')).find(|p| p.clone().nth(2) == Some(zone))?;
    let (country, at) = (parts.next()?, parts.next()?);
    let split = at.char_indices().skip(1).find(|(_, c)| matches!(c, '+' | '-'))?.0;
    let (lat, lon) = (angle(&at[..split], 2)?, angle(&at[split..], 3)?);
    let city = zone.rsplit('/').next()?.replace('_', " ");
    Some(Place { name: (city.clone(), city), area: (String::new(), String::new()), lat, lon, country: country.to_string() })
}

/// "+3539" or "+353916" (two digits of degrees, or three for a longitude) in degrees
fn angle(s: &str, degrees: usize) -> Option<f64> {
    let sign = if s.starts_with('-') { -1.0 } else { 1.0 };
    let digits = s.get(1..)?;
    let part = |from: usize, to: usize| digits.get(from..to).map_or(Some(0.0), |p| p.parse::<f64>().ok());
    Some(sign * (digits.get(..degrees)?.parse::<f64>().ok()? + part(degrees, degrees + 2)? / 60.0 + part(degrees + 2, degrees + 4)? / 3600.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_zone_gives_its_city() {
        let table = "# comment\nJP\t+353916+1394441\tAsia/Tokyo\nAR\t-3436-05827\tAmerica/Argentina/Buenos_Aires\tBuenos Aires (BA, CF)\n";
        let tokyo = city_of(table, "Asia/Tokyo").unwrap();
        assert_eq!((tokyo.name.0.as_str(), tokyo.country.as_str(), tokyo.key().as_str()), ("Tokyo", "JP", "35.65_139.74"));
        let south = city_of(table, "America/Argentina/Buenos_Aires").unwrap();
        assert_eq!((south.name.1.as_str(), south.key().as_str()), ("Buenos Aires", "-34.60_-58.45"));
        assert!(city_of(table, "UTC").is_none());
        assert!(city_of("", "Asia/Bangkok").unwrap().thai());
    }

    #[test]
    fn places_read_back_as_written_and_what_is_not_one_is_left_out() {
        let p = bangkok();
        assert_eq!(Place::read(&p.write()), Some(p));
        assert_eq!(Place::read(&json!({ "name": ["a", "b"], "area": ["", ""], "lat": 91.0, "lon": 0.0, "country": "TH" })), None);
        assert_eq!(Place::read(&json!({ "name": "a" })), None);
    }
}
