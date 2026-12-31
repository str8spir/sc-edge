//! Tanks with something in them: a surface that tilts and sloshes, a lighter one behind it, and bubbles. Poured
//! into a finished picture, so that only this is drawn anew for every step of a movement. What is bright in the
//! picture, the words and signs, stays in front of it.

use super::{change::Finish, dials, ring, Design, Detail, Parts, Picture};
use crate::sway::{self, Spring};
use std::f32::consts::{PI, TAU};

/// What it is in, in units of the design.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Disc { at: (f32, f32), r: f32 },
    /// The left half of a disc, -1, or its right one, 1.
    Half { at: (f32, f32), r: f32, side: f32 },
    /// Part of a ring: towards `to`, `half` an angle to each side.
    Wedge { at: (f32, f32), to: f32, half: f32, r: (f32, f32) },
    Tube([f32; 4]),
    /// The rim alone: a ring, or its left half, -1, or right one, 1; 0 is all of it.
    Rim { at: (f32, f32), r: (f32, f32), side: f32 },
    /// Straight edges from corner to corner, about a middle.
    Hull { at: (f32, f32), corners: Vec<(f32, f32)> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vessel {
    pub shape: Shape,
    /// How full, 0 to 1, and how full it was: what is just lost stays pale for a moment.
    pub level: f32,
    pub was: f32,
    pub colour: [u8; 3],
    /// Tells its waves from its neighbour's.
    pub seed: f32,
    /// How much of the picture's dark ground it hides, 0 to 1.
    pub thick: f32,
    /// Only where the picture has something: it comes and goes with what it is in.
    pub within: bool,
    /// A dashed line where it will stand in a minute.
    pub soon: Option<f32>,
    /// Poured on bright paper: there the words are what is dark.
    pub paper: bool,
}

pub const HYDROGEN: [u8; 3] = [64, 224, 208];
pub const QUANTUM: [u8; 3] = [140, 155, 255];
const AMBER: [u8; 3] = [255, 178, 56];
const RED: [u8; 3] = [255, 82, 70];

/// The colour of what a tank holds, by its name.
pub fn of(name: &str) -> [u8; 3] {
    match name {
        "Quantum" => QUANTUM,
        "Water" => [70, 160, 255],
        "Health" => [96, 214, 130],
        "Oxygen" => [170, 226, 255],
        "Hull" => [160, 185, 205],
        _ => HYDROGEN,
    }
}

/// The colour of a level: its own, until little is left.
pub fn hue(own: [u8; 3], level: f32) -> [u8; 3] {
    if level < 0.10 { RED } else if level < 0.25 { AMBER } else { own }
}

/// How far a point is outside an edge from `a` to `b`, and whether a line to the right crosses it.
fn edge(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> (f32, bool) {
    let (d, e) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let k = ((e.0 * d.0 + e.1 * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-6)).clamp(0.0, 1.0);
    let far = (e.0 - d.0 * k).hypot(e.1 - d.1 * k);
    (far, (a.1 > p.1) != (b.1 > p.1) && p.0 < d.0 * (p.1 - a.1) / d.1 + a.0)
}

impl Shape {
    /// Left, top, right, bottom.
    pub fn around(&self) -> [f32; 4] {
        match self {
            Shape::Disc { at, r } => [at.0 - r, at.1 - r, at.0 + r, at.1 + r],
            Shape::Half { at, r, side } => [at.0 + (side - 1.0) / 2.0 * r, at.1 - r, at.0 + (side + 1.0) / 2.0 * r, at.1 + r],
            Shape::Rim { at, r, side } => [at.0 + if *side > 0.0 { 0.0 } else { -r.1 }, at.1 - r.1, at.0 + if *side < 0.0 { 0.0 } else { r.1 }, at.1 + r.1],
            Shape::Tube([x, y, w, h]) => [*x, *y, x + w, y + h],
            Shape::Hull { at, corners } => corners.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, c| {
                let (x, y) = (at.0 + c.0, at.1 + c.1);
                [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
            }),
            Shape::Wedge { at, to, half, r } => (0..=24).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, n| {
                let (sin, cos) = (to + half * (n as f32 / 12.0 - 1.0)).sin_cos();
                [r.0, r.1].iter().fold(b, |b, r| {
                    let (x, y) = (at.0 + cos * r, at.1 + sin * r);
                    [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
                })
            }),
        }
    }

    /// How far a point is from the edge, below zero inside.
    pub fn far(&self, x: f32, y: f32) -> f32 {
        match self {
            Shape::Disc { at, r } => (x - at.0).hypot(y - at.1) - r,
            Shape::Half { at, r, side } => ((x - at.0).hypot(y - at.1) - r).max(1.2 - (x - at.0) * side),
            Shape::Rim { at, r, side } => {
                let far = (x - at.0).hypot(y - at.1);
                let ring = (far - (r.0 + r.1) / 2.0).abs() - (r.1 - r.0) / 2.0;
                if *side == 0.0 { ring } else { ring.max(1.2 - (x - at.0) * side) }
            }
            Shape::Tube([l, t, w, h]) => {
                let r = w.min(*h) / 2.0;
                let (qx, qy) = ((x - l - w / 2.0).abs() - w / 2.0 + r, (y - t - h / 2.0).abs() - h / 2.0 + r);
                qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
            }
            Shape::Wedge { at, to, half, r } => {
                const ROUND: f32 = 4.0;
                let (dx, dy) = (x - at.0, y - at.1);
                let ((sin, cos), (hs, hc)) = (to.sin_cos(), half.sin_cos());
                let (along, over) = (dx * cos + dy * sin, dy * cos - dx * sin);
                let far = dx.hypot(dy);
                let (qx, qy) = (over.abs() * hc - along * hs + ROUND, (far - r.1).max(r.0 - far) + ROUND);
                qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - ROUND
            }
            Shape::Hull { at, corners } => {
                let p = (x - at.0, y - at.1);
                let (mut near, mut inside) = (f32::MAX, false);
                for (n, a) in corners.iter().enumerate() {
                    let (far, crosses) = edge(p, *a, corners[(n + 1) % corners.len()]);
                    near = near.min(far);
                    inside ^= crosses;
                }
                if inside { -near } else { near }
            }
        }
    }
}

/// How everything that is liquid sloshes now: one for all tanks, as they are in one craft.
#[derive(Clone, Debug, Default)]
pub struct Wave {
    /// The slope of the surfaces.
    tilt: Spring,
    /// How stirred up they are, 0 to about 1.
    pub stir: f32,
    hits: Option<u32>,
    t: f32,
}

impl Wave {
    /// Moves on by so many seconds.
    pub fn step(&mut self, secs: f32) {
        let now = sway::now();
        self.t = (self.t + secs) % 1000.0;
        // Turning to the right, it climbs on the left; braking and boosting stir it.
        let to = now.turn * 0.42;
        let was = self.tilt.speed;
        self.tilt.step(secs, to, 0.85, 0.13);
        if self.hits.replace(now.hits).is_some_and(|h| h != now.hits) {
            self.tilt.speed += now.blow * 5.0;
            self.stir = (self.stir + 0.5 * now.blow.abs() + 0.15).min(1.3);
        }
        let more = (self.tilt.speed - was).abs() * 0.10 + (now.push.abs() * 0.8 + now.lift.abs() * 0.5) * secs;
        self.stir = (self.stir * (-secs / 1.3).exp() + more).min(1.3);
        self.tilt.at = self.tilt.at.clamp(-0.8, 0.8);
    }

    /// Whether there is something to see at full speed, or only the slow swell of a tank at rest.
    pub fn lively(&self) -> bool {
        self.stir > 0.06 || self.tilt.speed.abs() > 0.05
    }

    /// How far above its middle line the surface is, at `x` units from the vessel's middle.
    fn rise(&self, x: f32, seed: f32, behind: bool) -> f32 {
        let (t, more) = (self.t, self.stir);
        let way = if behind { -1.0 } else { 1.0 };
        let shift = seed * 2.1 + if behind { 1.9 } else { 0.0 };
        let small = (x * 0.085 * way + t * 2.1 + shift).sin() * (0.8 + 2.6 * more) + (x * 0.19 * way - t * 3.3 + shift * 1.7).sin() * (0.35 + 1.5 * more);
        x * self.tilt.at * if behind { 0.72 } else { 1.0 } + small
    }
}

fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k)
}

