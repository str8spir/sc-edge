//! Where you look, from a headset with eye tracking: the part of the visor you look at for a moment grows, comes nearer
//! to the middle and clears up. SteamVR hands the gaze to every app that asks, not only to the game.

use super::visor::{self, SPOTS};

/// One eye's view as SteamVR describes it: how far it reaches to the left, right, top and bottom, as tangents, and how
/// its screen is turned in the headset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub reach: [f32; 4],
    pub turn: [f32; 12],
}

/// Straight ahead, fifty degrees each way.
impl Default for Eye {
    fn default() -> Self {
        Eye { reach: [-1.19, 1.19, -1.19, 1.19], turn: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0] }
    }
}

impl Eye {
    /// Where a point of its picture lies as seen from the head. SteamVR counts the picture from -1 to 1, up and right.
    pub fn ray(&self, [x, y]: [f32; 2]) -> [f32; 3] {
        let [left, right, top, bottom] = self.reach;
        let v = [(x * (right - left) + right + left) / 2.0, (y * (bottom - top) + bottom + top) / 2.0, -1.0];
        let long = v.iter().map(|c| c * c).sum::<f32>().sqrt();
        std::array::from_fn(|r| (0..3).map(|c| self.turn[r * 4 + c] * v[c]).sum::<f32>() / long)
    }

    /// Where in its picture is what lies so many degrees to the right and up: shares of it from the left and the top.
    pub fn place(&self, [across, up]: [f32; 2]) -> Option<[f32; 2]> {
        let [left, right, top, bottom] = self.reach;
        let ((s, c), (su, cu)) = (across.to_radians().sin_cos(), up.to_radians().sin_cos());
        let d = [s * cu, su, -c * cu];
        // Turned back by the eye's own turn.
        let v: [f32; 3] = std::array::from_fn(|c| (0..3).map(|r| self.turn[r * 4 + c] * d[r]).sum());
        (v[2] < -0.05 && right > left && bottom > top).then(|| [(v[0] / -v[2] - left) / (right - left), (bottom + v[1] / v[2]) / (bottom - top)])
    }
}

/// How far to the right and up a ray goes, in degrees.
pub fn angles([x, y, z]: [f32; 3]) -> [f32; 2] {
    [x.atan2(-z).to_degrees(), y.atan2(x.hypot(z)).to_degrees()]
}

/// Between both eyes' rays: what they look at together.
pub fn both(eyes: &[Eye; 2], at: [[f32; 2]; 2]) -> [f32; 2] {
    let [a, b] = [eyes[0].ray(at[0]), eyes[1].ray(at[1])];
    angles([a[0] + b[0], a[1] + b[1], a[2] + b[2]])
}

/// What comes from the eye tracker.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Seen {
    /// No tracking at all, or not yet.
    #[default]
    Nothing,
    /// The last value over and over: the tracker has gone and SteamVR does not say so.
    Still,
    /// To the right and up, in degrees, as the tracker has it.
    At([f32; 2]),
}

impl Seen {
    pub fn word(&self) -> &'static str {
        match self {
            Seen::Nothing => "no gaze from SteamVR",
            Seen::Still => "the gaze stands still",
            Seen::At(_) => "working",
        }
    }
}

/// An eye never holds quite still: the same value for this long is no gaze.
const STILL: f32 = 1.0;
/// Closed for a blink, an eye is still taken to look where it did.
const BLINK: f32 = 0.35;

/// Tells a gaze from a stuck one, and smooths it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tracker {
    raw: Option<[f32; 2]>,
    /// Seconds since it last changed, and since there last was one.
    same: f32,
    gone: f32,
    at: Option<[f32; 2]>,
}

impl Tracker {
    pub fn step(&mut self, secs: f32, new: Option<[f32; 2]>) -> Seen {
        let new = new.filter(|v| v.iter().all(|c| c.is_finite()));
        match new {
            Some(v) => {
                self.gone = 0.0;
                self.same = if self.raw == Some(v) { self.same + secs } else { 0.0 };
                self.raw = Some(v);
                let was = self.at.unwrap_or(v);
                let far = (v[0] - was[0]).hypot(v[1] - was[1]);
                // It jumps when you look elsewhere, and is only smoothed while it rests.
                let k = if far > 3.0 { 1.0 } else { 1.0 - (-secs / 0.06).exp() };
                self.at = Some([was[0] + (v[0] - was[0]) * k, was[1] + (v[1] - was[1]) * k]);
            }
            None => {
                self.gone += secs;
                if self.gone > BLINK {
                    *self = Tracker { gone: self.gone, ..Tracker::default() };
                }
            }
        }
        match self.at {
            Some(_) if self.same >= STILL => Seen::Still,
            Some(at) => Seen::At(at),
            None => Seen::Nothing,
        }
    }
}

