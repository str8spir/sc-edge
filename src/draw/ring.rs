//! The ring HUD: two dials, the D-pad on the left and the face buttons on the right. Each has four
//! segments that fill when what they switch is on and turn white while pressed; ticks outside a segment
//! say it has a hold, and light up once it is held long enough. L2 and R2 have a gauge each that follows
//! the dials' edge, with the mode between them. The other buttons go in a thin bar above, so that the
//! dials never move.

use super::compact::{fit, hold_arrow};
use super::*;
use crate::hud::Mark;
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, PI};

/// A dial: its hub, its segments, and the ticks outside them.
const HUB: f32 = 35.0;
const RIM: f32 = 61.5;
const TICKS: (f32, f32) = (63.5, 67.0);
const OUT: f32 = 68.0;
/// Where the labels start, as seen from a dial, and those of the triggers, outside their gauge.
const CLEAR: f32 = 71.0;
const GAUGE: (f32, f32) = (72.5, 78.5);
const PAST: f32 = 82.0;
/// How far above and below the dial's middle its up and down labels stand.
const ROW: f32 = 51.0;
const TAG: f32 = 26.0;
/// The bar of the other buttons: its height, and with the gap to the next one.
const BAR: f32 = 25.0;
/// Under the dials: their gauges reach a little lower.
const FOOT: f32 = 8.0;
const LINE: f32 = BAR + 3.0;
/// The other buttons are drawn a little smaller than on the strip.
const SMALL: f32 = 0.9;
/// How far to either side a dial with its labels comes, once it is a picture of its own.
const REACH: f32 = 292.0;
/// With the buttons themselves on it, the dial's hub is only this large; round keys stand on a way of their own.
const CORE: f32 = 19.0;
const WAY: f32 = 46.0;
const ART_SIZE: f32 = 21.5;
/// The room for a picture before a label.
const ART: f32 = 21.0;
/// How dark the ground of the dials and labels is: they are read against a bright sky too.
const GROUND: u8 = 200;
const GREEN: [u8; 3] = [70, 230, 130];
const DPAD: [&str; 4] = ["up", "left", "right", "down"];
const FACE: [&str; 4] = ["triangle", "square", "circle", "cross"];
const WAYS: [(f32, f32); 4] = [(0.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (0.0, 1.0)];

/// Pictures only this design has, for what a segment says; the word found first wins.
const ICONS: &[(&str, &str)] = &[
    ("medgun", "med"), ("unlock target", "unlock"), ("target", "lock"), ("flashlight", "torch"), ("laser / light", "laser"), ("lights", "lamp"), ("lamp", "lamp"), ("landing", "gear"), ("gear", "gear"),
    ("wing", "wing"), ("decouple", "apart"), ("master mode", "swap"), ("mode: ", "swap"), ("submode", "swap"), ("vtol", "vtol"), ("engines", "engine"), ("shields", "shield"),
    ("gimbal", "gimbal"), ("guns", "guns"), ("ready", "check"), ("power", "power"), ("quantum", "quantum"), ("decoy", "flare"), ("noise", "chaff"), ("door", "door"), ("hangar", "door"),
    ("brake", "brake"), ("boost", "boost"), ("ping", "ping"), ("scan", "ping"), ("star map", "star"), ("set route", "star"), ("contacts", "person"), ("yourself", "med"), ("someone", "med"),
    ("horn", "voice"), ("esc menu", "menu"), ("gun", "guns"), ("click", "cursor"), ("interact", "hand"), ("attack", "fire"), ("throw", "grenade"), ("customize", "sliders"), ("keyboard", "keys"), ("reset", "reload"),
    ("increase", "more"), ("decrease", "less"), ("max", "top"), ("scroll up", "up"), ("scroll down", "down"), ("forward", "up"), ("camera back", "down"), ("move back", "down"),
    ("raise", "up"), ("lower", "down"),
];

fn more(name: &str) -> &'static [Draw] {
    use Draw::{D, L, O};
    match name {
        "lock" => &[L(&[(4.0, 10.0), (4.0, 4.0), (10.0, 4.0)]), L(&[(18.0, 4.0), (24.0, 4.0), (24.0, 10.0)]), L(&[(24.0, 18.0), (24.0, 24.0), (18.0, 24.0)]), L(&[(10.0, 24.0), (4.0, 24.0), (4.0, 18.0)]), D(14.0, 14.0, 3.6)],
        "unlock" => &[L(&[(4.0, 10.0), (4.0, 4.0), (10.0, 4.0)]), L(&[(18.0, 4.0), (24.0, 4.0), (24.0, 10.0)]), L(&[(24.0, 18.0), (24.0, 24.0), (18.0, 24.0)]), L(&[(10.0, 24.0), (4.0, 24.0), (4.0, 18.0)]), L(&[(11.0, 11.0), (17.0, 17.0)]), L(&[(17.0, 11.0), (11.0, 17.0)])],
        "lamp" => &[L(&[(14.0, 5.0), (19.0, 6.0), (23.0, 9.5), (24.5, 14.0), (23.0, 18.5), (19.0, 22.0), (14.0, 23.0), (14.0, 5.0)]), L(&[(10.0, 8.0), (3.0, 6.0)]), L(&[(10.0, 14.0), (3.0, 14.0)]), L(&[(10.0, 20.0), (3.0, 22.0)])],
        "torch" => &[L(&[(2.0, 11.0), (12.0, 11.0), (16.0, 7.0), (19.0, 7.0), (19.0, 21.0), (16.0, 21.0), (12.0, 17.0), (2.0, 17.0), (2.0, 11.0)]), L(&[(22.5, 14.0), (27.0, 14.0)]), L(&[(22.5, 8.0), (26.0, 5.5)]), L(&[(22.5, 20.0), (26.0, 22.5)])],
        "gear" => &[L(&[(4.0, 4.0), (24.0, 4.0)]), L(&[(14.0, 4.0), (14.0, 16.0)]), L(&[(14.0, 11.0), (21.0, 4.0)]), O(14.0, 20.5, 5.0)],
        "wing" => &[L(&[(14.0, 3.0), (17.0, 11.0), (26.0, 19.0), (26.0, 22.0), (17.0, 19.0), (16.0, 25.0), (12.0, 25.0), (11.0, 19.0), (2.0, 22.0), (2.0, 19.0), (11.0, 11.0), (14.0, 3.0)])],
        "apart" => &[L(&[(10.0, 8.0), (6.0, 8.0), (3.0, 11.0), (3.0, 17.0), (6.0, 20.0), (10.0, 20.0)]), L(&[(18.0, 8.0), (22.0, 8.0), (25.0, 11.0), (25.0, 17.0), (22.0, 20.0), (18.0, 20.0)]), L(&[(12.0, 24.0), (16.0, 4.0)])],
        "swap" => &[L(&[(4.0, 10.5), (24.0, 10.5), (17.0, 4.0)]), L(&[(24.0, 17.5), (4.0, 17.5), (11.0, 24.0)])],
        "vtol" => &[L(&[(14.0, 20.0), (14.0, 4.0)]), L(&[(7.0, 11.0), (14.0, 4.0), (21.0, 11.0)]), L(&[(4.0, 25.0), (24.0, 25.0)])],
        "engine" => &[L(&[(9.0, 3.0), (19.0, 3.0), (22.0, 13.0), (6.0, 13.0), (9.0, 3.0)]), L(&[(9.0, 17.0), (14.0, 26.0), (19.0, 17.0)])],
        "shield" => &[L(&[(14.0, 3.0), (24.0, 7.0), (23.0, 16.0), (19.0, 21.0), (14.0, 25.0), (9.0, 21.0), (5.0, 16.0), (4.0, 7.0), (14.0, 3.0)])],
        "guns" => &[L(&[(8.0, 25.0), (8.0, 9.0)]), L(&[(20.0, 25.0), (20.0, 9.0)]), L(&[(4.0, 19.0), (24.0, 19.0)]), D(8.0, 4.0, 1.8), D(20.0, 4.0, 1.8)],
        "gimbal" => &[O(14.0, 14.0, 4.0), L(&[(10.0, 6.5), (14.0, 2.5), (18.0, 6.5)]), L(&[(10.0, 21.5), (14.0, 25.5), (18.0, 21.5)]), L(&[(6.5, 10.0), (2.5, 14.0), (6.5, 18.0)]), L(&[(21.5, 10.0), (25.5, 14.0), (21.5, 18.0)])],
        "power" => &[L(&[(9.0, 6.5), (5.0, 11.0), (4.5, 16.0), (8.0, 22.0), (14.0, 24.5), (20.0, 22.0), (23.5, 16.0), (23.0, 11.0), (19.0, 6.5)]), L(&[(14.0, 3.0), (14.0, 13.0)])],
        "quantum" => &[L(&[(3.0, 6.0), (11.0, 14.0), (3.0, 22.0)]), L(&[(10.0, 6.0), (18.0, 14.0), (10.0, 22.0)]), L(&[(17.0, 6.0), (25.0, 14.0), (17.0, 22.0)])],
        "flare" => &[D(14.0, 22.0, 3.4), L(&[(14.0, 14.0), (14.0, 3.0)]), L(&[(8.5, 16.0), (4.0, 6.0)]), L(&[(19.5, 16.0), (24.0, 6.0)])],
        "chaff" => &[D(14.0, 14.0, 2.6), D(6.0, 8.0, 2.0), D(22.0, 7.0, 2.0), D(7.0, 21.0, 2.0), D(21.0, 21.0, 2.0), D(14.0, 4.0, 1.5), D(14.0, 24.5, 1.5)],
        "door" => &[L(&[(4.0, 4.0), (24.0, 4.0), (24.0, 24.0), (4.0, 24.0), (4.0, 4.0)]), L(&[(14.0, 4.0), (14.0, 24.0)]), L(&[(10.0, 12.0), (10.0, 16.0)]), L(&[(18.0, 12.0), (18.0, 16.0)])],
        "brake" => &[O(14.0, 14.0, 11.0), L(&[(14.0, 7.5), (14.0, 15.5)]), D(14.0, 20.0, 1.8)],
        "boost" => &[L(&[(5.0, 14.0), (14.0, 5.0), (23.0, 14.0)]), L(&[(5.0, 23.0), (14.0, 14.0), (23.0, 23.0)])],
        "ping" => &[D(6.0, 22.0, 3.0), L(&[(6.0, 13.0), (9.4, 13.7), (12.4, 15.6), (14.3, 18.6), (15.0, 22.0)]), L(&[(6.0, 5.0), (12.5, 6.3), (18.0, 10.0), (21.7, 15.5), (23.0, 22.0)])],
        "star" => &[L(&[(14.0, 2.0), (16.8, 11.2), (26.0, 14.0), (16.8, 16.8), (14.0, 26.0), (11.2, 16.8), (2.0, 14.0), (11.2, 11.2), (14.0, 2.0)])],
        "person" => &[O(14.0, 9.0, 5.5), L(&[(4.0, 25.0), (6.0, 20.0), (10.0, 18.0), (18.0, 18.0), (22.0, 20.0), (24.0, 25.0)])],
        "cursor" => &[L(&[(8.0, 3.0), (8.0, 21.0), (12.5, 17.0), (16.0, 25.0), (19.5, 23.5), (16.0, 16.0), (22.0, 15.5), (8.0, 3.0)])],
        "sliders" => &[L(&[(3.0, 8.0), (25.0, 8.0)]), D(18.0, 8.0, 3.6), L(&[(3.0, 20.0), (25.0, 20.0)]), D(9.0, 20.0, 3.6)],
        "keys" => &[L(&[(2.0, 7.0), (26.0, 7.0), (26.0, 21.0), (2.0, 21.0), (2.0, 7.0)]), D(8.0, 12.0, 1.4), D(14.0, 12.0, 1.4), D(20.0, 12.0, 1.4), L(&[(9.0, 17.0), (19.0, 17.0)])],
        "more" => &[O(14.0, 14.0, 11.0), L(&[(9.0, 14.0), (19.0, 14.0)]), L(&[(14.0, 9.0), (14.0, 19.0)])],
        "less" => &[O(14.0, 14.0, 11.0), L(&[(9.0, 14.0), (19.0, 14.0)])],
        "top" => &[L(&[(5.0, 4.0), (23.0, 4.0)]), L(&[(14.0, 25.0), (14.0, 9.0)]), L(&[(7.0, 16.0), (14.0, 9.0), (21.0, 16.0)])],
        "drop" => &[L(&[(14.0, 3.0), (21.0, 13.0), (22.0, 18.0), (19.0, 23.5), (14.0, 25.0), (9.0, 23.5), (6.0, 18.0), (7.0, 13.0), (14.0, 3.0)])],
        "food" => &[L(&[(8.0, 3.0), (8.0, 25.0)]), L(&[(4.0, 3.0), (4.0, 10.0), (12.0, 10.0), (12.0, 3.0)]), L(&[(20.0, 25.0), (20.0, 3.0), (24.0, 8.0), (24.0, 15.0), (20.0, 15.0)])],
        "air" => &[O(9.0, 14.0, 6.0), O(20.5, 14.0, 5.0)],
        "hull" => &[L(&[(14.0, 3.0), (20.0, 12.0), (24.0, 24.0), (14.0, 20.0), (4.0, 24.0), (8.0, 12.0), (14.0, 3.0)])],
        "fuel" => &[L(&[(5.0, 25.0), (5.0, 4.0), (16.0, 4.0), (16.0, 25.0), (5.0, 25.0)]), L(&[(5.0, 11.0), (16.0, 11.0)]), L(&[(16.0, 14.0), (22.0, 14.0), (22.0, 22.0), (25.0, 22.0), (25.0, 9.0), (21.0, 5.0)])],
        "up" => &[L(&[(14.0, 25.0), (14.0, 4.0)]), L(&[(6.0, 12.0), (14.0, 4.0), (22.0, 12.0)])],
        "down" => &[L(&[(14.0, 3.0), (14.0, 24.0)]), L(&[(6.0, 16.0), (14.0, 24.0), (22.0, 16.0)])],
        _ => &[],
    }
}

