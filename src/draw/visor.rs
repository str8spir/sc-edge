//! The lines along the rim of the helmet's visor, its compass, and what runs over it as it starts up.

use super::live::Look;
use super::*;

/// The designs of the lines, with their names in the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lines {
    Shell,
    Arcs,
    Brackets,
    Hexes,
    Circuit,
    Ticks,
    Wings,
    Hairline,
}

pub const LINES: [(&str, Lines); 8] = [
    ("shell", Lines::Shell),
    ("arcs", Lines::Arcs),
    ("brackets", Lines::Brackets),
    ("hexes", Lines::Hexes),
    ("circuit", Lines::Circuit),
    ("ticks", Lines::Ticks),
    ("wings", Lines::Wings),
    ("hairline", Lines::Hairline),
];

impl Lines {
    pub fn named(name: &str) -> Lines {
        LINES.iter().find(|l| l.0 == name).map_or(Lines::Shell, |l| l.1)
    }

    pub fn name(self) -> &'static str {
        LINES.iter().find(|l| l.1 == self).map_or("shell", |l| l.0)
    }
}

/// Drawn once for each look and shape: the visor's edge above and below, the line that switches it on, and its word.
#[derive(Clone, PartialEq)]
pub struct Rim {
    pub top: Picture,
    pub bottom: Picture,
    pub sweep: Picture,
    pub word: Picture,
}

/// A line through many points, with a soft glow, on a sheet whose units are the visor's pixels.
fn run(cv: &mut Canvas, points: &[(f32, f32)], thick: f32, c: [u8; 3], a: f32) {
    let reach = thick * 5.0;
    let (w, h) = (cv.pic.w, cv.pic.h);
    let mut near = vec![f32::MAX; w * h];
    for p in points.windows(2) {
        let across = |v: f32| v.clamp(0.0, w as f32) as usize;
        let down = |v: f32| v.clamp(0.0, h as f32) as usize;
        for y in down(p[0].1.min(p[1].1) - reach)..down(p[0].1.max(p[1].1) + reach + 1.0) {
            for x in across(p[0].0.min(p[1].0) - reach)..across(p[0].0.max(p[1].0) + reach + 1.0) {
                let d = to_line((x as f32 + 0.5, y as f32 + 0.5), p[0], p[1]);
                let n = &mut near[y * w + x];
                *n = n.min(d);
            }
        }
    }
    for (n, d) in near.into_iter().enumerate().filter(|n| n.1 < reach) {
        let line = (thick / 2.0 + 0.5 - d).clamp(0.0, 1.0);
        let glow = (1.0 - d / reach).powi(2) * 0.3;
        cv.blend((n % w) as i32, (n / w) as i32, c, ((line.max(glow)) * a * 255.0) as u8);
    }
}

/// The two halves are mirrored: only the right one is drawn, from the middle out.
fn both(w: usize, h: usize, draw: impl Fn(&mut Canvas)) -> Picture {
    let mut cv = Canvas::new(w / 2, h, 1.0);
    draw(&mut cv);
    let half = cv.pic;
    let mut rgba = vec![0; w * h * 4];
    for y in 0..h {
        for x in 0..w / 2 {
            let c = &half.rgba[(y * half.w + x) * 4..][..4];
            rgba[(y * w + w / 2 + x) * 4..][..4].copy_from_slice(c);
            rgba[(y * w + w / 2 - 1 - x) * 4..][..4].copy_from_slice(c);
        }
    }
    Picture { w, h, rgba }
}

fn curve(from: (f32, f32), over: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
    (0..=24).map(|n| n as f32 / 24.0).map(|t| {
        let u = 1.0 - t;
        (u * u * from.0 + 2.0 * u * t * over.0 + t * t * to.0, u * u * from.1 + 2.0 * u * t * over.1 + t * t * to.1)
    }).collect()
}

