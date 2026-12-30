//! The things on a finished picture of the HUD, told apart by the gaps between them, so that each can move by itself: the
//! buttons of a layer spring out of its middle, and in a ship's seat the whole HUD starts up like an instrument panel.
//! Nothing here knows what a design looks like, so every design and finish has both.

use super::change::{at, onto, over, thin, Pixel};
use super::Picture;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// From here on a pixel belongs to a thing; a fainter one goes with the thing beside it.
const SOLID: u8 = 60;
/// How far beside a thing its shadow is looked for, in pixels.
const ROOM: i32 = 5;

struct Thing {
    /// Left, top, right and bottom, the last two not included.
    b: [i32; 4],
    number: u16,
    /// The other picture has the very same in the same place.
    stays: bool,
}

impl Thing {
    fn middle(&self) -> (f32, f32) {
        ((self.b[0] + self.b[2]) as f32 / 2.0, (self.b[1] + self.b[3]) as f32 / 2.0)
    }
    fn size(&self) -> (f32, f32) {
        ((self.b[2] - self.b[0]) as f32, (self.b[3] - self.b[1]) as f32)
    }
    /// A dial or the like: as wide as high, and larger than any button.
    fn round(&self, large: f32) -> bool {
        let (w, h) = self.size();
        w > large && (0.85..1.18).contains(&(w / h))
    }
}

struct Things {
    all: Vec<Thing>,
    /// The number of the thing each pixel belongs to, 0 for none.
    map: Vec<u16>,
}

impl Things {
    fn of(p: &Picture) -> Things {
        // Runs of solid pixels in each row, joined with those they touch in the row above.
        let mut runs: Vec<(i32, i32, i32)> = Vec::new();
        let mut up: Vec<u32> = Vec::new();
        fn root(up: &mut [u32], mut n: u32) -> u32 {
            while up[n as usize] != n {
                up[n as usize] = up[up[n as usize] as usize];
                n = up[n as usize];
            }
            n
        }
        let (mut above, mut here) = (0, 0);
        for y in 0..p.h {
            let row = &p.rgba[y * p.w * 4..(y + 1) * p.w * 4];
            let mut from = None;
            for x in 0..=p.w {
                let solid = x < p.w && row[x * 4 + 3] >= SOLID;
                match (from, solid) {
                    (None, true) => from = Some(x),
                    (Some(a), false) => {
                        runs.push((y as i32, a as i32, x as i32));
                        up.push(up.len() as u32);
                        from = None;
                    }
                    _ => {}
                }
            }
            let (mut a, mut b) = (above, here);
            while a < here && b < runs.len() {
                if runs[a].1 < runs[b].2 && runs[b].1 < runs[a].2 {
                    let (i, j) = (root(&mut up, a as u32), root(&mut up, b as u32));
                    up[i.max(j) as usize] = i.min(j);
                }
                if runs[a].2 < runs[b].2 { a += 1 } else { b += 1 }
            }
            (above, here) = (here, runs.len());
        }
        let mut names = vec![0u16; runs.len()];
        let mut all: Vec<Thing> = Vec::new();
        let mut map = vec![0; p.w * p.h];
        for (n, (y, a, b)) in runs.iter().enumerate() {
            let r = root(&mut up, n as u32) as usize;
            if names[r] == 0 {
                // More than anyone could tell apart: the rest moves as one.
                if all.len() < usize::from(u16::MAX) - 1 {
                    all.push(Thing { b: [*a, *y, *b, y + 1], number: all.len() as u16 + 1, stays: false });
                }
                names[r] = all.len() as u16;
            }
            let t = &mut all[usize::from(names[r]) - 1];
            t.b = [t.b[0].min(*a), t.b[1].min(*y), t.b[2].max(*b), t.b[3].max(y + 1)];
            map[*y as usize * p.w + *a as usize..*y as usize * p.w + *b as usize].fill(names[r]);
        }
        Things { all, map }
    }

    /// Marks what stands in the same place in the other picture too.
    fn compare(&mut self, own: &Picture, other: &Picture) {
        for t in &mut self.all {
            t.stays = (t.b[1]..t.b[3]).all(|y| {
                let row = |p: &Picture| {
                    let from = y as usize * p.w;
                    (from + t.b[0] as usize) * 4..(from + t.b[2] as usize) * 4
                };
                own.rgba[row(own)] == other.rgba[row(other)]
            });
        }
    }
}

