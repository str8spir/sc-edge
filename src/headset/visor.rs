//! The HUD of the helmet's visor: everything the app shows, spread along the edges of one wide picture that wraps
//! around you, with its middle left free. It comes down with the helmet, starts up, and goes with it again.

use super::gaze::{Looked, Places};
use super::stage::Boxes;
use crate::draw::{self, visor as looks, Picture};
use crate::extras::stage as extra;

/// Points of the picture to a degree of your view. A headset has some thirty to forty.
const PER: f32 = 24.0;
/// More points than this take too long to put together thirty times a second.
const MOST: f32 = 3_600_000.0;

/// What stands on the visor, each with a place and size of its own: its name in the settings, and what it is called.
pub const SPOTS: [(&str, &str); 10] = [
    ("left", "Buttons, left"),
    ("middle", "Buttons, middle"),
    ("right", "Buttons, right"),
    ("craft", "Your ship"),
    ("height", "Height and landing"),
    ("warnings", "Warnings"),
    ("cards", "Cards"),
    ("talk", "Answers and instruments"),
    ("call", "Pull up"),
    ("compass", "Compass"),
];
pub const LEFT: usize = 0;
pub const MIDDLE: usize = 1;
pub const RIGHT: usize = 2;
pub const CRAFT: usize = 3;
pub const HEIGHT: usize = 4;
pub const WARNINGS: usize = 5;
pub const CARDS: usize = 6;
pub const TALK: usize = 7;
pub const CALL: usize = 8;
pub const COMPASS: usize = 9;

/// How far a part is moved from where it stands by itself, in degrees, how large it is, and whether it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub across: f32,
    pub up: f32,
    pub size: f32,
    pub on: bool,
}

impl Default for Spot {
    fn default() -> Self {
        Spot { across: 0.0, up: 0.0, size: 1.0, on: true }
    }
}

/// How it is set up on the page "VR".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    pub on: bool,
    /// How much of your view it takes from side to side and from top to bottom, in degrees.
    pub wide: f32,
    pub tall: f32,
    /// How round it is, 0 to 1: at 1 every part is as far from your eyes as the middle.
    pub curve: f32,
    /// How far up and to the right it sits, in degrees.
    pub up: f32,
    pub side: f32,
    /// How far from your eyes it is, in metres. It looks as large from there as from anywhere.
    pub far: f32,
    /// How large everything on it is. What comes here is drawn that large already.
    pub size: f32,
    /// How much of the way to the middle everything on it has come, from the sides and from above and below. The lines
    /// stay where they are.
    pub near: [f32; 2],
    /// The ordinary HUD stands in for it while the helmet is off.
    pub plain: bool,
    /// The lines along the visor's rim, and which.
    pub rim: bool,
    pub lines: looks::Lines,
    pub spots: [Spot; SPOTS.len()],
}

impl Default for Set {
    fn default() -> Self {
        Set { on: false, wide: 95.0, tall: 54.0, curve: 0.8, up: 0.0, side: 0.0, far: 1.0, size: 1.0, near: [0.0; 2], plain: false, rim: true, lines: looks::Lines::Shell, spots: [Spot::default(); SPOTS.len()] }
    }
}

impl Set {
    /// The picture's size, and its points to a degree.
    pub fn points(&self) -> (usize, usize, f32) {
        let per = PER.min((MOST / (self.wide * self.tall)).sqrt());
        // Whole halves for the lines, which are mirrored.
        ((self.wide * per / 2.0) as usize * 2, (self.tall * per / 2.0) as usize * 2, per)
    }

    /// Values from a file edited by hand, and from the sticks, kept where all of it can still be seen.
    pub fn sane(mut self) -> Self {
        let d = Set::default();
        let keep = |v: &mut f32, low: f32, high: f32, or: f32| *v = if v.is_finite() { v.clamp(low, high) } else { or };
        keep(&mut self.wide, 50.0, 140.0, d.wide);
        keep(&mut self.tall, 25.0, 100.0, d.tall);
        keep(&mut self.curve, 0.0, 1.0, d.curve);
        keep(&mut self.up, -25.0, 25.0, d.up);
        keep(&mut self.side, -25.0, 25.0, d.side);
        keep(&mut self.far, 0.3, 4.0, d.far);
        keep(&mut self.size, 0.4, 2.5, d.size);
        self.near.iter_mut().for_each(|v| keep(v, 0.0, 0.7, 0.0));
        for s in &mut self.spots {
            keep(&mut s.across, -60.0, 60.0, 0.0);
            keep(&mut s.up, -45.0, 45.0, 0.0);
            keep(&mut s.size, 0.4, 2.5, 1.0);
        }
        // What warns you can be moved, not switched off.
        self.spots[WARNINGS].on = true;
        self
    }
}

/// How long it takes to come and to go, in seconds.
pub const COMES: f32 = 1.5;
pub const GOES: f32 = 0.7;

/// On its way down with the helmet, there, or on its way off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Power {
    on: bool,
    /// Seconds since that changed.
    since: f32,
}

impl Default for Power {
    fn default() -> Self {
        Power { on: false, since: 99.0 }
    }
}