/// The right half of a design, on a sheet whose units are the picture's points. `x` counts from the middle to the side
/// and `y` from the top to the bottom, both from 0 to 1.
struct Sheet<'a> {
    cv: &'a mut Canvas,
    half: f32,
    high: f32,
    /// Where the sheet starts, from the top.
    from: f32,
    c: [u8; 3],
}

impl Sheet<'_> {
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x * self.half, y * self.high - self.from)
    }

    fn run(&mut self, points: &[(f32, f32)], thick: f32, a: f32) {
        let points: Vec<_> = points.iter().map(|p| self.at(*p)).collect();
        run(self.cv, &points, thick, self.c, a);
    }

    /// Straight, and so many points long from there.
    fn stroke(&mut self, at: (f32, f32), by: (f32, f32), thick: f32, a: f32) {
        let (x, y) = self.at(at);
        run(self.cv, &[(x, y), (x + by.0, y + by.1)], thick, self.c, a);
    }

    fn dot(&mut self, at: (f32, f32), r: f32, a: f32) {
        let (x, y) = self.at(at);
        self.cv.shape(x - r - 2.0, y - r - 2.0, x + r + 2.0, y + r + 2.0, self.c, (a * 255.0) as u8, move |px, py| (px - x).hypot(py - y) - r);
    }

    fn ring(&mut self, at: (f32, f32), r: f32, thick: f32, a: f32) {
        let (x, y) = self.at(at);
        let o = r + thick + 1.0;
        self.cv.shape(x - o, y - o, x + o, y + o, self.c, (a * 255.0) as u8, move |px, py| ((px - x).hypot(py - y) - r).abs() - thick / 2.0);
    }
}

/// Along an oval as large as that, from one angle to another in degrees: 0 is at the side, -90 at the top.
fn oval((rx, ry): (f32, f32), from: f32, to: f32) -> Vec<(f32, f32)> {
    let n = ((to - from).abs() / 3.0).ceil().max(1.0) as usize;
    (0..=n).map(|i| (from + (to - from) * i as f32 / n as f32).to_radians()).map(|a| (rx * a.cos(), 0.5 + ry * a.sin())).collect()
}

/// The visor's own outline: an oval with its corners pushed out.
fn outline(k: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    let n = ((to - from).abs() / 2.0).ceil().max(1.0) as usize;
    (0..=n)
        .map(|i| (from + (to - from) * i as f32 / n as f32).to_radians())
        .map(|a| {
            let out = |v: f32| v.signum() * v.abs().powf(0.55);
            (k * out(a.cos()).max(0.0), 0.5 + 0.5 * k * out(a.sin()))
        })
        .collect()
}

/// The same every time, and like nothing in particular.
fn odd(n: u32) -> f32 {
    let n = n.wrapping_mul(0x9E37_79B1) ^ (n >> 7);
    (n.wrapping_mul(0x85EB_CA6B) >> 8 & 0xffff) as f32 / 65535.0
}