/// The picture for a label: your own word first, then this design's, then the strip's.
fn picture<'a>(fonts: &'a Fonts, low: &str) -> &'a str {
    if fonts.look.icons.keys().any(|w| low.contains(w.as_str())) {
        return icon_name(fonts, low);
    }
    match low {
        l if l.ends_with(" +") => "more",
        l if l.ends_with(" -") => "less",
        l => ICONS.iter().find(|w| l.contains(w.0)).map_or_else(|| icon_name(fonts, l), |w| w.1),
    }
}

/// What a segment shows: a count or a number if the label ends in one, or else its picture.
fn figure<'a>(fonts: &Fonts, cv: &mut Canvas, label: &'a str, at: (f32, f32), c: [u8; 3]) -> &'a str {
    let (words, last) = label.rsplit_once([' ']).unwrap_or((label, ""));
    if !last.is_empty() && last.len() < 4 && last.bytes().all(|b| b.is_ascii_digit()) {
        let size = if last.len() > 2 { 15.0 } else { 19.0 };
        // A count leaves the label, and none left is red; "View 2" keeps its number.
        let count = words.strip_suffix(':');
        let c = if count.is_some() && last == "0" && c != INK { RED } else { c };
        cv.text(&fonts.bold, at.0 - width(&fonts.bold, last, size) / 2.0, at.1 + size * 0.365, last, size, c);
        return count.unwrap_or(label);
    }
    picture_at(fonts, cv, &label.to_lowercase(), at, ART_SIZE, c);
    label
}

/// The picture for a label, or a dot if there is none.
pub(super) fn picture_at(fonts: &Fonts, cv: &mut Canvas, low: &str, at: (f32, f32), size: f32, c: [u8; 3]) {
    let name = if more(low).is_empty() && !has_art(fonts, low) { picture(fonts, low) } else { low };
    let own = more(name);
    if own.is_empty() || fonts.look.pictures.contains_key(name) {
        if has_art(fonts, name) {
            icon(cv, Some(fonts), name, at.0, at.1, size, c);
        } else {
            cv.round([at.0 - 3.0, at.1 - 3.0, 6.0, 6.0], 3.0, 3.0, c, 255, None);
        }
        return;
    }
    let k = size / 28.0;
    let thick = (2.0 * size / ART_SIZE).max(1.3);
    let p = |x: f32, y: f32| (at.0 + (x - 14.0) * k, at.1 + (y - 14.0) * k);
    for d in own {
        match d {
            Draw::L(points) => points.windows(2).for_each(|w| cv.line(p(w[0].0, w[0].1), p(w[1].0, w[1].1), thick, c)),
            Draw::O(x, y, r) | Draw::D(x, y, r) => {
                let ((x, y), r) = (p(*x, *y), r * k);
                cv.round([x - r, y - r, r * 2.0, r * 2.0], r, r, c, 255, matches!(d, Draw::O(..)).then_some(thick));
            }
        }
    }
}

/// Part of a ring: from the middle at `at`, towards `to`, `half` an angle to each side.
#[derive(Clone, Copy)]
pub(super) struct Arc {
    pub(super) at: (f32, f32),
    pub(super) to: f32,
    pub(super) half: f32,
    pub(super) r: (f32, f32),
}

impl Arc {
    /// The box around it, in units.
    fn around(&self) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for n in 0..=8 {
            let (sin, cos) = (self.to + self.half * (n as f32 / 4.0 - 1.0)).sin_cos();
            for r in [self.r.0, self.r.1 * 1.01] {
                let (x, y) = (self.at.0 + cos * r, self.at.1 + sin * r);
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
        }
        b
    }
}

