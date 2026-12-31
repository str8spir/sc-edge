//! The rails: one slim list down each edge, the left hand's buttons on the left and the right hand's on the
//! right. Each button keeps its own line, so a layer changes the words and not the places. No boxes: a
//! soft smoke behind the words, thinning out towards the middle, which stays free but for the mode's line.

use super::compact::{fit, hold_arrow};
use super::ring::say;
use super::*;
use crate::hud::{Mark, Tab};

/// One line of a rail.
const PITCH: f32 = 22.0;
/// A little air between the shoulders, the four and the rest.
const AIR: f32 = 3.0;
const LINES: usize = 8;
/// Where the smoke thins out above the first line.
const TOP: f32 = 8.0;
const FOOT: f32 = 3.0;
const TALL: f32 = TOP + LINES as f32 * PITCH + 2.0 * AIR + FOOT;
/// The spine's place at the bottom, and how far it leans inwards for each unit up.
const SPINE: f32 = 8.0;
const LEAN: f32 = 0.10;
/// From the spine to the signs, and the room each sign has.
const SIGNS: f32 = 18.0;
const SIGN: f32 = 36.0;
/// How dark the smoke is, and how far it takes to thin out.
const SMOKE: f32 = 174.0;
const THIN: f32 = 96.0;
/// No rail comes further in than this: the middle is the ship's.
const MOST: f32 = 520.0;
const LABEL: f32 = 14.5;
const SMALL: f32 = 12.0;
const MODE: f32 = 26.0;
pub(super) const ALERT: f32 = 36.0;
/// The free middle for the alerts, on any screen.
pub(super) const ROOM: f32 = 1000.0;
const GREEN: [u8; 3] = [70, 230, 130];

/// The lines of each side, from the top.
const PLACES: [[&str; LINES]; 2] = [["l2", "l1", "up", "left", "right", "down", "l3", "create"], ["r2", "r1", "triangle", "square", "circle", "cross", "r3", "mute"]];
/// Those with no line of their own stand further in, in this order.
const FURTHER: [&str; 15] = ["back-left", "back-right", "fn-left", "fn-right", "touchpad", "options", "ps", "ls-up", "ls-down", "ls-left", "ls-right", "rs-up", "rs-down", "rs-left", "rs-right"];
const LEFT_HAND: [&str; 14] = ["l1", "l2", "l3", "create", "up", "down", "left", "right", "fn-left", "back-left", "ls-up", "ls-down", "ls-left", "ls-right"];

/// What one button, or a few together, can do.
pub(super) struct Row {
    /// All its buttons, and those still to be pressed.
    pub(super) buttons: u32,
    pub(super) set: u32,
    pub(super) either: bool,
    /// It goes with the layer button that is held.
    pub(super) lead: bool,
    pub(super) parts: Vec<Part>,
    /// Which part is the way into a layer.
    pub(super) layer: Option<usize>,
    pub(super) mark: Option<Mark>,
    /// The part being pressed.
    pub(super) lit: Option<usize>,
    pub(super) call: Option<[u8; 3]>,
    /// A click on the thing in your hand.
    item: bool,
    known: bool,
}

/// What stands after a sign, outwards from it.
pub(super) enum Piece {
    Arrow([u8; 3]),
    Twice([u8; 3]),
    Word { text: String, size: f32, strong: bool, colour: [u8; 3] },
    Light(Mark, [u8; 3]),
    Gap(f32),
}

impl Piece {
    pub(super) fn wide(&self, fonts: &Fonts) -> f32 {
        match self {
            Piece::Arrow(_) => 11.0,
            Piece::Twice(_) => width(&fonts.bold, "2\u{d7}", 11.5),
            Piece::Word { text, size, strong, .. } => width(if *strong { &fonts.bold } else { &fonts.text }, text, *size),
            Piece::Light(m, _) => if m.assumed { 21.0 } else { 12.0 },
            Piece::Gap(w) => *w,
        }
    }

    pub(super) fn put(&self, cv: &mut Canvas, fonts: &Fonts, x: f32, mid: f32) {
        match self {
            Piece::Arrow(c) => hold_arrow(cv, x + 5.5, mid, *c),
            Piece::Twice(c) => {
                cv.text(&fonts.bold, x, mid + 4.0, "2\u{d7}", 11.5, *c);
            }
            Piece::Word { text, size, strong, colour } => {
                cv.text(if *strong { &fonts.bold } else { &fonts.text }, x, mid + size * 0.36, text, *size, *colour);
            }
            Piece::Light(m, c) => {
                let (r, cx) = (4.4, x + 6.0);
                let dot = |cv: &mut Canvas, r: f32, c, a, line| cv.round([cx - r, mid - r, 2.0 * r, 2.0 * r], r, r, c, a, line);
                if m.on {
                    dot(cv, r + 2.6, *c, 80, None);
                    dot(cv, r, *c, 255, None);
                    dot(cv, r - 2.4, WHITE, 230, None);
                } else {
                    dot(cv, r, SOFT, 255, Some(1.4));
                }
                if m.assumed {
                    cv.text(&fonts.bold, x + 14.0, mid + 4.0, "?", 11.5, SOFT);
                }
            }
            Piece::Gap(_) => {}
        }
    }
}

impl Row {
    fn on(&self) -> Option<Mark> {
        self.mark.filter(|m| m.on)
    }

    /// With little said, only these get their words. A layer is held to see what is in it.
    fn speaks(&self, detail: Detail) -> bool {
        // A count is news too: decoys and noise left.
        detail != Detail::Quiet && !self.known || self.lead || self.lit.is_some() || self.on().is_some() || self.call.is_some() || self.item || self.parts[0].label.contains(':')
    }

