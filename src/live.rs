//! Keeps the live boxes moving on a thread of its own: the craft with its shields, hull and tanks, the height with
//! the landing, and the call to pull up. With none of them up it sleeps; at rest it draws a slow swell only.

use crate::draw::liquid::{Level, Wave};
use crate::draw::live::{self as draw, Craft, Ground, Levels, Look};
use crate::draw::{Picture, Shown};
use crate::headset::Headset;
use crate::beep::{Do, Warner};
use crate::landing::{Approach, Score, Touch};
use crate::sway::Feel;
use crate::snapshot::{Quantum, Ship};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// What there is to show now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub craft: Option<Craft>,
    /// Only while something is wrong with it.
    pub hurt_only: bool,
    pub ground: Option<Ground>,
    pub touch: Option<Touch>,
    /// Seconds until the ground, while you had better pull up.
    pub pull: Option<f32>,
    /// The landing's ticks so far: a ring runs out with each.
    pub ticks: u32,
}

/// How it is shown.
#[derive(Clone)]
pub struct How {
    pub look: Look,
    /// After so many seconds with nothing new the craft thins out to this much of itself.
    pub rest: Option<(f32, f32)>,
    /// The surfaces move. Otherwise a level is only a level.
    pub moves: bool,
    /// The scale for the headset, while there is one.
    pub headset: Option<f32>,
}

#[derive(Default)]
struct Mail {
    how: Option<How>,
    now: Option<Now>,
}

#[derive(Clone)]
pub struct Live(Arc<(Mutex<Mail>, Condvar)>);

impl Live {
    /// The windows for the craft, the height and the call.
    pub fn start(how: How, windows: [Shown; 3], headset: Headset) -> Live {
        let me = Live(Arc::default());
        let it = me.clone();
        std::thread::spawn(move || {
            let mut stage = Stage::new(how);
            let mut was = Instant::now();
            loop {
                let mail = it.wait(stage.due());
                let secs = was.elapsed().as_secs_f32();
                was = Instant::now();
                if let Some(how) = mail.how {
                    stage.dress(how);
                }
                if let Some(now) = mail.now {
                    stage.told(now);
                }
                for (to, new) in windows.iter().zip(stage.step(secs)) {
                    if let Some(new) = new {
                        let mut s = to.lock().unwrap_or_else(|e| e.into_inner());
                        if s.1.is_some() || new.is_some() {
                            *s = (s.0 + 1, new);
                        }
                    }
                }
                if let Some(picture) = stage.for_headset() {
                    headset.live(picture);
                }
            }
        });
        me
    }

    pub fn how(&self, how: How) {
        self.post(|m| m.how = Some(how));
    }

    pub fn show(&self, now: Now) {
        self.post(|m| m.now = Some(now));
    }

    fn post(&self, write: impl FnOnce(&mut Mail)) {
        write(&mut self.0 .0.lock().unwrap_or_else(|e| e.into_inner()));
        self.0 .1.notify_one();
    }

    /// While something is up, its own time counts and not the mail, which can come a hundred times a second.
    fn wait(&self, most: Option<Duration>) -> Mail {
        let empty = |m: &mut Mail| m.how.is_none() && m.now.is_none();
        let held = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
        let mut held = match most {
            Some(time) => {
                drop(held);
                std::thread::sleep(time);
                self.0 .0.lock().unwrap_or_else(|e| e.into_inner())
            }
            None => self.0 .1.wait_while(held, empty).unwrap_or_else(|e| e.into_inner()),
        };
        std::mem::take(&mut *held)
    }
}

/// One step while something moves, and while there is only the swell.
const QUICK: f32 = 0.033;
const SLOW: f32 = 0.090;
/// How long the craft stays up after the last thing that was wrong with it.
const AFTER: f32 = 7.0;
/// The headset gets a new picture this often at most.
const FEW: f32 = 0.15;

pub struct Stage {
    how: How,
    now: Now,
    wave: Wave,
    t: f32,
    levels: [Level; 7],
    hit: [f32; 4],
    faces: Vec<f32>,
    hull: Option<f32>,
    /// How much of each box is there, 0 to 1.
    there: [f32; 3],
    /// Since when nothing is wrong, and since when nothing is new.
    well: f32,
    same: f32,
    seen: Vec<i32>,
    level: f32,
    /// The craft's still part, for what it was drawn.
    ground: Option<(Craft, Picture)>,
    /// The height as shown, between two of the game's reports.
    height: Option<f32>,
    tick: f32,
    ticks: u32,
    touched: f32,
    last: (Option<Ground>, Option<Touch>, Option<f32>),
    pictures: [Option<Picture>; 3],
    fresh: bool,
    sent: f32,
}

