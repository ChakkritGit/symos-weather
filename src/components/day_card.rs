//! The next days, each on a card in its sky's colours.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use symkit::{
    i18n,
    paint::{hex, Canvas, Rgba},
    text::Style,
    ui::Ui,
    view::Draw,
};
use tiny_skia::Pixmap;

use crate::{
    components::ground::blob,
    measure::{degrees, whole},
    report::{date_of, Day, DAY},
    say,
    scene::Scene,
    sky::{self, Sky},
};

/// How wide a day's card is, and the room to the next
pub const DAY_W: f32 = 104.0;
pub const GAP: f32 = 12.0;

/// A day's colours, top to bottom: deep enough for white words
fn day_colours(day: &Day) -> (Rgba, Rgba, Rgba) {
    let (top, foot, light) = match day.sky {
        Sky::Clear | Sky::MostlyClear | Sky::PartlyCloudy if day.high >= 34.0 => (0xC2410C, 0x9A2A12, 0xFFB454),
        Sky::Clear | Sky::MostlyClear => (0x1F6FD6, 0x1B4DB5, 0x5FD0F5),
        Sky::PartlyCloudy => (0x3A73C4, 0x2B539E, 0x9ED0F5),
        Sky::MostlyCloudy | Sky::Cloudy | Sky::Fog => (0x5A7195, 0x42567A, 0xB7C8DF),
        Sky::LightRain | Sky::Rain | Sky::HeavyRain => (0x17708F, 0x1B3F86, 0x54D0D6),
        Sky::Storm => (0x6B3FC4, 0x3C2A86, 0xD98BF0),
        Sky::Snow | Sky::Sleet => (0x4A7FC0, 0x3A5C9C, 0xD4ECFF),
    };
    (hex(top), hex(foot), hex(light))
}

/// One day's card, drawn apart so its lights keep inside its corners
fn day_card(ui: &mut Ui, day: &Day, i: usize, h: f32, region: &symkit::prefs::Region, today: i64) -> Pixmap {
    let thai = ui.thai;
    let (top, foot, light) = day_colours(day);
    let mut c = Canvas::new(DAY_W, h, ui.c.scale);
    c.rect_gradient(0.0, 0.0, DAY_W, h, 0.0, top, foot);
    // A light of its own, where no words stand; never the same place twice in a row
    blob(&mut c, [if i % 2 == 0 { DAY_W * 0.9 } else { DAY_W * 0.12 }, h * 0.46, 62.0, 54.0], light, 0.62);
    let white = hex(0xFFFFFF);
    let (month, date) = date_of(day.day);
    let name = match day.day - today {
        0 => say(thai, "Today", "วันนี้").to_string(),
        _ => i18n::day(thai, (day.day + 4).rem_euclid(7) as usize).to_string(),
    };
    let laid = c.lay(ui.text, &name, Style::new(13.0, 18.0, 650), None);
    c.text(ui.text, &laid, 12.0, 10.0, white);
    let laid = c.lay(ui.text, &format!("{date} {}", i18n::month(thai, month as usize - 1)), Style::new(11.0, 15.0, 500), None);
    c.text(ui.text, &laid, 12.0, 28.0, white.alpha(0.86));
    let size = (h - 104.0).clamp(36.0, 52.0);
    sky::draw(&mut c, day.sky, false, true, [(DAY_W - size) / 2.0, 46.0 + (h - 104.0 - size) / 2.0, size]);
    let high = c.lay(ui.text, &degrees(day.high, region), Style::new(21.0, 26.0, 600).tracking(-0.02), None);
    c.text(ui.text, &high, 12.0, h - 53.0, white);
    let low = c.lay(ui.text, &degrees(day.low, region), Style::new(13.0, 18.0, 500), None);
    c.text(ui.text, &low, 14.0 + high.width, h - 47.0, white.alpha(0.86));
    if let Some(chance) = day.chance {
        let chance = [("chance", &*format!("{:.0}%", whole(chance)))];
        let snow = matches!(day.sky, Sky::Snow | Sky::Sleet);
        let words = if snow { i18n::sayf(thai, "Snow {chance}", "หิมะ {chance}", &chance) } else { i18n::sayf(thai, "Rain {chance}", "ฝน {chance}", &chance) };
        let laid = c.lay(ui.text, &words, Style::new(11.0, 15.0, 500), None);
        c.text(ui.text, &laid, 12.0, h - 25.0, white.alpha(0.9));
    }
    c.clip(&symkit::paint::rounded(0.0, 0.0, DAY_W, h, 14.0));
    c.pixmap
}

/// The cards beside each other, moved along by `shift`
pub fn day_cards(c: &mut Draw, s: &Scene, shift: f32) {
    let tall = c.height.min(176.0);
    let days = s.days();
    if days.is_empty() {
        let cell = c.theme().cell;
        for i in 0..(c.width / (DAY_W + GAP)) as usize {
            c.rect([i as f32 * (DAY_W + GAP), 0.0, DAY_W, tall], 14.0, cell);
        }
    }
    let today = (s.now + s.offset()).div_euclid(DAY);
    for (i, day) in days.iter().enumerate() {
        let x = i as f32 * (DAY_W + GAP) - shift;
        if x > c.width || x < -DAY_W {
            continue;
        }
        // A card is drawn again only when something on it is another
        let key = format!("{day:?} {i} {tall} {} {} {} {} {}", s.region.celsius, day.day - today, i18n::code(), s.thai, c.ui.c.scale);
        let kept = KEPT.with_borrow(|all| all.get(&key).cloned());
        let picture = kept.unwrap_or_else(|| {
            let picture = Rc::new(day_card(c.ui, day, i, tall, &s.region, today));
            KEPT.with_borrow_mut(|all| {
                if all.len() >= 40 {
                    all.clear();
                }
                all.insert(key, picture.clone());
            });
            picture
        });
        let (x, y) = c.at(x, 0.0);
        c.ui.c.put(&picture, x, y);
    }
}

thread_local!(static KEPT: RefCell<HashMap<String, Rc<Pixmap>>> = RefCell::default());
