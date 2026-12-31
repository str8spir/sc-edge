//! Which part of the headset's picture a clip shows, and how many pictures a second the graphics card has room for.

use crate::headset::gaze::Eye;

/// How the headset's picture is filmed, as the page "Clips" has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// 0 the left eye's, 1 the right one's.
    pub eye: usize,
    /// How much of what the eye sees, 0 to 1.
    pub much: f32,
    /// Higher or lower than by itself, in degrees.
    pub up: f32,
}

/// The part of an eye's picture, `size` points large, that the clip shows: left, top, width and height. It is as wide
/// as a screen, and has in its middle what lies `at` degrees to the right and up, or as near to it as there is room.
pub fn crop(eye: &Eye, size: (u32, u32), at: [f32; 2], much: f32) -> [u32; 4] {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let [x, y] = eye.place(at).unwrap_or([0.5; 2]);
    let x = x.clamp(0.25, 0.75);
    // As much to the left as to the right, or your nose's side would push the middle out of the picture.
    let mut wide = 2.0 * x.min(1.0 - x) * w * much.clamp(0.3, 1.0);
    let mut high = wide * 9.0 / 16.0;
    if high > h {
        (wide, high) = (h * 16.0 / 9.0, h);
    }
    let left = (x * w - wide / 2.0).clamp(0.0, w - wide);
    let top = (y * h - high / 2.0).clamp(0.0, h - high);
    // Whole pairs of points, as the encoder wants them.
    let pair = |v: f32| (v as u32) & !1;
    [pair(left), pair(top), pair(wide).max(2), pair(high).max(2)]
}

/// How many pictures a second are made. With the card busy a steady 30 looks better than 60 with holes in it, so it
/// goes down until none are left out, and tries for more again later.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    most: usize,
    at: usize,
    /// Since when it is as it is, and how many were left out by then.
    since: f64,
    missed: u32,
    /// How long it stays before it tries for more, and whether the last change was such a try.
    patience: f64,
    tried: bool,
}

/// Halves and thirds of what headsets and screens show, where there are any.
const RATES: [f64; 7] = [60.0, 45.0, 36.0, 30.0, 24.0, 20.0, 15.0];
const PATIENCE: f64 = 20.0;

impl Pace {
    pub fn new(fps: u32) -> Self {
        let most = RATES.iter().position(|r| *r <= f64::from(fps)).unwrap_or(RATES.len() - 1);
        Pace { most, at: most, since: 0.0, missed: 0, patience: PATIENCE, tried: false }
    }

    pub fn rate(&self) -> f64 {
        RATES[self.at]
    }

    /// `t` in seconds, `missed`: how many pictures were left out since the start. True when the pace has changed.
    pub fn step(&mut self, t: f64, missed: u32) -> bool {
        let (long, lost) = (t - self.since, missed.saturating_sub(self.missed));
        // The first second after a change still has what was on its way.
        if long < 1.0 {
            self.missed = missed;
            return false;
        }
        if f64::from(lost) >= 3.0 && self.at + 1 < RATES.len() {
            // What did not last long is not tried again so soon.
            if std::mem::take(&mut self.tried) {
                self.patience = if long < 10.0 { (self.patience * 1.5).min(180.0) } else { PATIENCE };
            }
            (self.at, self.since, self.missed) = (self.at + 1, t, missed);
            return true;
        }
        if long >= self.patience {
            if lost == 0 && self.at > self.most {
                (self.at, self.since, self.missed, self.tried) = (self.at - 1, t, missed, true);
                return true;
            }
            (self.since, self.missed) = (t - 1.0, missed);
        }
        false
    }
}

/// When the next picture is due, on an even beat.
#[derive(Clone, Copy, Debug, Default)]
pub struct Beat {
    next: f64,
}

impl Beat {
    /// Seconds until then, less a little: one that comes a moment early is not left out.
    pub fn left(&self, now: f64, rate: f64) -> f64 {
        self.next - 0.1 / rate - now
    }

