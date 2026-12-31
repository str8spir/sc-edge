//! What can be shown beside the HUD, each switched on by itself on the page "Ideas": cards that come up when something
//! happened, small instruments, place names, warning lamps, scales and what lies over the whole view. Here is what they
//! say and when; how they look is in draw/extras.rs, and stage.rs keeps them moving.

pub mod cards;
pub mod deck;
pub mod shows;
pub mod stage;

use crate::draw::live::Craft;
use crate::known::{self, Seen};
use crate::news::{Heard, News};
use crate::settings::Settings;
use crate::ship::Category;
use crate::snapshot::{Place, Quantum, Ship, Snapshot};
use cards::Cards;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Calm,
    Good,
    Warn,
    Bad,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Text(String),
    Pair(String, String),
    /// Something to do, and whether it is done.
    Todo(bool, String),
    /// A bar, 0 to 1, with a mark on it.
    Level(String, f32, Option<f32>),
}

/// One curve over the last half minute, 0 to 1 from the oldest on.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub name: &'static str,
    pub points: Vec<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub id: &'static str,
    pub tone: Tone,
    /// What kind of news it is, small above the title.
    pub over: String,
    pub title: String,
    pub lines: Vec<Line>,
    pub curves: Vec<Curve>,
}

/// A name, large in your view for a moment. Another number is another moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Title {
    pub number: u32,
    pub over: String,
    pub name: String,
    pub under: String,
}

/// The way into and through a quantum jump.
#[derive(Clone, Debug, PartialEq)]
pub enum Jump {
    Load { spool: f32, calibration: f32, ready: bool, to: String },
    Go { left: Option<f32>, of: f32, to: String },
    There(String),
}

/// The small instruments, side by side.
#[derive(Clone, Debug, PartialEq)]
pub enum Gadget {
    /// R2's way, where the shot sits on it, and the shots so far.
    Trigger { pull: f32, wall: Option<f32>, shots: u32 },
    Bobble,
    Holo { kind: Option<Category>, faces: Vec<f32>, hull: Option<f32>, off: bool },
    /// How loud you are, 0 to 1.
    Noise(f32),
    /// From how far others see you, in each direction.
    Halo { kind: Option<Category>, seen: Seen },
    Heart(f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scales {
    pub speed: f32,
    pub most: f32,
    pub heading: Option<f32>,
    pub height: Option<f32>,
}

/// A blow: where from, clockwise from straight ahead, or `None` from everywhere, and how hard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub number: u32,
    pub from: Option<f32>,
    pub hard: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub cards: Vec<Card>,
    pub title: Option<Title>,
    pub jump: Option<Jump>,
    pub side: Vec<Gadget>,
    /// The game's ten warning lamps as it has them.
    pub lamps: Option<[i32; 10]>,
    pub scales: Option<Scales>,
    /// Frost, or the haze of great heat, and how much of the view it takes.
    pub mist: Option<(bool, f32)>,
    pub blow: Option<Blow>,
    /// It is drawn as a compass, as a spark that runs to your hand.
    pub blows: (bool, bool),
    /// The tape at the edge: seen from how far, and by a ping from the front.
    pub edge: Option<Seen>,
}

/// How far you can be made out: as a card, a ring or a tape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Far {
    #[default]
    Off,
    Card,
    Ring,
    Edge,
}

/// What is switched on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wishes {
    pub who: bool,
    pub gear: bool,
    pub law: bool,
    pub thirty: bool,
    pub way_home: bool,
    pub injury: bool,
    /// The run sheet: when it changes, or always.
    pub cargo: Option<bool>,
    /// Go quiet: in stealth, or always.
    pub quiet: Option<bool>,
    pub far: Far,
    pub arcs: bool,
    pub holo: bool,
    pub trigger: bool,
    pub bobble: bool,
    pub names: bool,
    pub mist: bool,
    pub lamps: bool,
    pub compass: bool,
    pub spark: bool,
    pub noise: bool,
    pub heart: bool,
    pub scales: bool,
    /// Seconds a card stays.
    pub stays: f64,
}

