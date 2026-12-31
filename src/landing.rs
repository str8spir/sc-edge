//! Coming down on something: how far it is still to the ground and how fast you sink, told by the ship's own radar.
//! The grips tick with it like a parking sensor.

use crate::snapshot::{Gear, Quantum, Ship};

/// Below this it counts as a landing, in metres.
pub const NEAR: f32 = 150.0;
/// Faster than this with the gear up you are only passing low, in metres a second.
const SLOW: f32 = 60.0;
/// Sinking slower than this is hovering.
const SINKS: f32 = 0.3;
/// How long the numbers stay up while you hover with the gear in, or climb away again.
const HOVER: f64 = 4.0;
/// Climbing faster than this you are leaving, in metres a second.
const LEAVES: f32 = 1.5;
/// The most a ship's radar can sit above its feet; more than that was no touch-down seen in time.
const FEET: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Approach {
    /// Metres left until the feet touch.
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
    /// What this ship's radar read as its feet touched. It reads more once the ship stands, so that says nothing.
    feet: Option<(String, f32)>,
    /// The radar and the sinking of the moment before.
    before: Option<(f32, f32)>,
    sank: Option<f64>,
}

impl Landing {
    pub fn step(&mut self, t: f64, ship: Option<&Ship>) -> Option<Approach> {
        // A hover bike is always this low.
        let ship = ship.filter(|s| !s.ground && !s.hover && s.quantum != Quantum::Traveling as i32)?;
        let read = ship.height?;
        if ship.landed {
            self.sank = None;
            if let Some((read, _)) = self.before.take().filter(|(read, fall)| read - fall * 0.1 < FEET) {
                self.feet = Some((ship.class.clone(), read));
            }
            return None;
        }
        self.before = Some((read, ship.fall));
        let feet = self.feet.as_ref().filter(|s| s.0 == ship.class).map_or(0.0, |s| s.1);
        let height = (read - feet).max(0.0);
        let gear = ship.gear.filter(|g| *g != 0);
        let out = gear.is_some_and(|g| g == Gear::Deployed as i32 || g == Gear::Deploying as i32);
        if height > NEAR || !(out || ship.speed < SLOW) {
            self.sank = None;
            return None;
        }
        self.sank = self.sank.filter(|s| t - s < HOVER);
        // With the gear out and coming down once, you mean to land: hanging there you still want to know.
        if ship.fall > SINKS || self.sank.is_some() && out && ship.climb < LEAVES {
            self.sank = Some(t);
        }
        // Climbing away, or only hanging there for a while: no news.
        self.sank?;
        Some(Approach { height, sink: ship.fall, gear_up: gear.is_some() && !out })
    }
}

/// How a landing went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Metres a second downwards as the feet touched.
    pub sink: f32,
    /// The softest since the app started, and not the first.
    pub best: bool,
}

impl Touch {
    /// One to five, and what to call it.
    pub fn stars(&self) -> (usize, &'static str) {
        match self.sink {
            s if s < 1.0 => (5, "Like a feather"),
            s if s < 2.5 => (4, "Smooth"),
            s if s < 5.0 => (3, "Firm"),
            s if s < 9.0 => (2, "Hard"),
            _ => (1, "That hurt"),
        }
    }
}

/// How long it stays up.
const PRAISE: f64 = 6.0;
/// In the air for less than this it was a hop, or the game changing its mind.
const FLOWN: f64 = 4.0;

/// Watches for the moment the feet touch.
#[derive(Default)]
pub struct Score {
    class: String,
    /// Since when it is in the air, and how it sank a moment ago.
    air: Option<(f64, f32)>,
    softest: Option<f32>,
    last: Option<(f64, Touch)>,
}