/// Pours a vessel full. `s` pixels are a unit, `from` is where the picture begins in the design, in units, and `bow`
/// how many pixels lower a column stands than it would.
pub fn pour(pic: &mut Picture, s: f32, from: (f32, f32), v: &Vessel, w: &Wave, bow: &dyn Fn(usize) -> f32) {
    let [l, t, r, b] = v.shape.around();
    let (mid, high) = ((l + r) / 2.0, b - t);
    let (level, was) = (v.level.clamp(0.0, 1.0), v.was.clamp(0.0, 1.0).max(v.level));
    let base = v.colour.map(f32::from);
    // Deep down it is dark, so that words on it can be read; at the top the light falls in. A shallow one stays light.
    let (light, deep) = (mix(base, [255.0; 3], 0.12), mix(base, [4.0, 10.0, 24.0], 0.18 + 0.54 * (high / 130.0).min(1.0)));
    let shine = mix(base, [255.0; 3], 0.65);
    let lift = |x0: f32| ((x0 - from.0) * s).floor().max(0.0) as usize;
    let glass = matches!(v.shape, Shape::Rim { .. });
    let (x0, x1) = (lift(l), (((r - from.0) * s).ceil().max(0.0) as usize).min(pic.w));
    for px in x0..x1 {
        let x = (px as f32 + 0.5) / s + from.0;
        let bent = bow(px);
        // Full to the brim or empty there is no surface to be seen; in between it stays within the vessel.
        let calm = (level * 12.0).min((1.0 - level) * 12.0).clamp(0.0, 1.0);
        let at = |level: f32, behind: bool| b - level * high - w.rise(x - mid, v.seed, behind) * calm;
        let (top, back, old) = (at(level, false) - (1.0 - calm) * if level > 0.5 { 2.0 } else { -2.0 }, at(level, true), b - was * high);
        let y0 = ((t - from.1) * s + bent).floor().max(0.0) as usize;
        let y1 = (((b - from.1) * s + bent).ceil().max(0.0) as usize).min(pic.h);
        for py in y0..y1 {
            let y = (py as f32 + 0.5 - bent) / s + from.1;
            let out = v.shape.far(x, y) * s;
            if out >= 0.5 {
                continue;
            }
            let i = (py * pic.w + px) * 4;
            let own = [pic.rgba[i], pic.rgba[i + 1], pic.rgba[i + 2], pic.rgba[i + 3]];
            // What shines through: the words and signs are brighter than any ground.
            let bright = u32::from(own[0].max(own[1]).max(own[2])) * u32::from(own[3]) / 255;
            let free = if v.paper && own[3] > 40 { ((bright as f32 - 100.0) / 60.0).clamp(0.0, 1.0) } else { 1.0 - ((bright as f32 - 46.0) / 60.0).clamp(0.0, 1.0) };
            if free <= 0.0 {
                continue;
            }
            let (under, behind, gone) = ((y - top) * s, (y - back) * s, (y - old) * s);
            let wet = (under + 0.5).clamp(0.0, 1.0);
            let pale = (behind + 0.5).clamp(0.0, 1.0) * (1.0 - wet);
            let ghost = (gone + 0.5).clamp(0.0, 1.0) * (1.0 - wet) * if was > level + 0.004 { 1.0 } else { 0.0 };
            let cover = (0.5 - out).clamp(0.0, 1.0);
            // Along the glass it is a little lighter, more on the left where the light comes from.
            let rim = (1.0 + out / (2.2 * s)).clamp(0.0, 1.0) * if x < mid { 0.30 } else { 0.14 };
            let (colour, a) = if wet > 0.0 {
                let down = ((y - top) / high.max(1.0) * 1.15).clamp(0.0, 1.0);
                let skin = (1.0 - under / (1.7 * s)).clamp(0.0, 1.0);
                (mix(mix(light, deep, down.sqrt()), shine, (skin * 0.9 + rim).min(1.0)), (v.thick + skin * (1.0 - v.thick)) * wet)
            } else if pale > 0.0 && level > 0.004 {
                (mix(base, deep, 0.35), 0.42 * pale)
            } else if ghost > 0.0 {
                (mix(base, [255.0; 3], 0.5), 0.30 * ghost)
            } else if glass {
                // Nothing lies behind a rim: it brings its own dark ground.
                (mix([6.0, 14.0, 24.0], mix(base, [255.0; 3], 0.4), rim * 1.6), 0.62)
            } else {
                (mix(base, [255.0; 3], 0.4), rim * 0.55)
            };
            let k = a * cover * free;
            if k <= 0.004 {
                continue;
            }
            let mark = v.soon.map_or(0.0, |v| (1.2 - ((y - (b - v * high)) * s).abs() / (0.8 * s).max(0.8)).clamp(0.0, 1.0)) * f32::from(u8::from((x - l).rem_euclid(6.0) < 3.8));
            let (colour, k) = if mark > 0.0 { (mix(colour, [255.0; 3], mark), k.max(0.9 * mark * cover * free)) } else { (colour, k) };
            let there = f32::from(own[3]) / 255.0;
            let k = if v.within { k * (there * 7.0).min(1.0) } else { k };
            let all = k + there * (1.0 - k);
            for c in 0..3 {
                pic.rgba[i + c] = ((colour[c] * k + f32::from(own[c]) * there * (1.0 - k)) / all) as u8;
            }
            pic.rgba[i + 3] = (all * 255.0) as u8;
        }
    }
    bubbles(pic, s, from, v, w, bow, (level, high, mid, b));
}

