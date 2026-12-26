//! The window: a title bar, the shown place with its measures on cards, and a sheet with the chart and the next days.

use std::time::SystemTime;

use symkit::{paint::hex, prelude::*};

use crate::{
    chart,
    components::{
        card::{Card, CARD_H},
        day_card::{day_cards, DAY_W, GAP},
        ground, sky_image, tab,
    },
    fetch,
    measure::Measure,
    scene::Scene,
    sky::Sky,
    words::{outlook, trouble},
    Search, Weather,
};

/// The room at both sides of the window
const SIDE: f32 = 28.0;
/// From here on the next days stand beside the chart, not under it
const WIDE: f32 = 760.0;

impl Weather {
    pub fn home(&mut self) {
        let s = self.scene();
        let glow = match &s.current {
            Some(now) => ground::glow(now.temp),
            None if theme().dark => (hex(0x39455F), hex(0x56678A)),
            None => (hex(0x7F95BA), hex(0xC9D5E8)),
        };
        let mut chosen = Area::default();
        column(|| {
            self.title_bar();
            scroll(|| {
                self.name(&s);
                self.tabs();
                chosen = self.cards(&s, glow.0);
                column(|| self.sheet(&s)).align(Fill).padding(8).fill_max();
            });
        })
        .spacing(0)
        .align(Fill);

        // The light stands behind the chosen card, and goes with it
        let (x, y) = chosen.middle();
        let light = (animated(x), animated(y));
        backdrop(|c| {
            let t = c.theme();
            ground::lay_ground(c.ui.c, &t, (c.width, c.height), light, glow);
        });
    }

    fn scene(&self) -> Scene {
        let (now, place) = (self.now(), &self.places[self.shown]);
        let report = self.kept.get(&place.key()).map(|k| k.report.clone());
        let current = report.as_ref().map(|r| r.at(now));
        Scene { now, report, current, region: self.region.clone(), thai: env().thai, south: place.lat < 0.0 }
    }

    fn title_bar(&mut self) {
        title_bar(|| {
            sky_image(Sky::PartlyCloudy, false).size(22, 22);
            text(("Weather", "สภาพอากาศ")).caption().semibold();
            spacer();
            let open = self.results_open();
            search_bar(("Search for a place", "ค้นหาสถานที่"), &mut self.search.words)
                .width(230.0f32.min(env().width * 0.35))
                .focused(&mut self.find)
                .on_submit(|| self.add_first())
                .popover(open, || self.results())
                .on_dismiss(|| {
                    self.search = Search::default();
                    self.find = false;
                });
        });
    }

    /// "Chiang Mai today", and a button that asks for its weather anew
    fn name(&mut self, s: &Scene) {
        row(|| {
            text(self.places[self.shown].name(s.thai)).large_title().fit();
            let today = if s.evening() { ("tonight", "คืนนี้") } else { ("today", "วันนี้") };
            text(today).large_title().secondary();
            spacer();
            if self.asking.contains(&self.places[self.shown].key()) {
                stack(|| {
                    spinner();
                })
                .size(30, 30);
            } else {
                icon_button(Icons::Refresh).help(("Refresh", "รีเฟรช")).on_click(|| self.act("refresh", self.shown));
            }
        })
        .padding_horizontal(SIDE);
    }

    /// The places that are kept, and a way to another
    fn tabs(&mut self) {
        flow_row(|| {
            for i in 0..self.places.len() {
                let name = self.places[i].name(env().thai).to_string();
                tab(&name, i == self.shown).context_menu(|| self.place_menu(i)).on_click(|| self.show(i));
            }
            icon_button(Icons::Add).on_click(|| self.find = true);
        })
        .padding_horizontal(SIDE)
        .padding_vertical(6);
    }

