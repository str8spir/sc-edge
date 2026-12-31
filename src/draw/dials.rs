//! Round instruments with every button on an arc about them. `Core` is a single one in the middle, the left
//! hand's buttons on its left half and the right hand's on its right half. `Cluster` has one for each hand and
//! leaves the middle of the screen free. Inside: how you or your ship are, the mode, and while a button is
//! down, what it does and how far its hold is.

use super::compact::fit;
use super::rails::{right_hand, rows, signs, signs_wide, wide, Mode, Row};
use super::ring::{picture_at, Arc};
use super::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// From one button to the next, down the arc.
const PITCH: f32 = 24.0;
/// The arc the signs hang on, the instrument within it, and its ring of gauges.
const ARC: f32 = 110.0;
const DISC: f32 = 80.0;
const GAUGE: (f32, f32) = (71.5, 76.5);
/// Between the instrument and the arc: the room for a rim of liquid.
pub(super) const RIM: (f32, f32) = (83.0, 97.0);
const TAG: f32 = 21.0;
const GROUND: u8 = 200;
const GREEN: [u8; 3] = [70, 230, 130];
/// The room for a button's words, and that of a whole side.
const WORDS: f32 = 215.0;
const SIDE: f32 = 330.0;
const HIGH_ALL: f32 = 2.0 * ARC + 10.0;
/// The most on one side; the rest stands in a line above.
const MOST: usize = 9;
/// The two instruments stand so far from the middle, in one piece.
const APART: f32 = 280.0;

/// The order down the arc: as on the pad, seen from above and then from below.
const ORDER: [[&str; 14]; 2] = [
    ["l2", "l1", "up", "left", "right", "down", "l3", "fn-left", "back-left", "create", "ls-up", "ls-down", "ls-left", "ls-right"],
    ["r2", "r1", "triangle", "square", "circle", "cross", "r3", "fn-right", "back-right", "options", "touchpad", "mute", "ps", "rs-up"],
];

/// Where the instruments are that hold a tank: the part, from its left, up from its bottom, how large, and which
/// half of it.
pub(super) fn discs(core: bool, split: bool) -> Vec<(usize, f32, f32, f32, f32)> {
    let (up, r) = (HIGH_ALL / 2.0, DISC - 1.0);
    match (core, split) {
        (true, _) => vec![(MIDDLE, WIDTH / 2.0, up, r, -1.0), (MIDDLE, WIDTH / 2.0, up, r, 1.0)],
        (_, true) => vec![(LEFT, ARC + SIDE, up, r, 0.0), (RIGHT, DISC + 12.0, up, r, 0.0)],
        _ => vec![(MIDDLE, WIDTH / 2.0 - APART, up, r, 0.0), (MIDDLE, WIDTH / 2.0 + APART, up, r, 0.0)],
    }
}

