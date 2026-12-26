//! The window, after the owner's picture (2026-12-25): the place and its temperature large at the left, a card for each
//! measure with a light in the temperature's colour behind the chosen one, and a sheet under them with the chosen measure's
//! chart and the next days. What is drawn by hand is in drawn.rs and chart.rs.

use std::{cell::RefCell, collections::HashMap, rc::Rc, time::SystemTime};

use symkit::{
    i18n,
    kit,
    paint::{hex, Rgba},
    prefs::Region,
    text::Style,
    ui::Ui,
    view::*,
};
use tiny_skia::Pixmap;

use crate::{
    chart,
    drawn::{self, DAY_W},
    fetch,
    measure::{degrees, speed, whole, Measure, Span},
    report::{moon, Day, Hour, Now, Report, DAY, HOUR},
    say,
    sky::{self, Sky},
    words::*,
    Search, Weather,
};

const PAD: f32 = 28.0;
const GAP: f32 = 12.0;
/// The window's own title bar
const BAR: f32 = 48.0;
const CARD_H: f32 = 122.0;
/// The sheet at the foot: at least so high, and the window as wide as this before the days go under the chart
const SHEET_H: f32 = 238.0;
const SHEET_WIDE: f32 = 760.0;
const SEARCH_W: f32 = 230.0;
/// What a card's small picture may reach past the words' edge, and below their foot
const BLEED: f32 = 4.0;
const WHITE: Rgba = hex(0xFFFFFF);

const WARMTH: &str = "M12 14.2V6.5a2 2 0 0 0-4 0v7.7a4 4 0 1 0 4 0zM10 12.5v4.6M15.5 6.5h3M15.5 10h3M15.5 13.5h3";
const WIND: &str = "M3 9.5h10.6a2.7 2.7 0 1 0-2.6-3.5M3 14h14.6a2.7 2.7 0 1 1-2.6 3.5M3 18.5h6";
const DAYLIGHT: &str = "M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8zM12 3v1.6M12 19.4V21M3 12h1.6M19.4 12H21M5.6 5.6l1.2 1.2M17.2 17.2l1.2 1.2M18.4 5.6l-1.2 1.2M6.8 17.2l-1.2 1.2";
const MOON: &str = "M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z";
const RAIN: &str = "M7 14.5a4 4 0 0 1-.4-7.98a5.5 5.5 0 0 1 10.6-.6A4.3 4.3 0 0 1 16.8 14.5M8.6 17.5l-.8 2.6M12.6 17.5l-.8 2.6M16.6 17.5l-.8 2.6";
const DROP: &str = "M12 3.5c3.5 4.2 5.5 7 5.5 10a5.5 5.5 0 0 1-11 0c0-3 2-5.8 5.5-10z";
const UV: &str = "M4 18.5h16M7 18.5a5 5 0 0 1 10 0M12 10.5V7M5.8 12.3L3.9 10.4M18.2 12.3l1.9-1.9";
const LEAF: &str = "M5 19c0-8 5-13 14-14c0 9-5 14-12 13M5 19c2-5 5-8 9-9.5";
const GAUGE: &str = "M4.6 17a8.5 8.5 0 1 1 14.8 0M12 14l3.6-4.6";
const ARROW: &str = "M8 16l8-8M9.6 8H16v6.4";
const PLUS: &str = "M12 6v12M6 12h12";

/// What a card stands for
#[derive(Clone, Copy, PartialEq)]
enum Card {
    Of(Measure),
    Daylight,
    Moon,
    Air,
}

/// The shown place's weather at this moment
struct Scene {
    now: i64,
    report: Option<Rc<Report>>,
    current: Option<Now>,
    region: Region,
}

impl Scene {
    fn today(&self) -> Option<&Day> {
        self.report.as_ref()?.coming(self.now).first()
    }

    fn hours(&self) -> &[Hour] {
        self.report.as_ref().map_or(&[], |r| r.next(self.now))
    }

    fn offset(&self) -> i64 {
        self.report.as_ref().map_or(0, |r| r.offset)
    }

    /// Between dusk and midnight at the place
    fn evening(&self) -> bool {
        let clock = (self.now + self.offset()).rem_euclid(DAY);
        clock >= 17 * HOUR && self.current.as_ref().is_some_and(|c| c.night)
    }
}

