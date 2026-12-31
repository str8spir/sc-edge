//! The boxes the headset shows, put together into one picture: the newest talk on top, then alerts, then what the
//! craft is doing, then the keyboard, then the strip at the bottom.

use super::gaze::{self, Check, Focus, Found, Looked, Places, Seen, Tracker, Wish};
use super::visor::{self, Moving, Power, Set};
use crate::draw::{live::together, visor::Rim, Picture};
use crate::extras::stage::{self as extra, BOXES};
use std::sync::Arc;
use std::time::{Duration, Instant};

const GAP: usize = 14;
/// The headset's picture grows by this many pixels at a time.
const STEP: usize = 64;
/// What it has over the strip from the start: most boxes fit in there.
const OVER: usize = 256;

type One = Option<Arc<Picture>>;

/// Each box by itself, as the visor spreads them out. Cheap to copy.
#[derive(Clone, Default)]
pub struct Boxes {
    /// The HUD, in the order of `draw::PARTS`.
    pub parts: [One; 4],
    /// The craft, the height, and the call to pull up.
    pub live: [One; 3],
    pub extras: [One; BOXES],
    pub alert: One,
    pub talk: One,
    pub keys: One,
    pub rim: Option<Arc<Rim>>,
    pub heading: One,
}

impl Boxes {
    /// Takes from the other what it has nothing of itself.
    fn filled(&mut self, by: &Boxes) {
        let mine = self.parts.iter_mut().chain(&mut self.live).chain(&mut self.extras).chain([&mut self.talk, &mut self.heading]);
        let theirs = by.parts.iter().chain(&by.live).chain(&by.extras).chain([&by.talk, &by.heading]);
        for (to, from) in mine.zip(theirs) {
            if to.is_none() {
                to.clone_from(from);
            }
        }
    }
}

#[derive(Default)]
pub struct Stage {
    strip: Option<Picture>,
    live: Option<Picture>,
    boxes: Boxes,
    test: Option<(Picture, Instant)>,
    /// Until when what was just said stands there: it would be in your view for good otherwise.
    talk_until: Option<Instant>,
    full: f32,
    version: u64,
    /// The room the headset's picture has: across, up, and how much of that is the strip's place.
    room: [usize; 3],
    pub visor: Set,
    /// The helmet is on, as far as is known, and the HUD is not hidden.
    helmet: bool,
    power: Power,
    /// When the visor last moved on.
    at: Option<Instant>,
    /// A visor to look at without the game, and until when.
    sample: Option<(Boxes, Instant)>,
    /// While you set it up: how it is now, and what is being moved. `filled` stands in for what has nothing to show.
    edit: Option<(Set, Moving)>,
    filled: Boxes,
    /// The size its parts are drawn for, beside the headset's own; 0 while nobody said.
    drawn: f32,
    pub wish: Wish,
    eyes: Eyes,
}

/// What your eyes have to do with it.
#[derive(Default)]
struct Eyes {
    tracker: Tracker,
    /// What the headset last said, for whoever takes the next step.
    new: Option<Option<[f32; 2]>>,
    /// When it last did, and when the ring or a dot was last moved.
    heard: Option<Instant>,
    marked: Option<Instant>,
    at: Option<Instant>,
    seen: Seen,
    /// There was a gaze at some time.
    ever: bool,
    focus: Focus,
    looked: Looked,
    places: Places,
    /// Until when the ring shows and the parts react, whatever the settings say; and since when, for eyes that only pretend.
    test: Option<(Instant, Instant)>,
    check: Option<Checking>,
    found: Option<Found>,
}

/// The eye check: first the words, then the dots, then the words with what came of it.
struct Checking {
    since: Instant,
    words: Arc<Picture>,
    accent: [u8; 3],
    dots: Option<Check>,
    /// When it goes away again.
    until: Option<Instant>,
}

/// How long you have to read what the eye check wants from you, and what it found.
const READ: f32 = 4.0;
const RESULT: f32 = 14.0;
/// Every move of the ring takes a whole new picture: beside the game it moves ten times a second, on trial twenty.
const RING: Duration = Duration::from_millis(100);
const ON_TRIAL: Duration = Duration::from_millis(50);
/// Not a word from the headset for so long, and SteamVR has closed.
const SILENT: Duration = Duration::from_millis(600);

