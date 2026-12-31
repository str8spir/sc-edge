//! What the HUD shows for a moment only: a ship's systems as you take its seat, and how much a hit cost you.

use crate::buttons::bit;
use crate::hud::{Chip, Panel};
use crate::snapshot::{Ship, Snapshot};

/// The systems of a ship whose seat you just took.
#[derive(Clone, Debug, PartialEq)]
pub struct Boot {
    /// Another one each time: the HUD starts up when it changes.
    pub number: u32,
    pub lines: Vec<Check>,
}

/// One line of it: what, how it stands, and whether that is as it should be.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub what: &'static str,
    pub how: String,
    pub good: Option<bool>,
}

/// Out of the seat for less than this, the ship is taken to be running still.
const AWAY: f64 = 20.0;
/// How long the lines are kept up to date.
const FRESH: f64 = 3.0;

#[derive(Default)]
pub struct Seat {
    began: bool,
    sitting: bool,
    left: Option<(f64, String)>,
    number: u32,
    since: f64,
}

impl Seat {
    /// Whether you were at the controls last time: a screen opened from there is no getting up.
    pub fn sitting(&self) -> bool {
        self.sitting
    }

    /// `sitting`: at a ship's controls; what is known of the ship may come a little later.
    pub fn step(&mut self, t: f64, sitting: bool, ship: Option<&Ship>) -> Option<Boot> {
        let name = || ship.map(|s| s.name.clone()).unwrap_or_default();
        if sitting && !self.sitting {
            let again = self.left.as_ref().is_some_and(|(at, was)| t - at < AWAY && (ship.is_none() || *was == name()));
            // Started with you already in the seat, the app has nothing to show off.
            if self.began && !again {
                (self.number, self.since) = (self.number + 1, t);
            }
        }
        if sitting && ship.is_some() {
            self.left = Some((t, name()));
        } else if sitting {
            self.left = self.left.take().map(|(_, n)| (t, n));
        }
        (self.began, self.sitting) = (true, sitting);
        (sitting && self.number > 0 && t - self.since < FRESH).then(|| Boot { number: self.number, lines: ship.map_or_else(Vec::new, checks) })
    }
}

/// Six at most, in the order you would look for them.
fn checks(s: &Ship) -> Vec<Check> {
    let switch = |what, off: bool| Check { what, how: if off { "off" } else { "on" }.into(), good: Some(!off).filter(|on| *on) };
    let much = |what, v: f32, low: f32| Check { what, how: format!("{}%", (v * 100.0).round()), good: Some(v > low) };
    let mut all = vec![switch("Engines", s.engines_off)];
    if s.shields.is_some() && !crate::ship::unshielded(&s.class) {
        all.push(switch("Shields", s.shields_off));
    }
    if !s.weapons.is_empty() {
        all.push(switch("Guns", s.weapons_off));
    }
    all.extend(s.health.map(|v| much("Hull", v, 0.6)));
    // Both tanks on one line: hydrogen to fly with, and the quantum drive's own.
    all.extend(match (s.hydrogen, s.quantum_fuel) {
        (Some(h), Some(q)) => Some(Check { what: "Fuel", how: format!("{}%, quantum {}%", (h * 100.0).round(), (q * 100.0).round()), good: Some(h.min(q) > 0.25) }),
        (h, q) => h.or(q).map(|v| much("Fuel", v, 0.25)),
    });
    all.extend(s.decoys.map(|n| Check { what: "Decoys", how: n.to_string(), good: Some(n > 0) }));
    all
}

/// How long the bar stays up after the last loss.
const SHOWN: f64 = 2.8;
/// Less than this in one go is no hit, but it adds up.
const HIT: f32 = 0.015;

/// Bars that come up when something hits you: shields and hull in a ship, your health on foot.
#[derive(Default)]
pub struct Hurt {
    whose: String,
    bars: [Bar; 3],
}

#[derive(Default)]
struct Bar {
    was: Option<f32>,
    until: f64,
    /// What there was before the first of these losses.
    from: f32,
}

const BARS: [&str; 3] = ["Shields", "Hull", "Health"];

impl Hurt {
    /// What to show now, and what there was before, in percent.
    pub fn step(&mut self, t: f64, s: Option<&Snapshot>, on_foot: bool) -> Vec<(&'static str, u8, u8)> {
        let ship = s.and_then(|s| s.ship.as_ref()).filter(|_| !on_foot);
        let whose = ship.map_or_else(String::new, |s| s.name.clone());
        if whose != self.whose {
            // Another ship's values say nothing about this one's.
            (self.whose, self.bars) = (whose, Default::default());
        }
        // Shields that are switched off, or down for a jump, were not shot off.
        let shields = ship.filter(|s| !s.shields_off && s.nav() != Some(true) && !s.spooling && !crate::ship::unshielded(&s.class)).and_then(|s| s.shields);
        let now = [shields, ship.and_then(|s| s.health), s.filter(|_| on_foot).and_then(|s| s.health)];
        let mut all = Vec::new();
        for ((bar, v), name) in self.bars.iter_mut().zip(now).zip(BARS) {
            let Some(v) = v else {
                *bar = Bar::default();
                continue;
            };
            match bar.was {
                Some(was) if was - v >= HIT => {
                    if t >= bar.until {
                        bar.from = was;
                    }
                    (bar.was, bar.until) = (Some(v), t + SHOWN);
                }
                Some(was) if v <= was => {}
                _ => bar.was = Some(v),
            }
            if t < bar.until {
                let whole = |v: f32| (v * 100.0).round() as u8;
                all.push((name, whole(v), whole(bar.from.max(v))));
            }
        }
        all
    }
}

