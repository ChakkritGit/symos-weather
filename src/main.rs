//! Weather: now, the next day hour by hour and ten days, for the places a person keeps. Reports come from Thai Weather
//! for Thailand and from Open-Meteo for everywhere else (fetch.rs), and are kept, so the window opens with the last
//! one and goes on without a network.
//!
//! `weather demo STATE [WIDTHxHEIGHT] [ZOOM]` shows invented weather and asks nobody, for previews.

mod components;
mod data;
mod screens;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

use components::chart;
use data::{demo, fetch, measure, places, report, scene, sky, words};
use fetch::Trouble;
use measure::{Measure, Span};
use places::Place;
use report::Report;
use symkit::{
    app::App,
    i18n,
    menu::Menu,
    paint::Canvas,
    prefs::Region,
    theme::Theme,
    ui::Ui,
};

/// How old the shown place's report may get, and the others'
const FRESH: Duration = Duration::from_secs(15 * 60);
const FRESH_BESIDE: Duration = Duration::from_secs(60 * 60);
/// After no answer, how long until it is asked again
const AGAIN: Duration = Duration::from_secs(60);
/// Typing rests this long before a search goes out
const REST: Duration = Duration::from_millis(350);

fn say<'s>(thai: bool, en: &'s str, th: &'s str) -> &'s str {
    i18n::say(thai, en, th)
}

/// A place's report and when it was asked for
struct Kept {
    report: Rc<Report>,
    asked: SystemTime,
}

enum Answer {
    Report(String, Result<Report, Trouble>),
    Found(String, Result<Vec<Place>, Trouble>),
}

/// The search field and what came of it
#[derive(Default)]
struct Search {
    words: String,
    /// When a letter was last typed that has not been asked about yet
    typed: Option<Instant>,
    asked: String,
    found: Option<Result<Vec<Place>, Trouble>>,
}

struct Weather {
    thai: bool,
    region: Region,
    places: Vec<Place>,
    shown: usize,
    kept: HashMap<String, Kept>,
    asking: HashSet<String>,
    /// The last time a place got no answer, and why
    failed: HashMap<String, (Instant, Trouble)>,
    inbox: Arc<Mutex<Vec<Answer>>>,
    search: Search,
    /// The search field has the keyboard
    find: bool,
    /// What the chart shows, and over how long
    measure: Measure,
    span: Span,
    /// The first of the days that show
    day: usize,
    /// Whether the once-a-minute drawing has been started
    ticking: bool,
    /// Invented weather for a preview, at this time: nobody is asked and nothing is kept
    demo: Option<i64>,
    /// The window's size, and how much larger than usual its text is: a preview may ask for others
    size: (u32, u32),
    zoom: Option<f32>,
}

fn cache(key: &str) -> PathBuf {
    places::home().join(".cache/symos/weather").join(format!("{key}.json"))
}

impl Weather {
    fn new() -> Self {
        let (places, shown) = places::load();
        let kept = places.iter().filter_map(|p| {
            let path = cache(&p.key());
            let asked = std::fs::metadata(&path).ok()?.modified().ok()?;
            Some((p.key(), Kept { report: fetch::read(&std::fs::read_to_string(&path).ok()?)?.into(), asked }))
        });
        Weather { kept: kept.collect(), ..Self::with(places, shown) }
    }

    fn with(places: Vec<Place>, shown: usize) -> Self {
        Weather {
            thai: false,
            region: Region::load(),
            places,
            shown,
            kept: HashMap::new(),
            asking: HashSet::new(),
            failed: HashMap::new(),
            inbox: Arc::default(),
            search: Search::default(),
            find: false,
            measure: Measure::Temperature,
            span: Span::Hours,
            day: 0,
            ticking: false,
            demo: None,
            size: (1000, 660),
            zoom: None,
        }
    }

