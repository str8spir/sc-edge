//! How your craft throws things about: what the liquids in the HUD slosh with and the HUD itself leans by.
//! The main loop tells it, the threads that draw read it whenever they need it.

use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};

/// Turning, -1 to the left to 1 to the right; and the push along your view, 1 forwards. In thousandths.
static TURN: AtomicI32 = AtomicI32::new(0);
static PUSH: AtomicI32 = AtomicI32::new(0);
static LIFT: AtomicI32 = AtomicI32::new(0);
/// The number of hits so far, and how the last one came: from the left or the right, and how hard.
static HITS: AtomicU32 = AtomicU32::new(0);
static BLOW: AtomicI32 = AtomicI32::new(0);

fn thousandths(v: f32) -> i32 {
    if v.is_finite() { (v.clamp(-1.0, 1.0) * 1000.0) as i32 } else { 0 }
}

pub fn set(turn: f32, push: f32, lift: f32) {
    TURN.store(thousandths(turn), Relaxed);
    PUSH.store(thousandths(push), Relaxed);
    LIFT.store(thousandths(lift), Relaxed);
}

/// A blow, 0 to 1 hard; below zero it came from the right and throws everything to the left.
pub fn hit(from: f32) {
    BLOW.store(thousandths(from), Relaxed);
    HITS.fetch_add(1, Relaxed);
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub turn: f32,
    pub push: f32,
    pub lift: f32,
    pub hits: u32,
    pub blow: f32,
}

pub fn now() -> Now {
    let of = |v: &AtomicI32| v.load(Relaxed) as f32 / 1000.0;
    Now { turn: of(&TURN), push: of(&PUSH), lift: of(&LIFT), hits: HITS.load(Relaxed), blow: of(&BLOW) }
}

/// Tells from the sticks and the speed how you are thrown about.
#[derive(Default)]
pub struct Feel {
    speed: Option<(f64, f32)>,
    push: f32,
}

impl Feel {
    /// `sticks` as the pad has them, `speed` in metres a second while there is a craft.
    pub fn step(&mut self, t: f64, sticks: [u8; 4], speed: Option<f32>) {
        let stick = |v: u8| {
            let v = (f32::from(v) - 127.5) / 127.5;
            // A stick at rest is never quite in the middle.
            if v.abs() < 0.12 { 0.0 } else { (v.abs() - 0.12) / 0.88 * v.signum() }
        };
        match (self.speed, speed) {
            // The game tells the speed ten times a second.
            (Some((then, old)), Some(new)) if t - then >= 0.2 => {
                let gain = (new - old) / (t - then) as f32;
                // A jump begins and ends with a leap that is none.
                self.push = if gain.abs() > 400.0 { 0.0 } else { (gain / 60.0).clamp(-1.0, 1.0) };
                self.speed = Some((t, new));
            }
            (None, Some(new)) => self.speed = Some((t, new)),
            (_, None) => *self = Feel::default(),
            _ => {}
        }
        set(stick(sticks[2]) + 0.35 * stick(sticks[0]), self.push, -stick(sticks[3]));
    }
}

/// A weight on a spring: it lags, swings over and comes to rest. How often a second it swings, and how soon it stops.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub at: f32,
    pub speed: f32,
}

impl Spring {
    pub fn step(&mut self, secs: f32, to: f32, often: f32, damp: f32) {
        let w = std::f32::consts::TAU * often;
        // In small steps, or a slow picture would throw it out.
        let n = (secs.clamp(0.0, 0.25) / 0.004).ceil().max(1.0);
        let dt = secs.clamp(0.0, 0.25) / n;
        for _ in 0..n as u32 {
            self.speed += ((to - self.at) * w * w - self.speed * 2.0 * damp * w) * dt;
            self.at += self.speed * dt;
        }
    }

    pub fn rests(&self, to: f32, near: f32) -> bool {
        (self.at - to).abs() < near && self.speed.abs() < near * 4.0
    }
}

/// How much of it the HUD itself shows, 0 to 100.
static WEIGHT: AtomicU32 = AtomicU32::new(0);

pub fn weight(v: u32) {
    WEIGHT.store(v.min(100), Relaxed);
}

/// Where the HUD hangs, on its springs, in units.
#[derive(Default)]
pub struct Lean {
    x: Spring,
    y: Spring,
    hits: Option<u32>,
}

impl Lean {
    /// The way a full stick pushes it, and how fast a full blow throws it.
    const FAR: f32 = 44.0;
    const THROWN: f32 = 1_500.0;