impl Weather {
    fn scene(&self) -> Scene {
        let now = self.now();
        let report = self.kept.get(&self.places[self.shown].key()).map(|k| k.report.clone());
        let current = report.as_ref().map(|r| r.at(now));
        Scene { now, report, current, region: self.region.clone() }
    }

    pub fn window(&mut self) {
        let s = self.scene();
        // Eight fill the rows: the dust where it is measured, the pressure elsewhere
        let dust = s.report.as_ref().is_some_and(|r| r.air.is_some());
        if dust && self.measure == Measure::Pressure {
            self.measure = Measure::Temperature;
        }
        let cards = [
            Card::Of(Measure::Temperature),
            Card::Daylight,
            Card::Moon,
            Card::Of(Measure::Wind),
            Card::Of(Measure::Rain),
            Card::Of(Measure::Humidity),
            Card::Of(Measure::Uv),
            if dust { Card::Air } else { Card::Of(Measure::Pressure) },
        ];
        // The light behind the chosen card, in the temperature's colour
        let none = if theme().dark { (hex(0x39455F), hex(0x56678A)) } else { (hex(0x7F95BA), hex(0xC9D5E8)) };
        let light = s.current.as_ref().map_or(none, |c| drawn::glow(c.temp));
        let mut lit = (0.0, 0.0);
        column(|| {
            self.bar();
            scroll(|| {
                self.heading(&s);
                grid(168, || {
                    self.hero(&s);
                    for card in cards {
                        let place = self.card(card, &s, light.0);
                        if card == Card::Of(self.measure) {
                            lit = place.middle();
                        }
                    }
                })
                .columns(2, 5)
                .spacing(GAP)
                .insets(14, PAD, 14, PAD);
                self.sheet(&s);
            });
        })
        .spacing(0)
        .align(Fill);
        self.ground(lit, light);
    }

    fn ground(&self, lit: (f32, f32), light: (Rgba, Rgba)) {
        let at = (animated(lit.0), animated(lit.1));
        backdrop(move |ui, [_, _, w, h]| {
            let t = ui.theme.clone();
            drawn::lay_ground(ui.c, &t, (w, h), at, light);
        });
    }

    /// The title bar: the app's name and the search field, beside the window's buttons
    fn bar(&mut self) {
        let e = env();
        let left = e.controls.0 + if e.controls.0 > 0.0 { 8.0 } else { PAD };
        let right = e.controls.1.max(PAD - 8.0) + 8.0;
        let field = SEARCH_W.min(e.width - left - e.controls.1 - 150.0).max(120.0);
        row(|| {
            row(|| {
                canvas(|ui, [x, y, w, _]| sky::draw(ui.c, Sky::PartlyCloudy, false, ui.theme.dark, [x, y, w])).size(22, 22);
                text(("Weather", "สภาพอากาศ")).font(13, 18, 600);
            })
            .insets(2, 0, 0, 0);
            spacer();
            let open = self.results_open();
            search_bar(("Search for a place", "ค้นหาสถานที่"), &mut self.search.words)
                .focused(&mut self.find)
                .width(field)
                .on_submit(|| self.add_first())
                .popover(open, || self.results())
                .on_dismiss(|| {
                    self.search = Search::default();
                    self.find = false;
                });
        })
        .height(BAR)
        .insets(0, right, 0, left)
        .moves_window();
    }

    /// Return in the search field: the first that was found
    fn add_first(&mut self) {
        if let Some(Ok(found)) = &self.search.found {
            if let Some(first) = found.first().cloned() {
                self.add(first);
            }
        }
    }

    /// "Chiang Mai today", and the places under it
    fn heading(&mut self, s: &Scene) {
        let (t, thai) = (theme(), env().thai);
        row(|| {
            text(self.places[self.shown].name(thai)).large_title().max_lines(1);
            let today = if s.evening() { ("tonight", "คืนนี้") } else { ("today", "วันนี้") };
            text(today).large_title().color(t.sub.alpha(t.sub.a * 0.68));
        })
        .spacing(10)
        .insets(0, PAD, 0, PAD);
        row(|| self.pills(thai)).insets(6, PAD, 0, PAD);
    }

