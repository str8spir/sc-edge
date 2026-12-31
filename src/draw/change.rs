//! How one picture of the HUD becomes the next as a layer opens or the mode changes, and the finishes that go
//! over any design: glass, hologram, bare, and the curve of a visor. All of them work on the finished picture,
//! so that every design has them.

use super::things::{Flight, Which};
use super::{moves, Picture};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Change {
    /// The one that was there from the start.
    #[default]
    Fade,
    /// A line of light runs from the middle to both ends and leaves the new one behind it.
    Sweep,
    /// The two halves part to the sides, the new ones come in after them.
    Slide,
    /// Closes to a line and opens again.
    Unfold,
    /// Torn like a hologram that finds its picture.
    Glitch,
    /// The new buttons spring out of the middle one after another.
    Spring,
    /// At once.
    Still,
    /// Turns over like a card.
    Flip,
    /// Falls in and clatters.
    Drop,
    /// One passes softly over the other.
    Glide,
    /// Two halves come together and lock.
    Lock,
    /// Rises from behind an edge.
    Rise,
    /// A lens snaps in.
    Lens,
    /// Spreads like ink through paper.
    Ink,
    /// The way the things of the ship's maker move: `of_maker` says which of these.
    Maker,
}

pub const CHANGES: [(&str, Change); 15] = [
    ("fade", Change::Fade), ("sweep", Change::Sweep), ("slide", Change::Slide), ("unfold", Change::Unfold), ("glitch", Change::Glitch), ("spring", Change::Spring), ("still", Change::Still),
    ("flip", Change::Flip), ("drop", Change::Drop), ("glide", Change::Glide), ("lock", Change::Lock), ("rise", Change::Rise), ("lens", Change::Lens), ("ink", Change::Ink), ("maker", Change::Maker),
];

impl Change {
    pub fn named(name: &str) -> Change {
        CHANGES.iter().find(|c| c.0 == name).map_or(Change::Fade, |c| c.1)
    }

    /// How long it takes, in seconds.
    pub fn lasts(self) -> f32 {
        match self {
            Change::Fade => 0.22,
            Change::Slide => 0.26,
            Change::Sweep | Change::Glitch => 0.32,
            Change::Unfold => 0.34,
            Change::Spring => 0.42,
            Change::Lens => 0.34,
            Change::Glide | Change::Lock | Change::Rise | Change::Maker => 0.38,
            Change::Flip | Change::Drop => 0.46,
            Change::Ink => 0.55,
            Change::Still => 0.0,
        }
    }

    /// How the things of a ship's maker move, by the first letters of its class; on foot they fade.
    pub fn of_maker(self, code: Option<&str>) -> Change {
        if self != Change::Maker {
            return self;
        }
        match code.unwrap_or("") {
            "" => Change::Fade,
            "DRAK" | "ARGO" | "GRIN" | "GLSN" | "TMBL" => Change::Drop,
            "ORIG" | "CRUS" => Change::Glide,
            "ANVL" | "KRIG" | "MRAI" => Change::Lock,
            "AEGS" | "RSI" => Change::Rise,
            "MISC" | "CNOU" => Change::Slide,
            // The strangers' things do not move like ours.
            "ESPR" | "VNCL" | "XIAN" | "XNAA" | "GAMA" | "BANU" => Change::Ink,
            _ => Change::Sweep,
        }
    }

    /// The picture `k` of the way from the old one to the new, 0 to 1, with `light` for what shines.
    pub fn step(self, old: &Picture, new: &Picture, k: f32, light: [u8; 3]) -> Picture {
        let k = k.clamp(0.0, 1.0);
        if k >= 1.0 {
            return new.clone();
        }
        match self {
            Change::Still => new.clone(),
            Change::Fade => super::between(old, new, k),
            Change::Sweep => sweep(&onto(old, new.w, new.h), new, k, light),
            Change::Slide => slide(&onto(old, new.w, new.h), new, k),
            Change::Unfold => unfold(&onto(old, new.w, new.h), new, k, light),
            Change::Glitch => glitch(&onto(old, new.w, new.h), new, k, light),
            Change::Spring => Flight::new(old, new, Which::Whole).spring(k, light),
            Change::Flip => moves::flip(&onto(old, new.w, new.h), new, k, light),
            Change::Drop => moves::drop(&onto(old, new.w, new.h), new, k, light),
            Change::Glide | Change::Maker => moves::glide(&onto(old, new.w, new.h), new, k),
            Change::Lock => moves::lock(&onto(old, new.w, new.h), new, k, light),
            Change::Rise => moves::rise(&onto(old, new.w, new.h), new, k, light),
            Change::Lens => moves::lens(&onto(old, new.w, new.h), new, k, light),
            Change::Ink => moves::spread(&onto(old, new.w, new.h), new, k),
        }
    }
}