impl Stage {
    pub fn new(how: How) -> Stage {
        Stage {
            how, now: Now::default(), wave: Wave::default(), t: 0.0, levels: Default::default(), hit: [9.0; 4], faces: Vec::new(), hull: None, there: [0.0; 3], well: 99.0, same: 0.0,
            seen: Vec::new(), level: 1.0, ground: None, height: None, tick: 9.0, ticks: 0, touched: 0.0, last: (None, None, None), pictures: Default::default(), fresh: false, sent: 0.0,
        }
    }

    pub fn dress(&mut self, how: How) {
        self.how = how;
        self.ground = None;
    }

    pub fn told(&mut self, now: Now) {
        if now.ticks != self.ticks {
            (self.ticks, self.tick) = (now.ticks, 0.0);
        }
        if now.touch.is_some() && now.touch != self.now.touch {
            self.touched = 0.0;
        }
        if now.ground.map(|g| g.sea) != self.now.ground.map(|g| g.sea) {
            self.height = None;
        }
        if let Some(c) = &now.craft {
            if self.now.craft.as_ref().is_none_or(|old| old.kind != c.kind || old.faces.len() != c.faces.len()) {
                // Another craft fills up anew.
                (self.levels, self.faces, self.hull) = (Default::default(), c.faces.clone(), c.hull);
            }
            for (n, (new, old)) in c.faces.iter().zip(&self.faces).enumerate().take(4) {
                // Shields that are switched off were not shot off.
                if *new < old - 0.02 && !c.off {
                    self.hit[n] = 0.0;
                    crate::sway::hit([0.25, -0.25, 1.0, -1.0][n] * ((old - new) * 3.0).clamp(0.25, 1.0));
                }
            }
            if c.hull.zip(self.hull).is_some_and(|(new, old)| new < old - 0.01) {
                crate::sway::hit(if self.t.fract() < 0.5 { 0.9 } else { -0.9 });
                self.well = 0.0;
            }
            (self.faces, self.hull) = (c.faces.clone(), c.hull);
            // In steps, so that a tank that empties slowly is no news.
            let seen: Vec<i32> = c.faces.iter().copied().chain([c.hull.unwrap_or(1.0), c.hydrogen.unwrap_or(1.0), c.quantum.unwrap_or(1.0)]).map(|v| (v * 20.0).round() as i32).chain([c.lamps.len() as i32, i32::from(c.off)]).collect();
            if seen != self.seen {
                (self.seen, self.same) = (seen, 0.0);
            }
        }
        self.now = now;
    }

    /// Whether the craft has something you should know.
    fn wrong(&self) -> bool {
        self.now.craft.as_ref().is_some_and(|c| {
            !c.lamps.is_empty() || !c.off && c.faces.iter().any(|f| *f < 0.985) || [c.hydrogen, c.quantum].iter().any(|v| v.is_some_and(|v| v < 0.10)) || c.hull.is_some_and(|h| h < 0.35)
        })
    }

    /// Which boxes are to be there.
    fn wants(&self) -> [bool; 3] {
        let craft = self.now.craft.is_some() && (!self.now.hurt_only || self.well < AFTER);
        [craft, self.now.ground.is_some() || self.now.touch.is_some(), self.now.pull.is_some()]
    }

    fn due(&self) -> Option<Duration> {
        let wants = self.wants();
        if self.there == [0.0; 3] && wants == [false; 3] {
            return None;
        }
        let going = self.there.iter().zip(wants).any(|(k, on)| *k != if on { 1.0 } else { 0.0 });
        let falls = self.now.ground.is_some_and(|g| g.climb.abs() > 0.3 || g.gear_up) || self.now.touch.is_some() && self.touched < 1.4 || self.tick < 0.5;
        let quick = going || falls || self.there[2] > 0.0 || self.there[0] > 0.0 && (self.how.moves && self.wave.lively() || self.hit.iter().any(|h| *h < 0.5) || self.levels_move());
        Some(Duration::from_secs_f32(if quick { QUICK } else { SLOW }))
    }

