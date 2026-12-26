//! Parts the window is made of.

pub mod card;
pub mod chart;
pub mod day_card;
pub mod dials;
pub mod ground;

use symkit::{
    paint::{hex, Rgba},
    prelude::*,
};

use crate::sky::Sky;

pub const WHITE: Rgba = hex(0xFFFFFF);

/// A sky's picture
pub fn sky_image(sky: Sky, night: bool) -> Node {
    image(Svg(sky.picture(night, theme().dark)))
}

/// A name on a pill, one of a few of which one is shown
pub fn tab(name: &str, shown: bool) -> Node {
    let t = theme();
    let tab = text(name).caption().medium().max_lines(1).padding_horizontal(14).padding_vertical(7).corner_radius(16);
    match shown {
        true => tab.semibold().background(if t.dark { t.raised } else { t.card }),
        false => tab.background(t.card.alpha(0.6)).border(1, t.strong).color(t.sub).hoverable(),
    }
}

/// A word on what it means: good (1), so-so (2) or bad (3)
pub fn news(words: &str, how: u8) -> Node {
    let t = theme();
    let color = [t.good, t.warn, t.err][how.clamp(1, 3) as usize - 1];
    text(words).footnote().semibold().fit().padding_horizontal(7).padding_vertical(2).corner_radius(10).color(color).background(color.alpha(0.12))
}
