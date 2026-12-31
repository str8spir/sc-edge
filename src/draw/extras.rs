//! The looks of what comes up beside the HUD: cards, large names, a jump's arcs, the small instruments, warning
//! lamps, rolling scales, blows, and frost on the visor.

use super::live::{faded, metres, outline, Look};
use super::*;
use crate::draw::ring::Arc as Bow;
use crate::extras::{far, Blow, Card, Gadget, Jump, Line as Says, Scales, Title, Tone as Mood};
use crate::known::Seen;
use crate::sway;
use std::f32::consts::{PI, TAU};

const GREEN: [u8; 3] = [70, 230, 130];
const GROUND: u8 = 196;
/// How wide a card is.
pub const CARD: f32 = 340.0;

fn mood(look: &Look, t: Mood) -> [u8; 3] {
    match t {
        Mood::Calm => look.accent,
        Mood::Good => GREEN,
        Mood::Warn => AMBER,
        Mood::Bad => RED,
    }
}

fn centred(cv: &mut Canvas, f: &Font, x: f32, base: f32, text: &str, size: f32, c: [u8; 3]) {
    cv.text(f, x - width(f, text, size) / 2.0, base, text, size, c);
}

fn stroke(cv: &mut Canvas, a: (f32, f32), b: (f32, f32), thick: f32, c: [u8; 3], alpha: f32) {
    let s = cv.s;
    let (a, b, half) = ((a.0 * s, a.1 * s), (b.0 * s, b.1 * s), (thick * s / 2.0).max(0.5));
    cv.shape(a.0.min(b.0) - half, a.1.min(b.1) - half, a.0.max(b.0) + half, a.1.max(b.1) + half, c, (alpha.clamp(0.0, 1.0) * 255.0) as u8, move |x, y| to_line((x, y), a, b) - half);
}

fn dot(cv: &mut Canvas, at: (f32, f32), r: f32, c: [u8; 3], alpha: f32) {
    let s = cv.s;
    let (x, y, r) = (at.0 * s, at.1 * s, r * s);
    cv.shape(x - r, y - r, x + r, y + r, c, (alpha.clamp(0.0, 1.0) * 255.0) as u8, move |px, py| (px - x).hypot(py - y) - r);
}

fn ring(cv: &mut Canvas, at: (f32, f32), r: f32, thick: f32, c: [u8; 3], alpha: f32) {
    let s = cv.s;
    let (x, y, r, half) = (at.0 * s, at.1 * s, r * s, (thick * s / 2.0).max(0.5));
    cv.shape(x - r, y - r, x + r, y + r, c, (alpha.clamp(0.0, 1.0) * 255.0) as u8, move |px, py| ((px - x).hypot(py - y) - r).abs() - half);
}

/// Words in as many lines as they need, `most` at the most.
fn folded(f: &Font, text: &str, size: f32, room: f32, most: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![String::new()];
    for word in text.split_whitespace() {
        let full = out.len() == most;
        let line = out.last_mut().expect("never empty");
        let with = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if width(f, &with, size) <= room || line.is_empty() {
            *line = with;
        } else if full {
            line.push('\u{2026}');
            break;
        } else {
            out.push(word.to_owned());
        }
    }
    // One word alone can still be too long.
    for line in &mut out {
        while width(f, line, size) > room && line.chars().count() > 2 {
            line.pop();
            line.pop();
            line.push('\u{2026}');
        }
    }
    out
}

