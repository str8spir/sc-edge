//! What your craft is doing, as the app shows it: a flight with turns, hits, a dive and a landing.
//! live <design> [finish] [split] [maker] [x1.0] > frames, 1920 by 1080 at 30 a second as raw RGB on the standard output,
//! or live <design> … at=3.2,8.5 dir=<folder> for single pictures. from=10 to=20 gives only that part of the film, and
//! sound=<file> writes what is heard all the way through, one channel at 48 kHz.
use sc_edge::beep::{self, Do, Warner};
use sc_edge::copilot;
use sc_edge::draw::{self, change, liquid, live as boxes};
use sc_edge::landing::{Landing, Score};
use sc_edge::live::{self, How, Minutes, Now, Stage};
use sc_edge::map::{self, Context, Mapper, Place};
use sc_edge::overlay;
use sc_edge::pullup::PullUp;
use sc_edge::screen::stand;
use sc_edge::snapshot::{Gear, Place as Where, Ship, Snapshot};
use sc_edge::{hud, pad::Input, sway};
use std::io::Write;

const LONG: f64 = 34.0;

/// The ship at a moment of the film.
fn ship(t: f64, class: &str) -> Ship {
    let k = |a: f64, b: f64| ((t - a) / (b - a)).clamp(0.0, 1.0) as f32;
    let smooth = |a: f64, b: f64| { let k = k(a, b); k * k * (3.0 - 2.0 * k) };
    let height = |t: f64| {
        let k = |a: f64, b: f64| ((t - a) / (b - a)).clamp(0.0, 1.0) as f32;
        let s = |a: f64, b: f64| { let k = k(a, b); k * k * (3.0 - 2.0 * k) };
        860.0 + 120.0 * s(0.0, 6.0) - 900.0 * k(9.0, 14.2).powf(1.7) + 70.0 * s(14.2, 16.8) - 149.9 * (1.0 - (1.0 - k(17.2, 29.4)).powf(1.6))
    };
    let h = height(t).max(0.0);
    let climb = (height(t + 0.05) - height(t - 0.05)) * 10.0;
    let landed = t >= 29.4;
    // Three hits: from the front, from the right twice.
    let hit = |at: f64, much: f32, back: f64| if t < at { 0.0 } else { much * (1.0 - smooth(at + back, at + back + 3.5)) };
    let faces = vec![1.0 - hit(2.6, 0.55, 3.2), 1.0, 1.0 - hit(5.2, 0.12, 2.0), (1.0 - hit(3.6, 0.7, 2.6) - hit(4.4, 0.30, 1.8)).max(0.0)];
    Ship {
        name: "Ship".into(), class: class.into(), landed, height: Some(if landed { 3.6 } else { h }), climb: if landed { 0.0 } else { climb }, fall: if landed { 0.0 } else { (-climb).max(0.0) },
        gear: Some(if t < 17.0 { Gear::Retracted } else { Gear::Deployed } as i32), speed: if landed { 0.0 } else if t < 17.0 { 180.0 } else { 30.0 },
        shields: Some(faces.iter().sum::<f32>() / 4.0), faces, health: Some(1.0 - 0.18 * smooth(4.45, 4.55)), hydrogen: Some(0.72 - 0.004 * t as f32), quantum_fuel: Some(0.44), decoys: Some(24), noise: Some(4), lights: true,
        master: 2, group: "All Weapons".into(), ..Ship::default()
    }
}