/// What is to be seen now.
pub struct Frame {
    pub picture: Option<Picture>,
    /// How wide a whole strip is, in the picture's pixels: what the width setting stands for.
    pub full: f32,
    /// How high the strip is, so that it stays where it is when something comes up above it.
    pub base: usize,
    /// It is the visor, which goes around you.
    pub visor: bool,
    /// Where each part of it is.
    pub places: Places,
}

/// What to make the next picture of. The visor is put together after the lock is let go: it takes a while.
pub enum Next {
    Plain(Frame),
    Visor(Box<Look>),
}

pub struct Look {
    boxes: Boxes,
    set: Set,
    power: Power,
    moving: Option<Moving>,
    drawn: f32,
    looked: Looked,
    dot: Option<visor::Dot>,
}

impl Next {
    pub fn frame(self, bend: impl Fn(&Set) -> f32) -> Frame {
        match self {
            Next::Plain(f) => f,
            Next::Visor(l) => {
                let (picture, places) = visor::laid_out(&l.boxes, &l.set, l.power, bend(&l.set), l.moving.as_ref(), l.drawn, &l.looked, l.dot).unzip();
                Frame { picture, full: l.set.points().0 as f32, base: 0, visor: true, places: places.unwrap_or_default() }
            }
        }
    }
}

impl Stage {
    fn set<T: PartialEq>(slot: &mut Option<T>, new: Option<T>, version: &mut u64) {
        if *slot != new {
            *slot = new;
            *version += 1;
        }
    }

    pub fn strip(&mut self, picture: Option<Picture>, full: f32) {
        if self.full != full {
            self.full = full;
            self.room = [0; 3];
            self.version += 1;
        }
        Self::set(&mut self.strip, picture, &mut self.version);
    }

    /// The HUD's parts for the visor.
    pub fn parts(&mut self, parts: [Option<Picture>; 4]) {
        for (to, new) in self.boxes.parts.iter_mut().zip(parts) {
            Self::set(to, new.map(Arc::new), &mut self.version);
        }
    }

    pub fn alert(&mut self, picture: Option<Picture>) {
        Self::set(&mut self.boxes.alert, picture.map(Arc::new), &mut self.version);
    }

    pub fn keys(&mut self, picture: Option<Picture>) {
        Self::set(&mut self.boxes.keys, picture.map(Arc::new), &mut self.version);
    }

    /// The craft, the height and the call, each by itself.
    pub fn live(&mut self, all: [Option<Picture>; 3]) {
        let was = self.version;
        for (to, new) in self.boxes.live.iter_mut().zip(all) {
            Self::set(to, new.map(Arc::new), &mut self.version);
        }
        if self.version != was {
            let below: Vec<Picture> = self.boxes.live[..2].iter().flatten().map(|p| (**p).clone()).collect();
            self.live = together(&below, self.boxes.live[2].as_deref().cloned(), 40);
        }
    }

    pub fn extra(&mut self, n: usize, picture: Option<Picture>) {
        Self::set(&mut self.boxes.extras[n], picture.map(Arc::new), &mut self.version);
    }

    pub fn rim(&mut self, rim: Rim) {
        self.boxes.rim = Some(Arc::new(rim));
        self.version += 1;
    }

    pub fn heading(&mut self, picture: Option<Picture>) {
        Self::set(&mut self.boxes.heading, picture.map(Arc::new), &mut self.version);
    }

    /// Whether the helmet is on; with the HUD hidden the visor is off as well.
    pub fn helmet(&mut self, on: bool) {
        self.helmet = on;
    }

    pub fn setup(&mut self, set: Set) {
        if self.visor != set {
            self.visor = set;
            self.version += 1;
        }
    }

    /// The visor as it is being set up, or `None` once that is over.
    pub fn edit(&mut self, new: Option<(Set, Moving)>) {
        if new.is_none() {
            self.filled = Boxes::default();
        }
        let key = |e: &Option<(Set, Moving)>| e.as_ref().map(|(set, m)| (*set, m.spot, Arc::as_ptr(&m.words)));
        if key(&new) != key(&self.edit) {
            self.version += 1;
        }
        self.edit = new;
    }

    /// Examples for the parts that have nothing to show while you set it up.
    pub fn fill(&mut self, boxes: Boxes) {
        self.filled = boxes;
        self.version += 1;
    }

    pub fn drawn(&mut self, size: f32) {
        if self.drawn != size {
            self.drawn = size;
            self.version += 1;
        }
    }

    pub fn drawn_size(&self) -> f32 {
        if self.drawn > 0.0 { self.drawn } else { 1.0 }
    }