/// How a thing stands: moved by so much, so large about its middle, so much of it there.
#[derive(Clone, Copy)]
struct Pose {
    by: (f32, f32),
    zoom: f32,
    alpha: f32,
}

const HOME: Pose = Pose { by: (0.0, 0.0), zoom: 1.0, alpha: 1.0 };

/// The pixel at a place between pixels.
fn soft(p: &Picture, x: f32, y: f32) -> Pixel {
    let (x, y) = (x - 0.5, y - 0.5);
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let mut sum = [0.0f32; 4];
    for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let c = at(p, ix as i32 + dx, iy as i32 + dy);
        let a = f32::from(c[3]) * k;
        for i in 0..3 {
            sum[i] += f32::from(c[i]) * a;
        }
        sum[3] += a;
    }
    if sum[3] < 0.5 {
        return [0; 4];
    }
    [(sum[0] / sum[3]) as u8, (sum[1] / sum[3]) as u8, (sum[2] / sum[3]) as u8, sum[3].min(255.0) as u8]
}

/// Draws one thing of `p` onto `to`; `mask` gets the place in `p` and says how much of it is there, and how much it shines.
fn put(to: &mut Picture, p: &Picture, things: &Things, t: &Thing, pose: Pose, light: [u8; 3], mask: impl Fn(f32, f32) -> (f32, f32)) {
    if pose.alpha <= 0.0 || pose.zoom <= 0.02 {
        return;
    }
    let (cx, cy) = t.middle();
    let (w, h) = t.size();
    let (hw, hh) = ((w / 2.0 + ROOM as f32) * pose.zoom, (h / 2.0 + ROOM as f32) * pose.zoom);
    let (mx, my) = (cx + pose.by.0, cy + pose.by.1);
    let still = (pose.zoom - 1.0).abs() < 0.004;
    let (jx, jy) = (pose.by.0.round() as i32, pose.by.1.round() as i32);
    for y in ((my - hh).floor().max(0.0) as i32)..((my + hh).ceil() as i32).min(to.h as i32) {
        for x in ((mx - hw).floor().max(0.0) as i32)..((mx + hw).ceil() as i32).min(to.w as i32) {
            let (sx, sy) = if still { ((x - jx) as f32 + 0.5, (y - jy) as f32 + 0.5) } else { (cx + (x as f32 + 0.5 - mx) / pose.zoom, cy + (y as f32 + 0.5 - my) / pose.zoom) };
            if sx < 0.0 || sy < 0.0 || sx as usize >= p.w || sy as usize >= p.h {
                continue;
            }
            // Its neighbour's pixels are not its own; nobody's, a shadow, may be.
            let whose = things.map[sy as usize * p.w + sx as usize];
            if whose != t.number && whose != 0 {
                continue;
            }
            let c = if still { at(p, x - jx, y - jy) } else { soft(p, sx, sy) };
            if c[3] == 0 {
                continue;
            }
            let (there, hot) = mask(sx, sy);
            if there <= 0.0 {
                continue;
            }
            let mut c = thin(c, pose.alpha * there);
            if hot > 0.0 {
                for i in 0..3 {
                    c[i] = (f32::from(c[i]) + (f32::from(light[i]) - f32::from(c[i])) * hot) as u8;
                }
                c[3] = (f32::from(c[3]) + (255.0 - f32::from(c[3])) * hot * 0.7) as u8;
            }
            let i = (y as usize * to.w + x as usize) * 4;
            let under = [to.rgba[i], to.rgba[i + 1], to.rgba[i + 2], to.rgba[i + 3]];
            to.rgba[i..i + 4].copy_from_slice(&over(c, under));
        }
    }
}

/// So far through the time from `a` that takes `b`.
fn part(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / b).clamp(0.0, 1.0)
}

/// Shoots a little past its end and comes back.
fn back(k: f32) -> f32 {
    let k = k - 1.0;
    1.0 + 2.2 * k * k * k + 1.2 * k * k
}

fn soften(k: f32) -> f32 {
    k * k * (3.0 - 2.0 * k)
}

/// Where in the HUD a picture stands: all of it, or one of its parts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Which {
    Whole,
    Middle,
    Left,
    Right,
    More,
}