impl Canvas {
    /// A segment with straight, parallel gaps to its neighbours and the maker's corners.
    fn segment(&mut self, a: Arc, gap: f32, m: Maker, c: [u8; 3], alpha: u8, outline: Option<f32>) {
        let s = self.s;
        let b = a.around().map(|v| v * s);
        let (cx, cy, r0, r1, gap) = (a.at.0 * s, a.at.1 * s, a.r.0 * s, a.r.1 * s, gap * s / 2.0);
        let ((sin, cos), (hs, hc)) = (a.to.sin_cos(), a.half.sin_cos());
        let line = outline.map(|o| (o * s).max(1.0));
        let cut = [m.cut.0.min(9.0) * s, m.cut.1.min(9.0) * s];
        let round = m.round.min(8.0) * s;
        self.shape(b[0], b[1], b[2], b[3], c, alpha, move |px, py| {
            let (x, y) = (px - cx, py - cy);
            let (along, over) = (x * cos + y * sin, y * cos - x * sin);
            let r = x.hypot(y);
            let (edge, ring) = (over.abs() * hc - along * hs + gap, (r - r1).max(r0 - r));
            let d = if round > 0.0 {
                let (qx, qy) = (edge + round, ring + round);
                qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - round
            } else {
                // Only the outer corners are cut.
                edge.max(ring).max((edge + r - r1 + cut[usize::from(over > 0.0)]) * FRAC_1_SQRT_2)
            };
            line.map_or(d, |t| d.max(-d - t))
        });
    }

    /// A thin arc of one colour.
    pub(super) fn arc(&mut self, a: Arc, c: [u8; 3], alpha: u8) {
        self.segment(a, 0.0, Maker { colour: c, cut: (0.0, 0.0), round: 0.0, code: "" }, c, alpha, None);
    }

    /// An arc made of ticks; the first `lit` of its length in one colour, the rest in another.
    pub(super) fn ticks(&mut self, a: Arc, step: f32, lit: f32, on: ([u8; 3], u8), off: ([u8; 3], u8)) {
        let s = self.s;
        let b = a.around().map(|v| v * s);
        let (cx, cy, r0, r1) = (a.at.0 * s, a.at.1 * s, a.r.0 * s, a.r.1 * s);
        let step = 2.0 * a.half / (2.0 * a.half * a.r.1 / step).round().max(1.0);
        for y in (b[1] as i32 - 1)..=(b[3] as i32 + 1) {
            for x in (b[0] as i32 - 1)..=(b[2] as i32 + 1) {
                let (px, py) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let r = px.hypot(py);
                let ring = (r - r1).max(r0 - r);
                if ring > 0.5 {
                    continue;
                }
                let turn = (py.atan2(px) - a.to + 3.0 * PI).rem_euclid(2.0 * PI) - PI + a.half;
                if !(0.0..2.0 * a.half).contains(&turn) {
                    continue;
                }
                let n = (turn / step).floor();
                let d = ring.max(((turn - (n + 0.5) * step).abs() - step * 0.32) * r);
                let (c, alpha) = if (n + 0.5) * step <= lit * 2.0 * a.half { on } else { off };
                self.blend(x, y, c, ((0.5 - d).clamp(0.0, 1.0) * f32::from(alpha)) as u8);
            }
        }
    }

    /// A box with the maker's corners, with circles bitten out of it: middle and radius.
    pub(super) fn bitten(&mut self, r: [f32; 4], m: Maker, c: [u8; 3], a: u8, outline: Option<f32>, bites: &[(f32, f32, f32)]) {
        let s = self.s;
        let [x, y, w, h] = r.map(|v| v * s);
        let most = w.min(h) / 2.0;
        let (main, other, round) = ((m.cut.0 * s).min(most * 0.6), (m.cut.1 * s).min(most * 0.6), (m.round * s).min(most));
        let line = outline.map(|o| (o * s).max(1.0));
        self.shape(x, y, x + w, y + h, c, a, move |px, py| {
            let (l, t, rr, b) = (px - x, py - y, x + w - px, y + h - py);
            let mut d = if round > 0.0 {
                let (qx, qy) = (round - l.min(rr), round - t.min(b));
                qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - round
            } else {
                let d = (-l).max(-t).max(-rr).max(-b);
                d.max((main - l - t) * FRAC_1_SQRT_2).max((main - rr - b) * FRAC_1_SQRT_2).max((other - rr - t) * FRAC_1_SQRT_2).max((other - l - b) * FRAC_1_SQRT_2)
            };
            for (cx, cy, r) in bites {
                d = d.max(r * s - (px - cx * s).hypot(py - cy * s));
            }
            line.map_or(d, |thick| d.max(-d - thick))
        });
    }

    /// Draws with everything `k` times as large. `f` gets the factor from these units to its own.
    fn sized<T>(&mut self, k: f32, f: impl FnOnce(&mut Self, f32) -> T) -> T {
        let was = self.s;
        self.s = was * k;
        let out = f(self, 1.0 / k);
        self.s = was;
        out
    }
}

/// How one button stands now.
struct Now {
    pressed: bool,
    long: bool,
    mark: Option<Mark>,
    calling: Option<[u8; 3]>,
    /// The part of it to name.
    at: usize,
    known: bool,
}

fn now(p: &Panel, one: &Pill) -> Now {
    let within = |set: u32| one.buttons != 0 && set & one.buttons == one.buttons;
    let (pressed, long) = (within(p.down), within(p.long));
    Now { pressed, long, mark: one.parts[0].mark, calling: p.glow.filter(|g| within(g.0)).map(|g| g.1), at: if pressed { pressed_part(one, long) } else { 0 }, known: one.known }
}

/// The colour the grenade and med wheels have of their own.
fn wheel(fonts: &Fonts, low: &str) -> Option<[u8; 3]> {
    if low.contains("grenade wheel") {
        Some(fonts.look.colour("grenade", [255, 128, 40]))
    } else {
        low.contains("med wheel").then(|| fonts.look.colour("med", GREEN))
    }
}

/// A label made to fit: what stands in brackets goes first, then the lesser half, before anything is cut short.
pub(super) fn say(f: &Font, text: &str, size: f32, least: f32, room: f32) -> (String, f32) {
    let bare = text.split(" (").next().unwrap_or(text);
    let bare = [" on / off", " open / shut"].iter().find_map(|end| bare.strip_suffix(end)).unwrap_or(bare);
    let first = bare.split(" / ").next().unwrap_or(bare);
    let fits = [(text, size - 1.0), (bare, least), (first, least)].into_iter().find(|t| width(f, t.0, t.1.max(least)) <= room);
    fit(f, fits.map_or(bare, |t| t.0), size, least, room)
}

/// How the named part itself is pressed, before its label: how wide, and drawn if a canvas is given.
fn lead(fonts: &Fonts, how: &str, draw: Option<(&mut Canvas, f32, f32, [u8; 3])>) -> f32 {
    match (how, draw) {
        ("hold", Some((cv, x, mid, c))) => hold_arrow(cv, x + 5.5, mid, c),
        ("2x", Some((cv, x, mid, c))) => drop(cv.text(&fonts.bold, x, mid + 4.4, "2\u{d7}", 12.0, c)),
        _ => {}
    }
    match how {
        "hold" => 15.0,
        "2x" => width(&fonts.bold, "2\u{d7}", 12.0) + 4.0,
        _ => 0.0,
    }
}

/// The other ways of pressing a button, as signs after its label: how wide, and drawn at `at`.
fn ways(fonts: &Fonts, parts: &[Part], draw: Option<(&mut Canvas, f32, f32)>) -> f32 {
    let has = |how: &str| parts.iter().skip(1).any(|q| q.how == how);
    let (hold, double) = (has("hold"), has("2x"));
    if let Some((cv, mut x, mid)) = draw {
        if hold {
            hold_arrow(cv, x + 11.0, mid, SOFT);
            x += 17.0;
        }
        if double {
            cv.text(&fonts.bold, x + 5.0, mid + 4.2, "2\u{d7}", 11.5, SOFT);
        }
    }
    f32::from(u8::from(hold)) * 17.0 + if double { 5.0 + width(&fonts.bold, "2\u{d7}", 11.5) } else { 0.0 }
}

/// Where a dial's labels go: the up, down and outer ones outside, the inner one in the middle.
struct Side {
    c: (f32, f32),
    /// -1 for the left dial, 1 for the right one.
    out: f32,
    /// Round keys on a way of their own instead of segments: the labels stand right beside them.
    keys: bool,
}

impl Side {
    fn inner(&self, i: usize) -> bool {
        i == if self.out < 0.0 { 2 } else { 1 }
    }

    /// How far below the dial's middle a label stands; with two lines a little nearer.
    fn row(&self, i: usize, two: bool) -> f32 {
        if self.keys {
            return WAYS[i].1 * WAY;
        }
        WAYS[i].1 * (ROW - if two { 3.0 } else { 0.0 }) + if two && WAYS[i].1 == 0.0 { 1.5 } else { 0.0 }
    }

    /// How far from the dial's middle a label starts: clear of the edge, also on the line nearest the middle.
    fn start(&self, i: usize, two: bool) -> f32 {
        if self.keys {
            return WAYS[i].0.abs() * WAY + 34.0;
        }
        let y = self.row(i, two).abs() - if WAYS[i].1 == 0.0 { 1.5 } else if two { 11.0 } else { 3.0 };
        (CLEAR * CLEAR - y * y).max(0.0).sqrt() + 6.0
    }
}

struct Look {
    maker: Maker,
    accent: [u8; 3],
    /// What is on. The same as the accent, but not red in an alarm: only what the alarm is about is.
    on: [u8; 3],
    ground: [u8; 3],
}