    /// The places as pills; those there is no room for are behind the last one
    fn pills(&mut self, thai: bool) {
        let n = self.places.len();
        let end = env().width - PAD - 38.0;
        let mut x = PAD;
        for i in 0..n {
            let more = n - i;
            let w = text_width(self.places[i].name(thai), Style::new(12.5, 17.0, 600)).min(150.0) + 28.0;
            let last = more > 1 && x + w + 60.0 > end;
            let label = if last { format!("+{more}") } else { self.places[i].name(thai).to_string() };
            let w = if last { 48.0 } else { w };
            pill(&label, i == self.shown, w)
                .context_menu(|| {
                    menu_item(("Refresh", "รีเฟรช")).on_click(|| self.act("refresh", i));
                    divider();
                    menu_item(("Move Left", "เลื่อนไปทางซ้าย")).disabled(i == 0).on_click(|| self.act("up", i));
                    menu_item(("Move Right", "เลื่อนไปทางขวา")).disabled(i + 1 == n).on_click(|| self.act("down", i));
                    divider();
                    menu_item(("Remove", "เอาออก")).disabled(n < 2).on_click(|| self.act("remove", i));
                })
                // Those behind the last pill come round one by one
                .on_click(|| self.show(if last && self.shown >= i && self.shown + 1 < n { self.shown + 1 } else { i }));
            if last {
                break;
            }
            x += w + 8.0;
        }
        let t = theme();
        let add = icon(PLUS).drawn(16, 1.8).size(30, 30).corner_radius(15).color(t.sub);
        add.background(t.card.alpha(0.58 + 0.42 * add.hover())).border(1, t.strong).on_click(|| self.find = true);
    }

    /// The temperature, large, with what the sky does and what to expect over it
    fn hero(&mut self, s: &Scene) {
        let (Some(report), Some(current)) = (&s.report, &s.current) else {
            return self.waiting();
        };
        let thai = env().thai;
        stack(|| {
            let most = geometry().w - 182.0;
            let (sky, night) = (current.sky, current.night);
            canvas(move |ui, [x, y, w, _]| sky::draw(ui.c, sky, night, ui.theme.dark, [x + w - 128.0, y + 16.0, 112.0])).fill_max();
            column(|| {
                row(|| {
                    text(current.sky.name(thai)).font(14, 19, 600);
                    let clock = |at: i64| hour_text(at, report.offset, &s.region, thai);
                    text(outlook(report.outlook(s.now), current.sky, clock, thai)).caption().max_lines(1).secondary();
                })
                .spacing(10)
                .align(End)
                .insets(2, 0, 0, 0);
                spacer();
            });
            column(|| {
                spacer();
                row(|| {
                    // Three digits, or two and a minus, are written smaller
                    let words = degrees(current.temp, &s.region);
                    let style = |size: f32| Style::new(size, size * 1.08, 500).tracking(-0.045);
                    let size = [104.0, 88.0, 74.0].into_iter().find(|size| text_width(&words, style(*size)) <= most).unwrap_or(62.0);
                    text(words).font(size, size * 1.08, 500).tracking(-0.045);
                    if let Some(feels) = current.feels {
                        column(|| {
                            text(("feels", "รู้สึก")).font(12, 17, 500).secondary();
                            text(degrees(feels, &s.region)).font(17, 22, 550);
                        })
                        .spacing(-1.5)
                        .insets(0, 0, 13, 0);
                    }
                })
                .spacing(4)
                .align(End)
                .offset(-5, 4);
            });
        })
        .span(2)
        .height(CARD_H);
    }

    /// In the temperature's place while there is none: that it is being asked for, or why it did not come
    fn waiting(&mut self) {
        let key = self.places[self.shown].key();
        let failed = self.failed.get(&key).filter(|_| !self.asking.contains(&key)).map(|f| f.1);
        column(|| {
            match failed {
                Some(why) => text(trouble(why, env().thai)),
                None => text(("Getting the weather…", "กำลังรับข้อมูลสภาพอากาศ…")),
            }
            .font(15, 22, 500);
            if failed.is_some() {
                button(("Try Again", "ลองอีกครั้ง")).primary().min_width(96).on_click(|| self.act("refresh", self.shown));
            }
        })
        .spacing(14)
        .insets(20, 60, 0, 0)
        .span(2)
        .height(CARD_H);
    }

