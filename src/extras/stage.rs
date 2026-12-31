//! Keeps the cards and instruments moving on a thread of its own. With none of them up it sleeps.

use super::{Card, Gadget, Jump, Scales, Scene};
use crate::draw::extras as draw;
use crate::draw::live::{faded, shrunk, Look};
use crate::draw::{Picture, Shown};
use crate::headset::Headset;
use crate::sway;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The boxes, each a window of its own.
pub const BOXES: usize = 9;
pub const CARDS: usize = 0;
pub const NAME: usize = 1;
pub const ARCS: usize = 2;
pub const SIDE: usize = 3;
pub const LAMPS: usize = 4;
pub const SCALES: usize = 5;
pub const AIM: usize = 6;
pub const TAPE: usize = 7;
pub const MIST: usize = 8;

#[derive(Clone)]
pub struct How {
    pub look: Look,
    /// The scale for the headset, while there is one.
    pub headset: Option<f32>,
    /// The screen's shape, for what lies over all of it.
    pub screen: (usize, usize),
}

#[derive(Default)]
struct Mail {
    how: Option<How>,
    scene: Option<Scene>,
}

#[derive(Clone)]
pub struct Extra(Arc<(Mutex<Mail>, Condvar)>);

const QUICK: f32 = 0.033;
const SLOW: f32 = 0.1;

impl Extra {
    /// `open` makes the window for a box, called the first time it has something to show.
    pub fn start(how: How, headset: Headset, open: impl Fn(usize) -> Shown + Send + 'static) -> Extra {
        let me = Extra(Arc::default());
        let it = me.clone();
        std::thread::spawn(move || {
            let mut stage = Stage::new(how);
            let mut windows: [Option<Shown>; BOXES] = Default::default();
            let mut was = Instant::now();
            loop {
                let mail = it.wait(stage.due());
                let secs = was.elapsed().as_secs_f32();
                was = Instant::now();
                if let Some(how) = mail.how {
                    stage.dress(how);
                }
                if let Some(scene) = mail.scene {
                    stage.told(scene);
                }
                for (n, new) in stage.step(secs).into_iter().enumerate() {
                    let Some(new) = new else { continue };
                    if let Some(scale) = stage.how.headset {
                        // The frost is stretched over the whole view anyhow.
                        let k = if n == MIST { 1.0 } else { scale / stage.how.look.scale };
                        headset.extra(n, new.as_ref().map(|p| shrunk(p, k)));
                    }
                    if new.is_none() && windows[n].is_none() {
                        continue;
                    }
                    let to = windows[n].get_or_insert_with(|| open(n));
                    let mut s = to.lock().unwrap_or_else(|e| e.into_inner());
                    *s = (s.0 + 1, new);
                }
            }
        });
        me
    }

    pub fn how(&self, how: How) {
        self.post(|m| m.how = Some(how));
    }

    pub fn show(&self, scene: Scene) {
        self.post(|m| m.scene = Some(scene));
    }

    fn post(&self, write: impl FnOnce(&mut Mail)) {
        write(&mut self.0 .0.lock().unwrap_or_else(|e| e.into_inner()));
        self.0 .1.notify_one();
    }

    /// While something is up its own time counts, not the mail.
    fn wait(&self, most: Option<Duration>) -> Mail {
        let held = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
        let mut held = match most {
            Some(time) => {
                drop(held);
                std::thread::sleep(time);
                self.0 .0.lock().unwrap_or_else(|e| e.into_inner())
            }
            None => self.0 .1.wait_while(held, |m| m.how.is_none() && m.scene.is_none()).unwrap_or_else(|e| e.into_inner()),
        };
        std::mem::take(&mut *held)
    }
}

/// A card on its way up or down.
struct Up {
    card: Card,
    k: f32,
    goes: bool,
    drawn: Option<Picture>,
}

pub struct Stage {
    how: How,
    scene: Scene,
    t: f32,
    cards: Vec<Up>,
    title: (u32, f32),
    jump: Option<(Jump, f32, f32)>,
    memory: draw::Memory,
    shots: u32,
    side: (Vec<Gadget>, f32),
    lamps: (Option<[i32; 10]>, f32),
    scales: Option<(Scales, f32)>,
    blow: (u32, f32),
    mist: f32,
    misted: Option<(bool, i32)>,
    tape: Option<crate::known::Seen>,
    pictures: [Option<Picture>; BOXES],
}

