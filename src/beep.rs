//! Sounds made here for what is urgent about the ground: the landing's beeps, like a car's as it parks, and the
//! alarm that goes with "pull up". One channel at 48 kHz.

use std::f32::consts::TAU;

pub const RATE: usize = 48_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    /// So many metres left until the feet touch.
    Near(f32),
    /// The feet are on the ground.
    Down,
    Sinking,
    PullUp,
    /// A tank runs low.
    Low,
}

/// One tone: from one pitch to another in so many seconds, how sharp it sounds, and how loud, each 0 to 1.
struct Tone(f32, f32, f32, f32, f32);

fn put(all: &mut Vec<i16>, Tone(from, to, secs, sharp, loud): Tone) {
    let n = (secs * RATE as f32) as usize;
    let mut phase = 0.0f32;
    for i in 0..n {
        let k = i as f32 / n as f32;
        phase = (phase + (from + (to - from) * k) / RATE as f32).fract();
        let wave = (phase * TAU).sin() + sharp * 0.33 * (phase * 3.0 * TAU).sin() + sharp * 0.16 * (phase * 5.0 * TAU).sin();
        // It swells and fades over a few milliseconds, or every tone would begin with a click.
        let edge = (i as f32 / 190.0).min((n - i) as f32 / 480.0).min(1.0);
        all.push((wave / (1.0 + 0.4 * sharp) * edge * loud * 0.62 * 32_767.0) as i16);
    }
}

fn rest(all: &mut Vec<i16>, secs: f32) {
    all.resize(all.len() + (secs * RATE as f32) as usize, 0);
}

/// The sound of a note, `loud` 0 to 1.
pub fn sound(note: Note, loud: f32) -> Vec<i16> {
    let loud = loud.clamp(0.0, 1.0);
    let mut all = Vec::new();
    match note {
        // Higher and longer the nearer it is; for the last bit one long tone.
        Note::Near(left) => {
            let k = 1.0 - (left / crate::landing::NEAR).clamp(0.0, 1.0).powf(0.6);
            let pitch = 740.0 + 560.0 * k;
            put(&mut all, Tone(pitch, pitch, if left < 1.0 { 0.32 } else { 0.055 + 0.02 * k }, 0.25, loud));
        }
        Note::Down => {
            put(&mut all, Tone(660.0, 660.0, 0.09, 0.1, loud * 0.8));
            put(&mut all, Tone(990.0, 990.0, 0.18, 0.1, loud * 0.8));
        }
        Note::Sinking => {
            for _ in 0..2 {
                put(&mut all, Tone(560.0, 540.0, 0.13, 0.5, loud * 0.8));
                rest(&mut all, 0.07);
            }
        }
        Note::PullUp => {
            for _ in 0..2 {
                put(&mut all, Tone(440.0, 1240.0, 0.27, 0.9, loud));
                rest(&mut all, 0.05);
            }
        }
        Note::Low => {
            put(&mut all, Tone(520.0, 520.0, 0.10, 0.3, loud * 0.7));
            put(&mut all, Tone(390.0, 390.0, 0.20, 0.3, loud * 0.7));
        }
    }
    all
}

/// Which note to play now, and whether the co-pilot is to speak: the main loop asks every time round.
#[derive(Default)]
pub struct Warner {
    /// What is on now, since when it last sounded, and whether its words are still to come.
    on: Option<Kind>,
    at: f64,
    words: bool,
    low: [bool; 2],
    landed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Sinking,
    PullUp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Play(Note),
    Say(crate::copilot::Say),
}

