//! The HUD of the helmet's visor: everything the app shows, spread along the edges of one wide picture that wraps
//! around you, with its middle left free. It comes down with the helmet, starts up, and goes with it again.

use super::stage::Boxes;
use crate::draw::{self, visor as looks, Picture};
use crate::extras::stage as extra;

/// The picture's size: wide enough for words on both sides at the size they have in front of you.
pub const W: usize = 2240;
pub const H: usize = 1260;

/// How it is set up on the page "VR".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    pub on: bool,
    /// How much of your view it takes from side to side, in degrees.
    pub wide: f32,
    /// How round it is, 0 to 1: at 1 every part is as far from your eyes as the middle.
    pub curve: f32,
    /// How far up it sits, in degrees.
    pub up: f32,
    /// The ordinary HUD stands in for it while the helmet is off.
    pub plain: bool,
    /// The lines along the visor's rim.
    pub rim: bool,
}

impl Default for Set {
    fn default() -> Self {
        Set { on: false, wide: 95.0, curve: 0.8, up: 0.0, plain: false, rim: true }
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

impl Paper {
    fn grown(&self, x: usize) -> f32 {
        let u = (x as f32 - W as f32 / 2.0) / (W as f32 / 2.0);
        1.0 + self.bend * u * u
    }

    /// Lays a picture on, bent as the visor is there. `level` is how much of it there is.
    fn lay(&mut self, p: &Picture, left: i32, top: f32, level: f32) {
        let mid = H as f32 / 2.0;
        // Come from above it brightens as the line passes, and settles.
        let after = self.line - (top + p.h as f32 / 2.0);
        if after <= 0.0 || self.level * level <= 0.004 {
            return;
        }
        let level = self.level * level * (after / 40.0).min(1.0);
        let light = (1.0 - after / 420.0).clamp(0.0, 1.0) * 0.6;
        let k = (level * 256.0) as u32;
        let glow = (light * 256.0) as u32;
        for sx in 0..p.w {
            let x = left + sx as i32;
            if x < 0 || x >= W as i32 {
                continue;
            }
            let x = x as usize;
            let grown = self.grown(x);
            let y0 = (mid + (top - mid) * grown - self.shift).ceil().max(0.0);
            let y1 = (mid + (top + p.h as f32 - mid) * grown - self.shift).ceil().min(H as f32);
            let step = 65536.0 / grown;
            let mut at = (((y0 + self.shift - mid) / grown + mid - top) * 65536.0 - 32768.0) as i64;
            let step = step as i64;
            let last = p.h - 1;
            for y in y0 as usize..y1.max(0.0) as usize {
                let row = (at >> 16).clamp(0, last as i64) as usize;
                let f = ((at & 0xffff) >> 8) as u32;
                at += step;
                let a = (row * p.w + sx) * 4;
                let b = if row < last { a + p.w * 4 } else { a };
                let (a, b) = (&p.rgba[a..a + 4], &p.rgba[b..b + 4]);
                let (wa, wb) = (u32::from(a[3]) * (256 - f), u32::from(b[3]) * f);
                let sum = wa + wb;
                if sum < 256 {
                    continue;
                }
                let alpha = (sum >> 8) * k >> 8;
                if alpha == 0 {
                    continue;
                }
                let to = &mut self.rgba[(y * W + x) * 4..][..4];
                let under = u32::from(to[3]);
                let all = alpha + under * (255 - alpha) / 255;
                for i in 0..3 {
                    let v = (u32::from(a[i]) * wa + u32::from(b[i]) * wb) / sum;
                    let v = v + ((255 - v) * glow >> 8);
                    to[i] = if under == 0 { v as u8 } else { ((v * alpha * 255 + u32::from(to[i]) * under * (255 - alpha)) / (all * 255)) as u8 };
                }
                to[3] = all as u8;
            }
        }
    }

    fn put(&mut self, p: &Picture, x: f32, y: Edge, level: f32) {
        let left = (x * W as f32) as i32 - p.w as i32 / 2;
        let top = match y {
            Edge::Top(v) => v * H as f32,
            Edge::Bottom(v) => v * H as f32 - p.h as f32,
            Edge::Middle(v) => v * H as f32 - p.h as f32 / 2.0,
        };
        self.lay(p, left.clamp(0, (W.saturating_sub(p.w)) as i32), top, level);
    }

    /// Several below each other from the top, or above each other from the bottom.
    fn stack(&mut self, x: f32, from: Edge, all: &[Option<&Picture>]) {
        let gap = 16.0 / H as f32;
        let mut at = from;
        for p in all.iter().flatten() {
            self.put(p, x, at, 1.0);
            let h = p.h as f32 / H as f32 + gap;
            at = match at {
                Edge::Top(v) => Edge::Top(v + h),
                Edge::Bottom(v) => Edge::Bottom(v - h),
                other => other,
            };
        }
    }

    /// Frost and haze lie over all of it.
    fn cover(&mut self, p: &Picture) {
        for y in 0..H {
            for x in 0..W {
                let c = &p.rgba[((y * p.h / H) * p.w + x * p.w / W) * 4..][..4];
                let a = (f32::from(c[3]) * self.level) as u32;
                let to = &mut self.rgba[(y * W + x) * 4..][..4];
                if a > u32::from(to[3]) {
                    to.copy_from_slice(&[c[0], c[1], c[2], a as u8]);
                }
            }
        }
    }
}

/// The whole visor. `bend` is how much the picture itself is bent.
pub fn compose(b: &Boxes, set: &Set, power: Power, bend: f32) -> Option<Picture> {
    if power.away() {
        return None;
    }
    let t = power.since;
    // It comes down over your eyes with the helmet, and lifts off with it.
    let (shift, level) = if power.on { (1.0 - smooth(t / 0.4), smooth(t / 0.25)) } else { (smooth(t / GOES) * 0.55, 1.0 - smooth(t / GOES)) };
    let line = if power.on { (t - 0.45) / 0.75 * 1.5 * H as f32 } else { f32::MAX };
    let mut paper = Paper { rgba: vec![0; W * H * 4], bend, shift: shift * 0.42 * H as f32, level, line: f32::MAX };
    if let Some(mist) = &b.extras[extra::MIST] {
        paper.cover(mist);
    }
    if set.rim {
        // Its lines run out from the middle to both sides. They have the visor's shape already.
        let bend = std::mem::take(&mut paper.bend);
        let k = if power.on { smooth((t - 0.1) / 0.5) } else { 1.0 };
        for (p, at) in b.rim.iter().flat_map(|r| [(&r.top, Edge::Top(0.0)), (&r.bottom, Edge::Bottom(1.0))]) {
            if k >= 1.0 {
                paper.put(p, 0.5, at, 1.0);
            } else {
                paper.put(&looks::opened(p, k), 0.5, at, 1.0);
            }
        }
        if let Some(h) = &b.heading {
            paper.put(h, 0.5, Edge::Top(0.010), k);
        }
        paper.bend = bend;
    }
    paper.line = line;
    let x = |n: usize| b.extras[n].as_deref();
    paper.stack(0.5, Edge::Top(0.085), &[x(extra::LAMPS), b.alert.as_deref(), x(extra::NAME), x(extra::ARCS)]);
    paper.stack(0.165, Edge::Top(0.15), &[x(extra::CARDS)]);
    let talk = b.talk.as_ref().map(|t| draw::live::fit(t, (W as f32 * 0.27) as usize));
    paper.stack(0.835, Edge::Top(0.15), &[talk.as_deref(), x(extra::SIDE)]);
    paper.stack(0.17, Edge::Bottom(0.90), &[b.parts[draw::LEFT].as_deref(), b.live[0].as_deref()]);
    paper.stack(0.83, Edge::Bottom(0.90), &[b.parts[draw::RIGHT].as_deref(), b.live[1].as_deref()]);
    paper.stack(0.5, Edge::Bottom(0.955), &[b.parts[draw::MIDDLE].as_deref(), b.parts[draw::MORE].as_deref(), b.keys.as_deref()]);
    for (n, y) in [(extra::SCALES, 0.46), (extra::AIM, 0.5)] {
        if let Some(p) = x(n) {
            paper.put(p, 0.5, Edge::Middle(y), 1.0);
        }
    }
    if let Some(p) = x(extra::TAPE) {
        paper.put(p, 0.03, Edge::Middle(0.5), 1.0);
    }
    if let Some(p) = &b.live[2] {
        paper.put(p, 0.5, Edge::Middle(0.33), 1.0);
    }
    if power.on && t < COMES {
        paper.line = f32::MAX;
        if let Some(sweep) = b.rim.as_deref().map(|r| &r.sweep).filter(|_| (0.0..H as f32).contains(&line)) {
            paper.put(sweep, 0.5, Edge::Middle(line / H as f32), 1.0 - t / COMES * 0.5);
        }
        if let Some(r) = &b.rim {
            paper.put(&r.word, 0.5, Edge::Middle(0.42), smooth((t - 0.35) / 0.2) * (1.0 - smooth((t - 1.05) / 0.4)));
        }
    }
    Some(Picture { w: W, h: H, rgba: paper.rgba })
}

/// How large it is and how round, for a headset `distance` metres away: its width, and SteamVR's measure of the curve.
pub fn size(set: &Set, distance: f32) -> (f32, f32) {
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
        let p = compose(&b, &Set { on: true, rim: false, ..Set::default() }, there(true, 9.0), 0.2).unwrap();
        let at = |x: usize, y: usize| p.rgba[(y * W + x) * 4 + 3];
        for y in H / 4..H * 3 / 4 {
            assert!((W * 3 / 8..W * 5 / 8).all(|x| at(x, y) == 0), "something in the middle of the view");
        }
        let tall = |x: usize| (0..H).filter(|y| at(x, *y) > 0).count();
        // The left hand: its outer edge is taller than its inner one, both parts of it.
        assert!(tall(W * 17 / 100 - 140) > tall(W * 17 / 100 + 140) + 6, "{} {}", tall(W * 17 / 100 - 140), tall(W * 17 / 100 + 140));
        assert_eq!(&p.rgba[((H * 85 / 100) * W + W * 17 / 100) * 4..][..4], &[200, 100, 50, 255], "colours stay");
    }

    #[test]
    fn lifting_off_it_thins_and_rises() {
        let mut b = Boxes::default();
        b.parts[0] = Some(solid(600, 120).into());
        let set = Set { on: true, rim: false, ..Set::default() };
        let look = |power| compose(&b, &set, power, 0.0).map(|p| {
            let rows: Vec<usize> = (0..H).filter(|y| p.rgba[(y * W + W / 2) * 4 + 3] > 0).collect();
            (rows.first().copied().unwrap_or(H), p.rgba.chunks(4).map(|c| c[3]).max().unwrap())
        });
        let (full, half) = (look(there(true, 9.0)).unwrap(), look(there(false, GOES / 2.0)).unwrap());
        assert!(half.0 + 40 < full.0 && half.1 < full.1 - 60, "{full:?} {half:?}");
        assert!(look(there(false, GOES)).is_none());
        assert_eq!(look(there(true, 0.3)).unwrap().1, 0, "not before the line has passed");
    }

    #[test]
    fn a_full_curve_keeps_every_part_equally_far() {
        let (w, c) = size(&Set { wide: 90.0, curve: 1.0, ..Set::default() }, 1.2);
        // Valve: curvature = width / (2 pi radius).
        assert!((w / (std::f32::consts::TAU * c) - 1.2).abs() < 0.001 && (w - 1.2 * std::f32::consts::FRAC_PI_2).abs() < 0.001);
        assert_eq!(size(&Set { curve: 0.0, ..Set::default() }, 1.0).1, 0.0);
    }
}