    /// A measure's card: its sign, its name, its value now and a small picture of it. Those with a chart have the arrow
    /// that brings it up below; the chosen one is a pane before the light. Where it stands.
    fn card(&mut self, card: Card, s: &Scene, heart: Rgba) -> Area {
        let (t, thai) = (theme(), env().thai);
        let measure = if let Card::Of(m) = card { Some(m) } else { None };
        let on = measure == Some(self.measure);
        let (ink, sub) = if on { (WHITE, WHITE.alpha(0.86)) } else { (t.text, t.sub) };
        let (sign, label) = sign(card, s, thai);
        let tile = column(|| {
            row(|| {
                let disc = if on { WHITE.alpha(0.2) } else { t.cell.alpha(t.cell.a * 0.9) };
                icon(sign).drawn(16, 1.7).size(28, 28).corner_radius(14).background(disc).color(ink).offset(-1, 0);
                if card == Card::Of(Measure::Temperature) {
                    text(&label).font(12.5, 17.5, 500).max_lines(1).color(ink).insets(0, 0, 0, 6);
                }
                spacer();
                corner(card, s, thai);
                if measure.is_some() {
                    let over = if on { 0.0 } else { hover() };
                    let (disc, arrow) = if on { (WHITE, heart) } else { (t.text.mix(t.accent, over), if t.dark { t.page } else { t.card }) };
                    icon(ARROW).drawn(14, 2).size(26, 26).corner_radius(13).background(disc).color(arrow);
                }
            })
            .spacing(0);
            if card == Card::Of(Measure::Temperature) {
                return;
            }
            text(&label).font(12.5, 17.5, 500).max_lines(1).color(ink).insets(6.25, 0, 0, 0);
            spacer();
            row(|| {
                let (value, unit) = value(card, s, thai);
                let style = |size: f32| Style::new(size, 34.0, 500).tracking(-0.02);
                let written = value.clone().unwrap_or("–".into());
                // Hours and minutes are written as small as the sun's way beside them asks for
                let most = geometry().w - 60.0;
                let size = match card {
                    Card::Daylight => [23.0, 20.0].into_iter().find(|size| text_width(&written, style(*size)) <= most).unwrap_or(17.0),
                    _ => 27.0,
                };
                // Larger text may need the picture's room as well
                let both = card != Card::Daylight || text_width(&written, style(size)) <= most;
                text(&written).font(size, 34, 500).tracking(-0.02).max_lines(1).color(if value.is_some() { ink } else { sub });
                if value.is_some() && !unit.is_empty() {
                    text(unit).font(11.5, 16.5, 500).max_lines(1).color(sub).insets(0, 0, 0, 4).offset(0, -3.75);
                }
                spacer();
                if both {
                    self.picture(card, s, on, (ink, sub));
                }
            })
            .spacing(0)
            .align(End);
        })
        .spacing(0)
        .insets(13, 14, 10, 14)
        .height(CARD_H)
        .corner_radius(16);
        match on {
            true => tile.background(heart.alpha(0.62)).border(1, WHITE.alpha(0.42)),
            false => tile.background(t.card).border(1, t.hair.alpha(t.hair.a * (0.7 + if measure.is_some() { tile.hover() } else { 0.0 }))),
        };
        if let (Card::Of(Measure::Temperature), Some(day), Some(current)) = (card, s.today(), &s.current) {
            tile.draw_behind(|ui, [x, y, w, h]| drawn::dial(ui, (x + w / 2.0, y + h - 26.0, 43.0), day, current.temp, &s.region, on));
        }
        if let Some(m) = measure {
            tile.on_click(|| {
                self.measure = m;
                if !m.has_days() {
                    self.span = Span::Hours;
                }
            });
        }
        tile.bounds()
    }

