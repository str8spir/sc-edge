//! More ways for one picture of the HUD to become the next: cards that turn over, the way each maker's things move,
//! a lens that snaps in, and ink that spreads. And the cracks in a part of the HUD that is broken.

use super::change::{at, dice, over, paint, thin, Pixel};
use super::{change, Picture};

fn ease(k: f32) -> f32 {
    1.0 - (1.0 - k.clamp(0.0, 1.0)).powi(3)
}

/// Falls, and comes to rest after two small bounces.
fn falls(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    match k {
        k if k < 0.45 => (k / 0.45).powi(2),
        k if k < 0.75 => 1.0 - 0.10 * (1.0 - ((k - 0.60) / 0.15).powi(2)),
        k if k < 0.92 => 1.0 - 0.03 * (1.0 - ((k - 0.835) / 0.085).powi(2)),
        _ => 1.0,
    }
}

/// Between two points of a picture, so that what is turned or drawn larger has no steps.
fn soft(p: &Picture, x: f32, y: f32) -> Pixel {
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (u, v) = (x - x0, y - y0);
    let (x0, y0) = (x0 as i32, y0 as i32);
    let all = [(at(p, x0, y0), (1.0 - u) * (1.0 - v)), (at(p, x0 + 1, y0), u * (1.0 - v)), (at(p, x0, y0 + 1), (1.0 - u) * v), (at(p, x0 + 1, y0 + 1), u * v)];
    let a: f32 = all.iter().map(|(c, k)| f32::from(c[3]) * k).sum();
    if a < 0.5 {
        return [0; 4];
    }
    let of = |i: usize| (all.iter().map(|(c, k)| f32::from(c[i]) * f32::from(c[3]) * k).sum::<f32>() / a) as u8;
    [of(0), of(1), of(2), a as u8]
}

fn lit(c: Pixel, light: [u8; 3], k: f32) -> Pixel {
    let mix = |v: u8, l: u8| (f32::from(v) + (f32::from(l) - f32::from(v)) * k.clamp(0.0, 1.0)) as u8;
    [mix(c[0], light[0]), mix(c[1], light[1]), mix(c[2], light[2]), c[3]]
}

/// The first and last row with anything on it.
fn rows(p: &Picture) -> (f32, f32) {
    let used = |y: &usize| p.rgba[y * p.w * 4..(y + 1) * p.w * 4].chunks_exact(4).any(|c| c[3] > 0);
    let top = (0..p.h).find(used).unwrap_or(0);
    (top as f32, (top..p.h).rev().find(used).unwrap_or(p.h - 1) as f32 + 1.0)
}

/// Turns over like a card, with the new one on its back.
pub(super) fn flip(old: &Picture, new: &Picture, k: f32, light: [u8; 3]) -> Picture {
    let turn = k * k * (3.0 - 2.0 * k) * std::f32::consts::PI;
    let (p, a) = if turn < std::f32::consts::FRAC_PI_2 { (old, turn) } else { (new, turn - std::f32::consts::PI) };
    let (s, c) = a.sin_cos();
    let c = c.max(0.02);
    let (o, n) = (rows(old), rows(new));
    let (top, end) = (o.0.min(n.0), o.1.max(n.1));
    let (mid, half) = ((top + end) / 2.0, new.w as f32 / 2.0);
    let tall = ((end - top) / 2.0).max(1.0);
    paint(new.w, new.h, |x, y| {
        let d = (y as f32 + 0.5 - mid) / tall;
        // The edge that comes towards you is larger.
        let far = c + d * s * 0.28;
        if far <= 0.02 {
            return [0; 4];
        }
        let v = d / far;
        if v.abs() > 1.0 {
            return [0; 4];
        }
        let near = 1.0 / (1.0 - v * s * 0.28).max(0.3);
        let from = soft(p, half + (x as f32 + 0.5 - half) / near, mid + v * tall);
        // It catches the light edge on.
        lit(from, light, s.abs() * s.abs() * 0.55)
    })
}

/// Drake: the old one drops away, the new one falls in and clatters.
pub(super) fn drop(old: &Picture, new: &Picture, k: f32, light: [u8; 3]) -> Picture {
    let h = new.h as f32;
    let away = (k / 0.3).min(1.0);
    let down = falls((k - 0.12) / 0.88);
    let (oy, ny) = ((away * away * h * 0.8) as i32, ((1.0 - down) * -h * 0.7) as i32);
    let hot = if (0.5..0.62).contains(&k) { 1.0 - (k - 0.5) / 0.12 } else { 0.0 };
    paint(new.w, new.h, |x, y| {
        let o = if away < 1.0 { thin(at(old, x, y - oy), 1.0 - away) } else { [0; 4] };
        let n = if k > 0.12 { thin(at(new, x, y - ny), (k - 0.12) / 0.15) } else { [0; 4] };
        over(lit(n, light, hot * 0.5), o)
    })
}