    fn aims(&self) -> [f32; 7] {
        let mut to = [0.0; 7];
        if let Some(c) = &self.now.craft {
            to[0] = c.hull.unwrap_or(0.0);
            (to[1], to[2]) = (c.hydrogen.unwrap_or(0.0), c.quantum.unwrap_or(0.0));
            for (n, f) in c.faces.iter().take(4).enumerate() {
                to[3 + n] = *f;
            }
        }
        to
    }

    fn levels_move(&self) -> bool {
        self.levels.iter().zip(self.aims()).any(|(l, to)| l.moves(to))
    }

    /// Moves on, and gives each box's new picture; the outer `None` leaves it as it is.
    pub fn step(&mut self, secs: f32) -> [Option<Option<Picture>>; 3] {
        let secs = secs.min(0.2);
        self.t = (self.t + secs) % 3600.0;
        self.sent += secs;
        self.tick += secs;
        self.touched += secs;
        self.well = if self.wrong() { 0.0 } else { self.well + secs };
        self.same += secs;
        self.hit.iter_mut().for_each(|h| *h += secs);
        if self.how.moves {
            self.wave.step(secs);
        }
        let aims = self.aims();
        if self.now.craft.is_some() {
            self.levels.iter_mut().zip(aims).for_each(|(l, to)| l.step(secs, to));
        }
        let wants = self.wants();
        for (k, on) in self.there.iter_mut().zip(wants) {
            *k = if on { (*k + secs / 0.25).min(1.0) } else { (*k - secs / 0.45).max(0.0) };
        }
        let thin = self.how.rest.filter(|r| self.same > r.0 && self.well > 1.0).map_or(1.0, |r| r.1);
        self.level = if thin < self.level { (self.level - secs / 0.9).max(thin) } else { (self.level + secs / 0.1).min(thin) };
        let mut out = [None, None, None];
        for n in 0..3 {
            if self.there[n] <= 0.0 {
                if self.pictures[n].take().is_some() {
                    (out[n], self.fresh) = (Some(None), true);
                }
                continue;
            }
            let picture = match n {
                0 => self.craft().map(|p| draw::faded(p, self.there[0] * self.level)),
                1 => self.height(secs).map(|p| draw::faded(p, self.there[1])),
                _ => {
                    // The last number stays while it goes.
                    self.last.2 = self.now.pull.or(self.last.2);
                    self.last.2.map(|left| draw::faded(draw::call(&self.how.look, left, self.t), self.there[2]))
                }
            };
            if picture.is_some() && picture != self.pictures[n] {
                self.pictures[n].clone_from(&picture);
                out[n] = Some(picture);
                self.fresh = true;
            }
        }
        out
    }

    fn craft(&mut self) -> Option<Picture> {
        // What it was drawn for last stays up while it goes.
        let c = self.now.craft.clone().or_else(|| self.ground.as_ref().map(|g| g.0.clone()))?;
        let hundredths = |v: f32| (v * 100.0).round() / 100.0;
        let c = Craft {
            hull: c.hull.map(hundredths),
            hydrogen: c.hydrogen.map(hundredths),
            quantum: c.quantum.map(hundredths),
            faces: c.faces.iter().map(|f| hundredths(*f)).collect(),
            ..c
        };
        if self.ground.as_ref().is_none_or(|g| g.0 != c) {
            self.ground = Some((c.clone(), draw::craft_ground(&self.how.look, &c)));
        }
        let of = |n: usize| self.levels[n].now();
        let levels = Levels { hull: of(0), tanks: [of(1), of(2)], faces: [of(3), of(4), of(5), of(6)], hit: self.hit };
        self.ground.as_ref().map(|g| draw::craft(&self.how.look, &g.1, &c, &levels, &self.wave, self.t))
    }

    fn height(&mut self, secs: f32) -> Option<Picture> {
        let mut g = self.now.ground;
        if let Some(g) = &mut g {
            // The game reports ten times a second: in between it goes on as it was going, and is drawn towards the truth.
            let on = self.height.map_or(g.height, |h| h + g.climb * secs);
            let on = if (on - g.height).abs() > 40.0 + g.climb.abs() * 0.3 { g.height } else { on + (g.height - on) * (secs * 6.0).min(1.0) };
            self.height = Some(on.max(0.0));
            g.height = on.max(0.0);
            self.last = (Some(*g), None, self.last.2);
        } else {
            self.height = None;
        }
        if let Some(t) = self.now.touch {
            self.last = (None, Some(t), self.last.2);
        }
        let touch = self.last.1.as_ref().map(|t| (t, self.touched));
        draw::height(&self.how.look, self.last.0.as_ref(), touch, self.tick, self.t)
    }