    fn now(&self) -> i64 {
        self.demo.unwrap_or_else(|| SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64))
    }

    /// Asks about a place on a thread of its own, once at a time
    fn ask(&mut self, place: &Place) {
        let key = place.key();
        if self.demo.is_some() || !self.asking.insert(key.clone()) {
            return;
        }
        let (inbox, place) = (self.inbox.clone(), place.clone());
        std::thread::spawn(move || {
            let answer = fetch::report(&place).map(|(report, text)| {
                if let Err(err) = places::write(&cache(&key), &text) {
                    eprintln!("weather: couldn't keep the report: {err}");
                }
                report
            });
            if let Ok(mut inbox) = inbox.lock() {
                inbox.push(Answer::Report(key, answer));
            }
            symkit::app::wake();
        });
    }

    /// Asks about what has grown old; the shown place at once when `all` (Refresh)
    fn refresh(&mut self, all: bool) {
        let shown = self.shown;
        let old = |(i, p): &(usize, &Place)| {
            let key = p.key();
            let limit = if *i == shown { FRESH } else { FRESH_BESIDE };
            let stale = self.kept.get(&key).is_none_or(|k| k.asked.elapsed().unwrap_or(limit) >= limit);
            let waited = self.failed.get(&key).is_none_or(|(at, _)| at.elapsed() >= AGAIN);
            all || stale && waited
        };
        let places: Vec<Place> = self.places.iter().enumerate().filter(old).map(|(_, p)| p.clone()).collect();
        places.iter().for_each(|p| self.ask(p));
    }

    fn take_answers(&mut self) {
        let answers = self.inbox.lock().map(|mut i| std::mem::take(&mut *i)).unwrap_or_default();
        for answer in answers {
            match answer {
                Answer::Report(key, result) => {
                    self.asking.remove(&key);
                    match result {
                        Ok(report) => {
                            self.failed.remove(&key);
                            self.kept.insert(key, Kept { report: report.into(), asked: SystemTime::now() });
                        }
                        Err(why) => {
                            self.failed.insert(key, (Instant::now(), why));
                        }
                    }
                }
                // An answer to words that have changed since is of no use
                Answer::Found(words, result) if words == self.search.asked => self.search.found = Some(result),
                Answer::Found(..) => {}
            }
        }
    }

    /// Enough has been typed for the list under the field
    fn results_open(&self) -> bool {
        self.search.words.trim().chars().count() >= 2
    }

    /// Sends the search out once typing has rested
    fn look_up(&mut self) {
        let words = self.search.words.trim().to_string();
        if !self.results_open() {
            self.search.typed = None;
            self.search.asked.clear();
            self.search.found = None;
            return;
        }
        if self.demo.is_some() || self.search.typed.is_none_or(|at| at.elapsed() < REST) {
            return;
        }
        self.search.typed = None;
        if words == self.search.asked {
            return;
        }
        self.search.asked = words.clone();
        self.search.found = None;
        let inbox = self.inbox.clone();
        let language = if self.thai { "th".to_string() } else { i18n::code() };
        let thai_first = self.thai || self.region.region == "TH";
        std::thread::spawn(move || {
            let answer = fetch::places(&words, &language, thai_first);
            if let Ok(mut inbox) = inbox.lock() {
                inbox.push(Answer::Found(words, answer));
            }
            symkit::app::wake();
        });
    }

    fn save(&self) {
        if self.demo.is_none() {
            if let Err(err) = places::save(&self.places, self.shown) {
                eprintln!("weather: couldn't keep the places: {err}");
            }
        }
    }

    fn show(&mut self, i: usize) {
        self.shown = i.min(self.places.len().saturating_sub(1));
        self.day = 0;
        self.save();
    }

    /// A place from the search: added under the others, or shown when it is there already
    fn add(&mut self, place: Place) {
        self.search = Search::default();
        self.find = false;
        let at = self.places.iter().position(|p| p.key() == place.key()).unwrap_or_else(|| {
            // With no room left the last one makes way
            self.places.truncate(places::MOST - 1);
            self.places.push(place);
            self.places.len() - 1
        });
        self.show(at);
    }

    fn remove(&mut self, i: usize) {
        if self.places.len() < 2 || i >= self.places.len() {
            return;
        }
        let gone = self.places.remove(i);
        self.kept.remove(&gone.key());
        if self.demo.is_none() {
            let _ = std::fs::remove_file(cache(&gone.key()));
        }
        self.show(if self.shown > i { self.shown - 1 } else { self.shown });
    }

    fn move_by(&mut self, i: usize, by: isize) {
        let Some(to) = i.checked_add_signed(by).filter(|to| *to < self.places.len()) else { return };
        self.places.swap(i, to);
        self.show(if self.shown == i { to } else if self.shown == to { i } else { self.shown });
    }

    /// What a menu item asks of place `i`
    fn act(&mut self, id: &str, i: usize) {
        match id {
            "refresh" => {
                self.failed.clear();
                self.refresh(true);
            }
            "remove" => self.remove(i),
            "up" => self.move_by(i, -1),
            "down" => self.move_by(i, 1),
            _ => {}
        }
    }
}