/// Towards `to` by the time that went by; there at once when it is near.
fn near(at: f32, to: f32, k: f32) -> f32 {
    if (at - to).abs() < 0.0015 * to.abs().max(1.0) { to } else { at + (to - at) * k.min(1.0) }
}

fn comes(k: f32, on: bool, secs: f32) -> f32 {
    if on { (k + secs / 0.28).min(1.0) } else { (k - secs / 0.4).max(0.0) }
}

impl Stage {
    pub fn new(how: How) -> Stage {
        Stage {
            how, scene: Scene::default(), t: 0.0, cards: Vec::new(), title: (0, 9.0), jump: None, memory: draw::Memory { shot: 9.0, ..Default::default() }, shots: 0, side: (Vec::new(), 0.0), lamps: (None, 0.0), scales: None,
            blow: (0, 9.0), mist: 0.0, misted: None, tape: None, pictures: Default::default(),
        }
    }

    pub fn dress(&mut self, how: How) {
        self.how = how;
        self.cards.iter_mut().for_each(|c| c.drawn = None);
        (self.misted, self.tape) = (None, None);
    }

    pub fn told(&mut self, scene: Scene) {
        if let Some(t) = scene.title.as_ref().filter(|t| t.number != self.title.0) {
            self.title = (t.number, 0.0);
        }
        if let Some(b) = scene.blow.filter(|b| b.number != self.blow.0) {
            self.blow = (b.number, 0.0);
        }
        for up in &mut self.cards {
            match scene.cards.iter().find(|c| c.id == up.card.id) {
                Some(c) => {
                    up.goes = false;
                    if *c != up.card {
                        (up.card, up.drawn) = (c.clone(), None);
                    }
                }
                None => up.goes = true,
            }
        }
        for c in &scene.cards {
            if !self.cards.iter().any(|u| u.card.id == c.id) {
                self.cards.push(Up { card: c.clone(), k: 0.0, goes: false, drawn: None });
            }
        }
        if let Some(j) = &scene.jump {
            let kind = |j: &Jump| match j { Jump::Load { ready, .. } => 1 + u8::from(*ready), Jump::Go { .. } => 3, Jump::There(_) => 4 };
            let (since, k) = self.jump.as_ref().map_or((0.0, 0.0), |(was, since, k)| (if kind(was) == kind(j) { *since } else { 0.0 }, *k));
            self.jump = Some((j.clone(), since, k));
        }
        for g in &scene.side {
            if let Gadget::Trigger { shots, .. } = g {
                if *shots != self.shots {
                    (self.shots, self.memory.shot) = (*shots, 0.0);
                }
            }
        }
        if !scene.side.is_empty() {
            self.side.0.clone_from(&scene.side);
        }
        if scene.lamps.is_some() {
            self.lamps.0 = scene.lamps;
        }
        self.scene = scene;
    }

    /// How soon the next picture is wanted; `None` while there is nothing at all.
    pub fn due(&self) -> Option<Duration> {
        let s = &self.scene;
        let quick = self.cards.iter().any(|c| c.k < 1.0 || c.goes)
            || self.title.1 < 5.6 && s.title.is_some()
            || self.jump.is_some()
            || self.blow.1 < 1.5 && s.blow.is_some()
            || self.scales.is_some()
            || (self.mist - s.mist.map_or(0.0, |m| m.1)).abs() > 0.005
            || self.side.1 > 0.0 && (self.side.1 < 1.0 || self.side.0.iter().any(|g| !matches!(g, Gadget::Halo { .. })));
        let slow = !self.cards.is_empty() || self.side.1 > 0.0 || self.lamps.1 > 0.0 || self.tape.is_some() || *s != Scene::default() || self.pictures.iter().any(Option::is_some);
        if quick { Some(Duration::from_secs_f32(QUICK)) } else { slow.then(|| Duration::from_secs_f32(SLOW)) }
    }