    /// The same for the headset, now and then: `Some(None)` takes it away.
    pub fn for_headset(&mut self) -> Option<Option<Picture>> {
        let scale = self.how.headset?;
        let gone = self.pictures.iter().all(Option::is_none);
        if !self.fresh || self.sent < FEW && !gone {
            return None;
        }
        (self.fresh, self.sent) = (false, 0.0);
        let fit = |p: &Picture| shrunk(p, scale / self.how.look.scale);
        let below: Vec<Picture> = self.pictures[..2].iter().flatten().map(fit).collect();
        Some(draw::together(&below, self.pictures[2].as_ref().map(fit), 40))
    }
}

/// A picture in another size, each pixel the mean of those it covers.
fn shrunk(p: &Picture, k: f32) -> Picture {
    if (k - 1.0).abs() < 0.01 {
        return p.clone();
    }
    let (w, h) = (((p.w as f32 * k) as usize).max(1), ((p.h as f32 * k) as usize).max(1));
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let (y0, y1) = (y * p.h / h, ((y + 1) * p.h / h).max(y * p.h / h + 1).min(p.h));
        for x in 0..w {
            let (x0, x1) = (x * p.w / w, ((x + 1) * p.w / w).max(x * p.w / w + 1).min(p.w));
            let mut sum = [0u32; 4];
            for yy in y0..y1 {
                for c in p.rgba[(yy * p.w + x0) * 4..(yy * p.w + x1) * 4].chunks_exact(4) {
                    let a = u32::from(c[3]);
                    (0..3).for_each(|i| sum[i] += u32::from(c[i]) * a);
                    sum[3] += a;
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            rgba.extend([sum[0], sum[1], sum[2]].map(|v| v.checked_div(sum[3]).unwrap_or(0) as u8));
            rgba.push((sum[3] / n.max(1)) as u8);
        }
    }
    Picture { w, h, rgba }
}

/// How long each tank still lasts, from how it emptied over the last minutes.
#[derive(Default)]
pub struct Minutes {
    class: String,
    /// When and how full, every few seconds.
    tanks: [Vec<(f64, f32)>; 2],
}

impl Minutes {
    const EVERY: f64 = 5.0;
    const OVER: f64 = 180.0;

    pub fn step(&mut self, t: f64, ship: Option<&Ship>) -> [Option<u16>; 2] {
        let Some(ship) = ship else { return [None; 2] };
        if ship.class != self.class {
            *self = Minutes { class: ship.class.clone(), ..Minutes::default() };
        }
        let mut left = [None; 2];
        for ((past, now), left) in self.tanks.iter_mut().zip([ship.hydrogen, ship.quantum_fuel]).zip(&mut left) {
            let Some(now) = now else {
                past.clear();
                continue;
            };
            // Filled up: what was used before says nothing any more.
            if past.last().is_some_and(|p| now > p.1 + 0.002) {
                past.clear();
            }
            if past.last().is_none_or(|p| t - p.0 >= Self::EVERY) {
                past.push((t, now));
                past.retain(|p| t - p.0 <= Self::OVER);
            }
            let (from, had) = past[0];
            // A hundredth in half a minute at least, or it is only a guess.
            if t - from >= 30.0 && had - now >= 0.01 {
                let minutes = f64::from(now) / (f64::from(had - now) / (t - from)) / 60.0;
                *left = Some(minutes.min(5_999.0) as u16);
            }
        }
        left
    }
}

/// The names of the game's lamps that this box shows; what has a place of its own in the HUD is left out.
const LAMPS: [(usize, &str); 6] = [(0, "POWER"), (1, "WEAPONS"), (2, "ENGINES"), (4, "COOLING"), (5, "QUANTUM"), (6, "RADAR")];

/// What the box says about a craft.
pub fn craft(ship: &Ship, minutes: [Option<u16>; 2], no_tanks: bool) -> Craft {
    let bare = crate::ship::unshielded(&ship.class) || ship.shields.is_none();
    Craft {
        kind: Some(crate::ship::category(&ship.class, ship.ground)),
        hull: ship.health,
        faces: if bare { Vec::new() } else if ship.faces.is_empty() { vec![ship.shields.unwrap_or(0.0)] } else { ship.faces.iter().copied().take(4).collect() },
        off: ship.shields_off,
        hydrogen: ship.hydrogen,
        quantum: ship.quantum_fuel,
        minutes,
        // 3 and 4 are small trouble, 5 and 6 great trouble; 2 is only switched off.
        lamps: LAMPS.iter().filter(|(n, _)| (3..=6).contains(&ship.lamps[*n])).map(|(n, name)| (*name, ship.lamps[*n] >= 5)).collect(),
        no_tanks,
    }
}

/// What the height's box says, while flying no higher than `from` over something, or over a planet's sea.
pub fn ground(ship: &Ship, approach: Option<&Approach>, from: f32) -> Option<Ground> {
    if ship.landed || ship.ground || ship.quantum == Quantum::Traveling as i32 {
        return None;
    }
    if let Some(a) = approach {
        return Some(Ground { height: a.height, sea: false, climb: ship.climb, landing: true, gear_up: a.gear_up });
    }
    match (ship.height.filter(|h| *h < from), ship.above_sea) {
        (Some(height), _) => Some(Ground { height, climb: ship.climb, ..Ground::default() }),
        (_, Some(height)) => Some(Ground { height, sea: true, climb: ship.climb, ..Ground::default() }),
        _ => None,
    }
}

/// What the settings say about all this.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wishes {
    /// The craft's box: always, or only while something is wrong with it; `None` is never.
    pub craft: Option<bool>,
    /// The height's box from this high on down.
    pub height: Option<f32>,
    pub pull_up: bool,
}

