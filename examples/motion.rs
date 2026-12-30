//! The moving tiles over the HUD, frame by frame, as raw RGB on the standard output:
//! motion <unfold|jump|lock-on|still> [compact|ring|rails|strip] [jump|missile|med] [over] [x2] <seconds>
//! With "over", on the ship's HUD as it stands on the screen (1600 by 340 instead of 900 by 120).
use sc_edge::draw::{self, motion};
use sc_edge::hud::Chip;
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |w: &str| args.iter().any(|a| a == w);
    let secs: f64 = args.iter().find_map(|a| a.parse().ok()).unwrap_or(13.0);
    let mut fonts = draw::Fonts::load().unwrap();
    fonts.design = args.iter().skip(1).find(|a| draw::DESIGNS.iter().any(|d| d.0 == a.as_str())).map_or(draw::Design::Compact, |a| draw::Design::named(a));
    let scale: f32 = args.iter().find_map(|a| a.strip_prefix('x')?.parse().ok()).unwrap_or(1.0);
    let mut stage = motion::Stage::new(motion::Style::named(&args[0]), scale);
    let over = has("over");
    let (w, h) = if over { ((1600.0 * scale) as usize, (340.0 * scale) as usize) } else { ((900.0 * scale) as usize, (120.0 * scale) as usize) };
    let strip = over.then(|| {
        let mut m = sc_edge::map::Mapper::new(sc_edge::map::read(sc_edge::map::OWN).unwrap());
        let mut hud = sc_edge::hud::Hud::default();
        let place = sc_edge::map::Place { context: sc_edge::map::Context::Ship, tags: vec!["flying"], ..Default::default() };
        let mut p = empty();
        for n in 0..20 {
            m.step(f64::from(n) * 0.02, &sc_edge::pad::Input { sticks: [128; 4], ..Default::default() }, place.clone());
            p = hud.step(f64::from(n) * 0.02, 0, &m, true, false);
        }
        sc_edge::hud::mark(&mut p, &sc_edge::hud::Facts { nav: Some(true), ready: true, lit: true, lights: Some(true), decoys: Some(24), noise: Some(4), ..Default::default() });
        p.pops.clear();
        draw::on_screen(&fonts, &p, scale, 1600.0)[0].clone().unwrap()
    });
    let lift = strip.as_ref().map_or(0, |s| motion::lift(s, scale));
    let panel = |pops: Vec<Chip>, glow| sc_edge::hud::Panel { pops, glow, accent: [86, 214, 255], ..empty() };
    let mut out = std::io::stdout().lock();
    let mut spent = (0.0, 0);
    for n in 0..(secs * 30.0) as usize {
        let t = n as f64 / 30.0;
        let tile = |b: u32, how: &str, label: &str| Chip { buttons: b, either: false, how: how.to_owned(), label: label.to_owned(), mark: None };
        let bit = sc_edge::buttons::bit;
        let red = [255, 70, 70];
        let (pops, glow, pull) = if has("missile") {
            if (0.4..secs - 0.9).contains(&t) { (vec![tile(bit("square"), "", "decoy: 24"), tile(bit("square"), "hold", "noise: 4")], Some((bit("square"), red)), 0.0) } else { Default::default() }
        } else if has("med") {
            if (0.4..secs - 0.9).contains(&t) { (vec![tile(bit("down"), "x2", "Med pen"), tile(bit("right"), "", "Medgun")], Some((bit("down") | bit("right"), red)), 0.0) } else { Default::default() }
        } else {
            motion::scene(t - 0.4).filter(|_| t >= 0.4).unwrap_or_default()
        };
        stage.pull(t, pull);
        stage.set(t, motion::tiles(&fonts, &panel(pops, glow), scale));
        let before = std::time::Instant::now();
        let frame = stage.frame(t);
        spent = (spent.0 + before.elapsed().as_secs_f64(), spent.1 + 1);
        let mut rgb = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                // Something like space behind it.
                let star = (x * 7919 + y * 104_729) % 1009 == 0;
                let sky = if star { [150, 165, 190] } else { [16 + (y / 12) as u8, 21 + (y / 9) as u8, 34 + (y / 6) as u8 + (x / 90) as u8] };
                rgb[(y * w + x) * 3..][..3].copy_from_slice(&sky);
            }
        }
        for (p, up) in strip.iter().map(|s| (s, 0)).chain(frame.iter().map(|f| (f, lift))) {
            for y in 0..p.h {
                for x in 0..p.w {
                    let (tx, ty) = ((w / 2 + x) as i64 - (p.w / 2) as i64, (h + y) as i64 - p.h as i64 - i64::from(up));
                    if tx < 0 || tx as usize >= w || ty < 0 || ty as usize >= h {
                        continue;
                    }
                    let px = &p.rgba[(y * p.w + x) * 4..][..4];
                    let at = (ty as usize * w + tx as usize) * 3;
                    for i in 0..3 {
                        rgb[at + i] = ((u32::from(px[i]) * u32::from(px[3]) + u32::from(rgb[at + i]) * (255 - u32::from(px[3]))) / 255) as u8;
                    }
                }
            }
        }
        out.write_all(&rgb).unwrap();
    }
    eprintln!("{:.2} ms a frame", spent.0 / f64::from(spent.1) * 1000.0);
}

fn empty() -> sc_edge::hud::Panel {
    let m = sc_edge::map::Mapper::new(sc_edge::map::read(sc_edge::map::OWN).unwrap());
    let mut p = sc_edge::hud::Hud::default().step(0.0, 0, &m, true, false);
    p.chips.clear();
    p
}