    /// The small picture at a card's lower right
    fn picture(&self, card: Card, s: &Scene, on: bool, (ink, sub): (Rgba, Rgba)) {
        let small = |draw: &dyn Fn(&mut Ui, f32, f32)| {
            canvas(|ui, [x, y, w, h]| draw(ui, x + w - BLEED, y + h - 7.0)).size(56.0 + BLEED, 40).offset(BLEED, 0);
        };
        match card {
            Card::Of(Measure::Wind) => {
                if let Some(from) = s.current.as_ref().and_then(|c| c.from) {
                    small(&|ui, right, foot| drawn::compass(ui.c, (right - 14.0, foot - 11.0), from, ink, sub));
                }
            }
            Card::Of(Measure::Rain) => small(&|ui, right, foot| {
                for (i, h) in s.hours().iter().step_by(3).take(8).enumerate() {
                    let tall = 3.0 + 21.0 * (h.chance / 100.0).clamp(0.0, 1.0);
                    ui.c.rect(right - 53.0 + i as f32 * 7.0, foot - tall, 4.0, tall, 2.0, ink.alpha(if h.chance >= 30.0 { 0.95 } else { 0.3 }));
                }
            }),
            Card::Of(m @ (Measure::Humidity | Measure::Pressure)) => {
                let marks = s.report.as_ref().map(|r| m.marks(r, Span::Hours, s.now, &s.region)).unwrap_or_default();
                let (low, high) = marks.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v.value), b.max(v.value)));
                let n = marks.len().saturating_sub(1).max(1) as f32;
                small(&|ui, right, foot| {
                    let at = |(i, v): (usize, f32)| (right - 52.0 + 52.0 * i as f32 / n, foot - 2.0 - 17.0 * (v - low) / (high - low).max(1.0));
                    let points: Vec<_> = marks.iter().map(|m| m.value).enumerate().map(at).collect();
                    drawn::stroke(ui.c, &points, ink.alpha(0.9), 1.5);
                });
            }
            Card::Of(Measure::Uv) => {
                if let Some(uv) = s.today().and_then(|d| d.uv) {
                    let words = i18n::sayf(env().thai, "{level} today", "วันนี้{level}", &[("level", uv_name(uv, env().thai))]);
                    let news = if uv >= 5.5 { 3 } else if uv >= 2.5 { 2 } else { 1 };
                    news_pill(&words, if on { None } else { Some(news) }).offset(0, -7);
                }
            }
            Card::Daylight => {
                if let Some((rise, set)) = s.today().and_then(|d| Some((d.sunrise?, d.sunset?))) {
                    let along = (s.now - rise) as f32 / (set - rise).max(1) as f32;
                    small(&|ui, right, foot| {
                        let t = ui.theme.clone();
                        drawn::sun_path(ui.c, &t, (right - 25.0, foot - 1.0), along);
                    });
                }
            }
            Card::Moon => {
                let (lit, grows) = moon(s.now);
                let south = self.places[self.shown].lat < 0.0;
                small(&|ui, right, foot| drawn::moon_face(ui.c, (right - 15.0, foot - 11.0, 13.0), lit, grows != south));
            }
            Card::Air => {
                if let Some(air) = s.report.as_ref().and_then(|r| r.air.as_ref()) {
                    let km = format!("{:.0}", air.km.max(1.0));
                    text(i18n::sayf(env().thai, "{km} km away", "ห่าง {km} กม.", &[("km", &km)])).font(11.5, 16.5, 500).max_lines(1).secondary().insets(0, 0, 0, 6).offset(0, -3.75);
                }
            }
            Card::Of(Measure::Temperature) => {}
        }
    }

    /// The sheet at the foot: the chart of the chosen measure, the next days, and where the figures come from
    fn sheet(&mut self, s: &Scene) {
        let (t, wide) = (theme(), env().width >= SHEET_WIDE);
        let left = ((env().width - 2.0 * PAD) * 0.54).round();
        column(|| {
            column(|| {
                let line = if wide { row } else { column };
                line(|| {
                    let chart = column(|| {
                        canvas(|ui, area| chart::draw(self, ui, area, s.report.as_deref(), s.now)).fill_max();
                    });
                    if wide {
                        chart.width(left);
                        vertical_divider(t.hair).insets(20, 14, 4, 13);
                    } else {
                        chart.height(236).insets(0, 20, 0, 0);
                    }
                    self.days(s, wide);
                })
                .spacing(if wide { 0 } else { 4 })
                .align(Fill)
                .insets(0, 0, 0, 20)
                .fill_max();
                self.credits(s);
            })
            .spacing(0)
            .align(Fill)
            .min_height(if wide { SHEET_H } else { 2.0 * SHEET_H + 8.0 })
            .background(t.card)
            .border(1, t.hair.alpha(t.hair.a * 0.7))
            .shadow(0, 26, hex(0x16181C).alpha(if t.dark { 0.4 } else { 0.1 }))
            .corner_radius(22)
            .fill_max();
        })
        .align(Fill)
        .insets(0, 8, 8, 8)
        .fill_max();
    }

    /// The next days as cards in their skies' colours, more of them to the right
    fn days(&mut self, s: &Scene, wide: bool) {
        let t = theme();
        let days = s.report.as_ref().map_or(&[][..], |r| r.coming(s.now));
        let across = geometry();
        let whole = column(|| {
            let per = ((geometry().w + GAP - 26.0) / (DAY_W + GAP)).floor().max(1.0) as usize;
            let last = days.len().saturating_sub(per);
            self.day = self.day.min(last);
            row(|| {
                text(("Next days", "วันถัดไป")).headline();
                if !days.is_empty() {
                    text(days.len()).font(16, 22, 500).secondary().offset(8, 0);
                }
                spacer();
                // One screenful to either side
                let ways = [("M14 7l-5 5l5 5", self.day > 0, self.day.saturating_sub(per)), ("M10 7l5 5l-5 5", self.day < last, (self.day + per).min(last))];
                for (path, usable, to) in ways.into_iter().filter(|_| !days.is_empty()) {
                    let arrow = icon(path).drawn(18, 1.8).size(28, 28).corner_radius(14).color(t.text.alpha(if usable { 1.0 } else { 0.3 }));
                    arrow.background(t.cell.alpha(t.cell.a * (1.0 + if usable { arrow.hover() } else { 0.0 })));
                    if usable {
                        arrow.on_click(|| self.day = to);
                    }
                }
            })
            .spacing(6)
            .height(28)
            .insets(0, 20, 0, 0);
            let shift = animated(self.day as f32 * (DAY_W + GAP));
            canvas(|ui, area| strip(ui, area, s, shift)).fill_max();
        })
        .spacing(11)
        .align(Fill)
        .insets(15, 0, 4, 0)
        .fill_max();
        let _ = across;
        if !wide {
            whole.height(213);
        }
    }

    /// Where the figures come from, how old they are, and what was sent for them
    fn credits(&mut self, s: &Scene) {
        let (t, thai) = (theme(), env().thai);
        let wide = env().width >= SHEET_WIDE;
        row(|| {
            let Some(report) = &s.report else { return };
            let (name, address) = fetch::credit(report.source);
            let source = text(i18n::sayf(thai, "Weather data by {name}", "ข้อมูลสภาพอากาศจาก {name}", &[("name", name)])).font(11, 15, 450);
            source.color(t.sub.mix(t.accent_ink, source.hover())).on_click(|| {
                if let Err(err) = symkit::open::open(std::path::Path::new(address), None) {
                    eprintln!("weather: {}", err.say(false));
                }
            });
            spacer();
            text(self.age(thai)).font(11, 15, 450).max_lines(1).secondary();
        })
        .spacing(12)
        .align(Start)
        .height(if wide { 33 } else { 31 })
        .insets(if wide { 6 } else { 4 }, 20, 0, 20);
    }

    /// How old what is shown is, and why there is nothing newer
    fn age(&self, thai: bool) -> String {
        let key = self.places[self.shown].key();
        let minutes = self.kept.get(&key).map_or(0, |k| if self.demo.is_some() { 4 } else { SystemTime::now().duration_since(k.asked).map_or(0, |d| d.as_secs() / 60) });
        let age = match (self.asking.contains(&key), minutes) {
            (true, _) => say(thai, "Refreshing…", "กำลังรีเฟรช…").to_string(),
            (_, 0) => say(thai, "Updated just now", "อัปเดตเมื่อครู่").to_string(),
            (_, 1..=99) => i18n::sayf(thai, "Updated {n} min ago", "อัปเดตเมื่อ {n} นาทีก่อน", &[("n", &minutes.to_string())]),
            _ => i18n::sayf(thai, "Updated {n} h ago", "อัปเดตเมื่อ {n} ชั่วโมงก่อน", &[("n", &(minutes / 60).to_string())]),
        };
        match self.failed.get(&key) {
            Some((_, why)) => format!("{age} · {}", trouble(*why, thai)),
            None => age,
        }
    }

    /// What the search found, in a pane under the field
    fn results(&mut self) {
        let (t, thai) = (theme(), env().thai);
        let found = self.search.found.clone();
        let words = match &found {
            None => say(thai, "Searching…", "กำลังค้นหา…"),
            Some(Err(why)) => trouble(*why, thai),
            Some(Ok(list)) if list.is_empty() => say(thai, "No place has that name", "ไม่พบสถานที่ชื่อนี้"),
            Some(Ok(_)) => "",
        };
        if !words.is_empty() {
            text(words).font(13, 18, 450).max_lines(1).secondary().insets(0, 16, 0, 16).size(300, 48);
            return;
        }
        column(|| {
            for place in found.and_then(Result::ok).unwrap_or_default() {
                let line = column(|| {
                    text(place.name(thai)).font(13, 18, 600).max_lines(1);
                    text(place.area(thai)).font(11.5, 16.5, 450).max_lines(1).secondary();
                })
                .spacing(-0.25)
                .insets(6, 10, 5.75, 10)
                .width(288)
                .corner_radius(kit::R_ROW);
                line.background(t.strong.alpha(t.strong.a * line.hover())).on_click(|| self.add(place));
            }
            text(i18n::sayf(thai, "Names from {name}", "ชื่อสถานที่จาก {name}", &[("name", "GeoNames")])).font(11, 16, 450).secondary().insets(5, 10, 7, 10);
        })
        .spacing(0)
        .insets(6, 6, 0, 6);
    }
}