/// The page "VR", section "Eye tracking".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    pub on: bool,
    /// Also what stands in the middle, not only the sides.
    pub all: bool,
    /// How long you look at it before it grows, in seconds.
    pub after: f32,
    /// How large it gets, how many degrees it comes in from its side, and how much clearer it is, 0 to 1.
    pub times: f32,
    pub inward: f32,
    pub clear: f32,
    /// A ring where you look.
    pub ring: bool,
    /// What the eye check found: so many degrees are added, after the gaze was stretched by so much.
    pub shift: [f32; 2],
    pub stretch: [f32; 2],
}

impl Default for Wish {
    fn default() -> Self {
        Wish { on: false, all: false, after: 0.5, times: 1.35, inward: 5.0, clear: 0.6, ring: false, shift: [0.0; 2], stretch: [1.0; 2] }
    }
}

/// More than this, in degrees, is nothing to make up for: the headset's own calibration is off. The sliders end there too.
pub const MOST: f32 = 10.0;

impl Wish {
    pub fn sane(mut self) -> Self {
        let d = Wish::default();
        let keep = |v: &mut f32, low: f32, high: f32, or: f32| *v = if v.is_finite() { v.clamp(low, high) } else { or };
        keep(&mut self.after, 0.1, 3.0, d.after);
        keep(&mut self.times, 1.0, 2.0, d.times);
        keep(&mut self.inward, 0.0, 25.0, d.inward);
        keep(&mut self.clear, 0.0, 1.0, d.clear);
        for n in 0..2 {
            keep(&mut self.shift[n], -MOST, MOST, 0.0);
            keep(&mut self.stretch[n], 0.5, 2.0, 1.0);
        }
        self
    }

    /// The tracker's value put right.
    pub fn right(&self, at: [f32; 2]) -> [f32; 2] {
        [at[0] * self.stretch[0] + self.shift[0], at[1] * self.stretch[1] + self.shift[1]]
    }

    fn takes(&self, spot: usize) -> bool {
        match spot {
            visor::LEFT | visor::RIGHT | visor::CRAFT | visor::HEIGHT | visor::CARDS | visor::TALK => true,
            // It fills the view already when it comes.
            visor::CALL => false,
            _ => self.all,
        }
    }
}

/// How the parts stand with your gaze: what the visor is put together with.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Looked {
    /// How far each part has grown, 0 to 1.
    pub grown: [f32; SPOTS.len()],
    pub times: f32,
    pub inward: f32,
    pub clear: f32,
    /// Where a ring marks your gaze, in the picture's points, and in which colour.
    pub ring: Option<[f32; 2]>,
}

/// Where each part was put in the picture: left, top, width, height.
pub type Places = [Option<[f32; 4]>; SPOTS.len()];

/// So far beside a part still counts as looking at it, in degrees; more once it has grown.
const BESIDE: f32 = 1.5;
const BESIDE_GROWN: f32 = 4.0;
/// Looking away for less than this leaves it large.
const AWAY: f32 = 0.35;
const GROWS: f32 = 0.22;
const SHRINKS: f32 = 0.3;

/// Which part you look at, and since when.
#[derive(Clone, Copy, Debug, Default)]
pub struct Focus {
    on: Option<usize>,
    next: Option<usize>,
    since: f32,
    away: f32,
    grown: [f32; SPOTS.len()],
}

impl Focus {
    /// `at` is where you look and `places` is where the parts are, both in the picture's points, `per` of them to a
    /// degree. True while something changes.
    pub fn step(&mut self, secs: f32, at: Option<[f32; 2]>, places: &Places, per: f32, wish: &Wish) -> bool {
        let looks_at = |n: usize, beside: f32| {
            let ([x, y], Some([left, top, w, h])) = (at?, places[n]) else { return None };
            let out = [left - x, x - left - w, top - y, y - top - h].into_iter().fold(0.0f32, f32::max);
            (out <= beside * per).then_some(out)
        };
        let still = self.on.is_some_and(|n| wish.on && wish.takes(n) && looks_at(n, BESIDE_GROWN).is_some());
        let hit = if still { self.on } else {
            (0..SPOTS.len()).filter(|n| wish.on && wish.takes(*n)).filter_map(|n| looks_at(n, BESIDE).map(|out| (out, n))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|h| h.1)
        };
        if still {
            (self.away, self.next, self.since) = (0.0, None, 0.0);
        } else {
            self.away += secs;
            if self.away >= AWAY {
                self.on = None;
            }
            if hit.is_some() && hit == self.next {
                self.since += secs;
            } else if hit.is_some() || self.since <= secs {
                (self.next, self.since) = (hit, 0.0);
            } else {
                // A glance beside it takes back what was gathered, not all of it at once.
                self.since -= secs * 2.0;
            }
            if self.next.is_some() && self.since >= wish.after {
                (self.on, self.next, self.since, self.away) = (self.next, None, 0.0, 0.0);
            }
        }
        let was = self.grown;
        for (n, g) in self.grown.iter_mut().enumerate() {
            *g = if self.on == Some(n) { (*g + secs / GROWS).min(1.0) } else { (*g - secs / SHRINKS).max(0.0) };
        }
        was != self.grown
    }