    fn place_menu(&mut self, i: usize) {
        let last = self.places.len() - 1;
        menu_item(("Refresh", "รีเฟรช")).on_click(|| self.act("refresh", i));
        divider();
        menu_item(("Move Left", "เลื่อนไปทางซ้าย")).disabled(i == 0).on_click(|| self.act("up", i));
        menu_item(("Move Right", "เลื่อนไปทางขวา")).disabled(i == last).on_click(|| self.act("down", i));
        divider();
        menu_item(("Remove", "เอาออก")).disabled(last == 0).on_click(|| self.act("remove", i));
    }

    /// The weather now and a card for each measure. Where the chosen card stands.
    fn cards(&mut self, s: &Scene, glow: symkit::paint::Rgba) -> Area {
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
        let mut chosen = Area::default();
        grid(168, || {
            self.now_large(s);
            for card in cards {
                let shown = card == Card::Of(self.measure);
                let node = card.show(s, shown, glow);
                if shown {
                    chosen = node.bounds();
                }
                if let Card::Of(measure) = card {
                    node.on_click(|| self.measure = measure);
                }
            }
        })
        .columns(2, 5)
        .spacing(GAP)
        .padding(SIDE)
        .padding_vertical(12);
        chosen
    }

    /// The temperature, large, before the sky
    fn now_large(&mut self, s: &Scene) {
        let (Some(report), Some(now)) = (&s.report, &s.current) else {
            return self.waiting();
        };
        stack(|| {
            row(|| {
                spacer();
                sky_image(now.sky, now.night).size(108, 108);
            })
            .padding_top(20);
            column(|| {
                row(|| {
                    text(now.sky.name(s.thai)).headline();
                    text(outlook(report.outlook(s.now), now.sky, |at| s.hour(at), s.thai)).caption().max_lines(1).secondary();
                })
                .align(End);
                spacer();
                row(|| {
                    text(s.degrees(now.temp)).display().font_size(82).fit();
                    if let Some(feels) = now.feels {
                        column(|| {
                            text(("feels", "รู้สึก")).caption().secondary();
                            text(s.degrees(feels)).headline();
                        })
                        .spacing(0)
                        .padding_bottom(10);
                    }
                })
                .align(End);
            });
        })
        .span(2)
        .height(CARD_H);
    }

    /// In its place while there is no weather: that it is being asked for, or why it did not come
    fn waiting(&mut self) {
        let key = self.places[self.shown].key();
        let failed = self.failed.get(&key).filter(|_| !self.asking.contains(&key)).map(|f| f.1);
        column(|| match failed {
            None => drop(text(("Getting the weather…", "กำลังรับข้อมูลสภาพอากาศ…"))),
            Some(why) => {
                text(trouble(why, env().thai));
                button(("Try Again", "ลองอีกครั้ง")).primary().on_click(|| self.act("refresh", self.shown));
            }
        })
        .spacing(14)
        .padding_vertical(20)
        .span(2)
        .height(CARD_H);
    }

    /// The chart of the chosen measure, the next days, and where the figures come from
    fn sheet(&mut self, s: &Scene) {
        let (t, width) = (theme(), env().width);
        let wide = width >= WIDE;
        column(|| {
            let beside = if wide { row } else { column };
            beside(|| {
                let chart = column(|| {
                    canvas(|c| {
                        let area = c.area();
                        chart::draw(self, c.ui, area, s.report.as_deref(), s.now);
                    })
                    .fill_max();
                });
                if wide {
                    chart.width((width * 0.5).round());
                    vertical_divider(t.hair).padding_vertical(14);
                } else {
                    chart.height(236).padding_end(20);
                }
                self.next_days(s);
            })
            .spacing(14)
            .align(Fill)
            .fill_max();
            self.credits(s);
        })
        .align(Fill)
        .padding_start(20)
        .min_height(if wide { 238 } else { 484 })
        .background(t.card)
        .border(1, t.hair)
        .corner_radius(22)
        .fill_max();
    }