    /// One was made, or left out.
    pub fn done(&mut self, now: f64, rate: f64) {
        // Far behind it begins anew instead of catching up.
        self.next = if now > self.next + 1.0 / rate { now } else { self.next } + 1.0 / rate;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AHEAD: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

    fn eye(left: f32, right: f32, turn: f32) -> Eye {
        let (s, c) = turn.to_radians().sin_cos();
        let mut m = AHEAD;
        (m[0], m[2], m[8], m[10]) = (c, s, -s, c);
        Eye { reach: [-left.to_radians().tan(), right.to_radians().tan(), -48f32.to_radians().tan(), 44f32.to_radians().tan()], turn: m }
    }

    #[test]
    fn a_place_and_its_ray_are_the_same() {
        for e in [eye(40.0, 60.0, -6.0), eye(52.0, 44.0, 0.0)] {
            for at in [[0.0, 0.0], [20.0, -13.0], [-31.0, 12.0]] {
                let [x, y] = e.place(at).unwrap();
                let back = crate::headset::gaze::angles(e.ray([x * 2.0 - 1.0, 1.0 - y * 2.0]));
                assert!((back[0] - at[0]).abs() < 0.01 && (back[1] - at[1]).abs() < 0.01, "{at:?} {back:?}");
            }
            assert_eq!(e.place([180.0, 0.0]), None, "nothing behind you");
        }
    }

    #[test]
    fn what_you_look_at_straight_ahead_is_in_the_middle() {
        let e = eye(40.0, 60.0, 0.0);
        let [x, y, w, h] = crop(&e, (2560, 2560), [0.0, 0.0], 1.0);
        let at = e.place([0.0, 0.0]).unwrap();
        assert!((x as f32 + w as f32 / 2.0 - at[0] * 2560.0).abs() < 3.0 && (y as f32 + h as f32 / 2.0 - at[1] * 2560.0).abs() < 3.0);
        assert!((w as f32 / h as f32 - 16.0 / 9.0).abs() < 0.01 && w > 1600, "{w} {h}");
        // Lower, where the visor is: further down in the picture, which begins at its top.
        assert!(crop(&e, (2560, 2560), [0.0, -13.0], 1.0)[1] > y);
    }

    #[test]
    fn it_never_reaches_out_of_the_picture() {
        for e in [eye(40.0, 60.0, -10.0), eye(60.0, 40.0, 10.0), eye(10.0, 80.0, 0.0)] {
            for size in [(2560u32, 2560u32), (3000, 900), (640, 2000)] {
                for at in [[0.0, 0.0], [25.0, 45.0], [-25.0, -60.0]] {
                    for much in [0.0, 0.5, 1.0, f32::MAX] {
                        let [x, y, w, h] = crop(&e, size, at, much);
                        assert!(x + w <= size.0 && y + h <= size.1 && w % 2 == 0 && h % 2 == 0 && w > 0 && h > 0, "{size:?} {at:?} {much}: {x} {y} {w} {h}");
                    }
                }
            }
        }
    }

    /// Films for so long with a card that manages so many pictures a second, and gives back how many were left out.
    fn film(p: &mut Pace, from: f64, secs: f64, can: f64, missed: &mut u32) -> f64 {
        let (mut t, mut owed) = (from, 0.0);
        while t < from + secs {
            let beat = 1.0 / p.rate();
            t += beat;
            owed += beat * can;
            if owed >= 1.0 { owed = (owed - 1.0).min(1.0) } else { *missed += 1 }
            p.step(t, *missed);
        }
        t
    }

    #[test]
    fn it_slows_down_until_the_card_can_follow_and_comes_back() {
        let (mut p, mut missed) = (Pace::new(60), 0);
        assert_eq!(p.rate(), 60.0);
        let t = film(&mut p, 0.0, 60.0, 33.0, &mut missed);
        assert!(p.rate() == 30.0 || p.rate() == 36.0, "{}", p.rate());
        let had = missed;
        let t = film(&mut p, t, 300.0, 33.0, &mut missed);
        assert!(missed - had < 90, "in five minutes only what trying costs: {}", missed - had);
        // The card has time again.
        film(&mut p, t, 600.0, 500.0, &mut missed);
        assert_eq!(p.rate(), 60.0);
    }

    #[test]
    fn never_more_than_asked_for_nor_fewer_than_there_is() {
        let (mut p, mut missed) = (Pace::new(30), 0);
        let t = film(&mut p, 0.0, 120.0, 500.0, &mut missed);
        assert_eq!((p.rate(), missed), (30.0, 0));
        film(&mut p, t, 60.0, 1.0, &mut missed);
        assert_eq!(p.rate(), 15.0);
    }

    #[test]
    fn the_beat_is_even_and_does_not_catch_up() {
        let mut b = Beat::default();
        let mut made = Vec::new();
        for n in 0..4000 {
            let now = f64::from(n) * 0.0025;
            if b.left(now, 30.0) <= 0.0 && !(4.0..5.0).contains(&now) {
                b.done(now, 30.0);
                made.push(now);
            }
        }
        let gaps: Vec<f64> = made.windows(2).map(|w| w[1] - w[0]).collect();
        assert_eq!(gaps.iter().filter(|g| **g > 0.04 || **g < 0.028).count(), 1, "{gaps:?}");
        assert!((268..=272).contains(&made.len()), "{}", made.len());
    }
}