    /// The words while part `lit` is pressed, no wider than `room`: what the button does first, then what
    /// else it does with its words. On either side of the screen each group reads from left to right.
    /// `aside`: it does not belong to the layer that is held.
    pub(super) fn groups(&self, fonts: &Fonts, lit: Option<usize>, accent: [u8; 3], room: f32, aside: bool) -> Vec<Vec<Piece>> {
        if !self.speaks(fonts.detail) && lit.is_none() {
            return Vec::new();
        }
        let full = fonts.detail == Detail::Full;
        let at = lit.unwrap_or(0);
        let part = &self.parts[at];
        let how = |how: &str, c| match how {
            "hold" => vec![Piece::Arrow(c), Piece::Gap(5.0)],
            "2x" => vec![Piece::Twice(c), Piece::Gap(4.0)],
            _ => Vec::new(),
        };
        // With the screen crammed the name goes before the small signs.
        let tight = room < 110.0;
        // The state and the signs of the other ways follow the name; what is left of the room is the name's.
        let mut after = Vec::new();
        if let Some(m) = self.mark.filter(|_| at == 0) {
            after.extend([Piece::Gap(7.0), Piece::Light(m, if m.assumed { GREEN } else { accent })]);
            if full && !tight {
                let (text, colour) = if m.on { ("on", WHITE) } else { ("off", SOFT) };
                after.extend([Piece::Gap(3.0), Piece::Word { text: text.into(), size: SMALL, strong: false, colour }]);
            }
        }
        // The way into a layer is always said; of the rest only the sign, unless there is to be more.
        let others = || self.parts.iter().enumerate().filter(|(n, _)| *n != at);
        let said = |n: usize| full || self.layer == Some(n);
        if lit.is_none() && !tight {
            for (_, q) in others().filter(|(n, _)| !said(*n)) {
                after.push(Piece::Gap(6.0));
                after.extend(how(q.how, SOFT).into_iter().take(1));
            }
        }
        let mut first = how(part.how, if lit.is_some() { WHITE } else { SOFT });
        let low = part.label.to_lowercase();
        let colour = if low.contains("grenade wheel") {
            fonts.look.colour("grenade", [255, 128, 40])
        } else if low.contains("med wheel") {
            fonts.look.colour("med", GREEN)
        } else if self.item {
            AMBER
        } else if aside {
            SOFT
        } else {
            WHITE
        };
        let (text, size) = say(&fonts.bold, &part.label, LABEL, 12.0, room - wide(fonts, &first) - wide(fonts, &after));
        first.push(Piece::Word { text, size, strong: true, colour });
        first.append(&mut after);
        let mut left = room - wide(fonts, &first);
        let mut all = vec![first];
        for (_, q) in others().filter(|(n, _)| said(*n)) {
            let mut group = how(q.how, SOFT);
            left -= ASIDE + wide(fonts, &group);
            if left < 40.0 {
                break;
            }
            let (text, size) = say(&fonts.text, &q.label.to_lowercase(), SMALL, 11.0, left);
            group.push(Piece::Word { text, size, strong: false, colour: ALT });
            left -= wide(fonts, &group[group.len() - 1..]);
            all.push(group);
        }
        all
    }

    fn wide(&self, fonts: &Fonts, lit: Option<usize>, room: f32) -> f32 {
        let words = self.groups(fonts, lit, WHITE, room, false);
        signs_wide(self.set).max(SIGN) + words.iter().map(|g| ASIDE + wide(fonts, g)).sum::<f32>()
    }
}

/// Between a sign and its words, and between the groups of words.
const ASIDE: f32 = 9.0;

pub(super) fn wide(fonts: &Fonts, pieces: &[Piece]) -> f32 {
    pieces.iter().map(|p| p.wide(fonts)).sum()
}

// ---- the signs, small ----

const BETWEEN: f32 = 14.0;

fn sign_wide(i: usize) -> f32 {
    match NAMES[i].0 {
        "cross" | "circle" | "square" | "triangle" | "up" | "down" | "left" | "right" => 21.0,
        _ => 33.0,
    }
}

pub(super) fn signs_wide(set: u32) -> f32 {
    buttons::each(set).map(sign_wide).sum::<f32>() + (set.count_ones().max(1) - 1) as f32 * BETWEEN
}

/// One button, small enough for a line; `hot` while it is pressed.
fn sign(cv: &mut Canvas, fonts: &Fonts, i: usize, x: f32, mid: f32, hot: bool) {
    let name = NAMES[i].0;
    let w = sign_wide(i);
    let cx = x + w / 2.0;
    let (edge, thick) = if hot { (WHITE, 2.0) } else { (EDGE, 1.2) };
    let cap = if hot { [70, 96, 120] } else { CAP };
    match name {
        "cross" | "circle" | "square" | "triangle" => {
            cv.round([cx - 10.5, mid - 10.5, 21.0, 21.0], 10.5, 10.5, cap, 255, None);
            cv.round([cx - 10.5, mid - 10.5, 21.0, 21.0], 10.5, 10.5, edge, 255, Some(thick));
            cv.sign(i, cx, mid, 5.0);
        }
        "up" | "down" | "left" | "right" => {
            for (r, c) in [(0.0, edge), (thick, cap)] {
                cv.round([cx - 4.4 + r, mid - 10.5 + r, 8.8 - 2.0 * r, 21.0 - 2.0 * r], 2.0, 2.0, c, 255, None);
                cv.round([cx - 10.5 + r, mid - 4.4 + r, 21.0 - 2.0 * r, 8.8 - 2.0 * r], 2.0, 2.0, c, 255, None);
            }
            let (dx, dy) = match name {
                "up" => (0.0, -1.0),
                "down" => (0.0, 1.0),
                "left" => (-1.0, 0.0),
                _ => (1.0, 0.0),
            };
            cv.round([cx + dx * 6.4 - 3.6, mid + dy * 6.4 - 3.6, 7.2, 7.2], 1.5, 1.5, WHITE, 255, None);
        }
        "touchpad" => {
            cv.round([x + 1.0, mid - 8.0, w - 2.0, 16.0], 3.0, 5.0, cap, 255, None);
            cv.round([x + 1.0, mid - 8.0, w - 2.0, 16.0], 3.0, 5.0, WHITE, 255, Some(if hot { 2.4 } else { 1.5 }));
        }
        _ => {
            let (top, bottom) = if matches!(name, "l1" | "l2" | "r1" | "r2") { (9.0, 3.0) } else { (9.0, 9.0) };
            cv.round([x, mid - 9.0, w, 18.0], top, bottom, cap, 255, None);
            cv.round([x, mid - 9.0, w, 18.0], top, bottom, edge, 255, Some(thick));
            let mut word = |t: &str, x: f32| cv.text(&fonts.bold, x - width(&fonts.bold, t, 11.5) / 2.0, mid + 4.2, t, 11.5, WHITE);
            match name {
                // As they are printed beside the buttons: three rays, three bars, a microphone.
                "create" => {
                    for (a, b) in [((-4.5, -1.0), (-6.5, -4.5)), ((0.0, -2.0), (0.0, -6.0)), ((4.5, -1.0), (6.5, -4.5))] {
                        cv.line((cx + a.0, mid + a.1 + 1.0), (cx + b.0, mid + b.1 + 1.0), 1.8, WHITE);
                    }
                    cv.line((cx - 4.0, mid + 4.5), (cx + 4.0, mid + 4.5), 1.8, WHITE);
                }
                "options" => {
                    for y in [-4.0, 0.0, 4.0] {
                        cv.line((cx - 6.0, mid + y), (cx + 6.0, mid + y), 1.8, WHITE);
                    }
                }
                "mute" => {
                    icon(cv, None, "mic", cx, mid, 15.0, WHITE);
                    cv.line((cx - 6.0, mid + 6.0), (cx + 6.0, mid - 6.0), 1.6, WHITE);
                }
                "back-left" | "back-right" => {
                    // A paddle: its letter beside a wedge.
                    let (d, t) = if name == "back-left" { (-1.0, "L") } else { (1.0, "R") };
                    word(t, cx - d * 6.0);
                    for k in 0..7 {
                        let y = mid - 3.0 + k as f32;
                        cv.line((cx + d * 9.5, y), (cx + d * (9.5 - k as f32), y), 1.2, WHITE);
                    }
                }
                "fn-left" | "fn-right" => {
                    word("FN", cx);
                }
                n if n.starts_with("ls") || n.starts_with("rs") => {
                    word(if n.starts_with("ls") { "L" } else { "R" }, cx - 6.0);
                    let c = (cx + 6.0, mid);
                    let (dx, dy) = if n.ends_with("up") { (0.0, -1.0) } else if n.ends_with("down") { (0.0, 1.0) } else if n.ends_with("left") { (-1.0, 0.0) } else { (1.0, 0.0) };
                    let tip = (c.0 + dx * 4.0, c.1 + dy * 4.0);
                    cv.line((c.0 - dx * 4.0, c.1 - dy * 4.0), tip, 1.7, WHITE);
                    for side in [-1.0, 1.0] {
                        cv.line(tip, (c.0 + side * dy * 3.5, c.1 + side * dx * 3.5), 1.7, WHITE);
                    }
                }
                _ => {
                    word(short(i), cx);
                }
            }
        }
    }
}

