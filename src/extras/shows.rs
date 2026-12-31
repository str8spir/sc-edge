//! Every idea played for a few seconds without the game: what the "Show" buttons do, and what the pictures of it are made from.

use super::{cards::craft, Blow, Card, Curve, Far, Gadget, Jump, Line, Scales, Scene, Title, Tone, Wishes};
use crate::known;
use crate::ship::Category;

/// By the names of their switches on the page "Ideas".
pub const NAMES: [&str; 23] = ["who", "gear", "law", "thirty", "way_home", "injury", "cargo", "quiet", "far", "far-ring", "far-edge", "arcs", "holo", "trigger", "bobble", "names", "mist", "lamps", "compass", "noise", "heart", "scales", "spark"];



fn text(s: &str) -> Line {
    Line::Text(s.into())
}
fn pair(a: &str, b: &str) -> Line {
    Line::Pair(a.into(), b.into())
}
fn card(id: &'static str, tone: Tone, over: &str, title: &str, lines: Vec<Line>) -> Card {
    Card { id, tone, over: over.into(), title: title.into(), lines, curves: Vec::new() }
}

/// A sample at a moment of its show; `None` when it is over.
pub fn scene(name: &str, t: f64) -> Option<Scene> {
    let one = |c: Card| Some(Scene { cards: vec![c], ..Scene::default() }).filter(|_| t < 7.0);
    let k = |a: f64, b: f64| ((t - a) / (b - a)).clamp(0.0, 1.0) as f32;
    let gadget = |g: Gadget, long: f64| Some(Scene { side: vec![g], ..Scene::default() }).filter(|_| t < long);
    let ship = Some(Category::Hauler);
    let seen = |power: f32| known::Seen { quiet: 1_500.0 + 17_500.0 * power, by_heat: false, ping: [8_000.0, 4_200.0, 12_300.0] };
    // Quiet at first, then everything switched on.
    let power = 0.15 + 0.85 * k(1.2, 3.0) - 0.7 * k(4.2, 5.5);
    match name {
        "who" => one(card("who", Tone::Bad, &format!("Your {} was destroyed", craft("ORIG_m50")), "by Example_Pilot", vec![pair("How", "combat"), pair("aggravated assault", "Example_Pilot")])),
        "gear" => one(card("gear", Tone::Calm, "Your gear", "Shubin Mining Facility", vec![pair("Left there", "4 min ago"), text("What you wore lies there until it is taken or gone.")])),
        "law" => one(card("law", Tone::Warn, "No law from here", "Ungoverned space", vec![text("Nobody answers for what is done to you.")])),
        "thirty" => {
            let of = |f: &dyn Fn(f32) -> f32| (0..120).map(|n| f(n as f32 / 119.0)).collect::<Vec<f32>>();
            let falls = |x: f32, a: f32, b: f32| ((x - a) / (b - a)).clamp(0.0, 1.0);
            let curves = vec![
                Curve { name: "Shields", points: of(&|x| 1.0 - 0.45 * falls(x, 0.40, 0.42) + 0.2 * falls(x, 0.45, 0.6) - 0.75 * falls(x, 0.66, 0.78)) },
                Curve { name: "Hull", points: of(&|x| 1.0 - 0.3 * falls(x, 0.80, 0.82) - 0.7 * falls(x, 0.93, 0.97)) },
                Curve { name: "Speed", points: of(&|x| 0.55 + 0.35 * (x * 9.0).sin() * (1.0 - x)) },
            ];
            one(Card { curves, ..card("thirty", Tone::Calm, "The last thirty seconds", "18 s from the first hit", Vec::new()) })
        }
        "way_home" => one(card("home", Tone::Bad, "The way back", "Not enough to get back", vec![Line::Level("Quantum fuel after this jump".into(), 0.31, Some(0.42)), pair("This jump takes", "42%")])),
        "injury" => one(card("injury", Tone::Bad, "Injured", "Tier 1 care needed", vec![pair("Left arm, severe", "ease with Roxaphen (OpioPen)"), pair("Torso, minor", "ease with Sterogen (CorticoPen)"), pair("Healed in", "a hospital")])),
        "cargo" => one(card("cargo", Tone::Calm, "Run sheet", "Direct haul to Orison", vec![Line::Todo(false, format!("Deliver {}/9 boxes to Orison", (t as u32).min(6))), Line::Todo(false, "Deliver 0/4 boxes to Seraphim Station".into()), Line::Todo(true, "Collect 13 boxes from Everus Harbor".into())])),
        "quiet" => one(card("quiet", Tone::Good, "Go quiet", "Seen from 16 km", vec![Line::Todo(false, "Radar off: 2.2 km less".into()), Line::Todo(false, "Coolers off: 2.0 km less".into()), Line::Todo(true, "Shields are off".into()), text("All power off: only a ping finds you")])),
        "far" => one(card("far", Tone::Calm, "You are seen from about", "16 km by your electrics", vec![pair("Pinged from the front", "4.2 km"), pair("from the side", "8.0 km"), pair("from above", "12 km")])),
        "far-ring" => gadget(Gadget::Halo { kind: ship, seen: seen(power) }, 7.0),
        "far-edge" => Some(Scene { edge: Some(known::Seen { quiet: (seen(power).quiet / 200.0).round() * 200.0, ..seen(power) }), ..Scene::default() }).filter(|_| t < 7.0),
        "arcs" => {
            let to = || "Crusader".to_owned();
            let jump = match t {
                t if t < 3.4 => Jump::Load { spool: k(0.2, 1.7), calibration: k(1.3, 3.3), ready: false, to: to() },
                t if t < 4.8 => Jump::Load { spool: 1.0, calibration: 1.0, ready: true, to: to() },
                t if t < 9.0 => Jump::Go { left: Some((42.0 - (t - 4.8) * 10.0).max(0.0) as f32), of: 42.0, to: to() },
                _ => Jump::There(to()),
            };
            Some(Scene { jump: Some(jump), ..Scene::default() }).filter(|_| t < 10.8)
        }
        "holo" => {
            let faces = vec![1.0 - 0.6 * k(1.2, 1.3) - 0.4 * k(2.4, 2.5) + 0.8 * k(5.0, 6.5), 1.0, 1.0, 0.85];
            gadget(Gadget::Holo { kind: ship, faces, hull: Some(1.0 - 0.3 * k(3.2, 3.3)), off: false }, 8.0)
        }
        "trigger" => {
            let u = t % 2.0;
            let pull = if u < 0.9 { 0.5 * (u / 0.9) as f32 } else if u < 1.1 { 0.5 } else if u < 1.18 { 0.95 } else { 0.95 * (1.0 - ((u - 1.18) / 0.4) as f32).max(0.0) };
            gadget(Gadget::Trigger { pull, wall: Some(0.55), shots: ((t + 0.88) / 2.0) as u32 }, 8.0)
        }
        "bobble" => gadget(Gadget::Bobble, 8.0),
        "names" => Some(Scene { title: Some(Title { number: 1_000_000 + (t / 6.0) as u32, over: "Crusader".into(), name: "Orison".into(), under: "law of Crusader Industries".into() }), ..Scene::default() }).filter(|_| t < 5.8),
        "mist" => Some(Scene { mist: Some((false, if t < 4.5 { 0.9 } else { 0.0 })), ..Scene::default() }).filter(|_| t < 6.0),
        "lamps" => {
            let mut on = [1; 10];
            on[6] = if (0.8..3.0).contains(&t) { 3 } else { 1 };
            on[3] = if t > 3.4 { 6 } else if t > 1.8 { 4 } else { 1 };
            on[1] = if t > 4.6 { 5 } else { 1 };
            Some(Scene { lamps: Some(on), ..Scene::default() }).filter(|_| t < 7.5)
        }
        "compass" | "spark" => {
            let hits = [(0.4, Some(90.0), 0.4), (2.0, Some(-120.0), 1.0), (3.6, None, 0.6), (5.0, Some(20.0), 0.8)];
            let blow = hits.iter().enumerate().rev().find(|h| t >= h.1 .0).map(|(n, h)| Blow { number: 1_000_000 + n as u32 + if name == "spark" { 50 } else { 0 }, from: h.1, hard: h.2 });
            Some(Scene { blow, blows: (name == "compass", name == "spark"), ..Scene::default() }).filter(|_| t < 6.6)
        }
        "noise" => gadget(Gadget::Noise(if t < 1.5 { 0.05 } else if t < 3.0 { 0.4 } else if t < 4.4 { 0.75 } else if t < 5.0 { 1.0 } else { 0.1 }), 7.0),
        "heart" => gadget(Gadget::Heart(72.0 + 70.0 * k(2.0, 4.5) - 40.0 * k(6.0, 8.0)), 9.0),
        "scales" => Some(Scene { scales: Some(Scales { speed: 230.0 + 170.0 * (t * 0.8).sin() as f32, most: 1_193.0, heading: Some((94.0 + 40.0 * (t * 0.45).sin() as f32).rem_euclid(360.0)), height: Some(820.0 + 520.0 * (t * 0.55 + 1.0).sin() as f32) }), ..Scene::default() }).filter(|_| t < 9.0),
        _ => None,
    }
}

