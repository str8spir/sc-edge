//! What the HUD does by itself, filmed from the threads the app uses, in real time at 30 frames a second, as raw RGB on
//! the standard output: moments <design> [solid|glass|hologram|bare] [fade|slide|spring|...] [x1.5]
//! You take a ship's seat, hold R1, a missile comes, you are hit three times, and you get up.
use sc_edge::draw::{self, change, motion, Shown};
use sc_edge::map::{self, Context, Mapper, Place};
use sc_edge::moments::{Hurt, Seat};
use sc_edge::screen::{How, Screen};
use sc_edge::snapshot::{Gear, Place as Where, Ship, Snapshot};
use sc_edge::{buttons::bit, headset::Headset, hud, pad::Input, popups::Popups};
use std::io::Write;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut fonts = draw::Fonts::load().unwrap();
    fonts.design = draw::Design::named(&args[0]);
    fonts.maker = draw::maker("AEGS_Gladius");
    let finish = change::FINISHES.iter().find(|c| args.iter().any(|a| a == c.0)).map_or(Default::default(), |c| c.1);
    let how = change::CHANGES.iter().find(|c| args.iter().any(|a| a == c.0)).map_or(change::Change::Slide, |c| c.1);
    let scale = args.iter().find_map(|a| a.strip_prefix('x')?.parse::<f32>().ok()).unwrap_or(1.0);
    let (w, h) = ((1600.0 * scale) as usize, (400.0 * scale) as usize);
    let windows: [Shown; 4] = Default::default();
    let above: Shown = Default::default();
    let screen = Screen::start(fonts.clone(), windows.clone(), Headset::default());
    let popups = Popups::start(above.clone());
    screen.how(How { scale, change: how, finish, boot: true, ..How::default() });
    let mut m = Mapper::new(map::read(map::OWN).unwrap());
    let (mut hud_, mut seat, mut hurt) = (hud::Hud::default(), Seat::default(), Hurt::default());
    let mut out = std::io::stdout().lock();
    let start = Instant::now();
    let (mut told, mut lift, mut alarm) = (None, 0, f64::MIN);
    for n in 0..(23.0f64 * 30.0) as usize {
        let t = n as f64 / 30.0;
        while start.elapsed().as_secs_f64() < t {
            // Often enough for the pulse and the bars, as in the app.
            std::thread::sleep(Duration::from_millis(2));
        }
        let hands = [("r1", 6.4, 8.4), ("square", 10.6, 10.75), ("square", 11.7, 11.85)];
        let down = hands.iter().filter(|h| (h.1..h.2).contains(&t)).fold(0, |a, h| a | bit(h.0));
        let sits = (2.0..20.4).contains(&t);
        let shields = [(18.0, 0.4), (17.0, 0.0), (16.0, 0.26), (15.0, 0.62)].iter().find(|s| t >= s.0).map_or(1.0, |s| s.1);
        let ship = Ship {
            name: "Gladius".into(), class: "AEGS_Gladius".into(), gear: Some(Gear::Retracted as i32), shields: Some(shields), health: Some(if t >= 17.0 { 0.78 } else { 1.0 }), hydrogen: Some(0.85),
            decoys: Some(24 - u32::from(t >= 10.65) - u32::from(t >= 11.75)), noise: Some(4), lights: true, master: 2, missile: (9.8..13.2).contains(&t), wings: Some(3), group: "All Weapons".into(),
            weapons: vec![Default::default()], ..Ship::default()
        };
        let game = Snapshot { in_game: true, health: Some(1.0), place: if sits { Where::Seat } else { Where::Foot }, ship: sits.then(|| ship.clone()), ..Snapshot::default() };
        let place = if sits { Place { context: Context::Ship, tags: vec!["flying"], ..Default::default() } } else { Place { context: Context::Foot, tags: vec!["hands"], ..Default::default() } };
        m.step(100.0 + t, &Input { buttons: down, sticks: [128; 4], ..Default::default() }, place);
        let here = game.ship.as_ref();
        let mut p = hud_.step(100.0 + t, down, &m, true, here.is_some_and(|s| s.missile));
        let facts = hud::Facts {
            lights: Some(true), engines: Some(true), guns: Some(true), shields: Some(true), decoys: here.and_then(|s| s.decoys), noise: here.and_then(|s| s.noise), wings: Some(true), gear: Some(false),
            nav: here.map(|_| false), group: here.map(|_| "all weapons".into()), missile: here.is_some_and(|s| s.missile), lit: t.fract() < 0.5, helmet: Some(true), gauges: hud::gauges(&game, !sits),
            boot: seat.step(100.0 + t, sits, here), hurt: hurt.step(100.0 + t, Some(&game), !sits), clears: true, ..Default::default()
        };
        hud::mark(&mut p, &facts);
        p.status = "EDGE OK".into();
        if told.as_ref() != Some(&p) {
            popups.set(motion::tiles(&fonts, &p, scale), motion::Style::Unfold, scale);
            screen.show(Some(p.clone()));
            // Where the app puts them: just above what the strip shows at its middle.
            lift = i64::from(motion::lift(&draw::strip_on(&fonts, &hud::Panel { pops: vec![], ..p.clone() }, scale, 1600.0), scale));
            told = Some(p);
        }
        let mut rgb = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                rgb[(y * w + x) * 3..][..3].copy_from_slice(&sky(x as f32 / scale, y as f32 / scale, t as f32));
            }
        }
        let mut lay = |pic: &draw::Picture, up: i64| {
            for y in 0..pic.h {
                for x in 0..pic.w {
                    let (tx, ty) = ((w / 2 + x) as i64 - (pic.w / 2) as i64, (h + y) as i64 - pic.h as i64 - (6.0 * scale) as i64 - up);
                    let px = &pic.rgba[(y * pic.w + x) * 4..][..4];
                    if tx < 0 || tx as usize >= w || ty < 0 || ty as usize >= h || px[3] == 0 {
                        continue;
                    }
                    let (a, at) = (u32::from(px[3]), (ty as usize * w + tx as usize) * 3);
                    for i in 0..3 {
                        rgb[at + i] = ((u32::from(px[i]) * a + u32::from(rgb[at + i]) * (255 - a)) / 255) as u8;
                    }
                }
            }
        };
        let strip = windows[0].lock().unwrap().1.clone();
        if let Some(pic) = &strip {
            lay(pic, 0);
        }
        if told.as_ref().is_some_and(|p| p.alarm) {
            alarm = t;
        }
        if let Some(pic) = &above.lock().unwrap().1 {
            lay(pic, if t - alarm < 0.3 { i64::from(motion::low(scale)) } else { lift });
        }
        out.write_all(&rgb).unwrap();
    }
}

/// Dusk over a moon.
fn sky(x: f32, y: f32, t: f32) -> [u8; 3] {
    let x = x + t * 14.0;
    let ridge = 280.0 + 26.0 * (x * 0.0071).sin() + 11.0 * (x * 0.021 + 1.0).sin() + 4.0 * (x * 0.063).sin();
    if y > ridge {
        let far = ((y - ridge) / 90.0).min(1.0);
        let grain = 6.0 * (x * 0.31 + y * 0.17).sin() * (y * 0.23).cos();
        return [(92.0 - 40.0 * far + grain) as u8, (80.0 - 34.0 * far + grain) as u8, (78.0 - 26.0 * far + grain) as u8];
    }
    let k = (y / 330.0).clamp(0.0, 1.0);
    let star = ((x as i32 * 7919 + y as i32 * 104_729).rem_euclid(1213) == 0) && k < 0.5;
    if star { [190, 200, 220] } else { [(18.0 + 150.0 * k * k) as u8, (28.0 + 112.0 * k * k) as u8, (52.0 + 92.0 * k) as u8] }
}