pub(super) fn signs(cv: &mut Canvas, fonts: &Fonts, set: u32, either: bool, mut x: f32, mid: f32, hot: u32) {
    for (n, i) in in_order(set).enumerate() {
        if n > 0 {
            let t = if either { "/" } else { "+" };
            cv.text(&fonts.bold, x + (BETWEEN - width(&fonts.bold, t, 14.0)) / 2.0, mid + 5.0, t, 14.0, WHITE);
            x += BETWEEN;
        }
        sign(cv, fonts, i, x, mid, hot & (1 << i) != 0);
        x += sign_wide(i);
    }
}

// ---- smoke and light ----

/// From where a distance is counted: the leaning spine of a side.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    /// With how wide the picture is.
    Right(f32),
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lean(y: f32) -> f32 {
    SPINE + (TALL - y) * LEAN
}

impl Side {
    /// The left end of something `w` wide that stands `u` in from the spine, on the line `y`.
    fn x(self, y: f32, u: f32, w: f32) -> f32 {
        match self {
            Side::Left => lean(y) + u,
            Side::Right(span) => span - lean(y) - u - w,
        }
    }
}

/// The ground of a rail: as dark as far as `reach` on each row of pixels, thinning out beyond it, and below
/// too when it `floats` and does not stand on the screen's bottom edge.
fn smoke(cv: &mut Canvas, from: Side, reach: &[(f32, f32)], floats: bool) {
    let (s, w) = (cv.s, cv.pic.w);
    for (y, &(r, thick)) in reach.iter().enumerate().take(cv.pic.h) {
        let line = (y as f32 + 0.5) / s;
        let foot = if floats { ((TALL - line) / 6.0).clamp(0.0, 1.0) } else { 1.0 };
        let (edge, down) = (lean(line), thick * (line / TOP).min(1.0) * foot);
        for k in 0..(((edge + r + THIN) * s) as usize).min(w) {
            let u = (k as f32 + 0.5) / s - edge;
            // Outside the spine it is gone within a few units: no hard edge there either.
            let out = ((u + 9.0) / 9.0).clamp(0.0, 1.0);
            let a = SMOKE * ease(1.0 - (u - r) / THIN) * out * out * down;
            dark(cv, if from != Side::Left { w - 1 - k } else { k }, y, a as u8);
        }
    }
}

/// The same behind something in the middle, thinning out on all sides.
fn haze(cv: &mut Canvas, [x, y, w, h]: [f32; 4], thin: f32) {
    let s = cv.s;
    let at = |v: f32, most: usize| ((v * s).max(0.0) as usize).min(most);
    for py in at(y - thin, cv.pic.h)..at(y + h + thin, cv.pic.h) {
        for px in at(x - 2.0 * thin, cv.pic.w)..at(x + w + 2.0 * thin, cv.pic.w) {
            let (ux, uy) = ((px as f32 + 0.5) / s, (py as f32 + 0.5) / s);
            let (dx, dy) = ((x - ux).max(ux - x - w).max(0.0) / 2.0, (y - uy).max(uy - y - h).max(0.0));
            dark(cv, px, py, (SMOKE * ease(1.0 - dx.hypot(dy) / thin)) as u8);
        }
    }
}

/// Smoke does not add up where two clouds meet.
fn dark(cv: &mut Canvas, x: usize, y: usize, a: u8) {
    let at = (y * cv.pic.w + x) * 4;
    if a > cv.pic.rgba[at + 3] {
        cv.pic.rgba[at..at + 4].copy_from_slice(&[DEEP[0], DEEP[1], DEEP[2], a]);
    }
}

/// Light from `start` inwards between two heights, gone at `end`.
fn wash(cv: &mut Canvas, from: Side, (y0, y1): (f32, f32), start: f32, end: f32, c: [u8; 3], a: f32) {
    let s = cv.s;
    let rows = (y0 * s).round() as i32..((y1 * s).round() as i32).max((y0 * s).round() as i32 + 1);
    for y in rows {
        let edge = lean((y as f32 + 0.5) / s) + start;
        for k in (edge * s).round() as i32..((edge + end - start) * s) as i32 {
            let t = 1.0 - ((k as f32 + 0.5) / s - edge) / (end - start);
            let x = if from != Side::Left { cv.pic.w as i32 - 1 - k } else { k };
            cv.blend(x, y, c, (a * t.min(1.0)) as u8);
        }
    }
}

/// A length of the spine, thicker than the rest of it.
fn bar(cv: &mut Canvas, from: Side, (y0, y1): (f32, f32), start: f32, thick: f32, c: [u8; 3]) {
    let at = |y: f32| (from.x(y, start + thick / 2.0 - 1.0, 0.0), y);
    cv.line(at(y0 + thick / 2.0), at(y1 - thick / 2.0), thick, c);
}

fn stroke(cv: &mut Canvas, a: (f32, f32), b: (f32, f32), thick: f32, c: [u8; 3], alpha: u8) {
    let s = cv.s;
    let (a, b, half) = ((a.0 * s, a.1 * s), (b.0 * s, b.1 * s), (thick * s / 2.0).max(0.55));
    cv.shape(a.0.min(b.0) - half, a.1.min(b.1) - half, a.0.max(b.0) + half, a.1.max(b.1) + half, c, alpha, move |x, y| to_line((x, y), a, b) - half);
}

/// A quarter of a circle from `at`, first along the spine (`down` 1 or -1), then inwards.
fn quarter(at: (f32, f32), inwards: f32, down: f32, r: f32) -> Vec<(f32, f32)> {
    (0..=6).map(|k| (k as f32 / 6.0 * std::f32::consts::FRAC_PI_2).sin_cos()).map(|(sin, cos)| (at.0 + inwards * r * (1.0 - cos), at.1 + down * r * sin)).collect()
}

/// How a spine ends, as the ship's maker has it: straight across a corner, or round.
fn end(from: Side, y: f32, down: f32, cut: f32, round: f32) -> Vec<(f32, f32)> {
    let at = (from.x(y, 0.0, 0.0), y);
    let inwards = if from == Side::Left { 1.0 } else { -1.0 };
    if round > 8.0 {
        return quarter(at, inwards, down, round);
    }
    vec![at, (at.0 + inwards * cut, y + down * cut)]
}

