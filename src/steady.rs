//! Presses as your thumb made them, not as the radio delivered them. Over Bluetooth reports can come late and all at
//! once: a tap then looks like a hold, or two presses like one. The pad stamps every report with its own clock, and
//! that clock is what the layers' timing goes by. A button that lets go and is down again faster than a thumb can
//! move is one press.

use crate::buttons::{self, Buttons};

/// The pad's clock counts thirds of a microsecond.
const TICK: f64 = 1.0 / 3.0e6;
/// So long without a report is a gap in the radio; the pad sends hundreds each second.
const QUIET: f64 = 0.03;
/// After this long, time goes on without the pad.
const LONG: f64 = 0.5;

/// The time of what the pad said last, on this app's own scale.
#[derive(Default)]
pub struct Clock {
    /// The pad's count, and the seconds it stands for.
    last: Option<(u32, f64)>,
    /// How far the app's time is ahead of the pad's, for a report that came at once.
    ahead: f64,
    now: f64,
    heard: f64,
    /// Gaps in the radio since last asked: how many, and the longest.
    pub gaps: (u32, f64),
}

impl Clock {
    /// `t`: now. `stamp`: the pad's count in a report that is new, `None` without one.
    pub fn step(&mut self, t: f64, stamp: Option<u32>) -> f64 {
        let Some(stamp) = stamp else {
            // Without a report nothing is known to have been held any longer.
            let now = if t - self.heard > LONG { t } else { t.min(self.heard + QUIET) };
            self.now = self.now.max(now);
            return self.now;
        };
        let quiet = t - self.heard;
        if self.last.is_some() && quiet > 2.0 * QUIET {
            self.gaps = (self.gaps.0 + 1, self.gaps.1.max(quiet));
        }
        self.heard = t;
        let pad = match self.last {
            // A count from before the last one, or from far on: another pad, or one that slept.
            Some((was, pad)) if stamp.wrapping_sub(was) < (LONG * 4.0 / TICK) as u32 => pad + f64::from(stamp.wrapping_sub(was)) * TICK,
            _ => {
                self.ahead = t;
                0.0
            }
        };
        // The quickest reports tell how far apart the clocks are; the two also drift apart, very slowly.
        self.ahead = (self.ahead + quiet.min(1.0) * 1e-4).min(t - pad);
        self.last = Some((stamp, pad));
        self.now = self.now.max((pad + self.ahead).min(t)).max(t - LONG);
        self.now
    }
}

/// Bridges the moment a button is up between two presses that are really one.
#[derive(Default)]
pub struct Bounce {
    was: Buttons,
    let_go: [f64; 32],
    bridged: Buttons,
    /// How often that happened.
    pub count: u32,
}

impl Bounce {
    /// `within`: shorter than this, in seconds, a button was not let go. The triggers are not held up.
    pub fn step(&mut self, t: f64, held: Buttons, within: f64) -> Buttons {
        let skip = buttons::bit("l2") | buttons::bit("r2");
        for i in buttons::each(self.was & !held & !skip) {
            self.let_go[i] = t;
            self.bridged |= 1 << i;
        }
        self.count += (self.bridged & held).count_ones();
        self.bridged &= !held;
        for i in buttons::each(self.bridged) {
            if t - self.let_go[i] >= within {
                self.bridged &= !(1 << i);
            }
        }
        self.was = held;
        held | self.bridged
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(secs: f64) -> u32 {
        // Close to where the count starts over.
        (u32::MAX - 100_000).wrapping_add((secs / TICK) as u32)
    }

    #[test]
    fn a_tap_that_came_late_stays_a_tap() {
        let mut c = Clock::default();
        let mut t = 10.0;
        // A steady stream, each report a millisecond on its way.
        for i in 0..200 {
            t = 10.0 + f64::from(i) * 0.004;
            let now = c.step(t + 0.001, Some(stamp(t)));
            assert!((now - t).abs() < 0.0015, "{now} {t}");
        }
        assert_eq!(c.gaps.0, 0);
        // Down at once; then the radio is quiet for 300 ms, and all of that comes together.
        let down = c.step(t + 0.005, Some(stamp(t + 0.004)));
        let mut last = down;
        for i in 1..75 {
            last = c.step(t + 0.005 + f64::from(i) * 0.004, None);
        }
        assert!(last - down < 0.04, "nothing is held meanwhile: {}", last - down);
        let up = c.step(t + 0.31, Some(stamp(t + 0.084)));
        assert!((up - down - 0.08).abs() < 0.003, "80 ms by the pad's clock: {}", up - down);
        assert_eq!(c.gaps.0, 1);
        assert!(c.gaps.1 > 0.29);
        // What follows is on time again.
        let now = c.step(t + 0.312, Some(stamp(t + 0.31)));
        assert!((now - t - 0.31).abs() < 0.004);
    }

    #[test]
    fn time_never_goes_back_nor_stands_still_for_good() {
        let mut c = Clock::default();
        let mut last = 0.0;
        for i in 0..4000 {
            let t = f64::from(i) * 0.004;
            // Late by a changing amount, gone for two seconds in the middle, and another pad after that.
            let s = if (1000..1500).contains(&i) { None } else { Some(stamp(t - f64::from(i * 7 % 13) * 0.001).wrapping_add(if i >= 1500 { 1 << 30 } else { 0 })) };
            let now = c.step(t, s);
            assert!(now >= last && now <= t + 1e-9, "{i}: {last} {now} {t}");
            assert!(t - now <= LONG + 1e-9);
            last = now;
        }
        assert!(15.99 - last < 0.02);
    }

    #[test]
    fn a_bounce_is_one_press_and_a_double_press_two() {
        let x = buttons::bit("cross");
        let presses = |times: &[(f64, bool)]| {
            let (mut b, mut was, mut n, mut i) = (Bounce::default(), false, 0, 0);
            let mut held = false;
            for ms in 0..600 {
                let t = f64::from(ms) / 1000.0;
                while i < times.len() && times[i].0 <= t {
                    held = times[i].1;
                    i += 1;
                }
                let down = b.step(t, if held { x } else { 0 }, 0.015) & x != 0;
                n += u32::from(down && !was);
                was = down;
            }
            assert!(!was);
            (n, b.count)
        };
        assert_eq!(presses(&[(0.1, true), (0.15, false), (0.158, true), (0.2, false)]), (1, 1));
        assert_eq!(presses(&[(0.1, true), (0.15, false), (0.21, true), (0.25, false)]), (2, 0));
        let r2 = buttons::bit("r2");
        let mut b = Bounce::default();
        b.step(0.0, r2, 0.015);
        assert_eq!(b.step(0.001, 0, 0.015), 0, "a trigger is never held up");
    }
}