impl App for Weather {
    const ID: &'static str = "org.symos.weather";

    fn title(&self, thai: bool) -> String {
        say(thai, "Weather", "สภาพอากาศ").into()
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn title_bar(&self) -> bool {
        true
    }

    fn menus(&self, thai: bool) -> Vec<Menu> {
        let s = |en, th| say(thai, en, th);
        let (n, at) = (self.places.len(), self.shown);
        vec![Menu::new(s("Place", "สถานที่"))
            .item("find", s("Search for a Place", "ค้นหาสถานที่"))
            .key("Cmd+F")
            .item("refresh", s("Refresh", "รีเฟรช"))
            .key("Cmd+R")
            .rule()
            .item("up", s("Move Left", "เลื่อนไปทางซ้าย"))
            .enabled(at > 0)
            .item("down", s("Move Right", "เลื่อนไปทางขวา"))
            .enabled(at + 1 < n)
            .rule()
            .item("remove", s("Remove", "เอาออก"))
            .enabled(n > 1)]
    }

    fn menu_chosen(&mut self, id: &str) {
        match id {
            "find" => self.find = true,
            id => self.act(id, self.shown),
        }
    }

    fn background(&mut self, c: &mut Canvas, t: &Theme, w: f32, h: f32) {
        c.rect(0.0, 0.0, w, h, 0.0, t.page);
    }

    fn view(&mut self, ui: &mut Ui) {
        self.thai = ui.thai;
        if let Some(zoom) = self.zoom {
            ui.text.set_zoom(zoom);
        }
        if self.demo.is_none() {
            // The clock, the hour the reports have come to and their age: once a minute is enough
            if !std::mem::replace(&mut self.ticking, true) {
                std::thread::spawn(|| loop {
                    std::thread::sleep(Duration::from_secs(60));
                    symkit::app::wake();
                });
            }
            self.region = Region::load();
            self.take_answers();
            self.refresh(false);
        }
        let before = self.search.words.clone();
        symkit::view::show(ui, || self.home());
        if self.search.words != before {
            self.search.typed = Some(Instant::now());
        }
        self.look_up();
        if self.search.typed.is_some() {
            // Until typing has rested
            ui.animate();
        }
    }
}

fn main() {
    let args = symkit::app::args();
    let app = match args.as_slice() {
        [first, state, rest @ ..] if first == "demo" => demo::app(state, rest),
        _ => Weather::new(),
    };
    if let Err(err) = symkit::app::run(app) {
        eprintln!("weather: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str, lat: f64) -> Place {
        Place { name: (name.into(), name.into()), lat, country: "JP".into(), ..Place::default() }
    }

    fn app() -> Weather {
        Weather { demo: Some(0), ..Weather::with(vec![place("a", 1.0), place("b", 2.0), place("c", 3.0)], 1) }
    }

    #[test]
    fn the_shown_place_stays_shown_while_others_move_and_go() {
        let mut w = app();
        w.act("up", 1);
        assert_eq!((w.places[0].name(false), w.shown), ("b", 0));
        w.act("down", 1);
        assert_eq!((w.places[2].name(false), w.shown), ("a", 0));
        w.act("remove", 2);
        w.act("remove", 1);
        assert_eq!((w.places.len(), w.shown, w.places[0].name(false)), (1, 0, "b"));
        // The last one stays
        w.act("remove", 0);
        assert_eq!(w.places.len(), 1);
    }

    #[test]
    fn a_place_found_twice_is_kept_once() {
        let mut w = app();
        w.add(place("again", 1.0));
        assert_eq!((w.places.len(), w.shown), (3, 0));
        w.add(place("new", 9.0));
        assert_eq!((w.places.len(), w.shown), (4, 3));
        for i in 0..30 {
            w.add(place("many", 20.0 + i as f64));
        }
        assert_eq!((w.places.len(), w.shown), (places::MOST, places::MOST - 1));
    }
}