// ---- which row goes where ----

pub(super) fn rows(p: &Panel) -> Vec<Row> {
    let mut all: Vec<Row> = pills(&p.chips)
        .into_iter()
        .map(|one| {
            let (set, lead) = shown(&one, p.held);
            let b = one.buttons;
            let down = if one.either { p.down & b != 0 } else { b != 0 && p.down & b == b };
            let lit = down.then(|| pressed_part(&one, p.long & b == b));
            Row { buttons: b, set, either: one.either, lead, layer: None, mark: one.parts[0].mark, lit, call: None, item: false, known: one.known, parts: one.parts }
        })
        .collect();
    for t in p.legend.iter().filter(|t| t.buttons != 0) {
        layer(&mut all, t);
    }
    if p.sub == "ITEM" {
        for (n, label) in [("l2", "Right click"), ("r2", "Left click")] {
            let b = buttons::bit(n);
            if !all.iter().any(|r| r.set == b) {
                let lit = (p.down & b != 0).then_some(0);
                all.push(Row { buttons: b, set: b, either: false, lead: false, parts: vec![Part { how: "", label: label.into(), mark: None }], layer: None, mark: None, lit, call: None, item: true, known: false });
            }
        }
    }
    for r in &mut all {
        r.call = p.glow.filter(|g| r.buttons != 0 && g.0 & r.buttons == r.buttons).map(|g| g.1);
    }
    all
}

/// The way into a layer goes on its button's own row.
fn layer(all: &mut Vec<Row>, t: &Tab) {
    let part = Part { how: if t.how == "hold" { "hold" } else { "" }, label: tab_name(t.name), mark: None };
    match all.iter_mut().find(|r| r.set == t.buttons && !r.lead && !r.either) {
        Some(r) => {
            let there = r.parts.iter().position(|q| q.how == part.how);
            let at = there.unwrap_or_else(|| {
                // Before a double press, after a plain one.
                let at = if r.parts[0].how == "2x" && r.mark.is_none() { 0 } else { r.parts.len() };
                r.parts.insert(at, part);
                r.lit = r.lit.map(|l| if l >= at { l + 1 } else { l });
                at
            });
            r.layer = Some(at);
            if t.active {
                r.lit = Some(at);
            }
        }
        None => all.push(Row { buttons: t.buttons, set: t.buttons, either: false, lead: false, parts: vec![part], layer: Some(0), mark: None, lit: t.active.then_some(0), call: None, item: false, known: false }),
    }
}

/// The hand a combination belongs to: the one that presses last, while the other holds the layer.
pub(super) fn right_hand(set: u32) -> bool {
    let holds = ["l1", "r1", "create", "options", "mute", "ps"].iter().fold(0, |a, n| a | buttons::bit(n));
    let of = if set & !holds != 0 { set & !holds } else { set };
    !in_order(of).next().is_some_and(|i| LEFT_HAND.contains(&NAMES[i].0))
}

/// One side: the row on each line of each column, the outermost first.
fn columns(mut rows: Vec<Row>, side: usize) -> Vec<[Option<Row>; LINES]> {
    let mut first: [Option<Row>; LINES] = Default::default();
    let mut rest = Vec::new();
    // Of two on one button, the one that goes with the held layer has the line.
    rows.sort_by_key(|r| !r.lead);
    for r in rows {
        match PLACES[side].iter().position(|n| !r.either && r.set == buttons::bit(n)) {
            Some(i) if first[i].is_none() => first[i] = Some(r),
            // The held layer has this button now: its own layer is out of reach.
            Some(_) if r.layer.is_some() && r.lit.is_none() => {}
            _ => rest.push(r),
        }
    }
    rest.sort_by_key(|r| (r.set.count_ones() > 1, FURTHER.iter().position(|n| r.set & buttons::bit(n) != 0)));
    let mut all = vec![first];
    let mut rest = rest.into_iter().peekable();
    while rest.peek().is_some() {
        let some: Vec<Row> = rest.by_ref().take(LINES).collect();
        let mut column: [Option<Row>; LINES] = Default::default();
        // They stand on the bottom line.
        for (at, r) in (LINES - some.len()..).zip(some) {
            column[at] = Some(r);
        }
        all.push(column);
    }
    all
}

/// The middle of a line.
fn line_at(n: usize) -> f32 {
    TOP + (n as f32 + 0.5) * PITCH + AIR * (f32::from(n > 1) + f32::from(n > 5))
}

/// How far the smoke goes on each row of pixels: a straight edge at `base`, swelling out where a line has
/// more to say, without corners between the two. And how thick it is: it thins out over empty lines.
fn hills(base: f32, ends: &[f32; LINES], spread: f32, tall: usize, s: f32) -> Vec<(f32, f32)> {
    const SOFT_BY: f32 = 14.0;
    (0..tall)
        .map(|y| {
            let y = (y as f32 + 0.5) / s;
            let over = ends.iter().enumerate().map(|(n, end)| (end - base).max(0.0) * (-(((y - line_at(n)).abs() - PITCH * 0.4).max(0.0) / spread).powi(2)).exp());
            let reach = base + SOFT_BY * (1.0 + over.map(|v| (v / SOFT_BY).exp() - 1.0).sum::<f32>()).ln();
            let near = ends.iter().enumerate().filter(|(_, end)| **end > 0.0).map(|(n, _)| ease(1.5 - (y - line_at(n)).abs() / PITCH)).sum::<f32>();
            (reach, near.min(1.0))
        })
        .collect()
}

/// An empty picture. Always the same height, whatever is shown: a window that changes size flickers.
fn empty(wide: f32, scale: f32) -> Canvas {
    let (w, h) = ((wide * scale) as usize, (TALL * scale) as usize);
    Canvas::new(w, h, scale)
}

/// The maker's edges and the colour, and the two sides' rows.
fn dress(fonts: &Fonts, p: &Panel) -> (Maker, [u8; 3], [Vec<[Option<Row>; LINES]>; 2]) {
    let flying = fonts.maker.filter(|_| p.tone != crate::hud::Tone::Alert);
    let look = fonts.maker.unwrap_or(Maker { colour: fonts.look.accent(p.accent), cut: (9.0, 5.0), round: 0.0, code: "" });
    let accent = flying.map_or_else(|| fonts.look.accent(p.accent), |m| m.colour);
    let (right, left): (Vec<Row>, Vec<Row>) = rows(p).into_iter().partition(|r| right_hand(r.set));
    (look, accent, [columns(left, 0), columns(right, 1)])
}

/// `span` is how wide the screen is in units, so that the rails stand at its edges.
pub fn draw(fonts: &Fonts, p: &Panel, scale: f32, span: f32) -> Picture {
    let mut cv = empty(span, scale);
    let (look, accent, [left, right]) = dress(fonts, p);
    let inmost = [(Side::Left, left), (Side::Right(span), right)].iter().map(|(from, columns)| rail(&mut cv, fonts, p, (*from, false), columns, look, accent)).fold(0.0, f32::max);
    middle(&mut cv, fonts, p, span / 2.0 - inmost - 30.0, look, accent);
    cv.pic
}