    /// Where it is now, and whether it is on its way.
    pub fn step(&mut self, secs: f32, now: Now, weight: f32) -> ((f32, f32), bool) {
        if self.hits.replace(now.hits).is_some_and(|h| h != now.hits) {
            self.x.speed += now.blow * Self::THROWN * weight;
            self.y.speed += now.blow.abs() * 0.5 * Self::THROWN * weight;
        }
        let to = (-now.turn.clamp(-1.0, 1.0) * Self::FAR * weight, (0.5 * now.lift.clamp(-1.0, 1.0) + 0.35 * now.push) * Self::FAR * weight);
        self.x.step(secs, to.0, 1.9, 0.6);
        self.y.step(secs, to.1, 1.9, 0.6);
        let rests = self.x.rests(to.0, 0.3) && self.y.rests(to.1, 0.3);
        if rests {
            (self.x, self.y) = (Spring { at: to.0, speed: 0.0 }, Spring { at: to.1, speed: 0.0 });
        }
        ((self.x.at, self.y.at), !rests)
    }
}

/// Keeps the HUD leaning, on a thread of its own: `lean` moves it by so many pixels, `scale` is one unit's.
pub fn start(scale: f32, lean: fn(i32, i32, bool)) {
    std::thread::spawn(move || {
        let (mut hangs, mut was) = (Lean::default(), std::time::Instant::now());
        loop {
            let secs = was.elapsed().as_secs_f32().min(0.1);
            was = std::time::Instant::now();
            let weight = WEIGHT.load(Relaxed) as f32 / 100.0;
            let ((x, y), moves) = hangs.step(secs, now(), weight);
            lean((x * scale).round() as i32, (y * scale).round() as i32, moves);
            std::thread::sleep(std::time::Duration::from_millis(match weight {
                _ if moves => 12,
                w if w > 0.0 => 40,
                // Switched off: only now and then a look at whether it still is.
                _ => 250,
            }));
        }
    });
}

/// What is told here is the same for all: tests that tell something take turns.
#[cfg(test)]
pub(crate) static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_lags_swings_over_and_rests() {
        let mut s = Spring::default();
        let mut most = 0.0f32;
        for n in 0..200 {
            s.step(0.02, 1.0, 0.9, 0.2);
            if n == 3 {
                assert!(s.at < 0.3, "it lags: {}", s.at);
            }
            most = most.max(s.at);
        }
        assert!(most > 1.2 && s.rests(1.0, 0.03), "{most} {s:?}");
        // One long step does the same as many short ones, nearly, and never flies off.
        let mut slow = Spring::default();
        (0..40).for_each(|_| slow.step(3.0, 1.0, 0.9, 0.2));
        assert!((slow.at - 1.0).abs() < 0.1, "{slow:?}");
    }

    #[test]
    fn speeding_up_pushes_and_a_jump_does_not() {
        let _one = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut f = Feel::default();
        let rest = [128; 4];
        for n in 0..20 {
            f.step(f64::from(n) * 0.1, rest, Some(n as f32 * 3.0));
        }
        assert!((f.push - 0.5).abs() < 0.05, "{}", f.push);
        f.step(2.5, rest, Some(9_000.0));
        assert_eq!(f.push, 0.0);
        f.step(2.6, rest, None);
        assert_eq!(f.speed, None);
    }

    #[test]
    fn the_hud_leans_against_a_turn_and_flinches_from_a_blow() {
        let mut l = Lean::default();
        let turn = Now { turn: 1.0, ..Now::default() };
        assert!(l.step(0.012, turn, 0.4).1);
        let mut n = 0;
        while l.step(0.012, turn, 0.4).1 {
            n += 1;
            assert!(n < 300, "it never rests");
        }
        assert!((l.x.at + Lean::FAR * 0.4).abs() < 0.01, "{:?}", l.x);
        // A blow from the left throws it to the right, not across the screen, and it comes back.
        let blow = Now { hits: 1, blow: 1.0, ..turn };
        let far = (0..60).map(|_| l.step(0.012, blow, 0.4).0 .0).fold(f32::MIN, f32::max);
        assert!((0.0..60.0).contains(&far), "{far}");
        (0..400).for_each(|_| _ = l.step(0.012, blow, 0.4));
        assert!((l.x.at + Lean::FAR * 0.4).abs() < 0.01);
        // Without weight it stays where it is.
        let mut none = Lean::default();
        assert_eq!(none.step(0.012, blow, 0.0), ((0.0, 0.0), false));
    }
}