/// How wide a button's label is if it need not be shortened.
fn wanted(fonts: &Fonts, one: &Pill, n: &Now) -> f32 {
    let part = &one.parts[n.at];
    let lamp = n.mark.filter(|_| n.at == 0).map_or(0.0, |m| if m.assumed { 23.0 } else { 14.0 });
    let first = if fonts.design == Design::Ring { 0.0 } else { ART } + lead(fonts, part.how, None) + width(&fonts.bold, &part.label, 14.5) + lamp;
    if fonts.detail == Detail::Full && one.parts.len() > 1 {
        first.max(second(fonts, &others(one, n), 1000.0, None))
    } else {
        first + if n.pressed { 0.0 } else { ways(fonts, &one.parts, None) }
    }
}

/// What a button does besides the part that is named.
fn others<'a>(one: &'a Pill, n: &Now) -> Vec<(&'static str, &'a str)> {
    one.parts.iter().enumerate().filter(|(k, _)| *k != n.at).map(|(_, q)| (q.how, q.label.as_str())).collect()
}

/// Two that share a room: each gets half, or what the other leaves.
fn share(wants: [f32; 2], room: f32) -> [f32; 2] {
    [1, 0].map(|other: usize| (room - wants[other]).max(room / 2.0))
}

#[allow(clippy::too_many_arguments)]
fn button(cv: &mut Canvas, fonts: &Fonts, p: &Panel, look: &Look, side: &Side, i: usize, one: &Pill, room: f32) {
    let n = now(p, one);
    let part = &one.parts[n.at];
    let on = n.mark.is_some_and(|m| m.on);
    let (cx, cy) = side.c;
    let way = WAYS[i];
    // A pressed one stands out a little.
    let arc = Arc { at: side.c, to: way.1.atan2(way.0), half: FRAC_PI_4, r: if n.pressed { (HUB - 1.0, RIM + 1.2) } else { (HUB, RIM) } };
    let low = part.label.to_lowercase();
    let own = wheel(fonts, &low);

    // Dark, filled when on, white while pressed.
    let (fill, alpha) = if n.pressed { (WHITE, 255) } else if on { (look.on, if n.mark.is_some_and(|m| m.assumed) { 185 } else { 255 }) } else { (CAP, 215) };
    let edge = n.calling.unwrap_or(if on { look.on } else { look.accent });
    let ink = if n.pressed || on || n.calling.is_some() && p.beat { Some(INK) } else { None };
    let holds = one.parts.iter().any(|q| q.how == "hold");
    let dim = if n.pressed { (WHITE, 120) } else { (look.accent, 110) };
    // How far a hold is, while it is being held.
    let far = if n.long { 1.0 } else if n.pressed { f32::from(p.wait) / 8.0 } else { 0.0 };
    let label = match fonts.design {
        Design::Orbit => {
            let r = if n.pressed { 20.5 } else { 18.0 };
            let c = (cx + way.0 * WAY, cy + way.1 * WAY);
            if holds {
                cv.ticks(Arc { at: c, to: FRAC_PI_2, half: PI - 0.001, r: (r + 2.0, r + 5.0) }, 4.6, far, (WHITE, 255), dim);
            }
            let (fill, alpha) = n.calling.filter(|_| !n.pressed && p.beat).map_or((fill, 255), |c| (c, 255));
            key(cv, side, i, r, (fill, alpha), Some((edge, ink)));
            part.label.as_str()
        }
        _ => {
            let arc = if fonts.design == Design::Keys { Arc { r: (CORE, arc.r.1), ..arc } } else { arc };
            cv.segment(arc, 3.0, look.maker, fill, alpha, None);
            if let Some(c) = n.calling.filter(|_| !n.pressed) {
                cv.segment(arc, 3.0, look.maker, c, if p.beat { 235 } else { 70 }, None);
            }
            cv.segment(arc, 3.0, look.maker, edge, if n.pressed || on || n.calling.is_some() { 255 } else { 120 }, Some(if n.pressed { 2.2 } else { 1.3 }));
            // Ticks outside it: there is a hold, and how far it is.
            if holds {
                cv.ticks(Arc { r: TICKS, half: 0.6, ..arc }, 5.5, far, (WHITE, 255), dim);
            }
            if fonts.design == Design::Keys {
                glyph(cv, side, i, (cx + way.0 * 41.0, cy + way.1 * 41.0), 11.5, ink);
                part.label.as_str()
            } else {
                let r = (HUB + RIM) / 2.0 + 0.5;
                figure(fonts, cv, &part.label, (cx + way.0 * r, cy + way.1 * r), ink.unwrap_or(own.unwrap_or(look.accent)))
            }
        }
    };

    // Quiet leaves the label out, unless there is news: a count is some too.
    let counted = label.len() != part.label.len() || part.label.contains(':');
    if (fonts.detail == Detail::Quiet || n.known) && !n.pressed && !on && n.calling.is_none() && !counted {
        return;
    }
    // Its label, against the dial: signs for the state and the other ways after it.
    let full = fonts.detail == Detail::Full;
    let others = others(one, &n);
    let two = full && !others.is_empty();
    let art = if fonts.design == Design::Ring { 0.0 } else { ART };
    let how = lead(fonts, part.how, None);
    let first = art + how;
    // The state is that of the first thing the button does.
    let state = n.mark.filter(|_| n.at == 0);
    let lamp = state.map_or(0.0, |m| if m.assumed { 23.0 } else { 14.0 });
    let after = if two || n.pressed { 0.0 } else { ways(fonts, &one.parts, None) };
    let (text, size) = say(&fonts.bold, label, 14.5, 11.5, room - first - lamp - after);
    let mut wide = first + width(&fonts.bold, &text, size) + lamp + after;
    // The second line of the left dial's lower label reaches further in: the edge falls away under it.
    let under = if side.out < 0.0 && way.1 > 0.0 { 13.0 } else { 0.0 };
    if two {
        wide = wide.max(second(fonts, &others, room + under, None) - under).min(room);
    }
    let high = if two { TAG + 10.0 } else { TAG };
    let mid = cy + side.row(i, two);
    let to = if side.inner(i) { -side.out } else { side.out };
    let start = side.start(i, two);
    let x = if to > 0.0 { cx + start } else { cx - start - wide };
    // Under the edge of the dial, which bites its end off; beside a round key it has an end of its own.
    let hid = if side.keys { 8.0 } else { 40.0 };
    let r = [if to > 0.0 { cx + start - hid } else { x - 9.0 }, mid - high / 2.0, wide + hid + 9.0, high];
    let bites: &[(f32, f32, f32)] = if side.keys { &[] } else { &[(cx, cy, CLEAR)] };
    cv.bitten(r, look.maker, look.ground, GROUND, None, bites);
    if n.pressed || on {
        cv.bitten(r, look.maker, if n.pressed { WHITE } else { look.on }, if n.pressed { 60 } else { 70 }, None, bites);
    }
    if let Some(c) = n.calling {
        cv.bitten(r, look.maker, c, if p.beat { 255 } else { 90 }, Some(2.0), bites);
    } else if n.pressed || on {
        cv.bitten(r, look.maker, if n.pressed { WHITE } else { look.on }, 255, Some(1.4), bites);
    } else {
        cv.bitten(r, look.maker, look.accent, 70, Some(1.0), bites);
    }
    let base = if two { mid - 5.5 } else { mid };
    if art > 0.0 {
        picture_at(fonts, cv, &low, (x + 8.0, base), 16.0, own.unwrap_or(if n.pressed || on { WHITE } else { look.accent }));
    }
    lead(fonts, part.how, Some((cv, x + art, base, if n.pressed { WHITE } else { SOFT })));
    let mut at = cv.text(&fonts.bold, x + first, base + 5.2, &text, size, own.unwrap_or(WHITE));
    if after > 0.0 {
        ways(fonts, &one.parts, Some((cv, at, base)));
        at += after;
    }
    if let Some(m) = state {
        let c = if m.on { if m.assumed { GREEN } else { WHITE } } else { SOFT };
        cv.round([at + 5.0, base - 4.5, 9.0, 9.0], 4.5, 4.5, c, 255, (!m.on).then_some(1.5));
        if m.assumed {
            cv.text(&fonts.bold, at + 16.0, base + 4.2, "?", 12.0, SOFT);
        }
    }
    if two {
        second(fonts, &others, room + under, Some((cv, x, mid + 8.0)));
    }
}