/// How wide a side's own picture is, its smoke included, and at most the middle's.
const SIDE: f32 = 680.0;
const MIDDLE: f32 = 1200.0;

/// The same in three pictures, middle, left and right, so that each can stand at its own height.
pub fn parts(fonts: &Fonts, p: &Panel, scale: f32, span: f32) -> [Picture; 3] {
    let (look, accent, [left, right]) = dress(fonts, p);
    let (mut a, mut b, mut c) = (empty(MIDDLE.min(span), scale), empty(SIDE, scale), empty(SIDE, scale));
    let inmost = rail(&mut b, fonts, p, (Side::Left, true), &left, look, accent).max(rail(&mut c, fonts, p, (Side::Right(SIDE), true), &right, look, accent));
    middle(&mut a, fonts, p, (span / 2.0 - inmost - 30.0).min(MIDDLE / 2.0 - 60.0), look, accent);
    [a.pic, b.pic, c.pic]
}

/// Where each row starts and ends on its line. A column starts clear of the words before it, also of those
/// that come with a press, so that nothing moves aside for a finger.
fn places_on(fonts: &Fonts, columns: &[[Option<Row>; LINES]], room: f32) -> Vec<[(f32, f32); LINES]> {
    let quiet = fonts.detail == Detail::Quiet;
    let widest = |r: &Row| (0..r.parts.len()).map(|n| r.wide(fonts, Some(n), room)).fold(r.wide(fonts, None, room), f32::max);
    let mut spans: Vec<[(f32, f32); LINES]> = Vec::new();
    for (c, column) in columns.iter().enumerate() {
        let start = |n: usize| -> f32 {
            let Some(before) = c.checked_sub(1) else { return SIGNS };
            let (from, to) = spans[before][n];
            match &columns[before][n] {
                // Mostly signs: they stand close, and only the words that come up push them.
                Some(_) if quiet => to + 18.0,
                Some(r) => from + widest(r) + 34.0,
                None => from + SIGN + 18.0,
            }
        };
        let common = (0..LINES).filter(|&n| column[n].is_some()).map(start).fold(0.0, f32::max);
        spans.push(std::array::from_fn(|n| {
            let from = if quiet { start(n) } else { common };
            (from, column[n].as_ref().map_or(from, |r| from + r.wide(fonts, r.lit, room)))
        }));
    }
    spans
}

/// One side of the screen; says how far in it comes.
fn rail(cv: &mut Canvas, fonts: &Fonts, p: &Panel, (from, floats): (Side, bool), columns: &[[Option<Row>; LINES]], look: Maker, accent: [u8; 3]) -> f32 {
    // Words are cut shorter only when there is so much that the rail would come too far in.
    let mut room = if fonts.detail == Detail::Full { 330.0 } else { 220.0 };
    let mut spans = places_on(fonts, columns, room);
    while room > 60.0 && spans.iter().flatten().any(|s| s.1 > MOST) {
        room *= 0.85;
        spans = places_on(fonts, columns, room);
    }
    let end_of = |n: usize| columns.iter().zip(&spans).filter(|(c, _)| c[n].is_some()).map(|(_, s)| s[n].1).fold(0.0, f32::max);
    // The edge of the smoke follows what stands on the rail, not what is pressed.
    let quiet = SIGNS + SIGN;
    let base = if fonts.detail == Detail::Quiet { quiet } else { columns[0].iter().flatten().map(|r| SIGNS + r.wide(fonts, None, room)).fold(quiet, f32::max) };
    smoke(cv, from, &hills(base, &std::array::from_fn(end_of), if fonts.detail == Detail::Quiet { 14.0 } else { 26.0 }, cv.pic.h, cv.s), floats);

    // The spine, with its ends as the ship's maker cuts them.
    let ends = |cut: f32| (cut * 1.3).clamp(3.0, 14.0);
    let (top, foot) = (end(from, TOP + ends(look.cut.0).max(look.round), -1.0, ends(look.cut.0), look.round), end(from, TALL - 4.0 - ends(look.cut.1).max(look.round), 1.0, ends(look.cut.1), look.round));
    for piece in top.windows(2).chain(foot.windows(2)).chain([[top[0], foot[0]].as_slice()]) {
        stroke(cv, piece[0], piece[1], 1.4, accent, 215);
    }

    for (c, column) in columns.iter().enumerate() {
        for (n, row) in column.iter().enumerate() {
            let mid = line_at(n);
            let Some(r) = row else {
                if c == 0 {
                    // Nothing here now: a notch keeps the place.
                    stroke(cv, (from.x(mid, 1.0, 0.0), mid), (from.x(mid, 6.0, 0.0), mid), 1.0, accent, 90);
                }
                continue;
            };
            let (u, end) = spans[c][n];
            let (y0, y1) = (mid - PITCH / 2.0 + 0.5, mid + PITCH / 2.0 - 0.5);
            let start = if c == 0 { 0.0 } else { u - 12.0 };
            // The light starts at the spine, or at the sign for a row further in.
            let light = |cv: &mut Canvas, colour, a: f32| wash(cv, from, (y0, y1), start, end + 44.0, colour, a);
            let frame = |cv: &mut Canvas, colour, a: f32| {
                wash(cv, from, (y0, y0 + 1.6), start, end + 60.0, colour, a);
                wash(cv, from, (y1 - 1.6, y1), start, end + 60.0, colour, a);
            };
            if let Some(m) = r.on() {
                let (colour, a) = if m.assumed { (GREEN, 80.0) } else { (accent, 135.0) };
                light(cv, colour, a);
                bar(cv, from, (y0, y1), start, 4.0, colour);
            }
            if let Some(colour) = r.call {
                light(cv, colour, if p.beat { 190.0 } else { 60.0 });
                frame(cv, colour, if p.beat { 255.0 } else { 110.0 });
                bar(cv, from, (y0, y1), start, 5.0, colour);
            }
            if r.lit.is_some() {
                light(cv, WHITE, 95.0);
                frame(cv, WHITE, 230.0);
                bar(cv, from, (y0, y1), start, 4.0, WHITE);
            }
            if r.lead {
                let w = width(&fonts.bold, "+", 14.0);
                cv.text(&fonts.bold, from.x(mid, u - 5.0 - w / 2.0, w), mid + 5.0, "+", 14.0, WHITE);
            }
            let own = signs_wide(r.set);
            let box_ = own.max(SIGN);
            signs(cv, fonts, r.set, r.either, from.x(mid, u + (box_ - own) / 2.0, own), mid, if r.lit.is_some() { r.set } else { 0 });
            let mut at = u + box_;
            // While a layer is held, what does not belong to it stands back.
            let aside = p.held != 0 && !r.lead && r.lit.is_none() && r.call.is_none();
            for group in r.groups(fonts, r.lit, accent, room, aside) {
                let w = wide(fonts, &group);
                let mut x = from.x(mid, at + ASIDE, w);
                for piece in &group {
                    piece.put(cv, fonts, x, mid);
                    x += piece.wide(fonts);
                }
                at += ASIDE + w;
            }
        }
    }
    (0..LINES).map(end_of).fold(0.0, f32::max) + lean(TOP)
}