/// What there is to know this time round.
#[derive(Clone, Copy, Default)]
pub struct Seen<'a> {
    /// The craft you are at the controls of, and whether that is what you look at, not mobiGlas or the map.
    pub ship: Option<&'a Ship>,
    pub in_view: bool,
    pub sticks: [u8; 4],
    pub approach: Option<Approach>,
    /// Seconds until the ground, while that comes too fast.
    pub pull: Option<f32>,
    /// A landing's tick is due.
    pub tick: bool,
    /// The HUD shows the tanks itself.
    pub tanks: bool,
}

/// Follows the craft for the live boxes, for what is thrown about in it, and for the sounds.
#[derive(Default)]
pub struct Watch {
    feel: Feel,
    score: Score,
    minutes: Minutes,
    ticks: u32,
    warner: Warner,
    /// Since when the settings window's try runs, and when its next tick is due.
    trying: Option<(f64, f64)>,
}

impl Watch {
    pub fn try_it(&mut self, t: f64) {
        self.trying = Some((t, 0.0));
    }

    pub fn tries(&self) -> bool {
        self.trying.is_some()
    }

    /// What to show, and what to play or say with it.
    pub fn step(&mut self, t: f64, seen: Seen, wishes: &Wishes) -> (Now, Option<Do>) {
        if let Some((since, next)) = self.trying {
            let at = t - since;
            let Some((ship, approach, touch, pull)) = scene(at) else {
                self.trying = None;
                self.warner = Warner::default();
                crate::sway::set(0.0, 0.0, 0.0);
                return (Now::default(), None);
            };
            let every = approach.and_then(|a| a.every());
            let tick = every.is_some() && at >= next;
            if let Some(every) = every.filter(|_| tick) {
                self.trying = Some((since, at + every));
            }
            crate::sway::set(turn(at), 0.0, 0.0);
            let seen = Seen { ship: Some(&ship), in_view: true, approach, pull, tick, ..seen };
            // Everything, whatever is switched off: that is what the button is for.
            return self.tell(t, seen, touch, &Wishes { craft: Some(true), height: Some(5_000.0), pull_up: true });
        }
        let flown = seen.ship.filter(|_| seen.in_view);
        self.feel.step(t, if flown.is_some() { seen.sticks } else { [128; 4] }, flown.map(|s| s.speed));
        let touch = self.score.step(t, seen.ship);
        self.tell(t, seen, touch, wishes)
    }

