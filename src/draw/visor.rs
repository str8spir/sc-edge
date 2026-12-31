//! The lines along the rim of the helmet's visor, its compass, and what runs over it as it starts up.

use super::live::Look;
use super::*;
use crate::headset::visor::{H, W};

/// Drawn once for each look: the visor's edge above and below, the line that switches it on, and its word.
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

pub fn rim(look: &Look) -> Rim {
    let c = look.accent;
    let half = W as f32 / 2.0;
    let high = H as f32 / 2.0;
    // The brow, down to the temples; a second, thinner one inside it; and marks where the shell is held.
    let top = both(W, H / 2, |cv| {
        let mut brow = curve((0.0, 76.0), (half * 0.60, 74.0), (half * 0.89, 104.0));
        brow.extend(curve((half * 0.89, 104.0), (half * 0.975, 260.0), (half * 0.985, high)));
        run(cv, &brow, 3.0, c, 0.75);
        run(cv, &curve((half * 0.46, 92.0), (half * 0.70, 95.0), (half * 0.865, 116.0)), 1.6, c, 0.4);
        for (x, y) in [(half * 0.46, 92.0), (half * 0.865, 116.0)] {
            cv.shape(x - 6.0, y - 6.0, x + 6.0, y + 6.0, c, 190, move |px, py| (px - x).hypot(py - y) - 4.0);
        }
        for n in 0..7 {
            let y = high - n as f32 * 46.0;
            let x = half * (0.985 - 0.02 * (n as f32 / 6.0).powi(2));
            cv.line((x - if n % 3 == 0 { 30.0 } else { 18.0 }, y), (x - 4.0, y), 2.0, c.map(|v| v / 4 * 3));
        }
    });
    // The chin: along the cheeks, then in under the mouth, with a bar of its own in the middle.
    let bottom = both(W, H / 2, |cv| {
        let y = |v: f32| v - high;
        let mut cheek = curve((half * 0.985, 0.0), (half * 0.975, y(980.0)), (half * 0.90, y(1090.0)));
        cheek.extend(curve((half * 0.90, y(1090.0)), (half * 0.84, y(1176.0)), (half * 0.66, y(1194.0))));
        cheek.extend([(half * 0.50, y(1200.0)), (half * 0.455, y(1238.0)), (half * 0.16, y(1238.0))]);
        run(cv, &cheek, 3.0, c, 0.75);
        run(cv, &[(half * 0.80, y(1158.0)), (half * 0.68, y(1172.0)), (half * 0.49, y(1178.0))], 1.6, c, 0.4);
        run(cv, &[(0.0, y(1244.0)), (half * 0.10, y(1244.0))], 4.0, c, 0.75);
        for n in 1..7 {
            let at = n as f32 * 46.0;
            let x = half * (0.985 - 0.02 * (n as f32 / 6.0).powi(2));
            cv.line((x - if n % 3 == 0 { 30.0 } else { 18.0 }, at), (x - 4.0, at), 2.0, c.map(|v| v / 4 * 3));
        }
    });
    let sweep = {
        let mut p = Picture { w: W * 9 / 10, h: 46, rgba: vec![0; W * 9 / 10 * 46 * 4] };
        for (n, px) in p.rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((n % (W * 9 / 10)) as f32 / (W as f32 * 0.9), (n / (W * 9 / 10)) as f32);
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