/// A few that rise and are gone at the top, more while it is stirred.
fn bubbles(pic: &mut Picture, s: f32, from: (f32, f32), v: &Vessel, w: &Wave, bow: &dyn Fn(usize) -> f32, (level, high, mid, bottom): (f32, f32, f32, f32)) {
    let [l, _, r, _] = v.shape.around();
    if level < 0.12 || high < 20.0 {
        return;
    }
    let shine = mix(v.colour.map(f32::from), [255.0; 3], 0.6);
    for n in 0..5 {
        let seed = v.seed * 7.7 + n as f32 * 2.39;
        let long = 3.4 + (seed * 1.3).sin().abs() * 2.4;
        let turn = ((w.t + seed * 3.1) / long).rem_euclid(1.0);
        let x = mid + (seed.sin() * 0.36 + (w.t * 1.7 + seed).sin() * 0.03) * (r - l);
        let top = bottom - level * high - w.rise(x - mid, v.seed, false);
        let y = bottom - (bottom - top) * turn;
        let size = (0.7 + (seed * 2.7).cos().abs() * 1.1) * (0.6 + 0.4 * turn);
        let a = (turn * 8.0).min((1.0 - turn) * 10.0).clamp(0.0, 1.0) * if n < 2 { 0.7 } else { (w.stir * 2.2).min(0.8) };
        if a < 0.05 || v.shape.far(x, y) > -size - 1.0 {
            continue;
        }
        let px = (x - from.0) * s;
        let (px, py, size) = (px, (y - from.1) * s + bow((px.max(0.0) as usize).min(pic.w.saturating_sub(1))), size * s);
        for yy in (py - size - 1.0).floor() as i32..=(py + size + 1.0).ceil() as i32 {
            for xx in (px - size - 1.0).floor() as i32..=(px + size + 1.0).ceil() as i32 {
                if xx < 0 || yy < 0 || xx as usize >= pic.w || yy as usize >= pic.h {
                    continue;
                }
                let d = (xx as f32 + 0.5 - px).hypot(yy as f32 + 0.5 - py) - size;
                let k = (0.5 - d).clamp(0.0, 1.0) * if d < -1.2 { 0.35 } else { 1.0 } * a * 0.75;
                let i = (yy as usize * pic.w + xx as usize) * 4;
                let own = &mut pic.rgba[i..i + 4];
                if k <= 0.0 || own[3] == 0 || own[0].max(own[1]).max(own[2]) > 200 {
                    continue;
                }
                for c in 0..3 {
                    own[c] = (f32::from(own[c]) + (shine[c] - f32::from(own[c])) * k) as u8;
                }
            }
        }
    }
}