/// The hold and double press in words, on a line of their own.
fn second(fonts: &Fonts, others: &[(&'static str, &str)], room: f32, draw: Option<(&mut Canvas, f32, f32)>) -> f32 {
    let sign = |how: &str| match how {
        "hold" => 13.0,
        "2x" => width(&fonts.bold, "2\u{d7}", 11.0) + 3.0,
        "" => 0.0,
        _ => width(&fonts.text, "press ", 11.0),
    };
    let each = room.max(1.0);
    let total = |size: f32| others.iter().map(|(how, l)| sign(how) + width(&fonts.text, l, size) + 8.0).sum::<f32>() - 8.0;
    let size = if total(11.5) > room { 11.0 } else { 11.5 };
    if let Some((cv, mut x, mid)) = draw {
        let end = x + each;
        for (how, l) in others {
            let left = end - x - sign(how);
            if left < 24.0 {
                cv.text(&fonts.text, x - 5.0, mid + 4.0, "\u{2026}", 11.0, SOFT);
                break;
            }
            match *how {
                "hold" => cv.sized(0.8, |cv, u| hold_arrow(cv, (x + 4.5) * u, mid * u, SOFT)),
                "2x" => drop(cv.text(&fonts.bold, x, mid + 4.0, "2\u{d7}", 11.0, SOFT)),
                "" => {}
                _ => drop(cv.text(&fonts.text, x, mid + 4.0, "press ", 11.0, SOFT)),
            }
            let (text, size) = say(&fonts.text, l, size, 11.0, left);
            x = cv.text(&fonts.text, x + sign(how), mid + 4.0, &text, size, ALT) + 8.0;
        }
    }
    total(size)
}

/// The button itself: an arrow of the D-pad, or the sign on a face button.
fn glyph(cv: &mut Canvas, side: &Side, i: usize, (x, y): (f32, f32), r: f32, ink: Option<[u8; 3]>) {
    if side.out > 0.0 {
        let which = NAMES.iter().position(|n| n.0 == FACE[i]).expect("a button");
        let own = [[124, 178, 232], [255, 105, 110], [232, 140, 200], [80, 220, 170]][which];
        return cv.sign_in(which, x, y, r * 0.86, r * 0.27, ink.unwrap_or(own));
    }
    let (dx, dy) = WAYS[i];
    let c = ink.unwrap_or(WHITE);
    let s = cv.s;
    // An arrowhead with a point outwards and a flat back.
    let (px, py, r) = (x * s, y * s, r * s);
    cv.shape(px - r * 1.2, py - r * 1.2, px + r * 1.2, py + r * 1.2, c, 255, move |qx, qy| {
        let (along, over) = ((qx - px) * dx + (qy - py) * dy, ((qy - py) * dx - (qx - px) * dy).abs());
        ((along + over) * FRAC_1_SQRT_2 - r * 0.58).max(-along - r * 0.42)
    });
}

/// A round key on the way about a dial's middle: how large, its colour, and its edge and sign if it does something.
fn key(cv: &mut Canvas, side: &Side, i: usize, r: f32, (fill, alpha): ([u8; 3], u8), live: Option<([u8; 3], Option<[u8; 3]>)>) {
    let c = (side.c.0 + WAYS[i].0 * WAY, side.c.1 + WAYS[i].1 * WAY);
    let b = [c.0 - r, c.1 - r, 2.0 * r, 2.0 * r];
    let Some((edge, ink)) = live else { return cv.round(b, r, r, fill, alpha, None) };
    cv.round([b[0] - 2.0, b[1] - 2.0, b[2] + 4.0, b[3] + 4.0], r + 2.0, r + 2.0, PILL, 220, None);
    cv.round(b, r, r, fill, alpha, None);
    cv.round(b, r, r, edge, 255, Some(1.5));
    glyph(cv, side, i, c, r * 0.5, ink);
}

/// In the middle of a dial whose buttons show themselves: how far the hold of the pressed one is, or a point.
fn held(cv: &mut Canvas, p: &Panel, look: &Look, side: &Side, slots: [Option<&Pill>; 4]) {
    let down = slots.iter().flatten().find(|one| one.buttons != 0 && p.down & one.buttons == one.buttons);
    let (x, y) = side.c;
    match down {
        Some(one) if one.parts.iter().any(|q| q.how == "hold") => hold_arrow(cv, x, y, if p.long & one.buttons == one.buttons { WHITE } else { SOFT }),
        Some(_) => cv.round([x - 4.0, y - 4.0, 8.0, 8.0], 4.0, 4.0, WHITE, 255, None),
        None => cv.round([x - 2.5, y - 2.5, 5.0, 5.0], 2.5, 2.5, look.accent, 150, None),
    }
}

/// The signs in a dial's hub: the four buttons as they lie on the pad, those with nothing to do faint.
fn hub(cv: &mut Canvas, side: &Side, has: [bool; 4]) {
    let (cx, cy) = side.c;
    if side.out < 0.0 {
        let (arm, long) = (8.0, 27.0);
        if has.contains(&true) {
            for (grow, c) in [(1.4, EDGE), (0.0, CAP)] {
                for [w, h] in [[arm, long], [long, arm]] {
                    cv.round([cx - w - grow, cy - h - grow, 2.0 * (w + grow), 2.0 * (h + grow)], 4.0, 4.0, c, 255, None);
                }
            }
        } else {
            for r in [[cx - arm, cy - long, 2.0 * arm, 2.0 * long], [cx - long, cy - arm, long - arm, 2.0 * arm], [cx + arm, cy - arm, long - arm, 2.0 * arm]] {
                cv.round(r, 4.0, 4.0, CAP, 90, None);
            }
        }
        for (way, _) in WAYS.iter().zip(has).filter(|w| w.1) {
            // A small arrow on every arm that does something.
            let p = |a: f32, b: f32| (cx + way.0 * a - way.1 * b, cy + way.1 * a + way.0 * b);
            for k in 0..5 {
                let k = k as f32;
                cv.line(p(22.5 - k, -k), p(22.5 - k, k), 1.4, WHITE);
            }
        }
    } else {
        for (i, way) in WAYS.iter().enumerate() {
            let (x, y) = (cx + way.0 * 19.5, cy + way.1 * 19.5);
            cv.round([x - 12.0, y - 12.0, 24.0, 24.0], 12.0, 12.0, CAP, if has[i] { 255 } else { 90 }, None);
            cv.round([x - 12.0, y - 12.0, 24.0, 24.0], 12.0, 12.0, EDGE, if has[i] { 255 } else { 70 }, Some(1.2));
            if has[i] {
                cv.sign(NAMES.iter().position(|n| n.0 == FACE[i]).expect("a button"), x, y, 6.0);
            }
        }
    }
}

/// A button of the bar, with the layer it opens if held.
struct Other {
    set: u32,
    either: bool,
    parts: Vec<Part>,
    now: Now,
}

/// How wide it is, and drawn from `x` on if a canvas is given.
fn other(fonts: &Fonts, look: &Look, p: &Panel, o: &Other, draw: Option<(&mut Canvas, f32, f32)>) -> f32 {
    let on = o.now.mark.is_some_and(|m| m.on);
    let quiet = (fonts.detail == Detail::Quiet || o.now.known) && !o.now.pressed && !on && o.now.calling.is_none();
    let signs = marks_width(fonts, o.set) * SMALL;
    // The part that is pressed, or all of them: the layers always by name, the rest as far as asked for.
    let parts: Vec<&Part> = if quiet {
        Vec::new()
    } else if o.now.pressed {
        vec![&o.parts[o.now.at]]
    } else {
        o.parts.iter().enumerate().filter(|(n, q)| *n == 0 || q.how == "layer" || fonts.detail == Detail::Full).map(|q| q.1).collect()
    };
    let sign = |q: &Part| match q.how {
        "hold" | "layer" => 14.0,
        "2x" => width(&fonts.bold, "2\u{d7}", 11.5) + 4.0,
        _ => 0.0,
    };
    let named: Vec<(&Part, String, f32)> = parts.iter().map(|q| {
        let label = if q.how == "press" { format!("press: {}", q.label.to_lowercase()) } else { q.label.clone() };
        let (text, size) = say(&fonts.text, &label, 13.0, 11.5, 190.0);
        (*q, text, size)
    }).collect();
    let words: f32 = named.iter().map(|(q, t, size)| 6.0 + sign(q) + width(&fonts.text, t, *size)).sum();
    let lamp = if quiet { 0.0 } else { o.now.mark.map_or(0.0, |m| if m.assumed { 23.0 } else { 14.0 }) };
    let w = 7.0 + signs + words + lamp + 7.0;
    let Some((cv, x, y)) = draw else { return w };
    let mid = y + BAR / 2.0;
    let r = [x + 1.0, y + 1.0, w - 2.0, BAR - 2.0];
    if on || o.now.pressed {
        let c = if o.now.pressed { WHITE } else { look.on };
        cv.bitten(r, look.maker, c, if o.now.pressed { 60 } else { 90 }, None, &[]);
        cv.bitten(r, look.maker, c, 255, Some(1.4), &[]);
    }
    if let Some(c) = o.now.calling {
        cv.bitten(r, look.maker, c, if p.beat { 255 } else { 90 }, Some(2.0), &[]);
    }
    let mut at = x + 7.0;
    cv.sized(SMALL, |cv, u| marks(cv, fonts, at * u, mid * u, o.set, o.either));
    at += signs;
    for (q, text, size) in &named {
        at += 6.0;
        match q.how {
            "hold" | "layer" => cv.sized(0.9, |cv, u| hold_arrow(cv, (at + 5.0) * u, mid * u, if o.now.long { WHITE } else { SOFT })),
            "2x" => drop(cv.text(&fonts.bold, at, mid + 4.2, "2\u{d7}", 11.5, SOFT)),
            _ => {}
        }
        at = cv.text(&fonts.text, at + sign(q), mid + 4.7, text, *size, if q.how == "layer" { SOFT } else { ALT });
    }
    if let Some(m) = o.now.mark.filter(|_| !quiet) {
        cv.round([at + 5.0, mid - 4.5, 9.0, 9.0], 4.5, 4.5, if m.on { if m.assumed { GREEN } else { WHITE } } else { SOFT }, 255, (!m.on).then_some(1.5));
        if m.assumed {
            cv.text(&fonts.bold, at + 16.0, mid + 4.2, "?", 12.0, SOFT);
        }
    }
    w
}

/// The other buttons in as few lines as they need, each about as long as the next.
fn wrap(widths: &[f32]) -> Vec<(usize, usize, f32)> {
    let lines = |room: f32| {
        let mut all: Vec<(usize, usize, f32)> = Vec::new();
        for (i, w) in widths.iter().enumerate() {
            match all.last_mut() {
                Some(l) if l.2 + w <= room => (l.1, l.2) = (i + 1, l.2 + w),
                _ => all.push((i, i + 1, *w)),
            }
        }
        all
    };
    // Wider lines go before a third one, which would make the picture taller.
    let rooms = [880.0, 1100.0, 1320.0, WIDTH - 20.0];
    let room = rooms.into_iter().find(|&r| lines(r).len() <= 2).unwrap_or(rooms[3]);
    let count = lines(room).len();
    let mut tight = room;
    while tight > 200.0 && lines(tight - 20.0).len() == count {
        tight -= 20.0;
    }
    lines(tight)
}

/// How far apart the two dials are in one piece.
fn spread(detail: Detail) -> f32 {
    if detail == Detail::Quiet { 372.0 } else { 416.0 }
}

/// Where the dials are that hold a tank, as `dials::discs` says it.
pub(super) fn rim(design: Design) -> (f32, f32) {
    if design == Design::Orbit { (18.0, WAY - 16.0) } else { (RIM, CLEAR - 0.6) }
}

pub(super) fn discs(design: Design, detail: Detail, split: bool) -> Vec<(usize, f32, f32, f32, f32)> {
    // The keys go round an empty middle.
    let (up, r) = (FOOT + OUT, if design == Design::Orbit { WAY - 17.0 } else { OUT - 1.0 });
    if split {
        vec![(LEFT, REACH, up, r, 0.0), (RIGHT, REACH, up, r, 0.0)]
    } else {
        vec![(MIDDLE, (WIDTH - spread(detail)) / 2.0, up, r, 0.0), (MIDDLE, (WIDTH + spread(detail)) / 2.0, up, r, 0.0)]
    }
}

pub fn draw(fonts: &Fonts, p: &Panel, scale: f32, split: bool) -> Parts {
    if matches!(fonts.design, Design::Core | Design::Cluster) {
        return dials::draw(fonts, p, scale, split);
    }
    let chips = pills(&p.chips);
    let mut slots: [[Option<&Pill>; 4]; 2] = [[None; 4]; 2];
    let mut triggers: [Option<&Pill>; 2] = [None; 2];
    let mut rest: Vec<Other> = Vec::new();
    // The held button itself says what its layer is called.
    let mut open: Option<String> = None;
    let spare = |one: &Pill| {
        let copy = |q: &Part| Part { how: q.how, label: q.label.clone(), mark: q.mark };
        Other { set: shown(one, p.held).0, either: one.either, parts: one.parts.iter().map(copy).collect(), now: now(p, one) }
    };
    for one in &chips {
        if p.held != 0 && one.buttons == p.held && !one.either && open.is_none() {
            // Not what a double press of it does, though: that goes with the layer's own name.
            open = one.parts.iter().find(|q| q.how != "2x").map(|q| q.label.clone());
            continue;
        }
        let (set, lead) = shown(one, p.held);
        let is = |n: &&str| !one.either && set == buttons::bit(n);
        let slot = if let Some(i) = DPAD.iter().position(&is) {
            &mut slots[0][i]
        } else if let Some(i) = FACE.iter().position(&is) {
            &mut slots[1][i]
        } else if let Some(i) = ["l2", "r2"].iter().position(is) {
            &mut triggers[i]
        } else {
            rest.push(spare(one));
            continue;
        };
        // Of two on one button, the one that goes with the held layer wins.
        match slot {
            Some(there) if !lead || shown(there, p.held).1 => rest.push(spare(one)),
            _ => rest.extend(slot.replace(one).map(spare)),
        }
    }
    // A layer goes with what its button does otherwise; the one that is open stands in the middle.
    for t in p.legend.iter().filter(|t| t.buttons != 0 && !(t.active && t.buttons & p.held != 0)) {
        let part = Part { how: if t.how == "hold" { "layer" } else { "" }, label: tab_name(t.name), mark: None };
        match rest.iter_mut().find(|o| o.set == t.buttons && !o.either) {
            Some(o) if o.parts.iter().any(|q| q.how == "hold") => {}
            Some(o) => o.parts.push(part),
            None => {
                let one = Pill { buttons: t.buttons, either: false, parts: vec![part], known: false };
                let state = now(p, &one);
                rest.push(Other { set: t.buttons, either: false, parts: one.parts, now: Now { pressed: state.pressed || t.active, ..state } });
            }
        }
    }

    let flying = fonts.maker.filter(|_| p.tone != crate::hud::Tone::Alert);
    let accent = flying.map_or_else(|| fonts.look.accent(p.accent), |m| m.colour);
    let on = if p.tone == crate::hud::Tone::Alert { fonts.maker.map_or_else(|| fonts.look.accent(CYAN), |m| m.colour) } else { accent };
    // A maker whose colour is nearly white: what is on must not look pressed.
    let on = if on.iter().all(|&v| v > 200) { [0.62, 0.72, 0.95].map(|k| k * 255.0).map(|v| v as u8) } else { on };
    let look = Look { maker: fonts.maker.unwrap_or(Maker { colour: accent, cut: (5.0, 5.0), round: 0.0, code: "" }), accent, on, ground: PILL };
    let widths: Vec<f32> = rest.iter().map(|o| other(fonts, &look, p, o, None)).collect();
    let lines = wrap(&widths);

    // From the bottom up: the dials, the bar's lines, then what matters for the moment. The room for two
    // lines and the alerts is always there: a window that changes size flickers.
    let above = HIGH + 18.0;
    let high = above + lines.len().max(2) as f32 * LINE + 4.0 + 2.0 * OUT + FOOT;
    let cy = high - FOOT - OUT;
    let apart = if split { WIDTH - 2.0 * REACH } else { spread(fonts.detail) };
    let middle = WIDTH / 2.0;
    let dial = |x: f32| [x - REACH, high - 2.0 * OUT - FOOT - 4.0, 2.0 * REACH, 2.0 * OUT + FOOT + 4.0];
    let bars = high - 2.0 * OUT - FOOT - 4.0;
    let regions = [[middle - 380.0, bars, 760.0, 60.0], dial(middle - apart / 2.0), dial(middle + apart / 2.0), [60.0, 0.0, WIDTH - 120.0, bars]];
    let mut cv = Sheets::new((WIDTH, high), split.then_some(regions), scale);
    let keys = fonts.design == Design::Orbit;
    let sides = [Side { c: (middle - apart / 2.0, cy), out: -1.0, keys }, Side { c: (middle + apart / 2.0, cy), out: 1.0, keys }];

    centre(&mut cv, fonts, p, &look, [sides[0].c, sides[1].c], open.as_deref(), &triggers);
    let bitten = if split { REACH - CLEAR - 12.0 } else { 170.0 };
    // The two labels between the dials share the room there as they need it.
    let wants = [slots[0][2], slots[1][1]].map(|o| o.map_or(0.0, |one| wanted(fonts, one, &now(p, one)) + 16.0));
    let inner = share(wants, apart - 2.0 * CLEAR - 8.0).map(|r| (r - 16.0).min(bitten));
    for (s, side) in sides.iter().enumerate() {
        let cv = cv.on(LEFT + s);
        let has = slots[s].map(|o| o.is_some());
        let (cx, cy) = side.c;
        if fonts.design == Design::Orbit {
            // Only the way the keys go round.
            cv.round([cx - WAY, cy - WAY, 2.0 * WAY, 2.0 * WAY], WAY, WAY, look.ground, 70, Some(5.0));
            cv.round([cx - WAY, cy - WAY, 2.0 * WAY, 2.0 * WAY], WAY, WAY, accent, 130, Some(1.4));
        } else if has.contains(&true) {
            cv.round([cx - OUT, cy - OUT, 2.0 * OUT, 2.0 * OUT], OUT, OUT, look.ground, GROUND, None);
        }
        for (i, one) in slots[s].iter().enumerate() {
            // The labels outside end within 900 units; one line says it shorter before that.
            let two = fonts.detail == Detail::Full && one.is_some_and(|o| o.parts.len() > 1);
            let room = if side.inner(i) { inner[s] } else { (if split { REACH - 14.0 } else { 440.0 - apart / 2.0 } - side.start(i, two)).min(if two { 200.0 } else { 142.0 }) };
            match one {
                Some(one) => button(cv, fonts, p, &look, side, i, one, room),
                None if fonts.design == Design::Orbit => key(cv, side, i, 13.0, (CAP, 60), None),
                None => cv.segment(Arc { at: side.c, to: WAYS[i].1.atan2(WAYS[i].0), half: FRAC_PI_4, r: (if fonts.design == Design::Keys { CORE } else { HUB }, RIM) }, 3.0, look.maker, accent, 45, Some(1.0)),
            }
        }
        match fonts.design {
            Design::Ring => hub(cv, side, has),
            _ => held(cv, p, &look, side, slots[s]),
        }
    }

    let top = cy - OUT - 4.0 - lines.len() as f32 * LINE;
    for (n, (from, to, wide)) in lines.iter().enumerate() {
        let (mut x, y) = (middle - wide / 2.0, top + n as f32 * LINE);
        let cv = cv.on(MORE);
        cv.bitten([x, y, *wide, BAR], look.maker, look.ground, GROUND, None, &[]);
        cv.bitten([x, y, *wide, BAR], look.maker, accent, 70, Some(1.0), &[]);
        for i in *from..*to {
            let quiet = |o: &Other| !o.now.pressed && !o.now.mark.is_some_and(|m| m.on);
            if i > *from && quiet(&rest[i]) && quiet(&rest[i - 1]) {
                cv.round([x - 0.5, y + 6.0, 1.0, BAR - 12.0], 0.0, 0.0, accent, 110, None);
            }
            x += other(fonts, &look, p, &rest[i], Some((cv, x, y)));
        }
    }

    alerts(cv.on(MORE), fonts, p, middle, top - HIGH - 8.0, accent);
    cv.done()
}

fn title(badge: &str) -> String {
    let mut name = capital(&badge.to_lowercase());
    for (from, to) in [("Zero-g", "Zero G"), ("Mobiglas", "mobiGlas"), ("Hold l1", "Hold L1"), ("Hold r1", "Hold R1"), ("r1", "R1"), ("Scm", "SCM")] {
        name = name.replace(from, to);
    }
    name
}

/// Between the dials: the mode above, and what the triggers do below, a gauge beside each.
fn centre(all: &mut Sheets, fonts: &Fonts, p: &Panel, look: &Look, dials: [(f32, f32); 2], open: Option<&str>, triggers: &[Option<&Pill>; 2]) {
    let (cy, middle) = (dials[0].1, (dials[0].0 + dials[1].0) / 2.0);
    let cv = all.on(MIDDLE);
    // The mode; with a layer held, that button before the layer's name.
    let item = p.sub == "ITEM";
    let layer = p.legend.iter().find(|t| t.active && t.buttons != 0 && t.buttons & p.held != 0);
    let name = match layer {
        _ if item => "Held item".to_owned(),
        _ if !p.badge.starts_with("HOLD ") => title(&p.badge),
        _ if open.is_some() => open.unwrap_or_default().to_owned(),
        Some(t) => tab_name(t.name),
        None => title(&p.badge),
    };
    // Of the app's own word only what is wrong; "off" is already the mode.
    let wrong = |s: &&str| ["NOT HIDDEN", "NO CONTROLLER", "NO GAME", "OFF"].iter().any(|w| s.contains(w));
    let warnings = if p.badge == "OFF" { String::new() } else { p.status.split("   ").filter(wrong).collect::<Vec<_>>().join("  ") };
    let warning = !warnings.is_empty();
    let under = match p.hint {
        _ if warning => warnings,
        Some(hint) => hint.to_owned(),
        None if item => String::new(),
        None => p.sub.to_lowercase(),
    };
    // Which of the ship's two modes it is in, as a switch.
    let flight = ["scm", "nav"].iter().position(|m| under.split(',').next() == Some(m)).filter(|_| !warning && !item);
    let under = if flight.is_some() { under[3..].trim_start_matches(", ").to_owned() } else { under };

    let room = dials[1].0 - dials[0].0 - 2.0 * 52.0;
    let signs = if p.held == 0 { 0.0 } else { marks_width(fonts, p.held) * SMALL + 8.0 };
    let art = if item { "hand" } else { p.icon };
    let drawn = if signs == 0.0 && has_art(fonts, art) { 26.0 } else { 0.0 };
    let (text, size) = fit(&fonts.bold, &name, 20.0, 14.0, room - 30.0 - signs - drawn);
    let head = signs + drawn + width(&fonts.bold, &text, size);
    let (small, tiny) = fit(&fonts.text, &under, 12.5, 11.0, room - 40.0 - if flight.is_some() { 78.0 } else { 0.0 });
    let switch = if flight.is_some() { 72.0 } else { 0.0 };
    let tail = switch + width(&fonts.text, &small, tiny) + if switch > 0.0 && !small.is_empty() { 6.0 } else { 0.0 };
    let wide = (head.max(tail) + 34.0).max(110.0);
    let high = if tail > 0.0 { 47.0 } else { 33.0 };
    let top = cy - OUT + 1.0;
    let r = [middle - wide / 2.0, top, wide, high];
    let bites = dials.map(|d| (d.0, d.1, CLEAR));
    cv.bitten(r, look.maker, look.ground, GROUND, None, &bites);
    cv.bitten(r, look.maker, if warning { RED } else { look.accent }, if warning { 255 } else { 110 }, Some(1.0), &bites);
    let inset = 12.0 + look.maker.round / 2.0;
    cv.round([r[0] + inset, top, wide - 2.0 * inset, 2.6], 1.3, 1.3, if warning { RED } else { look.accent }, 255, None);
    let line = top + 17.5;
    let mut x = middle - head / 2.0;
    if signs > 0.0 {
        cv.sized(SMALL, |cv, u| marks(cv, fonts, x * u, line * u, p.held, false));
    } else if drawn > 0.0 {
        icon(cv, Some(fonts), art, x + 9.0, line, 20.0, look.accent);
    }
    x += signs + drawn;
    cv.text(&fonts.bold, x, line + size * 0.365, &text, size, look.accent);
    if tail > 0.0 {
        let (mut x, line) = (middle - tail / 2.0, top + 35.5);
        if let Some(on) = flight {
            for (k, name) in ["SCM", "NAV"].iter().enumerate() {
                let r = [x + 36.0 * k as f32, line - 7.5, 36.0, 15.0];
                if k == on {
                    cv.bitten(r, Maker { cut: (look.maker.cut.0.min(4.0), look.maker.cut.1.min(4.0)), ..look.maker }, look.accent, 255, None, &[]);
                }
                cv.text(&fonts.bold, r[0] + (36.0 - width(&fonts.bold, name, 11.5)) / 2.0, line + 4.2, name, 11.5, if k == on { INK } else { EDGE });
            }
            x += switch + 6.0;
        }
        cv.text(&fonts.text, x, line + 4.4, &small, tiny, if warning { RED } else if p.hint.is_some() { AMBER } else { SOFT });
    }

    // What the dials hold, on both sides of the mode, where there is room.
    for (n, t) in p.tanks.iter().enumerate() {
        let Some((name, v)) = t else { continue };
        let (text, low) = (format!("{v}%"), f32::from(*v) / 100.0);
        let out = if n == 0 { -1.0 } else { 1.0 };
        let w = 16.0 + width(&fonts.bold, &text, 13.5);
        let from = middle + out * (wide / 2.0 + 9.0) - if n == 0 { w } else { 0.0 };
        if (from + w / 2.0 - middle).abs() + w / 2.0 > (dials[1].0 - dials[0].0) / 2.0 - CLEAR - 2.0 {
            continue;
        }
        let c = liquid::hue(liquid::of(name), low);
        let art = match *name { "Health" => "med", "Water" => "drop", "Oxygen" => "air", "Hull" => "hull", "Quantum" => "quantum", _ => "fuel" };
        picture_at(fonts, cv, art, (from + 6.0, line), 13.0, c);
        cv.text(&fonts.bold, from + 16.0, line + 4.8, &text, 13.5, if *v < 25 { c } else { WHITE });
    }

    // Together they have what is between the dials, less the gauges and the two signs.
    let sign = |i: usize| mark_width(fonts, buttons::named(["l2", "r2"][i]).expect("a button")) * SMALL + 6.0;
    let wants = [0, 1].map(|i| match triggers[i] {
        Some(one) if hushed(fonts, &now(p, one)) => sign(i) + 12.0,
        Some(one) => sign(i) + wanted(fonts, one, &now(p, one)) + 18.0,
        None if item => sign(i) + width(&fonts.bold, ["Right click", "Left click"][i], 14.5) + 18.0,
        None => 0.0,
    });
    let start = (PAST * PAST - ROW * ROW).sqrt();
    let rooms = share(wants, dials[1].0 - dials[0].0 - 2.0 * start - 6.0);
    for (i, dial) in dials.iter().enumerate() {
        trigger(all.on(LEFT + i), fonts, p, look, *dial, i, triggers[i], item, (rooms[i] - sign(i) - 14.0).min(REACH - start - 80.0));
    }
}

/// Whether a trigger's label is left out, with only its sign beside the gauge.
fn hushed(fonts: &Fonts, n: &Now) -> bool {
    (fonts.detail == Detail::Quiet || n.known) && !n.pressed && n.calling.is_none()
}

/// What L2 or R2 does, low between the dials, and its gauge: half lit while pressed if it has a hold to reach.
#[allow(clippy::too_many_arguments)]
fn trigger(cv: &mut Canvas, fonts: &Fonts, p: &Panel, look: &Look, dial: (f32, f32), i: usize, one: Option<&Pill>, item: bool, room: f32) {
    let (n, part, others) = match one {
        Some(one) => {
            let n = now(p, one);
            let others = others(one, &n);
            let part = &one.parts[n.at];
            (n, (part.how, part.label.as_str()), others)
        }
        None if item => (Now { pressed: false, long: false, mark: None, calling: None, at: 0, known: false }, ("", ["Right click", "Left click"][i]), Vec::new()),
        None => return,
    };
    let (cx, cy) = dial;
    let to = if i == 0 { 1.0 } else { -1.0 };
    let turn = if i == 0 { 0.7 } else { PI - 0.7 };
    let holds = part.0 == "hold" || others.iter().any(|q| q.0 == "hold");
    let lit = if n.long || n.pressed && !holds { 1.0 } else if n.pressed { 0.5 } else { 0.0 };
    let arc = Arc { at: dial, to: turn, half: 0.46, r: (GAUGE.0 - 2.0, GAUGE.1 + 2.0) };
    cv.segment(arc, 0.0, Maker { cut: (0.0, 0.0), ..look.maker }, look.ground, GROUND, None);
    let dim = n.calling.map_or((look.accent, 130), |c| (c, if p.beat { 255 } else { 90 }));
    cv.ticks(Arc { half: 0.43, r: GAUGE, ..arc }, 6.0, lit, (WHITE, 255), dim);

    let which = buttons::named(["l2", "r2"][i]).expect("a button");
    let sign = mark_width(fonts, which) * SMALL + 6.0;
    let two = fonts.detail == Detail::Full && !others.is_empty();
    let high = if two { TAG + 11.0 } else { TAG };
    let mid = cy + ROW - if two { 5.0 } else { 0.0 };
    let start = (PAST * PAST - (mid - cy) * (mid - cy)).sqrt() + 5.0;
    let first = lead(fonts, part.0, None);
    let (text, size) = say(&fonts.bold, part.1, 14.0, 11.0, room - first);
    let hushed = one.is_some() && hushed(fonts, &n);
    let mut wide = if hushed { -6.0 } else { first + width(&fonts.bold, &text, size) };
    if two {
        wide = wide.max(second(fonts, &others, room, None)).min(room);
    }
    let all = sign + wide;
    let x = if to > 0.0 { cx + start } else { cx - start - all };
    let r = [if to > 0.0 { x - 40.0 } else { x - 9.0 }, mid - high / 2.0, all + 49.0, high];
    let bites = [(cx, cy, PAST)];
    cv.bitten(r, look.maker, look.ground, GROUND, None, &bites);
    if n.pressed {
        cv.bitten(r, look.maker, WHITE, 60, None, &bites);
    }
    let (c, a, thick) = match n.calling {
        Some(c) => (c, if p.beat { 255 } else { 90 }, 2.0),
        None if n.pressed => (WHITE, 255, 1.4),
        None => (look.accent, 70, 1.0),
    };
    cv.bitten(r, look.maker, c, a, Some(thick), &bites);
    // The sign stands against the gauge, on either side.
    let (at, x) = if to > 0.0 { (x, x + sign) } else { (x + wide + 6.0, x) };
    cv.sized(SMALL, |cv, u| mark(cv, fonts, which, at * u, mid * u));
    if hushed {
        return;
    }
    let base = if two { mid - 5.5 } else { mid };
    lead(fonts, part.0, Some((cv, x, base, if n.pressed { WHITE } else { SOFT })));
    cv.text(&fonts.bold, x + first, base + 5.1, &text, size, WHITE);
    if two {
        second(fonts, &others, room, Some((cv, x, mid + 8.5)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{Tab, Tone};

    fn whole(f: &Fonts, p: &Panel, scale: f32) -> Picture {
        draw(f, p, scale, false)[0].take().unwrap()
    }

    fn chip(on: &[&str], label: &str) -> Chip {
        Chip::new(on.iter().fold(0, |a, n| a | buttons::bit(n)), "", label)
    }

    fn ship() -> Panel {
        let tab = |on: &str, name| Tab { buttons: buttons::bit(on), how: "hold", name, active: false };
        Panel {
            badge: "SHIP".into(),
            sub: "SCM".into(),
            tone: Tone::Normal,
            chips: vec![chip(&["up"], "lock target / hold: unlock target"), chip(&["left"], "lights"), chip(&["right"], "wing config"), chip(&["down"], "gear / 2x: all doors / hold: request hangar"), chip(&["square"], "decoy: 24 / hold: noise: 4"), chip(&["circle"], "decouple"), chip(&["l2"], "aim"), chip(&["r2"], "fire"), chip(&["l3"], "boost")],
            legend: vec![tab("l1", "EXTRAS"), tab("mute", "COMMS")],
            status: "EDGE OK".into(),
            accent: CYAN,
            ..Panel::default()
        }
    }

    fn fonts(detail: Detail) -> Fonts {
        Fonts { design: Design::Ring, detail, ..Fonts::load().unwrap() }
    }

    fn alpha(p: &Picture, x: usize, y: usize) -> u8 {
        p.rgba[(y * p.w + x) * 4 + 3]
    }

    /// How many pixels are nearly this colour and not see-through.
    fn count(p: &Picture, c: [u8; 3]) -> usize {
        p.rgba.chunks(4).filter(|v| v[3] > 240 && (0..3).all(|i| v[i].abs_diff(c[i]) < 4)).count()
    }

    #[test]
    fn the_height_stays_and_the_dials_do_not_move() {
        for detail in [Detail::Quiet, Detail::Compact, Detail::Full] {
            let f = fonts(detail);
            let bare = whole(&f, &Panel { chips: Vec::new(), legend: Vec::new(), ..ship() }, 1.0);
            let mut full = ship();
            full.pops = vec![chip(&["square"], "decoy: 24")];
            full.chips.extend([("r3", "mining / salvage mode"), ("options", "clear saved views"), ("touchpad", "touchpad aim on / off"), ("fn-left", "handbrake"), ("fn-right", "advanced camera"), ("ps", "mobiGlas")].map(|(b, l)| chip(&[b], l)));
            for p in [ship(), full.clone(), Panel { status: "NO CONTROLLER".into(), ..ship() }, Panel { sub: "ITEM".into(), ..ship() }, Panel { badge: "OFF".into(), tone: Tone::Alert, ..ship() }] {
                let pic = whole(&f, &p, 1.0);
                assert_eq!((pic.w, pic.h), (bare.w, bare.h));
            }
            // The same dials in the same place, under however many lines.
            let (a, b) = (whole(&f, &ship(), 1.0), whole(&f, &full, 1.0));
            let from = (a.h - 2 * OUT as usize) * a.w * 4;
            assert!(a.rgba[from..] == b.rgba[from..]);
            // They stand on the bottom line, and no taller than this without the alerts.
            assert!((0..a.w).any(|x| alpha(&a, x, a.h - 10) > 0));
            let top = (0..a.h).find(|&y| (0..a.w).any(|x| alpha(&a, x, y) > 0)).unwrap();
            assert!(a.h - top <= 196, "{} high", a.h - top);
        }
    }

    #[test]
    fn it_keeps_within_its_width_and_the_picture() {
        for detail in [Detail::Quiet, Detail::Compact, Detail::Full] {
            let mut p = ship();
            for c in p.chips.iter_mut().filter(|c| c.buttons != buttons::bit("l3")) {
                c.label = "interaction with a very long name / hold: another very long name / 2x: and a third".into();
                c.mark = Some(Mark { on: true, assumed: true });
            }
            let pic = whole(&fonts(detail), &p, 1.0);
            let side = (WIDTH as usize - 900) / 2;
            assert!((0..pic.h).all(|y| (0..side).chain(pic.w - side..pic.w).all(|x| alpha(&pic, x, y) == 0)));
            assert!((0..pic.w).all(|x| alpha(&pic, x, 0) == 0));
        }
    }

    #[test]
    fn on_pressed_and_held_long_are_seen() {
        for detail in [Detail::Quiet, Detail::Compact, Detail::Full] {
            let f = fonts(detail);
            let lights = |on| {
                let mut p = ship();
                p.chips[1].mark = Some(Mark { on, assumed: false });
                whole(&f, &p, 1.0)
            };
            // A segment is some 2000 units large.
            assert!(count(&lights(true), CYAN) > count(&lights(false), CYAN) + 1500);
            let down = buttons::bit("down");
            let pressed = whole(&f, &Panel { down, ..ship() }, 1.0);
            assert!(count(&pressed, WHITE) > count(&whole(&f, &ship(), 1.0), WHITE) + 1500);
            assert!(pressed != whole(&f, &Panel { down, long: down, ..ship() }, 1.0));
        }
    }

    #[test]
    fn a_label_loses_its_brackets_before_its_end() {
        let f = fonts(Detail::Compact);
        let at = |text: &str, room: f32| say(&f.bold, text, 14.0, 11.0, room).0;
        assert_eq!(at("Push away (deeper: faster)", 300.0), "Push away (deeper: faster)");
        assert_eq!(at("Push away (deeper: faster)", 90.0), "Push away");
        assert_eq!(at("Zoom out / scroll down", 80.0), "Zoom out");
        assert_eq!(at("Engines on / off", 70.0), "Engines");
    }
}