/// A card's sign and its name
fn sign(card: Card, s: &Scene, thai: bool) -> (&'static str, String) {
    match card {
        Card::Of(Measure::Wind) => {
            let name = Measure::Wind.name(thai);
            let from = s.current.as_ref().and_then(|c| c.from).map(|f| wind_name(f, thai));
            (WIND, from.map_or_else(|| name.into(), |f| format!("{name} · {f}")))
        }
        Card::Of(m) => {
            let sign = match m {
                Measure::Temperature => WARMTH,
                Measure::Rain => RAIN,
                Measure::Humidity => DROP,
                Measure::Uv => UV,
                _ => GAUGE,
            };
            (sign, m.name(thai).into())
        }
        Card::Daylight => (DAYLIGHT, say(thai, "Daylight", "ช่วงกลางวัน").into()),
        Card::Moon => (MOON, say(thai, "Moon", "ดวงจันทร์").into()),
        Card::Air => (LEAF, say(thai, "Fine dust PM2.5", "ฝุ่น PM2.5").into()),
    }
}

/// A card's value now, and its unit
fn value(card: Card, s: &Scene, thai: bool) -> (Option<String>, &'static str) {
    let (current, hour) = (s.current.as_ref(), s.hours().first());
    match card {
        Card::Of(m) => {
            let v = match m {
                Measure::Wind => current.and_then(|c| c.wind).map(|w| speed(w, &s.region)),
                Measure::Rain => hour.map(|h| h.chance),
                Measure::Humidity => current.and_then(|c| c.humidity).or(hour.and_then(|h| h.humidity)),
                Measure::Uv => hour.and_then(|h| if h.night { Some(0.0) } else { h.uv }),
                Measure::Pressure => current.and_then(|c| c.pressure).or(hour.and_then(|h| h.pressure)),
                Measure::Temperature => None,
            };
            (v.map(|v| format!("{:.0}", whole(v))), m.unit(&s.region, thai))
        }
        Card::Daylight => {
            let long = s.today().and_then(|d| Some(d.sunset? - d.sunrise?));
            (long.map(|l| i18n::sayf(thai, "{h}h {m}m", "{h} ชม. {m} น.", &[("h", &(l / HOUR).to_string()), ("m", &(l % HOUR / 60).to_string())])), "")
        }
        Card::Moon => (Some(format!("{:.0}", moon(s.now).0 * 100.0)), "%"),
        Card::Air => (s.report.as_ref().and_then(|r| r.air.as_ref()).map(|a| format!("{:.0}", whole(a.pm25))), "µg/m³"),
    }
}