/// Pours what the dials of a design hold into its finished parts. `rise` is how far a visor's curve lifts their
/// ends, in pixels.
#[allow(clippy::too_many_arguments)]
pub fn fill(parts: &mut Parts, (design, detail, split): (Design, Detail, bool), tanks: &[Option<(&'static str, u8)>; 2], soon: [Option<u8>; 2], levels: [(f32, f32); 2], w: &Wave, s: f32, rise: f32, (finish, rim): (Finish, bool)) {
    for (n, (part, x, up, r, side)) in discs(design, detail, split).into_iter().enumerate() {
        let (Some((name, _)), Some(pic)) = (tanks[n], parts[part].as_mut()) else { continue };
        let at = (x, pic.h as f32 / s - up);
        let shape = if rim { Shape::Rim { at, r: about(design), side } } else if side == 0.0 { Shape::Disc { at, r } } else { Shape::Half { at, r, side } };
        let (level, was) = levels[n];
        let half = pic.w as f32 / 2.0;
        // Bent, a column stands higher the farther out it is; the picture grew by as much at its top.
        let bow = |px: usize| if rise < 1.0 { 0.0 } else { -rise * ((px as f32 - half) / half).powi(2) };
        let v = Vessel { shape, level, was, colour: hue(of(name), level), seed: n as f32 * 3.0 + 1.0, thick: 0.66, within: !rim && finish != Finish::Bare && design != Design::Orbit, soon: soon[n].map(|v| f32::from(v) / 100.0), paper: finish == Finish::Ink };
        let v = if rim { Vessel { thick: 0.86, ..v } } else { v };
        pour(pic, s, (0.0, 0.0), &v, w, &bow);
    }
}

/// The dials of a design that can hold something; none for a design without dials.
fn discs(design: Design, detail: Detail, split: bool) -> Vec<(usize, f32, f32, f32, f32)> {
    match design {
        Design::Core => dials::discs(true, false),
        Design::Cluster => dials::discs(false, split),
        Design::Ring | Design::Keys | Design::Orbit => ring::discs(design, detail, split),
        _ => Vec::new(),
    }
}

/// Where the rim runs that is filled in place of the whole dial.
fn about(design: Design) -> (f32, f32) {
    match design {
        Design::Core | Design::Cluster => dials::RIM,
        _ => ring::rim(design),
    }
}

/// Whether a design has dials to fill.
pub fn holds(design: Design) -> bool {
    !discs(design, Detail::Full, false).is_empty()
}

/// A level as it is shown: it goes to what the game says, up slowly and down at once, and what was there stays pale.
#[derive(Clone, Copy, Debug, Default)]
pub struct Level {
    shown: Option<f32>,
    was: f32,
    hold: f32,
}

impl Level {
    pub fn step(&mut self, secs: f32, to: f32) {
        let Some(shown) = &mut self.shown else {
            // It fills up as it first comes.
            (self.shown, self.was) = (Some(0.0), 0.0);
            return;
        };
        let old = *shown;
        *shown = if to < *shown { (*shown - secs * 2.4).max(to) } else { (*shown + secs * ((to - *shown) * 3.0 + 0.05)).min(to) };
        if to < old - 0.004 {
            self.hold = 0.6;
        }
        self.hold = (self.hold - secs).max(0.0);
        if self.hold == 0.0 {
            self.was = (self.was - secs * 0.6).max(*shown);
        }
        self.was = self.was.max(*shown);
    }

    /// Now, and what was there before.
    pub fn now(&self) -> (f32, f32) {
        let v = self.shown.unwrap_or(0.0);
        (v, self.was.max(v))
    }

    pub fn moves(&self, to: f32) -> bool {
        let (v, was) = self.now();
        (v - to).abs() > 0.002 || was > v + 0.004
    }
}

/// A sector of four, two or one, by its number in the game's order: front, back, left, right.
pub fn towards(n: usize, of: usize) -> (f32, f32) {
    let to = [-PI / 2.0, PI / 2.0, PI, 0.0][n % 4];
    (to, if of <= 1 { TAU / 2.0 - 0.09 } else { PI / of.min(4) as f32 - 0.055 })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: [u8; 4] = [6, 14, 24, 200];

    fn ground(w: usize, h: usize) -> Picture {
        Picture { w, h, rgba: DARK.repeat(w * h) }
    }

    fn disc(level: f32) -> Vessel {
        Vessel { shape: Shape::Disc { at: (50.0, 50.0), r: 40.0 }, level, was: level, colour: HYDROGEN, seed: 1.0, thick: 0.7, within: false, soon: None, paper: false }
    }

    fn wet(p: &Picture) -> usize {
        p.rgba.chunks(4).filter(|c| c[1] > 60 && c[1] > c[0]).count()
    }

    #[test]
    fn it_fills_from_below_and_stays_in_its_vessel() {
        let mut much = Vec::new();
        for level in [0.0, 0.3, 0.6, 1.0] {
            let mut p = ground(100, 100);
            pour(&mut p, 1.0, (0.0, 0.0), &disc(level), &Wave::default(), &|_| 0.0);
            for (n, c) in p.rgba.chunks(4).enumerate() {
                let far = ((n % 100) as f32 + 0.5 - 50.0).hypot((n / 100) as f32 + 0.5 - 50.0);
                assert!(far < 41.0 || c == DARK, "spilt at {far}");
            }
            much.push(wet(&p));
        }
        assert!(much.windows(2).all(|w| w[1] > w[0] + 300), "{much:?}");
        // The lower half first.
        let mut p = ground(100, 100);
        pour(&mut p, 1.0, (0.0, 0.0), &disc(0.5), &Wave::default(), &|_| 0.0);
        assert!(p.rgba[(70 * 100 + 50) * 4 + 1] > 60 && p.rgba[(25 * 100 + 50) * 4 + 1] < 40);
    }

    #[test]
    fn words_stay_in_front_and_nothing_comes_where_nothing_is() {
        let mut p = ground(100, 100);
        let i = (80 * 100 + 50) * 4;
        p.rgba[i..i + 4].copy_from_slice(&[236, 248, 255, 255]);
        pour(&mut p, 1.0, (0.0, 0.0), &disc(1.0), &Wave::default(), &|_| 0.0);
        assert_eq!(p.rgba[i..i + 4], [236, 248, 255, 255]);
        // Off the picture's edge, in part or as a whole.
        let mut small = ground(30, 30);
        pour(&mut small, 1.0, (40.0, 40.0), &disc(0.9), &Wave::default(), &|_| 0.0);
        assert!(wet(&small) > 500);
        let before = small.clone();
        pour(&mut small, 1.0, (400.0, 400.0), &disc(0.9), &Wave::default(), &|_| 0.0);
        assert!(small == before);
    }

    #[test]
    fn every_shape_knows_its_inside_and_a_level_drops_at_once() {
        let hull = Shape::Hull { at: (50.0, 50.0), corners: vec![(0.0, -30.0), (20.0, 20.0), (-20.0, 20.0)] };
        let tube = Shape::Tube([40.0, 10.0, 14.0, 80.0]);
        let (to, half) = towards(3, 4);
        let wedge = Shape::Wedge { at: (50.0, 50.0), to, half, r: (30.0, 45.0) };
        for (shape, inside, outside) in [(hull, (50.0, 55.0), (32.0, 30.0)), (tube, (47.0, 50.0), (60.0, 50.0)), (wedge, (87.0, 50.0), (50.0, 87.0))] {
            assert!(shape.far(inside.0, inside.1) < 0.0 && shape.far(outside.0, outside.1) > 0.0, "{shape:?}");
            let [l, t, r, b] = shape.around();
            assert!(l < inside.0 && inside.0 < r && t < inside.1 && inside.1 < b, "{shape:?}");
        }
        let mut l = Level::default();
        (0..300).for_each(|_| l.step(0.02, 0.8));
        assert!((l.now().0 - 0.8).abs() < 0.01 && !l.moves(0.8));
        (0..8).for_each(|_| l.step(0.02, 0.5));
        assert!((l.now().0 - 0.5).abs() < 0.01 && l.now().1 > 0.75, "{l:?}");
        (0..80).for_each(|_| l.step(0.02, 0.5));
        assert!(l.now().1 < 0.51 && !l.moves(0.5));
    }

    #[test]
    fn it_tilts_when_you_turn_and_comes_to_rest() {
        let _one = crate::sway::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut w = Wave::default();
        sway::set(1.0, 0.0, 0.0);
        (0..30).for_each(|_| w.step(0.02));
        assert!(w.tilt.at > 0.2 && w.lively(), "{w:?}");
        sway::set(0.0, 0.0, 0.0);
        sway::hit(-1.0);
        w.step(0.02);
        assert!(w.stir > 0.5);
        (0..600).for_each(|_| w.step(0.02));
        assert!(!w.lively() && w.tilt.at.abs() < 0.02, "{w:?}");
    }
}