    /// Moves on, and gives each box's new picture; the outer `None` leaves it as it is.
    pub fn step(&mut self, secs: f32) -> [Option<Option<Picture>>; BOXES] {
        let secs = secs.min(0.2);
        self.t = (self.t + secs) % 3600.0;
        let new = [self.cards(secs), self.name(secs), self.arcs(secs), self.side(secs), self.lamps(secs), self.scales(secs), self.aim(secs)];
        let mut out: [Option<Option<Picture>>; BOXES] = Default::default();
        for (n, new) in new.into_iter().enumerate() {
            if new != self.pictures[n] {
                self.pictures[n].clone_from(&new);
                out[n] = Some(new);
            }
        }
        // These two only when they change: one is as large as the screen.
        let to = self.scene.mist.map_or(0.0, |m| m.1);
        self.mist = if to < self.mist { (self.mist - secs * 2.5).max(to) } else { (self.mist + secs * 0.5).min(to) };
        let hot = self.scene.mist.map_or(self.misted.is_some_and(|m| m.0), |m| m.0);
        let now = (self.mist > 0.01).then_some((hot, (self.mist * 14.0).round() as i32));
        if now != self.misted {
            self.misted = now;
            let (w, h) = self.how.screen;
            let new = now.map(|(hot, much)| draw::mist((w / 5, h / 5), hot, much as f32 / 14.0));
            self.pictures[MIST].clone_from(&new);
            out[MIST] = Some(new);
        }
        if self.scene.edge != self.tape {
            self.tape = self.scene.edge;
            let new = self.tape.map(|s| draw::tape(&self.how.look, &s));
            self.pictures[TAPE].clone_from(&new);
            out[TAPE] = Some(new);
        }
        out
    }

    fn cards(&mut self, secs: f32) -> Option<Picture> {
        let moving = self.cards.iter().any(|c| c.goes || c.k < 1.0 || c.drawn.is_none());
        if !moving {
            return self.pictures[CARDS].clone();
        }
        for c in &mut self.cards {
            let was = c.k;
            c.k = comes(c.k, !c.goes, secs);
            // Up, it unfolds; down, it only fades.
            if c.drawn.is_none() || !c.goes && was < 1.0 {
                c.drawn = Some(draw::card(&self.how.look, &c.card, if c.goes { 1.0 } else { c.k }));
            }
        }
        self.cards.retain(|c| !c.goes || c.k > 0.0);
        let order = |id: &str| self.scene.cards.iter().position(|c| c.id == id).unwrap_or(9);
        self.cards.sort_by_key(|c| order(c.card.id));
        let all: Vec<(Picture, f32)> = self.cards.iter().filter_map(|c| Some((c.drawn.clone()?, if c.goes { c.k } else { 1.0 }))).collect();
        draw::cards(&all, (10.0 * self.how.look.scale) as usize)
    }

    fn name(&mut self, secs: f32) -> Option<Picture> {
        self.title.1 += secs;
        let t = self.scene.title.as_ref().filter(|_| self.title.1 < 5.5)?;
        Some(draw::title(&self.how.look, t, self.title.1))
    }

    fn arcs(&mut self, secs: f32) -> Option<Picture> {
        let on = self.scene.jump.is_some();
        let (j, since, k) = self.jump.as_mut()?;
        *since += secs;
        *k = comes(*k, on, secs);
        // In between two of the game's reports the time runs on.
        if let Jump::Go { left: Some(l), .. } = j {
            *l = (*l - secs).max(0.0);
        }
        let (since, k) = (*since, *k);
        let p = draw::jump(&self.how.look, j, self.t, since);
        if k <= 0.0 && !on {
            self.jump = None;
            return None;
        }
        Some(faded(p, k))
    }

    fn side(&mut self, secs: f32) -> Option<Picture> {
        self.side.1 = comes(self.side.1, !self.scene.side.is_empty(), secs);
        if self.side.1 <= 0.0 {
            return None;
        }
        let m = &mut self.memory;
        m.t = self.t;
        m.shot += secs;
        for g in &self.side.0 {
            match g {
                Gadget::Trigger { pull, .. } => m.pull = near(m.pull, *pull, secs * 30.0),
                Gadget::Noise(v) => m.noise = near(m.noise, *v, secs * 8.0),
                Gadget::Heart(bpm) => m.beat = (m.beat + secs * bpm / 60.0) % 1000.0,
                Gadget::Bobble => {
                    let now = sway::now();
                    m.shake.step(secs, (-now.turn).clamp(-1.0, 1.0), 1.7, 0.13);
                    m.nod.step(secs, (now.lift * 0.7 + now.push * 0.6).clamp(-1.0, 1.0), 2.1, 0.13);
                }
                _ => {}
            }
        }
        Some(faded(draw::side(&self.how.look, &self.side.0, m)?, self.side.1))
    }

