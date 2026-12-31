//! The ground coming at you: when to say "pull up", to the HUD (`engine.pull_up`) and to the hands.

use crate::snapshot::{Gear, Quantum, Ship};

/// Closing slower than this is no danger, in metres a second.
const CLOSING: f32 = 10.0;
/// With the gear out you are landing: only a plunge counts.
const LANDING: f32 = 25.0;
/// Seconds to the ground that start the warning, and that end it.
const ON: f32 = 5.0;
const OFF: f32 = 6.0;
/// What a radar reads on the ground, about.
const STANDS: f32 = 3.6;
/// A drop quicker than this is an edge passed, not ground coming.
const EDGE: f32 = 400.0;

#[derive(Default)]
pub struct PullUp {
    /// The last height looked at, and when.
    seen: Option<(f64, f32)>,
    /// How fast it dropped over the last two looks.
    drop: [f32; 2],
    on: bool,
}

impl PullUp {
    /// Seconds to the ground while you should pull up.
    pub fn step(&mut self, t: f64, ship: Option<&Ship>) -> Option<f32> {
        let flying = ship.filter(|s| !s.ground && !s.hover && !s.landed && s.quantum != Quantum::Traveling as i32);
        let Some((s, height)) = flying.and_then(|s| Some((s, s.height?))) else {
            *self = PullUp::default();
            return None;
        };
        match self.seen {
            Some((at, was)) if (0.5..2.0).contains(&(t - at)) => {
                let rate = (was - height) / (t - at) as f32;
                self.drop = [self.drop[1], if rate < EDGE { rate } else { 0.0 }];
                self.seen = Some((t, height));
            }
            Some((at, _)) if t - at < 0.5 => {}
            _ => (self.seen, self.drop) = (Some((t, height)), [0.0; 2]),
        }
        // Rising ground: only a drop that lasted both looks.
        let closing = s.fall.max(self.drop[0].min(self.drop[1]));
        let secs = (height - STANDS).max(0.0) / closing.max(0.1);
        let out = s.gear.is_some_and(|g| g == Gear::Deployed as i32 || g == Gear::Deploying as i32);
        // Once on it takes a clear change to end it. Low down the seconds are always few: there the speed must tell, or it
        // would go on calling all the way down a landing that you have long slowed.
        let least = if out { LANDING } else { CLOSING };
        self.on = if self.on { closing >= least * 0.7 && secs < OFF } else { closing >= least && secs < ON };
        self.on.then_some(secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(height: f32, fall: f32) -> Ship {
        Ship { height: Some(height), fall, speed: 100.0, ..Ship::default() }
    }

    #[test]
    fn a_dive_warns_until_you_pull_out() {
        let mut p = PullUp::default();
        assert_eq!(p.step(0.0, Some(&at(500.0, 40.0))), None, "far yet");
        assert!(p.step(0.1, Some(&at(150.0, 40.0))).is_some());
        assert!(p.step(0.2, Some(&at(150.0, 27.0))).is_some(), "still close to the line");
        assert_eq!(p.step(0.3, Some(&at(150.0, 2.0))), None, "pulled out");
        assert_eq!(p.step(0.4, Some(&Ship { landed: true, ..at(10.0, 40.0) })), None);
        let gear = Ship { gear: Some(Gear::Deployed as i32), ..at(60.0, 15.0) };
        assert_eq!(p.step(0.5, Some(&gear)), None, "an ordinary landing");
        let gear = |height, fall| Ship { gear: Some(Gear::Deployed as i32), ..at(height, fall) };
        assert!(p.step(0.6, Some(&gear(80.0, 30.0))).is_some(), "a plunge with the gear out");
        assert_eq!(p.step(0.7, Some(&gear(40.0, 8.0))), None, "slowed down: a landing again");
    }

    #[test]
    fn rising_ground_warns_and_an_edge_does_not() {
        let mut p = PullUp::default();
        assert_eq!(p.step(0.0, Some(&at(300.0, 0.0))), None);
        assert_eq!(p.step(0.6, Some(&at(250.0, 0.0))), None, "one look is not enough");
        assert!(p.step(1.2, Some(&at(200.0, 0.0))).is_some());
        let mut p = PullUp::default();
        p.step(0.0, Some(&at(900.0, 0.0)));
        p.step(0.6, Some(&at(100.0, 0.0)));
        assert_eq!(p.step(1.2, Some(&at(100.0, 0.0))), None, "a cliff's edge");
    }
}