    fn next_days(&mut self, s: &Scene) {
        let days = column(|| {
            // One screenful to either side
            let fit = ((geometry().w + GAP) / (DAY_W + GAP)).max(1.0) as usize;
            let last = s.days().len().saturating_sub(fit);
            self.day = self.day.min(last);
            row(|| {
                text(("Next days", "วันถัดไป")).headline();
                text(s.days().len()).headline().secondary();
                spacer();
                icon_button(Icons::ChevronLeft).disabled(self.day == 0).on_click(|| self.day = self.day.saturating_sub(fit));
                icon_button(Icons::ChevronRight).disabled(self.day == last).on_click(|| self.day = (self.day + fit).min(last));
            })
            .padding_end(20);
            let shift = animated(self.day as f32 * (DAY_W + GAP));
            canvas(|c| day_cards(c, s, shift)).fill_max();
        });
        days.spacing(10).align(Fill).padding_top(14).fill_max();
        if env().width < WIDE {
            days.height(213);
        }
    }

    /// Where the figures come from, and how old they are
    fn credits(&self, s: &Scene) {
        let Some(report) = &s.report else { return };
        let (name, address) = fetch::credit(report);
        row(|| {
            link(filled(("Weather data by {name}", "ข้อมูลสภาพอากาศจาก {name}"), &[("name", name)]), address).footnote().color(theme().sub);
            spacer();
            text(self.age()).footnote().max_lines(1).secondary();
        })
        .padding_end(20)
        .padding_bottom(12);
    }

    /// How old what is shown is, and why there is nothing newer
    fn age(&self) -> String {
        let key = self.places[self.shown].key();
        let asked = self.kept.get(&key).map(|k| SystemTime::now().duration_since(k.asked).map_or(0, |d| d.as_secs() / 60));
        let minutes = if self.demo.is_some() { 4 } else { asked.unwrap_or(0) };
        let age = match minutes {
            _ if self.asking.contains(&key) => ("Refreshing…", "กำลังรีเฟรช…").words(),
            0 => ("Updated just now", "อัปเดตเมื่อครู่").words(),
            1..=99 => filled(("Updated {n} min ago", "อัปเดตเมื่อ {n} นาทีก่อน"), &[("n", &minutes.to_string())]),
            _ => filled(("Updated {n} h ago", "อัปเดตเมื่อ {n} ชั่วโมงก่อน"), &[("n", &(minutes / 60).to_string())]),
        };
        match self.failed.get(&key) {
            Some((_, why)) => format!("{age} · {}", trouble(*why, env().thai)),
            None => age,
        }
    }

    /// Return in the search field: the first that was found
    fn add_first(&mut self) {
        let first = self.search.found.as_ref().and_then(|found| found.as_ref().ok()?.first().cloned());
        if let Some(place) = first {
            self.add(place);
        }
    }

    /// What the search found, in a pane under the field
    fn results(&mut self) {
        let thai = env().thai;
        column(|| match self.search.found.clone() {
            None => drop(text(("Searching…", "กำลังค้นหา…")).secondary().padding(10)),
            Some(Err(why)) => drop(text(trouble(why, thai)).secondary().padding(10)),
            Some(Ok(found)) if found.is_empty() => drop(text(("No place has that name", "ไม่พบสถานที่ชื่อนี้")).secondary().padding(10)),
            Some(Ok(found)) => {
                for place in found {
                    column(|| {
                        text(place.name(thai)).semibold().max_lines(1);
                        text(place.area(thai)).caption().secondary().max_lines(1);
                    })
                    .spacing(0)
                    .padding(8)
                    .corner_radius(11)
                    .hoverable()
                    .on_click(|| self.add(place));
                }
                text(filled(("Names from {name}", "ชื่อสถานที่จาก {name}"), &[("name", "GeoNames")])).footnote().secondary().padding(8);
            }
        })
        .spacing(0)
        .align(Fill)
        .padding(6)
        .width(300);
    }
}
