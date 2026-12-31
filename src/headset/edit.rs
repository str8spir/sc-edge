//! Setting the visor up while you look at it: the pad has it to itself then. One thing at a time is chosen, first the
//! visor as a whole, then each part of it, and the sticks move it.

use super::visor::{Set, Spot, SPOTS, WARNINGS};
use crate::buttons::bit;
use crate::draw::visor::{With, LINES};
use crate::pad::Input;

/// What comes before the parts.
const WHOLE: usize = 0;
const SHAPE: usize = 1;
const MIDDLE: usize = 2;
const LINE: usize = 3;
const HEADS: [&str; 4] = ["The whole visor", "Its shape", "Nearer the middle", "Lines along the rim"];
pub const ALL: usize = HEADS.len() + SPOTS.len();

/// So long without a press and it closes by itself: you went back to playing.
const LEFT_ALONE: f32 = 90.0;

pub struct Edit {
    was: Set,
    pub now: Set,
    pub at: usize,
    held: u32,
    /// Something was moved and not yet saved.
    fresh: bool,
    idle: f32,
}

/// What came of a turn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    /// The sticks are at rest after a change: it can be saved.
    pub save: bool,
    pub done: bool,
    /// A button did something: a tick in your hands.
    pub tick: bool,
}

/// -1 to 1, slow near the middle, and nothing while your thumb only rests there.
fn stick(v: u8) -> f32 {
    let v = (f32::from(v) - 127.5) / 127.5;
    v.signum() * ((v.abs() - 0.18) / 0.82).clamp(0.0, 1.0).powf(1.7)
}

impl Edit {
    /// Buttons still held from opening it count only once let go and pressed again.
    pub fn new(set: Set) -> Edit {
        Edit { was: set, now: set, at: WHOLE, held: u32::MAX, fresh: false, idle: 0.0 }
    }

    pub fn spot(&self) -> Option<usize> {
        self.at.checked_sub(HEADS.len())
    }

    pub fn step(&mut self, secs: f32, input: &Input) -> Turn {
        let new = input.buttons & !self.held;
        self.held = input.buttons;
        let hit = |names: &[&str]| names.iter().any(|n| new & bit(n) != 0);
        let [lx, ly, rx, ry] = input.sticks.map(stick);
        let (ly, ry) = (-ly, -ry);
        let pull = input.pull.map(|v| ((f32::from(v) - 20.0) / 235.0).max(0.0));
        let moved = [lx, ly, rx, ry, pull[0], pull[1]].iter().any(|v| *v != 0.0);
        self.idle = if moved || new != 0 { 0.0 } else { self.idle + secs };
        let mut turn = Turn::default();
        if hit(&["circle"]) {
            // As it was before.
            let changed = self.now != self.was;
            self.now = self.was;
            return Turn { save: changed, done: true, tick: true };
        }
        if hit(&["cross"]) || self.idle > LEFT_ALONE {
            return Turn { save: std::mem::take(&mut self.fresh), done: true, tick: hit(&["cross"]) };
        }
        for (names, by) in [(["right", "r1"], 1), (["left", "l1"], ALL - 1)] {
            if hit(&names) {
                self.at = (self.at + by) % ALL;
                turn.tick = true;
            }
        }
        let before = self.now;
        let (s, d) = (&mut self.now, Set::default());
        match self.at {
            WHOLE => {
                s.side += lx * 12.0 * secs;
                s.up += ly * 12.0 * secs;
                s.size *= 1.0 + ry * 0.6 * secs;
                s.far *= 1.0 + (pull[1] - pull[0]) * 0.7 * secs;
                if hit(&["triangle"]) {
                    (s.side, s.up, s.size, s.far) = (d.side, d.up, d.size, d.far);
                }
            }
            SHAPE => {
                s.wide += lx * 25.0 * secs;
                s.tall += ly * 25.0 * secs;
                s.curve += ry * 0.5 * secs;
                if hit(&["triangle"]) {
                    (s.wide, s.tall, s.curve) = (d.wide, d.tall, d.curve);
                }
            }
            MIDDLE => {
                // Pushed out, they go out.
                s.near[0] -= lx * 0.35 * secs;
                s.near[1] -= ly * 0.35 * secs;
                if hit(&["triangle"]) {
                    s.near = d.near;
                }
            }
            LINE => {
                let n = LINES.iter().position(|l| l.1 == s.lines).unwrap_or(0);
                if hit(&["down"]) {
                    s.lines = LINES[(n + 1) % LINES.len()].1;
                }
                if hit(&["up"]) {
                    s.lines = LINES[(n + LINES.len() - 1) % LINES.len()].1;
                }
                if hit(&["square"]) {
                    s.rim = !s.rim;
                }
                if hit(&["triangle"]) {
                    (s.lines, s.rim) = (d.lines, d.rim);
                }
            }
            n => {
                let spot = &mut s.spots[n - HEADS.len()];
                spot.across += lx * 18.0 * secs;
                spot.up += ly * 18.0 * secs;
                spot.size *= 1.0 + ry * 0.6 * secs;
                if hit(&["square"]) {
                    spot.on = !spot.on;
                }
                if hit(&["triangle"]) {
                    *spot = Spot::default();
                }
            }
        }
        *s = s.sane();
        if self.now != before {
            self.fresh = true;
            turn.tick |= hit(&["up", "down", "square", "triangle"]);
        }
        // Saved in between, so that nothing is lost should the game take the PC with it.
        turn.save = self.fresh && !moved;
        self.fresh &= moved;
        turn
    }

