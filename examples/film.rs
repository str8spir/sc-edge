//! The whole HUD as it is used, frame by frame at 30 a second, as raw RGB on the standard output:
//! film <any name in draw::DESIGNS> [fade|sweep|slide|unfold|glitch|still] [solid|glass|hologram|bare]
//!      [ship|foot] [v40] [x1.5]    v: how far a visor's curve lifts the ends.
//! On foot: L1 opened and closed, a rifle's hold; in a ship: R1, a hold, the change to NAV.
use sc_edge::draw::{self, change};
use sc_edge::map::{self, Context, Mapper, Place};
use sc_edge::{buttons::bit, hud, pad::Input};
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |w: &str| args.iter().any(|a| a == w);
    let number = |c: char| args.iter().find_map(|a| a.strip_prefix(c)?.parse::<f32>().ok());
    let mut fonts = draw::Fonts::load().unwrap();
    fonts.design = draw::Design::named(&args[0]);
    let how = change::CHANGES.iter().find(|c| has(c.0)).map_or(Default::default(), |c| c.1);
    let finish = change::FINISHES.iter().find(|c| has(c.0)).map_or(Default::default(), |c| c.1);
    let (scale, rise) = (number('x').unwrap_or(1.0), number('v').unwrap_or(0.0));
    let ship = has("ship");
    let (w, h) = ((1600.0 * scale) as usize, (320.0 * scale) as usize);
    let mut m = Mapper::new(map::read(map::OWN).unwrap());
    let mut screen = hud::Hud::default();
    // What is held, from when to when.
    let hands: &[(&str, f64, f64)] = if ship { &[("r1", 1.2, 3.4), ("up", 4.6, 5.7), ("l1", 6.4, 7.8)] } else { &[("l1", 1.2, 3.2), ("up", 4.2, 5.3), ("triangle", 6.0, 7.8)] };
    let end = 8.6;
    let mut out = std::io::stdout().lock();
    let (mut told, mut shown, mut going): (Option<hud::Panel>, draw::Picture, Option<(draw::Picture, f64)>) = (None, Default::default(), None);
    let mut spent = (0.0f64, 0);
    for n in 0..(end * 30.0) as usize {
        let t = 1.0 + n as f64 / 30.0;
        let down = hands.iter().filter(|h| (h.1..h.2).contains(&(t - 1.0))).fold(0, |a, h| a | bit(h.0));
        let place = if ship { Place { context: Context::Ship, tags: vec!["flying"], ..Default::default() } } else { Place { context: Context::Foot, tags: vec!["weapon"], ..Default::default() } };
        m.step(t, &Input { buttons: down, sticks: [128; 4], ..Default::default() }, place);
        let mut p = screen.step(t, down, &m, true, false);
        let mut facts = hud::Facts { torch: true, helmet: Some(true), lights: Some(true), engines: Some(true), guns: Some(true), shields: Some(true), decoys: Some(24), noise: Some(4), gear: Some(false), lit: true, wings: Some(true), doors: Some(false), ..Default::default() };
        facts.gauges = if ship { vec![("Shields", 80), ("Hull", 100), ("Fuel", 45)] } else { vec![("Health", 100), ("Water", 60), ("Food", 70)] };
        if ship {
            (facts.nav, facts.group) = (Some(false), Some("all weapons".into()));
        }
        hud::mark(&mut p, &facts);
        if ship {
            p.faces = vec![90, 65, 100, 80];
        }
        p.status = "EDGE OK".into();
        p.beat = true;
        if told.as_ref() != Some(&p) {
            let new = draw::strip_on(&fonts, &p, scale, 1600.0);
            if told.as_ref().is_some_and(|q| (&q.badge, q.held) != (&p.badge, p.held)) {
                going = Some((std::mem::take(&mut shown), t));
            }
            (shown, told) = (new, Some(p.clone()));
        }
        let before = std::time::Instant::now();
        let k = going.as_ref().map_or(1.0, |g| (t - g.1) as f32 / how.lasts().max(0.001));
        let light = [190, 236, 255];
        let mut now = match &going {
            Some((old, _)) if k < 1.0 => how.step(old, &shown, k, light),
            _ => {
                going = None;
                shown.clone()
            }
        };
        now = finish.put(now, scale);
        if rise > 0.0 {
            now = change::bend(&now, rise * scale);
        }
        spent = (spent.0 + before.elapsed().as_secs_f64(), spent.1 + 1);
        let mut rgb = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                rgb[(y * w + x) * 3..][..3].copy_from_slice(&sky(x as f32 / scale, y as f32 / scale, t as f32));
            }
        }
        for y in 0..now.h {
            for x in 0..now.w {
                let (tx, ty) = ((w + 2 * x) as i64 / 2 - (now.w / 2) as i64, (h + y) as i64 - now.h as i64 - (6.0 * scale) as i64);
                if tx < 0 || tx as usize >= w || ty < 0 || ty as usize >= h {
                    continue;
                }
                let px = &now.rgba[(y * now.w + x) * 4..][..4];
                let at = (ty as usize * w + tx as usize) * 3;
                for i in 0..3 {
                    rgb[at + i] = ((u32::from(px[i]) * u32::from(px[3]) + u32::from(rgb[at + i]) * (255 - u32::from(px[3]))) / 255) as u8;
                }
            }
        }
        out.write_all(&rgb).unwrap();
    }
    eprintln!("{:.2} ms a frame for the change and the finish", spent.0 / f64::from(spent.1) * 1000.0);
}

/// Dusk over a moon, drifting slowly: dark above, bright low down, where a HUD is hardest to read.
fn sky(x: f32, y: f32, t: f32) -> [u8; 3] {
    let x = x + t * 9.0;
    let ridge = 232.0 + 26.0 * (x * 0.0071).sin() + 11.0 * (x * 0.021 + 1.0).sin() + 4.0 * (x * 0.063).sin();
    if y > ridge {
        let far = ((y - ridge) / 90.0).min(1.0);
        let grain = 6.0 * (x * 0.31 + y * 0.17).sin() * (y * 0.23).cos();
        return [(92.0 - 40.0 * far + grain) as u8, (80.0 - 34.0 * far + grain) as u8, (78.0 - 26.0 * far + grain) as u8];
    }
    let k = (y / 260.0).clamp(0.0, 1.0);
    let star = ((x as i32 * 7919 + y as i32 * 104_729).rem_euclid(1213) == 0) && k < 0.6;
    if star { [190, 200, 220] } else { [(18.0 + 150.0 * k * k) as u8, (28.0 + 112.0 * k * k) as u8, (52.0 + 92.0 * k) as u8] }
}