/// Origin: one passes softly over the other.
pub(super) fn glide(old: &Picture, new: &Picture, k: f32) -> Picture {
    let far = new.w as f32 * 0.05;
    let e = k * k * (3.0 - 2.0 * k);
    paint(new.w, new.h, |x, y| {
        let o = thin(at(old, x + (far * e) as i32, y), (1.0 - e * 1.6).max(0.0));
        let n = thin(at(new, x - (far * (1.0 - e)) as i32, y), (e * 1.5 - 0.5).max(0.0));
        over(n, o)
    })
}

/// Anvil: two halves come together and lock, with a flash along the seam.
pub(super) fn lock(old: &Picture, new: &Picture, k: f32, light: [u8; 3]) -> Picture {
    let half = new.w as i32 / 2;
    let open = (k / 0.4).min(1.0);
    let shut = ((k - 0.4) / 0.3).clamp(0.0, 1.0);
    let far = new.w as f32 * 0.16;
    let (p, gap, there) = if k < 0.4 { (old, open * open * far, 1.0 - open * 0.8) } else { (new, (1.0 - shut * shut) * far, 0.3 + shut * 0.7) };
    let seam = if k > 0.7 { 1.0 - (k - 0.7) / 0.3 } else { 0.0 };
    let (top, end) = rows(new);
    paint(new.w, new.h, |x, y| {
        let side = if x < half { -1.0 } else { 1.0 };
        let from = x - (side * gap) as i32;
        let c = if (from < half) == (x < half) { thin(at(p, from, y), there) } else { [0; 4] };
        let d = (x - half).abs() as f32;
        if seam <= 0.0 || d > 26.0 || (y as f32) < top || y as f32 >= end {
            return c;
        }
        let glow = seam * if d < 1.5 { 1.0 } else { (1.0 - d / 26.0).powi(3) * 0.5 };
        over([light[0], light[1], light[2], (glow * 235.0) as u8], c)
    })
}

/// Aegis: the new one rises from behind an edge while the old one sinks behind it.
pub(super) fn rise(old: &Picture, new: &Picture, k: f32, light: [u8; 3]) -> Picture {
    let (o, n) = (rows(old), rows(new));
    let edge = o.1.max(n.1);
    let (sink, up) = (((k / 0.45).min(1.0)).powi(2), ease((k - 0.35) / 0.65));
    let line = (1.0 - (k - 0.4).abs() / 0.4).max(0.0);
    paint(new.w, new.h, |x, y| {
        let c = if k < 0.4 { at(old, x, y - (sink * (edge - o.0)) as i32) } else { at(new, x, y - ((1.0 - up) * (edge - n.0)) as i32) };
        let d = edge - 1.0 - y as f32;
        if d < 0.0 || d > 3.0 || line <= 0.0 {
            return if d < 0.0 { [0; 4] } else { c };
        }
        let out = 1.0 - ((x as f32 / new.w as f32 - 0.5).abs() / 0.45).powi(2);
        over([light[0], light[1], light[2], (line * out.max(0.0) * 255.0 / (1.0 + d)) as u8], c)
    })
}

/// A lens snaps in: the old one swells away, the new one comes in sharp, with a ring of light running out.
pub(super) fn lens(old: &Picture, new: &Picture, k: f32, light: [u8; 3]) -> Picture {
    let (w, h) = (new.w as f32, new.h as f32);
    let (top, end) = rows(new);
    let c = (w / 2.0, (top + end) / 2.0);
    let front = ease(k) * w * 0.62;
    paint(new.w, new.h, |x, y| {
        let d = (x as f32 + 0.5 - c.0, y as f32 + 0.5 - c.1);
        let r = d.0.hypot(d.1 * 1.6);
        let behind = r < front;
        // The glass bulges right at the ring.
        let bulge = (1.0 - (r - front).abs() / (w * 0.09)).max(0.0) * (1.0 - k);
        let m = if behind { 1.0 - bulge * 0.10 } else { 1.0 + bulge * 0.10 - 0.05 * k };
        let p = soft(if behind { new } else { old }, c.0 + d.0 * m, c.1 + d.1 * m);
        let c = if behind { p } else { thin(p, 1.0 - k * 0.7) };
        let ring = (1.0 - (r - front).abs() / (2.0 + h * 0.012)).max(0.0) * (1.0 - k);
        if ring > 0.0 && c[3] > 0 { lit(c, light, ring) } else { c }
    })
}