impl Warner {
    /// `pull` are the seconds until the ground, `near` the metres left as a landing's tick begins.
    pub fn step(&mut self, t: f64, pull: Option<f32>, near: Option<f32>, down: bool, tanks: [Option<f32>; 2]) -> Option<Do> {
        use crate::copilot::Say;
        let kind = pull.map(|left| if left <= crate::draw::live::PULL { Kind::PullUp } else { Kind::Sinking });
        // Back from the worse to the better it does not start over.
        if kind != self.on {
            let worse = kind == Some(Kind::PullUp) || self.on.is_none();
            self.on = kind;
            if kind.is_some() && worse {
                (self.at, self.words) = (t, true);
                return Some(Do::Play(if kind == Some(Kind::PullUp) { Note::PullUp } else { Note::Sinking }));
            }
        }
        if let Some(kind) = self.on {
            let (said, again) = if kind == Kind::PullUp { (0.70, 2.7) } else { (0.45, 4.5) };
            if self.words && t - self.at >= said {
                self.words = false;
                return Some(Do::Say(if kind == Kind::PullUp { Say::PullUp } else { Say::SinkRate }));
            }
            if t - self.at >= again {
                (self.at, self.words) = (t, true);
                return Some(Do::Play(if kind == Kind::PullUp { Note::PullUp } else { Note::Sinking }));
            }
            return None;
        }
        if std::mem::replace(&mut self.landed, down) != down && down {
            return Some(Do::Play(Note::Down));
        }
        if let Some(left) = near {
            return Some(Do::Play(Note::Near(left)));
        }
        for (low, v) in self.low.iter_mut().zip(tanks) {
            let Some(v) = v else {
                *low = false;
                continue;
            };
            // Once as it gets low, and again only after it was filled.
            if v < 0.20 && !*low {
                *low = true;
                return Some(Do::Play(Note::Low));
            }
            if v > 0.25 {
                *low = false;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copilot::Say;

    /// How often a second it goes through nothing upwards.
    fn pitch(s: &[i16]) -> f32 {
        s.windows(2).filter(|w| w[0] <= 0 && w[1] > 0).count() as f32 / (s.len() as f32 / RATE as f32)
    }

    #[test]
    fn beeps_get_higher_towards_the_ground_and_never_click() {
        let all: Vec<Vec<i16>> = [140.0, 60.0, 20.0, 5.0, 0.4].map(|h| sound(Note::Near(h), 1.0)).into();
        assert!(all.windows(2).all(|w| pitch(&w[1]) > pitch(&w[0])), "{:?}", all.iter().map(|s| pitch(s)).collect::<Vec<_>>());
        assert!(all[4].len() > 3 * all[0].len(), "the last bit is one long tone");
        for note in [Note::Near(30.0), Note::Down, Note::Sinking, Note::PullUp, Note::Low] {
            let s = sound(note, 1.0);
            assert!(s[0].abs() < 400 && s[s.len() - 1].abs() < 400, "{note:?}");
            let most = s.iter().map(|v| v.unsigned_abs()).max().unwrap();
            assert!((9_000..24_000).contains(&most), "{note:?} {most}");
            assert!(sound(note, 0.0).iter().all(|v| *v == 0));
        }
    }

    #[test]
    fn the_alarm_sounds_then_speaks_and_starts_over() {
        let mut w = Warner::default();
        let mut heard = Vec::new();
        for n in 0..600 {
            let t = f64::from(n) * 0.01;
            // Six seconds left, then ever fewer.
            if let Some(what) = w.step(t, Some(6.0 - t as f32), None, false, [None; 2]) {
                heard.push((n, what));
            }
        }
        assert_eq!(heard[..4], [(0, Do::Play(Note::Sinking)), (45, Do::Say(Say::SinkRate)), (200, Do::Play(Note::PullUp)), (270, Do::Say(Say::PullUp))]);
        assert_eq!(heard[4], (470, Do::Play(Note::PullUp)));
        // Better again: no new "sinking" at once, and quiet once it is over.
        assert_eq!(w.step(6.0, Some(5.0), None, false, [None; 2]), None);
        assert_eq!(w.step(6.1, None, None, false, [None; 2]), None);
        // A landing's beeps, its end, and a tank that runs low, each once.
        assert_eq!(w.step(7.0, None, Some(40.0), false, [Some(0.5), None]), Some(Do::Play(Note::Near(40.0))));
        assert_eq!(w.step(8.0, None, None, true, [Some(0.5), None]), Some(Do::Play(Note::Down)));
        assert_eq!(w.step(8.1, None, None, true, [Some(0.19), None]), Some(Do::Play(Note::Low)));
        assert_eq!(w.step(8.2, None, None, true, [Some(0.18), None]), None);
        w.step(8.3, None, None, true, [Some(0.9), None]);
        assert_eq!(w.step(8.4, None, None, true, [Some(0.1), None]), Some(Do::Play(Note::Low)));
    }
}