pub(super) type Pixel = [u8; 4];

pub(super) fn at(p: &Picture, x: i32, y: i32) -> Pixel {
    if x < 0 || y < 0 || x as usize >= p.w || y as usize >= p.h {
        return [0; 4];
    }
    let i = (y as usize * p.w + x as usize) * 4;
    [p.rgba[i], p.rgba[i + 1], p.rgba[i + 2], p.rgba[i + 3]]
}

pub(super) fn thin(c: Pixel, k: f32) -> Pixel {
    [c[0], c[1], c[2], (f32::from(c[3]) * k.clamp(0.0, 1.0)) as u8]
}

/// One see-through pixel over another.
pub(super) fn over(top: Pixel, under: Pixel) -> Pixel {
    let (a, b) = (u32::from(top[3]), u32::from(under[3]));
    if a == 255 || b == 0 {
        return if a == 0 { under } else { top };
    }
    if a == 0 {
        return under;
    }
    let all = a + b * (255 - a) / 255;
    let mix = |i: usize| ((u32::from(top[i]) * a + u32::from(under[i]) * b * (255 - a) / 255) / all).min(255) as u8;
    [mix(0), mix(1), mix(2), all as u8]
}

pub(super) fn paint(w: usize, h: usize, f: impl Fn(i32, i32) -> Pixel) -> Picture {
    let mut rgba = vec![0; w * h * 4];
    for (n, px) in rgba.chunks_exact_mut(4).enumerate() {
        px.copy_from_slice(&f((n % w) as i32, (n / w) as i32));
    }
    Picture { w, h, rgba }
}

/// The same picture on a sheet of another size: around the same middle, on the same bottom line.
pub(super) fn onto(p: &Picture, w: usize, h: usize) -> std::borrow::Cow<'_, Picture> {
    if (p.w, p.h) == (w, h) {
        return std::borrow::Cow::Borrowed(p);
    }
    let (dx, dy) = ((p.w as i32 - w as i32) / 2, p.h as i32 - h as i32);
    std::borrow::Cow::Owned(paint(w, h, |x, y| at(p, x + dx, y + dy)))
}

fn ease(k: f32) -> f32 {
    1.0 - (1.0 - k) * (1.0 - k)
}

/// The first and last row with anything on it, of both.
fn rows(a: &Picture, b: &Picture) -> (i32, i32) {
    let used = |p: &Picture, y: &usize| p.rgba[y * p.w * 4..(y + 1) * p.w * 4].chunks_exact(4).any(|c| c[3] > 0);
    let there = |y: &usize| used(a, y) || used(b, y);
    let top = (0..a.h).find(&there).unwrap_or(0);
    (top as i32, (top..a.h).rev().find(&there).unwrap_or(a.h - 1) as i32)
}

fn sweep(old: &Picture, new: &Picture, k: f32, light: [u8; 3]) -> Picture {
    let half = new.w as f32 / 2.0;
    let soft = (new.h as f32 * 0.16).max(6.0);
    let front = ease(k) * (half + soft);
    paint(new.w, new.h, |x, y| {
        let d = front - (x as f32 - half).abs();
        let (o, n) = (at(old, x, y), at(new, x, y));
        if o[3] == 0 && n[3] == 0 {
            return [0; 4];
        }
        if d < 0.0 {
            return o;
        }
        // Behind the light the new one cools down from white hot.
        let hot = (1.0 - d / soft).max(0.0);
        let c = if d < 1.5 { over(thin(n, d / 1.5), o) } else { n };
        let mix = |v: u8, l: u8| (f32::from(v) + (f32::from(l) - f32::from(v)) * hot * 0.75) as u8;
        [mix(c[0], light[0]), mix(c[1], light[1]), mix(c[2], light[2]), (f32::from(c[3]) + (255.0 - f32::from(c[3])) * hot * hot * 0.8) as u8]
    })
}