fn half(lines: Lines, s: &mut Sheet) {
    match lines {
        Lines::Shell => {
            // The brow, down to the temples; a second, thinner one inside it; and marks where the shell is held.
            let mut brow = curve((0.0, 0.060), (0.60, 0.059), (0.89, 0.083));
            brow.extend(curve((0.89, 0.083), (0.975, 0.206), (0.985, 0.5)));
            // The chin: along the cheeks, then in under the mouth, with a bar of its own in the middle.
            brow.extend(curve((0.985, 0.5), (0.975, 0.778), (0.90, 0.865)));
            brow.extend(curve((0.90, 0.865), (0.84, 0.933), (0.66, 0.948)));
            brow.extend([(0.50, 0.952), (0.455, 0.983), (0.16, 0.983)]);
            s.run(&brow, 3.0, 0.75);
            s.run(&curve((0.46, 0.073), (0.70, 0.075), (0.865, 0.092)), 1.6, 0.4);
            s.dot((0.46, 0.073), 4.0, 0.75);
            s.dot((0.865, 0.092), 4.0, 0.75);
            s.run(&[(0.80, 0.919), (0.68, 0.930), (0.49, 0.935)], 1.6, 0.4);
            s.run(&[(0.0, 0.987), (0.10, 0.987)], 4.0, 0.75);
            for n in -6i32..=6 {
                let x = 0.985 - 0.02 * (n as f32 / 6.0).powi(2);
                let long = if n % 3 == 0 { 28.0 } else { 16.0 };
                s.stroke((x - 0.003, 0.5 + n as f32 * 0.0365), (-long, 0.0), 2.0, 0.7);
            }
        }
        Lines::Arcs => {
            s.run(&oval((0.985, 0.62), -44.0, 44.0), 3.0, 0.8);
            for (r, from, to, thick, a) in [(0.955, -36.0, -8.0, 7.0, 0.35), (0.955, 8.0, 36.0, 7.0, 0.35), (0.925, -30.0, 30.0, 1.4, 0.45), (0.955, -4.0, 4.0, 7.0, 0.8)] {
                s.run(&oval((r, 0.60), from, to), thick, a);
            }
            for n in -14i32..=14 {
                let a = (n as f32 * 2.0).to_radians();
                let at = (0.905 * a.cos(), 0.5 + 0.59 * a.sin());
                let long = if n % 7 == 0 { 20.0 } else if n % 2 == 0 { 11.0 } else { 6.0 };
                s.stroke(at, (-long * a.cos(), -long * 0.6 * a.sin()), 1.8, 0.65);
            }
            // The brow and the chin: a shallow arc each, with a stop at its end.
            for (y, by) in [(0.030, 0.028), (0.970, -0.028)] {
                s.run(&curve((0.0, y), (0.36, y), (0.62, y + by)), 3.0, 0.75);
                s.run(&curve((0.10, y + by * 0.55), (0.34, y + by * 0.6), (0.50, y + by * 1.1)), 1.4, 0.4);
                s.ring((0.645, y + by * 1.15), 6.0, 2.0, 0.8);
            }
        }
        Lines::Brackets => {
            for (y, down) in [(0.045, 1.0), (0.955, -1.0)] {
                let into = 0.14 * down;
                s.run(&[(0.74, y), (0.955, y), (0.985, y + 0.045 * down), (0.985, y + into)], 3.6, 0.85);
                s.run(&[(0.80, y + 0.020 * down), (0.940, y + 0.020 * down), (0.966, y + 0.058 * down), (0.966, y + into * 0.8)], 1.4, 0.4);
                // Up there the compass stands.
                if down < 0.0 {
                    s.run(&[(0.0, y), (0.06, y)], 3.6, 0.8);
                    for n in 0..5 {
                        s.stroke((0.10 + n as f32 * 0.022, y), (0.0, 9.0 * down), 2.0, 0.6 - n as f32 * 0.1);
                    }
                }
            }
            s.run(&[(0.985, 0.455), (0.985, 0.545)], 3.6, 0.8);
            s.run(&[(0.985, 0.5), (0.955, 0.5)], 1.8, 0.6);
        }
        Lines::Hexes => {
            // Cells of a honeycomb, thinning out from the edge.
            let r = s.half * 0.034;
            let (across, down) = (r * 3f32.sqrt(), r * 1.5);
            for row in 0..(s.high / down) as i32 + 1 {
                for col in 0..(s.half / across) as i32 + 2 {
                    let cx = col as f32 * across + if row % 2 == 0 { 0.0 } else { across / 2.0 };
                    let cy = row as f32 * down;
                    let (u, v) = (cx / s.half, (cy / s.high - 0.5).abs() * 2.0);
                    // How near the rim: 1 on it.
                    let near = (u.powi(4) + v.powi(4)).powf(0.25);
                    let chance = ((near - 0.86) / 0.14).clamp(0.0, 1.0);
                    let dice = odd((row * 131 + col * 17 + 7) as u32);
                    // Up in the middle the compass stands.
                    if chance <= 0.0 || (u < 0.44 && cy < s.high / 2.0) || dice > chance * 1.1 {
                        continue;
                    }
                    let points: Vec<_> = (0..=6).map(|n| (n as f32 * 60.0 + 30.0).to_radians()).map(|a| ((cx + r * 0.9 * a.cos()) / s.half, (cy + r * 0.9 * a.sin()) / s.high)).collect();
                    s.run(&points, 1.8, 0.2 + 0.55 * chance * (0.5 + dice / 2.0));
                    if dice < 0.12 {
                        let (x, y) = s.at((cx / s.half, cy / s.high));
                        s.cv.shape(x - r, y - r, x + r, y + r, s.c, 46, move |px, py| (px - x).abs().max((px - x).abs() * 0.5 + (py - y).abs() * 0.866) - r * 0.72);
                    }
                }
            }
        }
        Lines::Circuit => {
            for (y, down) in [(0.0, 1.0f32), (1.0, -1.0)] {
                let at = |v: f32| y + v * down;
                // Up in the middle the compass stands.
                if down < 0.0 {
                    s.run(&[(0.0, at(0.030)), (0.42, at(0.030))], 3.0, 0.75);
                    s.run(&[(0.14, at(0.030)), (0.17, at(0.054)), (0.36, at(0.054))], 1.6, 0.5);
                    s.ring((0.36, at(0.054)), 6.0, 2.0, 0.8);
                    s.dot((0.0, at(0.030)), 6.0, 0.8);
                } else {
                    s.dot((0.42, at(0.030)), 5.0, 0.8);
                }
                s.run(&[(0.42, at(0.030)), (0.46, at(0.062)), (0.80, at(0.062)), (0.93, at(0.165)), (0.93, at(0.33)), (0.985, at(0.375)), (0.985, at(0.5))], 3.0, 0.75);
                s.run(&[(0.56, at(0.062)), (0.59, at(0.040)), (0.86, at(0.040)), (0.965, at(0.125)), (0.965, at(0.25))], 1.6, 0.5);
                s.run(&[(0.70, at(0.062)), (0.73, at(0.086)), (0.79, at(0.086))], 1.6, 0.5);
                s.run(&[(0.93, at(0.25)), (0.90, at(0.274)), (0.90, at(0.34))], 1.6, 0.5);
                for (x, y) in [(0.79, 0.086), (0.965, 0.25), (0.90, 0.34)] {
                    s.ring((x, at(y)), 6.0, 2.0, 0.8);
                }
            }
            s.dot((0.985, 0.5), 6.0, 0.9);
        }
        Lines::Ticks => {
            // A scale all the way round, longer at every fifth.
            for n in -45i32..=45 {
                let one = outline(0.985, n as f32 * 2.0, n as f32 * 2.0 + 0.1)[0];
                let (dx, dy) = (-one.0 * s.half, (0.5 - one.1) * s.high);
                let far = dx.hypot(dy).max(1.0);
                let (long, thick, a) = if n % 5 == 0 { (26.0, 3.0, 0.85) } else { (12.0, 1.8, 0.5) };
                s.stroke(one, (dx / far * long, dy / far * long), thick, a);
            }
            s.run(&outline(0.94, -20.0, 20.0), 1.4, 0.4);
        }
        Lines::Wings => {
            // Feathers from the temples, one over the other.
            for n in 0..5 {
                let k = n as f32;
                let a = 0.85 - 0.13 * k;
                for (y, down) in [(0.5, -1.0f32), (0.5, 1.0)] {
                    let end = (0.985 - 0.022 * k, y + down * (0.46 - 0.055 * k));
                    let start = (0.990 - 0.012 * k, y + down * (0.035 + 0.035 * k));
                    s.run(&curve(start, (0.992 - 0.010 * k, end.1 - down * 0.10), (end.0 - 0.11 + 0.012 * k, end.1)), 3.2 - 0.35 * k, a);
                }
            }
            s.run(&[(0.0, 0.947), (0.10, 0.965), (0.40, 0.965)], 2.6, 0.7);
            s.run(&[(0.44, 0.035), (0.70, 0.035), (0.74, 0.052)], 2.6, 0.7);
        }
        Lines::Hairline => {
            for (from, to) in [(-86.0, -48.0), (-40.0, -6.0), (6.0, 40.0), (48.0, 86.0)] {
                s.run(&outline(0.985, from, to), 1.6, 0.8);
            }
            s.dot((0.985, 0.5), 3.5, 0.9);
        }
    }
}