/// The middle: the mode on the bottom line, and above it what matters for the moment, within `half` of
/// the centre so that it stays off the rails.
fn middle(cv: &mut Canvas, fonts: &Fonts, p: &Panel, half: f32, look: Maker, accent: [u8; 3]) {
    let span = cv.pic.w as f32 / cv.s;
    let alerts = alerts(fonts, p, half * 2.0);
    let mode = Mode::of(p);
    let wide = mode.wide(fonts);
    let up = |n: usize| TALL - MODE - 10.0 - (n + 1) as f32 * (ALERT + 8.0);
    haze(cv, [(span - wide) / 2.0 - 6.0, TALL - MODE + 6.0, wide + 12.0, MODE], 22.0);
    for (n, line) in alerts.iter().enumerate() {
        let wide = line.iter().map(|a| a.1 + 16.0).sum::<f32>() - 16.0;
        haze(cv, [(span - wide) / 2.0, up(n) + 6.0, wide, ALERT - 12.0], 22.0);
    }
    mode.draw(cv, fonts, (span - wide) / 2.0, wide, look, accent);
    for (n, line) in alerts.iter().enumerate() {
        let mut x = (span - line.iter().map(|a| a.1).sum::<f32>() - 16.0 * (line.len() - 1) as f32) / 2.0;
        for (one, wide) in line {
            alert(cv, fonts, p, one, [x, up(n), *wide, ALERT], accent);
            x += wide + 16.0;
        }
    }
}

/// The mode's line: the held layer's sign or the mode's picture, its name, which flight mode, and a warning.
pub(super) struct Mode {
    pub(super) held: u32,
    pub(super) icon: &'static str,
    pub(super) name: String,
    pub(super) colour: Option<[u8; 3]>,
    /// The two flight modes, when it is one of them: is it NAV?
    pub(super) nav: Option<bool>,
    pub(super) sub: String,
    pub(super) warning: String,
}

impl Mode {
    pub(super) fn of(p: &Panel) -> Mode {
        let item = p.sub == "ITEM";
        let layer = p.legend.iter().find(|t| t.active && t.buttons != 0).filter(|_| p.badge.starts_with("HOLD "));
        let bare = Panel { sub: String::new(), ..p.clone() };
        let name = if item { "Held item".to_owned() } else { layer.map_or_else(|| mode_name(&bare), |t| tab_name(t.name)) };
        let nav = p.sub.starts_with("NAV").then_some(true).or(p.sub.starts_with("SCM").then_some(false));
        let sub = if nav.is_some() { p.sub[3..].trim_start_matches([',', ' ']) } else if item { "" } else { p.sub.as_str() };
        // Of the app's own words only the ones that need you.
        let warning = p.status.split("   ").map(str::trim).filter(|w| *w != p.badge && ["NOT HIDDEN", "NO CONTROLLER", "NO GAME", "OFF"].iter().any(|bad| w.contains(bad))).collect::<Vec<_>>().join("   ");
        let icon = if item { "hand" } else { p.icon };
        let colour = item.then_some(AMBER);
        Mode { held: p.held, icon, name, colour, nav, sub: sub.to_lowercase().replace("mobiglas", "mobiGlas"), warning: [warning.as_str(), p.hint.unwrap_or("")].join(" ").trim().to_owned() }
    }

    fn parts(&self, fonts: &Fonts) -> [f32; 5] {
        let or = |there: bool, w: f32| if there { w } else { 0.0 };
        [
            if self.held != 0 { signs_wide(self.held) + 8.0 } else { or(has_art(fonts, self.icon), 24.0) },
            width(&fonts.bold, &self.name, 15.5),
            or(self.nav.is_some(), 10.0 + 2.0 * FLIGHT),
            or(!self.sub.is_empty(), 10.0 + width(&fonts.text, &self.sub, 12.5)),
            or(!self.warning.is_empty(), 14.0 + width(&fonts.bold, &self.warning, 13.0)),
        ]
    }

    pub(super) fn wide(&self, fonts: &Fonts) -> f32 {
        self.parts(fonts).iter().sum()
    }

    fn draw(&self, cv: &mut Canvas, fonts: &Fonts, x: f32, wide: f32, look: Maker, accent: [u8; 3]) {
        let mid = TALL - MODE / 2.0 - 2.0;
        // A cradle under it, cut like the rails.
        let (l, r, y, cut) = (x - 16.0, x + wide + 16.0, TALL - 4.0, 9.0);
        if look.round > 8.0 {
            for (at, inwards) in [(l, 1.0), (r, -1.0)] {
                for pair in quarter((at, y - cut), inwards, 1.0, cut).windows(2) {
                    stroke(cv, pair[0], pair[1], 1.3, accent, 200);
                }
            }
        } else {
            stroke(cv, (l, y - cut), (l + cut, y), 1.3, accent, 200);
            stroke(cv, (r, y - cut), (r - cut, y), 1.3, accent, 200);
        }
        stroke(cv, (l + cut, y), (r - cut, y), 1.3, accent, 200);

        self.put(cv, fonts, x, mid, look, accent);
    }

    /// Its signs and words from `x` on.
    pub(super) fn put(&self, cv: &mut Canvas, fonts: &Fonts, mut x: f32, mid: f32, look: Maker, accent: [u8; 3]) {
        let [first, name, nav, sub, _] = self.parts(fonts);
        let colour = self.colour.unwrap_or(accent);
        if self.held != 0 {
            signs(cv, fonts, self.held, false, x, mid, self.held);
        } else if first > 0.0 {
            icon(cv, Some(fonts), self.icon, x + 9.0, mid, 18.0, colour);
        }
        x += first;
        cv.text(&fonts.bold, x, mid + 5.5, &self.name, 15.5, colour);
        x += name;
        if let Some(on) = self.nav {
            for (n, (word, lit)) in [("SCM", !on), ("NAV", on)].into_iter().enumerate() {
                let at = x + 10.0 + n as f32 * FLIGHT;
                if lit {
                    cv.round([at, mid - 8.0, FLIGHT, 16.0], look.round.min(8.0), look.round.min(8.0), accent, 255, None);
                }
                cv.text(&fonts.bold, at + (FLIGHT - width(&fonts.bold, word, 11.5)) / 2.0, mid + 4.2, word, 11.5, if lit { INK } else { SOFT });
            }
        }
        x += nav;
        if sub > 0.0 {
            cv.text(&fonts.text, x + 10.0, mid + 5.0, &self.sub, 12.5, ALT);
        }
        x += sub;
        cv.text(&fonts.bold, x + 14.0, mid + 5.0, &self.warning, 13.0, RED);
    }
}

/// How wide each of the two flight modes is on the mode's line.
const FLIGHT: f32 = 34.0;

const SAID: f32 = 17.0;