fn slide(old: &Picture, new: &Picture, k: f32) -> Picture {
    let far = new.h as f32 * 0.22;
    let (gone, come) = ((k / 0.45).min(1.0), ease(((k - 0.3) / 0.7).max(0.0)));
    let half = new.w as i32 / 2;
    paint(new.w, new.h, |x, y| {
        let way = if x < half { -1.0 } else { 1.0 };
        // Each half stays on its side of the middle.
        let same = |from: i32| (from < half) == (x < half);
        let ox = x - (way * far * gone * gone) as i32;
        let nx = x - (way * far * (1.0 - come)) as i32;
        let o = if gone < 1.0 && same(ox) { thin(at(old, ox, y), 1.0 - gone) } else { [0; 4] };
        let n = if come > 0.0 && same(nx) { thin(at(new, nx, y), come) } else { [0; 4] };
        over(n, o)
    })
}

fn unfold(old: &Picture, new: &Picture, k: f32, light: [u8; 3]) -> Picture {
    let (top, end) = rows(old, new);
    let (mid, tall) = ((top + end) as f32 / 2.0, (end - top) as f32 / 2.0 + 1.0);
    // Shut by 0.4, then open.
    let (p, open) = if k < 0.4 { (old, 1.0 - ease(k / 0.4)) } else { (new, ease((k - 0.4) / 0.6)) };
    let open = open.max(0.004);
    let line = 1.0 - ((k - 0.4).abs() / 0.22).min(1.0);
    let thick = (tall * 0.012).max(1.0);
    paint(new.w, new.h, |x, y| {
        let d = y as f32 - mid;
        let c = if d.abs() <= tall * open { thin(at(p, x, (mid + d / open).round() as i32), 0.35 + 0.65 * open) } else { [0; 4] };
        if line <= 0.0 || d.abs() > thick * 3.0 {
            return c;
        }
        // The line of light it closes to, thinner towards its ends.
        let out = 1.0 - ((x as f32 / new.w as f32 - 0.5).abs() / 0.36).powi(2);
        let glow = line * out.max(0.0) * (1.0 - d.abs() / (thick * 3.0));
        over([light[0], light[1], light[2], (glow * 255.0) as u8], c)
    })
}

/// A number of its own for each line and moment, the same every time.
pub(super) fn dice(a: i32, b: i32) -> f32 {
    let mut n = (a as u32).wrapping_mul(374_761_393).wrapping_add((b as u32).wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    f32::from(((n ^ (n >> 16)) & 0xFFFF) as u16) / 65535.0
}

fn glitch(old: &Picture, new: &Picture, k: f32, light: [u8; 3]) -> Picture {
    let band = (new.h as f32 / 26.0).max(3.0) as i32;
    let beat = (k * 9.0) as i32;
    let wild = (1.0 - k) * (1.0 - k);
    // Each band settles in its own time.
    let bands: Vec<(bool, i32, f32)> = (0..=new.h as i32 / band)
        .map(|n| {
            let there = k > 0.12 + 0.6 * dice(n, 7);
            let torn = dice(n, beat + 11) < 0.55 * wild + 0.1 * f32::from(u8::from(k < 0.8));
            (there, if torn { ((dice(n, beat) - 0.5) * new.h as f32 * 0.5 * wild.max(0.12)) as i32 } else { 0 }, if torn { 1.0 } else { 0.0 })
        })
        .collect();
    let fringe = ((new.h as f32 * 0.02 * wild) as i32).max(i32::from(wild > 0.05));
    let scan = (k * new.h as f32 * 1.15) as i32;
    paint(new.w, new.h, |x, y| {
        let (there, push, torn) = bands[(y / band) as usize];
        let p = if there { new } else { old };
        let c = at(p, x - push, y);
        let c = if there || wild > 0.7 { c } else { thin(c, 0.55) };
        // Its colours come apart a little.
        let c = if fringe > 0 && torn > 0.0 {
            let (r, b) = (at(p, x - push - fringe, y), at(p, x - push + fringe, y));
            [r[0].max(c[0]), c[1], b[2].max(c[2]), c[3].max(r[3] / 2).max(b[3] / 2)]
        } else {
            c
        };
        if (y - scan).abs() < 2 && c[3] > 0 { over([light[0], light[1], light[2], 150], c) } else { c }
    })
}

/// What a finished picture looks like as a thing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Finish {
    /// Dark behind every word.
    #[default]
    Solid,
    /// The dark more see-through, words with a thin shadow of their own.
    Glass,
    /// Drawn in light: lines across it, a glow round what is bright, hardly any dark.
    Hologram,
    /// No dark at all, only words and signs with their shadow.
    Bare,
    /// A screen with years of service behind it.
    Worn,
    /// Cut out like the panels of a comic.
    Comic,
    /// Brush and ink on washed paper.
    Ink,
}