/// One card. `k` is how far it has come up, 0 to 1.
pub fn card(look: &Look, c: &Card, k: f32) -> Picture {
    let (s, f) = (look.scale, &look.fonts);
    let m = look.maker();
    let colour = mood(look, c.tone);
    let room = CARD - 34.0;
    let title = folded(&f.bold, &c.title, 21.0, room, 2);
    // First what goes where, then the picture that fits it.
    enum Row { Text(Vec<String>), Pair(Vec<String>, Vec<String>), Todo(bool, Vec<String>), Level(String, f32, Option<f32>) }
    let rows: Vec<(Row, f32)> = c.lines.iter().map(|l| match l {
        Says::Text(t) => {
            let t = folded(&f.text, t, 13.0, room, 2);
            let h = 17.0 * t.len() as f32 + 3.0;
            (Row::Text(t), h)
        }
        Says::Pair(a, b) => {
            let one = width(&f.text, a, 13.5) + width(&f.bold, b, 13.5) + 12.0 <= room;
            let (a, b) = if one { (vec![a.clone()], vec![b.clone()]) } else { (folded(&f.text, a, 13.5, room, 1), folded(&f.bold, b, 13.5, room - 10.0, 2)) };
            let h = if one { 20.0 } else { 18.0 * (1 + b.len()) as f32 + 3.0 };
            (Row::Pair(a, b), h)
        }
        Says::Todo(done, t) => {
            let t = folded(&f.text, t, 13.5, room - 22.0, 2);
            let h = 17.0 * t.len() as f32 + 4.0;
            (Row::Todo(*done, t), h)
        }
        Says::Level(name, v, mark) => (Row::Level(name.clone(), *v, *mark), 38.0),
    }).collect();
    let curves = if c.curves.is_empty() { 0.0 } else { 96.0 };
    let top = 30.0 + 25.0 * title.len() as f32;
    let high = top + rows.iter().map(|r| r.1).sum::<f32>() + curves + if rows.is_empty() && curves == 0.0 { 8.0 } else { 14.0 };
    let mut cv = Canvas::new((CARD * s) as usize, (high * s).ceil() as usize, s);
    let shown = (1.0 - (1.0 - k.clamp(0.0, 1.0)).powi(3)) * high;
    let plate = [0.0, 0.0, CARD, shown.max(8.0)];
    cv.bitten(plate, m, PILL, GROUND, None, &[]);
    cv.bitten(plate, m, colour, 210, Some(1.4), &[]);
    cv.round([7.0, 10.0, 3.0, (shown - 20.0).max(2.0)], 1.5, 1.5, colour, 255, None);
    if k < 0.7 {
        return look.finish.put(cv.pic, s);
    }
    let x = 19.0;
    cv.text(&f.text, x, 22.0, &c.over, 12.5, SOFT);
    let mut y = 45.0;
    for line in &title {
        cv.text(&f.bold, x, y, line, 21.0, if c.tone == Mood::Bad { [255, 214, 208] } else { WHITE });
        y += 25.0;
    }
    y = top + 13.0;
    for (row, h) in rows {
        match row {
            Row::Text(t) => for (n, line) in t.iter().enumerate() {
                cv.text(&f.text, x, y + 17.0 * n as f32, line, 13.0, SOFT);
            },
            Row::Pair(a, b) => {
                cv.text(&f.text, x, y, &a[0], 13.5, SOFT);
                if h <= 20.0 {
                    cv.text(&f.bold, CARD - 15.0 - width(&f.bold, &b[0], 13.5), y, &b[0], 13.5, WHITE);
                } else {
                    for (n, line) in b.iter().enumerate() {
                        cv.text(&f.bold, x + 10.0, y + 18.0 * (n + 1) as f32, line, 13.5, WHITE);
                    }
                }
            }
            Row::Todo(done, t) => {
                let c = if done { GREEN } else { SOFT };
                cv.round([x, y - 10.5, 12.0, 12.0], 3.0, 3.0, c, if done { 255 } else { 150 }, (!done).then_some(1.4));
                if done {
                    cv.line((x + 3.0, y - 4.5), (x + 5.4, y - 2.0), 1.8, INK);
                    cv.line((x + 5.4, y - 2.0), (x + 9.4, y - 7.6), 1.8, INK);
                }
                for (n, line) in t.iter().enumerate() {
                    cv.text(&f.text, x + 20.0, y + 17.0 * n as f32, line, 13.5, if done { SOFT } else { WHITE });
                }
            }
            Row::Level(name, v, mark) => {
                cv.text(&f.text, x, y, &name, 13.0, SOFT);
                let words = format!("{:.0}%", v * 100.0);
                cv.text(&f.bold, CARD - 15.0 - width(&f.bold, &words, 13.5), y, &words, 13.5, WHITE);
                cv.round([x, y + 7.0, room, 8.0], 4.0, 4.0, EDGE, 110, None);
                cv.round([x, y + 7.0, (room * v.clamp(0.0, 1.0)).max(6.0), 8.0], 4.0, 4.0, colour, 255, None);
                if let Some(at) = mark {
                    let at = x + room * at.clamp(0.0, 1.0);
                    cv.line((at, y + 3.5), (at, y + 18.5), 2.0, WHITE);
                }
            }
        }
        y += h;
    }
    if !c.curves.is_empty() {
        let (left, over, wide, deep) = (x, y - 6.0, room, 66.0);
        cv.round([left, over, wide, deep], 3.0, 3.0, EDGE, 40, None);
        for n in 1..3 {
            cv.round([left + wide * n as f32 / 3.0, over, 1.0, deep], 0.0, 0.0, EDGE, 90, None);
        }
        // The curves are drawn as the card comes up.
        let mut name_at = left;
        for curve in &c.curves {
            let c = match curve.name { "Shields" => CYAN, "Speed" => [170, 176, 200], _ => RED };
            let count = curve.points.len().max(2);
            let at = |i: usize| (left + wide * i as f32 / (count - 1) as f32, over + deep - 4.0 - curve.points[i].clamp(0.0, 1.0) * (deep - 8.0));
            for i in 1..curve.points.len() {
                cv.line(at(i - 1), at(i), 2.0, c);
            }
            name_at = cv.text(&f.bold, name_at, over + deep + 14.0, curve.name, 11.5, c) + 12.0;
        }
        cv.text(&f.text, CARD - 15.0 - width(&f.text, "30 s", 11.0), over + deep + 14.0, "30 s", 11.0, SOFT);
    }
    look.finish.put(cv.pic, s)
}

/// Cards on top of each other, the newest above, each as far up as it has come.
pub fn cards(cards: &[(Picture, f32)], gap: usize) -> Option<Picture> {
    let w = cards.iter().map(|c| c.0.w).max()?;
    let high = |c: &(Picture, f32)| (c.0.h as f32 * c.1.clamp(0.0, 1.0)) as usize;
    let h: usize = cards.iter().map(|c| high(c) + gap).sum();
    let mut all = Picture { w, h: h.max(1), rgba: vec![0; w * h.max(1) * 4] };
    let mut y = 0;
    for c in cards {
        let k = (c.1.clamp(0.0, 1.0) * 256.0) as u32;
        for row in 0..high(c) {
            let to = (y + row) * w * 4;
            for (to, from) in all.rgba[to..to + c.0.w * 4].chunks_exact_mut(4).zip(c.0.rgba[row * c.0.w * 4..].chunks_exact(4)) {
                to.copy_from_slice(&[from[0], from[1], from[2], (u32::from(from[3]) * k >> 8) as u8]);
            }
        }
        y += high(c) + gap;
    }
    Some(all)
}

pub const TITLE: (f32, f32) = (980.0, 150.0);