    fn lamps(&mut self, secs: f32) -> Option<Picture> {
        self.lamps.1 = comes(self.lamps.1, self.scene.lamps.is_some(), secs);
        let on = self.lamps.0.filter(|_| self.lamps.1 > 0.0)?;
        Some(faded(draw::lamps(&self.how.look, &on, self.t), self.lamps.1))
    }

    fn scales(&mut self, secs: f32) -> Option<Picture> {
        let to = self.scene.scales;
        if self.scales.is_none() {
            self.scales = to.map(|to| (to, 0.0));
        }
        let (at, k) = self.scales.as_mut()?;
        *k = comes(*k, to.is_some(), secs);
        if let Some(to) = to {
            let by = secs * 9.0;
            at.speed = near(at.speed, to.speed, by);
            at.most = to.most;
            at.height = to.height.map(|h| at.height.filter(|a| (a - h).abs() < 400.0).map_or(h, |a| near(a, h, by)));
            // The short way round.
            at.heading = to.heading.map(|h| at.heading.map_or(h, |a| {
                let d = (h - a + 540.0).rem_euclid(360.0) - 180.0;
                (if d.abs() < 0.05 { h } else { a + d * by.min(1.0) }).rem_euclid(360.0)
            }));
        }
        let (at, k) = (*at, *k);
        if k <= 0.0 && to.is_none() {
            self.scales = None;
            return None;
        }
        Some(faded(draw::scales(&self.how.look, &at), k))
    }

    fn aim(&mut self, secs: f32) -> Option<Picture> {
        self.blow.1 += secs;
        let b = self.scene.blow.filter(|_| self.blow.1 < 1.4)?;
        Some(draw::blow(&self.how.look, &b, self.blow.1, self.scene.blows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{change::Finish, Fonts};
    use crate::extras::{shows, Blow, Title};

    fn how() -> How {
        How { look: Look { fonts: Fonts::load().unwrap(), accent: [255, 178, 26], finish: Finish::Glass, scale: 0.5 }, headset: None, screen: (640, 360) }
    }

    #[test]
    fn it_sleeps_with_nothing_to_show_and_leaves_nothing_behind() {
        let _one = sway::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = Stage::new(how());
        assert!(s.due().is_none());
        for name in shows::NAMES {
            let mut up = 0;
            for n in 0..40 {
                if let Some(scene) = shows::scene(name, f64::from(n) * 0.1) {
                    s.told(scene);
                }
                up += s.step(0.1).iter().flatten().flatten().count();
            }
            assert!(up > 0, "{name} shows nothing");
            s.told(Scene::default());
            (0..30).for_each(|_| { s.step(0.1); });
            assert!(s.due().is_none() && s.pictures.iter().all(Option::is_none), "{name} stays");
        }
    }

    #[test]
    fn a_still_card_is_drawn_once() {
        let mut s = Stage::new(how());
        let scene = Scene { cards: vec![Card { id: "who", title: "by Other".into(), over: "You were killed".into(), ..Card::default() }], ..Scene::default() };
        s.told(scene.clone());
        let many = (0..30).filter(|_| s.step(0.033)[CARDS].is_some()).count();
        assert!((5..15).contains(&many), "{many}");
        assert_eq!(s.due(), Some(Duration::from_secs_f32(SLOW)));
        s.told(scene);
        assert!(s.step(0.1)[CARDS].is_none(), "told the same again");
    }

    #[test]
    fn a_moment_runs_once_by_its_number() {
        let mut s = Stage::new(how());
        let at = |number: u32| Scene { blow: Some(Blow { number, from: Some(90.0), hard: 1.0 }), blows: (true, true), title: Some(Title { number, name: "Orison".into(), ..Title::default() }), ..Scene::default() };
        s.told(at(1));
        assert!(s.step(0.1)[AIM].as_ref().is_some_and(Option::is_some));
        (0..80).for_each(|_| { s.told(at(1)); s.step(0.1); });
        assert!(s.pictures[AIM].is_none() && s.pictures[NAME].is_none(), "over, though still told");
        s.told(at(2));
        assert!(s.step(0.1)[NAME].as_ref().is_some_and(Option::is_some));
    }
}