impl Which {
    /// The one with this number in `PARTS`, if the HUD is taken apart.
    pub fn of(n: usize, apart: bool) -> Which {
        if apart { [Which::Middle, Which::Left, Which::Right, Which::More][n] } else { Which::Whole }
    }
}

/// How long a ship's HUD takes to start.
pub const BOOT: f32 = 2.6;

/// Two pictures, taken apart once for all the steps between them.
pub struct Flight {
    old: Picture,
    gone: Things,
    new: Picture,
    come: Things,
    which: Which,
    /// Pixels to a unit.
    scale: f32,
}

impl Flight {
    pub fn new(old: &Picture, new: &Picture, which: Which) -> Flight {
        let old = onto(old, new.w, new.h).into_owned();
        let (mut gone, mut come) = (Things::of(&old), Things::of(new));
        gone.compare(&old, new);
        come.compare(new, &old);
        // Every design in one piece is as wide; a part of one is about as high as another.
        let scale = if which == Which::Whole { new.w as f32 / super::WIDTH } else { new.h as f32 / 150.0 };
        Flight { old, gone, new: new.clone(), come, which, scale: scale.max(0.1) }
    }

    /// Where the held button's name stands: everything comes out of there. From a part, on the side towards it.
    fn source(&self) -> (f32, f32) {
        let (w, h) = (self.new.w as f32, self.new.h as f32);
        match self.which {
            Which::Whole => (w / 2.0, h - (h / 2.0).min(80.0 * self.scale)),
            Which::Middle => (w / 2.0, h / 2.0),
            Which::Left => (w, h / 2.0),
            Which::Right => (0.0, h / 2.0),
            Which::More => (w / 2.0, h),
        }
    }

    fn sheet(&self) -> Picture {
        Picture { w: self.new.w, h: self.new.h, rgba: vec![0; self.new.w * self.new.h * 4] }
    }

    /// The buttons spring out one after another, those nearest first; what was there folds back before them.
    pub fn spring(&self, k: f32, light: [u8; 3]) -> Picture {
        let mut out = self.sheet();
        let (sx, sy) = self.source();
        let large = 90.0 * self.scale;
        let plain = |_: f32, _: f32| (1.0, 0.0);
        let shut = part(k, 0.0, 0.30);
        for t in self.gone.all.iter().filter(|t| !t.stays) {
            let (x, y) = t.middle();
            let pull = if t.round(large) { 0.0 } else { 0.4 * shut * shut };
            put(&mut out, &self.old, &self.gone, t, Pose { by: ((sx - x) * pull, (sy - y) * pull), zoom: 1.0 - if pull > 0.0 { 0.4 * shut } else { 0.0 }, alpha: 1.0 - shut }, light, plain);
        }
        let far = |t: &Thing| (t.middle().0 - sx).hypot(t.middle().1 - sy);
        let moving = || self.come.all.iter().filter(|t| !t.stays && !t.round(large)).map(far);
        let (near, most) = moving().fold((f32::MAX, 0.0f32), |(a, b), d| (a.min(d), b.max(d)));
        for t in &self.come.all {
            let pose = if t.stays {
                HOME
            } else if t.round(large) {
                let q = part(k, 0.06, 0.4);
                Pose { zoom: 0.86 + 0.14 * back(q), alpha: q, ..HOME }
            } else {
                let q = part(k, 0.10 + 0.38 * (far(t) - near) / (most - near).max(1.0), 0.48);
                let (e, (x, y)) = (back(q), t.middle());
                // From not quite the source: over a long way they would only be a blur.
                Pose { by: ((sx - x) * (1.0 - e) * 0.55, (sy - y) * (1.0 - e) * 0.55), zoom: 0.35 + 0.65 * e, alpha: (q * 3.0).min(1.0) }
            };
            put(&mut out, &self.new, &self.come, t, pose, light, plain);
        }
        out
    }

    /// What stands in the middle at the bottom: the mode's own plate.
    fn plate(&self) -> Option<&Thing> {
        let mid = self.new.w as i32 / 2;
        match self.which {
            Which::Middle => self.come.all.iter().max_by_key(|t| t.b[2] - t.b[0]),
            Which::Whole => self.come.all.iter().filter(|t| (t.b[0] + t.b[2] - 2 * mid).abs() < (40.0 * self.scale) as i32 && t.b[2] - t.b[0] > (60.0 * self.scale) as i32).max_by_key(|t| t.b[3]),
            _ => None,
        }
    }