/// A place's name, letter by letter from the middle, and away again.
pub fn title(look: &Look, title: &Title, t: f32) -> Picture {
    let (s, f) = (look.scale, &look.fonts);
    let mut cv = Canvas::new((TITLE.0 * s) as usize, (TITLE.1 * s) as usize, s);
    let name = title.name.to_uppercase();
    let mut size = 74.0;
    // Spread out as on a film's opening, and a little more all the time.
    let gap = |size: f32| size * (0.13 + 0.012 * t);
    let wide = |size: f32| name.chars().map(|c| f.word.metrics(c, size).advance_width + gap(size)).sum::<f32>() - gap(size);
    while wide(size) > TITLE.0 - 40.0 && size > 30.0 {
        size -= 4.0;
    }
    let (mid, base) = (TITLE.0 / 2.0, 92.0);
    let mut x = mid - wide(size) / 2.0;
    let k = (t / 0.9).clamp(0.0, 1.0);
    for c in name.chars() {
        let w = f.word.metrics(c, size).advance_width;
        let far = ((x + w / 2.0 - mid) / (TITLE.0 / 2.0)).abs();
        if far <= k * 1.1 {
            let mut b = [0; 4];
            let word = c.encode_utf8(&mut b);
            cv.text(&f.word, x + 2.0, base + 2.0, word, size, INK);
            cv.text(&f.word, x, base, word, size, WHITE);
        }
        x += w + gap(size);
    }
    let line = 1.0 - (1.0 - k).powi(3);
    let half = (wide(size) / 2.0 + 10.0).max(90.0) * line;
    cv.round([mid - half, base + 11.0, half * 2.0, 2.0], 1.0, 1.0, look.accent, 230, None);
    if k > 0.5 {
        let shade = |cv: &mut Canvas, f: &Font, y: f32, text: &str, size: f32, c: [u8; 3]| {
            centred(cv, f, mid + 1.2, y + 1.2, text, size, INK);
            centred(cv, f, mid, y, text, size, c);
        };
        shade(&mut cv, &f.text, 26.0, &title.over, 17.0, SOFT);
        shade(&mut cv, &f.text, base + 34.0, &title.under, 17.0, look.accent);
    }
    faded(look.finish.put(cv.pic, s), ((5.5 - t) / 0.8).clamp(0.0, 1.0))
}

pub const JUMP: (f32, f32) = (300.0, 300.0);