/// Plays a missile, three hits and a ship's start on whatever HUD is up, for trying them without the game; `t` is the
/// time since it began. Nothing left to show: false.
pub fn show(t: f64, p: &mut Panel) -> bool {
    let chip = |how: &str, id: &str, n: u32| Chip { id: id.into(), ..Chip::new(bit("square"), how, &format!("{id}: {n}")) };
    match t {
        t if (0.4..5.0).contains(&t) => {
            let decoys = 24 - u32::from(t > 2.0) - u32::from(t > 3.0);
            (p.pops, p.steps, p.alarm) = (vec![chip("", "decoy", decoys), chip("hold", "noise", 4)], None, true);
            (p.glow, p.beat) = (Some((bit("square"), [255, 70, 70])), t.fract() < 0.5);
        }
        t if (6.4..11.0).contains(&t) => {
            p.pops.clear();
            p.bars = vec![("Shields", if t < 7.4 { 62 } else if t < 8.4 { 26 } else { 0 }, 100)];
            if t >= 8.4 {
                p.bars.push(("Hull", 78, 100));
            }
        }
        t if (12.0..15.0).contains(&t) => {
            let on = |what| Check { what, how: "on".into(), good: Some(true) };
            let much = |what, how: &str, good| Check { what, how: how.into(), good };
            p.boot = Some(Boot { number: u32::MAX, lines: vec![on("Engines"), on("Shields"), much("Guns", "off", None), much("Hull", "78%", Some(true)), much("Fuel", "20%", Some(false)), much("Decoys", "22", Some(true))] });
        }
        _ => {}
    }
    t < 15.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ship(name: &str) -> Ship {
        Ship { name: name.into(), class: "AEGS_Gladius".into(), shields: Some(1.0), health: Some(1.0), hydrogen: Some(0.5), decoys: Some(24), engines_off: true, master: 2, ..Ship::default() }
    }

    fn game(ship: Ship) -> Snapshot {
        Snapshot { in_game: true, health: Some(1.0), ship: Some(ship), ..Snapshot::default() }
    }

    #[test]
    fn a_seat_taken_starts_the_hud_once() {
        let (mut s, one, other) = (Seat::default(), ship("A"), ship("B"));
        assert!(s.step(0.0, true, Some(&one)).is_none(), "started in the seat");
        assert!(s.step(10.0, false, None).is_none());
        assert!(s.step(12.0, true, Some(&one)).is_none(), "only stood up for a moment");
        s.step(20.0, false, None);
        // The ship's own data comes a little after the seat.
        let first = s.step(60.0, true, None).unwrap();
        assert!(first.lines.is_empty());
        let same = s.step(60.4, true, Some(&one)).unwrap();
        assert_eq!((first.number, same.lines[0].how.as_str(), same.lines[0].good), (same.number, "off", None));
        assert!(same.lines.iter().any(|l| l.what == "Fuel" && l.how == "50%" && l.good == Some(true)));
        assert!(same.lines.len() <= 6 && s.step(63.5, true, Some(&one)).is_none());
        s.step(64.0, false, None);
        assert_ne!(s.step(66.0, true, Some(&other)).unwrap().number, first.number, "another ship starts up at once");
    }

    #[test]
    fn a_hit_brings_the_bar_and_a_switch_does_not() {
        let mut h = Hurt::default();
        let hit = |s: f32, hull: f32| game(Ship { shields: Some(s), health: Some(hull), ..ship("A") });
        assert!(h.step(0.0, Some(&hit(1.0, 1.0)), false).is_empty());
        assert_eq!(h.step(1.0, Some(&hit(0.62, 1.0)), false), [("Shields", 62, 100)]);
        assert_eq!(h.step(2.0, Some(&hit(0.0, 0.78)), false), [("Shields", 0, 100), ("Hull", 78, 100)]);
        assert!(h.step(5.0, Some(&hit(0.4, 0.78)), false).is_empty(), "coming back is no hit");
        // Many small ones add up.
        assert!(h.step(5.1, Some(&hit(0.39, 0.78)), false).is_empty());
        assert_eq!(h.step(5.2, Some(&hit(0.38, 0.78)), false), [("Shields", 38, 40)]);
        // The jump drive takes the shields down, and so does the switch.
        let nav = |off: bool| game(Ship { shields: Some(0.0), shields_off: off, master: if off { 2 } else { 1 }, ..ship("A") });
        let mut h = Hurt::default();
        h.step(0.0, Some(&hit(1.0, 1.0)), false);
        assert!(h.step(1.0, Some(&nav(false)), false).is_empty() && h.step(2.0, Some(&nav(true)), false).is_empty());
        // Another ship with less is no hit either.
        assert!(h.step(3.0, Some(&game(Ship { shields: Some(0.2), ..ship("B") })), false).is_empty());
        let foot = |v: f32| Snapshot { health: Some(v), ..game(ship("A")) };
        h.step(4.0, Some(&foot(1.0)), true);
        assert_eq!(h.step(4.1, Some(&foot(0.7)), true), [("Health", 70, 100)]);
    }

    #[test]
    fn the_show_has_all_three_and_ends() {
        let (mut missile, mut hits, mut seat, mut n) = (0, 0, 0, 0);
        while { let mut p = Panel::default(); let on = show(f64::from(n) * 0.1, &mut p); missile += u32::from(p.alarm && p.pops.len() == 2); hits += p.bars.len(); seat += u32::from(p.boot.is_some()); on } {
            n += 1;
        }
        assert!(missile > 40 && hits > 60 && seat > 25 && n == 150, "{missile} {hits} {seat} {n}");
    }
}
