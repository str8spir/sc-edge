//! A few short words when they matter, spoken by a voice that was recorded beforehand: nothing is made up while
//! you play. One at a time, the most urgent first, and none said again until it has stopped being true.

use crate::landing::Approach;
use crate::snapshot::{Place, Snapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Say {
    PullUp,
    SinkRate,
    Missile,
    ShieldsDown,
    Hull,
    NoAir,
    Oxygen,
    Gear,
    Doors,
    ShieldsOff,
    Decoys,
    Fuel10,
    Fuel20,
    Quantum10,
    Quantum20,
    Ready,
    TenSeconds,
    Objective,
    Minutes,
    Crime,
    AllSet,
    At100,
    At50,
    At20,
    At10,
    Down,
    Hello,
}

/// Every line: its name in the voice files, and its words.
pub const LINES: [(Say, &str, &str); 27] = [
    // These two come with a sound of their own and are said by the main loop, over anything else.
    (Say::PullUp, "pull-up", "Pull up! Pull up!"),
    (Say::SinkRate, "sink-rate", "Sinking too fast."),
    (Say::Missile, "missile", "Missile incoming."),
    (Say::ShieldsDown, "shields-down", "Shields are down."),
    (Say::Hull, "hull", "The hull is failing."),
    (Say::NoAir, "no-air", "Helmet is off. No air here."),
    (Say::Oxygen, "oxygen", "Oxygen is low."),
    (Say::Gear, "gear", "The gear is still up."),
    (Say::Doors, "doors", "A door is still open."),
    (Say::ShieldsOff, "shields-off", "Shields are switched off."),
    (Say::Decoys, "decoys", "No decoys left."),
    (Say::Fuel10, "fuel-10", "Fuel at ten percent."),
    (Say::Fuel20, "fuel-20", "Fuel at twenty percent."),
    (Say::Quantum10, "quantum-10", "Quantum fuel at ten percent."),
    (Say::Quantum20, "quantum-20", "Quantum fuel at twenty percent."),
    (Say::Ready, "ready", "Quantum drive ready."),
    (Say::TenSeconds, "ten-seconds", "Ten seconds to arrival."),
    (Say::Objective, "objective", "New objective."),
    (Say::Minutes, "minutes", "Ten minutes left on the contract."),
    (Say::Crime, "crime", "You have a crime stat."),
    (Say::AllSet, "all-set", "We are good to go."),
    (Say::At100, "at-100", "One hundred."),
    (Say::At50, "at-50", "Fifty."),
    (Say::At20, "at-20", "Twenty."),
    (Say::At10, "at-10", "Ten."),
    (Say::Down, "down", "Touchdown."),
    (Say::Hello, "hello", "Co-pilot here. Ready when you are."),
];

/// Said at once, over anything else.
const URGENT: [Say; 4] = [Say::Missile, Say::ShieldsDown, Say::Hull, Say::NoAir];
const HEIGHTS: [(f32, Say); 4] = [(100.0, Say::At100), (50.0, Say::At50), (20.0, Say::At20), (10.0, Say::At10)];
/// Quiet between two lines, and how long a line waits for its turn before it is old news.
const GAP: f64 = 1.2;
const OLD: f64 = 4.0;

/// What is known now beside the game's frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Known {
    pub approach: Option<Approach>,
    pub helmet: Option<bool>,
    /// At the controls of the ship in the frame.
    pub flying: bool,
    pub objective: bool,
    pub minutes: bool,
    /// The take-off list is all ticked.
    pub all_set: bool,
}

#[derive(Default)]
pub struct Copilot {
    /// What is true now and since when, and whether it was said.
    on: Vec<(Say, f64, bool)>,
    waiting: Vec<(Say, f64)>,
    busy_until: f64,
    height: Option<f32>,
    was: Option<Snapshot>,
    all_set: bool,
}