    /// The visor's settings as they show now.
    pub fn now(&self) -> Set {
        self.edit.as_ref().map_or(self.visor, |e| e.0)
    }

    /// What the headset says of your eyes now, in degrees to the right and up; `None` if it says nothing.
    pub fn eyes(&mut self, at: Option<[f32; 2]>) {
        self.eyes.new = Some(at);
    }

    /// Whether anything wants to know where you look.
    pub fn wants_eyes(&self) -> bool {
        self.wish.on || self.eyes.test.is_some() || self.eyes.check.is_some()
    }

    pub fn sharper(&self) -> f32 {
        if self.wish.on && self.visor.on && self.eyes.ever || self.eyes.test.is_some() { self.wish.times.clamp(1.0, 1.6) } else { 1.0 }
    }

    pub fn seen(&self) -> Seen {
        self.eyes.seen
    }

    /// Where the parts are in the picture that shows.
    pub fn placed(&mut self, places: Places) {
        self.eyes.places = places;
    }

    /// Lets the parts react until then, with the ring that shows where you look. Without a gaze it is acted out.
    pub fn try_eyes(&mut self, now: Instant, until: Instant) {
        self.eyes.test = Some((now, until));
    }

    /// Starts the eye check. `words` say what to do.
    pub fn check(&mut self, now: Instant, words: Picture, accent: [u8; 3]) {
        self.eyes.check = Some(Checking { since: now, words: words.into(), accent, dots: None, until: None });
        self.eyes.found = None;
        self.version += 1;
    }

    pub fn checking(&self) -> bool {
        self.eyes.check.is_some()
    }

    /// What the eye check found, once.
    pub fn found(&mut self) -> Option<Found> {
        self.eyes.found.take()
    }

    /// The words with what came of the eye check, to stay a while.
    pub fn told(&mut self, now: Instant, words: Picture) {
        if let Some(c) = &mut self.eyes.check {
            (c.words, c.dots, c.until) = (words.into(), None, Some(now + Duration::from_secs_f32(RESULT)));
            self.version += 1;
        }
    }