/// Smooth noise, 0 to 1.
fn noise(x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let s = |v: f32| v * v * (3.0 - 2.0 * v);
    let (u, v) = (s(x - x0), s(y - y0));
    let n = |i: f32, j: f32| dice((x0 + i) as i32 + 40_000, (y0 + j) as i32 + 40_000);
    (n(0.0, 0.0) * (1.0 - u) + n(1.0, 0.0) * u) * (1.0 - v) + (n(0.0, 1.0) * (1.0 - u) + n(1.0, 1.0) * u) * v
}

/// The new one spreads through the old like ink through paper.
pub(super) fn spread(old: &Picture, new: &Picture, k: f32) -> Picture {
    let (w, h) = (new.w as f32, new.h as f32);
    let grain = h / 7.0;
    paint(new.w, new.h, |x, y| {
        let (o, n) = (at(old, x, y), at(new, x, y));
        if o[3] == 0 && n[3] == 0 {
            return [0; 4];
        }
        let far = ((x as f32 / w - 0.5).abs() * 2.0).min(1.0);
        let wet = noise(x as f32 / grain, y as f32 / grain) * 0.55 + noise(x as f32 / grain * 3.1, y as f32 / grain * 3.1) * 0.2;
        let d = k * 1.9 - far * 0.75 - wet - 0.12;
        if d < 0.0 {
            return o;
        }
        // The wet edge is dark, and dries.
        let edge = (1.0 - d / 0.10).max(0.0);
        let c = over(thin(n, d / 0.05), thin(o, 1.0 - d / 0.05));
        let c = lit(c, [10, 14, 24], edge * 0.7);
        [c[0], c[1], c[2], c[3].max((edge * 150.0) as u8)]
    })
}

/// A part of the HUD that is broken, 0 (whole) to 1: split into shards that hang a little out of their place, dim,
/// with cracks between them. `seed` gives each part cracks of its own.
pub fn cracked(p: &Picture, k: f32, seed: i32, light: [u8; 3]) -> Picture {
    if k <= 0.0 || p.w < 8 || p.h < 8 {
        return p.clone();
    }
    let k = k.min(1.0);
    let (top, end) = rows(p);
    let tall = (end - top).max(1.0);
    let c = (p.w as f32 * (0.35 + 0.3 * dice(seed, 1)), top + tall * (0.35 + 0.3 * dice(seed, 2)));
    const N: usize = 7;
    // The cracks run out from where it was struck; between two of them is a shard.
    let mut ways: [f32; N] = std::array::from_fn(|n| (n as f32 + 0.25 + 0.5 * dice(seed, 10 + n as i32)) / N as f32 * std::f32::consts::TAU);
    ways.sort_by(f32::total_cmp);
    let far = (tall * 0.035).clamp(2.0, 9.0) * k;
    let moved: [(f32, f32); N] = std::array::from_fn(|n| {
        let next = if n + 1 < N { ways[n + 1] } else { ways[0] + std::f32::consts::TAU };
        let mid = (ways[n] + next) / 2.0;
        let much = far * (0.4 + 0.9 * dice(seed, 30 + n as i32));
        // Outwards, and all of it sags.
        (mid.cos() * much, mid.sin() * much * 0.7 + far * 0.5)
    });
    paint(p.w, p.h, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - c.0, y as f32 + 0.5 - c.1);
        let r = dx.hypot(dy);
        // A crack is no straight line.
        let bent = (noise(r / 17.0, seed as f32 * 3.0) - 0.5) * 0.5;
        let to = (dy.atan2(dx) + bent).rem_euclid(std::f32::consts::TAU);
        let n = ways.iter().rposition(|w| *w <= to).unwrap_or(N - 1);
        let near = ways.iter().map(|w| { let d = (to - w).abs(); d.min(std::f32::consts::TAU - d) }).fold(f32::MAX, f32::min) * r;
        let from = at(p, x - moved[n].0.round() as i32, y - moved[n].1.round() as i32);
        if from[3] == 0 {
            return [0; 4];
        }
        let gap = 0.6 + 1.1 * k;
        if near < gap {
            return thin([4, 8, 14, 255], k * f32::from(from[3]) / 255.0);
        }
        // Its light has gone in some shards, and a cold edge runs along the cracks.
        let dim = 1.0 - k * (0.25 + 0.4 * dice(seed, 50 + n as i32));
        let c = [(f32::from(from[0]) * dim) as u8, (f32::from(from[1]) * dim) as u8, (f32::from(from[2]) * dim) as u8, from[3]];
        if near < gap + 1.4 { lit(c, light, 0.55 * k) } else { c }
    })
}