/// The two arcs that close and lock as the drive gets ready, and the ring that runs out on the way.
pub fn jump(look: &Look, j: &Jump, t: f32, since: f32) -> Picture {
    let (s, f) = (look.scale, &look.fonts);
    let mut cv = Canvas::new((JUMP.0 * s) as usize, (JUMP.1 * s) as usize, s);
    let at = (JUMP.0 / 2.0, JUMP.1 / 2.0);
    let locks = matches!(j, Jump::Load { ready: true, .. });
    // It gives a little jump as it locks.
    let z = if locks && since < 0.3 { 1.0 + 0.08 * (since / 0.3 * PI).sin() } else { 1.0 };
    dot(&mut cv, at, 118.0 * z, PILL, 0.70);
    let bow = |cv: &mut Canvas, r: f32, thick: f32, v: f32, c: [u8; 3]| {
        ring(cv, at, r * z, thick, EDGE, 0.32);
        if v > 0.004 {
            cv.arc(Bow { at, to: -PI / 2.0, half: PI * v.min(0.9999), r: ((r - thick / 2.0) * z, (r + thick / 2.0) * z) }, c, 245);
        }
    };
    let (big, mut small, below, mut colour): (String, String, &str, _);
    (small, colour) = (String::new(), SOFT);
    match j {
        Jump::Load { spool, calibration, ready, to } => {
            let blink = if *ready { 0.75 + 0.25 * (t * TAU * 0.9).sin() } else { 1.0 };
            let main = if *ready { GREEN.map(|c| (f32::from(c) * blink) as u8) } else { look.accent };
            bow(&mut cv, 106.0, 11.0, *spool, main);
            bow(&mut cv, 89.0, 7.0, *calibration, if *ready { main } else { [143, 216, 255] });
            big = if *ready { "Ready".into() } else if *spool < 0.995 { "Spooling".into() } else { "Calibrating".into() };
            small = if *ready { "R2 to go".into() } else { format!("{:.0}%", (spool + calibration) * 50.0) };
            if *ready {
                colour = GREEN;
                let run = (t * 0.7).fract();
                ring(&mut cv, at, 113.0 + 20.0 * run, 2.0, GREEN, (1.0 - run) * 0.7);
            }
            below = to;
        }
        Jump::Go { left, of, to } => {
            let v = left.map_or(1.0, |l| if *of > 0.5 { l / of } else { 1.0 });
            bow(&mut cv, 106.0, 11.0, v, GREEN);
            // Light runs inwards round the ring, faster at first.
            for n in 0..10 {
                let a = t * 1.7 + n as f32 * TAU / 10.0;
                let p = |r: f32| (at.0 + a.cos() * r, at.1 + a.sin() * r);
                stroke(&mut cv, p(80.0), p(90.0), 2.0, [190, 225, 255], 0.55);
            }
            let secs = left.map(|l| l.ceil().max(0.0) as u32);
            big = secs.map_or("Jumping".into(), |s| if s >= 60 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{s} s") });
            small = if to.is_empty() { String::new() } else { "to".into() };
            below = to;
        }
        Jump::There(to) => {
            bow(&mut cv, 106.0, 11.0, 1.0, GREEN);
            let run = (since / 0.7).min(1.0);
            ring(&mut cv, at, 113.0 + 30.0 * run, 3.0, GREEN, 1.0 - run);
            big = "Arrived".into();
            below = to;
        }
    }
    centred(&mut cv, &f.bold, at.0, at.1 + 4.0, &big, if big.len() > 7 { 25.0 } else { 33.0 }, WHITE);
    centred(&mut cv, &f.text, at.0, at.1 + 28.0, &small, 17.0, colour);
    for (n, line) in folded(&f.text, below, 14.0, 138.0, 2).iter().enumerate() {
        centred(&mut cv, &f.text, at.0, at.1 + 48.0 + 16.0 * n as f32, line, 14.0, SOFT);
    }
    look.finish.put(cv.pic, s)
}

pub const CELL: (f32, f32) = (136.0, 152.0);

/// What the small instruments remember between two pictures.
#[derive(Clone, Copy, Debug, Default)]
pub struct Memory {
    pub t: f32,
    pub pull: f32,
    /// How long ago the last shot was.
    pub shot: f32,
    pub nod: sway::Spring,
    pub shake: sway::Spring,
    pub noise: f32,
    /// Where in a beat the heart is, 0 to 1 and on.
    pub beat: f32,
}

/// The instruments side by side.
pub fn side(look: &Look, all: &[Gadget], m: &Memory) -> Option<Picture> {
    if all.is_empty() {
        return None;
    }
    let s = look.scale;
    let gap = 8.0;
    let wide = all.len() as f32 * (CELL.0 + gap) - gap;
    let mut cv = Canvas::new((wide * s) as usize, (CELL.1 * s) as usize, s);
    for (n, g) in all.iter().enumerate() {
        let x = n as f32 * (CELL.0 + gap) + CELL.0 / 2.0;
        gadget(&mut cv, look, g, (x, 68.0), m);
    }
    Some(look.finish.put(cv.pic, s))
}

fn gadget(cv: &mut Canvas, look: &Look, g: &Gadget, at: (f32, f32), m: &Memory) {
    let f = &look.fonts;
    let name = |cv: &mut Canvas, text: &str, c: [u8; 3]| centred(cv, &f.text, at.0, 148.0, text, 12.0, c);
    if !matches!(g, Gadget::Bobble | Gadget::Heart(_)) {
        dot(cv, at, 64.0, PILL, 0.62);
    }
    match g {
        Gadget::Trigger { wall, .. } => {
            let (from, all) = (PI * 0.75, PI * 1.5);
            let hot = m.shot < 0.12;
            for n in 0..30 {
                let v = (n as f32 + 0.5) / 30.0;
                let a = from + all * v;
                let near = wall.is_some_and(|w| (v - w).abs() < 0.022);
                let c = if hot { WHITE } else if near { AMBER } else if v < m.pull { look.accent } else { EDGE };
                let (r0, r1) = if near { (48.0, 64.0) } else { (51.0, 61.0) };
                stroke(cv, (at.0 + a.cos() * r0, at.1 + a.sin() * r0), (at.0 + a.cos() * r1, at.1 + a.sin() * r1), 3.4, c, if v < m.pull || near || hot { 1.0 } else { 0.45 });
            }
            centred(cv, &f.key, at.0, at.1 + 4.0, "R2", 26.0, WHITE);
            let near = wall.is_some_and(|w| m.pull > w - 0.1 && m.pull < w);
            let (word, c) = if hot { ("Fire".to_owned(), AMBER) } else if near { ("at the wall".to_owned(), AMBER) } else if m.pull > 0.02 { (format!("{:.0}%", m.pull * 100.0), SOFT) } else { ("rest".to_owned(), SOFT) };
            centred(cv, &f.text, at.0, at.1 + 23.0, &word, 13.0, c);
        }
        Gadget::Bobble => bobble(cv, look, at, m),
        Gadget::Holo { kind, faces, hull, off } => {
            holo(cv, look, at, outline(*kind), faces, *hull, *off, m.t);
            if let Some(h) = hull {
                name(cv, &format!("Hull {:.0}%", h * 100.0), if *h < 0.5 { AMBER } else { SOFT });
            }
        }
        Gadget::Noise(_) => {
            // Circles run out as far as you can be heard.
            let v = m.noise;
            let c = if v > 0.7 { RED } else if v > 0.35 { AMBER } else { GREEN };
            for n in 0..3 {
                let k = ((m.t * 0.9 + n as f32 / 3.0).fract()) * v;
                ring(cv, at, 8.0 + 52.0 * k, 2.0, c, (1.0 - k / v.max(0.01)) * 0.8);
            }
            ring(cv, at, 8.0 + 52.0 * v, 2.6, c, 0.95);
            dot(cv, at, 5.0, WHITE, 1.0);
            name(cv, if v > 0.7 { "Loud" } else if v > 0.35 { "Heard nearby" } else if v > 0.08 { "Quiet" } else { "Silent" }, c);
        }
        Gadget::Halo { kind, seen } => halo(cv, look, at, outline(*kind), seen, m.t),
        Gadget::Heart(bpm) => {
            let rush = ((bpm - 70.0) / 90.0).clamp(0.0, 1.0);
            let c = mix(look.accent, RED, rush);
            cv.round([at.0 - 66.0, 30.0, 132.0, 74.0], 6.0, 6.0, PILL, 150, None);
            // The trace runs through, two beats long, brightest where it is drawn now.
            let line = |u: f32| {
                let p = u.rem_euclid(1.0);
                let bump = |c: f32, w: f32, h: f32| h * (-((p - c) / w).powi(2)).exp();
                bump(0.18, 0.035, 0.16) - bump(0.27, 0.012, 0.18) + bump(0.30, 0.014, 1.0) - bump(0.335, 0.014, 0.30) + bump(0.55, 0.06, 0.24)
            };
            let (left, wide, mid) = (at.0 - 62.0, 124.0, 78.0);
            let head = (m.beat / 2.0).fract();
            let mut last = None;
            for n in 0..=62 {
                let k = n as f32 / 62.0;
                // How long ago this spot was drawn.
                let age = (head - k).rem_euclid(1.0);
                let u = m.beat - age * 2.0;
                let p = (left + wide * k, mid - 34.0 * line(u));
                if let Some(was) = last.filter(|_| age < 0.92) {
                    stroke(cv, was, p, 2.2, c, 1.0 - age * 0.85);
                }
                last = Some(p);
            }
            let x = left + wide * head;
            dot(cv, (x, mid - 34.0 * line(m.beat)), 3.2, WHITE, 1.0);
            let words = format!("{bpm:.0}");
            let w = width(&f.bold, &words, 24.0) + 5.0 + width(&f.text, "bpm", 12.0);
            let x = cv.text(&f.bold, at.0 - w / 2.0, 128.0, &words, 24.0, WHITE);
            cv.text(&f.text, x + 5.0, 128.0, "bpm", 12.0, SOFT);
        }
    }
}

fn mix(a: [u8; 3], b: [u8; 3], k: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (f32::from(a[i]) * (1.0 - k) + f32::from(b[i]) * k) as u8)
}

