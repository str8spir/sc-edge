//! Every HUD design in every situation. Nothing here knows how a design looks: it must draw something, keep
//! its height, and cut nothing off, so a new one in `draw::DESIGNS` is held to the same.
use sc_edge::buttons::{bit, Buttons};
use sc_edge::draw::{self, Detail, Fonts, Picture, DESIGNS};
use sc_edge::hud::{mark, travel_line, Facts, Hud, Panel};
use sc_edge::map::{self, Context, Mapper, Place, Sheet};
use sc_edge::pad::Input;

/// The situations of examples/preview.rs: a name, where, its finer points and what is held.
const CASES: [(&str, Context, &[&str], &str); 17] = [
    ("empty hands", Context::Foot, &["hands"], ""),
    ("weapon", Context::Foot, &["weapon"], ""),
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
    ("contacts", Context::Mobi, &["contacts"], ""),
    ("driving", Context::Car, &[], ""),
    ("driving power", Context::Car, &[], "l1"),
    ("extras empty", Context::Foot, &["hands"], "l1"),
];
const MAKERS: [&str; 6] = ["DRAK_Cutter", "ANVL_Arrow", "ORIG_m80", "AEGS_Gladius", "RSI_Aurora", "MISC_Prospector"];

fn table() -> Vec<map::Bind> {
    map::read(map::OWN).unwrap()
}