impl Wishes {
    pub fn read(s: &Settings) -> Wishes {
        let on = |k: &str| s.flag(&format!("ideas.{k}"));
        let text = |k: &str| s.text(&format!("ideas.{k}"));
        let when = |k: &str| match text(k).as_str() {
            "always" => Some(true),
            "" | "off" => None,
            _ => Some(false),
        };
        Wishes {
            who: on("who"),
            gear: on("gear"),
            law: on("law"),
            thirty: on("thirty"),
            way_home: on("way_home"),
            injury: on("injury"),
            cargo: when("cargo"),
            quiet: when("quiet"),
            far: match text("far").as_str() { "card" => Far::Card, "ring" => Far::Ring, "edge" => Far::Edge, _ => Far::Off },
            arcs: on("arcs"),
            holo: on("holo"),
            trigger: on("trigger"),
            bobble: on("bobble"),
            names: on("names"),
            mist: on("mist"),
            lamps: on("lamps"),
            compass: on("compass"),
            spark: on("spark"),
            noise: on("noise"),
            heart: on("heart"),
            scales: on("scales"),
            stays: s.number("ideas.stays").clamp(5.0, 120.0),
        }
    }
}

/// What there is to know this time round.
#[derive(Clone, Copy, Default)]
pub struct Sight<'a> {
    /// Seconds since 1970, by which the log's lines are new or old.
    pub now: f64,
    pub snap: Option<&'a Snapshot>,
    pub heard: &'a [Heard],
    /// The craft you are at the controls of.
    pub ship: Option<&'a Ship>,
    /// Neither mobiGlas nor the map nor a menu is in front of it all.
    pub in_view: bool,
    pub on_foot: bool,
    pub helmet: Option<bool>,
    pub gun: bool,
    pub pull: f32,
    pub wall: Option<f32>,
    pub shots: u32,
    /// How far the walking stick is pushed, 0 to 1, and whether you sprint.
    pub walk: f32,
    pub sprint: bool,
    /// The visor was wiped just now.
    pub wiped: bool,
}

/// Follows the game for all of it.
#[derive(Default)]
pub struct Extras {
    pub cards: Cards,
    /// The last place told, and the title up for it.
    place: String,
    title: Option<(f64, Title)>,
    count: u32,
    /// The jump: whether it goes, how long it takes in all, where to, and when it arrived.
    going: Option<(f32, String)>,
    there: Option<(f64, String)>,
    blow: Option<(f64, Blow)>,
    faces: Vec<f32>,
    class: String,
    hull: Option<f32>,
    health: Option<f32>,
    mist: f32,
    loud: f32,
    shots: u32,
    was: f64,
}

/// A name stays this long; another moment of the same kind may follow.
const NAMED: f64 = 5.5;