/// A pilot on the dashboard whose head goes with every turn.
fn bobble(cv: &mut Canvas, look: &Look, at: (f32, f32), m: &Memory) {
    let c = look.accent;
    let dark = mix(c, INK, 0.72);
    let (lean, nod) = (m.shake.at.clamp(-1.0, 1.0), m.nod.at.clamp(-1.0, 1.0));
    let foot = (at.0, 142.0);
    // The base, the body, a neck that bends, and a helmet far too large.
    cv.round([foot.0 - 30.0, foot.1 - 8.0, 60.0, 9.0], 4.0, 4.0, dark, 255, None);
    cv.round([foot.0 - 30.0, foot.1 - 8.0, 60.0, 9.0], 4.0, 4.0, c, 200, Some(1.4));
    let chest = (at.0 + lean * 3.0, 112.0);
    for side in [-1.0, 1.0] {
        cv.line((chest.0 + side * 15.0, chest.1 - 4.0), (chest.0 + side * 22.0, chest.1 + 14.0), 8.0, mix(c, INK, 0.45));
        cv.line((chest.0 + side * 7.0, chest.1 + 10.0), (foot.0 + side * 9.0, foot.1 - 6.0), 10.0, mix(c, INK, 0.45));
    }
    cv.round([chest.0 - 17.0, chest.1 - 13.0, 34.0, 32.0], 9.0, 6.0, mix(c, INK, 0.30), 255, None);
    cv.round([chest.0 - 9.0, chest.1 - 5.0, 18.0, 9.0], 2.0, 2.0, dark, 255, None);
    let head = (at.0 + lean * 26.0, 62.0 + nod * 10.0 + lean.abs() * 5.0);
    for n in 0..5 {
        let k = n as f32 / 4.0;
        let p = (chest.0 + (head.0 - chest.0) * k * 0.55, chest.1 - 14.0 + (head.1 + 30.0 - chest.1 + 14.0) * k);
        cv.round([p.0 - 6.0, p.1 - 1.5, 12.0, 3.0], 1.5, 1.5, SOFT, 220, None);
    }
    dot(cv, head, 35.0, mix(c, INK, 0.18), 1.0);
    ring(cv, head, 35.0, 2.0, mix(c, WHITE, 0.4), 0.9);
    // The visor looks where the head goes.
    let v = (head.0 + lean * 8.0, head.1 + 2.0 + nod * 4.0);
    cv.round([v.0 - 24.0, v.1 - 14.0, 48.0, 28.0], 14.0, 14.0, INK, 255, None);
    cv.round([v.0 - 24.0, v.1 - 14.0, 48.0, 28.0], 14.0, 14.0, c, 170, Some(1.6));
    stroke(cv, (v.0 - 14.0, v.1 - 6.0), (v.0 - 3.0, v.1 - 8.0), 3.0, WHITE, 0.7);
    cv.line((head.0 + 26.0, head.1 - 22.0), (head.0 + 33.0, head.1 - 38.0), 2.0, SOFT);
    dot(cv, (head.0 + 33.0, head.1 - 39.0), 3.0, RED, 0.9);
}

/// Your craft as a wire model, turning, with its shields as arcs about it.
#[allow(clippy::too_many_arguments)]
fn holo(cv: &mut Canvas, look: &Look, at: (f32, f32), plan: Vec<(f32, f32)>, faces: &[f32], hull: Option<f32>, off: bool, t: f32) {
    let (sy, cy) = (t * 0.55).sin_cos();
    let (sx, cx) = 0.62f32.sin_cos();
    let see = |x: f32, y: f32, z: f32| {
        let (a, b) = (x * cy + z * sy, -x * sy + z * cy);
        let (y, d) = (y * cx - b * sx, y * sx + b * cx);
        let k = 260.0 / (260.0 + d);
        ((at.0 + a * k, at.1 + y * k), d)
    };
    let colour = match hull {
        Some(h) if h < 0.35 => RED,
        Some(h) if h < 0.75 => AMBER,
        _ => mix(look.accent, WHITE, 0.35),
    };
    let mut edge = |a: (f32, f32, f32), b: (f32, f32, f32), thick: f32| {
        let ((p, d1), (q, d2)) = (see(a.0, a.1, a.2), see(b.0, b.1, b.2));
        stroke(cv, p, q, thick, colour, 0.85 - (d1 + d2) / 180.0);
    };
    let n = plan.len();
    let long = plan.iter().map(|p| p.1.abs()).fold(1.0, f32::max);
    // The ridge above and the keel below, higher towards the middle.
    let rise = |p: &(f32, f32)| -> f32 { 3.0 + 8.0 * (1.0 - (p.1 / long).powi(2)).max(0.0) };
    for i in 0..n {
        let (a, b) = (plan[i], plan[(i + 1) % n]);
        edge((a.0, 0.0, a.1), (b.0, 0.0, b.1), 1.6);
        if i % 2 == 0 {
            edge((a.0, 0.0, a.1), (a.0 * 0.25, -rise(&a), a.1 * 0.8), 1.0);
            edge((a.0, 0.0, a.1), (a.0 * 0.35, 5.0, a.1 * 0.7), 0.8);
        }
    }
    let spine: Vec<(f32, f32, f32)> = (0..7).map(|i| (i as f32 / 3.0 - 1.0) * long * 0.8).map(|z| (0.0, -rise(&(0.0, z)), z)).collect();
    for w in spine.windows(2) {
        edge(w[0], w[1], 1.5);
    }
    let count = faces.len().min(4);
    for (i, v) in faces.iter().take(count).enumerate() {
        let (to, half) = liquid::towards(i, count);
        let c = if off { EDGE } else { liquid::hue(look.accent, *v) };
        for r in [50.0, 55.0] {
            let mut last = None;
            for k in 0..=16 {
                let a = to + half * (k as f32 / 8.0 - 1.0);
                let (p, d) = see(a.cos() * r, 0.0, a.sin() * r);
                if let Some(was) = last {
                    stroke(cv, was, p, 2.4, c, if *v < 0.02 { 0.14 } else { (0.35 + 0.6 * v) * (0.9 - d / 160.0) });
                }
                last = Some(p);
            }
        }
    }
}

