//! The chosen measure over the next day or the next ten: a dash at each value on a dotted stem, one scale with quiet
//! lines, and the exact value where the pointer is.

use symkit::{form::line_right, i18n, kit, text::Style, ui::Ui};

use crate::{
    components::dials::stroke,
    measure::{Mark, Measure, Span},
    report::{date_of, Report, DAY},
    say, sky,
    words::hour_text,
    Weather,
};

const SCALE_W: f32 = 34.0;
const HEAD: f32 = 58.0;
const FOOT: f32 = 24.0;

pub fn draw(app: &mut Weather, ui: &mut Ui, [x, y, w, h]: [f32; 4], report: Option<&Report>, now: i64) {
    let thai = ui.thai;
    let t = ui.theme.clone();
    let region = app.region.clone();
    let measure = app.measure;
    let title = ui.c.lay(ui.text, measure.name(thai), Style::new(16.0, 22.0, 600), None);
    ui.c.text(ui.text, &title, x, y + 18.0, t.text);
    let unit = match measure {
        Measure::Temperature => if region.celsius { "°C" } else { "°F" },
        m => m.unit(&region, thai),
    };
    if !unit.is_empty() {
        let laid = ui.c.lay(ui.text, unit, Style::new(12.0, 16.0, 500), None);
        ui.c.text(ui.text, &laid, x + title.width + 8.0, y + 23.0, t.sub);
    }

    // A day or ten
    let mut right = x + w;
    for (span, label) in [(Span::Days, say(thai, "10 days", "10 วัน")), (Span::Hours, say(thai, "24 hours", "24 ชั่วโมง"))] {
        let usable = span == Span::Hours || measure.has_days();
        let on = app.span == span;
        let laid = ui.c.lay(ui.text, label, Style::new(12.0, 16.0, if on { 600 } else { 500 }), None);
        let pw = laid.width + 24.0;
        let (px, py, ph) = (right - pw, y + 15.0, 28.0);
        let id = format!("span {span:?}");
        let over = if usable { ui.hover(&id, px, py, pw, ph) } else { 0.0 };
        ui.c.rect(px, py, pw, ph, ph / 2.0, t.cell.alpha(t.cell.a * over));
        ui.c.border(px, py, pw, ph, ph / 2.0, if on { 1.4 } else { 1.0 }, if on { t.text } else { t.strong });
        ui.c.text(ui.text, &laid, px + 12.0, py + (ph - laid.height) / 2.0, if on { t.text } else { t.sub.alpha(if usable { t.sub.a } else { kit::DISABLED }) });
        if usable && ui.clicked(&id, px, py, pw, ph) {
            app.span = span;
        }
        right = px - 8.0;
    }

    let Some(report) = report else {
        for i in 0..=4 {
            ui.c.rect(x + SCALE_W, y + HEAD + (h - HEAD - FOOT) * i as f32 / 4.0, w - SCALE_W, 1.0, 0.0, t.hair.alpha(t.hair.a * 0.8));
        }
        return;
    };
    let marks = measure.marks(report, app.span, now, &region);
    if marks.is_empty() {
        let words = say(thai, "The service has no figures for this", "บริการไม่มีข้อมูลส่วนนี้");
        symkit::form::line(ui, words, x, y + h / 2.0, 13.0, 450, t.sub, x + w);
        return;
    }
    let (foot, top, step) = measure.scale(&marks);
    let (px, py, pw, ph) = (x + SCALE_W, y + HEAD, w - SCALE_W, h - HEAD - FOOT);
    let height = |v: f32| py + ph - (v - foot) / (top - foot) * ph;
    let lines = ((top - foot) / step).round() as usize;
    for i in 0..=lines {
        let v = foot + step * i as f32;
        let ly = height(v);
        ui.c.rect(px, ly, pw, 1.0, 0.0, t.hair.alpha(t.hair.a * if i == 0 { 1.4 } else { 0.8 }));
        line_right(ui, &format!("{v:.0}"), px - 10.0, ly, 11.0, t.sub);
    }

    let slot = pw / marks.len() as f32;
    let centre = |i: usize| px + slot * (i as f32 + 0.5);
    let pointed = ui.pointer().filter(|p| p.0 >= px && p.0 < px + pw && p.1 >= py - 10.0 && p.1 < py + ph + FOOT).map(|p| (((p.0 - px) / slot) as usize).min(marks.len() - 1));
    let dash = (slot * 0.52).clamp(7.0, 22.0);
    for (i, m) in marks.iter().enumerate() {
        let (cx, lit) = (centre(i), pointed == Some(i));
        let base = m.low.map_or(py + ph, height);
        dotted(ui, cx, height(m.value) + 4.0, base - if m.low.is_some() { 4.0 } else { 0.0 }, t.text.alpha(if lit { 0.9 } else { 0.32 }));
        let ink = colour(measure, m.value, &region, &t);
        ui.c.rect(cx - dash / 2.0, height(m.value) - 1.75, dash, 3.5, 1.75, ink);
        if let Some(low) = m.low {
            ui.c.rect(cx - dash / 2.0, height(low) - 1.75, dash, 3.5, 1.75, colour(measure, low, &region, &t));
        }
    }

    // Every third hour that three divides, or every day
    for (i, m) in marks.iter().enumerate() {
        let (words, shown) = match app.span {
            Span::Hours => {
                let hour = (m.at + report.offset).rem_euclid(DAY) / 3600;
                (hour_text(m.at, report.offset, &region, thai), hour % 3 == 0)
            }
            Span::Days => {
                let day = (m.at + report.offset).div_euclid(DAY);
                (i18n::day(thai, (day + 4).rem_euclid(7) as usize).to_string(), true)
            }
        };
        if shown {
            let laid = ui.c.lay(ui.text, &words, Style::new(11.0, 14.0, 500), None);
            ui.c.text(ui.text, &laid, (centre(i) - laid.width / 2.0).clamp(px, px + pw - laid.width), py + ph + 8.0, if pointed == Some(i) { t.text } else { t.sub });
        }
    }
    if let Some(i) = pointed {
        tip(app, ui, &marks[i], report, (centre(i), height(marks[i].value)), [px, py, pw]);
    }
}