impl Power {
    /// Moves on; true while there is something to see of the change.
    pub fn step(&mut self, on: bool, secs: f32) -> bool {
        if on != self.on {
            // Turned round halfway, it goes on from where it is.
            let left = if self.on { (self.since / COMES).min(1.0) } else { 1.0 - (self.since / GOES).min(1.0) };
            *self = Power { on, since: if on { left * COMES } else { (1.0 - left) * GOES } };
            return true;
        }
        let moved = self.since < if on { COMES } else { GOES };
        self.since = (self.since + secs).min(99.0);
        moved
    }

    /// Nothing at all of it is there.
    pub fn away(&self) -> bool {
        !self.on && self.since >= GOES
    }
}

fn smooth(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Where a part goes: its middle and its top or bottom, as shares of the picture.
#[derive(Clone, Copy)]
enum Edge {
    Top(f32),
    Bottom(f32),
    Middle(f32),
}

struct Paper {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
    /// How much taller the picture is at its sides than in its middle.
    bend: f32,
    /// How far all of it hangs above its place, in pixels.
    shift: f32,
    /// How much of everything there is.
    level: f32,
    /// The line that switches the parts on as it passes, from the top; past the bottom once all are.
    line: f32,
}

/// A colour with its share, all but the share multiplied by it.
type Mix = [u32; 4];

fn mix(a: &[u8], b: &[u8], f: u32) -> Mix {
    let (wa, wb) = (u32::from(a[3]) * (256 - f), u32::from(b[3]) * f);
    [u32::from(a[0]) * wa + u32::from(b[0]) * wb, u32::from(a[1]) * wa + u32::from(b[1]) * wb, u32::from(a[2]) * wa + u32::from(b[2]) * wb, wa + wb]
}

impl Paper {
    fn grown(&self, x: usize) -> f32 {
        let u = (x as f32 - self.w as f32 / 2.0) / (self.w as f32 / 2.0);
        1.0 + self.bend * u * u
    }

    /// Lays a picture on, `to` as large, bent as the visor is there. `level` is how much of it there is.
    fn lay(&mut self, p: &Picture, (left, top): (i32, f32), to: (f32, f32), level: f32) {
        // Made much smaller, points would be left out.
        if to.0 < p.w as f32 * 0.6 {
            return self.lay(&draw::live::shrunk(p, 0.5), (left, top), to, level);
        }
        let mid = self.h as f32 / 2.0;
        // Come from above it brightens as the line passes, and settles.
        let after = self.line - (top + to.1 / 2.0);
        if after <= 0.0 || self.level * level <= 0.004 || p.w == 0 || p.h == 0 {
            return;
        }
        // More than 1 makes what is thin on it stand out.
        let level = self.level * level * (after / 40.0).min(1.0);
        let light = (1.0 - after / 420.0).clamp(0.0, 1.0) * 0.6;
        let k = (level * 256.0) as u32;
        let glow = (light * 256.0) as u32;
        let as_is = (to.0 - p.w as f32).abs() < 1.0;
        let (kx, ky) = (if as_is { 1.0 } else { to.0 / p.w as f32 }, to.1 / p.h as f32);
        for dx in 0..if as_is { p.w } else { to.0 as usize } {
            let x = left + dx as i32;
            if x < 0 || x >= self.w as i32 {
                continue;
            }
            let x = x as usize;
            let from = (((dx as f32 + 0.5) / kx - 0.5).max(0.0) * 256.0) as usize;
            let (sx, fx) = ((from >> 8).min(p.w - 1), if as_is { 0 } else { (from & 255) as u32 });
            let beside = if sx + 1 < p.w { 4 } else { 0 };
            let grown = self.grown(x);
            let y0 = (mid + (top - mid) * grown - self.shift).ceil().max(0.0);
            let y1 = (mid + (top + to.1 - mid) * grown - self.shift).ceil().min(self.h as f32);
            let step = (65536.0 / (grown * ky)) as i64;
            let mut at = (((y0 + self.shift - mid) / grown + mid - top) / ky * 65536.0 - 32768.0) as i64;
            let last = p.h - 1;
            for y in y0 as usize..y1.max(0.0) as usize {
                let row = (at >> 16).clamp(0, last as i64) as usize;
                let f = ((at & 0xffff) >> 8) as u32;
                at += step;
                let a = (row * p.w + sx) * 4;
                let b = if row < last { a + p.w * 4 } else { a };
                let mut c = mix(&p.rgba[a..a + 4], &p.rgba[b..b + 4], f);
                if fx > 0 && beside > 0 {
                    let d = mix(&p.rgba[a + 4..a + 8], &p.rgba[b + 4..b + 8], f);
                    (0..4).for_each(|i| c[i] = (c[i] >> 8) * (256 - fx) + (d[i] >> 8) * fx);
                }
                if c[3] < 256 {
                    continue;
                }
                let alpha = ((c[3] >> 8) * k >> 8).min(255);
                if alpha == 0 {
                    continue;
                }
                let to = &mut self.rgba[(y * self.w + x) * 4..][..4];
                let under = u32::from(to[3]);
                let all = alpha + (under * (255 - alpha) + 127) / 255;
                for i in 0..3 {
                    let v = (c[i] / c[3]).min(255);
                    let v = v + ((255 - v) * glow >> 8);
                    to[i] = if under == 0 { v as u8 } else { ((v * alpha * 255 + u32::from(to[i]) * under * (255 - alpha)) / (all * 255)).min(255) as u8 };
                }
                to[3] = all as u8;
            }
        }
    }

    /// `k` is how much larger or smaller than it was drawn. Says where it went: left, top, width, height.
    fn put(&mut self, p: &Picture, at: (f32, Edge), k: f32, level: f32) -> [f32; 4] {
        let [left, top, w, h] = self.place(p, at, k);
        self.lay(p, (left as i32, top), (w, h), level);
        [left, top, w, h]
    }

    /// Where it would go.
    fn place(&self, p: &Picture, (x, y): (f32, Edge), k: f32) -> [f32; 4] {
        let (w, h) = (p.w as f32 * k, p.h as f32 * k);
        let left = x * self.w as f32 - w / 2.0;
        let top = match y {
            Edge::Top(v) => v * self.h as f32,
            Edge::Bottom(v) => v * self.h as f32 - h,
            Edge::Middle(v) => v * self.h as f32 - h / 2.0,
        };
        // Never moved out of sight.
        let left = (left as i32).clamp(0, (self.w as f32 - w).max(0.0) as i32);
        let top = top.clamp(0.0, (self.h as f32 - h).max(0.0));
        [left as f32, top, w, h]
    }

    /// Frost and haze lie over all of it.
    fn cover(&mut self, p: &Picture) {
        for y in 0..self.h {
            for x in 0..self.w {
                let c = &p.rgba[((y * p.h / self.h) * p.w + x * p.w / self.w) * 4..][..4];
                let a = (f32::from(c[3]) * self.level) as u32;
                let to = &mut self.rgba[(y * self.w + x) * 4..][..4];
                if a > u32::from(to[3]) {
                    to.copy_from_slice(&[c[0], c[1], c[2], a as u8]);
                }
            }
        }
    }
}

/// Lays the parts out: each where it stands by itself, and from there by as much as you moved it.
struct Table<'a> {
    paper: Paper,
    set: &'a Set,
    per: f32,
    /// How much larger or smaller than drawn everything is.
    k: f32,
    /// The part being moved, and where all of it is.
    marked: Option<usize>,
    around: Option<[f32; 4]>,
    /// The parts you look at, and where every part went.
    looked: &'a Looked,
    places: Places,
    /// What has grown comes last, over the others: the part, where it goes, how large and by how much it has grown.
    last: Vec<(&'a Picture, (f32, Edge), f32, usize)>,
}

impl<'a> Table<'a> {
    /// Several below each other from the top, or above each other from the bottom.
    fn stack(&mut self, x: f32, from: Edge, all: &[(usize, Option<&'a Picture>)]) {
        let [aside, ends] = self.set.near.map(|v| 1.0 - v);
        let inward = |v: f32, k: f32| 0.5 + (v - 0.5) * k;
        let (x, mut at) = (inward(x, aside), match from {
            Edge::Top(v) => Edge::Top(inward(v, ends)),
            Edge::Bottom(v) => Edge::Bottom(inward(v, ends)),
            Edge::Middle(v) => Edge::Middle(inward(v, ends)),
        });
        let (w, h) = (self.paper.w as f32, self.paper.h as f32);
        for (n, p) in all.iter().filter_map(|(n, p)| p.map(|p| (*n, p))) {
            let spot = self.set.spots[n];
            if !spot.on && self.marked != Some(n) {
                continue;
            }
            let g = self.looked.grown[n];
            let plain = self.k * spot.size;
            let k = plain * (1.0 + (self.looked.times - 1.0) * g);
            let up = spot.up * self.per / h;
            let to = match at {
                Edge::Top(v) => Edge::Top(v - up),
                Edge::Bottom(v) => Edge::Bottom(v - up),
                Edge::Middle(v) => Edge::Middle(v - up),
            };
            let mut x = x + spot.across * self.per / w;
            if g > 0.0 && (x - 0.5).abs() > 0.08 {
                // It grows inwards from its outer edge, and comes in a little: out there a lens is at its worst.
                let by = p.w as f32 * (k - plain) / 2.0 / w + self.looked.inward * g * self.per / w;
                x += by.min((x - 0.5).abs()) * (0.5 - x).signum();
            }
            let r = if g > 0.0 {
                self.last.push((p, (x, to), k, n));
                self.paper.place(p, (x, to), k)
            } else {
                // One that is switched off is still to be seen while you are at it.
                self.paper.put(p, (x, to), k, if spot.on { self.others(n) } else { 0.35 })
            };
            // Its empty margins are nothing to look at.
            let f = filled(p);
            let to_see = [r[0] + r[2] * f[0], r[1] + r[3] * f[1], r[2] * (f[2] - f[0]), r[3] * (f[3] - f[1])];
            self.places[n] = Some(self.places[n].map_or(to_see, |a| joined(a, to_see)));
            if self.marked == Some(n) {
                self.around = Some(self.around.map_or(r, |a| joined(a, r)));
            }
            let step = (p.h as f32 * k + 16.0) / h;
            at = match at {
                Edge::Top(v) => Edge::Top(v + step),
                Edge::Bottom(v) => Edge::Bottom(v - step),
                other => other,
            };
        }
    }

    /// How much there is of a part while you look at another one. What warns you stays as it is.
    fn others(&self, n: usize) -> f32 {
        let most = self.looked.grown.iter().copied().fold(0.0f32, f32::max);
        if n == WARNINGS || n == CALL { 1.0 } else { 1.0 - 0.4 * most * self.looked.clear }
    }

    /// Now what you look at, on a plate that keeps the world behind it out.
    fn grown(&mut self) {
        let clear = self.looked.clear;
        for n in 0..SPOTS.len() {
            let g = self.looked.grown[n];
            let Some([x, y, w, h]) = self.places[n].filter(|_| g > 0.0 && clear > 0.0) else { continue };
            // Drawn small: it is only a soft shade.
            let (x, y, w, h) = (x - 34.0, y - 26.0, w + 68.0, h + 52.0);
            let plate = looks::plate((w / 4.0) as usize, (h / 4.0) as usize);
            self.paper.lay(&plate, (x as i32, y), (w.floor(), h.floor()), g * clear);
        }
        for (p, at, k, n) in std::mem::take(&mut self.last) {
            self.paper.put(p, at, k, 1.0 + 0.7 * clear * self.looked.grown[n]);
        }
    }
}

/// What of a picture there is to see: its left, top, right and bottom, as shares of it.
fn filled(p: &Picture) -> [f32; 4] {
    const STEP: usize = 4;
    let (mut left, mut top, mut right, mut bottom) = (p.w, p.h, 0, 0);
    for y in (0..p.h).step_by(STEP) {
        for x in (0..p.w).step_by(STEP) {
            if p.rgba[(y * p.w + x) * 4 + 3] > 24 {
                (left, right) = (left.min(x), right.max(x + STEP));
                (top, bottom) = (top.min(y), bottom.max(y + STEP));
            }
        }
    }
    if right == 0 {
        return [0.0, 0.0, 1.0, 1.0];
    }
    [left as f32 / p.w as f32, top as f32 / p.h as f32, (right as f32 / p.w as f32).min(1.0), (bottom as f32 / p.h as f32).min(1.0)]
}

/// The rectangle round two: left, top, width, height.
fn joined(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let (left, top) = (a[0].min(b[0]), a[1].min(b[1]));
    [left, top, (a[0] + a[2]).max(b[0] + b[2]) - left, (a[1] + a[3]).max(b[1] + b[3]) - top]
}

/// What is being moved, and the words that say how.
#[derive(Clone)]
pub struct Moving {
    pub spot: Option<usize>,
    pub words: std::sync::Arc<Picture>,
    pub accent: [u8; 3],
}

/// A dot to look at: where it stands in degrees, and how much of its time is left.
pub type Dot = ([f32; 2], f32);

/// The whole visor. `bend` is how much the picture itself is bent; `drawn` is the size its parts were drawn for.
pub fn compose(b: &Boxes, set: &Set, power: Power, bend: f32, moving: Option<&Moving>, drawn: f32) -> Option<Picture> {
    laid_out(b, set, power, bend, moving, drawn, &Looked::default(), None).map(|p| p.0)
}

/// The same with what you look at, and where each part went.
#[allow(clippy::too_many_arguments)]
pub fn laid_out(b: &Boxes, set: &Set, power: Power, bend: f32, moving: Option<&Moving>, drawn: f32, looked: &Looked, dot: Option<Dot>) -> Option<(Picture, Places)> {
    if power.away() {
        return None;
    }
    let t = power.since;
    let (w, h, per) = set.points();
    let high = h as f32;
    // It comes down over your eyes with the helmet, and lifts off with it.
    let (shift, level) = if power.on { (1.0 - smooth(t / 0.4), smooth(t / 0.25)) } else { (smooth(t / GOES) * 0.55, 1.0 - smooth(t / GOES)) };
    let line = if power.on { (t - 0.45) / 0.75 * 1.5 * high } else { f32::MAX };
    let mut paper = Paper { w, h, rgba: vec![0; w * h * 4], bend, shift: shift * 0.42 * high, level, line: f32::MAX };
    if let Some(mist) = &b.extras[extra::MIST] {
        paper.cover(mist);
    }
    let k = set.size / drawn * per / PER;
    let marked = moving.and_then(|m| m.spot);
    if set.rim {
        // Its lines run out from the middle to both sides. They have the visor's shape already.
        let bend = std::mem::take(&mut paper.bend);
        let open = if power.on { smooth((t - 0.1) / 0.5) } else { 1.0 };
        for (p, low) in b.rim.iter().flat_map(|r| [(&r.top, false), (&r.bottom, true)]) {
            // Drawn for another shape while you are changing it: stretched until the new ones are there.
            let to = (w as f32, high / 2.0);
            let at = (0, if low { high / 2.0 } else { 0.0 });
            if open >= 1.0 {
                paper.lay(p, at, to, 1.0);
            } else {
                paper.lay(&looks::opened(p, open), at, to, 1.0);
            }
        }
        paper.bend = bend;
    }
    let x = |n: usize| b.extras[n].as_deref();
    let talk = b.talk.as_ref().map(|t| draw::live::fit(t, (w as f32 * 0.27 / k.max(0.1)) as usize));
    let mut table = Table { paper, set, per, k, marked, around: None, looked, places: Places::default(), last: Vec::new() };
    if set.rim {
        table.stack(0.5, Edge::Top(0.010), &[(COMPASS, b.heading.as_deref())]);
    }
    table.paper.line = line;
    table.stack(0.5, Edge::Top(0.085), &[(WARNINGS, x(extra::LAMPS)), (WARNINGS, b.alert.as_deref()), (WARNINGS, x(extra::NAME)), (WARNINGS, x(extra::ARCS))]);
    table.stack(0.165, Edge::Top(0.15), &[(CARDS, x(extra::CARDS))]);
    table.stack(0.835, Edge::Top(0.15), &[(TALK, talk.as_deref()), (TALK, x(extra::SIDE))]);
    table.stack(0.17, Edge::Bottom(0.90), &[(LEFT, b.parts[draw::LEFT].as_deref()), (CRAFT, b.live[0].as_deref())]);
    table.stack(0.83, Edge::Bottom(0.90), &[(RIGHT, b.parts[draw::RIGHT].as_deref()), (HEIGHT, b.live[1].as_deref())]);
    table.stack(0.5, Edge::Bottom(0.955), &[(MIDDLE, b.parts[draw::MIDDLE].as_deref()), (MIDDLE, b.parts[draw::MORE].as_deref()), (MIDDLE, b.keys.as_deref())]);
    // What belongs to your aim stays in the middle.
    for (n, y) in [(extra::SCALES, 0.46), (extra::AIM, 0.5)] {
        if let Some(p) = x(n) {
            table.paper.put(p, (0.5, Edge::Middle(y)), k, 1.0);
        }
    }
    if let Some(p) = x(extra::TAPE) {
        table.paper.put(p, (0.5 - 0.47 * (1.0 - set.near[0]), Edge::Middle(0.5)), k, 1.0);
    }
    if moving.is_none() || marked == Some(CALL) {
        table.stack(0.5, Edge::Middle(0.33), &[(CALL, b.live[2].as_deref())]);
    }
    table.grown();
    let (around, places) = (table.around, table.places);
    let mut paper = table.paper;
    if power.on && t < COMES {
        paper.line = f32::MAX;
        if let Some(sweep) = b.rim.as_deref().map(|r| &r.sweep).filter(|_| (0.0..high).contains(&line)) {
            let wide = w as f32 * 0.9;
            paper.lay(sweep, ((w as f32 * 0.05) as i32, line - 23.0), (wide, 46.0), 1.0 - t / COMES * 0.5);
        }
        if let Some(r) = b.rim.as_ref().filter(|_| moving.is_none()) {
            paper.put(&r.word, (0.5, Edge::Middle(0.42)), 1.0, smooth((t - 0.35) / 0.2) * (1.0 - smooth((t - 1.05) / 0.4)));
        }
    }
    if let Some(m) = moving {
        paper.line = f32::MAX;
        if let Some([x, y, wide, tall]) = around {
            let (x, y, wide, tall) = (x - 12.0, y - 12.0, wide + 24.0, tall + 24.0);
            paper.lay(&looks::frame(wide as usize, tall as usize, m.accent), (x as i32, y), (wide.floor(), tall.floor()), 1.0);
        }
        paper.put(&m.words, (0.5, Edge::Middle(0.47)), per / PER, 1.0);
    }
    let marks = looked.ring.map(|at| (at, looks::ring([255, 255, 255], 1.0))).into_iter().chain(dot.map(|(at, left)| (point_at(set, at), looks::target(left))));
    for ([x, y], p) in marks {
        paper.line = f32::MAX;
        paper.put(&p, (x / w as f32, Edge::Middle(y / high)), per / PER, 1.0);
    }
    Some((Picture { w, h, rgba: paper.rgba }, places))
}

/// Where SteamVR gets the visor from your head: it goes around you at one distance, tipped about your eyes. Three rows
/// of a turn and a shift.
pub fn around(v: &Set) -> [f32; 12] {
    let (s, c) = (-v.up.to_radians()).sin_cos();
    let (t, k) = (-v.side.to_radians()).sin_cos();
    // First tipped, then turned to the side; the middle of it lies that far along where it looks.
    let (x, z) = (t * c, k * c);
    [k, -t * s, x, -x * v.far, 0.0, c, s, -s * v.far, -t, -k * s, z, -z * v.far]
}

/// In which direction you see a point of the picture: degrees to the right and up.
pub fn seen_at(set: &Set, [x, y]: [f32; 2]) -> [f32; 2] {
    let (w, h, _) = set.points();
    let (wide, curve) = size(set);
    let (along, up) = ((x / w as f32 - 0.5) * wide, (0.5 - y / h as f32) * wide * h as f32 / w as f32);
    // Bent round an axis that stands as far off as its radius.
    let (across, near) = if curve > 0.001 {
        let r = wide / (std::f32::consts::TAU * curve);
        ((along / r).sin() * r, r * (1.0 - (along / r).cos()))
    } else {
        (along, 0.0)
    };
    let m = around(set);
    super::gaze::angles(std::array::from_fn(|n| m[n * 4] * across + m[n * 4 + 1] * up + m[n * 4 + 2] * near + m[n * 4 + 3]))
}

/// Which point of the picture you see in that direction. It may lie outside.
pub fn point_at(set: &Set, at: [f32; 2]) -> [f32; 2] {
    let (w, h, per) = set.points();
    let mut p = [w as f32 / 2.0, h as f32 / 2.0];
    // Each step goes most of the way that is left.
    for _ in 0..24 {
        let now = seen_at(set, p);
        p = [p[0] + (at[0] - now[0]) * per * 0.8, p[1] - (at[1] - now[1]) * per * 0.8];
        p = [p[0].clamp(-(w as f32), 2.0 * w as f32), p[1].clamp(-(h as f32), 2.0 * h as f32)];
    }
    p
}

/// How large it is and how round, that far away: its width, and SteamVR's measure of the curve.
pub fn size(set: &Set) -> (f32, f32) {
    let distance = set.far;
    let angle = set.wide.clamp(40.0, 150.0).to_radians();
    let c = set.curve.clamp(0.0, 1.0);
    let flat = 2.0 * distance * (angle.min(2.4) / 2.0).tan();
    let width = angle * distance * c + flat * (1.0 - c);
    // Its radius is the distance at full curve, and grows from there.
    (width, (width * c / (std::f32::consts::TAU * distance)).min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: usize, h: usize) -> Picture {
        Picture { w, h, rgba: [200, 100, 50, 255].repeat(w * h) }
    }

    fn there(on: bool, since: f32) -> Power {
        Power { on, since }
    }

    #[test]
    fn it_comes_with_the_helmet_and_goes_with_it() {
        let mut p = Power::default();
        assert!(p.away() && !p.step(false, 0.03));
        assert!(p.step(true, 0.03) && !p.away());
        (0..60).for_each(|_| { p.step(true, 0.03); });
        assert!(!p.step(true, 0.03), "at rest");
        assert!(p.step(false, 0.03));
        (0..30).for_each(|_| { p.step(false, 0.03); });
        assert!(p.away() && !p.step(false, 0.03));
        // Off and on again at once: it goes on from where it was.
        p.step(true, 0.0);
        p.step(true, 0.75);
        p.step(false, 0.0);
        assert!((p.since - GOES / 2.0).abs() < 0.01, "{}", p.since);
    }

    #[test]
    fn its_middle_stays_free_and_the_sides_are_taller() {
        let mut b = Boxes::default();
        b.parts = [Some(solid(600, 120).into()), Some(solid(500, 200).into()), Some(solid(500, 200).into()), None];
        b.live[0] = Some(solid(300, 150).into());
        let p = compose(&b, &Set { rim: false, ..Set::default() }, there(true, 9.0), 0.2, None, 1.0).unwrap();
        let (w, h) = (p.w, p.h);
        let at = |x: usize, y: usize| p.rgba[(y * w + x) * 4 + 3];
        for y in h / 4..h * 3 / 4 {
            assert!((w * 3 / 8..w * 5 / 8).all(|x| at(x, y) == 0), "something in the middle of the view");
        }
        let tall = |x: usize| (0..h).filter(|y| at(x, *y) > 0).count();
        // The left hand: its outer edge is taller than its inner one, both parts of it.
        assert!(tall(w * 17 / 100 - 140) > tall(w * 17 / 100 + 140) + 6, "{} {}", tall(w * 17 / 100 - 140), tall(w * 17 / 100 + 140));
        assert_eq!(&p.rgba[((h * 85 / 100) * w + w * 17 / 100) * 4..][..4], &[200, 100, 50, 255], "colours stay");
    }

    #[test]
    fn lifting_off_it_thins_and_rises() {
        let mut b = Boxes::default();
        b.parts[0] = Some(solid(600, 120).into());
        let (w, h, _) = Set::default().points();
        let look = |power| compose(&b, &Set { rim: false, ..Set::default() }, power, 0.0, None, 1.0).map(|p| {
            let rows: Vec<usize> = (0..h).filter(|y| p.rgba[(y * w + w / 2) * 4 + 3] > 0).collect();
            (rows.first().copied().unwrap_or(h), p.rgba.chunks(4).map(|c| c[3]).max().unwrap())
        });
        let (full, half) = (look(there(true, 9.0)).unwrap(), look(there(false, GOES / 2.0)).unwrap());
        assert!(half.0 + 40 < full.0 && half.1 < full.1 - 60, "{full:?} {half:?}");
        assert!(look(there(false, GOES)).is_none());
        assert_eq!(look(there(true, 0.3)).unwrap().1, 0, "not before the line has passed");
    }

    #[test]
    fn a_point_and_the_direction_you_see_it_in_go_together() {
        for (wide, curve, side, up) in [(95.0, 0.8, 0.0, 0.0), (70.0, 1.0, 0.0, -7.0), (120.0, 0.5, 6.0, 4.0), (90.0, 0.0, -5.0, 0.0), (140.0, 1.0, 0.0, 0.0)] {
            let set = Set { wide, curve, side, up, tall: 60.0, far: 1.5, ..Set::default() };
            let (w, h, _) = set.points();
            let (w, h) = (w as f32, h as f32);
            let mid = seen_at(&set, [w / 2.0, h / 2.0]);
            assert!((mid[0] - side).abs() < 0.01 && (mid[1] - up).abs() < 0.01, "{mid:?}");
            for (x, y) in [(0.05, 0.1), (0.2, 0.9), (0.5, 0.3), (0.83, 0.85), (0.97, 0.5)] {
                let p = [x * w, y * h];
                let back = point_at(&set, seen_at(&set, p));
                assert!((back[0] - p[0]).hypot(back[1] - p[1]) < 3.0, "{wide} {curve}: {p:?} {back:?}");
            }
        }
        // At full curve the sides stand at half its width.
        let set = Set { curve: 1.0, ..Set::default() };
        let (w, h, _) = set.points();
        let a = seen_at(&set, [w as f32, h as f32 / 2.0]);
        assert!((a[0] - 47.5).abs() < 0.1 && a[1].abs() < 0.01, "{a:?}");
        assert!(seen_at(&set, [w as f32 / 2.0, 0.0])[1] > 20.0, "the top is up");
    }

    #[test]
    fn what_you_look_at_is_larger_nearer_and_on_top() {
        let mut b = Boxes::default();
        let of = |c: [u8; 3]| Picture { w: 400, h: 100, rgba: [c[0], c[1], c[2], 200].repeat(400 * 100) };
        let (blue, red) = ([10, 20, 250], [250, 20, 10]);
        b.parts = [None, Some(of(blue).into()), Some(of(red).into()), None];
        let set = Set { rim: false, ..Set::default() };
        let show = |l: &Looked| laid_out(&b, &set, there(true, 9.0), 0.0, None, 1.0, l, None).unwrap();
        let (before, places) = show(&Looked::default());
        let (l0, r0) = (found(&before, blue), found(&before, red));
        assert!((places[RIGHT].unwrap()[0] - r0[0] as f32).abs() < 1.5 && places[CARDS].is_none());
        let mut looked = Looked { times: 1.5, inward: 5.0, clear: 0.5, ..Looked::default() };
        looked.grown[RIGHT] = 1.0;
        let (p, places) = show(&looked);
        let (l, r) = (found(&p, blue), found(&p, red));
        assert_eq!(l, l0, "the other one keeps its place");
        assert_eq!((r[2] - r[0], r[3] - r[1]), (600, 150));
        assert!((r0[2] as f32 - r[2] as f32 - 120.0).abs() < 3.0 && r[3] == r0[3], "five degrees in from the edge: {r0:?} {r:?}");
        assert!((places[RIGHT].unwrap()[2] - 600.0).abs() < 1.0);
        let at = |p: &Picture, r: [usize; 4]| p.rgba[((r[1] + r[3]) / 2 * p.w + (r[0] + r[2]) / 2) * 4 + 3];
        assert!(at(&p, r) > at(&before, r0) + 30 && at(&p, l) < at(&before, l0), "{} {} {} {}", at(&p, r), at(&before, r0), at(&p, l), at(&before, l0));
        // Only what there is to see of a picture counts: this one has wide margins.
        let mut wide = of(red);
        (0..wide.h).for_each(|y| (0..100).chain(300..400).for_each(|x| wide.rgba[(y * 400 + x) * 4 + 3] = 0));
        assert_eq!(filled(&wide), [0.25, 0.0, 0.75, 1.0]);
        assert_eq!(filled(&Picture { w: 8, h: 8, rgba: vec![0; 256] }), [0.0, 0.0, 1.0, 1.0]);
        // On its way there it is between the two.
        looked.grown[RIGHT] = 0.5;
        let half = found(&show(&looked).0, red);
        assert!(half[2] - half[0] == 500 && half[0] < r0[0] && half[0] > r[0]);
        // The ring and the dots.
        let ring = Looked { ring: Some([700.0, 500.0]), ..Looked::default() };
        let p = laid_out(&b, &set, there(true, 9.0), 0.0, None, 1.0, &ring, Some(([0.0, 0.0], 1.0))).unwrap().0;
        assert!((680..720).any(|x| p.rgba[(500 * p.w + x) * 4 + 3] > 100) && p.rgba[(p.h / 2 * p.w + p.w / 2) * 4 + 3] > 200);
    }

    #[test]
    fn a_full_curve_keeps_every_part_equally_far() {
        let (w, c) = size(&Set { wide: 90.0, curve: 1.0, far: 1.2, ..Set::default() });
        // Valve: curvature = width / (2 pi radius).
        assert!((w / (std::f32::consts::TAU * c) - 1.2).abs() < 0.001 && (w - 1.2 * std::f32::consts::FRAC_PI_2).abs() < 0.001);
        assert_eq!(size(&Set { curve: 0.0, ..Set::default() }).1, 0.0);
    }

    /// Where a colour is: left, top, right, bottom.
    fn found(p: &Picture, c: [u8; 3]) -> [usize; 4] {
        let all: Vec<_> = (0..p.w * p.h).filter(|n| p.rgba[n * 4 + 3] > 100 && (0..3).all(|i| p.rgba[n * 4 + i].abs_diff(c[i]) < 12)).map(|n| (n % p.w, n / p.w)).collect();
        [all.iter().map(|p| p.0).min().unwrap(), all.iter().map(|p| p.1).min().unwrap(), all.iter().map(|p| p.0).max().unwrap() + 1, all.iter().map(|p| p.1).max().unwrap() + 1]
    }

    #[test]
    fn each_part_moves_and_grows_by_itself() {
        let mut b = Boxes::default();
        let (blue, red) = ([10, 20, 250], [250, 20, 10]);
        let of = |c: [u8; 3]| Picture { w: 400, h: 100, rgba: [c[0], c[1], c[2], 255].repeat(400 * 100) };
        b.parts = [None, Some(of(blue).into()), Some(of(red).into()), None];
        let flat = Set { rim: false, ..Set::default() };
        let show = |set: &Set| compose(&b, set, there(true, 9.0), 0.0, None, 1.0).unwrap();
        let before = show(&flat);
        let (l0, r0) = (found(&before, blue), found(&before, red));
        assert_eq!((l0[2] - l0[0], l0[3] - l0[1]), (400, 100));
        // Ten degrees in, five up, half as large again: the other one stays.
        let mut set = flat;
        set.spots[RIGHT] = Spot { across: -10.0, up: 5.0, size: 1.5, on: true };
        let p = show(&set);
        let (l, r) = (found(&p, blue), found(&p, red));
        assert_eq!(l, l0);
        let mid = |r: [usize; 4]| (r[0] + r[2]) as f32 / 2.0;
        assert!((mid(r0) - mid(r) - 240.0).abs() < 2.0, "{r0:?} {r:?}");
        assert!((r0[3] as f32 - r[3] as f32 - 120.0).abs() < 2.0 && r[2] - r[0] == 600 && (149..=151).contains(&(r[3] - r[1])), "{r:?}");
        // Left out it is gone, and the other one stays.
        set.spots[RIGHT].on = false;
        let p = show(&set);
        assert!(p.rgba.chunks(4).all(|c| c[3] == 0 || c[0] < 100) && found(&p, blue) == l0);
        // Everything in from the sides, in size as it was.
        let p = show(&Set { near: [0.4, 0.0], ..flat });
        let l = found(&p, blue);
        assert!(l[0] > l0[0] + 200 && l[2] - l[0] == 400 && l[1] == l0[1], "{l:?}");
    }

    #[test]
    fn a_wider_visor_leaves_things_as_large_as_they_were() {
        let mut b = Boxes::default();
        b.parts[0] = Some(solid(600, 120).into());
        for wide in [60.0, 95.0, 130.0] {
            for tall in [30.0, 54.0, 90.0] {
                let set = Set { rim: false, wide, tall, ..Set::default() };
                let (w, h, per) = set.points();
                assert!(w % 2 == 0 && h % 2 == 0 && w * h < 3_700_000);
                let p = compose(&b, &set, there(true, 9.0), 0.0, None, 1.0).unwrap();
                let r = found(&p, [200, 100, 50]);
                assert!(((r[2] - r[0]) as f32 / per - 25.0).abs() < 0.2, "{wide} {tall} {r:?}");
            }
        }
        // Drawn for half as large and shown so, nothing is stretched.
        let p = compose(&b, &Set { rim: false, size: 0.5, ..Set::default() }, there(true, 9.0), 0.0, None, 0.5).unwrap();
        assert_eq!(found(&p, [200, 100, 50])[2] - found(&p, [200, 100, 50])[0], 600);
    }

    #[test]
    fn a_thin_layer_over_a_bright_line_leaves_its_colour() {
        let mut b = Boxes::default();
        let line = Picture { w: 400, h: 100, rgba: [255, 176, 40, 255].repeat(400 * 100) };
        for a in 1..=255u8 {
            let mut paper = Paper { w: 40, h: 40, rgba: [255, 176, 40, a].repeat(1600), bend: 0.0, shift: 0.0, level: 1.0, line: f32::MAX };
            paper.lay(&Picture { w: 20, h: 20, rgba: [255, 176, 40, 26].repeat(400) }, (10, 10.0), (20.0, 20.0), 1.0);
            let c = &paper.rgba[(20 * 40 + 20) * 4..][..4];
            assert!(c[0] > 250 && c[1].abs_diff(176) < 8, "{a}: {c:?}");
        }
        b.parts[1] = Some(line.into());
        assert!(compose(&b, &Set::default(), there(true, 9.0), 0.1, None, 1.0).is_some());
    }

    #[test]
    fn while_it_is_moved_a_part_has_its_frame_and_the_words() {
        let mut b = Boxes::default();
        b.parts[1] = Some(solid(400, 100).into());
        let set = Set { rim: false, ..Set::default() };
        let words = std::sync::Arc::new(solid(300, 80));
        let m = Moving { spot: Some(LEFT), words, accent: [0, 250, 0] };
        let p = compose(&b, &set, there(true, 9.0), 0.0, Some(&m), 1.0).unwrap();
        assert!(p.rgba.chunks(4).any(|c| c[3] > 200 && c[..3].iter().all(|v| *v > 215)), "white corners");
        assert_eq!(p.rgba[((p.h * 47 / 100) * p.w + p.w / 2) * 4..][..4], [200, 100, 50, 255], "the words in the middle");
    }
}
