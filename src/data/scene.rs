//! The shown place's weather at this moment, as the window needs it.

use std::rc::Rc;

use symkit::prefs::Region;

use crate::{
    measure::degrees,
    report::{Day, Hour, Now, Report, DAY, HOUR},
    words::{clock_text, hour_text},
};

pub struct Scene {
    pub now: i64,
    pub report: Option<Rc<Report>>,
    pub current: Option<Now>,
    pub region: Region,
    pub thai: bool,
    /// The place lies south of the equator, where the moon is lit from the other side
    pub south: bool,
}

impl Scene {
    pub fn days(&self) -> &[Day] {
        self.report.as_ref().map_or(&[], |r| r.coming(self.now))
    }

    pub fn today(&self) -> Option<&Day> {
        self.days().first()
    }

    pub fn hours(&self) -> &[Hour] {
        self.report.as_ref().map_or(&[], |r| r.next(self.now))
    }

    pub fn offset(&self) -> i64 {
        self.report.as_ref().map_or(0, |r| r.offset)
    }

    /// Between dusk and midnight at the place
    pub fn evening(&self) -> bool {
        let clock = (self.now + self.offset()).rem_euclid(DAY);
        clock >= 17 * HOUR && self.current.as_ref().is_some_and(|c| c.night)
    }

    pub fn degrees(&self, celsius: f32) -> String {
        degrees(celsius, &self.region)
    }

    pub fn time(&self, at: i64) -> String {
        clock_text(at, self.offset(), &self.region, self.thai)
    }

    pub fn hour(&self, at: i64) -> String {
        hour_text(at, self.offset(), &self.region, self.thai)
    }
}
