//! The boxes the headset shows, put together into one picture: the newest talk on top, then alerts, then what the
//! craft is doing, then the keyboard, then the strip at the bottom.

use crate::draw::Picture;
use std::time::Instant;

const GAP: usize = 14;
/// The headset's picture grows by this many pixels at a time.
const STEP: usize = 64;
/// What it has over the strip from the start: most boxes fit in there.
const OVER: usize = 256;

#[derive(Default)]
pub struct Stage {
    strip: Option<Picture>,
    alert: Option<Picture>,
    keys: Option<Picture>,
    live: Option<Picture>,
    test: Option<(Picture, Instant)>,
    /// What was just said, until when: it would stand in your view for good otherwise.
    talk: Option<(Picture, Instant)>,
    full: f32,
    version: u64,
    /// The room the headset's picture has: across, up, and how much of that is the strip's place.
    room: [usize; 3],
}

/// What is to be seen now.
pub struct Frame {
    pub picture: Option<Picture>,
    /// How wide a whole strip is, in the picture's pixels: what the width setting stands for.
    pub full: f32,
    /// How high the strip is, so that it stays where it is when something comes up above it.
    pub base: usize,
}

impl Stage {
    fn set(slot: &mut Option<Picture>, new: Option<Picture>, version: &mut u64) {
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

    pub fn alert(&mut self, picture: Option<Picture>) {
        Self::set(&mut self.alert, picture, &mut self.version);
    }

    pub fn keys(&mut self, picture: Option<Picture>) {
        Self::set(&mut self.keys, picture, &mut self.version);
    }

    pub fn live(&mut self, picture: Option<Picture>) {
        Self::set(&mut self.live, picture, &mut self.version);
    }

    pub fn test(&mut self, picture: Picture, until: Instant) {
        self.test = Some((picture, until));
        self.version += 1;
    }

    pub fn talk(&mut self, new: Option<(Picture, Instant)>) {
        if self.talk != new {
            self.talk = new;
            self.version += 1;
        }
    }

    /// Goes up with every change. Also ends the test sample and the talk when their time is up.
    pub fn version(&mut self, now: Instant) -> u64 {
        if self.talk.as_ref().is_some_and(|t| now >= t.1) {
            self.talk(None);
        }
        if self.test.as_ref().is_some_and(|t| now >= t.1) {
            self.test = None;
            self.version += 1;
        }
        self.version
    }

    /// The same in a picture that keeps its size: it only ever grows, so that the headset has nothing to move or
    /// stretch when a box comes or goes. The HUD stands at its bottom, and rows come and go above.
    pub fn steady(&mut self) -> Frame {
        let f = self.frame();
        let Some(p) = f.picture else { return f };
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
        Frame { picture: Some(Picture { w: *w, h: *h, rgba }), full: f.full, base: *base }
    }

    pub fn frame(&self) -> Frame {
        let parts: Vec<&Picture> = [self.test.as_ref().map(|t| &t.0), self.talk.as_ref().map(|t| &t.0), self.alert.as_ref(), self.live.as_ref(), self.keys.as_ref(), self.strip.as_ref()]
            .into_iter()
            .flatten()
            .filter(|p| p.w > 0 && p.h > 0)
            .collect();
        let full = if self.full > 0.0 { self.full } else { parts.iter().map(|p| p.w).max().unwrap_or(1) as f32 };
        let base = self.strip.as_ref().map_or(0, |p| p.h);
        if parts.is_empty() {
            return Frame { picture: None, full, base };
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
        Frame { picture: Some(Picture { w, h, rgba }), full, base }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn solid(w: usize, h: usize, v: u8) -> Picture {
        Picture { w, h, rgba: vec![v; w * h * 4] }
    }

    #[test]
    fn boxes_stack_with_the_strip_at_the_bottom() {
        let mut s = Stage::default();
        assert!(s.frame().picture.is_none());
        s.strip(Some(solid(8, 2, 9)), 8.0);
        s.alert(Some(solid(4, 1, 7)));
        let f = s.frame();
        let p = f.picture.unwrap();
        assert_eq!((p.w, p.h, f.base), (8, 1 + GAP + 2, 2));
        assert_eq!((p.rgba[0], p.rgba[2 * 4]), (0, 7), "the alert is centred on top");
        assert_eq!(p.rgba[(p.h - 1) * p.w * 4], 9);
    }

    #[test]
    fn the_headsets_picture_keeps_its_size_and_the_strip_its_place() {
        let mut s = Stage::default();
        s.strip(Some(solid(200, 100, 9)), 200.0);
        let f = s.steady();
        let one = f.picture.unwrap();
        assert_eq!((one.w, one.h, f.base), (256, 384, 128));
        // How far from the bottom, counted from 1.
        let line = |p: &Picture, v: u8| (0..p.h).rev().filter(|y| p.rgba[(y * p.w + p.w / 2) * 4] == v).map(|y| p.h - y).collect::<Vec<_>>();
        assert_eq!(line(&one, 9), (1..=100).collect::<Vec<_>>());
        s.alert(Some(solid(60, 40, 7)));
        let f = s.steady();
        let two = f.picture.unwrap();
        assert_eq!((two.w, two.h, f.base), (256, 384, 128), "it fits");
        assert_eq!(line(&two, 9), line(&one, 9));
        assert_eq!(line(&two, 7), (101 + GAP..=140 + GAP).collect::<Vec<_>>());
        s.talk(Some((solid(300, 400, 3), Instant::now())));
        let f = s.steady();
        assert_eq!((f.picture.map(|p| (p.w, p.h)), f.base), (Some((320, 576)), 128), "one that does not fit");
        (s.talk, s.alert) = (None, None);
        // A lower strip stands on the same line.
        s.strip(Some(solid(200, 60, 5)), 200.0);
        let f = s.steady();
        assert_eq!((f.picture.as_ref().map(|p| (p.w, p.h)), f.base), (Some((320, 576)), 128), "it does not shrink back");
        assert_eq!(line(&f.picture.unwrap(), 5), (1..=60).collect::<Vec<_>>());
        // Another scale starts afresh.
        s.strip(Some(solid(60, 30, 5)), 64.0);
        assert_eq!(s.steady().picture.map(|p| (p.w, p.h)), Some((64, 64 + OVER)));
        s.strip(None, 64.0);
        assert!(s.steady().picture.is_none());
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
        assert_eq!(s.frame().picture.unwrap().h, 2);
    }

    #[test]
    fn an_answer_stands_above_all_for_a_while() {
        let mut s = Stage::default();
        let now = Instant::now();
        s.strip(Some(solid(8, 2, 1)), 8.0);
        s.talk(Some((solid(4, 3, 5), now + Duration::from_secs(30))));
        let v = s.version(now);
        let f = s.frame();
        assert_eq!((f.picture.unwrap().h, f.base), (3 + GAP + 2, 2), "the strip stays where it is");
        assert!(s.version(now + Duration::from_secs(31)) > v);
        assert_eq!(s.frame().picture.unwrap().h, 2);
    }
}