impl Extras {
    /// Every turn. What is not wished for is followed all the same: switched on, it knows how things stand.
    pub fn step(&mut self, t: f64, s: Sight, w: &Wishes) -> Scene {
        let secs = (t - self.was).clamp(0.0, 0.5) as f32;
        self.was = t;
        let mut out = Scene { cards: self.cards.step(t, &s, w), blows: (w.compass, w.spark), ..Scene::default() };
        self.places(t, &s);
        self.jumps(t, &s);
        self.blows(t, &s);
        self.air(secs, &s);
        let snap = s.snap;
        if w.names {
            out.title = self.title.as_ref().filter(|(since, _)| t - since < NAMED).map(|(_, title)| title.clone());
        }
        if w.compass || w.spark {
            out.blow = self.blow.filter(|(since, _)| t - since < 1.6).map(|b| b.1);
        }
        if w.mist && s.on_foot && s.in_view && s.helmet != Some(false) && self.mist > 0.04 {
            // In steps: the whole view is drawn anew for each.
            let hot = snap.and_then(|s| s.outside).is_some_and(|o| o > 20.0);
            out.mist = Some((hot, (self.mist * 14.0).round() / 14.0));
        }
        if let Some(ship) = s.ship.filter(|_| s.in_view) {
            if w.arcs {
                out.jump = self.jump(t, ship);
            }
            if w.lamps {
                out.lamps = Some(ship.lamps).filter(|l| l.iter().any(|v| *v >= 3));
            }
            if w.scales && !ship.landed && self.going.is_none() {
                out.scales = Some(Scales { speed: ship.speed, most: known::of(&ship.class).map_or(0.0, |k| k.speeds[2]), heading: ship.heading, height: ship.height.filter(|h| *h < 30_000.0).or(ship.above_sea) });
            }
            let seen = seen(ship);
            let kind = Some(crate::ship::category(&ship.class, ship.ground));
            if w.holo {
                let c: Craft = crate::live::craft(ship, [None; 2], true);
                out.side.push(Gadget::Holo { kind, faces: c.faces, hull: c.hull, off: c.off });
            }
            match (w.far, seen) {
                (Far::Ring, Some(seen)) => out.side.push(Gadget::Halo { kind, seen }),
                (Far::Edge, Some(seen)) => out.edge = Some(seen),
                _ => {}
            }
            if w.bobble {
                out.side.push(Gadget::Bobble);
            }
        }
        if s.in_view && (s.gun && s.on_foot || s.ship.is_some_and(|v| v.guns)) && w.trigger {
            out.side.push(Gadget::Trigger { pull: s.pull, wall: s.wall, shots: s.shots });
        }
        if let Some(snap) = snap.filter(|n| s.on_foot && s.in_view && n.health.is_some_and(|h| h > 0.0)) {
            if w.noise {
                out.side.push(Gadget::Noise((self.loud * 20.0).round() / 20.0));
            }
            if w.heart && snap.heart > 20.0 {
                out.side.push(Gadget::Heart(snap.heart.round()));
            }
        }
        out
    }

    fn named(&mut self, t: f64, over: &str, name: String, under: String) {
        self.count += 1;
        self.title = Some((t, Title { number: self.count, over: over.to_owned(), name, under }));
    }

    fn places(&mut self, t: f64, s: &Sight) {
        let told = s.snap.filter(|n| !n.places.is_empty());
        if let Some(n) = told {
            let place = n.places.last().cloned().unwrap_or_default();
            if place != self.place {
                // The first place of all is where you were anyway.
                if !self.place.is_empty() {
                    let around = n.places.iter().rev().nth(1).cloned().unwrap_or_default();
                    let law = n.law.as_ref().map_or("no law holds here".to_owned(), |l| format!("law of {l}"));
                    self.named(t, &around, place.clone(), law);
                }
                self.place = place;
            }
        }
        // While the game does not say where you are, its own notices do in part.
        for h in s.heard.iter().filter(|h| told.is_none() && cards::fresh(h, s.now)) {
            match &h.news {
                News::At(short) => {
                    let place = crate::news::place(short);
                    if place != self.place {
                        self.named(t, "", place.clone(), String::new());
                        self.place = place;
                    }
                }
                News::Law(law) => {
                    let (name, under) = law.clone().map_or(("Ungoverned space".to_owned(), "nobody's law"), |l| (l, "its law holds here"));
                    self.named(t, "", name, under.to_owned());
                }
                _ => {}
            }
        }
    }

    fn jumps(&mut self, t: f64, s: &Sight) {
        let goes = s.ship.filter(|v| v.quantum == Quantum::Traveling as i32);
        match (goes, &mut self.going) {
            (Some(v), Some((of, to))) => {
                *of = of.max(v.eta.unwrap_or(0.0));
                if to.is_empty() {
                    to.clone_from(&v.destination);
                }
            }
            (Some(v), None) => self.going = Some((v.eta.unwrap_or(0.0), v.destination.clone())),
            (None, Some(_)) => {
                let (_, to) = self.going.take().unwrap_or_default();
                if s.ship.is_some() {
                    self.there = Some((t, to));
                }
            }
            _ => {}
        }
    }