impl Copilot {
    /// Which line to speak now. `long` tells how many seconds a line takes; `heights` whether they are wanted.
    pub fn step(&mut self, t: f64, s: Option<&Snapshot>, k: Known, heights: bool, long: impl Fn(Say) -> f64) -> Option<Say> {
        let Some(s) = s.filter(|s| s.in_game && !s.menu) else {
            *self = Copilot { busy_until: self.busy_until, ..Copilot::default() };
            return None;
        };
        let ship = s.ship.as_ref().filter(|_| k.flying && s.place == Place::Seat);
        let was = self.was.replace(s.clone());
        let before = was.as_ref().and_then(|w| w.ship.as_ref()).filter(|b| ship.is_some_and(|s| s.name == b.name && s.class == b.class));
        // What holds for a while: said once it has stood a moment, and again only after it was over.
        let fight = ship.filter(|v| !v.landed && v.nav() != Some(true) && !v.ground);
        let shields = fight.filter(|v| !crate::ship::unshielded(&v.class));
        let states = [
            (Say::Missile, ship.is_some_and(|v| v.missile), 0.0),
            (Say::ShieldsDown, shields.is_some_and(|v| !v.shields_off && v.shields.is_some_and(|l| l < 0.03)), 0.2),
            (Say::Hull, ship.is_some_and(|v| v.health.is_some_and(|h| h > 0.0 && h < 0.25)), 0.2),
            (Say::NoAir, s.place != Place::Seat && s.breathable == Some(false) && k.helmet == Some(false), 2.0),
            (Say::Oxygen, s.place != Place::Seat && s.oxygen.is_some_and(|o| o > 0.0 && o < 0.25), 0.5),
            (Say::Gear, k.approach.is_some_and(|a| a.gear_up && a.height < 60.0), 0.5),
            (Say::Doors, ship.is_some_and(|v| !v.landed && v.doors == Some(true) && k.approach.is_none()), 6.0),
            (Say::ShieldsOff, shields.is_some_and(|v| v.shields_off && !v.engines_off && v.speed > 30.0), 8.0),
            (Say::Fuel10, ship.is_some_and(|v| v.hydrogen.is_some_and(|h| h > 0.0 && h < 0.10)), 1.0),
            (Say::Fuel20, ship.is_some_and(|v| v.hydrogen.is_some_and(|h| (0.10..0.20).contains(&h))), 1.0),
            (Say::Quantum10, ship.is_some_and(|v| v.quantum_fuel.is_some_and(|q| q < 0.10)), 1.0),
            (Say::Quantum20, ship.is_some_and(|v| v.quantum_fuel.is_some_and(|q| (0.10..0.20).contains(&q))), 1.0),
            (Say::Ready, ship.is_some_and(|v| v.quantum_ready()), 0.3),
        ];
        // The first look says how things are already; only what changes from there is news.
        let first = was.is_none();
        for (say, now, after) in states {
            match self.on.iter().position(|o| o.0 == say) {
                Some(i) if !now => _ = self.on.swap_remove(i),
                Some(i) if !self.on[i].2 && t - self.on[i].1 >= after => {
                    self.on[i].2 = true;
                    self.waiting.push((say, t));
                }
                None if now => self.on.push((say, t, first && say != Say::Missile)),
                _ => {}
            }
        }
        let mut news = |say: Say, yes: bool| {
            if yes {
                self.waiting.push((say, t));
            }
        };
        if let (Some(v), Some(b)) = (ship, before) {
            news(Say::Down, !b.landed && v.landed && heights);
            news(Say::Decoys, b.decoys.is_some_and(|d| d > 0) && v.decoys == Some(0));
            news(Say::TenSeconds, b.eta.is_some_and(|e| e > 10.0) && v.eta.is_some_and(|e| e <= 10.0 && e > 5.0));
        }
        news(Say::Crime, was.as_ref().is_some_and(|w| w.crime == 0) && s.crime > 0);
        news(Say::Objective, k.objective);
        news(Say::Minutes, k.minutes);
        news(Say::AllSet, k.all_set && !self.all_set);
        self.all_set = k.all_set;
        let height = k.approach.filter(|a| a.every().is_some()).map(|a| a.height);
        if let (Some(old), Some(new)) = (self.height, height) {
            // Falling past two at once, only the lower one is still worth a word.
            if let Some((_, say)) = HEIGHTS.into_iter().rev().find(|(h, _)| heights && old >= *h && new < *h) {
                self.waiting.retain(|w| !HEIGHTS.iter().any(|h| h.1 == w.0));
                self.waiting.push((say, t));
            }
        }
        self.height = height.or(self.height.filter(|_| k.approach.is_some()));
        // On the ground no height is news any more.
        let down = self.waiting.iter().any(|w| w.0 == Say::Down);
        self.waiting.retain(|w| t - w.1 < OLD && !(down && HEIGHTS.iter().any(|h| h.1 == w.0)));
        // The order of the list is the order of urgency.
        let at = |say: Say| LINES.iter().position(|l| l.0 == say).unwrap_or(LINES.len());
        let (n, &(say, _)) = self.waiting.iter().enumerate().min_by_key(|(_, w)| at(w.0))?;
        if t < self.busy_until && !(URGENT.contains(&say)) {
            return None;
        }
        self.waiting.remove(n);
        self.busy_until = t + long(say) + GAP;
        Some(say)
    }
}

/// The voices to choose from, each a file with every line, by the name in the settings.
pub const VOICES: [(&str, &[u8]); 4] = [
    ("Sarah", include_bytes!("../voices/sarah.bin")),
    ("Emma", include_bytes!("../voices/emma.bin")),
    ("George", include_bytes!("../voices/george.bin")),
    ("Michael", include_bytes!("../voices/michael.bin")),
];

