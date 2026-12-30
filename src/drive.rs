//! The quantum drive, told rightly. The game's own word for it is one of a few states, and two of them do not say
//! what the screen says: with a target chosen and READY on the screen it reads idle, and it can read travelling
//! while the ship still stands and waits (both seen in play, 30 Dec 2026). Spool and calibration are to be
//! trusted, but may stay full after an arrival, when there is nowhere left to go.

use crate::snapshot::{Quantum, Ship};

/// A jump that does not move the ship for this long has not begun.
const STUCK: f64 = 1.5;
/// Metres nearer that count as moving, and the speed that does by itself.
const NEARER: f64 = 2_000.0;
const FAST: f32 = 3_000.0;
/// Metres a second: slower than this it is under way to nowhere.
const STANDS: f32 = 50.0;

#[derive(Default)]
pub struct Drive {
    was: i32,
    since: f64,
    /// The distance left when it last came nearer, and whether this jump has moved the ship.
    left: Option<f64>,
    moved: bool,
    /// Arrived, and the drive has not been calibrated for another jump since. That goes for this ship only, and
    /// still does after you got up from its seat.
    spent: bool,
    class: String,
}

impl Drive {
    /// Call with every new word from the game; puts `quantum` right.
    pub fn fix(&mut self, t: f64, ship: Option<&mut Ship>) {
        let Some(ship) = ship else {
            self.spent |= self.was == Quantum::Traveling as i32 && self.moved;
            *self = Drive { spent: self.spent, class: std::mem::take(&mut self.class), ..Drive::default() };
            return;
        };
        if self.class != ship.class {
            (self.spent, self.class) = (false, ship.class.clone());
        }
        let said = ship.quantum;
        if said != self.was {
            // Only a jump that went somewhere uses the drive up.
            self.spent |= self.was == Quantum::Traveling as i32 && self.moved;
            (self.since, self.left, self.moved) = (t, None, false);
        }
        let full = ship.spool >= 0.995 && ship.calibration >= 0.995;
        if said == Quantum::Traveling as i32 {
            let nearer = match (self.left, ship.distance) {
                (Some(was), Some(now)) => was - now > NEARER,
                _ => false,
            };
            if nearer || ship.speed > FAST {
                self.moved = true;
            }
            if nearer || self.left.is_none() {
                self.left = ship.distance.or(self.left);
            }
            if !self.moved && full && ship.distance.is_some() && ship.speed < STANDS && t - self.since >= STUCK {
                ship.quantum = Quantum::Aligning as i32;
            }
        } else {
            self.spent &= ship.calibration >= 0.9 && said != Quantum::Aligning as i32;
            if said == Quantum::Idle as i32 && full && !self.spent {
                ship.quantum = Quantum::Aligning as i32;
            }
        }
        self.was = said;
    }
}