    /// Where the lines of the system check go: the middle of the plate that comes in their place, and its top.
    pub fn check_at(&self) -> Option<(i32, i32)> {
        if self.which == Which::Middle {
            return Some((self.new.w as i32 / 2, self.plate().map_or(0, |t| t.b[1])));
        }
        self.plate().filter(|_| self.which == Which::Whole).map(|t| (self.new.w as i32 / 2, t.b[1]))
    }

    /// The HUD starting up, `t` seconds after you took the seat: the dials sweep round, the buttons snap in one after
    /// another, and the mode's plate comes last, over the lines of the check.
    pub fn boot(&self, t: f32, light: [u8; 3]) -> Picture {
        let mut out = self.sheet();
        let plain = |_: f32, _: f32| (1.0, 0.0);
        let gone = 1.0 - part(t, 0.0, 0.22);
        for one in &self.gone.all {
            put(&mut out, &self.old, &self.gone, one, Pose { alpha: gone, ..HOME }, light, plain);
        }
        let large = 90.0 * self.scale;
        let mid = self.new.w as f32 / 2.0;
        let plate = self.plate();
        let above = plate.map_or(if self.which == Which::More { i32::MAX } else { -1 }, |p| p.b[1]);
        let side = |t: &Thing| plate.is_none_or(|p| p.number != t.number) && !t.round(large) && t.b[3] > above;
        let (top, end) = self.come.all.iter().filter(|t| side(t)).fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(t.middle().1), b.max(t.middle().1)));
        for one in &self.come.all {
            let (x, y) = one.middle();
            let right = match self.which {
                Which::Left => false,
                Which::Right => true,
                _ => x > mid,
            };
            if one.round(large) {
                // The plates light up as a line runs round, the two dials against each other.
                let far = soften(part(t, 0.35, 0.8)) * (TAU + 0.35);
                put(&mut out, &self.new, &self.come, one, Pose { alpha: part(t, 0.3, 0.1), ..HOME }, light, |px, py| {
                    let turn = ((py - y).atan2(px - x) + FRAC_PI_2) * if right { 1.0 } else { -1.0 };
                    let left = far - turn.rem_euclid(2.0 * PI);
                    if left < 0.0 { (0.16, 0.0) } else { (1.0, (1.0 - left / 0.35).max(0.0)) }
                });
            } else if side(one) {
                let q = part(t, 0.95 + 0.42 * (y - top) / (end - top).max(1.0) + if right { 0.065 } else { 0.0 }, 0.22);
                put(&mut out, &self.new, &self.come, one, Pose { zoom: 0.55 + 0.45 * back(q), alpha: (q * 2.5).min(1.0), ..HOME }, light, |_, _| (1.0, 0.5 * (1.0 - q)));
            } else if plate.is_some_and(|p| p.number == one.number) {
                let q = part(t, 2.1, 0.26);
                put(&mut out, &self.new, &self.come, one, Pose { zoom: 0.7 + 0.3 * back(q), alpha: (q * 2.5).min(1.0), ..HOME }, light, plain);
            } else {
                put(&mut out, &self.new, &self.come, one, Pose { alpha: soften(part(t, 2.2, 0.35)), ..HOME }, light, plain);
            }
        }
        out
    }
}