/// `size` is the visor's picture, both even.
pub fn rim(look: &Look, lines: Lines, (wide, high): (usize, usize)) -> Rim {
    let c = look.accent;
    let part = |from: f32| both(wide, high / 2, |cv| half(lines, &mut Sheet { cv, half: wide as f32 / 2.0, high: high as f32, from, c }));
    let (top, bottom) = (part(0.0), part(high as f32 / 2.0));
    let sweep = {
        let w = wide * 9 / 10;
        let mut p = Picture { w, h: 46, rgba: vec![0; w * 46 * 4] };
        for (n, px) in p.rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((n % w) as f32 / w as f32, (n / w) as f32);
            let side = (1.0 - (2.0 * x - 1.0).abs().powi(4)).max(0.0);
            // A bright line with a tail above it.
            let a = if y > 42.0 { 1.0 } else { (y / 42.0).powi(3) * 0.45 };
            px.copy_from_slice(&[c[0], c[1], c[2], (a * side * 230.0) as u8]);
        }
        p
    };
    let word = {
        let f = &look.fonts.text;
        let (big, small) = ("Visor on", "Helmet sealed");
        let w = width(f, big, 44.0).max(width(f, small, 22.0)) + 20.0;
        let mut cv = Canvas::new(w as usize, 92, 1.0);
        cv.text(f, (w - width(f, big, 44.0)) / 2.0, 44.0, big, 44.0, WHITE);
        cv.text(f, (w - width(f, small, 22.0)) / 2.0, 78.0, small, 22.0, c);
        cv.pic
    };
    Rim { top, bottom, sweep, word }
}