impl Score {
    pub fn step(&mut self, t: f64, ship: Option<&Ship>) -> Option<Touch> {
        let Some(ship) = ship.filter(|s| !s.ground && !s.hover) else {
            *self = Score { softest: self.softest, ..Score::default() };
            return None;
        };
        if ship.class != self.class {
            *self = Score { class: ship.class.clone(), softest: self.softest, ..Score::default() };
        }
        if !ship.landed {
            let since = self.air.map_or(t, |a| a.0);
            self.air = Some((since, ship.fall));
            self.last = None;
        } else if let Some((since, sink)) = self.air.take() {
            if t - since >= FLOWN {
                let best = self.softest.is_some_and(|s| sink < s);
                self.softest = Some(self.softest.map_or(sink, |s| s.min(sink)));
                self.last = Some((t, Touch { sink, best }));
            }
        }
        self.last.filter(|l| t - l.0 < PRAISE).map(|l| l.1)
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
        // Standing it reads something else than a moment before, as the feet touched: that is what counts.
        assert!(l.step(0.0, Some(&at(4.0, 1.0, 1.0))).is_some());
        assert_eq!(l.step(0.1, Some(&Ship { landed: true, ..at(12.0, 0.0, 0.0) })), None);
        let a = l.step(1.0, Some(&at(14.0, 2.0, 5.0))).unwrap();
        assert_eq!((a.height, a.gear_up), (10.0, false));
        assert_eq!(a.line(), "Ground 10 m  \u{2193} 2 m/s");
        // Another ship stands otherwise.
        let other = Ship { class: "DRAK_Cutter".into(), ..at(22.0, 2.0, 5.0) };
        assert_eq!(l.step(2.0, Some(&other)).unwrap().height, 22.0);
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
        assert!(l.step(60.0, Some(&at(20.0, 0.0, 0.0))).is_none(), "nothing was heard for a minute");
        assert!(l.step(61.0, Some(&at(20.0, 2.0, 5.0))).is_some());
        for n in 0..60 {
            assert!(l.step(62.0 + f64::from(n), Some(&at(20.0, 0.0, 0.0))).is_some(), "hanging there with the gear out");
        }
        let away = |t: f64, l: &mut Landing| l.step(t, Some(&Ship { climb: 6.0, ..at(40.0, 0.0, 9.0) }));
        assert!(away(122.0, &mut l).is_some());
        assert!(away(126.0, &mut l).is_none(), "leaving again");
        // With the gear in, hanging there is no landing.
        assert!(l.step(130.0, Some(&up(at(20.0, 2.0, 5.0)))).is_some());
        assert!(l.step(135.0, Some(&up(at(20.0, 0.0, 0.0)))).is_none());
        // No gear known: nothing to say about it.
        assert!(!l.step(140.0, Some(&Ship { gear: None, ..at(20.0, 2.0, 5.0) })).unwrap().gear_up);
    }

    #[test]
    fn a_touch_is_judged_by_how_fast_you_sank_and_only_after_a_flight() {
        let mut s = Score::default();
        let down = |s: &mut Score, t: f64| s.step(t, Some(&Ship { landed: true, ..at(3.6, 0.0, 0.0) }));
        // Boarding a ship that stands is no landing, and neither is a hop.
        assert_eq!(down(&mut s, 0.0), None);
        s.step(1.0, Some(&at(1.0, 0.5, 1.0)));
        assert_eq!(down(&mut s, 2.0), None);
        let mut fly = |from: f64, sink: f32| {
            for n in 0..60 {
                s.step(from + f64::from(n) * 0.1, Some(&at(20.0, sink, 5.0)));
            }
            let first = down(&mut s, from + 6.0).unwrap();
            assert_eq!(down(&mut s, from + 11.0), Some(first), "it stays up for a moment");
            assert_eq!(down(&mut s, from + 13.0), None);
            first
        };
        // As recorded: 8.7 metres a second, then 0.45.
        assert_eq!((fly(10.0, 8.66).stars(), fly(30.0, 0.45)), ((2, "Hard"), Touch { sink: 0.45, best: true }));
        assert!(!fly(50.0, 1.2).best);
    }
}