/// How a screen looks that has seen years of service: warm, scratched, its edges burnt, a few lines dead.
pub(super) fn worn(p: Picture, scale: f32) -> Picture {
    let s = scale.max(0.3);
    let (w, h) = (p.w as f32, p.h as f32);
    // Long thin scratches, the same every time.
    let marks: Vec<[f32; 5]> = (0..9).map(|n| {
        let (x, y) = (dice(n, 71) * w, dice(n, 72) * h);
        let a = -0.5 + dice(n, 73) * 0.35;
        [x, y, a.cos(), a.sin(), (30.0 + 90.0 * dice(n, 74)) * s]
    }).collect();
    let line = (3.0 * s).round().max(2.0) as i32;
    paint(p.w, p.h, |x, y| {
        let c = at(&p, x, y);
        if c[3] == 0 {
            return c;
        }
        let light = f32::from(c[0].max(c[1]).max(c[2])) / 255.0;
        let (fx, fy) = (x as f32, y as f32);
        // Blotches where the coating is gone, and rows that no longer light up fully.
        let blotch = noise(fx / (22.0 * s), fy / (22.0 * s)) * 0.6 + noise(fx / (7.0 * s), fy / (7.0 * s)) * 0.4;
        let mut much = 0.80 + 0.28 * blotch;
        // Not over words, or they look struck out.
        let word = light > 0.33;
        if dice(y / line, 5) > 0.93 {
            much *= if word { 0.90 } else { 0.62 };
        }
        if y % line == 0 {
            much *= if word { 0.94 } else { 0.86 };
        }
        let near = marks.iter().filter(|m| { let along = (fx - m[0]) * m[2] + (fy - m[1]) * m[3]; (0.0..m[4]).contains(&along) }).map(|m| ((fy - m[1]) * m[2] - (fx - m[0]) * m[3]).abs()).fold(f32::MAX, f32::min);
        let scratch = if near < 0.8 * s { if word { 0.16 } else { 0.55 } } else { 0.0 };
        // Its white has gone yellow; what is dark has a little of the lamp behind it.
        let warm = [1.0, 0.90, 0.74];
        let glow = [26.0, 15.0, 8.0];
        let of = |i: usize| ((f32::from(c[i]) * warm[i] * much + glow[i] * (1.0 - light)) * (1.0 - scratch) + 235.0 * warm[i] * scratch * 0.35).min(255.0) as u8;
        let a = f32::from(c[3]) * if light < 0.33 { 0.86 + 0.14 * blotch } else { much.min(1.0) };
        [of(0), of(1), of(2), a as u8]
    })
}

/// The largest of each point's neighbours within `r`, along rows and then columns.
fn wider(v: &[u8], w: usize, h: usize, r: usize) -> Vec<u8> {
    let mut a = vec![0u8; v.len()];
    for y in 0..h {
        for x in 0..w {
            a[y * w + x] = *v[y * w + x.saturating_sub(r)..(y * w + (x + r + 1).min(w))].iter().max().unwrap_or(&0);
        }
    }
    let mut b = vec![0u8; v.len()];
    for y in 0..h {
        for yy in y.saturating_sub(r)..(y + r + 1).min(h) {
            for x in 0..w {
                b[y * w + x] = b[y * w + x].max(a[yy * w + x]);
            }
        }
    }
    b
}