/// How wide an alert is, with all its button does.
fn alert_wide(fonts: &Fonts, one: &Pill) -> f32 {
    let signs = if one.buttons == 0 { 0.0 } else { signs_wide(one.buttons) + 9.0 };
    let parts = one.parts.iter().enumerate().map(|(n, q)| {
        let art = if has_art(fonts, icon_name(fonts, &q.label.to_lowercase())) { 24.0 } else { 0.0 };
        let how = match q.how { "hold" => 16.0, "2x" => 24.0, _ => 0.0 };
        how + art + width(&fonts.bold, &q.label, SAID) + if n > 0 { 16.0 } else { 0.0 }
    });
    14.0 + signs + parts.sum::<f32>() + 14.0
}

/// The alerts in lines no wider than the free middle, the first one lowest.
pub(super) fn alerts(fonts: &Fonts, p: &Panel, room: f32) -> Vec<Vec<(Pill, f32)>> {
    let mut lines: Vec<(Vec<(Pill, f32)>, f32)> = Vec::new();
    let mut all = pills(&p.pops);
    // Should there ever be too many, those that call are not the ones to go.
    all.sort_by_key(|one| calling(p, one).is_none());
    for mut one in all {
        let mut wide = alert_wide(fonts, &one);
        if wide > room {
            let spare = room - (wide - one.parts.iter().map(|q| width(&fonts.bold, &q.label, SAID)).sum::<f32>());
            let each = spare / one.parts.len() as f32;
            for q in &mut one.parts {
                q.label = fit(&fonts.bold, &q.label, SAID, SAID, each).0;
            }
            wide = alert_wide(fonts, &one);
        }
        match lines.last_mut() {
            Some((line, so_far)) if *so_far + 16.0 + wide <= room => {
                line.push((one, wide));
                *so_far += 16.0 + wide;
            }
            _ => lines.push((vec![(one, wide)], wide)),
        }
    }
    lines.into_iter().map(|l| l.0).take(3).collect()
}

fn calling(p: &Panel, one: &Pill) -> Option<[u8; 3]> {
    p.glow.filter(|g| one.buttons != 0 && g.0 & one.buttons == one.buttons).map(|g| g.1)
}

/// What matters for the moment: between two slanted strokes, and pulsing when it calls.
fn alert(cv: &mut Canvas, fonts: &Fonts, p: &Panel, one: &Pill, [x, y, w, h]: [f32; 4], accent: [u8; 3]) {
    let mid = y + h / 2.0;
    let call = calling(p, one);
    let slant = h * 0.28;
    let colour = call.unwrap_or(accent);
    let strong = call.is_some() && p.beat;
    if call.is_some() {
        let s = cv.s;
        let (l, r, half) = ((x + slant) * s, (x + w - slant) * s, (h / 2.0) * s);
        let a = if strong { 120 } else { 45 };
        cv.shape(x * s, y * s, (x + w) * s, (y + h) * s, colour, a, move |px, py| {
            let k = slant * s * ((py - mid * s) / half);
            (l - slant * s / 2.0 - k / 2.0 - px).max(px - (r + slant * s / 2.0 + k / 2.0)).max((py - mid * s).abs() - half)
        });
    }
    let (thick, alpha) = if strong { (3.4, 255) } else if call.is_some() { (2.4, 190) } else { (1.4, 170) };
    stroke(cv, (x + slant, y + 1.0), (x, y + h - 1.0), thick, colour, alpha);
    stroke(cv, (x + w - slant, y + 1.0), (x + w, y + h - 1.0), thick, colour, alpha);
    alert_words(cv, fonts, p, one, x, mid, if call.is_some() { WHITE } else { accent });
}