/// One line of a voice as Opus frames of 20 ms. The file: for every line of `LINES` two bytes with the number of
/// frames, then each frame with two bytes for its length before it.
fn frames(file: &[u8], say: Say) -> Vec<&[u8]> {
    let mut left = file;
    let mut take = |n: usize| -> &[u8] {
        let (a, b) = left.split_at(n.min(left.len()));
        left = b;
        a
    };
    for (line, ..) in LINES {
        let count = two(take(2));
        let mut all = Vec::with_capacity(count);
        for _ in 0..count {
            let long = two(take(2));
            all.push(take(long));
        }
        if line == say {
            return all;
        }
    }
    Vec::new()
}

fn two(b: &[u8]) -> usize {
    b.first_chunk().map_or(0, |b| usize::from(u16::from_le_bytes(*b)))
}

pub const RATE: usize = 48_000;
const FRAME: usize = RATE / 50;

/// How long a line takes, in seconds.
pub fn long(voice: &str, say: Say) -> f64 {
    frames(file(voice), say).len() as f64 * 0.02
}

fn file(voice: &str) -> &'static [u8] {
    VOICES.iter().find(|v| v.0 == voice).unwrap_or(&VOICES[0]).1
}

/// The line as plain samples, one channel at `RATE`, as loud as wanted (0 to 1).
pub fn sound(voice: &str, say: Say, loud: f32) -> Vec<i16> {
    use unsafe_libopus as opus;
    let mut error = 0;
    // SAFETY: made here, used only here, and given back below.
    let at = unsafe { opus::opus_decoder_create(RATE as i32, 1, &mut error) };
    if error != opus::OPUS_OK || at.is_null() {
        return Vec::new();
    }
    let mut pcm = Vec::new();
    for frame in frames(file(voice), say) {
        let from = pcm.len();
        pcm.resize(from + FRAME, 0i16);
        // SAFETY: the frame's own length in, and room for all it can give.
        let got = unsafe { opus::opus_decode(at, frame.as_ptr(), frame.len() as i32, pcm[from..].as_mut_ptr(), FRAME as i32, 0) };
        if got != FRAME as i32 {
            pcm[from..].fill(0);
        }
    }
    // SAFETY: as above.
    unsafe { opus::opus_decoder_destroy(at) };
    let loud = loud.clamp(0.0, 1.0);
    pcm.iter().map(|&s| (f32::from(s) * loud) as i16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{Quantum, Ship};

    fn seat(ship: Ship) -> Snapshot {
        Snapshot { in_game: true, place: Place::Seat, breathable: Some(false), oxygen: Some(1.0), ship: Some(Ship { class: "AEGS_Gladius".into(), name: "Gladius".into(), ..ship }), ..Snapshot::default() }
    }

    fn well() -> Ship {
        Ship { shields: Some(1.0), health: Some(1.0), hydrogen: Some(0.8), decoys: Some(20), master: 2, speed: 150.0, ..Ship::default() }
    }

    const FLYING: Known = Known { approach: None, helmet: Some(true), flying: true, objective: false, minutes: false, all_set: false };

    /// What is said while this holds for `secs` seconds from `from` on.
    fn hold(c: &mut Copilot, from: f64, secs: f64, s: &Snapshot, k: Known) -> Vec<Say> {
        (0..(secs * 20.0) as usize).filter_map(|n| c.step(from + n as f64 * 0.05, Some(s), k, true, |_| 1.0)).collect()
    }

    #[test]
    fn each_thing_once_until_it_is_over() {
        let mut c = Copilot::default();
        assert_eq!(hold(&mut c, 0.0, 5.0, &seat(well()), FLYING), []);
        let bare = seat(Ship { shields: Some(0.0), ..well() });
        assert_eq!(hold(&mut c, 5.0, 60.0, &bare, FLYING), [Say::ShieldsDown]);
        assert_eq!(hold(&mut c, 70.0, 5.0, &seat(well()), FLYING), []);
        assert_eq!(hold(&mut c, 80.0, 5.0, &bare, FLYING), [Say::ShieldsDown]);
        // Travelling, shields are down by nature.
        let mut c = Copilot::default();
        hold(&mut c, 0.0, 1.0, &seat(well()), FLYING);
        assert_eq!(hold(&mut c, 1.0, 9.0, &seat(Ship { master: 1, shields: Some(0.0), ..well() }), FLYING), []);
    }

    #[test]
    fn how_things_are_when_you_sit_down_is_no_news() {
        let s = seat(Ship { hydrogen: Some(0.15), decoys: Some(0), doors: Some(true), landed: true, ..well() });
        assert_eq!(hold(&mut Copilot::default(), 0.0, 10.0, &s, FLYING), []);
        // Nor is anything a passenger's or a menu's business.
        let mut c = Copilot::default();
        hold(&mut c, 0.0, 1.0, &seat(well()), FLYING);
        assert_eq!(hold(&mut c, 1.0, 5.0, &seat(Ship { missile: true, ..well() }), Known { flying: false, ..FLYING }), []);
        assert_eq!(c.step(9.0, None, FLYING, true, |_| 1.0), None);
    }

    #[test]
    fn the_urgent_goes_first_and_cuts_in() {
        let mut c = Copilot::default();
        hold(&mut c, 0.0, 1.0, &seat(well()), FLYING);
        let low = Ship { hydrogen: Some(0.19), decoys: Some(0), ..well() };
        assert_eq!(c.step(1.0, Some(&seat(low.clone())), FLYING, true, |_| 3.0), Some(Say::Decoys));
        // Mid-sentence.
        assert_eq!(c.step(1.5, Some(&seat(Ship { missile: true, ..low.clone() })), FLYING, true, |_| 1.0), None, "seen first");
        assert_eq!(c.step(1.55, Some(&seat(Ship { missile: true, ..low.clone() })), FLYING, true, |_| 1.0), Some(Say::Missile));
        // The fuel waits its turn, and is dropped once it is old.
        let rest = hold(&mut c, 1.6, 10.0, &seat(Ship { missile: true, ..low }), FLYING);
        assert_eq!(rest, [Say::Fuel20]);
    }

    #[test]
    fn heights_on_the_way_down_and_the_touch() {
        let mut c = Copilot::default();
        let ship = |landed| seat(Ship { landed, speed: 8.0, ..well() });
        let mut said = Vec::new();
        for n in 0..600 {
            let t = f64::from(n) * 0.05;
            let height = 140.0 - 5.0 * t as f32;
            let k = Known { approach: (height > 0.0).then_some(Approach { height, sink: 5.0, gear_up: false }), ..FLYING };
            said.extend(c.step(t, Some(&ship(height <= 0.0)), k, true, |_| 0.8));
        }
        assert_eq!(said, [Say::At100, Say::At50, Say::At20, Say::At10, Say::Down]);
        // Fast down, with words that take long: no height after the touch.
        let mut c = Copilot::default();
        let mut said = Vec::new();
        for n in 0..400 {
            let t = f64::from(n) * 0.05;
            let height = 60.0 - 15.0 * t as f32;
            let k = Known { approach: (height > 0.0).then_some(Approach { height, sink: 15.0, gear_up: false }), ..FLYING };
            said.extend(c.step(t, Some(&ship(height <= 0.0)), k, true, |_| 2.6));
        }
        assert_eq!(said, [Say::At50, Say::Down]);
        // Without the heights only a gear left up is said.
        let mut c = Copilot::default();
        let mut said = Vec::new();
        for n in 0..400 {
            let t = f64::from(n) * 0.05;
            let k = Known { approach: Some(Approach { height: 100.0 - 5.0 * t as f32, sink: 5.0, gear_up: true }), ..FLYING };
            said.extend(c.step(t, Some(&ship(false)), k, false, |_| 0.8));
        }
        assert_eq!(said, [Say::Gear]);
    }

    #[test]
    fn a_jump_and_a_contract() {
        let mut c = Copilot::default();
        let nav = |ship: Ship| seat(Ship { master: 1, ..ship });
        hold(&mut c, 0.0, 1.0, &nav(well()), FLYING);
        let ready = nav(Ship { spool: 1.0, calibration: 1.0, quantum: Quantum::Aligning as i32, ..well() });
        assert_eq!(hold(&mut c, 1.0, 20.0, &ready, FLYING), [Say::Ready]);
        let going = |eta| nav(Ship { eta: Some(eta), quantum: Quantum::Traveling as i32, ..well() });
        assert_eq!(hold(&mut c, 30.0, 1.0, &going(10.4), FLYING), []);
        assert_eq!(hold(&mut c, 31.0, 3.0, &going(9.9), FLYING), [Say::TenSeconds]);
        assert_eq!(c.step(40.0, Some(&going(4.0)), Known { objective: true, ..FLYING }, true, |_| 1.0), Some(Say::Objective));
    }

    #[test]
    fn every_voice_has_every_line() {
        for (voice, file) in VOICES {
            let mut whole = 0;
            for (say, name, _) in LINES {
                let pcm = sound(voice, say, 1.0);
                whole += 2 + frames(file, say).iter().map(|f| f.len() + 2).sum::<usize>();
                assert!((RATE / 5..RATE * 3).contains(&pcm.len()), "{voice} {name}: {} samples", pcm.len());
                let loud = (pcm.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / pcm.len() as f64).sqrt();
                assert!((1200.0..9000.0).contains(&loud), "{voice} {name}: {loud}");
            }
            assert_eq!(whole, file.len(), "{voice}");
        }
        assert!(sound("nobody", Say::Hello, 0.5).len() > RATE / 2);
    }
}