/// The panel once `held` has been down for a while, and then `also` for a moment.
fn panel(context: Context, tags: &[&'static str], held: &str, also: Buttons) -> Panel {
    let mut m = Mapper::new(table());
    let mut hud = Hud::default();
    let place = Place { context, tags: tags.to_vec(), ..Place::default() };
    let hand = |buttons| Input { buttons, sticks: [128; 4], ..Input::default() };
    m.step(0.1, &hand(0), place.clone());
    match held {
        "advcam" => m.sheet = Sheet::AdvCam,
        "ps-tap" => {
            m.step(0.2, &hand(bit("ps")), place.clone());
            m.step(0.3, &hand(0), place.clone());
            m.step(0.9, &hand(0), place.clone());
        }
        _ => {}
    }
    let down = if held.is_empty() || held == "advcam" || held == "ps-tap" { 0 } else { bit(held) };
    let mut last = None;
    for n in 0..70 {
        let t = 1.0 + f64::from(n) * 0.02;
        let buttons = if n < 60 { down } else { down | also };
        m.step(t, &hand(buttons), place.clone());
        last = Some(hud.step(t, buttons, &m, true, false));
    }
    let mut last = last.expect("seventy steps");
    last.status = "EDGE OK   GAME DATA OK".into();
    last
}

/// What the game may say meanwhile, none of it another situation.
fn news() -> Vec<(&'static str, Facts)> {
    let calm = Facts { helmet: Some(true), lights: Some(true), engines: Some(true), guns: Some(false), shields: Some(true), decoys: Some(24), noise: Some(4), gear: Some(false), vtol: Some(true), decoupled: Some(false), nav: Some(false), ..Facts::default() };
    let line = |to| Some(travel_line(Some(3665.0), Some(41.7e9), to));
    vec![
        ("nothing known", Facts::default()),
        ("nav", Facts { nav: Some(true), ..calm.clone() }),
        ("quantum ready", Facts { nav: Some(true), ready: true, lit: true, ..calm.clone() }),
        ("travelling", Facts { nav: Some(true), lit: true, travel: line("Hurston L1 Green Glade Station"), ..calm.clone() }),
        ("a missile", Facts { missile: true, lit: true, ..calm.clone() }),
        ("a missile, dark", Facts { missile: true, ..calm.clone() }),
        ("hurt", Facts { low: true, medgun: true, lit: true, ..calm.clone() }),
        ("no shields", Facts { unshielded: true, decoys: Some(0), noise: None, ..calm.clone() }),
        ("all off", Facts { torch: true, laser: true, helmet: Some(false), lights: Some(false), engines: Some(false), guns: Some(true), shields: Some(false), gear: Some(true), vtol: Some(false), decoupled: Some(true), ..calm.clone() }),
        ("calm", calm),
    ]
}

fn alpha(p: &Picture, x: usize, y: usize) -> u8 {
    p.rgba[(y * p.w + x) * 4 + 3]
}

/// Drawn, whole and of the size it says. Only the first design's ground, or one from top to bottom, may
/// reach the edges, and the rails' smoke, which comes from the side; words and tiles may not.
fn check(p: &Picture, scale: f32, what: &str) {
    assert_eq!((p.w, p.rgba.len()), ((draw::WIDTH * scale) as usize, p.w * p.h * 4), "{what}");
    let solid = p.rgba.chunks(4).filter(|px| px[3] > 200).count() as f32;
    // A small word at least: its size in pixels follows the scale twice.
    assert!(solid > 300.0 * scale * scale, "{what}: next to nothing drawn, {solid} pixels");
    for x in [0, p.w - 1] {
        let col: Vec<u8> = (0..p.h).map(|y| alpha(p, x, y)).collect();
        let ground = what.starts_with("strip") || what.starts_with("rails") || col.iter().filter(|a| **a > 0).count() * 2 > p.h;
        assert!(col.iter().all(|a| if ground { *a <= 200 } else { *a == 0 }), "{what}: cut off at column {x} of {}", p.w);
    }
    for y in [0, p.h - 1] {
        assert!((0..p.w).all(|x| alpha(p, x, y) <= 200), "{what}: cut off at line {y} of {}", p.h);
    }
}

/// One design with every detail: every situation keeps its height whatever comes and goes in it.
fn keeps_its_height(name: &str) {
    let mut fonts = Fonts::load().unwrap();
    fonts.design = DESIGNS.iter().find(|d| d.0 == name).unwrap().1;
    // The first design says everything always.
    let details: &[Detail] = if name == "strip" { &[Detail::Full] } else { &[Detail::Quiet, Detail::Compact, Detail::Full] };
    let mut bad = Vec::new();
    for (case, context, tags, held) in CASES {
        let still = panel(context, tags, held, 0);
        // Strafing in a ship brings up tiles of its own; a press only lights one.
        let mut hands = vec![("still", still.clone())];
        if held.is_empty() && context == Context::Ship {
            hands.extend(["fn-left", "back-right", "l3", "square"].map(|b| (b, panel(context, tags, held, bit(b)))));
        }
        let mut lit = still;
        (lit.down, lit.long) = (bit("cross") | bit("up") | bit("l1"), bit("up"));
        hands.push(("lit", lit));
        for detail in details {
            fonts.detail = *detail;
            let mut high = None;
            for (hand, p) in &hands {
                for (word, facts) in news() {
                    // Everything the game may say with the hands still; with them busy, only the two that differ most.
                    if *hand != "still" && !["a missile", "calm"].contains(&word) {
                        continue;
                    }
                    let mut p = p.clone();
                    mark(&mut p, &facts);
                    fonts.maker = if context == Context::Ship { draw::maker("DRAK_Cutter") } else { None };
                    let pic = draw::strip(&fonts, &p, 0.5);
                    let what = format!("{name} {detail:?}, {case}, {hand}, {word}");
                    check(&pic, 0.5, &what);
                    let first = *high.get_or_insert(pic.h);
                    if pic.h != first {
                        bad.push(format!("{what}: {} high, not {first}", pic.h));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} change the height:\n{}", bad.len(), bad.join("\n"));
}

/// Every design has its own thread; a name added to DESIGNS and not here is told below.
macro_rules! designs {
    ($($test:ident $name:literal),*) => {
        $(#[test]
        fn $test() {
            keeps_its_height($name);
        })*
        const TESTED: &[&str] = &[$($name),*];
    };
}
designs!(strip_keeps_its_height "strip", compact_keeps_its_height "compact", ring_keeps_its_height "ring", rails_keeps_its_height "rails", keys_keeps_its_height "keys", orbit_keeps_its_height "orbit",
    core_keeps_its_height "core", cluster_keeps_its_height "cluster", line_keeps_its_height "line");

#[test]
fn every_design_is_tested_and_found_by_its_name() {
    for (name, design) in DESIGNS {
        assert!(TESTED.contains(&name), "{name} has no test here");
        assert_eq!(draw::Design::named(name), design);
    }
}

/// Taken apart, no part is cut off, and each stands still: its picture is as large in one situation as in the next,
/// as its window is held by the middle of it.
#[test]
fn every_part_is_whole_and_stands_still() {
    std::thread::scope(|all| {
        for (name, design) in DESIGNS {
            all.spawn(move || {
                let mut fonts = Fonts::load().unwrap();
                fonts.design = design;
                let mut bad = Vec::new();
                for detail in [Detail::Quiet, Detail::Compact, Detail::Full] {
                    fonts.detail = detail;
                    let mut sizes: [Option<(usize, usize)>; 4] = [None; 4];
                    for (case, context, tags, held) in CASES {
                        let still = panel(context, tags, held, 0);
                        let mut lit = still.clone();
                        (lit.down, lit.long) = (bit("cross") | bit("up") | bit("l1"), bit("up"));
                        for (hand, p) in [("still", still), ("lit", lit)] {
                            let mut p = p;
                            mark(&mut p, &news()[9].1);
                            fonts.maker = if context == Context::Ship { draw::maker("DRAK_Cutter") } else { None };
                            for (n, pic) in draw::apart(&fonts, &p, 0.5, 1600.0).iter().enumerate() {
                                let Some(pic) = pic else { continue };
                                let what = format!("{name} {detail:?}, {case}, {hand}, {}", draw::PARTS[n]);
                                // The rails' smoke and the first design's ground may reach the edge; words may not.
                                let edge = (0..pic.h).flat_map(|y| [(0, y), (pic.w - 1, y)]).chain((0..pic.w).flat_map(|x| [(x, 0), (x, pic.h - 1)]));
                                let cut = edge.filter(|&(x, y)| alpha(pic, x, y) > 200).count();
                                if cut > 0 {
                                    bad.push(format!("{what}: {cut} pixels cut off, {} x {}", pic.w, pic.h));
                                }
                                let first = *sizes[n].get_or_insert((pic.w, pic.h));
                                // A hand's box never moves; what is in the middle may be higher or lower in another mode.
                                let same = if n == draw::LEFT || n == draw::RIGHT { (pic.w, pic.h) == first } else { pic.w == first.0 };
                                if !same {
                                    bad.push(format!("{what}: {} x {}, not {first:?}", pic.w, pic.h));
                                }
                            }
                        }
                    }
                }
                assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad[..bad.len().min(12)].join("\n"));
            });
        }
    });
}

#[test]
fn every_size_and_maker_is_drawn() {
    let mut fonts = Fonts::load().unwrap();
    let ship = panel(Context::Ship, &["flying"], "", 0);
    let foot = panel(Context::Foot, &["weapon"], "l1", 0);
    for (name, design) in DESIGNS {
        fonts.design = design;
        for (p, makers) in [(&ship, &MAKERS[..]), (&foot, &MAKERS[..1])] {
            let mut p = p.clone();
            mark(&mut p, &news()[3].1);
            for class in makers {
                fonts.maker = draw::maker(class);
                let mut unit = None;
                for scale in [0.4, 0.55, 1.0, 2.0] {
                    // The largest once a design is enough.
                    if scale == 2.0 && *class != MAKERS[0] {
                        continue;
                    }
                    let pic = draw::strip(&fonts, &p, scale);
                    check(&pic, scale, &format!("{name} for {class} at {scale}"));
                    // The same picture, only larger.
                    let high = pic.h as f32 / scale;
                    let first = *unit.get_or_insert(high);
                    assert!((high - first).abs() <= 2.0 / 0.4, "{name} at {scale}: {high} units high, not {first}");
                }
            }
        }
    }
}

/// The pad's two menus are lists, whatever the design: the mark moves through one, and the height stays.
#[test]
fn the_pads_own_menus_are_drawn() {
    use sc_edge::menu::{Kind, Menu};
    let mut fonts = Fonts::load().unwrap();
    for (kind, context) in [(Kind::Options, Context::Foot), (Kind::Ship, Context::Ship)] {
        let mut m = Mapper::new(table());
        m.step(0.1, &Input { sticks: [128; 4], ..Input::default() }, Place { context, ..Place::default() });
        m.direct = sc_edge::direct::COMMANDS.iter().map(|c| c.0.to_owned()).collect();
        for (name, design) in DESIGNS {
            fonts.design = design;
            let mut high = None;
            for at in 0..(Menu { kind, at: 0, vr: false }).rows(&m.direct).len() {
                m.menu = Some(Menu { kind, at, vr: false });
                let pic = draw::strip(&fonts, &Hud::default().step(1.0, 0, &m, true, false), 0.4);
                // The list has the first design's ground.
                check(&pic, 0.4, &format!("strip for {name}, {context:?}, line {at}"));
                assert_eq!(*high.get_or_insert(pic.h), pic.h, "{name}, line {at}");
            }
        }
    }
}

/// Every place of the table with every layer held, not only those of the preview.
#[test]
fn every_layer_of_every_place_is_drawn() {
    let mut fonts = Fonts::load().unwrap();
    let places: [(Context, &[&'static str]); 26] = [
        (Context::Safe, &[]), (Context::Menu, &[]), (Context::Bag, &[]), (Context::Mobi, &[]), (Context::Mobi, &["starmap"]), (Context::Mobi, &["contacts"]),
        (Context::Foot, &["hands"]), (Context::Foot, &["weapon"]), (Context::Foot, &["medical"]), (Context::Foot, &["tractor"]), (Context::Foot, &["tool"]),
        (Context::Foot, &["melee"]), (Context::Foot, &["grenade"]), (Context::Foot, &["pen"]), (Context::Foot, &["item"]), (Context::Eva, &["hands"]), (Context::Eva, &["weapon"]),
        (Context::Seated, &[]), (Context::Ship, &["landed"]), (Context::Ship, &["missiles"]), (Context::Ship, &["scanning"]), (Context::Ship, &["mining"]), (Context::Ship, &["salvage"]), (Context::Ship, &[]),
        (Context::Turret, &[]), (Context::Car, &[]),
    ];
    for (context, tags) in places {
        for held in ["", "l1", "r1", "mute", "create", "triangle", "advcam"] {
            let mut p = panel(context, tags, held, 0);
            mark(&mut p, &news()[9].1);
            for (name, design) in DESIGNS {
                fonts.design = design;
                check(&draw::strip(&fonts, &p, 0.4), 0.4, &format!("{name}, {context:?} {tags:?}, {held} held"));
            }
        }
    }
}

/// On a wider screen the rails stand at its edges; the others stay as they are. And a change between two
/// widths keeps to the middle.
#[test]
fn the_rails_reach_the_edges_of_a_wide_screen() {
    let mut fonts = Fonts::load().unwrap();
    let ship = panel(Context::Ship, &["flying"], "", 0);
    let ends = |p: &Picture| {
        let solid = |x: &usize| (0..p.h).any(|y| alpha(p, *x, y) > 200);
        ((0..p.w).find(solid).unwrap(), p.w - 1 - (0..p.w).rev().find(solid).unwrap())
    };
    fonts.design = draw::Design::Rails;
    let (small, wide) = (draw::strip_on(&fonts, &ship, 0.75, draw::WIDTH), draw::strip_on(&fonts, &ship, 0.75, 2560.0));
    assert_eq!((small.w, wide.w, small.h), (1200, 1920, wide.h));
    assert!(ends(&wide).0 < 40 && ends(&wide).1 < 40, "{:?}", ends(&wide));
    fonts.design = draw::Design::Compact;
    assert_eq!(draw::strip_on(&fonts, &ship, 0.75, 2560.0).w, 1200);
    let half = draw::between(&small, &wide, 0.0);
    assert_eq!(half.w, 1920);
    assert!((ends(&half).0 as i32 - ends(&small).0 as i32 - 360).abs() <= 1, "{:?}", ends(&half));
}