/// What is in an instrument's tank, along its lower edge.
fn tank(cv: &mut Canvas, fonts: &Fonts, (x, y): (f32, f32), t: &(&'static str, u8)) {
    let c = if t.1 < 25 { liquid::hue(WHITE, f32::from(t.1) / 100.0) } else { WHITE };
    let number = format!("{}%", t.1);
    let all = width(&fonts.text, t.0, 10.5) + 4.0 + width(&fonts.bold, &number, 11.5);
    let at = cv.text(&fonts.text, x - all / 2.0, y, t.0, 10.5, WHITE);
    cv.text(&fonts.bold, at + 4.0, y, &number, 11.5, c);
}

struct Look {
    maker: Maker,
    accent: [u8; 3],
}

/// The rows of each side from the top, and those there was no room for.
fn sorted(p: &Panel) -> ([Vec<Row>; 2], Vec<Row>) {
    let (mut sides, mut over): ([Vec<Row>; 2], Vec<Row>) = Default::default();
    let mut all = rows(p);
    // Of two on one button, the one that goes with the held layer stays.
    all.sort_by_key(|r| !r.lead);
    for r in all {
        // The held layer's own button is named inside.
        if p.held != 0 && r.buttons == p.held && !r.either {
            continue;
        }
        let side = usize::from(right_hand(r.set));
        if sides[side].iter().any(|q| q.set == r.set) {
            continue;
        }
        // Two hands at once, or either: not on one side's arc.
        if r.either || r.set.count_ones() > 1 {
            over.push(r);
        } else {
            sides[side].push(r);
        }
    }
    for (side, list) in sides.iter_mut().enumerate() {
        let place = |r: &Row| ORDER[side].iter().position(|n| r.set & buttons::bit(n) != 0).unwrap_or(99);
        list.sort_by_key(place);
        while list.len() > MOST {
            // The last to be missed: a way into a layer, before the stick and the paddles.
            let at = list.iter().rposition(|r| r.layer.is_some() && r.lit.is_none()).unwrap_or(list.len() - 1);
            over.push(list.remove(at));
        }
    }
    (sides, over)
}

/// How far from the middle a sign on the line `y` ends.
fn on_arc(y: f32) -> f32 {
    (ARC * ARC - y * y).max(400.0).sqrt()
}

/// One hand's buttons on their half of the arc about `c`; `out` is -1 for the left half.
fn half(cv: &mut Canvas, fonts: &Fonts, p: &Panel, look: &Look, c: (f32, f32), out: f32, rows: &[Row]) {
    let n = rows.len() as f32;
    let y_of = |k: usize| (k as f32 - (n - 1.0) / 2.0) * PITCH;
    if rows.is_empty() {
        return;
    }
    // The arc they hang on, a little longer than they are.
    let reach = ((y_of(rows.len() - 1) + PITCH * 0.8) / ARC).clamp(0.3, 0.97).asin();
    let turn = if out < 0.0 { PI } else { 0.0 };
    cv.arc(Arc { at: c, to: turn, half: reach, r: (ARC - 7.0, ARC - 5.6) }, look.accent, 170);
    for (k, r) in rows.iter().enumerate() {
        let y = y_of(k);
        let mid = c.1 + y;
        let own = signs_wide(r.set);
        let from = on_arc(y);
        let aside = p.held != 0 && !r.lead && r.lit.is_none() && r.call.is_none();
        let groups = r.groups(fonts, r.lit, look.accent, WORDS, aside);
        let words: f32 = groups.iter().map(|g| 7.0 + wide(fonts, g)).sum();
        let all = own + words;
        let x = |at: f32, w: f32| if out > 0.0 { c.0 + from + at } else { c.0 - from - at - w };
        // A tag behind the words, its near end under the sign.
        let tag = [x(own / 2.0, all - own / 2.0 + 8.0), mid - TAG / 2.0, all - own / 2.0 + 8.0, TAG];
        let on = r.mark.filter(|m| m.on);
        let state = if r.lit.is_some() { Some((WHITE, 70)) } else { on.map(|m| (if m.assumed { GREEN } else { look.accent }, 95)) };
        if words > 0.0 {
            cv.bitten(tag, look.maker, PILL, if aside { 130 } else { GROUND }, None, &[]);
            if let Some((colour, a)) = state {
                cv.bitten(tag, look.maker, colour, a, None, &[]);
                cv.bitten(tag, look.maker, colour, 255, Some(1.4), &[]);
            } else {
                cv.bitten(tag, look.maker, look.accent, 55, Some(1.0), &[]);
            }
            if let Some(colour) = r.call {
                cv.bitten(tag, look.maker, colour, if p.beat { 255 } else { 90 }, Some(2.2), &[]);
            }
        }
        signs(cv, fonts, r.set, r.either, x(0.0, own), mid, if r.lit.is_some() { r.set } else { 0 });
        if words == 0.0 {
            // Only the signs: what is on or calls has a light of its own outside.
            if let Some((colour, _)) = r.call.map(|c| (c, 0)).or(state) {
                cv.round([x(own + 4.0, 5.0), mid - 5.0, 5.0, 10.0], 2.5, 2.5, colour, 255, None);
            }
        }
        let mut at = own;
        for group in &groups {
            let w = wide(fonts, group);
            let mut to = x(at + 7.0, w);
            for piece in group {
                piece.put(cv, fonts, to, mid);
                to += piece.wide(fonts);
            }
            at += 7.0 + w;
        }
    }
}

/// The instrument's ground and its edge.
fn disc(cv: &mut Canvas, look: &Look, (x, y): (f32, f32)) {
    cv.round([x - DISC, y - DISC, 2.0 * DISC, 2.0 * DISC], DISC, DISC, PILL, GROUND, None);
    cv.round([x - DISC, y - DISC, 2.0 * DISC, 2.0 * DISC], DISC, DISC, look.accent, 120, Some(1.2));
}

fn level(look: &Look, v: u8) -> [u8; 3] {
    if v < 25 { RED } else if v < 50 { AMBER } else { look.accent }
}

/// The gauges as a ring: the ship's four shield faces where they are, or else a third for each gauge.
fn gauges(cv: &mut Canvas, fonts: &Fonts, p: &Panel, look: &Look, c: (f32, f32)) {
    let faces: Vec<(f32, u8)> = match p.faces.as_slice() {
        [front, back, left, right] => vec![(-FRAC_PI_2, *front), (FRAC_PI_2, *back), (PI, *left), (0.0, *right)],
        [front, back] => vec![(-FRAC_PI_2, *front), (FRAC_PI_2, *back)],
        [all] => vec![(-FRAC_PI_2, *all)],
        _ => Vec::new(),
    };
    // What is in the tanks is not said twice.
    let tank = |name: &str| p.tanks.iter().flatten().any(|t| t.0 == name);
    let rest: Vec<&(&str, u8)> = p.gauges.iter().filter(|g| (faces.is_empty() || g.0 != "Shields") && !tank(g.0)).collect();
    let (outer, inner) = (GAUGE, (GAUGE.0 - 7.5, GAUGE.1 - 8.0));
    let ring = |cv: &mut Canvas, to: f32, span: f32, r: (f32, f32), v: u8| {
        let dim = (level(look, v), 60);
        cv.ticks(Arc { at: c, to, half: span, r }, 4.4, f32::from(v) / 100.0, (level(look, v), 255), dim);
    };
    for (to, v) in &faces {
        ring(cv, *to, PI / faces.len() as f32 - 0.06, outer, *v);
    }
    if rest.is_empty() {
        return;
    }
    let (r, step) = (if faces.is_empty() { outer } else { inner }, 2.0 * PI / rest.len() as f32);
    for (n, (name, v)) in rest.iter().enumerate() {
        let to = -FRAC_PI_2 + n as f32 * step;
        ring(cv, to, step / 2.0 - 0.07, r, *v);
        // What it is: small, inside its middle; and how much, once it is little.
        let at = |far: f32| (c.0 + to.cos() * far, c.1 + to.sin() * far);
        let (x, y) = at(r.0 - 9.0);
        if *v < 50 {
            let text = v.to_string();
            cv.text(&fonts.bold, x - width(&fonts.bold, &text, 11.5) / 2.0, y + 4.0, &text, 11.5, level(look, *v));
        } else {
            let art = match *name { "Health" => "med", "Water" => "drop", "Food" => "food", "Oxygen" => "air", "Shields" => "shield", "Hull" => "hull", "Quantum" => "quantum", _ => "fuel" };
            picture_at(fonts, cv, art, (x, y), 11.0, look.accent);
        }
    }
}

fn cv_sign(cv: &mut Canvas, fonts: &Fonts, name: &str, at: (f32, f32)) {
    let art = match name { "Health" => "med", "Water" => "drop", "Oxygen" => "air", "Hull" => "hull", "Quantum" => "quantum", _ => "fuel" };
    picture_at(fonts, cv, art, at, 11.0, WHITE);
}

/// While a button is down: its sign, what it does, and round it how far its hold is.
fn pressed(cv: &mut Canvas, fonts: &Fonts, p: &Panel, c: (f32, f32), r: &Row) {
    let part = &r.parts[r.lit.unwrap_or(0)];
    let low = part.label.to_lowercase();
    let own = signs_wide(r.set);
    signs(cv, fonts, r.set, r.either, c.0 - own / 2.0, c.1 - 28.0, r.set);
    picture_at(fonts, cv, &low, (c.0, c.1 - 2.0), 26.0, WHITE);
    let (text, size) = fit(&fonts.bold, &part.label, 15.0, 10.5, 2.0 * GAUGE.0 - 34.0);
    cv.text(&fonts.bold, c.0 - width(&fonts.bold, &text, size) / 2.0, c.1 + 28.0, &text, size, WHITE);
    if r.parts.iter().any(|q| q.how == "hold") {
        let far = if p.long & r.buttons == r.buttons { 1.0 } else { f32::from(p.wait) / 8.0 };
        cv.ticks(Arc { at: c, to: -FRAC_PI_2 + PI, half: PI - 0.001, r: (GAUGE.0 - 3.0, GAUGE.1) }, 5.5, far, (WHITE, 255), (WHITE, 40));
    }
}

/// The mode: its picture or the held layer's sign, its name, and which of the ship's two modes it is.
fn mode(cv: &mut Canvas, fonts: &Fonts, m: &Mode, look: &Look, c: (f32, f32)) {
    let colour = m.colour.unwrap_or(look.accent);
    let warn = !m.warning.is_empty();
    let lines = f32::from(u8::from(m.nav.is_some())) + f32::from(u8::from(!m.sub.is_empty() || warn));
    let mut y = c.1 - 6.0 * lines;
    if m.held != 0 {
        signs(cv, fonts, m.held, false, c.0 - signs_wide(m.held) / 2.0, y - 18.0, m.held);
    } else if has_art(fonts, m.icon) {
        icon(cv, Some(fonts), m.icon, c.0, y - 18.0, 24.0, colour);
    } else {
        y -= 9.0;
    }
    let (text, size) = fit(&fonts.bold, &m.name, 18.0, 11.0, 2.0 * GAUGE.0 - 26.0);
    cv.text(&fonts.bold, c.0 - width(&fonts.bold, &text, size) / 2.0, y + 9.0, &text, size, colour);
    y += 22.0;
    if let Some(nav) = m.nav {
        for (n, (word, lit)) in [("SCM", !nav), ("NAV", nav)].into_iter().enumerate() {
            let x = c.0 - 34.0 + 34.0 * n as f32;
            if lit {
                cv.round([x, y - 8.0, 34.0, 15.0], look.maker.round.min(7.0), look.maker.round.min(7.0), look.accent, 255, None);
            }
            cv.text(&fonts.bold, x + (34.0 - width(&fonts.bold, word, 11.0)) / 2.0, y + 3.6, word, 11.0, if lit { INK } else { SOFT });
        }
        y += 16.0;
    }
    let (text, c2) = if warn { (&m.warning, RED) } else { (&m.sub, SOFT) };
    if !text.is_empty() {
        let (text, size) = fit(&fonts.text, text, 12.0, 9.5, 2.0 * GAUGE.0 - 36.0);
        cv.text(&fonts.text, c.0 - width(&fonts.text, &text, size) / 2.0, y + 3.5, &text, size, c2);
    }
}

/// What had no place on the arcs, in a line: how wide, and drawn if a canvas is given.
fn over_line(fonts: &Fonts, look: &Look, rows: &[Row], draw: Option<(&mut Canvas, f32, f32)>) -> f32 {
    let of = |r: &Row| {
        let groups = r.groups(fonts, r.lit, look.accent, WORDS, false);
        let w = signs_wide(r.set) + groups.iter().map(|g| 7.0 + wide(fonts, g)).sum::<f32>();
        (groups, w)
    };
    let all: Vec<_> = rows.iter().map(of).collect();
    let total = all.iter().map(|a| a.1 + 22.0).sum::<f32>();
    if let Some((cv, x, mid)) = draw.filter(|_| !rows.is_empty()) {
        cv.bitten([x, mid - 12.0, total, 24.0], look.maker, PILL, GROUND, None, &[]);
        cv.bitten([x, mid - 12.0, total, 24.0], look.maker, look.accent, 60, Some(1.0), &[]);
        let mut at = x + 11.0;
        for (r, (groups, w)) in rows.iter().zip(&all) {
            let mut to = at;
            signs(cv, fonts, r.set, r.either, to, mid, if r.lit.is_some() { r.set } else { 0 });
            to += signs_wide(r.set);
            for piece in groups.iter().flat_map(|g| std::iter::once(None).chain(g.iter().map(Some))) {
                match piece {
                    None => to += 7.0,
                    Some(piece) => {
                        piece.put(cv, fonts, to, mid);
                        to += piece.wide(fonts);
                    }
                }
            }
            at += w + 22.0;
        }
    }
    total
}

pub fn draw(fonts: &Fonts, p: &Panel, scale: f32, split: bool) -> Parts {
    let flying = fonts.maker.filter(|_| p.tone != crate::hud::Tone::Alert);
    let accent = flying.map_or_else(|| fonts.look.accent(p.accent), |m| m.colour);
    let look = Look { maker: fonts.maker.unwrap_or(Maker { colour: accent, cut: (5.0, 5.0), round: 0.0, code: "" }), accent };
    let look = Look { maker: Maker { cut: (look.maker.cut.0.min(6.0), look.maker.cut.1.min(6.0)), ..look.maker }, ..look };
    let core = fonts.design == Design::Core;
    let (sides, over) = sorted(p);
    // Room above for the line and the alerts, whether or not there are any: a window that changes size flickers.
    let above = HIGH + 18.0 + 28.0;
    let high = above + HIGH_ALL;
    let cy = above + HIGH_ALL / 2.0;
    let middle = WIDTH / 2.0;
    let apart = if core { 0.0 } else if split { 700.0 } else { APART };
    let (l, r) = ((middle - apart, cy), (middle + apart, cy));
    let regions = [
        if core { [middle - SIDE - ARC, 0.0, 2.0 * (SIDE + ARC), high] } else { [middle - 380.0, 0.0, 760.0, above] },
        [l.0 - ARC - SIDE, above, SIDE + ARC + DISC + 12.0, HIGH_ALL],
        [r.0 - DISC - 12.0, above, SIDE + ARC + DISC + 12.0, HIGH_ALL],
        [0.0, 0.0, 1.0, 1.0],
    ];
    // With a single instrument there is nothing to take apart.
    let split = split && !core;
    let mut cv = Sheets::new((WIDTH, high), split.then_some(regions), scale);

    let m = Mode::of(p);
    let down = sides.iter().flatten().chain(&over).find(|r| r.lit.is_some());
    if core {
        let on = cv.on(MIDDLE);
        disc(on, &look, l);
        match down {
            Some(r) => pressed(on, fonts, p, l, r),
            None => {
                gauges(on, fonts, p, &look, l);
                mode(on, fonts, &m, &look, l);
                for (n, t) in p.tanks.iter().enumerate() {
                    // Both are in this one: what each is, by its sign and its number.
                    if let Some(t) = t {
                        let x = l.0 + if n == 0 { -25.0 } else { 25.0 };
                        let text = t.1.to_string();
                        cv_sign(on, fonts, t.0, (x - 8.0, l.1 + 45.0));
                        on.text(&fonts.bold, x + 1.0, l.1 + 49.0, &text, 11.5, WHITE);
                    }
                }
            }
        }
    } else {
        disc(cv.on(LEFT), &look, l);
        gauges(cv.on(LEFT), fonts, p, &look, l);
        mode(cv.on(LEFT), fonts, &m, &look, l);
        if let Some(t) = &p.tanks[0] {
            tank(cv.on(LEFT), fonts, (l.0, l.1 + 47.0), t);
        }
        let on = cv.on(RIGHT);
        disc(on, &look, r);
        match down {
            Some(row) => pressed(on, fonts, p, r, row),
            None => {
                resting(on, fonts, &look, r, &sides[1]);
                if let Some(t) = &p.tanks[1] {
                    tank(on, fonts, (r.0, r.1 + 64.0), t);
                }
            }
        }
    }
    half(cv.on(if core { MIDDLE } else { LEFT }), fonts, p, &look, l, -1.0, &sides[0]);
    half(cv.on(if core { MIDDLE } else { RIGHT }), fonts, p, &look, r, 1.0, &sides[1]);

    let on = cv.on(MIDDLE);
    let y = above - 14.0;
    let total = over_line(fonts, &look, &over, None);
    over_line(fonts, &look, &over, Some((on, middle - total / 2.0, y)));
    alerts(on, fonts, p, middle, y - 16.0 - HIGH, accent);
    let mut all = cv.done();
    all[MORE] = None;
    all
}

/// The right instrument while nothing is pressed: what the trigger does now, large.
fn resting(cv: &mut Canvas, fonts: &Fonts, look: &Look, c: (f32, f32), rows: &[Row]) {
    let Some(r) = rows.iter().find(|r| r.set == buttons::bit("r2")).or(rows.first()) else { return };
    let part = &r.parts[0];
    picture_at(fonts, cv, &part.label.to_lowercase(), (c.0, c.1 - 14.0), 34.0, look.accent);
    let (text, size) = fit(&fonts.bold, &part.label, 15.0, 10.5, 2.0 * DISC - 34.0);
    cv.text(&fonts.bold, c.0 - width(&fonts.bold, &text, size) / 2.0, c.1 + 22.0, &text, size, WHITE);
    let own = signs_wide(r.set);
    signs(cv, fonts, r.set, false, c.0 - own / 2.0, c.1 + 38.0, 0);
}