/// From how far they see you: the ring for those who only listen, the shape for a ping, on a scale that never lies
/// about which is more.
fn halo(cv: &mut Canvas, look: &Look, at: (f32, f32), plan: Vec<(f32, f32)>, seen: &Seen, t: f32) {
    let f = &look.fonts;
    // 30 km are at the rim; near ones are spread out.
    let far_at = |m: f32| 14.0 + 48.0 * (m / 30_000.0).clamp(0.0, 1.0).powf(0.6);
    for km in [5.0, 15.0] {
        ring(cv, at, far_at(km * 1000.0), 1.0, EDGE, 0.5);
    }
    let r = far_at(seen.quiet);
    let c = if seen.quiet > 15_000.0 { RED } else if seen.quiet > 6_000.0 { AMBER } else { GREEN };
    let breath = 1.0 + 0.02 * (t * 2.0).sin();
    dot(cv, at, r * breath, c, 0.13);
    ring(cv, at, r * breath, 2.2, c, 0.95);
    let [side, front, _] = seen.ping.map(far_at);
    let mut last = None;
    for n in 0..=40 {
        let a = n as f32 / 40.0 * TAU;
        let p = (at.0 + a.cos() * side, at.1 + a.sin() * front);
        if let Some(was) = last {
            stroke(cv, was, p, 1.6, look.accent, 0.9);
        }
        last = Some(p);
    }
    let k = 0.24;
    for i in 0..plan.len() {
        let (a, b) = (plan[i], plan[(i + 1) % plan.len()]);
        stroke(cv, (at.0 + a.0 * k, at.1 + a.1 * k), (at.0 + b.0 * k, at.1 + b.1 * k), 1.3, WHITE, 1.0);
    }
    centred(cv, &f.text, at.0, 148.0, &if seen.quiet < 50.0 { "Dark".to_owned() } else { format!("Seen from {}", far(seen.quiet)) }, 12.0, c);
}

const LAMPS: [&str; 10] = ["POWER", "WEAPONS", "ENGINES", "SHIELDS", "COOLING", "QUANTUM", "RADAR", "NEAR", "HIT", "MISSILE"];

/// The row of ten warning lamps: dark while all is well, amber and red as the game has them.
pub fn lamps(look: &Look, on: &[i32; 10], t: f32) -> Picture {
    let (s, f) = (look.scale, &look.fonts);
    let (w, h, gap) = (76.0, 26.0, 4.0);
    let mut cv = Canvas::new(((w + gap) * 10.0 * s) as usize, (h * s) as usize, s);
    for (n, (name, v)) in LAMPS.iter().zip(on).enumerate() {
        let x = n as f32 * (w + gap);
        let m = Maker { cut: (4.0, 4.0), ..look.maker() };
        // 3 and 5 flash in the game, 4 and 6 are steady. Slower than two a second here, for the eyes' sake.
        let lit = *v >= 3 && (*v == 4 || *v == 6 || crate::beat::of(t * 1.6) < 0.62);
        let c = if *v >= 5 { RED } else { AMBER };
        cv.bitten([x, 0.0, w, h], m, if lit { c } else { PILL }, if lit { 240 } else { 130 }, None, &[]);
        cv.bitten([x, 0.0, w, h], m, if *v >= 3 { c } else { EDGE }, if *v >= 3 { 255 } else { 90 }, Some(1.2), &[]);
        let ink = if lit { INK } else if *v >= 3 { c } else { mix(PILL, EDGE, 0.75) };
        centred(&mut cv, &f.bold, x + w / 2.0, 17.5, name, 11.5, ink);
    }
    cv.pic
}

pub const SCALES: (f32, f32) = (760.0, 330.0);