/// Lays one picture over another, its top middle at `at`.
pub fn lay(to: &mut Picture, p: &Picture, (mid, top): (i32, i32), alpha: f32) {
    for y in 0..p.h as i32 {
        for x in 0..p.w as i32 {
            let (tx, ty) = (mid - p.w as i32 / 2 + x, top + y);
            if tx < 0 || ty < 0 || tx as usize >= to.w || ty as usize >= to.h {
                continue;
            }
            let i = (ty as usize * to.w + tx as usize) * 4;
            let under = [to.rgba[i], to.rgba[i + 1], to.rgba[i + 2], to.rgba[i + 3]];
            to.rgba[i..i + 4].copy_from_slice(&over(thin(at(p, x, y), alpha), under));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Boxes on an empty sheet.
    fn sheet(w: usize, h: usize, all: &[([usize; 4], [u8; 4])]) -> Picture {
        let mut p = Picture { w, h, rgba: vec![0; w * h * 4] };
        for ([x, y, bw, bh], c) in all {
            for at in (y * w..(y + bh) * w).step_by(w) {
                p.rgba[(at + x) * 4..(at + x + bw) * 4].chunks_exact_mut(4).for_each(|px| px.copy_from_slice(c));
            }
        }
        p
    }

    const RED: [u8; 4] = [220, 20, 20, 255];
    const BLUE: [u8; 4] = [20, 20, 220, 255];

    fn count(p: &Picture, c: usize) -> usize {
        p.rgba.chunks_exact(4).filter(|v| v[3] > 200 && v[c] > 150).count()
    }

    #[test]
    fn things_are_told_apart_by_a_gap_and_hang_together_round_a_corner() {
        // A U, whose two arms meet only at the bottom, with a box in it, and one three pixels off.
        let p = sheet(80, 40, &[([10, 5, 5, 25], RED), ([30, 5, 5, 25], RED), ([10, 25, 25, 5], RED), ([20, 8, 5, 10], BLUE), ([38, 5, 10, 20], BLUE)]);
        let t = Things::of(&p);
        let mut boxes: Vec<[i32; 4]> = t.all.iter().filter(|t| t.b[2] > t.b[0]).map(|t| t.b).collect();
        boxes.sort_unstable();
        assert_eq!(boxes, [[10, 5, 35, 30], [20, 8, 25, 18], [38, 5, 48, 25]]);
        assert_eq!(t.map.iter().filter(|n| **n != 0).count(), 5 * 25 * 2 + 15 * 5 + 50 + 200);
    }

    #[test]
    fn what_is_in_both_stays_put_and_the_rest_springs_from_the_middle() {
        let same = ([4, 30, 12, 8], RED);
        let old = sheet(160, 40, &[same, ([40, 4, 20, 8], RED)]);
        let new = sheet(160, 40, &[same, ([130, 4, 20, 8], BLUE)]);
        let f = Flight::new(&old, &new, Which::Whole);
        for n in 0..=20 {
            let p = f.spring(n as f32 / 20.0, [255; 3]);
            assert!(p.rgba[(33 * 160 + 8) * 4 + 3] == 255, "it stays all the while, step {n}");
        }
        assert!(f.spring(0.0, [255; 3]) == old);
        assert!(f.spring(1.0, [255; 3]) == new);
        // On its way it is between the middle and its place.
        let way = f.spring(0.25, [255; 3]);
        let blue: Vec<usize> = way.rgba.chunks_exact(4).enumerate().filter(|(_, v)| v[2] > 150 && v[3] > 60).map(|(n, _)| n % 160).collect();
        assert!(!blue.is_empty() && blue.iter().all(|x| (60..150).contains(x)), "{blue:?}");
    }

    #[test]
    fn a_seat_starts_dials_then_buttons_then_the_plate() {
        let k = 3200;
        let old = sheet(k, 800, &[([1000, 600, 300, 80], RED)]);
        let new = sheet(k, 800, &[
            ([900, 500, 270, 270], BLUE), ([2030, 500, 270, 270], BLUE),
            ([600, 520, 280, 50], RED), ([2320, 700, 280, 50], RED),
            ([1400, 520, 400, 90], [20, 220, 20, 255]), ([1200, 400, 800, 50], [20, 220, 20, 255]),
        ]);
        let f = Flight::new(&old, &new, Which::Whole);
        let parts = |t: f32| {
            let p = f.boot(t, [255; 3]);
            (count(&p, 2), count(&p, 0), count(&p, 1))
        };
        let all = parts(BOOT);
        assert_eq!(all, (count(&new, 2), count(&new, 0), count(&new, 1)));
        let (dials, buttons, plate) = parts(0.8);
        assert!(dials > all.0 / 4 && dials < all.0 && plate < all.2 / 8, "{dials} {buttons} {plate} of {all:?}");
        let (dials, buttons, plate) = parts(1.9);
        assert!(dials == all.0 && buttons == all.1 && plate == 0, "{dials} {buttons} {plate} of {all:?}");
        assert_eq!(f.check_at(), Some((1600, 520)));
        assert!(f.boot(BOOT, [255; 3]) == new);
    }
}
