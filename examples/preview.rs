//! Draws the strip as it would look: `preview <folder>`.
use sc_edge::map::{self, Context, Mapper, Place};
use sc_edge::{buttons::bit, draw, hud::Hud, pad::Input};

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    let mut fonts = draw::Fonts::load().unwrap();
    // `preview <folder> [any name in draw::DESIGNS] [quiet|full] [maker class] [each] [jump|missile|spool|pressed] [x0.75] [wide]`
    let args: Vec<String> = std::env::args().collect();
    fonts.design = args.iter().find(|a| draw::DESIGNS.iter().any(|d| d.0 == a.as_str())).map_or(draw::Design::Strip, |a| draw::Design::named(a));
    if args.iter().any(|a| a == "quiet") {
        fonts.detail = draw::Detail::Quiet;
    }
    if args.iter().any(|a| a == "full") {
        fonts.detail = draw::Detail::Full;
    }
    let cases: [(&str, Context, &[&str], &str); 31] = [
        ("empty hands", Context::Foot, &["hands"], ""),
        ("weapon", Context::Foot, &["weapon"], ""),
        ("held item", Context::Foot, &["item"], ""),
        ("aiming", Context::Foot, &["weapon"], "l2"),
        ("tractor", Context::Foot, &["tractor"], ""),
        ("interact", Context::Foot, &["hands"], "triangle"),
        ("mobiglas", Context::Foot, &["hands"], "ps-tap"),
        ("camera", Context::Foot, &["weapon"], "create"),
        ("advanced", Context::Foot, &["weapon"], "advcam"),
        ("comms", Context::Foot, &["weapon"], "mute"),
        ("rotate", Context::Foot, &["tractor"], "up"),
        ("extras", Context::Foot, &["weapon"], "l1"),
        ("ship extras", Context::Ship, &[], "l1"),
        ("ship", Context::Ship, &["flying"], ""),
        ("ship power", Context::Ship, &["flying"], "r1"),
        ("swipe", Context::Ship, &["flying"], "swipe"),
        ("ship setup", Context::Ship, &["flying"], "setup"),
        ("options", Context::Foot, &["hands"], "options-menu"),
        ("contacts", Context::Mobi, &["contacts"], ""),
        ("driving", Context::Car, &[], ""),
        ("driving l1", Context::Car, &[], "l1"),
        ("driving r1", Context::Car, &[], "r1"),
        ("turret", Context::Turret, &[], ""),
        ("turret l1", Context::Turret, &[], "l1"),
        ("zero-g", Context::Eva, &["weapon"], ""),
        ("zero-g hands", Context::Eva, &["hands"], ""),
        ("star map", Context::Mobi, &["starmap"], ""),
        ("inventory", Context::Bag, &[], ""),
        ("game menu", Context::Menu, &[], ""),
        ("locked", Context::Foot, &["hands"], "locked"),
        ("extras empty", Context::Foot, &["hands"], "l1"),
    ];
    let mut sheet: Vec<u8> = Vec::new();
    let (mut w, mut h) = (0, 0);
    for (name, context, tags, held) in cases {
        let mut m = Mapper::new(map::read(map::OWN).unwrap());
        let mut hud = Hud::default();
        let mut input = Input { buttons: if held.starts_with("ps-") || ["advcam", "swipe", "setup", "options-menu", "locked"].contains(&held) { 0 } else if held.is_empty() { 0 } else { bit(held) }, sticks: [128; 4], ..Input::default() };
        let place = Place { context, tags: tags.to_vec(), vr: args.iter().any(|a| a == "vr"), ..Place::default() };
        if held == "advcam" {
            m.step(0.1, &input, place.clone());
            m.sheet = map::Sheet::AdvCam;
        }
        if held == "ps-tap" {
            m.step(0.2, &Input { buttons: bit("ps"), sticks: [128; 4], ..Input::default() }, place.clone());
            m.step(0.3, &input, place.clone());
            m.step(0.9, &input, place.clone());
        }
        if held == "setup" || held == "options-menu" {
            m.direct = sc_edge::direct::COMMANDS.iter().map(|c| c.0.to_owned()).collect();
            m.menu = Some(sc_edge::menu::Menu { kind: if held == "setup" { sc_edge::menu::Kind::Ship } else { sc_edge::menu::Kind::Options }, at: 8, vr: false });
        }
        if held == "locked" {
            m.latched = true;
        }
        if held == "swipe" {
            m.limited = Some((3, 2.0));
        }
        input.pull = [0, 0];
        m.step(1.0, &input, place.clone());
        hud.step(1.0, input.buttons, &m, true, false);
        let mut panel = hud.step(1.0, input.buttons, &m, true, false);
        for n in 1..60 {
            let t = 1.0 + f64::from(n) * 0.02;
            m.step(t, &input, place.clone());
            panel = hud.step(t, input.buttons, &m, true, false);
        }
        let say = |w: &str| args.iter().any(|a| a == w);
        let mut facts = sc_edge::hud::Facts { torch: true, theater: say("vr"), helmet: Some(true), lights: Some(true), engines: Some(true), guns: Some(false), shields: Some(true), decoys: Some(24), noise: Some(4), gear: Some(false), vtol: Some(true), decoupled: Some(false), lit: true, wings: Some(true), doors: Some(false), ..Default::default() };
        if context == Context::Foot && tags.contains(&"weapon") && held.is_empty() {
            (facts.low, facts.medgun) = (true, true);
        }
        if context == Context::Foot && tags.contains(&"hands") && held.is_empty() {
            facts.notice = Some((0, "Water 18%  Food 22%".into()));
        }
        facts.gauges = match context {
            _ if say("bare") => vec![],
            Context::Ship | Context::Turret => vec![("Shields", 80), ("Hull", 100), ("Fuel", 45)],
            Context::Car => vec![("Hull", 100), ("Fuel", 65)],
            Context::Eva => vec![("Health", 100), ("Oxygen", 85), ("Water", 60)],
            _ => vec![("Health", 100), ("Water", 60), ("Food", 23)],
        };
        if context == Context::Ship {
            (facts.nav, facts.group) = (Some(false), Some("all weapons".into()));
            if held == "setup" {
                facts.options = vec![("lag pips", "on".into()), ("staggered fire", "off".into()), ("precision lines", "on".into()), ("aim assist (ESP)", "on".into()), ("gravity hold", "on".into()), ("proximity assist", "off".into())];
            }
            if held.is_empty() {
                if say("jump") {
                    (facts.nav, facts.ready, facts.wall) = (Some(true), true, true);
                } else if say("missile") {
                    facts.missile = true;
                } else if say("spool") {
                    (facts.nav, facts.spool) = (Some(true), Some("Calibrating 60%".into()));
                } else if say("pressed") {
                    (panel.down, panel.long, panel.wait) = (bit("up"), 0, 5);
                }
            }
        }
        sc_edge::hud::mark(&mut panel, &facts);
        if context == Context::Ship && !say("bare") {
            panel.faces = vec![90, 65, 100, 30];
        }
        panel.status = "EDGE OK   GAME DATA OK".into();
        fonts.maker = args.iter().find(|a| a.contains('_')).filter(|_| context == Context::Ship).and_then(|a| draw::maker(a));
        // The windows as they stand on a screen of 3840 by 2160.
        if say("screen") {
            let scale = 1.5;
            for (part, pic) in draw::PARTS.iter().zip(draw::on_screen(&fonts, &panel, scale, 2560.0, say("split"))) {
                let Some(pic) = pic else { continue };
                let file = std::fs::File::create(dir.join(format!("{}-{part}.png", name.replace(' ', "-")))).unwrap();
                let mut e = png::Encoder::new(file, pic.w as u32, pic.h as u32);
                e.set_color(png::ColorType::Rgba);
                e.write_header().unwrap().write_image_data(&pic.rgba).unwrap();
            }
        }
        let p = draw::strip_on(&fonts, &panel, args.iter().find_map(|a| a.strip_prefix('x')?.parse().ok()).unwrap_or(1.0), if say("wide") { 2560.0 } else { draw::WIDTH });
        for row in p.rgba.chunks(p.w * 4) {
            for px in row.chunks(4) {
                let a = u32::from(px[3]);
                sheet.extend((0..3).map(|i| ((u32::from(px[i]) * a + 60 * (255 - a)) / 255) as u8));
            }
        }
        sheet.extend(std::iter::repeat_n(60, p.w * 3 * 8));
        // Each one by itself too, see-through as in the game.
        if args.iter().any(|a| a == "each") {
            let file = std::fs::File::create(dir.join(format!("{}.png", name.replace(' ', "-")))).unwrap();
            let mut e = png::Encoder::new(file, p.w as u32, p.h as u32);
            e.set_color(png::ColorType::Rgba);
            e.write_header().unwrap().write_image_data(&p.rgba).unwrap();
        }
        (w, h) = (p.w, h + p.h + 8);
    }
    let file = std::fs::File::create(dir.join("strips.png")).unwrap();
    let mut e = png::Encoder::new(file, w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&sheet).unwrap();
}