/// Speed on the left, height on the right and the compass above, all rolling past their needle.
pub fn scales(look: &Look, v: &Scales) -> Picture {
    let (s, f) = (look.scale, &look.fonts);
    let mut cv = Canvas::new((SCALES.0 * s) as usize, (SCALES.1 * s) as usize, s);
    let m = look.maker();
    let (top, high) = (62.0, 240.0);
    let mut roll = |x: f32, side: f32, value: f32, step: f32, unit: &str, most: f32| {
        let (wide, mid) = (78.0, top + high / 2.0);
        let left = if side < 0.0 { x } else { x - wide };
        cv.bitten([left, top, wide, high], m, PILL, 120, None, &[]);
        let line = 15.5;
        let first = (value / step).floor() - 8.0;
        for n in 0..18 {
            let mark = (first + n as f32) * step;
            let y = mid - (mark - value) / step * line;
            if mark < 0.0 || y < top + 8.0 || y > top + high - 8.0 {
                continue;
            }
            let a = 1.0 - ((y - mid).abs() / (high / 2.0)).powi(2);
            let whole = (mark / step).round() as i64 % 5 == 0;
            let long = if whole { 14.0 } else { 7.0 };
            let edge = if side < 0.0 { left + wide } else { left };
            let c = if most > 0.0 && mark > most * 0.98 { RED } else { SOFT };
            stroke(&mut cv, (edge, y), (edge + side * long, y), 1.6, c, a);
            if whole && (y - mid).abs() > 17.0 {
                let text = if mark >= 10_000.0 { format!("{:.0}k", mark / 1000.0) } else { format!("{mark:.0}") };
                let c = c.map(|v| (f32::from(v) * (0.4 + 0.6 * a)) as u8);
                let w = width(&f.text, &text, 13.5);
                cv.text(&f.text, if side < 0.0 { edge - 20.0 - w } else { edge + 20.0 }, y + 4.8, &text, 13.5, c);
            }
        }
        let small = Maker { cut: (m.cut.0.min(5.0), m.cut.1.min(5.0)), ..m };
        let plate = [left - 6.0, mid - 16.0, wide + 12.0, 32.0];
        cv.bitten(plate, small, INK, 240, None, &[]);
        cv.bitten(plate, small, look.accent, 255, Some(1.6), &[]);
        let (text, unit) = if unit == "m" { metres(value) } else { (format!("{value:.0}"), "m/s") };
        let w = width(&f.bold, &text, 20.0) + 4.0 + width(&f.text, unit, 11.5);
        let from = cv.text(&f.bold, left + wide / 2.0 - w / 2.0, mid + 7.0, &text, 20.0, WHITE);
        cv.text(&f.text, from + 4.0, mid + 7.0, unit, 11.5, SOFT);
    };
    roll(8.0, -1.0, v.speed.max(0.0), 10.0, "m/s", v.most);
    if let Some(h) = v.height {
        let step = match h { h if h < 300.0 => 10.0, h if h < 3_000.0 => 50.0, h if h < 30_000.0 => 500.0, _ => 5_000.0 };
        roll(SCALES.0 - 8.0, 1.0, h.max(0.0), step, "m", 0.0);
    }
    if let Some(head) = v.heading {
        let (mid, wide, y) = (SCALES.0 / 2.0, 330.0, 8.0);
        cv.bitten([mid - wide / 2.0, y, wide, 34.0], m, PILL, 120, None, &[]);
        let each = 5.2;
        let first = (head / 5.0).floor() as i32 - 6;
        for n in 0..14 {
            let d = (first + n) * 5;
            let x = mid + (d as f32 - head) * each;
            let k = (x - mid).abs() / (wide / 2.0 - 8.0);
            if k > 1.0 {
                continue;
            }
            let a = 1.0 - k * k;
            let whole = d.rem_euclid(15) == 0;
            stroke(&mut cv, (x, y + 34.0), (x, y + if whole { 24.0 } else { 28.0 }), 1.5, SOFT, a);
            if whole && k < 0.86 {
                let d = d.rem_euclid(360);
                let (text, c) = match d { 0 => ("N".to_owned(), look.accent), 90 => ("E".to_owned(), look.accent), 180 => ("S".to_owned(), look.accent), 270 => ("W".to_owned(), look.accent), d => (format!("{d:03}"), SOFT) };
                centred(&mut cv, &f.text, x, y + 18.0, &text, 13.0, c.map(|v| (f32::from(v) * (0.35 + 0.65 * a)) as u8));
            }
        }
        cv.line((mid, y + 36.0), (mid - 6.0, y + 45.0), 2.0, look.accent);
        cv.line((mid, y + 36.0), (mid + 6.0, y + 45.0), 2.0, look.accent);
    }
    look.finish.put(cv.pic, s)
}

pub const AIM: (f32, f32) = (560.0, 560.0);

/// Where a blow came from, as a bow about the middle of your view, and its spark on the way down to your hand.
pub fn blow(look: &Look, b: &Blow, since: f32, (bow, spark): (bool, bool)) -> Picture {
    let s = look.scale;
    let mut cv = Canvas::new((AIM.0 * s) as usize, (AIM.1 * s) as usize, s);
    let at = (AIM.0 / 2.0, AIM.1 / 2.0);
    // Straight ahead is up.
    let to = b.from.map(|d| d.to_radians() - PI / 2.0);
    let left = (1.0 - since / 1.4).clamp(0.0, 1.0);
    if bow {
        let push = 14.0 * (1.0 - (since / 0.18).min(1.0));
        let half = 0.30 + 0.35 * b.hard;
        match to {
            Some(to) => {
                for (r, thick, a) in [(172.0, 5.0 + 9.0 * b.hard, 1.0), (192.0, 2.0, 0.6)] {
                    cv.arc(Bow { at, to, half: half * if r > 180.0 { 0.7 } else { 1.0 }, r: (r + push, r + push + thick) }, mix(RED, WHITE, (0.7 - since * 3.0).max(0.0)), (left * a * 235.0) as u8);
                }
            }
            None => ring(&mut cv, at, 178.0 + push, 3.0 + 5.0 * b.hard, RED, left * 0.75),
        }
    }
    if spark && since < 0.55 {
        let side = to.map_or(0.0, |a| a.cos());
        let from = to.map_or((at.0, at.1 - 170.0), |a| (at.0 + a.cos() * 180.0, at.1 + a.sin() * 180.0));
        let hand = (at.0 + if side < -0.3 { -70.0 } else if side > 0.3 { 70.0 } else { 0.0 }, AIM.1 - 14.0);
        let bend = (from.0 + side * 60.0, (from.1 + hand.1) / 2.0 + 60.0);
        let along = |z: f32| {
            let m = 1.0 - z;
            (m * m * from.0 + 2.0 * m * z * bend.0 + z * z * hand.0, m * m * from.1 + 2.0 * m * z * bend.1 + z * z * hand.1)
        };
        let q = (since / 0.34).min(1.0).powf(1.4);
        for n in 0..16 {
            let z = q - n as f32 * 0.022;
            if z > 0.0 {
                let k = 1.0 - n as f32 / 16.0;
                dot(&mut cv, along(z), (3.0 + 6.0 * b.hard) * (0.35 + 0.65 * k), if n < 2 { [255, 243, 224] } else { [255, 141, 92] }, k * (1.0 - ((since - 0.34) / 0.2).clamp(0.0, 1.0)));
            }
        }
    }
    cv.pic
}