    fn jump(&self, t: f64, v: &Ship) -> Option<Jump> {
        if let Some((of, to)) = &self.going {
            return Some(Jump::Go { left: v.eta, of: *of, to: to.clone() });
        }
        if let Some((since, to)) = self.there.as_ref().filter(|(since, _)| t - since < 2.5) {
            let _ = since;
            return Some(Jump::There(to.clone()));
        }
        let ready = v.quantum_ready();
        (ready || v.on_the_way().is_some()).then(|| Jump::Load { spool: v.spool, calibration: v.calibration, ready, to: v.destination.clone() })
    }

    fn blows(&mut self, t: f64, s: &Sight) {
        let mut felt = None;
        match s.ship {
            Some(v) => {
                if v.class != self.class || v.faces.len() != self.faces.len() || v.shields_off {
                    (self.class, self.faces, self.hull) = (v.class.clone(), v.faces.clone(), v.health);
                }
                let of = v.faces.len();
                for (n, (new, old)) in v.faces.iter().zip(&self.faces).enumerate() {
                    if *new < old - 0.02 && felt.is_none_or(|f: (Option<f32>, f32)| old - new > f.1) {
                        // The game's order: front, back, left, right.
                        let from = (of > 1).then(|| [0.0, 180.0, -90.0, 90.0][n % 4]);
                        felt = Some((from, old - new));
                    }
                }
                if let Some((new, old)) = v.health.zip(self.hull) {
                    if new < old - 0.005 && felt.is_none() {
                        // The hull is hit where the shield is gone already.
                        let gone = v.faces.iter().position(|f| *f < 0.02).filter(|_| of > 1).map(|n| [0.0, 180.0, -90.0, 90.0][n % 4]);
                        felt = Some((gone, (old - new) * 2.0 + 0.2));
                    }
                }
                (self.faces, self.hull) = (v.faces.clone(), v.health);
            }
            None => {
                self.class.clear();
                let health = s.snap.and_then(|n| n.health);
                if let Some((new, old)) = health.zip(self.health) {
                    if new < old - 0.01 && new > 0.0 {
                        felt = Some((None, (old - new) * 2.0));
                    }
                }
            }
        }
        self.health = s.snap.and_then(|n| n.health);
        if let Some((from, much)) = felt {
            self.count += 1;
            self.blow = Some((t, Blow { number: self.count, from, hard: (much * 2.5).clamp(0.25, 1.0) }));
        }
    }

    /// What the air does to your visor, and how loud you are.
    fn air(&mut self, secs: f32, s: &Sight) {
        let to = s.snap.and_then(|n| n.outside).filter(|_| s.on_foot).map_or(0.0, |o| if o < -10.0 { ((-10.0 - o) / 90.0).clamp(0.15, 1.0) } else if o > 55.0 { ((o - 55.0) / 120.0).clamp(0.15, 0.8) } else { 0.0 });
        if s.wiped {
            self.mist = 0.0;
        }
        // Half a minute until a wiped visor is as it was.
        self.mist = if to > self.mist { (self.mist + secs / 30.0).min(to) } else { (self.mist - secs / 6.0).max(to) };
        let mut loud = if s.on_foot { s.walk * if s.sprint { 0.75 } else { 0.4 } } else { 0.0 };
        if s.shots != self.shots {
            loud = 1.0;
        }
        self.shots = s.shots;
        self.loud = if loud > self.loud { loud } else { (self.loud - secs / 1.6).max(loud) };
    }

    /// Everything that comes up for a while goes now.
    pub fn clear(&mut self) {
        self.cards.clear();
        self.title = None;
    }
}