    /// Where you look, and what that does to the parts.
    fn look(&mut self, now: Instant) {
        let secs = self.eyes.at.replace(now).map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32()).min(0.2);
        if !self.wants_eyes() && self.eyes.looked == Looked::default() {
            self.eyes.seen = Seen::Nothing;
            self.eyes.tracker = Tracker::default();
            return;
        }
        let set = self.now();
        let e = &mut self.eyes;
        if let Some(new) = e.new.take() {
            e.heard = Some(now);
            e.seen = e.tracker.step(secs, new);
            e.ever |= matches!(e.seen, Seen::At(_));
        }
        if e.heard.is_some_and(|t| now.saturating_duration_since(t) >= SILENT) {
            (e.seen, e.tracker, e.heard) = (Seen::Nothing, Tracker::default(), None);
        }
        let due = |every: Duration| e.marked.is_none_or(|t| now.saturating_duration_since(t) >= every);
        let (ring_due, dot_due) = (due(if e.test.is_some() { ON_TRIAL } else { RING }), due(ON_TRIAL));
        let raw = if let Seen::At(at) = e.seen { Some(at) } else { None };
        if let Some(c) = &mut e.check {
            if dot_due && c.dots.is_some() {
                e.marked = Some(now);
                self.version += 1;
            }
            if c.until.is_some_and(|t| now >= t) {
                e.check = None;
                self.version += 1;
            } else if c.dots.is_none() && c.until.is_none() && now.saturating_duration_since(c.since).as_secs_f32() >= READ {
                c.dots = Some(Check::default());
            } else if let Some(d) = &mut c.dots {
                let dot = gaze::DOTS[d.dot().0];
                if let Some(f) = d.step(secs, raw, visor::seen_at(&set, visor::point_at(&set, dot))) {
                    // The words with it are drawn elsewhere, and come at once.
                    (e.found, c.dots, c.until) = (Some(f), None, Some(now + Duration::from_secs(3)));
                }
            }
        }
        let trying = e.test.filter(|t| now < t.1);
        if trying.is_none() {
            e.test = None;
        }
        let free = self.edit.is_none() && e.check.is_none();
        let wish = Wish { on: free && (self.wish.on || trying.is_some()), ..self.wish };
        let per = set.points().2;
        let mut at = raw.map(|at| visor::point_at(&set, self.wish.right(at)));
        if let (None, Some((since, _))) = (at, trying) {
            at = acted(now.saturating_duration_since(since).as_secs_f32(), &e.places);
        }
        let moved = e.focus.step(secs, at, &e.places, per, &wish);
        let ring = at.filter(|_| wish.on && (wish.ring || trying.is_some()));
        let looked = Looked { grown: e.focus.grown(), times: wish.times, inward: wish.inward, clear: wish.clear, ring };
        let looked = if looked.ring.is_none() && looked.grown.iter().all(|g| *g == 0.0) { Looked::default() } else { looked };
        // The ring does not need every hair's breadth. It comes and goes at once.
        let far = |a: Option<[f32; 2]>, b: Option<[f32; 2]>| match (a, b) {
            (Some(a), Some(b)) => (a[0] - b[0]).hypot(a[1] - b[1]) > per * 0.3 && ring_due,
            (a, b) => a != b,
        };
        if moved || far(looked.ring, e.looked.ring) || (looked.grown, looked.times, looked.inward, looked.clear) != (e.looked.grown, e.looked.times, e.looked.inward, e.looked.clear) {
            e.looked = looked;
            e.marked = Some(now);
            self.version += 1;
        }
    }

    pub fn test(&mut self, picture: Picture, until: Instant) {
        self.test = Some((picture, until));
        self.version += 1;
    }

    /// Shows a visor with these in it for a while.
    pub fn sample(&mut self, boxes: Boxes, until: Instant) {
        self.sample = Some((Boxes { rim: self.boxes.rim.clone(), ..boxes }, until));
        self.power = Power::default();
        self.version += 1;
    }

    pub fn talk(&mut self, new: Option<(Picture, Instant)>) {
        self.talk_until = new.as_ref().map(|t| t.1);
        Self::set(&mut self.boxes.talk, new.map(|t| Arc::new(t.0)), &mut self.version);
    }

    /// Goes up with every change. Also ends the test sample and the talk when their time is up, and moves the visor on.
    pub fn version(&mut self, now: Instant) -> u64 {
        if self.talk_until.is_some_and(|t| now >= t) {
            self.talk(None);
        }
        if self.test.as_ref().is_some_and(|t| now >= t.1) {
            self.test = None;
            self.version += 1;
        }
        self.look(now);
        let secs = self.at.replace(now).map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32()).min(0.2);
        let on = match &self.sample {
            Some((_, until)) => now < *until,
            None => self.edit.is_some() || self.eyes.check.is_some() || self.visor.on && self.helmet,
        };
        if self.power.step(on, secs) {
            self.version += 1;
        }
        if self.sample.is_some() && !on && self.power.away() {
            self.sample = None;
            self.version += 1;
        }
        self.version
    }

    /// The visor, on its way or there; `None` while the ordinary HUD or nothing is up.
    fn visor(&self) -> Option<Next> {
        if self.power.away() {
            return None;
        }
        let mut boxes = self.sample.as_ref().map_or(&self.boxes, |s| &s.0).clone();
        if self.edit.is_some() {
            boxes.filled(&self.filled);
        }
        let mut moving = self.edit.as_ref().map(|e| e.1.clone());
        let mut dot = None;
        if let Some(c) = &self.eyes.check {
            // Nothing else to look at meanwhile.
            boxes = Boxes { rim: boxes.rim, ..Boxes::default() };
            match &c.dots {
                Some(d) => dot = Some((gaze::DOTS[d.dot().0], d.dot().1)),
                None => moving = Some(Moving { spot: None, words: c.words.clone(), accent: c.accent }),
            }
        }
        Some(Next::Visor(Box::new(Look { boxes, set: Set { on: true, ..self.now() }, power: self.power, moving, drawn: self.drawn_size(), looked: self.eyes.looked, dot })))
    }

    /// The same in a picture that keeps its size: it only ever grows, so that the headset has nothing to move or
    /// stretch when a box comes or goes. The HUD stands at its bottom, and rows come and go above.
    pub fn steady(&mut self) -> Next {
        if let Some(v) = self.visor() {
            return v;
        }
        let f = self.plain();
        let Some(p) = f.picture else { return Next::Plain(f) };
        let up = |n: usize| n.div_ceil(STEP) * STEP;
        let [w, h, base] = &mut self.room;
        *base = up(f.base).max(*base);
        (*w, *h) = (up(p.w).max(*w), up(p.h).max(*base + OVER).max(*h));
        let mut rgba = vec![0; *w * *h * 4];
        let (x, y) = ((*w - p.w) / 2, *h - p.h);
        for row in 0..p.h {
            let to = ((y + row) * *w + x) * 4;
            rgba[to..to + p.w * 4].copy_from_slice(&p.rgba[row * p.w * 4..(row + 1) * p.w * 4]);
        }
        Next::Plain(Frame { picture: Some(Picture { w: *w, h: *h, rgba }), full: f.full, base: *base, visor: false, places: Places::default() })
    }

    pub fn frame(&self) -> Next {
        self.visor().unwrap_or_else(|| Next::Plain(self.plain()))
    }

    fn plain(&self) -> Frame {
        let b = &self.boxes;
        // With the visor gone only what warns or answers stays, unless the ordinary HUD stands in for it.
        let bare = self.visor.on && !self.visor.plain;
        let x = |n: usize| b.extras[n].as_deref().filter(|_| !bare);
        let beside: Vec<&Picture> = [extra::CARDS, extra::ARCS, extra::SIDE].into_iter().filter_map(x).collect();
        let row = (!beside.is_empty()).then(|| together(&beside.into_iter().cloned().collect::<Vec<_>>(), None, 30)).flatten();
        let live = if bare { b.live[2].as_deref() } else { self.live.as_ref() };
        let parts: Vec<&Picture> = [self.test.as_ref().map(|t| &t.0), b.talk.as_deref(), x(extra::LAMPS), b.alert.as_deref(), x(extra::NAME), row.as_ref(), live, b.keys.as_deref(), self.strip.as_ref().filter(|_| !bare)]
            .into_iter()
            .flatten()
            .filter(|p| p.w > 0 && p.h > 0)
            .collect();
        let full = if self.full > 0.0 { self.full } else { parts.iter().map(|p| p.w).max().unwrap_or(1) as f32 };
        let base = self.strip.as_ref().filter(|_| !bare).map_or(0, |p| p.h);
        if parts.is_empty() {
            return Frame { picture: None, full, base, visor: false, places: Places::default() };
        }
        let w = parts.iter().map(|p| p.w).max().unwrap_or(0);
        let h = parts.iter().map(|p| p.h).sum::<usize>() + GAP * (parts.len() - 1);
        let mut rgba = vec![0; w * h * 4];
        let mut y = 0;
        for p in parts {
            let x = (w - p.w) / 2;
            for row in 0..p.h {
                let to = ((y + row) * w + x) * 4;
                rgba[to..to + p.w * 4].copy_from_slice(&p.rgba[row * p.w * 4..(row + 1) * p.w * 4]);
            }
            y += p.h + GAP;
        }
        Frame { picture: Some(Picture { w, h, rgba }), full, base, visor: false, places: Places::default() }
    }
}