/// The compass at the brow, for a heading in degrees.
pub fn heading(look: &Look, at: f32) -> Picture {
    let (w, h) = (900.0f32, 60.0f32);
    let mut cv = Canvas::new(w as usize, h as usize, 1.0);
    let f = &look.fonts.text;
    let c = look.accent;
    let per = 9.0;
    let first = (at - w / 2.0 / per).ceil() as i32;
    for d in first..(at + w / 2.0 / per) as i32 {
        if d % 5 != 0 {
            continue;
        }
        let x = w / 2.0 + (d as f32 - at) * per;
        // Thinner towards the ends.
        let k = (1.0 - ((x - w / 2.0) / (w / 2.0)).powi(4)).max(0.0);
        let dim = |c: [u8; 3]| c.map(|v| (f32::from(v) * (0.35 + 0.65 * k)) as u8);
        let whole = d.rem_euclid(360);
        cv.line((x, h - 2.0), (x, h - if d % 15 == 0 { 12.0 } else { 7.0 }), if d % 15 == 0 { 2.0 } else { 1.4 }, dim(c));
        if d % 15 == 0 && k > 0.25 {
            let name = match whole {
                0 => "N".to_owned(),
                90 => "E".to_owned(),
                180 => "S".to_owned(),
                270 => "W".to_owned(),
                n => format!("{n:03}"),
            };
            let size = if whole % 90 == 0 { 24.0 } else { 18.0 };
            cv.text(f, x - width(f, &name, size) / 2.0, h - 18.0, &name, size, dim(if whole % 90 == 0 { WHITE } else { SOFT }));
        }
    }
    cv.pic
}