/// What stands there while you put the boxes where you like them: one of each kind that is switched on.
pub fn standing(w: &Wishes) -> Scene {
    let mut all = Scene::default();
    let mut add = |on: bool, name: &str, t: f64| {
        if let Some(s) = on.then(|| scene(name, t)).flatten() {
            all.cards.extend(s.cards);
            all.side.extend(s.side);
            all.title = all.title.take().or(s.title);
            all.jump = all.jump.take().or(s.jump);
            all.lamps = all.lamps.or(s.lamps);
            all.scales = all.scales.or(s.scales);
            all.edge = all.edge.or(s.edge);
        }
    };
    let cards = [(w.who, "who"), (w.gear, "gear"), (w.law, "law"), (w.thirty, "thirty"), (w.way_home, "way_home"), (w.injury, "injury"), (w.cargo.is_some(), "cargo"), (w.quiet.is_some(), "quiet"), (w.far == Far::Card, "far")];
    // Two are enough to see how they stand.
    for (_, name) in cards.into_iter().filter(|c| c.0).take(2) {
        add(true, name, 1.0);
    }
    for (on, name) in [(w.far == Far::Ring, "far-ring"), (w.far == Far::Edge, "far-edge"), (w.arcs, "arcs"), (w.holo, "holo"), (w.trigger, "trigger"), (w.bobble, "bobble"), (w.names, "names"), (w.lamps, "lamps"), (w.noise, "noise"), (w.heart, "heart"), (w.scales, "scales")] {
        add(on, name, 1.0);
    }
    all
}

/// How a turn throws things about, for the shows that need one.
pub fn turn(name: &str, t: f64) -> Option<(f32, f32)> {
    (name == "bobble").then(|| (if (0.6..1.7).contains(&t) { 1.0 } else if (2.7..3.9).contains(&t) { -1.0 } else { 0.0 }, if (4.8..5.6).contains(&t) { 1.0 } else if (5.6..6.2).contains(&t) { -1.0 } else { 0.0 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_show_begins_and_ends() {
        for name in NAMES {
            assert!(scene(name, 1.0).is_some_and(|s| s != Scene::default()), "{name}");
            assert!(scene(name, 60.0).is_none(), "{name}");
        }
    }
}