    pub fn grown(&self) -> [f32; SPOTS.len()] {
        self.grown.map(|k| k * k * (3.0 - 2.0 * k))
    }
}

/// Where the dots of the eye check stand, in degrees to the right and up. The first one also gets you there.
pub const DOTS: [[f32; 2]; 6] = [[0.0, 0.0], [-18.0, 0.0], [18.0, 0.0], [0.0, 11.0], [0.0, -11.0], [0.0, 0.0]];
/// How long you have to find a dot, and how long it is measured then.
const FIND: f32 = 0.9;
const MEASURE: f32 = 0.9;
/// So many degrees around their middle most values have to lie.
const LOOSE: f32 = 2.5;

/// What the eye check found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Found {
    /// What to put right, and by how many degrees it is still off then on average.
    Good { shift: [f32; 2], stretch: [f32; 2], left: f32 },
    NoGaze,
    /// The gaze did not come to rest, or did not follow the dots.
    Unsteady,
}

/// Five dots to look at, one after the other.
#[derive(Clone, Debug, Default)]
pub struct Check {
    n: usize,
    t: f32,
    again: bool,
    values: Vec<[f32; 2]>,
    /// Where the dot was and where the tracker had it.
    pairs: Vec<([f32; 2], [f32; 2])>,
}

fn middle(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

impl Check {
    /// The dot that shows now, and how much of its time is left, 1 to 0.
    pub fn dot(&self) -> (usize, f32) {
        (self.n.min(DOTS.len() - 1), (1.0 - self.t / (FIND + MEASURE)).clamp(0.0, 1.0))
    }

    /// `at` is the gaze as the tracker has it, `dot` is where the dot stands as seen from your head.
    pub fn step(&mut self, secs: f32, at: Option<[f32; 2]>, dot: [f32; 2]) -> Option<Found> {
        self.t += secs;
        if self.t >= FIND {
            self.values.extend(at);
        }
        if self.t < FIND + MEASURE {
            return None;
        }
        self.t = 0.0;
        let values = std::mem::take(&mut self.values);
        if values.len() < 8 {
            return Some(Found::NoGaze);
        }
        let mid = [0, 1].map(|n| middle(values.iter().map(|v| v[n]).collect()));
        let off = middle(values.iter().map(|v| (v[0] - mid[0]).hypot(v[1] - mid[1])).collect());
        if off > LOOSE {
            // Once more, but not for ever.
            return if std::mem::replace(&mut self.again, true) { Some(Found::Unsteady) } else { None };
        }
        self.again = false;
        self.pairs.push((dot, mid));
        self.n += 1;
        (self.n >= DOTS.len()).then(|| fit(&self.pairs))
    }
}

/// The straight line that brings the tracker's values nearest to where the dots were, for each direction by itself.
fn fit(pairs: &[(/* the dot */ [f32; 2], /* the tracker */ [f32; 2])]) -> Found {
    let n = pairs.len() as f32;
    let (mut shift, mut stretch) = ([0.0; 2], [1.0; 2]);
    for i in 0..2 {
        let (dot, eye) = (pairs.iter().map(|p| p.0[i]).sum::<f32>() / n, pairs.iter().map(|p| p.1[i]).sum::<f32>() / n);
        let spread = pairs.iter().map(|p| (p.1[i] - eye).powi(2)).sum::<f32>();
        let along = pairs.iter().map(|p| (p.1[i] - eye) * (p.0[i] - dot)).sum::<f32>();
        if spread < 1.0 || !(0.5..=2.0).contains(&(along / spread)) {
            return Found::Unsteady;
        }
        stretch[i] = along / spread;
        shift[i] = dot - eye * stretch[i];
    }
    let w = Wish { shift, stretch, ..Wish::default() };
    let left = pairs.iter().map(|(dot, eye)| { let a = w.right(*eye); (a[0] - dot[0]).hypot(a[1] - dot[1]) }).sum::<f32>() / n;
    if left > 4.0 || shift.iter().any(|v| v.abs() > MOST) { Found::Unsteady } else { Found::Good { shift, stretch, left } }
}

/// The game's own two values for its eye cursor, in radians, as they are typed into its console.
pub fn for_the_game(shift: [f32; 2]) -> [String; 2] {
    let v = |d: f32| { let v = d.to_radians(); if v.abs() < 0.0005 { "0".to_owned() } else { format!("{v:.3}") } };
    [format!("r_StereoEyeTrackingCalibrationX {}", v(shift[0])), format!("r_StereoEyeTrackingCalibrationY {}", v(shift[1]))]
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAT: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

    #[test]
    fn a_point_of_an_eyes_picture_becomes_a_direction() {
        // Reaches 60 degrees outwards and 40 inwards, as the left eye does.
        let t = |d: f32| d.to_radians().tan();
        let left = Eye { reach: [-t(60.0), t(40.0), -t(45.0), t(45.0)], turn: FLAT };
        let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
        assert!(near(angles(left.ray([-1.0, 0.0])), [-60.0, 0.0]) && near(angles(left.ray([1.0, 0.0])), [40.0, 0.0]));
        assert!(angles(left.ray([0.0, 0.5]))[1] > 10.0, "up is up");
        let right = Eye { reach: [-t(40.0), t(60.0), -t(45.0), t(45.0)], ..left };
        // Straight ahead is not the middle of either eye's picture.
        let ahead = [[(t(60.0) - t(40.0)) / (t(60.0) + t(40.0)), 0.0], [-(t(60.0) - t(40.0)) / (t(60.0) + t(40.0)), 0.0]];
        assert!(near(both(&[left, right], ahead), [0.0, 0.0]), "{:?}", both(&[left, right], ahead));
        // A screen turned outwards by ten degrees looks ten degrees further out.
        let (s, c) = 10f32.to_radians().sin_cos();
        let canted = Eye { reach: [-1.0, 1.0, -1.0, 1.0], turn: [c, 0.0, s, 0.0, 0.0, 1.0, 0.0, 0.0, -s, 0.0, c, 0.0] };
        assert!(near(angles(canted.ray([0.0, 0.0])), [-10.0, 0.0]), "{:?}", angles(canted.ray([0.0, 0.0])));
    }

    #[test]
    fn a_stuck_tracker_is_told_from_a_gaze() {
        let mut t = Tracker::default();
        assert_eq!(t.step(0.01, None), Seen::Nothing);
        let mut last = Seen::Nothing;
        for n in 0..200 {
            last = t.step(0.01, Some([5.0 + (n % 7) as f32 * 0.02, 3.0]));
        }
        assert!(matches!(last, Seen::At([x, _]) if (x - 5.05).abs() < 0.1), "{last:?}");
        // A blink changes nothing, a longer one ends it.
        assert!(matches!((0..20).map(|_| t.step(0.01, None)).last(), Some(Seen::At(_))));
        assert_eq!((0..40).map(|_| t.step(0.01, None)).last(), Some(Seen::Nothing));
        for _ in 0..150 {
            last = t.step(0.01, Some([1.0, 1.0]));
        }
        assert_eq!(last, Seen::Still);
        assert!(matches!(t.step(0.01, Some([1.2, 1.0])), Seen::At(_)), "it is back at once");
        assert!(matches!(t.step(0.01, Some([f32::NAN, 1.0])), Seen::At(_)));
        // It is there at once after a jump.
        assert_eq!(t.step(0.01, Some([20.0, -8.0])), Seen::At([20.0, -8.0]));
    }

    fn places() -> Places {
        let mut p = Places::default();
        p[visor::LEFT] = Some([100.0, 800.0, 400.0, 200.0]);
        p[visor::RIGHT] = Some([1700.0, 800.0, 400.0, 200.0]);
        p[visor::MIDDLE] = Some([900.0, 900.0, 400.0, 100.0]);
        p
    }

    fn look(f: &mut Focus, secs: f32, at: Option<[f32; 2]>, wish: &Wish) {
        (0..(secs / 0.01).round() as usize).for_each(|_| { f.step(0.01, at, &places(), 24.0, wish); });
    }

    #[test]
    fn a_part_grows_after_a_moment_and_goes_back() {
        let wish = Wish { on: true, ..Wish::default() };
        let mut f = Focus::default();
        let right = Some([1900.0, 900.0]);
        look(&mut f, 0.4, right, &wish);
        assert_eq!(f.grown(), [0.0; 10], "a glance is not enough");
        look(&mut f, 0.4, right, &wish);
        assert_eq!((f.grown()[visor::RIGHT], f.grown()[visor::LEFT]), (1.0, 0.0));
        assert!(!f.step(0.01, right, &places(), 24.0, &wish), "at rest");
        // Just beside it stays, and so it does while you glance away.
        look(&mut f, 1.0, Some([1900.0, 740.0]), &wish);
        look(&mut f, 0.3, Some([600.0, 100.0]), &wish);
        assert_eq!(f.grown()[visor::RIGHT], 1.0);
        look(&mut f, 0.8, Some([600.0, 100.0]), &wish);
        assert_eq!(f.grown(), [0.0; 10]);
        // The middle only if you want that too, and nothing while it is off.
        look(&mut f, 2.0, Some([1100.0, 950.0]), &wish);
        assert_eq!(f.grown(), [0.0; 10]);
        look(&mut f, 2.0, Some([1100.0, 950.0]), &Wish { all: true, ..wish });
        assert_eq!(f.grown()[visor::MIDDLE], 1.0);
        look(&mut f, 2.0, Some([1100.0, 950.0]), &Wish { on: false, ..wish });
        assert_eq!(f.grown(), [0.0; 10]);
    }

    #[test]
    fn from_one_side_to_the_other_only_one_is_large() {
        let wish = Wish { on: true, after: 0.2, ..Wish::default() };
        let mut f = Focus::default();
        look(&mut f, 1.0, Some([300.0, 900.0]), &wish);
        assert_eq!(f.grown()[visor::LEFT], 1.0);
        look(&mut f, 1.0, Some([1900.0, 900.0]), &wish);
        assert_eq!((f.grown()[visor::LEFT], f.grown()[visor::RIGHT]), (0.0, 1.0));
        look(&mut f, 1.0, None, &wish);
        assert_eq!(f.grown(), [0.0; 10], "eyes closed or no gaze");
    }

    /// Looks at the dots with a tracker that is off by this much.
    fn run(wrong: impl Fn([f32; 2], usize) -> Option<[f32; 2]>) -> Found {
        let mut c = Check::default();
        for n in 0..5_000 {
            let dot = DOTS[c.dot().0];
            if let Some(f) = c.step(0.01, wrong(dot, n), dot) {
                return f;
            }
        }
        panic!("it never ends");
    }

    #[test]
    fn the_eye_check_finds_what_is_off() {
        let noise = |n: usize| (n % 5) as f32 * 0.2 - 0.4;
        let f = run(|[x, y], n| Some([x * 0.9 - 2.0 + noise(n), y * 1.1 + 1.5 + noise(n + 2)]));
        let Found::Good { shift, stretch, left } = f else { panic!("{f:?}") };
        assert!((shift[0] - 2.22).abs() < 0.3 && (shift[1] + 1.36).abs() < 0.3 && left < 0.5, "{shift:?} {left}");
        assert!((stretch[0] - 1.11).abs() < 0.05 && (stretch[1] - 0.91).abs() < 0.05, "{stretch:?}");
        let w = Wish { shift, stretch, ..Wish::default() };
        assert!((w.right([-2.0, 1.5])[0]).abs() < 0.3 && w.right([-2.0, 1.5])[1].abs() < 0.3);
        assert_eq!(run(|_, _| None), Found::NoGaze);
        assert!(matches!(run(|[x, y], n| Some([x + noise(n), y - 9.5])), Found::Good { .. }));
        assert_eq!(run(|[x, y], n| Some([x - 3.0 + noise(n), y - 12.0])), Found::Unsteady, "too much to make up for");
        assert_eq!(run(|_, n| Some([(n * 37 % 40) as f32, (n * 53 % 30) as f32])), Found::Unsteady);
        assert_eq!(run(|_, n| Some([noise(n), noise(n)])), Found::Unsteady, "looking straight ahead all the time");
        assert_eq!(run(|[x, y], n| Some([-x + noise(n), y])), Found::Unsteady, "the wrong way round");
    }

    #[test]
    fn the_games_values_are_radians() {
        assert_eq!(for_the_game([2.0, -0.6]), ["r_StereoEyeTrackingCalibrationX 0.035", "r_StereoEyeTrackingCalibrationY -0.010"]);
        assert_eq!(for_the_game([0.0, -0.01])[1], "r_StereoEyeTrackingCalibrationY 0");
    }
}