/// From how far others make out a craft, as it is running now.
pub fn seen(ship: &Ship) -> Option<Seen> {
    let k = known::of(&ship.class).filter(|k| k.electric > 0.0 || k.cross[0] > 0.0)?;
    let thrust = (ship.speed / k.speeds[0].max(1.0)).clamp(0.0, 1.0).max(ship.boost);
    let s = known::seen(k, ship.runs, ship.power != Some(false), (thrust * 10.0).round() / 10.0);
    Some(Seen { quiet: (s.quiet / 100.0).round() * 100.0, ..s })
}

/// "18 km", "850 m".
pub fn far(m: f32) -> String {
    match m {
        m if m >= 9_950.0 => format!("{:.0} km", m / 1000.0),
        m if m >= 1_000.0 => format!("{:.1} km", m / 1000.0),
        m => format!("{:.0} m", (m / 10.0).round() * 10.0),
    }
}

/// Whether you are alive, as far as the game says.
fn alive(s: &Sight) -> Option<bool> {
    s.snap.filter(|n| n.in_game).and_then(|n| n.health).map(|h| h > 0.0)
}

/// On your feet, with no seat under you.
fn stands(s: &Sight) -> bool {
    s.snap.is_some_and(|n| n.place != Place::Seat)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ship(faces: [f32; 4], hull: f32) -> Ship {
        Ship { class: "AEGS_Gladius".into(), faces: faces.to_vec(), health: Some(hull), runs: [true; 5], ..Ship::default() }
    }

    fn at<'a>(snap: &'a Snapshot, ship: Option<&'a Ship>) -> Sight<'a> {
        Sight { now: 1_000.0, snap: Some(snap), ship, in_view: true, on_foot: ship.is_none(), ..Sight::default() }
    }

    fn all() -> Wishes {
        Wishes { compass: true, spark: true, arcs: true, names: true, lamps: true, holo: true, bobble: true, far: Far::Ring, scales: true, mist: true, noise: true, heart: true, trigger: true, stays: 20.0, ..Wishes::default() }
    }

    #[test]
    fn a_blow_comes_from_the_face_it_struck() {
        let (mut e, n, w) = (Extras::default(), Snapshot { in_game: true, health: Some(1.0), ..Snapshot::default() }, all());
        assert!(e.step(0.0, at(&n, Some(&ship([1.0; 4], 1.0))), &w).blow.is_none(), "as it was when you sat down");
        let b = e.step(0.1, at(&n, Some(&ship([1.0, 1.0, 1.0, 0.7], 1.0))), &w).blow.unwrap();
        assert_eq!((b.from, b.number), (Some(90.0), 1));
        let b = e.step(0.2, at(&n, Some(&ship([1.0, 0.0, 1.0, 0.7], 1.0))), &w).blow.unwrap();
        assert_eq!((b.from, b.hard), (Some(180.0), 1.0));
        let b = e.step(0.3, at(&n, Some(&ship([1.0, 0.0, 1.0, 0.7], 0.8))), &w).blow.unwrap();
        assert_eq!(b.from, Some(180.0), "where the shield is gone");
        assert!(e.step(2.5, at(&n, Some(&ship([1.0, 0.0, 1.0, 0.7], 0.8))), &w).blow.is_none());
        // Shields switched off were not shot off.
        let off = Ship { shields_off: true, ..ship([0.0; 4], 0.8) };
        assert!(e.step(2.6, at(&n, Some(&off)), &w).blow.is_none());
        // On foot it comes from anywhere.
        e.step(3.0, at(&n, None), &w);
        let hurt = Snapshot { health: Some(0.6), ..n.clone() };
        assert_eq!(e.step(3.1, at(&hurt, None), &w).blow.unwrap().from, None);
    }

    #[test]
    fn a_new_place_is_named_once() {
        let mut e = Extras::default();
        let place = |names: &[&str], law: Option<&str>| Snapshot { places: names.iter().map(|n| n.to_string()).collect(), law: law.map(str::to_owned), ..Snapshot::default() };
        let (one, two) = (place(&["Stanton", "Crusader"], Some("Crusader Industries")), place(&["Stanton", "Crusader", "Orison"], None));
        assert!(e.step(0.0, at(&one, None), &all()).title.is_none(), "where you were when it began");
        let title = e.step(1.0, at(&two, None), &all()).title.unwrap();
        assert_eq!((title.over.as_str(), title.name.as_str(), title.under.as_str()), ("Crusader", "Orison", "no law holds here"));
        assert_eq!(e.step(3.0, at(&two, None), &all()).title.unwrap().number, title.number);
        assert!(e.step(9.0, at(&two, None), &all()).title.is_none());
        // With the place unknown, a notice says a part of it; an old one says nothing.
        let none = Snapshot::default();
        let told = |at: f64| [Heard { at, news: News::Law(None) }];
        assert!(e.step(10.0, Sight { heard: &told(100.0), ..at(&none, None) }, &all()).title.is_none());
        assert_eq!(e.step(11.0, Sight { heard: &told(995.0), ..at(&none, None) }, &all()).title.unwrap().name, "Ungoverned space");
    }

    #[test]
    fn a_jump_loads_goes_and_arrives() {
        let (mut e, n) = (Extras::default(), Snapshot::default());
        let mut v = Ship { master: 1, spool: 0.5, quantum: Quantum::Aligning as i32, destination: "Orison".into(), ..ship([1.0; 4], 1.0) };
        assert!(matches!(e.step(0.0, at(&n, Some(&v)), &all()).jump, Some(Jump::Load { ready: false, .. })));
        (v.spool, v.calibration) = (1.0, 1.0);
        assert!(matches!(e.step(1.0, at(&n, Some(&v)), &all()).jump, Some(Jump::Load { ready: true, .. })));
        (v.quantum, v.eta) = (Quantum::Traveling as i32, Some(42.0));
        e.step(2.0, at(&n, Some(&v)), &all());
        v.eta = Some(10.0);
        assert_eq!(e.step(34.0, at(&n, Some(&v)), &all()).jump, Some(Jump::Go { left: Some(10.0), of: 42.0, to: "Orison".into() }));
        (v.quantum, v.eta) = (Quantum::Idle as i32, None);
        assert_eq!(e.step(44.0, at(&n, Some(&v)), &all()).jump, Some(Jump::There("Orison".into())));
        assert!(e.step(47.0, at(&n, Some(&v)), &all()).jump.is_none());
    }

    #[test]
    fn frost_grows_and_a_wipe_clears_it() {
        let (mut e, n) = (Extras::default(), Snapshot { outside: Some(-80.0), ..Snapshot::default() });
        (0..200).for_each(|i| { e.step(f64::from(i) * 0.2, at(&n, None), &all()); });
        let (hot, much) = e.step(40.1, at(&n, None), &all()).mist.unwrap();
        assert!(!hot && much > 0.6, "{much}");
        assert!(e.step(40.2, Sight { wiped: true, ..at(&n, None) }, &all()).mist.is_none());
        assert!(e.step(40.3, Sight { helmet: Some(false), ..at(&n, None) }, &all()).mist.is_none());
    }

    #[test]
    fn nothing_switched_on_shows_nothing() {
        let (mut e, n) = (Extras::default(), Snapshot { in_game: true, health: Some(1.0), heart: 70.0, outside: Some(-90.0), ..Snapshot::default() });
        let hurt = Ship { lamps: [5; 10], ..ship([0.2; 4], 0.5) };
        for i in 0..100 {
            let s = e.step(f64::from(i), Sight { gun: true, pull: 1.0, shots: i, ..at(&n, (i % 2 == 0).then_some(&hurt)) }, &Wishes::default());
            assert_eq!(s, Scene::default());
        }
    }
}
