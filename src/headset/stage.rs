//! The boxes the headset shows, put together into one picture: the newest talk on top, then alerts, then what the
//! craft is doing, then the keyboard, then the strip at the bottom.

use super::visor::{self, Moving, Power, Set};
use crate::draw::{live::together, visor::Rim, Picture};
use crate::extras::stage::{self as extra, BOXES};
use std::sync::Arc;
use std::time::Instant;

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
}

/// What is to be seen now.
pub struct Frame {
    pub picture: Option<Picture>,
    /// How wide a whole strip is, in the picture's pixels: what the width setting stands for.
    pub full: f32,
    /// How high the strip is, so that it stays where it is when something comes up above it.
    pub base: usize,
    /// It is the visor, which goes around you.
    pub visor: bool,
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
}

impl Next {
    pub fn frame(self, bend: impl Fn(&Set) -> f32) -> Frame {
        match self {
            Next::Plain(f) => f,
            Next::Visor(l) => Frame { picture: visor::compose(&l.boxes, &l.set, l.power, bend(&l.set), l.moving.as_ref(), l.drawn), full: l.set.points().0 as f32, base: 0, visor: true },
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
        let secs = self.at.replace(now).map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32()).min(0.2);
        let on = match &self.sample {
            Some((_, until)) => now < *until,
            None => self.edit.is_some() || self.visor.on && self.helmet,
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
        Some(Next::Visor(Box::new(Look { boxes, set: Set { on: true, ..self.now() }, power: self.power, moving: self.edit.as_ref().map(|e| e.1.clone()), drawn: self.drawn_size() })))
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
        Next::Plain(Frame { picture: Some(Picture { w: *w, h: *h, rgba }), full: f.full, base: *base, visor: false })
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
            return Frame { picture: None, full, base, visor: false };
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
        Frame { picture: Some(Picture { w, h, rgba }), full, base, visor: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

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
}
