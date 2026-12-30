//! A short flight with everything that comes up by itself, frame by frame at 30 a second as raw RGB on the standard
//! output, the way the app does it: flight <design> [solid|glass|hologram|bare] [x1.5]
//! What the co-pilot says and when the grips tick goes to the standard error, for the sound.
use sc_edge::copilot::{self, Copilot, Known, LINES};
use sc_edge::draw::{self, change, motion};
use sc_edge::map::{self, Context, Mapper, Place};
use sc_edge::snapshot::{Gear, Place as Where, Quantum, Ship, Snapshot};
use sc_edge::{buttons::bit, contract, hud, landing::Landing, pad::Input, routine::Routine};
use std::io::Write;

/// The ship at a moment of the film.
fn ship(t: f64) -> Ship {
    let k = |a: f64, b: f64| ((t - a) / (b - a)).clamp(0.0, 1.0) as f32;
    let landed = t < 5.2 || t >= 27.0;
    let height = if t < 17.0 { 3.6 + 700.0 * k(5.2, 9.0).powi(2) } else { 3.6 + 145.0 * (1.0 - k(17.0, 27.0)).powf(1.25) };
    let gear = if (6.6..21.4).contains(&t) { Gear::Retracted } else { Gear::Deployed };
    Ship {
        name: "Gladius".into(), class: "AEGS_Gladius".into(), landed, gear: Some(gear as i32), height: Some(height),
        fall: if (17.0..27.0).contains(&t) { 18.0 * (1.0 - k(17.0, 27.0)).powf(0.25) + 1.0 } else { 0.0 },
        speed: if landed { 0.0 } else if t < 17.0 { 25.0 + 230.0 * k(7.0, 9.0) } else { 20.0 },
        engines_off: !(2.0..28.6).contains(&t), shields_off: !(3.9..28.6).contains(&t), weapons_off: !(2.0..28.6).contains(&t), doors: Some(t < 3.0),
        shields: Some(if t < 3.9 { 0.0 } else { 1.0 }), health: Some(1.0), hydrogen: Some(0.55), decoys: Some(24), noise: Some(4), lights: true,
        master: 2, quantum: Quantum::Idle as i32, wings: Some(3), group: "All Weapons".into(), ..Ship::default()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut fonts = draw::Fonts::load().unwrap();
    fonts.design = draw::Design::named(&args[0]);
    fonts.maker = draw::maker("AEGS_Gladius");
    let finish = change::FINISHES.iter().find(|c| args.iter().any(|a| a == c.0)).map_or(Default::default(), |c| c.1);
    let scale = args.iter().find_map(|a| a.strip_prefix('x')?.parse::<f32>().ok()).unwrap_or(1.0);
    let how = change::Change::named("slide");
    let (w, h) = ((1600.0 * scale) as usize, (400.0 * scale) as usize);
    let mut m = Mapper::new(map::read(map::OWN).unwrap());
    let (mut screen, mut routine, mut landing, mut line, mut pilot) = (hud::Hud::default(), Routine::default(), Landing::default(), contract::Line::default(), Copilot::default());
    let mut stage = motion::Stage::new(motion::Style::Unfold, scale);
    let job = contract::Contract { title: "Direct Delivery".into(), objective: "Deliver 3/5 boxes to Area18".into(), done: 1, of: 4, ends: Some(46 * 60_000) };
    let mut out = std::io::stdout().lock();
    let (mut told, mut shown, mut going): (Option<hud::Panel>, draw::Picture, Option<(draw::Picture, f64)>) = (None, Default::default(), None);
    let (mut woke, mut level, mut tick) = (0.0, 1.0f32, 0.0);
    let hands = [("r1", 12.9, 13.0), ("l1", 13.0, 16.2)];
    for n in 0..(33.0f64 * 30.0) as usize {
        let t = n as f64 / 30.0;
        let down = hands.iter().filter(|h| (h.1..h.2).contains(&t)).fold(0, |a, h| a | bit(h.0));
        let ship = ship(t);
        let place = Place { context: Context::Ship, tags: vec![if ship.landed { "landed" } else { "flying" }], ..Default::default() };
        m.step(t, &Input { buttons: down, sticks: [128; 4], ..Default::default() }, place);
        let mut p = screen.step(t, down, &m, true, false);
        let approach = landing.step(t, Some(&ship));
        let list = routine.step(t, Some(&ship), approach.is_some());
        let game = Snapshot { in_game: true, place: Where::Seat, ship: Some(ship.clone()), ..Snapshot::default() };
        // The contract was picked up long ago: it comes up when asked for.
        let (job_line, _) = line.step(t + 100.0, Some(&job), p.held & bit("l1") != 0, 0);
        let known = Known { approach, flying: true, all_set: list.as_ref().is_some_and(|l| l.title == "Take-off" && l.next().is_none()), ..Known::default() };
        if let Some(say) = pilot.step(t, Some(&game), known, true, |s| copilot::long("Sarah", s)) {
            eprintln!("say {t:.3} {}", LINES.iter().find(|l| l.0 == say).unwrap().1);
        }
        if let Some(every) = approach.and_then(|a| a.every()).filter(|_| t >= tick) {
            eprintln!("tick {t:.3}");
            tick = t + every;
        }
        let gear = m.binds.iter().find(|b| b.id == "gear").map_or(0, |b| b.buttons);
        let facts = hud::Facts {
            lights: Some(true), engines: Some(!ship.engines_off), guns: Some(!ship.weapons_off), shields: Some(!ship.shields_off), decoys: ship.decoys, noise: ship.noise, wings: Some(true), doors: ship.doors,
            gear: Some(ship.gear == Some(Gear::Deployed as i32)), nav: Some(false), group: Some("all weapons".into()), lit: t.fract() < 0.5, gauges: hud::gauges(&game, false),
            ground: approach.map(|a| a.line()), gear_up: if approach.is_some_and(|a| a.gear_up && a.height < 100.0) { gear } else { 0 },
            contract: job_line.filter(|_| t > 9.0), steps: list.as_ref().map(|l| hud::Steps::of(l, &m)), ..Default::default()
        };
        hud::mark(&mut p, &facts);
        p.status = "EDGE OK".into();
        stage.set(t, motion::tiles(&fonts, &p, scale));
        let calls = p.glow.is_some();
        let bare = hud::Panel { pops: vec![], steps: None, beat: true, ..p };
        if told.as_ref() != Some(&bare) {
            woke = t;
            let new = finish.put(draw::strip_on(&fonts, &bare, scale, 1600.0), scale);
            if told.as_ref().is_some_and(|q| (&q.badge, q.held) != (&bare.badge, bare.held)) {
                going = Some((std::mem::take(&mut shown), t));
            }
            (shown, told) = (new, Some(bare));
        }
        // The film has less patience than the app.
        level = if t - woke > 1.6 && !calls { (level - 1.0 / 27.0).max(0.15) } else { (level + 0.34).min(1.0) };
        let k = going.as_ref().map_or(1.0, |g| (t - g.1) as f32 / how.lasts());
        let strip = match &going {
            Some((old, _)) if k < 1.0 => how.step(old, &shown, k, [120, 225, 255]),
            _ => {
                going = None;
                shown.clone()
            }
        };
        let mut rgb = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                rgb[(y * w + x) * 3..][..3].copy_from_slice(&sky(x as f32 / scale, y as f32 / scale, t as f32, ship.height.unwrap_or(0.0)));
            }
        }
        let mut lay = |pic: &draw::Picture, up: i64, level: f32| {
            for y in 0..pic.h {
                for x in 0..pic.w {
                    let (tx, ty) = ((w / 2 + x) as i64 - (pic.w / 2) as i64, (h + y) as i64 - pic.h as i64 - (6.0 * scale) as i64 - up);
                    let px = &pic.rgba[(y * pic.w + x) * 4..][..4];
                    if tx < 0 || tx as usize >= w || ty < 0 || ty as usize >= h || px[3] == 0 {
                        continue;
                    }
                    let (a, at) = ((f32::from(px[3]) * level) as u32, (ty as usize * w + tx as usize) * 3);
                    for i in 0..3 {
                        rgb[at + i] = ((u32::from(px[i]) * a + u32::from(rgb[at + i]) * (255 - a)) / 255) as u8;
                    }
                }
            }
        };
        lay(&strip, 0, level);
        if let Some(pic) = stage.frame(t) {
            lay(&pic, i64::from(motion::lift(&shown, scale)), 1.0);
        }
        out.write_all(&rgb).unwrap();
    }
}

/// Dusk over a moon that sinks and rises with the ship.
fn sky(x: f32, y: f32, t: f32, height: f32) -> [u8; 3] {
    let x = x + t * 14.0;
    let ridge = 150.0 + 130.0 * (height / 160.0).min(1.0) + 26.0 * (x * 0.0071).sin() + 11.0 * (x * 0.021 + 1.0).sin() + 4.0 * (x * 0.063).sin();
    if y > ridge {
        let far = ((y - ridge) / 90.0).min(1.0);
        let grain = 6.0 * (x * 0.31 + y * 0.17).sin() * (y * 0.23).cos();
        return [(92.0 - 40.0 * far + grain) as u8, (80.0 - 34.0 * far + grain) as u8, (78.0 - 26.0 * far + grain) as u8];
    }
    let k = (y / 330.0).clamp(0.0, 1.0);
    let star = ((x as i32 * 7919 + y as i32 * 104_729).rem_euclid(1213) == 0) && k < 0.5;
    if star { [190, 200, 220] } else { [(18.0 + 150.0 * k * k) as u8, (28.0 + 112.0 * k * k) as u8, (52.0 + 92.0 * k) as u8] }
}