    /// What the box in the middle says: the name, which of how many, how it stands, and what does what.
    pub fn words(&self) -> (&'static str, String, String, Vec<(With, &'static str)>) {
        let s = &self.now;
        let name = self.spot().map_or_else(|| HEADS[self.at], |n| SPOTS[n].1);
        let much = |v: f32| format!("{:.0}%", v * 100.0);
        // "-0" is nothing.
        let deg = |v: f32| format!("{:+.0}\u{b0}", if v.abs() < 0.5 { 0.0 } else { v }).replace("+0\u{b0}", "0\u{b0}");
        let button = |n: &str| With::Button(bit(n));
        let (how, mut keys) = match self.at {
            WHOLE => (
                format!("across {}   up {}   size {}   {:.2} m away", deg(s.side), deg(s.up), much(s.size), s.far),
                vec![(With::Stick("L stick"), "move it"), (With::Stick("R stick"), "larger, smaller"), (With::Button(bit("l2") | bit("r2")), "closer / farther")],
            ),
            SHAPE => (
                format!("{:.0}\u{b0} wide   {:.0}\u{b0} high   curve {}", s.wide, s.tall, much(s.curve)),
                vec![(With::Stick("L stick"), "wider, higher"), (With::Stick("R stick"), "rounder, flatter")],
            ),
            MIDDLE => (
                format!("sides {}   above and below {}", much(s.near[0]), much(s.near[1])),
                vec![(With::Stick("L stick"), "in and out, the lines stay")],
            ),
            LINE => (
                format!("{}{}", s.lines.name(), if s.rim { "" } else { " (switched off)" }),
                vec![(With::Button(bit("up") | bit("down")), "another design"), (button("square"), if s.rim { "switch off" } else { "switch on" })],
            ),
            n => {
                let p = &s.spots[n - HEADS.len()];
                let mut keys = vec![(With::Stick("L stick"), "move it"), (With::Stick("R stick"), "larger, smaller")];
                if n - HEADS.len() != WARNINGS {
                    keys.push((button("square"), if p.on { "leave it out" } else { "bring it back" }));
                }
                (format!("across {}   up {}   size {}{}", deg(p.across), deg(p.up), much(p.size), if p.on { "" } else { "   left out" }), keys)
            }
        };
        keys.extend([(With::Button(bit("left") | bit("right")), "the next thing"), (button("triangle"), "back to normal"), (button("cross"), "done"), (button("circle"), "as it was before")]);
        (name, format!("{} of {ALL}", self.at + 1), how, keys)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(buttons: &[&str], sticks: [u8; 4]) -> Input {
        Input { buttons: buttons.iter().fold(0, |a, n| a | bit(n)), sticks, ..Input::default() }
    }

    const REST: [u8; 4] = [128; 4];

    #[test]
    fn the_sticks_move_what_is_chosen_and_it_is_saved_at_rest() {
        let mut e = Edit::new(Set::default());
        // Still held from opening it.
        assert_eq!(e.step(0.01, &pad(&["cross"], REST)), Turn::default());
        e.step(0.01, &pad(&[], REST));
        (0..100).for_each(|_| assert!(!e.step(0.01, &pad(&[], [255, 0, 128, 128])).save));
        assert!((e.now.side - 12.0).abs() < 0.3 && (e.now.up - 12.0).abs() < 0.3, "{:?}", e.now);
        assert!(e.step(0.01, &pad(&[], REST)).save);
        assert!(!e.step(0.01, &pad(&[], REST)).save, "once");
        // On to the buttons on the right.
        while e.spot() != Some(crate::headset::visor::RIGHT) {
            e.step(0.01, &pad(&["right"], REST));
            e.step(0.01, &pad(&[], REST));
        }
        (0..100).for_each(|_| { e.step(0.01, &pad(&[], [0, 128, 128, 0])); });
        let p = e.now.spots[crate::headset::visor::RIGHT];
        assert!(p.across < -17.0 && p.up == 0.0 && p.size > 1.5, "{p:?}");
        assert!((e.now.side - 12.0).abs() < 0.3, "the rest stays");
        e.step(0.01, &pad(&["square"], REST));
        assert!(!e.now.spots[crate::headset::visor::RIGHT].on);
        // Back as it was before all of it.
        assert_eq!(e.step(0.01, &pad(&["circle"], REST)), Turn { save: true, done: true, tick: true });
        assert_eq!(e.now, Set::default());
    }

    #[test]
    fn warnings_stay_and_a_thumb_at_rest_moves_nothing() {
        let mut e = Edit { at: HEADS.len() + WARNINGS, ..Edit::new(Set::default()) };
        e.step(0.01, &pad(&[], REST));
        e.step(0.01, &pad(&["square"], REST));
        assert!(e.now.spots[WARNINGS].on);
        assert!(!e.words().3.iter().any(|k| k.1 == "leave it out"));
        (0..200).for_each(|_| { e.step(0.01, &pad(&[], [140, 118, 135, 122])); });
        assert_eq!(e.now, Set::default());
        // Forgotten, it goes by itself.
        assert!((0..2000).any(|_| e.step(0.05, &pad(&[], REST)).done));
    }

    #[test]
    fn every_design_of_the_lines_comes_round() {
        let mut e = Edit { at: LINE, ..Edit::new(Set::default()) };
        let mut seen = Vec::new();
        for _ in 0..LINES.len() {
            e.step(0.01, &pad(&[], REST));
            assert!(e.step(0.01, &pad(&["down"], REST)).save);
            seen.push(e.now.lines.name());
        }
        seen.sort_unstable();
        seen.dedup();
        assert_eq!((seen.len(), e.now.lines), (LINES.len(), Set::default().lines));
    }
}