/// Eyes for a look at it without a headset that has any: they go from one part to the next, and between them to the
/// middle.
fn acted(secs: f32, places: &Places) -> Option<[f32; 2]> {
    let all: Vec<[f32; 2]> = [visor::RIGHT, visor::LEFT, visor::CARDS, visor::CRAFT, visor::TALK, visor::HEIGHT].into_iter().filter_map(|n| places[n]).map(|[x, y, w, h]| [x + w / 2.0, y + h / 2.0]).collect();
    let turn = (secs / 2.6) as usize;
    (secs % 2.6 > 0.5).then(|| all.get(turn % all.len().max(1)).copied()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(n: Next) -> Frame {
        n.frame(|_| 0.0)
    }

    fn solid(w: usize, h: usize, v: u8) -> Picture {
        Picture { w, h, rgba: vec![v; w * h * 4] }
    }

    #[test]
    fn boxes_stack_with_the_strip_at_the_bottom() {
        let mut s = Stage::default();
        assert!(of(s.frame()).picture.is_none());
        s.strip(Some(solid(8, 2, 9)), 8.0);
        s.alert(Some(solid(4, 1, 7)));
        let f = of(s.frame());
        let p = f.picture.unwrap();
        assert_eq!((p.w, p.h, f.base), (8, 1 + GAP + 2, 2));
        assert_eq!((p.rgba[0], p.rgba[2 * 4]), (0, 7), "the alert is centred on top");
        assert_eq!(p.rgba[(p.h - 1) * p.w * 4], 9);
    }

    #[test]
    fn the_headsets_picture_keeps_its_size_and_the_strip_its_place() {
        let mut s = Stage::default();
        s.strip(Some(solid(200, 100, 9)), 200.0);
        let f = of(s.steady());
        let one = f.picture.unwrap();
        assert_eq!((one.w, one.h, f.base), (256, 384, 128));
        // How far from the bottom, counted from 1.
        let line = |p: &Picture, v: u8| (0..p.h).rev().filter(|y| p.rgba[(y * p.w + p.w / 2) * 4] == v).map(|y| p.h - y).collect::<Vec<_>>();
        assert_eq!(line(&one, 9), (1..=100).collect::<Vec<_>>());
        s.alert(Some(solid(60, 40, 7)));
        let f = of(s.steady());
        let two = f.picture.unwrap();
        assert_eq!((two.w, two.h, f.base), (256, 384, 128), "it fits");
        assert_eq!(line(&two, 9), line(&one, 9));
        assert_eq!(line(&two, 7), (101 + GAP..=140 + GAP).collect::<Vec<_>>());
        s.talk(Some((solid(300, 400, 3), Instant::now())));
        let f = of(s.steady());
        assert_eq!((f.picture.map(|p| (p.w, p.h)), f.base), (Some((320, 576)), 128), "one that does not fit");
        s.talk(None);
        s.alert(None);
        // A lower strip stands on the same line.
        s.strip(Some(solid(200, 60, 5)), 200.0);
        let f = of(s.steady());
        assert_eq!((f.picture.as_ref().map(|p| (p.w, p.h)), f.base), (Some((320, 576)), 128), "it does not shrink back");
        assert_eq!(line(&f.picture.unwrap(), 5), (1..=60).collect::<Vec<_>>());
        // Another scale starts afresh.
        s.strip(Some(solid(60, 30, 5)), 64.0);
        assert_eq!(of(s.steady()).picture.map(|p| (p.w, p.h)), Some((64, 64 + OVER)));
        s.strip(None, 64.0);
        assert!(of(s.steady()).picture.is_none());
    }

    #[test]
    fn the_same_picture_again_is_no_change_and_a_test_ends() {
        let mut s = Stage::default();
        let now = Instant::now();
        s.strip(Some(solid(2, 2, 1)), 2.0);
        let v = s.version(now);
        s.strip(Some(solid(2, 2, 1)), 2.0);
        assert_eq!(s.version(now), v);
        s.test(solid(2, 2, 5), now + Duration::from_secs(1));
        let during = s.version(now);
        assert!(during > v);
        assert!(s.version(now + Duration::from_secs(2)) > during);
        assert_eq!(of(s.frame()).picture.unwrap().h, 2);
    }

    #[test]
    fn an_answer_stands_above_all_for_a_while() {
        let mut s = Stage::default();
        let now = Instant::now();
        s.strip(Some(solid(8, 2, 1)), 8.0);
        s.talk(Some((solid(4, 3, 5), now + Duration::from_secs(30))));
        let v = s.version(now);
        let f = of(s.frame());
        assert_eq!((f.picture.unwrap().h, f.base), (3 + GAP + 2, 2), "the strip stays where it is");
        assert!(s.version(now + Duration::from_secs(31)) > v);
        assert_eq!(of(s.frame()).picture.unwrap().h, 2);
    }

    #[test]
    fn the_visor_stands_only_while_the_helmet_is_on() {
        let mut s = Stage::default();
        s.strip(Some(solid(8, 2, 1)), 8.0);
        s.parts([Some(solid(80, 20, 200)), None, None, None]);
        let mut now = Instant::now();
        let mut pass = |s: &mut Stage, secs: f32| {
            (0..(secs / 0.05) as usize).for_each(|_| {
                now += Duration::from_millis(50);
                s.version(now);
            });
            s.version(now)
        };
        s.setup(Set { on: true, rim: false, ..Set::default() });
        s.helmet(true);
        let there = pass(&mut s, 2.0);
        assert!(of(s.frame()).visor && of(s.steady()).picture.is_some_and(|p| p.w == Set::default().points().0));
        assert_eq!(pass(&mut s, 1.0), there, "still, it needs no new picture");
        s.helmet(false);
        pass(&mut s, 0.3);
        assert!(of(s.frame()).visor, "still fading");
        pass(&mut s, 1.0);
        let f = of(s.frame());
        assert!(!f.visor && f.picture.is_none(), "nothing without the helmet");
        // What warns still comes through, and the ordinary HUD if you want it.
        s.alert(Some(solid(4, 1, 7)));
        assert_eq!(of(s.frame()).picture.unwrap().h, 1);
        s.setup(Set { on: true, plain: true, ..Set::default() });
        assert_eq!(of(s.frame()).picture.unwrap().h, 1 + GAP + 2);
        // Being set up it is there without a helmet, with examples for what is empty; the same once more is no change.
        let words: Arc<Picture> = solid(10, 10, 9).into();
        let mut wide = Set { on: true, wide: 120.0, ..Set::default() };
        s.fill(Boxes { talk: Some(solid(40, 40, 77).into()), ..Boxes::default() });
        for _ in 0..60 {
            s.edit(Some((wide, Moving { spot: Some(visor::CARDS), words: words.clone(), accent: [1; 3] })));
            now += Duration::from_millis(50);
            s.version(now);
        }
        let v = s.version(now);
        s.edit(Some((wide, Moving { spot: Some(visor::CARDS), words: words.clone(), accent: [1; 3] })));
        assert_eq!(s.version(now), v);
        let p = of(s.steady()).picture.unwrap();
        assert!(p.w > Set::default().points().0 && p.rgba.chunks(4).filter(|c| c[0] == 77 && c[3] > 60).count() > 1000);
        wide.spots[visor::TALK].across = 3.0;
        s.edit(Some((wide, Moving { spot: Some(visor::CARDS), words, accent: [1; 3] })));
        assert!(s.version(now) > v);
        s.edit(None);
        (0..60).for_each(|_| { now += Duration::from_millis(50); s.version(now); });
        assert!(!of(s.frame()).visor);
        // To look at without the game.
        s.sample(Boxes::default(), now + Duration::from_secs(3));
        now += Duration::from_millis(50);
        s.version(now);
        assert!(of(s.frame()).visor);
    }

    /// Runs the visor for a while with eyes that look somewhere, and says what came of it.
    fn gaze(s: &mut Stage, now: &mut Instant, secs: f32, at: impl Fn(&Stage, usize) -> Option<[f32; 2]>) -> Vec<Found> {
        let mut found = Vec::new();
        for n in 0..(secs / 0.02) as usize {
            *now += Duration::from_millis(20);
            let at = at(s, n);
            s.eyes(at);
            let v = s.version;
            if s.version(*now) != v {
                let f = of(s.steady());
                s.placed(f.places);
            }
            found.extend(s.found());
        }
        found
    }

    #[test]
    fn the_part_you_look_at_grows_and_goes_back() {
        let mut s = Stage::default();
        let mut now = Instant::now();
        s.parts([Some(solid(300, 60, 200)), Some(solid(200, 80, 200)), Some(solid(200, 80, 200)), None]);
        let set = Set { on: true, rim: false, ..Set::default() };
        s.setup(set);
        s.helmet(true);
        assert!(!s.wants_eyes() && s.sharper() == 1.0);
        // The tracker is four degrees off to the left, and that is made up for.
        s.wish = Wish { on: true, shift: [4.0, 0.0], ..Wish::default() };
        gaze(&mut s, &mut now, 2.0, |_, n| Some([0.0, (n % 3) as f32 * 0.1]));
        assert_eq!((s.eyes.looked, s.sharper()), (Looked::default(), 1.35));
        let of_right = |s: &Stage| {
            let [x, y, w, h] = s.eyes.places[visor::RIGHT].unwrap();
            let a = visor::seen_at(&set, [x + w / 2.0, y + h / 2.0]);
            (w, [a[0] - 4.0, a[1]])
        };
        let (wide, at) = of_right(&s);
        let v = s.version(now);
        gaze(&mut s, &mut now, 1.5, |_, n| Some([at[0], at[1] + (n % 3) as f32 * 0.1]));
        assert!((of_right(&s).0 / wide - 1.35).abs() < 0.02 && s.version(now) > v, "{} {wide}", of_right(&s).0);
        // At rest it needs no new pictures.
        let v = s.version(now);
        gaze(&mut s, &mut now, 1.0, |_, n| Some([at[0], at[1] + (n % 3) as f32 * 0.1]));
        assert_eq!(s.version(now), v);
        gaze(&mut s, &mut now, 1.5, |_, n| Some([0.0, (n % 3) as f32 * 0.1]));
        assert_eq!(of_right(&s).0, wide);
        // Switched off in between it goes back too, and then rests.
        gaze(&mut s, &mut now, 1.5, |_, n| Some([at[0], at[1] + (n % 3) as f32 * 0.1]));
        s.wish.on = false;
        gaze(&mut s, &mut now, 1.0, |_, _| None);
        assert_eq!((of_right(&s).0, s.eyes.looked, s.seen()), (wide, Looked::default(), Seen::Nothing));
    }

    #[test]
    fn the_ring_takes_ten_pictures_a_second_and_goes_with_steamvr() {
        let mut s = Stage::default();
        let mut now = Instant::now();
        s.parts([Some(solid(300, 60, 200)), None, Some(solid(200, 80, 200)), None]);
        s.setup(Set { on: true, rim: false, ..Set::default() });
        s.helmet(true);
        s.wish = Wish { on: true, ring: true, ..Wish::default() };
        gaze(&mut s, &mut now, 2.0, |_, _| Some([0.0, 0.0]));
        let v = s.version(now);
        gaze(&mut s, &mut now, 2.0, |_, n| Some([(n as f32 * 0.7).sin() * 8.0, 5.0]));
        let new = s.version(now) - v;
        assert!((12..=22).contains(&new), "{new}");
        // SteamVR closes while you look at the right side: nothing more comes, and the part goes back.
        let [x, y, w, h] = s.eyes.places[visor::RIGHT].unwrap();
        let at = visor::seen_at(&s.visor, [x + w / 2.0, y + h / 2.0]);
        gaze(&mut s, &mut now, 1.5, |_, n| Some([at[0], at[1] + (n % 3) as f32 * 0.1]));
        assert_eq!(s.eyes.looked.grown[visor::RIGHT], 1.0);
        for _ in 0..100 {
            now += Duration::from_millis(20);
            s.version(now);
        }
        assert_eq!((s.seen(), s.eyes.looked), (Seen::Nothing, Looked::default()));
    }

    #[test]
    fn without_any_eyes_the_test_plays_by_itself() {
        let mut s = Stage::default();
        let mut now = Instant::now();
        let b = Boxes { parts: [None, Some(solid(200, 80, 200).into()), Some(solid(200, 80, 200).into()), None], ..Boxes::default() };
        s.sample(b, now + Duration::from_secs(12));
        s.try_eyes(now, now + Duration::from_secs(12));
        let mut most = [0.0f32; 2];
        for _ in 0..40 {
            gaze(&mut s, &mut now, 0.2, |_, _| None);
            let g = s.eyes.looked.grown;
            most = [most[0].max(g[visor::LEFT]), most[1].max(g[visor::RIGHT])];
            assert!(g[visor::LEFT] + g[visor::RIGHT] < 1.6);
        }
        assert_eq!(most, [1.0, 1.0]);
        gaze(&mut s, &mut now, 8.0, |_, _| None);
        assert!(!s.wants_eyes() && s.eyes.looked == Looked::default() && !of(s.frame()).visor);
    }

    #[test]
    fn the_eye_check_runs_from_its_words_to_its_result() {
        let mut s = Stage::default();
        let mut now = Instant::now();
        s.parts([Some(solid(300, 60, 90)), None, None, None]);
        s.check(now, solid(60, 20, 77), [1; 3]);
        // Eyes that follow the dots, with a tracker that is three degrees off.
        let follow = |s: &Stage, n: usize| {
            let dot = s.eyes.check.as_ref().and_then(|c| c.dots.as_ref()).map_or([0.0; 2], |d| gaze::DOTS[d.dot().0]);
            Some([dot[0] - 3.0 + (n % 3) as f32 * 0.1, dot[1] + 1.0])
        };
        assert!(gaze(&mut s, &mut now, 3.0, follow).is_empty());
        let p = of(s.frame()).picture.unwrap();
        assert!(p.rgba.chunks(4).any(|c| c[0] == 77 && c[3] > 60) && p.rgba.chunks(4).all(|c| c[0] != 90), "the words, and nothing else");
        let found = gaze(&mut s, &mut now, 12.5, follow);
        let [Found::Good { shift, .. }] = found[..] else { panic!("{found:?}") };
        assert!((shift[0] - 2.9).abs() < 0.2 && (shift[1] + 1.0).abs() < 0.2, "{shift:?}");
        s.told(now, solid(60, 20, 78));
        gaze(&mut s, &mut now, 5.0, follow);
        assert!(s.checking() && of(s.frame()).picture.unwrap().rgba.chunks(4).any(|c| c[0] == 78 && c[3] > 60));
        gaze(&mut s, &mut now, 12.0, follow);
        assert!(!s.checking() && !s.wants_eyes() && !of(s.frame()).visor);
        // Nobody there.
        s.check(now, solid(60, 20, 77), [1; 3]);
        assert_eq!(gaze(&mut s, &mut now, 8.0, |_, _| None), [Found::NoGaze]);
    }
}