/// What a card says at its upper right: when the sun sets, the moon's phase, how bad the dust is
fn corner(card: Card, s: &Scene, thai: bool) {
    let words = match card {
        Card::Daylight => {
            let Some((rise, set)) = s.today().and_then(|d| Some((d.sunrise?, d.sunset?))) else { return };
            let time = |at: i64| clock_text(at, s.offset(), &s.region, thai);
            match s.now < rise {
                true => i18n::sayf(thai, "Sunrise {time}", "ขึ้น {time}", &[("time", &time(rise))]),
                false => i18n::sayf(thai, "Sunset {time}", "ตก {time}", &[("time", &time(set))]),
            }
        }
        Card::Moon => {
            let (lit, grows) = moon(s.now);
            // The Thai calendar's day, where the service gives it and the words are Thai
            s.today().and_then(|d| d.lunar.clone()).filter(|_| thai).unwrap_or_else(|| phase_name(lit, grows, thai).into())
        }
        Card::Air => {
            if let Some(air) = s.report.as_ref().and_then(|r| r.air.as_ref()) {
                let (words, news) = air_name(air, thai);
                news_pill(words, Some(news));
            }
            return;
        }
        Card::Of(_) => return,
    };
    text(words).font(11.5, 16.5, 500).secondary();
}