/// How the stick is held.
fn turn(t: f64) -> f32 {
    let k = |a: f64, b: f64| if (a..b).contains(&t) { ((t - a) / 0.4).min((b - t) / 0.4).clamp(0.0, 1.0) as f32 } else { 0.0 };
    0.9 * k(0.8, 2.4) - 0.9 * k(5.8, 7.6) + 0.5 * k(15.0, 16.4) - 0.3 * k(21.5, 22.6)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |w: &str| args.iter().any(|a| a == w);
    let of = |w: &str| args.iter().find_map(|a| a.strip_prefix(w));
    let mut fonts = draw::Fonts::load().unwrap();
    fonts.design = draw::Design::named(&args[0]);
    fonts.detail = if has("quiet") { draw::Detail::Quiet } else { draw::Detail::Full };
    let class = args.iter().find(|a| a.contains('_')).map_or("DRAK_Cutlass_Black", String::as_str);
    fonts.maker = draw::maker(class);
    let finish = change::FINISHES.iter().find(|c| has(c.0)).map_or(Default::default(), |c| c.1);
    let scale = args.iter().find_map(|a| a.strip_prefix('x')?.parse::<f32>().ok()).unwrap_or(1.0);
    let (w, h) = ((1920.0 * scale) as i32, (1080.0 * scale) as i32);
    let split = has("split");
    let stand = stand(fonts.design, split);
    let accent = fonts.maker.map_or([86, 214, 255], |m| m.colour());
    let mut m = Mapper::new(map::read(map::OWN).unwrap());
    let look = boxes::Look { fonts: fonts.clone(), accent, finish, scale };
    let mut stage = Stage::new(How { look, rest: None, moves: true, headset: None });
    let (mut screen, mut landing, mut score, mut minutes) = (hud::Hud::default(), Landing::default(), Score::default(), Minutes::default());
    let (mut levels, mut wave) = ([liquid::Level::default(); 2], liquid::Wave::default());
    let mut windows: [Option<draw::Picture>; 3] = Default::default();
    let mut lean = [sway::Spring::default(); 2];
    let (mut ticks, mut next, mut told) = (0, 0.0, None::<hud::Panel>);
    let mut shown = draw::Parts::default();
    let mut out = std::io::stdout().lock();
    let stills: Vec<f64> = of("at=").map_or_else(Vec::new, |a| a.split(',').map(|v| v.parse().unwrap()).collect());
    let holds = liquid::holds(fonts.design);
    let mut hits = 0;
    let (mut ground, mut warner, mut heard) = (PullUp::default(), Warner::default(), vec![0i32; (LONG * beep::RATE as f64) as usize]);
    let part = (of("from=").map_or(0.0, |v| v.parse::<f64>().unwrap()), of("to=").map_or(LONG, |v| v.parse::<f64>().unwrap()));
    for n in 0..(LONG * 30.0) as usize {
        let t = n as f64 / 30.0;
        let s = ship(t, class);
        let place = Place { context: Context::Ship, tags: vec![if s.landed { "landed" } else { "flying" }], ..Default::default() };
        m.step(t, &Input { sticks: [128; 4], ..Default::default() }, place);
        let mut p = screen.step(t, 0, &m, true, false);
        let game = Snapshot { in_game: true, place: Where::Seat, ship: Some(s.clone()), ..Snapshot::default() };
        let approach = landing.step(t, Some(&s));
        let touch = score.step(t, Some(&s));
        let pull = ground.step(t, Some(&s));
        let every = approach.and_then(|a| a.every()).filter(|_| t >= next && pull.is_none());
        if let Some(every) = every {
            (ticks, next) = (ticks + 1, t + every);
        }
        let near = approach.filter(|_| every.is_some()).map(|a| a.height);
        let sound = match warner.step(t, pull, near, touch.is_some(), [s.hydrogen, s.quantum_fuel]) {
            Some(Do::Play(note)) => beep::sound(note, 0.5),
            Some(Do::Say(say)) => copilot::sound("Sarah", say, 0.9),
            None => Vec::new(),
        };
        for (to, v) in heard[(t * beep::RATE as f64) as usize..].iter_mut().zip(sound) {
            *to += i32::from(v);
        }
        sway::set(turn(t), 0.0, 0.0);
        let facts = hud::Facts {
            lights: Some(true), engines: Some(true), guns: Some(true), shields: Some(true), decoys: s.decoys, noise: s.noise, wings: Some(true), gear: Some(s.gear == Some(Gear::Deployed as i32)),
            nav: Some(false), group: Some("all weapons".into()), lit: t.fract() < 0.5, gauges: if fonts.design == draw::Design::Compact { vec![] } else { hud::gauges(&game, false) }, faces: hud::faces(&s), tanks: if holds { hud::tanks(&game, false) } else { [None; 2] }, ..Default::default()
        };
        hud::mark(&mut p, &facts);
        p.status = "EDGE OK".into();
        let strip = hud::Panel { pops: vec![], steps: None, bars: vec![], beat: true, ..p };
        if told.as_ref() != Some(&strip) {
            shown = draw::on_screen(&fonts, &strip, scale, 1920.0, split).map(|p| p.map(|p| finish.put(p, scale)));
            told = Some(strip.clone());
        }
        stage.told(Now { craft: Some(live::craft(&s, minutes.step(t, Some(&s)), holds)), hurt_only: false, ground: live::ground(&s, approach.as_ref(), 5_000.0), touch, pull, ticks });
        for (old, new) in windows.iter_mut().zip(stage.step(1.0 / 30.0)) {
            if let Some(new) = new {
                *old = new;
            }
        }
        wave.step(1.0 / 30.0);
        for (l, v) in levels.iter_mut().zip(strip.tanks) {
            l.step(1.0 / 30.0, v.map_or(0.0, |v| f32::from(v.1) / 100.0));
        }
        let mut parts = shown.clone();
        liquid::fill(&mut parts, (fonts.design, fonts.detail, split), &strip.tanks, strip.soon, levels.each_ref().map(liquid::Level::now), &wave, scale, 0.0, (finish, has("rim")));
        let now = sway::now();
        if now.hits != hits {
            hits = now.hits;
            lean[0].speed += now.blow * 900.0;
            lean[1].speed += now.blow.abs() * 500.0;
        }
        lean[0].step(1.0 / 30.0, -now.turn * 26.0, 2.2, 0.55);
        lean[1].step(1.0 / 30.0, 0.0, 2.2, 0.5);
        if !(part.0..part.1).contains(&t) || !stills.is_empty() && !stills.iter().any(|s| (s - t).abs() < 0.017) {
            continue;
        }
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                rgb[((y * w + x) * 3) as usize..][..3].copy_from_slice(&sky(x as f32 / scale, y as f32 / scale, t as f32, &s));
            }
        }
        let strip_high = parts[0].as_ref().map_or(0, |p| if split { p.h as i32 } else { draw::motion::clear(p, scale) - 6 }) + 12;
        let more_high = parts[3].as_ref().map_or(0, |p| p.h as i32 + 4);
        let mut lay = |slot: usize, pic: &draw::Picture| {
            let (mid, edge) = overlay::unmoved(slot, "bottom", stand, (w, h), (pic.w as i32, pic.h as i32), strip_high + if slot == overlay::MORE { 0 } else { more_high });
            let (dx, dy) = if slot == overlay::CALL { (0, 0) } else { ((lean[0].at * scale) as i32, (lean[1].at * scale) as i32) };
            let (left, top) = (mid - pic.w as i32 / 2 + dx, edge - pic.h as i32 + dy);
            for (n, px) in pic.rgba.chunks_exact(4).enumerate() {
                let (x, y) = (left + (n % pic.w) as i32, top + (n / pic.w) as i32);
                if px[3] == 0 || x < 0 || y < 0 || x >= w || y >= h {
                    continue;
                }
                let (a, at) = (u32::from(px[3]), ((y * w + x) * 3) as usize);
                for i in 0..3 {
                    rgb[at + i] = ((u32::from(px[i]) * a + u32::from(rgb[at + i]) * (255 - a)) / 255) as u8;
                }
            }
        };
        for (slot, pic) in overlay::HUD.into_iter().zip(&parts).chain([overlay::CRAFT, overlay::HEIGHT, overlay::CALL].into_iter().zip(&windows)) {
            if let Some(pic) = pic {
                lay(slot, pic);
            }
        }
        if stills.is_empty() {
            out.write_all(&rgb).unwrap();
        } else {
            let file = std::fs::File::create(std::path::Path::new(of("dir=").unwrap()).join(format!("{}-{:05.1}.png", args[0], t))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
            e.set_color(png::ColorType::Rgb);
            e.write_header().unwrap().write_image_data(&rgb).unwrap();
        }
    }
    if let Some(file) = of("sound=") {
        std::fs::write(file, heard.iter().flat_map(|v| (*v).clamp(-32_000, 32_000).to_le_bytes()[..2].to_owned()).collect::<Vec<u8>>()).unwrap();
    }
}