/// Temperatures in their own colours, rain worth an umbrella in blue, the rest in ink
fn colour(measure: Measure, v: f32, region: &symkit::prefs::Region, t: &symkit::theme::Theme) -> symkit::paint::Rgba {
    match measure {
        Measure::Temperature => sky::heat(if region.celsius { v } else { (v - 32.0) / 1.8 }),
        Measure::Rain if v >= 30.0 => t.accent,
        _ => t.text,
    }
}

/// A stem of dots from `from` down to `to`
fn dotted(ui: &mut Ui, x: f32, from: f32, to: f32, ink: symkit::paint::Rgba) {
    let mut y = from + 2.0;
    while y < to - 0.5 {
        stroke(ui.c, &[(x, y), (x, y + 0.8)], ink, 1.2);
        y += 4.2;
    }
}

/// The value under the pointer, with its time, on a small card beside the mark
fn tip(app: &Weather, ui: &mut Ui, m: &Mark, report: &Report, (cx, cy): (f32, f32), [px, py, pw]: [f32; 3]) {
    let thai = ui.thai;
    let t = ui.theme.clone();
    let value = match m.low {
        Some(low) => format!("{} – {}", app.measure.text(low, &app.region, thai), app.measure.text(m.value, &app.region, thai)),
        None => app.measure.text(m.value, &app.region, thai),
    };
    let when = match app.span {
        Span::Hours => hour_text(m.at, report.offset, &app.region, thai),
        Span::Days => {
            let day = (m.at + report.offset).div_euclid(DAY);
            let (month, date) = date_of(day);
            i18n::short_date(thai, (day + 4).rem_euclid(7) as usize, date as i32, month as usize - 1)
        }
    };
    let big = ui.c.lay(ui.text, &value, Style::new(16.0, 21.0, 600), None);
    let small = ui.c.lay(ui.text, &when, Style::new(11.0, 15.0, 500), None);
    let w = big.width.max(small.width) + 24.0;
    let x = if cx + 14.0 + w > px + pw { cx - 14.0 - w } else { cx + 14.0 };
    let y = (cy - 24.0).max(py - 18.0);
    ui.c.shadow(x, y, w, 48.0, 10.0, 2.0, 10.0, 0.0, symkit::paint::hex(0x16181C).alpha(0.16));
    ui.c.rect(x, y, w, 48.0, 10.0, if t.dark { t.raised } else { symkit::paint::hex(0xF4F6F9) });
    ui.c.border(x, y, w, 48.0, 10.0, 1.0, t.hair);
    ui.c.text(ui.text, &big, x + 12.0, y + 5.0, t.text);
    ui.c.text(ui.text, &small, x + 12.0, y + 27.0, t.sub);
}