/// Cut out like the panels of a comic: black, with a thick white edge and a red one behind it.
pub(super) fn comic(p: Picture, scale: f32) -> Picture {
    let s = scale.max(0.3);
    let (w, h) = (p.w, p.h);
    let light = |c: &[u8]| c[0].max(c[1]).max(c[2]);
    let shape: Vec<u8> = p.rgba.chunks_exact(4).map(|c| if c[3] > 70 { 255 } else { 0 }).collect();
    let thick = (2.4 * s).round().max(1.0) as usize;
    let edge = wider(&shape, w, h, thick);
    // Words with no dark behind them would drown in white: theirs is a black edge.
    let dark: Vec<u8> = p.rgba.chunks_exact(4).map(|c| if c[3] > 110 && light(c) < 86 { 255 } else { 0 }).collect();
    let near = wider(&dark, w, h, (3.0 * s).round().max(1.0) as usize);
    let stands: Vec<u8> = shape.iter().zip(&near).map(|(a, b)| *a.min(b)).collect();
    let white = wider(&stands, w, h, thick);
    let (ox, oy) = ((5.0 * s).round() as i32, (4.0 * s).round() as i32);
    let dot = (5.0 * s).max(3.0);
    paint(w, h, |x, y| {
        let n = y as usize * w + x as usize;
        let c = at(&p, x, y);
        if shape[n] > 0 {
            let bright = f32::from(light(&c)) / 255.0;
            if bright > 0.34 {
                // Flat colours, as printed.
                let flat = |v: u8| (((f32::from(v) / 51.0).round() * 51.0) * 1.06).min(255.0) as u8;
                return [flat(c[0]), flat(c[1]), flat(c[2]), 255];
            }
            // A raster of dots towards the lower edge.
            let (u, v) = ((x as f32 / dot).fract() - 0.5, (y as f32 / dot).fract() - 0.5);
            let big = 0.10 + 0.22 * (y as f32 / h as f32);
            return if u * u + v * v < big * big { [46, 44, 58, 236] } else { [14, 13, 19, 236] };
        }
        if white[n] > 0 {
            return [250, 250, 246, 255];
        }
        if edge[n] > 0 {
            return [14, 13, 19, 240];
        }
        let (bx, by) = (x - ox, y - oy);
        if bx >= 0 && by >= 0 && white[by as usize * w + bx as usize] > 0 { [228, 19, 43, 240] } else { [0; 4] }
    })
}

/// Drawn with a brush: dark ink on washed paper with a ragged edge.
pub(super) fn ink(p: Picture, scale: f32) -> Picture {
    let s = scale.max(0.3);
    let of = |c: &[u8]| (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    // Where a colour fills the ground, words are left out of it; and paper lies under every word.
    let filled: Vec<u8> = p.rgba.chunks_exact(4).map(|c| { let (l, d) = of(c); if c[3] > 120 && l > 80 && l - d > 44 { 255 } else { 0 } }).collect();
    let filled = change::blur(&filled, p.w, p.h, (5.0 * s).round().max(1.0) as usize);
    let words: Vec<u8> = p.rgba.chunks_exact(4).map(|c| if of(c).0 > 110 { c[3] } else { 0 }).collect();
    let under = change::blur(&wider(&words, p.w, p.h, (3.0 * s).round().max(1.0) as usize), p.w, p.h, (1.5 * s).round().max(1.0) as usize);
    paint(p.w, p.h, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        // The line trembles a little.
        let push = |seed: f32| ((noise(fx / (9.0 * s) + seed, fy / (9.0 * s)) - 0.5) * 1.8 * s).round() as i32;
        let c = at(&p, x + push(0.0), y + push(50.0));
        let n = y as usize * p.w + x as usize;
        let below = f32::from(under[n]) / 255.0;
        if c[3] == 0 && below == 0.0 {
            return c;
        }
        let light = f32::from(c[0].max(c[1]).max(c[2])) / 255.0;
        let low = f32::from(c[0].min(c[1]).min(c[2])) / 255.0;
        let strong = ((light - 0.30) / 0.30).clamp(0.0, 1.0);
        let wash = noise(fx / (26.0 * s), fy / (26.0 * s)) * 0.6 + noise(fx / (6.0 * s), fy / (6.0 * s)) * 0.4;
        let paper = [232.0 - 22.0 * wash, 236.0 - 20.0 * wash, 232.0 - 14.0 * wash];
        // White is written in black; a colour keeps its tone, as thinned ink.
        let colour = ((light - low) * 1.3).clamp(0.0, 1.0);
        let pen: [f32; 3] = std::array::from_fn(|i| 18.0 + (f32::from(c[i]) * 0.62 - 18.0).max(0.0) * colour);
        let a = f32::from(c[3]) / 255.0;
        // The paper frays where the ground was thin.
        let ground = ((a.max(below) - 0.10 - 0.22 * (1.0 - wash)) * 3.2).clamp(0.0, 1.0) * 0.86;
        let dry = 1.0 - 0.30 * (noise(fx / (2.2 * s), fy / (11.0 * s)) - 0.35).max(0.0);
        let there = (ground + (1.0 - ground) * strong * a).max(strong * a * dry);
        let k = strong * dry;
        let left_out = ((f32::from(filled[n]) / 255.0 - 0.38) * 6.0).clamp(0.0, 1.0) * ((low - 0.45) * 4.0).clamp(0.0, 1.0);
        let (pen, k) = if left_out > 0.0 { let teal = [36.0, 92.0, 104.0]; (std::array::from_fn(|i| teal[i] + (paper[i] - teal[i]) * left_out), 1.0) } else { (pen, k) };
        let of = |i: usize| (paper[i] + (pen[i] - paper[i]) * k) as u8;
        [of(0), of(1), of(2), (there * 255.0) as u8]
    })
}