/// Frost, or the haze of heat, growing in from the edges of the whole view. A coarse picture: the window makes it large.
pub fn mist(size: (usize, usize), hot: bool, much: f32) -> Picture {
    let (w, h) = size;
    let mut p = Picture { w, h, rgba: vec![0; w * h * 4] };
    // Smooth noise from a few layers of one table.
    let cell = |x: i32, y: i32| {
        let n = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u32;
        let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65_535.0
    };
    let soft = |x: f32, y: f32| {
        let (xi, yi) = (x.floor(), y.floor());
        let ease = |v: f32| v * v * (3.0 - 2.0 * v);
        let (fx, fy) = (ease(x - xi), ease(y - yi));
        let (xi, yi) = (xi as i32, yi as i32);
        let top = cell(xi, yi) * (1.0 - fx) + cell(xi + 1, yi) * fx;
        top * (1.0 - fy) + (cell(xi, yi + 1) * (1.0 - fx) + cell(xi + 1, yi + 1) * fx) * fy
    };
    let long = w.max(1) as f32;
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / long, y as f32 / long);
            let (dx, dy) = ((x as f32 / w as f32 - 0.5) * 2.0, (y as f32 / h as f32 - 0.5) * 2.0);
            // How near the edge, as on a rounded glass.
            let edge = (dx.abs().powf(3.2) + dy.abs().powf(3.2)).powf(1.0 / 3.2);
            let rough = soft(u * 10.0, v * 10.0) * 0.5 + soft(u * 27.0, v * 27.0) * 0.32 + soft(u * 70.0, v * 70.0) * 0.18;
            let reach = 1.02 - much * 0.42;
            let a = ((edge - reach + (rough - 0.5) * 0.36) / 0.30).clamp(0.0, 1.0);
            if a <= 0.0 {
                continue;
            }
            let grain = 0.72 + 0.42 * (soft(u * 62.0 + v * 21.0, v * 62.0 - u * 21.0) - 0.5) + 0.12 * (soft(u * 210.0, v * 210.0) - 0.5);
            let c = if hot { [255.0, 178.0, 110.0] } else { [214.0, 234.0, 250.0] };
            let i = (y * w + x) * 4;
            for k in 0..3 {
                p.rgba[i + k] = (c[k] * (0.86 + 0.14 * grain)).min(255.0) as u8;
            }
            p.rgba[i + 3] = (a * grain * if hot { 90.0 } else { 185.0 }) as u8;
        }
    }
    p
}

pub const TAPE: (f32, f32) = (92.0, 420.0);

/// The tape at the edge of the view: from how far you are seen, and by a ping from ahead.
pub fn tape(look: &Look, seen: &Seen) -> Picture {
    let (s, f) = (look.scale, &look.fonts);
    let mut cv = Canvas::new((TAPE.0 * s) as usize, (TAPE.1 * s) as usize, s);
    let (x, top, high) = (12.0, 24.0, 360.0);
    let at = |m: f32| top + high - high * (m / 30_000.0).clamp(0.0, 1.0).powf(0.6);
    cv.round([x, top, 7.0, high], 3.5, 3.5, PILL, 170, None);
    for km in [1.0, 5.0, 10.0, 20.0, 30.0] {
        let y = at(km * 1000.0);
        cv.round([x + 9.0, y - 0.7, 6.0, 1.4], 0.0, 0.0, SOFT, 190, None);
        cv.text(&f.text, x + 19.0, y + 4.2, &format!("{km:.0}"), 11.5, SOFT);
    }
    let c = if seen.quiet > 15_000.0 { RED } else if seen.quiet > 6_000.0 { AMBER } else { GREEN };
    let y = at(seen.quiet);
    cv.round([x, y, 7.0, top + high - y], 3.5, 3.5, c, 235, None);
    let words = if seen.quiet < 50.0 { "Dark".to_owned() } else { far(seen.quiet) };
    cv.round([x + 14.0, y - 11.0, width(&f.bold, &words, 13.0) + 12.0, 21.0], 4.0, 4.0, c, 255, None);
    cv.text(&f.bold, x + 20.0, y + 4.4, &words, 13.0, INK);
    let y = at(seen.ping[1]);
    cv.line((x - 8.0, y - 5.0), (x - 1.0, y), 2.0, look.accent);
    cv.line((x - 8.0, y + 5.0), (x - 1.0, y), 2.0, look.accent);
    centred(&mut cv, &f.text, 46.0, 14.0, "seen, km", 11.5, SOFT);
    centred(&mut cv, &f.text, 46.0, TAPE.1 - 14.0, if seen.by_heat { "by heat" } else { "by electrics" }, 11.5, SOFT);
    look.finish.put(cv.pic, s)
}