/// A place's name on a pill, `on` for the one that is shown
fn pill(label: &str, on: bool, w: f32) -> Node {
    let t = theme();
    let pill = text(label).font(12.5, 17, if on { 600 } else { 500 }).max_lines(1).centered().size(w, 30).corner_radius(15);
    match on {
        true => pill.background(if t.dark { t.raised } else { t.card }).shadow(1, 4, hex(0x16181C).alpha(0.12)),
        // Paper enough to be read on the light
        false => pill.background(t.card.alpha(0.58 + 0.42 * pill.hover())).border(1, t.strong).color(t.sub),
    }
}

/// Words in a small pill: on what they mean, good (1) to bad (3), or on the light
fn news_pill(words: &str, news: Option<u8>) -> Node {
    let t = theme();
    let ink = match news {
        None => WHITE,
        Some(1) => t.good,
        Some(2) => t.warn,
        Some(_) => t.err,
    };
    text(words).font(11, 14, 600).color(ink).insets(2.5, 7, 2.5, 7).corner_radius(9.5).background(ink.alpha(if news.is_none() { 0.22 } else { 0.12 }))
}

/// The next days' cards beside each other, moved along by `shift`
fn strip(ui: &mut Ui, [x, y, w, h]: [f32; 4], s: &Scene, shift: f32) {
    let tall = h.min(176.0);
    let days = s.report.as_ref().map_or(&[][..], |r| r.coming(s.now));
    if days.is_empty() {
        let mut dx = 0.0;
        while dx + DAY_W <= w {
            ui.c.rect(x + dx, y, DAY_W, tall, 14.0, ui.theme.cell);
            dx += DAY_W + GAP;
        }
    }
    let today = (s.now + s.offset()).div_euclid(DAY);
    for (i, day) in days.iter().enumerate() {
        let dx = i as f32 * (DAY_W + GAP) - shift;
        if dx > w || dx < -DAY_W {
            continue;
        }
        // A card is drawn again only when something on it is another
        let key = format!("{day:?} {i} {tall} {} {} {} {} {}", s.region.celsius, day.day - today, i18n::code(), ui.thai, ui.c.scale);
        let kept = DAY_CARDS.with_borrow(|all| all.get(&key).cloned());
        let picture = kept.unwrap_or_else(|| {
            let picture = Rc::new(drawn::day_card(ui, day, i, tall, &s.region, today));
            DAY_CARDS.with_borrow_mut(|all| {
                if all.len() >= 40 {
                    all.clear();
                }
                all.insert(key, picture.clone());
            });
            picture
        });
        ui.c.put(&picture, x + dx, y);
    }
}

thread_local!(static DAY_CARDS: RefCell<HashMap<String, Rc<Pixmap>>> = RefCell::default());