/// Corners around the part that is being moved.
pub fn frame(w: usize, h: usize, c: [u8; 3]) -> Picture {
    let mut cv = Canvas::new(w.max(8), h.max(8), 1.0);
    let (w, h) = (cv.pic.w as f32, cv.pic.h as f32);
    cv.round([1.0, 1.0, w - 2.0, h - 2.0], 6.0, 6.0, c, 26, None);
    cv.round([1.0, 1.0, w - 2.0, h - 2.0], 6.0, 6.0, c, 120, Some(1.4));
    let long = (w.min(h) * 0.3).clamp(8.0, 34.0);
    for (x, sx) in [(2.5, 1.0), (w - 2.5, -1.0)] {
        for (y, sy) in [(2.5, 1.0), (h - 2.5, -1.0)] {
            cv.line((x, y), (x + sx * long, y), 4.0, WHITE);
            cv.line((x, y), (x, y + sy * long), 4.0, WHITE);
        }
    }
    cv.pic
}

/// A dark plate with round corners and a soft edge behind what you look at. Small: it is stretched to its size.
pub fn plate(w: usize, h: usize) -> Picture {
    let (w, h) = (w.max(4), h.max(4));
    let (fw, fh) = (w as f32, h as f32);
    let round = (fw.min(fh) / 2.0).min(16.0);
    let soft = round.min(10.0);
    let rgba = (0..w * h).flat_map(|n| {
        let (x, y) = ((n % w) as f32 + 0.5 - fw / 2.0, (n / w) as f32 + 0.5 - fh / 2.0);
        let (ax, ay) = (x.abs() - (fw / 2.0 - round), y.abs() - (fh / 2.0 - round));
        // How far inside its edge.
        let inside = round - ax.max(0.0).hypot(ay.max(0.0)) - ax.max(ay).min(0.0);
        let k = (inside / soft).clamp(0.0, 1.0);
        [DEEP[0], DEEP[1], DEEP[2], (215.0 * k * k * (3.0 - 2.0 * k)) as u8]
    });
    Picture { w, h, rgba: rgba.collect() }
}

/// Where you look.
pub fn ring(c: [u8; 3], scale: f32) -> Picture {
    let d = 44.0 * scale;
    let mut cv = Canvas::new(d as usize, d as usize, 1.0);
    cv.round([4.0, 4.0, d - 8.0, d - 8.0], d / 2.0 - 4.0, d / 2.0 - 4.0, [0; 3], 150, Some(6.0));
    cv.round([5.0, 5.0, d - 10.0, d - 10.0], d / 2.0 - 5.0, d / 2.0 - 5.0, c, 230, Some(3.0));
    cv.pic
}

/// A dot to look at, with a ring that closes in on it as its time runs out.
pub fn target(left: f32) -> Picture {
    let (d, mid) = (120.0f32, 60.0f32);
    let mut cv = Canvas::new(d as usize, d as usize, 1.0);
    let mut circle = |r: f32, c: [u8; 3], a: u8, line: Option<f32>| cv.round([mid - r, mid - r, 2.0 * r, 2.0 * r], r, r, c, a, line);
    circle(16.0, [0; 3], 210, None);
    circle(12.0, WHITE, 255, None);
    circle(4.0, [230, 40, 40], 255, None);
    let r = 18.0 + 36.0 * left.clamp(0.0, 1.0);
    circle(r + 1.0, [0; 3], 130, Some(6.0));
    circle(r, WHITE, 235, Some(3.0));
    cv.pic
}