pub const FINISHES: [(&str, Finish); 7] = [("solid", Finish::Solid), ("glass", Finish::Glass), ("hologram", Finish::Hologram), ("bare", Finish::Bare), ("worn", Finish::Worn), ("comic", Finish::Comic), ("ink", Finish::Ink)];

impl Finish {
    pub fn named(name: &str) -> Finish {
        FINISHES.iter().find(|f| f.0 == name).map_or(Finish::Solid, |f| f.1)
    }

    pub fn put(self, p: Picture, scale: f32) -> Picture {
        let (ground, shadow, glow) = match self {
            Finish::Solid => return p,
            Finish::Worn => return moves::worn(p, scale),
            Finish::Comic => return moves::comic(p, scale),
            Finish::Ink => return moves::ink(p, scale),
            Finish::Glass => (0.5, 0.6, 0.0),
            Finish::Hologram => (0.32, 0.5, 0.5),
            Finish::Bare => (0.0, 0.85, 0.0),
        };
        let light = |c: &[u8]| c[0].max(c[1]).max(c[2]);
        // How bright each pixel is, as far as it is there; and softened, for the shadow and the glow.
        let bright: Vec<u8> = p.rgba.chunks_exact(4).map(|c| if light(c) > 84 { (u32::from(c[3]) * u32::from(light(c) - 84) / 171) as u8 } else { 0 }).collect();
        let near = blur(&bright, p.w, p.h, (1.6 * scale).round().max(1.0) as usize);
        let far = if glow > 0.0 { blur(&near, p.w, p.h, (4.0 * scale).round() as usize) } else { Vec::new() };
        let line = (3.0 * scale).round().max(2.0) as usize;
        let mut rgba = vec![0; p.rgba.len()];
        for (n, (to, c)) in rgba.chunks_exact_mut(4).zip(p.rgba.chunks_exact(4)).enumerate() {
            let own = if light(c) > 84 { 1.0 } else { ground + (1.0 - ground) * (f32::from(light(c)) / 84.0).powi(3) * 0.8 };
            let mut a = f32::from(c[3]) * own;
            let mut rgb = [f32::from(c[0]), f32::from(c[1]), f32::from(c[2])];
            let dark = (f32::from(near[n]) * 2.6).min(255.0) * shadow;
            if dark > a {
                // The words' own shadow, where their ground is gone.
                let k = a / dark;
                rgb = rgb.map(|v| v * k);
                a = dark;
            }
            if glow > 0.0 {
                if (n / p.w) % line == 0 {
                    a *= 0.62;
                }
                let g = f32::from(far[n]) * glow;
                if g > 2.0 {
                    let k = g / (a + g);
                    let tint = [120.0, 215.0, 255.0];
                    rgb = std::array::from_fn(|i| rgb[i] + (tint[i] - rgb[i]) * k * 0.5);
                    a = (a + g * 0.5).min(255.0);
                }
            }
            to.copy_from_slice(&[rgb[0] as u8, rgb[1] as u8, rgb[2] as u8, a as u8]);
        }
        Picture { w: p.w, h: p.h, rgba }
    }
}

/// Softened by `r` pixels: the mean along the rows, then down the columns.
pub(super) fn blur(v: &[u8], w: usize, h: usize, r: usize) -> Vec<u8> {
    let along = |from: &[u8], n: usize, step: usize, start: usize, to: &mut [u8]| {
        let mut sum: u32 = (0..r.min(n)).map(|i| u32::from(from[start + i * step])).sum();
        for i in 0..n {
            if i + r < n {
                sum += u32::from(from[start + (i + r) * step]);
            }
            if i > r {
                sum -= u32::from(from[start + (i - r - 1) * step]);
            }
            to[start + i * step] = (sum / (2 * r as u32 + 1)) as u8;
        }
    };
    let (mut a, mut b) = (vec![0; v.len()], vec![0; v.len()]);
    (0..h).for_each(|y| along(v, w, 1, y * w, &mut a));
    (0..w).for_each(|x| along(&a, h, w, x, &mut b));
    b
}