    fn tell(&mut self, t: f64, seen: Seen, touch: Option<Touch>, wishes: &Wishes) -> (Now, Option<Do>) {
        let minutes = self.minutes.step(t, seen.ship);
        let Some(ship) = seen.ship else {
            self.warner = Warner::default();
            return (Now::default(), None);
        };
        self.ticks = self.ticks.wrapping_add(u32::from(seen.tick));
        let pull = seen.pull.filter(|_| wishes.pull_up);
        let now = Now {
            craft: wishes.craft.filter(|_| seen.in_view).map(|_| craft(ship, minutes, seen.tanks)),
            hurt_only: wishes.craft == Some(false),
            ground: wishes.height.filter(|_| seen.in_view).and_then(|from| ground(ship, seen.approach.as_ref(), from)),
            touch: touch.filter(|_| wishes.height.is_some() && seen.in_view),
            pull,
            ticks: self.ticks,
        };
        let near = seen.approach.filter(|_| seen.tick).map(|a| a.height);
        (now, self.warner.step(t, pull, near, touch.is_some(), [ship.hydrogen, ship.quantum_fuel]))
    }
}

/// What stands in the boxes while you put them where you like.
pub fn sample(wishes: &Wishes, tanks: bool) -> Now {
    let (ship, _, _, _) = scene(0.0).expect("it begins there");
    let approach = Approach { height: 42.0, sink: 3.0, gear_up: false };
    Now {
        craft: wishes.craft.map(|_| craft(&ship, [Some(95), None], tanks)),
        ground: wishes.height.and_then(|from| ground(&ship, Some(&approach), from)),
        pull: wishes.pull_up.then_some(3.2),
        ..Now::default()
    }
}

fn part(t: f64, from: f64, to: f64) -> f32 {
    let k = ((t - from) / (to - from)).clamp(0.0, 1.0) as f32;
    k * k * (3.0 - 2.0 * k)
}

/// How the stick is held in the try.
fn turn(t: f64) -> f32 {
    let held = |a: f64, b: f64| ((t - a) / 0.3).min((b - t) / 0.3).clamp(0.0, 1.0) as f32;
    0.9 * held(0.3, 1.5) - 0.9 * held(2.4, 3.6) + 0.5 * held(8.6, 9.6)
}

const DOWN: f64 = 17.0;
const DIVES: (f64, f64) = (4.0, 9.0);

