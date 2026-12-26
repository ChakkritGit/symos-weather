//! What a card shows and the chart draws, in the units of the person's region.

use symkit::prefs::{Region, Units};

use crate::{
    report::{Report, DAY},
    say,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    Temperature,
    Wind,
    Rain,
    Humidity,
    Uv,
    Pressure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    Hours,
    Days,
}

/// One mark of the chart; a day's temperature has its low as well
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: i64,
    pub value: f32,
    pub low: Option<f32>,
}

/// Rounded, without a minus before a nought
pub fn whole(v: f32) -> f32 {
    let r = v.round();
    if r == 0.0 { 0.0 } else { r }
}

pub fn temperature(celsius: f32, region: &Region) -> f32 {
    if region.celsius { celsius } else { celsius * 1.8 + 32.0 }
}

pub fn degrees(celsius: f32, region: &Region) -> String {
    format!("{:.0}°", whole(temperature(celsius, region)))
}

/// A speed given in km/h, in the region's unit
pub fn speed(kmh: f32, region: &Region) -> f32 {
    if region.units == Units::Metric { kmh } else { kmh / 1.609_344 }
}

impl Measure {
    pub fn name(self, thai: bool) -> &'static str {
        let s = |en: &'static str, th: &'static str| symkit::i18n::say(thai, en, th);
        match self {
            Measure::Temperature => s("Temperature", "อุณหภูมิ"),
            Measure::Wind => s("Wind", "ลม"),
            Measure::Rain => s("Chance of rain", "โอกาสฝนตก"),
            Measure::Humidity => s("Humidity", "ความชื้น"),
            Measure::Uv => s("UV index", "ดัชนียูวี"),
            Measure::Pressure => s("Pressure", "ความกดอากาศ"),
        }
    }

    /// Its unit as written after a number
    pub fn unit(self, region: &Region, thai: bool) -> &'static str {
        match self {
            Measure::Temperature => "°",
            Measure::Wind if region.units == Units::Metric => say(thai, "km/h", "กม./ชม."),
            Measure::Wind => say(thai, "mph", "ไมล์/ชม."),
            Measure::Rain | Measure::Humidity => "%",
            Measure::Uv => "",
            Measure::Pressure => "hPa",
        }
    }

    /// A value of it, already in the region's units, with the unit's name
    pub fn text(self, v: f32, region: &Region, thai: bool) -> String {
        let unit = self.unit(region, thai);
        let gap = if matches!(self, Measure::Wind | Measure::Pressure) { " " } else { "" };
        format!("{:.0}{gap}{unit}", whole(v))
    }

    pub fn has_days(self) -> bool {
        !matches!(self, Measure::Humidity | Measure::Pressure)
    }

    /// Its marks over the next day or the next ten, in the region's units
    pub fn marks(self, report: &Report, span: Span, now: i64, region: &Region) -> Vec<Mark> {
        let temp = |c: f32| temperature(c, region);
        let wind = |w: f32| speed(w, region);
        match span {
            Span::Hours => {
                let hours = report.next(now).iter().filter_map(|h| {
                    let value = match self {
                        Measure::Temperature => Some(temp(h.temp)),
                        Measure::Wind => h.wind.map(wind),
                        Measure::Rain => Some(h.chance),
                        Measure::Humidity => h.humidity,
                        Measure::Uv => h.uv.map(|uv| if h.night { 0.0 } else { uv }),
                        Measure::Pressure => h.pressure,
                    };
                    Some(Mark { at: h.at, value: value?, low: None })
                });
                hours.take(24).collect()
            }
            Span::Days => {
                let days = report.coming(now).iter().filter_map(|d| {
                    let (value, low) = match self {
                        Measure::Temperature => (Some(temp(d.high)), Some(temp(d.low))),
                        Measure::Wind => (d.wind.map(wind), None),
                        Measure::Rain => (d.chance, None),
                        Measure::Uv => (d.uv, None),
                        Measure::Humidity | Measure::Pressure => (None, None),
                    };
                    Some(Mark { at: d.day * DAY - report.offset, value: value?, low })
                });
                days.collect()
            }
        }
    }

    /// The chart's scale for these marks: its foot, its top and the step between lines
    pub fn scale(self, marks: &[Mark]) -> (f32, f32, f32) {
        if matches!(self, Measure::Rain | Measure::Humidity) {
            return (0.0, 100.0, 25.0);
        }
        let low = marks.iter().map(|m| m.low.unwrap_or(m.value)).fold(f32::INFINITY, f32::min);
        let high = marks.iter().map(|m| m.value).fold(f32::NEG_INFINITY, f32::max);
        if !low.is_finite() || !high.is_finite() {
            return (0.0, 1.0, 1.0);
        }
        let from_nought = matches!(self, Measure::Wind | Measure::Uv);
        let low = if from_nought { 0.0 } else { low };
        // Never so near that a degree or two looks like a mountain
        let least = match self {
            Measure::Temperature => 9.0,
            Measure::Wind => 12.0,
            Measure::Uv => 8.0,
            _ => 8.0,
        };
        let room = (high - low).max(least);
        let step = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0].into_iter().find(|s| room / s <= 4.0).unwrap_or(100.0);
        let foot = (low / step).floor() * step;
        let top = (high.max(low + least * 0.8) / step).ceil() * step;
        (foot, top, step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_reads_its_own_units() {
        let (th, us) = (Region::of("TH"), Region::of("US"));
        assert_eq!((degrees(-0.4, &th).as_str(), degrees(-0.4, &us).as_str(), degrees(30.0, &us).as_str()), ("0°", "31°", "86°"));
        assert_eq!(Measure::Wind.text(speed(16.0934, &us), &us, false), "10 mph");
        assert_eq!(Measure::Rain.text(40.2, &th, false), "40%");
    }

    #[test]
    fn a_scale_holds_every_mark_on_round_lines() {
        let marks = |v: &[f32]| v.iter().map(|v| Mark { at: 0, value: *v, low: None }).collect::<Vec<_>>();
        for values in [vec![22.6, 30.9], vec![-12.0, 3.0], vec![25.0, 25.2], vec![70.0, 104.0], vec![0.0]] {
            for measure in [Measure::Temperature, Measure::Wind, Measure::Uv, Measure::Pressure] {
                let (foot, top, step) = measure.scale(&marks(&values));
                let least = if matches!(measure, Measure::Wind | Measure::Uv) { 0.0 } else { values.iter().copied().fold(f32::MAX, f32::min) };
                assert!(foot <= least && values.iter().all(|v| *v <= top), "{measure:?} {values:?}: {foot} {top}");
                assert!((1.0..=6.0).contains(&((top - foot) / step)), "{measure:?} {values:?}: {foot} {top} {step}");
            }
        }
        assert_eq!(Measure::Temperature.scale(&[]), (0.0, 1.0, 1.0));
    }
}
