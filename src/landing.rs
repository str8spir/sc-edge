//! Coming down on something: how far it is still to the ground and how fast you sink, told by the ship's own radar.
//! The grips tick with it like a parking sensor.

use crate::snapshot::{Gear, Quantum, Ship};

/// Below this it counts as a landing, in metres.
pub const NEAR: f32 = 150.0;
/// Faster than this with the gear up you are only passing low, in metres a second.
const SLOW: f32 = 60.0;
/// Sinking slower than this is hovering.
const SINKS: f32 = 0.3;
/// How long the numbers stay up while you hover.
const HOVER: f64 = 4.0;
/// What a ship's radar reads while it stands, until this one has stood once.
const STANDS: f32 = 3.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Approach {
    /// Metres between where the ship stands once it is down and where it is now.
    pub height: f32,
    /// Metres a second downwards.
    pub sink: f32,
    /// Down here with the gear still in.
    pub gear_up: bool,
}

impl Approach {
    /// "42 m  ↓ 3 m/s", in steps that can be read.
    pub fn line(&self) -> String {
        let height = if self.height >= 50.0 { (self.height / 5.0).round() * 5.0 } else { self.height.round() };
        format!("Ground {height} m  \u{2193} {} m/s", self.sink.round())
    }

    /// Seconds from one tick to the next, `None` while nothing comes nearer.
    pub fn every(&self) -> Option<f64> {
        let k = f64::from((self.height / NEAR).clamp(0.0, 1.0));
        (self.sink > SINKS).then_some(0.10 + 1.0 * k.powf(0.8))
    }
}

#[derive(Default)]
pub struct Landing {
    /// What this ship's radar reads when it stands.
    stands: Option<(String, f32)>,
    sank: Option<f64>,
}

impl Landing {
    pub fn step(&mut self, t: f64, ship: Option<&Ship>) -> Option<Approach> {
        // A hover bike is always this low.
        let ship = ship.filter(|s| !s.ground && !s.hover && s.quantum != Quantum::Traveling as i32)?;
        let read = ship.height?;
        if ship.landed {
            self.sank = None;
            self.stands = Some((ship.class.clone(), read));
            return None;
        }
        let stands = self.stands.as_ref().filter(|s| s.0 == ship.class).map_or(STANDS, |s| s.1);
        let height = (read - stands).max(0.0);
        let gear = ship.gear.filter(|g| *g != 0);
        let out = gear.is_some_and(|g| g == Gear::Deployed as i32 || g == Gear::Deploying as i32);
        if height > NEAR || !(out || ship.speed < SLOW) {
            self.sank = None;
            return None;
        }
        if ship.fall > SINKS {
            self.sank = Some(t);
        }
        // Climbing away, or only hanging there for a while: no news.
        self.sank.filter(|s| t - s < HOVER)?;
        Some(Approach { height, sink: ship.fall, gear_up: gear.is_some() && !out })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(height: f32, fall: f32, speed: f32) -> Ship {
        Ship { class: "AEGS_Gladius".into(), height: Some(height), fall, speed, gear: Some(Gear::Deployed as i32), ..Ship::default() }
    }

    /// The last 20 seconds of a real landing, as recorded on 27 December: radar, vertical speed, speed.
    const REAL: [(f32, f32, f32); 10] = [(35.5, 3.2, 9.1), (35.8, -1.6, 10.3), (32.3, -1.6, 10.3), (31.2, 0.0, 0.0), (29.6, -5.1, 10.0), (18.9, -5.2, 10.0), (9.4, -2.5, 4.2), (8.0, -0.1, 0.2), (4.6, -2.5, 2.5), (0.4, -0.7, 0.6)];

    #[test]
    fn a_real_landing_ticks_ever_faster_and_rests_with_you() {
        let mut l = Landing::default();
        let every: Vec<Option<f64>> = REAL.iter().enumerate().map(|(n, r)| l.step(n as f64 * 2.0, Some(&at(r.0, (-r.1).max(0.0), r.2))).and_then(|a| a.every())).collect();
        assert_eq!(every[0], None, "going up");
        assert_eq!((every[3], every[7]), (None, None), "hanging still");
        let ticks: Vec<f64> = every.into_iter().flatten().collect();
        assert!(ticks.len() >= 6 && ticks.windows(2).all(|w| w[1] <= w[0]), "{ticks:?}");
        assert!(*ticks.last().unwrap() < 0.12 && ticks[0] < 0.45);
    }

    #[test]
    fn it_counts_from_where_this_ship_stands() {
        let mut l = Landing::default();
        assert_eq!(l.step(0.0, Some(&Ship { landed: true, ..at(12.0, 0.0, 0.0) })), None);
        let a = l.step(1.0, Some(&at(22.0, 2.0, 5.0))).unwrap();
        assert_eq!((a.height, a.gear_up), (10.0, false));
        assert_eq!(a.line(), "Ground 10 m  \u{2193} 2 m/s");
        // Another ship stands otherwise.
        let other = Ship { class: "DRAK_Cutter".into(), ..at(22.0, 2.0, 5.0) };
        assert!((l.step(2.0, Some(&other)).unwrap().height - 18.4).abs() < 0.01);
    }

    #[test]
    fn what_is_no_landing() {
        let mut l = Landing::default();
        let up = |s: Ship| Ship { gear: Some(Gear::Retracted as i32), ..s };
        assert_eq!(l.step(0.0, Some(&up(at(60.0, 5.0, 180.0)))), None, "passing low");
        assert!(l.step(0.0, Some(&up(at(60.0, 5.0, 30.0)))).unwrap().gear_up);
        assert_eq!(l.step(0.1, Some(&at(400.0, 9.0, 30.0))), None, "high up");
        assert_eq!(l.step(0.2, Some(&Ship { height: None, ..at(0.0, 9.0, 30.0) })), None, "nothing below");
        assert_eq!(l.step(0.3, Some(&Ship { ground: true, ..at(10.0, 3.0, 10.0) })), None);
        assert!(l.step(1.0, Some(&at(20.0, 2.0, 5.0))).is_some());
        assert!(l.step(3.0, Some(&at(20.0, 0.0, 0.0))).is_some());
        assert_eq!(l.step(6.0, Some(&at(20.0, 0.0, 0.0))), None, "hovering");
        // No gear known: nothing to say about it.
        assert!(!l.step(7.0, Some(&Ship { gear: None, ..at(20.0, 2.0, 5.0) })).unwrap().gear_up);
    }
}