/// What an alert says, without its ground.
pub(super) fn alert_words(cv: &mut Canvas, fonts: &Fonts, p: &Panel, one: &Pill, x: f32, mid: f32, art: [u8; 3]) {
    let mut at = x + 14.0;
    if one.buttons != 0 {
        signs(cv, fonts, one.buttons, one.either, at, mid, p.down);
        at += signs_wide(one.buttons) + 9.0;
    }
    for (n, q) in one.parts.iter().enumerate() {
        if n > 0 {
            stroke(cv, (at + 9.0, mid - 9.0), (at + 6.0, mid + 9.0), 1.4, SOFT, 200);
            at += 16.0;
        }
        match q.how {
            "hold" => {
                hold_arrow(cv, at + 6.0, mid, WHITE);
                at += 16.0;
            }
            "2x" => {
                cv.text(&fonts.bold, at, mid + 5.0, "2\u{d7}", 14.0, WHITE);
                at += 24.0;
            }
            _ => {}
        }
        let name = icon_name(fonts, &q.label.to_lowercase());
        if has_art(fonts, name) {
            icon(cv, Some(fonts), name, at + 10.0, mid, 20.0, art);
            at += 24.0;
        }
        at = cv.text(&fonts.bold, at, mid + 6.0, &q.label, SAID, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{Hud, Tone};
    use crate::map::{self, Context, Mapper, Place};

    fn fonts(detail: Detail) -> Fonts {
        Fonts { design: Design::Rails, detail, ..Fonts::load().unwrap() }
    }

    fn panel(context: Context, tag: &'static str, held: &str) -> Panel {
        let mut m = Mapper::new(map::read(map::OWN).unwrap());
        let (mut hud, input) = (Hud::default(), crate::pad::Input { buttons: buttons::bit(held), sticks: [128; 4], ..Default::default() });
        let mut p = hud.step(1.0, input.buttons, &m, true, false);
        for n in 0..60 {
            let t = 1.0 + f64::from(n) * 0.02;
            m.step(t, &input, Place { context, tags: vec![tag], ..Place::default() });
            p = hud.step(t, input.buttons, &m, true, false);
        }
        p
    }

    fn chip(set: u32, label: &str) -> Chip {
        Chip::new(set, "", label)
    }

    /// The most that is drawn on a part of the picture.
    fn most(pic: &Picture, x: std::ops::Range<usize>, y: std::ops::Range<usize>) -> u8 {
        y.flat_map(|y| x.clone().map(move |x| (y, x))).map(|(y, x)| pic.rgba[(y * pic.w + x) * 4 + 3]).max().unwrap()
    }

    #[test]
    fn the_picture_keeps_its_size_and_the_middle_stays_free() {
        for detail in [Detail::Quiet, Detail::Compact, Detail::Full] {
            let f = fonts(detail);
            for (context, tag, held) in [(Context::Foot, "weapon", ""), (Context::Foot, "weapon", "l1"), (Context::Ship, "flying", ""), (Context::Ship, "flying", "r1"), (Context::Car, "hands", ""), (Context::Mobi, "contacts", ""), (Context::Foot, "weapon", "create")] {
                let mut p = panel(context, tag, held);
                p.pops.clear();
                let pic = strip(&f, &p, 1.0);
                assert_eq!((pic.w, pic.h), (1600, 193), "{context:?} {held}");
                assert_eq!(most(&pic, 620..980, 0..130), 0, "{context:?} {held}: the middle");
                p.pops.push(chip(buttons::bit("r2"), "quantum travel"));
                let with = strip(&f, &p, 1.0);
                assert_eq!((with.w, with.h), (1600, 193), "an alert changes nothing");
                assert!(most(&with, 620..980, 60..130) > 200, "and is there");
            }
        }
    }

    #[test]
    fn the_three_windows_show_what_the_whole_picture_does() {
        let mut long = panel(Context::Ship, "flying", "");
        long.chips = NAMES.iter().map(|n| chip(buttons::bit(n.0), "a label far too long for a slim list / hold: and another one just as long")).collect();
        let mut all = vec![long.clone(), Panel { down: u32::MAX >> 1, long: u32::MAX >> 1, ..long }];
        all.extend([(Context::Foot, "weapon", ""), (Context::Foot, "weapon", "l1"), (Context::Ship, "flying", "r1"), (Context::Car, "hands", ""), (Context::Mobi, "contacts", "")].map(|(c, t, h)| panel(c, t, h)));
        for detail in [Detail::Quiet, Detail::Compact, Detail::Full] {
            let f = fonts(detail);
            for p in &all {
                let [middle, left, right] = parts(&f, p, 1.0, 2560.0);
                let whole = strip_on(&f, p, 1.0, 2560.0);
                assert_eq!([(middle.w, middle.h), (left.w, left.h), (right.w, right.h)], [(1200, 193), (680, 193), (680, 193)]);
                assert_eq!((most(&left, 679..680, 0..193), most(&right, 0..1, 0..193)), (0, 0), "{detail:?} {}: a side is cut off", p.badge);
                assert_eq!((most(&middle, 0..1, 0..193), most(&middle, 1199..1200, 0..193)), (0, 0), "{detail:?} {}: the middle is cut off", p.badge);
                // All but the last lines, where the smoke of a side ends in the air.
                let part = |p: &Picture, x: std::ops::Range<usize>| -> Vec<u8> { (0..p.h - 6).flat_map(|y| p.rgba[(y * p.w + x.start) * 4..(y * p.w + x.end) * 4].to_vec()).collect() };
                // Counted from another edge, a line's soft border may come out a shade different.
                let differ = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
                let most = [differ(&part(&left, 0..520), &part(&whole, 0..520)), differ(&part(&right, 160..680), &part(&whole, 2040..2560)), differ(&part(&middle, 200..1000), &part(&whole, 880..1680))];
                assert!(most.iter().all(|d| *d <= 8), "{detail:?} {}: left, right, middle differ by {most:?}", p.badge);
            }
        }
    }

    #[test]
    fn more_than_fits_is_still_drawn_and_leaves_the_middle() {
        let mut p = panel(Context::Ship, "flying", "");
        p.chips = NAMES.iter().map(|n| chip(buttons::bit(n.0), "a label far too long for a slim list / hold: and another one just as long")).collect();
        p.chips.push(chip(buttons::bit("l1") | buttons::bit("r1") | buttons::bit("cross"), "eject"));
        p.pops.clear();
        for detail in [Detail::Quiet, Detail::Compact, Detail::Full] {
            for (down, long) in [(0, 0), (p.chips[0].buttons, 0), (u32::MAX >> 1, u32::MAX >> 1)] {
                let p = Panel { down, long, ..p.clone() };
                assert_eq!(most(&strip(&fonts(detail), &p, 1.0), 700..900, 0..130), 0);
            }
        }
        let on_rails: Vec<u32> = [0, 1].into_iter().flat_map(|side| columns(rows(&p).into_iter().filter(|r| right_hand(r.set) == (side == 1)).collect(), side)).flat_map(|c| c.into_iter().flatten().map(|r| r.set)).collect();
        for c in &p.chips {
            assert_eq!(on_rails.iter().filter(|s| **s == c.buttons).count(), 1, "{}", buttons::label(c.buttons));
        }
    }

    #[test]
    fn each_hand_has_its_side_and_a_layer_its_buttons_line() {
        let bit = buttons::bit;
        assert!(!right_hand(bit("up")) && !right_hand(bit("create")) && !right_hand(bit("l1") | bit("down")));
        assert!(right_hand(bit("cross")) && right_hand(bit("mute")) && right_hand(bit("l1") | bit("cross")));
        // Create: change view, held: the camera. One row, and the way in comes second.
        let p = panel(Context::Foot, "weapon", "");
        let rows = rows(&p);
        let create: Vec<&Row> = rows.iter().filter(|r| r.set == bit("create")).collect();
        assert_eq!(create.len(), 1);
        assert_eq!((create[0].parts.len(), create[0].layer), (2, Some(1)));
        // With L1 held its row is lit and the others leave L1 out.
        let held = super::rows(&panel(Context::Foot, "weapon", "l1"));
        assert!(held.iter().any(|r| r.set == bit("l1") && r.lit.is_some()));
        assert!(held.iter().any(|r| r.set == bit("cross") && r.lead));
    }

    #[test]
    fn states_presses_and_calls_can_be_seen() {
        let f = fonts(Detail::Compact);
        let mut p = panel(Context::Ship, "flying", "");
        p.pops.clear();
        let row = |p: &Panel| {
            let pic = strip(&f, p, 1.0);
            let y = line_at(5) as usize;
            pic.rgba[y * pic.w * 4..(y + 1) * pic.w * 4][..1000].to_vec()
        };
        let down = buttons::bit("down");
        let mut mark = |m| {
            p.chips.iter_mut().find(|c| c.buttons == down).unwrap().mark = m;
            row(&p)
        };
        let looks = [mark(None), mark(Some(Mark { on: false, assumed: false })), mark(Some(Mark { on: true, assumed: false })), mark(Some(Mark { on: true, assumed: true })), mark(Some(Mark { on: false, assumed: true }))];
        p.down = down;
        let pressed = row(&p);
        p.long = down;
        let long = row(&p);
        (p.down, p.long, p.glow) = (0, 0, Some((down, [255, 70, 70])));
        let dim = row(&p);
        p.beat = true;
        let mut all = looks.to_vec();
        all.extend([pressed, long, dim, row(&p)]);
        for (n, a) in all.iter().enumerate() {
            assert!(all[..n].iter().all(|b| a != b), "look {n} is like another");
        }
    }

    #[test]
    fn a_held_item_and_a_warning_are_said() {
        let mut p = panel(Context::Foot, "hands", "");
        p.sub = "ITEM".into();
        let all = rows(&p);
        assert!(["l2", "r2"].iter().all(|n| all.iter().any(|r| r.item && r.set == buttons::bit(n))));
        assert_eq!(Mode::of(&p).name, "Held item");
        p.sub = "NAV, MINING".into();
        p.status = "TOUCHPAD AIM   NO CONTROLLER   GAME DATA OK".into();
        let mode = Mode::of(&p);
        assert_eq!((mode.nav, mode.sub.as_str(), mode.warning.as_str()), (Some(true), "mining", "NO CONTROLLER"));
        (p.badge, p.status, p.tone) = ("OFF".into(), "OFF".into(), Tone::Alert);
        assert_eq!(Mode::of(&p).warning, "");
    }
}