/// Dusk over a moon that comes nearer and tilts with the turn.
fn sky(x: f32, y: f32, t: f32, s: &Ship) -> [u8; 3] {
    let h = s.height.unwrap_or(0.0);
    let bank = turn(f64::from(t)) * 0.22;
    let (cx, cy) = (x - 960.0, y - 540.0);
    let (x, y) = (cx * bank.cos() + cy * bank.sin() + t * 40.0, cy * bank.cos() - cx * bank.sin() + 540.0);
    let far = (h / 900.0).min(1.2);
    let ridge = 520.0 + 170.0 * far + 40.0 * (x * 0.0051).sin() * (1.0 - 0.4 * far) + 16.0 * (x * 0.017 + 1.0).sin() + 5.0 * (x * 0.053).sin();
    if y > ridge {
        let k = ((y - ridge) / 420.0).min(1.0);
        let grain = 5.0 * (x * 0.21 + y * 0.13).sin() * (y * 0.19).cos();
        return [(98.0 - 58.0 * k + grain) as u8, (84.0 - 50.0 * k + grain) as u8, (80.0 - 44.0 * k + grain) as u8];
    }
    let k = (y / 700.0).clamp(0.0, 1.0);
    let star = ((x as i32 * 7919 + y as i32 * 104_729).rem_euclid(2213) == 0) && k < 0.5;
    if star { [190, 200, 220] } else { [(14.0 + 150.0 * k * k) as u8, (22.0 + 112.0 * k * k) as u8, (46.0 + 92.0 * k) as u8] }
}