/// The try: two turns, three hits, a dive that is caught late, and a landing. `None` once it is over.
fn scene(t: f64) -> Option<(Ship, Option<Approach>, Option<Touch>, Option<f32>)> {
    if !(0.0..DOWN + 5.5).contains(&t) {
        return None;
    }
    let height = |t: f64| {
        let down = ((t - 11.0) / (DOWN - 11.0)).clamp(0.0, 1.0) as f32;
        760.0 - 640.0 * ((t - DIVES.0) / (DIVES.1 - DIVES.0)).clamp(0.0, 1.0).powf(1.5) as f32 - 60.0 * part(t, 9.4, 11.0) - 60.0 * (1.0 - (1.0 - down).powf(1.6))
    };
    let climb = if t >= DOWN { 0.0 } else { (height(t + 0.05) - height(t - 0.05)) * 10.0 };
    let hit = |at: f64, much: f32| if t < at { 0.0 } else { much * (1.0 - part(t, at + 3.0, at + 6.0)) };
    let faces = vec![1.0 - hit(1.0, 0.55), 1.0, 1.0, (1.0 - hit(1.8, 0.7) - hit(2.5, 0.3)).max(0.0)];
    let landed = t >= DOWN;
    let ship = Ship {
        name: "Try".into(),
        class: "AEGS_Gladius".into(),
        landed,
        height: Some(height(t).max(0.0)),
        climb,
        fall: (-climb).max(0.0),
        speed: if landed { 0.0 } else if t < DIVES.1 { 190.0 } else { 20.0 },
        gear: Some(if t < 10.0 { crate::snapshot::Gear::Retracted } else { crate::snapshot::Gear::Deployed } as i32),
        shields: Some(faces.iter().sum::<f32>() / 4.0),
        faces,
        health: Some(1.0 - 0.18 * part(t, 2.5, 2.6)),
        hydrogen: Some(0.72),
        quantum_fuel: Some(0.44),
        ..Ship::default()
    };
    let left = height(t) / (-climb).max(0.1);
    let pull = (t < DIVES.1 && climb < -40.0 && left < 7.0).then_some(left);
    let approach = (t >= 10.0 && !landed).then(|| Approach { height: height(t).max(0.0), sink: (-climb).max(0.0), gear_up: false });
    let touch = landed.then_some(Touch { sink: 1.3, best: false });
    Some((ship, approach, touch, pull))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::change::Finish;
    use crate::draw::Fonts;

    fn how() -> How {
        How { look: Look { fonts: Fonts::load().unwrap(), accent: [255, 170, 40], finish: Finish::Glass, scale: 1.0 }, rest: Some((3.0, 0.2)), moves: true, headset: Some(0.5) }
    }

    fn ship() -> Ship {
        Ship { class: "AEGS_Gladius".into(), health: Some(1.0), shields: Some(1.0), faces: vec![1.0; 4], hydrogen: Some(0.7), quantum_fuel: Some(0.4), height: Some(300.0), climb: -5.0, fall: 5.0, speed: 90.0, ..Ship::default() }
    }

    fn strongest(p: &Option<Picture>) -> u8 {
        p.as_ref().map_or(0, |p| p.rgba.chunks(4).map(|c| c[3]).max().unwrap())
    }

    fn run(s: &mut Stage, secs: f32) {
        (0..(secs / 0.033) as usize).for_each(|_| _ = s.step(0.033));
    }

    #[test]
    fn it_comes_up_when_hit_and_goes_again_and_then_there_is_nothing_to_do() {
        let _one = crate::sway::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        crate::sway::set(0.0, 0.0, 0.0);
        let mut s = Stage::new(how());
        let now = |faces: [f32; 4]| Now { craft: Some(Craft { faces: faces.into(), ..craft(&ship(), [None; 2], true) }), hurt_only: true, ..Now::default() };
        s.told(now([1.0; 4]));
        s.well = 99.0;
        run(&mut s, 0.5);
        assert!(s.pictures[0].is_none() && s.due().is_none(), "all is well");
        s.told(now([0.5, 1.0, 1.0, 1.0]));
        run(&mut s, 0.4);
        assert!(strongest(&s.pictures[0]) > 200 && s.due().unwrap() < Duration::from_millis(40));
        assert!(s.wave.stir > 0.1, "the blow stirs what is in the tanks");
        s.told(now([1.0; 4]));
        run(&mut s, 3.0);
        assert!(s.pictures[0].is_some(), "for a while yet");
        run(&mut s, 6.0);
        assert!(s.pictures[0].is_none() && s.due().is_none());
    }

    #[test]
    fn always_up_it_thins_out_and_slows_down() {
        let _one = crate::sway::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        crate::sway::set(0.0, 0.0, 0.0);
        let mut s = Stage::new(how());
        s.told(Now { craft: Some(craft(&ship(), [None; 2], false)), ..Now::default() });
        run(&mut s, 2.5);
        assert!(strongest(&s.pictures[0]) > 200);
        run(&mut s, 9.0);
        assert!((35..70).contains(&strongest(&s.pictures[0])), "{}", strongest(&s.pictures[0]));
        assert!(s.due().unwrap() > Duration::from_millis(80));
        // The headset has it in its own size.
        s.sent = 1.0;
        s.fresh = true;
        assert_eq!(s.for_headset().unwrap().unwrap().w, 134);
        assert!(s.for_headset().is_none(), "not again at once");
    }

    #[test]
    fn the_height_goes_on_between_two_reports_and_a_landing_ends_in_its_score() {
        let mut s = Stage::new(how());
        let g = ground(&ship(), None, 5_000.0).unwrap();
        s.told(Now { ground: Some(g), ..Now::default() });
        let mut seen = Vec::new();
        for _ in 0..3 {
            s.step(0.033);
            seen.push(s.height.unwrap());
        }
        assert!(seen.windows(2).all(|w| w[1] < w[0]), "{seen:?}");
        // The game says it is elsewhere: there at once.
        s.told(Now { ground: Some(Ground { height: 1200.0, ..g }), ..Now::default() });
        s.step(0.033);
        assert_eq!(s.height, Some(1200.0));
        s.told(Now { touch: Some(Touch { sink: 0.8, best: false }), ..Now::default() });
        run(&mut s, 1.0);
        assert!(s.pictures[1].is_some());
        s.told(Now::default());
        run(&mut s, 1.0);
        assert!(s.pictures[1].is_none() && s.due().is_none());
    }

    #[test]
    fn what_the_boxes_say_and_when_they_do_not() {
        let s = ship();
        assert!(ground(&Ship { landed: true, ..s.clone() }, None, 5_000.0).is_none());
        assert!(ground(&Ship { quantum: Quantum::Traveling as i32, ..s.clone() }, None, 5_000.0).is_none());
        assert!(ground(&Ship { height: Some(9_000.0), ..s.clone() }, None, 5_000.0).is_none(), "far up over a moon");
        assert!(ground(&Ship { height: Some(9_000.0), above_sea: Some(9_500.0), ..s.clone() }, None, 5_000.0).unwrap().sea);
        let c = craft(&Ship { lamps: [1, 5, 1, 2, 2, 1, 3, 6, 1, 1], ..s.clone() }, [None; 2], false);
        assert_eq!(c.lamps, [("WEAPONS", true), ("RADAR", false)], "what is near has its own box, what is off is no trouble");
        assert_eq!(craft(&Ship { faces: Vec::new(), ..s.clone() }, [None; 2], false).faces, [1.0]);
        assert!(craft(&Ship { shields: None, ..s }, [None; 2], false).faces.is_empty());
    }

    #[test]
    fn minutes_come_from_how_it_empties() {
        let mut m = Minutes::default();
        let at = |t: f64| Ship { hydrogen: Some(0.8 - t as f32 * 0.001), ..ship() };
        let mut last = [None; 2];
        for t in 0..120 {
            last = m.step(f64::from(t), Some(&at(f64::from(t))));
            assert!(t > 25 || last[0].is_none(), "too soon to tell");
        }
        // 0.68 left at 0.001 a second are 11 minutes.
        assert_eq!(last, [Some(11), None]);
        assert_eq!(m.step(121.0, Some(&Ship { hydrogen: Some(1.0), ..ship() })), [None; 2], "refuelled");
    }

    #[test]
    fn a_smaller_picture_keeps_its_colours() {
        let p = Picture { w: 4, h: 2, rgba: [10, 20, 30, 200].repeat(8) };
        assert!(shrunk(&p, 0.5) == Picture { w: 2, h: 1, rgba: [10, 20, 30, 200].repeat(2) });
    }

    #[test]
    fn the_try_dives_lands_and_ends_and_sounds_as_it_goes() {
        let _one = crate::sway::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut w = Watch::default();
        let none = Wishes { craft: None, height: None, pull_up: false };
        let idle = Seen { sticks: [128; 4], ..Seen::default() };
        assert_eq!(w.step(0.0, idle, &none), (Now::default(), None));
        w.try_it(0.0);
        let (mut heard, mut lowest, mut landed) = (Vec::new(), 9_999.0f32, false);
        for n in 0..2400 {
            let (now, what) = w.step(f64::from(n) * 0.01, idle, &none);
            heard.extend(what);
            lowest = now.ground.map_or(lowest, |g| lowest.min(g.height));
            landed |= now.touch.is_some();
            assert!(!w.tries() || now.craft.is_some());
        }
        assert!(!w.tries() && landed && lowest < 1.0, "{lowest}");
        use crate::beep::Note;
        let at = |want: fn(&Do) -> bool| heard.iter().position(want);
        let order = [at(|d| *d == Do::Play(Note::Sinking)), at(|d| *d == Do::Play(Note::PullUp)), at(|d| *d == Do::Say(crate::copilot::Say::PullUp)), at(|d| matches!(d, Do::Play(Note::Near(_)))), at(|d| *d == Do::Play(Note::Down))];
        assert!(order.iter().all(Option::is_some) && order.windows(2).all(|w| w[0] < w[1]), "{order:?} {heard:?}");
        let beeps = heard.iter().filter(|d| matches!(d, Do::Play(Note::Near(_)))).count();
        assert!((8..40).contains(&beeps), "{beeps}");
    }

    #[test]
    fn mobiglas_hides_the_boxes_but_not_the_call() {
        let mut w = Watch::default();
        let all = Wishes { craft: Some(true), height: Some(5_000.0), pull_up: true };
        let s = ship();
        let seen = Seen { ship: Some(&s), in_view: true, sticks: [128; 4], pull: Some(3.0), ..Seen::default() };
        let (now, _) = w.step(0.0, seen, &all);
        assert!(now.craft.is_some() && now.ground.is_some() && now.pull.is_some());
        let (now, _) = w.step(0.1, Seen { in_view: false, ..seen }, &all);
        assert!(now.craft.is_none() && now.ground.is_none() && now.pull.is_some());
        let (now, what) = w.step(0.2, seen, &Wishes { craft: None, height: None, pull_up: false });
        assert_eq!((now, what), (Now::default(), None));
        let shown = sample(&all, false);
        assert!(shown.craft.is_some() && shown.ground.is_some() && shown.pull.is_some());
        // Too high for the scale.
        assert!(ground(&s, None, 200.0).is_none());
    }
}