/// Bent like the lower rim of a visor: both ends up by `rise` pixels, the middle where it was.
pub fn bend(p: &Picture, rise: f32) -> Picture {
    if rise < 1.0 {
        return p.clone();
    }
    let more = rise.ceil() as usize;
    let (w, h, half) = (p.w, p.h + more, p.w as f32 / 2.0);
    let mut rgba = vec![0; w * h * 4];
    for x in 0..w {
        let up = rise * ((x as f32 - half) / half).powi(2);
        // Between two rows, so that a slope has no steps.
        let shift = more as f32 - up;
        let (whole, part) = (shift.floor() as i32, shift.fract());
        for y in 0..h {
            let (a, b) = (at(p, x as i32, y as i32 - whole), at(p, x as i32, y as i32 - whole - 1));
            if a[3] == 0 && b[3] == 0 {
                continue;
            }
            let (ka, kb) = (f32::from(a[3]) * (1.0 - part), f32::from(b[3]) * part);
            let all = (ka + kb).max(0.001);
            let i = (y * w + x) * 4;
            for c in 0..3 {
                rgba[i + c] = ((f32::from(a[c]) * ka + f32::from(b[c]) * kb) / all) as u8;
            }
            rgba[i + 3] = all.min(255.0) as u8;
        }
    }
    Picture { w, h, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of one colour in the middle of a sheet.
    fn pic(w: usize, h: usize, c: [u8; 4]) -> Picture {
        paint(w, h, |x, y| if (w as i32 / 4..w as i32 * 3 / 4).contains(&x) && (h as i32 / 3..h as i32 - 4).contains(&y) { c } else { [0; 4] })
    }

    #[test]
    fn every_change_ends_at_the_new_one_and_never_leaves_the_sheet() {
        let (old, new) = (pic(120, 40, [200, 30, 30, 255]), pic(160, 60, [30, 200, 30, 255]));
        for (name, c) in CHANGES {
            assert!(c.step(&old, &new, 1.0, [255; 3]) == new, "{name}");
            for n in 0..20 {
                let p = c.step(&old, &new, n as f32 / 20.0, [255; 3]);
                assert_eq!((p.w, p.h, p.rgba.len()), (160, 60, 160 * 60 * 4), "{name}");
            }
            // It starts with what was there.
            let first = c.step(&old, &new, 0.0, [255; 3]);
            let red = first.rgba.chunks(4).filter(|v| v[0] > 150 && v[3] > 100).count();
            assert!(c == Change::Still || red > 500, "{name}: {red}");
        }
    }

    #[test]
    fn a_finish_takes_the_dark_and_leaves_the_words() {
        let mut p = pic(90, 40, [6, 14, 24, 200]);
        for x in 40..50 {
            p.rgba[(25 * 90 + x) * 4..][..4].copy_from_slice(&[236, 248, 255, 255]);
        }
        let ground = |p: &Picture| p.rgba[(16 * 90 + 26) * 4 + 3];
        let word = |p: &Picture| p.rgba[(25 * 90 + 45) * 4 + 3];
        for (name, f) in FINISHES {
            let q = f.put(p.clone(), 1.0);
            assert_eq!((q.w, q.h), (p.w, p.h));
            assert!(word(&q) > 140, "{name}");
            // The three that are things of their own keep a ground.
            assert!(matches!(f, Finish::Solid | Finish::Worn | Finish::Comic | Finish::Ink) || ground(&q) < 140, "{name}: {}", ground(&q));
        }
        assert!(ground(&Finish::Bare.put(p.clone(), 1.0)) < 6);
    }

    #[test]
    fn a_visor_lifts_the_ends_and_not_the_middle() {
        let p = paint(200, 30, |_, y| if y > 20 { [255; 4] } else { [0; 4] });
        let q = bend(&p, 24.0);
        assert_eq!((q.w, q.h), (200, 54));
        let lowest = |x: usize| (0..q.h).rev().find(|y| q.rgba[(y * q.w + x) * 4 + 3] > 200).unwrap();
        assert_eq!(lowest(100), 53);
        assert!((29..=31).contains(&lowest(0)), "{}", lowest(0));
        assert!(lowest(50) > lowest(10));
        assert!(bend(&p, 0.0) == p);
    }
}