/// A button by its bits, or a stick by its name.
pub enum With {
    Button(u32),
    Stick(&'static str),
}

/// The box in the middle of the view while you move things: what is chosen, how it stands, and what does what.
pub fn words(look: &Look, title: &str, which: &str, how: &str, keys: &[(With, &str)]) -> Picture {
    let f = &look.fonts;
    let (w, row) = (700.0f32, 44.0f32);
    let h = 122.0 + row * keys.len().div_ceil(2) as f32;
    let mut cv = Canvas::new(w as usize, h as usize, 1.0);
    cv.round([0.0, 0.0, w, h], 20.0, 20.0, [DEEP[0], DEEP[1], DEEP[2]], 232, None);
    cv.round([1.0, 1.0, w - 2.0, h - 2.0], 20.0, 20.0, look.accent, 150, Some(1.6));
    cv.text(&f.bold, 28.0, 46.0, title, 32.0, WHITE);
    cv.text(&f.text, w - 28.0 - width(&f.text, which, 20.0), 44.0, which, 20.0, SOFT);
    cv.text(&f.word, 28.0, 82.0, how, 24.0, look.accent);
    cv.round([28.0, 98.0, w - 56.0, 1.4], 0.0, 0.0, look.accent, 90, None);
    for (n, (with, what)) in keys.iter().enumerate() {
        let (x, mid) = (28.0 + (w / 2.0 - 14.0) * (n % 2) as f32, 124.0 + row * (n / 2) as f32);
        let end = match with {
            With::Button(b) => marks(&mut cv, f, x, mid, *b, true),
            With::Stick(name) => {
                let wide = width(&f.bold, name, 17.0) + 20.0;
                cv.round([x, mid - 14.0, wide, 28.0], 14.0, 14.0, WHITE, 36, None);
                cv.round([x, mid - 14.0, wide, 28.0], 14.0, 14.0, WHITE, 160, Some(1.4));
                cv.text(&f.bold, x + 10.0, mid + 6.0, name, 17.0, WHITE);
                x + wide
            }
        };
        cv.text(&f.text, end + 10.0, mid + 7.0, what, 20.0, WHITE);
    }
    cv.pic
}

/// A few lines to read in the middle of the view. What the game's console takes is set apart.
pub fn note(look: &Look, title: &str, lines: &[String]) -> Picture {
    let f = &look.fonts;
    let wide = 820.0f32;
    let mut rows: Vec<(String, bool)> = Vec::new();
    for l in lines {
        let typed = l.starts_with("r_");
        let mut row = String::new();
        for word in l.split(' ') {
            let longer = if row.is_empty() { word.to_owned() } else { format!("{row} {word}") };
            if width(&f.text, &longer, 24.0) > wide - 60.0 && !row.is_empty() {
                rows.push((std::mem::replace(&mut row, word.to_owned()), typed));
            } else {
                row = longer;
            }
        }
        rows.push((row, typed));
    }
    let h = 92.0 + rows.len() as f32 * 36.0;
    let mut cv = Canvas::new(wide as usize, h as usize, 1.0);
    cv.round([0.0, 0.0, wide, h], 20.0, 20.0, [DEEP[0], DEEP[1], DEEP[2]], 235, None);
    cv.round([1.0, 1.0, wide - 2.0, h - 2.0], 20.0, 20.0, look.accent, 150, Some(1.6));
    cv.text(&f.bold, 30.0, 48.0, title, 32.0, WHITE);
    for (n, (row, typed)) in rows.iter().enumerate() {
        let y = 92.0 + n as f32 * 36.0;
        if *typed {
            cv.text(&f.bold, 30.0, y, row, 24.0, look.accent);
        } else {
            cv.text(&f.text, 30.0, y, row, 24.0, WHITE);
        }
    }
    cv.pic
}

/// So much of a picture, opened from its middle to both sides.
pub fn opened(p: &Picture, k: f32) -> Picture {
    let mut p = p.clone();
    let (w, mid) = (p.w, p.w as f32 / 2.0);
    let edge = mid * k;
    let left: Vec<f32> = (0..w).map(|x| ((edge - (x as f32 - mid).abs()) / 60.0).clamp(0.0, 1.0)).collect();
    for row in p.rgba.chunks_exact_mut(w * 4) {
        for (c, k) in row.chunks_exact_mut(4).zip(&left) {
            if *k < 1.0 {
                c[3] = (f32::from(c[3]) * k) as u8;
            }
        }
    }
    p
}
